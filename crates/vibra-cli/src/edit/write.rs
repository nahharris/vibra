//! The path every edit subcommand shares, with and without `--write`: the
//! plan is computed inside the command's hold and decided by the one gate of
//! [`vibra_workspace::edit::apply`], committed with `--write`, and a preview
//! answers what the write answers before its first move. The outcome is
//! answered as the result matrix of `docs/spec/05-tooling.md`, "Versioned
//! envelope and results", states it (Q50):
//!
//! - written, with warnings only or none: `@command.ok`, `applied: true`;
//! - written, with resulting errors: `@command.diagnostics`, `applied: true`;
//! - refused before the first move (`@tool.stalePlan`, `@tool.actionDenied`,
//!   `@tool.invalidPlan`, `@project.staleApproval`, a syntax rejection):
//!   `@command.diagnostics`, nothing written;
//! - a result that would exceed `outputBytes`: the exhausted envelope,
//!   nothing written;
//! - a package another command holds, or a failure before the first move:
//!   `@command.operationalFailure`, nothing written;
//! - a move that failed after another, a flush that failed after a move, or
//!   a destination that does not hold the staged document:
//!   `@command.operationalFailure`, the documents' `written` and `durable`
//!   bits stating what was committed and `applied` derived from them;
//! - an ill-formed operand or subject: invalid input.

use vibra_diagnostics::Diagnostic;
use vibra_schema::{CommandOutcome, Payload};
use vibra_workspace::edit::apply::{
    self, Applied, Destinations, Request, Worst, Written,
};
use vibra_workspace::edit::plan::{Operation, digest};
use vibra_workspace::edit::{Planned, Proposal};
use vibra_workspace::{Discovery, WorkspaceCapture};

use super::plan::{after_texts, answered, attach_written, trapped};
use crate::args::Invocation;
use crate::render::{Response, approval_records, response_fits, status_for};

/// Whether the line asks for its plan to be written.
#[must_use]
pub fn requested(invocation: &Invocation) -> bool {
    invocation
        .options
        .iter()
        .any(|(option, _)| *option == "--write")
}

/// The response of `operations` as one plan: planned against the capture
/// taken under the command's hold, rendered at its largest, decided by the
/// one gate of [`apply`], and committed with `--write`; without it, the same
/// decisions under a shared hold, stopping before the first move
/// ([`apply::preview`]). A record that can be planned in no workspace is
/// invalid input decided from the line alone, before the hold is asked for
/// ([`Operation::spelling_fault`]).
#[must_use]
pub(crate) fn run(
    invocation: &Invocation,
    operations: &[Operation],
    single: bool,
) -> Response {
    if let Some(reason) = operations.iter().find_map(Operation::spelling_fault) {
        return crate::refusal(
            invocation.globals.format,
            invocation.line.name(),
            &reason,
        );
    }
    let expectations = invocation.expectations();
    let fits = |worst: &Worst<'_>| worst_fits(invocation, worst);
    let plan = |capture: &WorkspaceCapture| {
        vibra_workspace::edit::plan(capture, operations).unwrap_or_else(|| {
            Planned::InvalidInput("the operation list is empty".to_owned())
        })
    };
    let request = Request {
        workspace: &invocation.globals.workspace,
        discovery: Discovery::Search,
        expectations: &expectations,
        destinations: Destinations::Source,
        fits: &fits,
        plan: &plan,
    };
    let outcome = if requested(invocation) {
        apply::publish_source(&request)
    } else {
        apply::preview(&request)
    };
    respond(invocation, outcome, single)
}

/// The response of a write's outcome over the capture it was planned on:
/// the envelope names that capture's revision and states its approvals as
/// the command decided them, whatever the write did.
pub(crate) fn respond(
    invocation: &Invocation,
    outcome: apply::Outcome,
    single: bool,
) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    let apply::Outcome {
        capture,
        approvals,
        applied,
    } = outcome;
    let capture = &capture;
    let mut response = Response::captured(format, name.clone(), capture);
    response.approvals = approval_records(&approvals);
    let answer = match applied {
        Applied::Blocked(diagnostics) => {
            // Nothing was read: no revision, and no plan. `@project.busy`
            // becomes the crate's one answer of a refused hold, with the
            // empty payload; `@project.ioError` at a coordination file
            // keeps this one.
            let mut busy = Response::new(
                format,
                name,
                CommandOutcome::OperationalFailure,
                Payload::Edit(Box::default()),
            );
            busy.diagnostics = diagnostics;
            return busy;
        }
        Applied::Unplanned(answer) => {
            return answered(invocation, capture, &approvals, answer, single);
        }
        Applied::Previewed(proposal) => {
            return answered(
                invocation,
                capture,
                &approvals,
                Planned::Plan(proposal),
                single,
            );
        }
        Applied::Invalid(reason) => return crate::refusal(format, name, &reason),
        Applied::Exhausted(proposal) => {
            let answer =
                refused(&mut response, &proposal, CommandOutcome::Diagnostics, None);
            response.exhausted = true;
            answer
        }
        Applied::Unmet(unmet) => {
            // Refused before the plan by every precondition that does not
            // hold: no plan, nothing written.
            response.payload = Payload::Edit(Box::default());
            response.result = CommandOutcome::Diagnostics;
            response.status = status_for(CommandOutcome::Diagnostics);
            response.diagnostics = unmet;
            Ok(())
        }
        Applied::Stale(proposal, diagnostic)
        | Applied::Denied(proposal, diagnostic) => refused(
            &mut response,
            &proposal,
            CommandOutcome::Diagnostics,
            Some(diagnostic),
        ),
        Applied::Failed(proposal, diagnostic) => refused(
            &mut response,
            &proposal,
            CommandOutcome::OperationalFailure,
            Some(diagnostic),
        ),
        Applied::Interrupted(written, diagnostic) => {
            interrupted(&mut response, &written, diagnostic)
        }
        Applied::Applied(written) => applied_response(&mut response, &written),
    };
    match answer {
        Ok(()) => response,
        Err(error) => trapped(&response, &error),
    }
}

