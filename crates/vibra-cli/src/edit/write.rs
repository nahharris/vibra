//! The `--write` path every edit subcommand shares: the plan is computed
//! inside the writer's hold and committed by
//! [`vibra_workspace::edit::apply`], and its outcome is answered as the
//! result matrix of `docs/spec/05-tooling.md`, "Versioned envelope and
//! results", states it (Q50):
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

/// The response of `operations` written as one plan: planned against the
/// capture taken under the writer's exclusive hold, rendered at its largest
/// before the first move, and committed.
#[must_use]
pub(crate) fn run(
    invocation: &Invocation,
    operations: &[Operation],
    single: bool,
) -> Response {
    let expectations = invocation.expectations();
    let fits = |worst: &Worst<'_>| worst_fits(invocation, worst);
    let plan = |capture: &WorkspaceCapture| {
        vibra_workspace::edit::plan(capture, operations).unwrap_or_else(|| {
            Planned::InvalidInput("the operation list is empty".to_owned())
        })
    };
    let outcome = apply::publish_source(&Request {
        workspace: &invocation.globals.workspace,
        discovery: Discovery::Search,
        expectations: &expectations,
        destinations: Destinations::Source,
        fits: &fits,
        plan: &plan,
    });
    respond(invocation, &outcome.capture, outcome.applied, single)
}

/// The response of a write's outcome over the capture it was planned on.
fn respond(
    invocation: &Invocation,
    capture: &WorkspaceCapture,
    applied: Applied,
    single: bool,
) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    let mut response = Response::captured(format, name.clone(), capture);
    response.approvals = approval_records(
        &capture
            .snapshot()
            .map(|snapshot| vibra_workspace::approval::state(snapshot, None))
            .unwrap_or_default(),
    );
    let answer = match applied {
        Applied::Blocked(diagnostics) => {
            // Nothing was read: no revision, and no plan.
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
            return answered(invocation, capture, answer, single);
        }
        Applied::Invalid(reason) => return crate::refusal(format, name, &reason),
        Applied::Killed => {
            let mut killed =
                Response::new(format, name, CommandOutcome::Trap, Payload::Empty {});
            killed.notice = Some("the write was ended by a test hook".to_owned());
            return killed;
        }
        Applied::Exhausted(proposal) => {
            let answer =
                refused(&mut response, &proposal, CommandOutcome::Diagnostics, None);
            response.exhausted = true;
            answer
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

/// A write refused before its first move: the plan as planned, nothing
/// written, and `diagnostic`, the refusal.
fn refused(
    response: &mut Response,
    proposal: &Proposal,
    result: CommandOutcome,
    diagnostic: Option<Diagnostic>,
) -> Result<(), String> {
    attach_written(response, proposal, None)?;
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
    response.approvals = approval_records(&written.approvals);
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
    response.approvals = approval_records(&written.approvals);
    Ok(())
}

/// Whether the largest result the write can end with fits the output bound:
/// the plan with every document's bits `false`, a revision, the resulting
/// diagnostics and the failure record together, and the approval states of
/// both captures (Q58).
fn worst_fits(invocation: &Invocation, worst: &Worst<'_>) -> bool {
    let mut response = Response::captured(
        invocation.globals.format,
        invocation.line.name(),
        worst.capture,
    );
    let revision = digest(b"");
    if attach_written(&mut response, worst.proposal, Some(revision)).is_err() {
        return false;
    }
    response.sources = after_texts(&response.sources, worst.proposal);
    response.diagnostics = worst.proposal.plan.resulting_diagnostics.clone();
    response.diagnostics.push(worst.failure.clone());
    response.result = CommandOutcome::OperationalFailure;
    response.status = status_for(CommandOutcome::OperationalFailure);
    response.approvals = worst
        .approvals
        .iter()
        .flat_map(|states| approval_records(states))
        .collect();
    response_fits(&response)
}