/// A command refused before its first move: the plan as planned, nothing
/// written, `applied: false` whatever the plan holds, and `diagnostic`, the
/// refusal.
fn refused(
    response: &mut Response,
    proposal: &Proposal,
    result: CommandOutcome,
    diagnostic: Option<Diagnostic>,
) -> Result<(), String> {
    attach_written(response, proposal, None)?;
    if let Payload::Edit(payload) = &mut response.payload {
        // A plan with no document has every document written; the command
        // that was refused still wrote nothing.
        payload.applied = false;
    }
    response.result = result;
    response.status = status_for(result);
    response.diagnostics = diagnostic.into_iter().collect();
    Ok(())
}

/// A write that stopped after a move: the plan's bits as the moves and the
/// flushes left them, the revision of the tree it left, and the failure.
fn interrupted(
    response: &mut Response,
    written: &Written,
    diagnostic: Diagnostic,
) -> Result<(), String> {
    attach_written(
        response,
        &written.proposal,
        written.resulting_revision.clone(),
    )?;
    response.result = CommandOutcome::OperationalFailure;
    response.status = status_for(CommandOutcome::OperationalFailure);
    response.diagnostics = vec![diagnostic];
    let durable = written
        .proposal
        .plan
        .documents
        .iter()
        .all(|document| !document.written || document.durable);
    response.notice = Some(if written.proposal.plan.applied() && !durable {
        "every document was written; the durability of an entry is not established"
            .to_owned()
    } else {
        "the write stopped: this report describes the plan, not the tree".to_owned()
    });
    Ok(())
}

/// A write that moved and flushed every document: the result's verdict is
/// the plan's resulting diagnostics, each rendered against the tree it
/// wrote.
fn applied_response(response: &mut Response, written: &Written) -> Result<(), String> {
    let proposal = &written.proposal;
    attach_written(response, proposal, written.resulting_revision.clone())?;
    response.sources = after_texts(&response.sources, proposal);
    response
        .diagnostics
        .clone_from(&proposal.plan.resulting_diagnostics);
    let result = if response.diagnostics.iter().any(Diagnostic::is_error) {
        CommandOutcome::Diagnostics
    } else {
        CommandOutcome::Ok
    };
    response.result = result;
    response.status = status_for(result);
    Ok(())
}

/// Whether the largest result the write can end with fits the output bound
/// (Q58): [`worst_response`], rendered as the command's envelope.
pub(crate) fn worst_fits(invocation: &Invocation, worst: &Worst<'_>) -> bool {
    worst_response(invocation, worst).is_some_and(|response| response_fits(&response))
}

/// The largest result the write can end with, as the common path answers
/// it: the plan with every document's bits `false`, a revision, the
/// resulting diagnostics and the failure record together, and the approval
/// states the envelope states. A command that shapes the common answer
/// further shapes this one the same way before it is sized. `None` when the
/// plan cannot be attached.
pub(crate) fn worst_response(
    invocation: &Invocation,
    worst: &Worst<'_>,
) -> Option<Response> {
    let mut response = Response::captured(
        invocation.globals.format,
        invocation.line.name(),
        worst.capture,
    );
    let revision = digest(b"");
    attach_written(&mut response, worst.proposal, Some(revision)).ok()?;
    response.sources = after_texts(&response.sources, worst.proposal);
    response.diagnostics = worst.proposal.plan.resulting_diagnostics.clone();
    response.diagnostics.push(worst.failure.clone());
    response.result = CommandOutcome::OperationalFailure;
    response.status = status_for(CommandOutcome::OperationalFailure);
    response.approvals = approval_records(worst.approvals);
    Some(response)
}
