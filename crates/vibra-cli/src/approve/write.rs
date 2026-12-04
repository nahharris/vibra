//! `vibra approve TARGET --write`: the approval document of the target
//! written through `vibra_workspace::approve_write::write_approval`, which
//! checks, plans, and commits inside one exclusive hold of the package set.
//! The preview runs the same check, plan, and gate under a shared hold
//! (`preview_approval`), and answers each refusal as the write does.
//!
//! The expected revision and the pin are decided first, on the capture
//! alone: a refusal there answers the empty payload, nothing checked.
//!
//! `docs/spec/05-tooling.md`, "Versioned envelope and results" (the result
//! matrix of a mutating command) and "Command payloads" (`approve`), and
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q40, Q47, Q58, Q61:
//!
//! - written: `@command.ok`, `written: true`, `durable: true`, `path` the
//!   document's, `previous` the approval found before the write (or `null`),
//!   and `approval` the document written, `@current`;
//! - a target that is no atom or no binary target: invalid input;
//! - a check with an error: its diagnostics, `@command.diagnostics`, and no
//!   presentation, as a preview answers it;
//! - refused before the move (`@tool.stalePlan`, `@tool.actionDenied`,
//!   `@project.staleApproval`, `@grant.invalidBinding`):
//!   `@command.diagnostics`, nothing written;
//! - a result that would exceed `outputBytes`: the exhausted envelope,
//!   nothing written;
//! - a package another command holds: `@project.busy`, nothing read;
//! - a failure before the move: `@command.operationalFailure`, nothing
//!   written;
//! - a flush that failed after the move, or a destination that does not hold
//!   the staged document: `@command.operationalFailure`, `written: true`,
//!   `durable` as the flush left it.

use std::io::Write;

use vibra_diagnostics::Diagnostic;
use vibra_schema::{ApprovePayload, CandidateState, CommandOutcome, Payload};
use vibra_workspace::approve_write::{
    ApprovalOutcome, ApprovalRequest, Checked, Renewal, WorstApproval,
    preview_approval, write_approval,
};
use vibra_workspace::edit::apply::{Applied, approval_path};
use vibra_workspace::{Discovery, is_target_atom};

use super::payload;
use crate::args::Invocation;
use crate::check::outcome as check_outcome;
use crate::refusal;
use crate::render::{Response, approval_records, reach, response_fits, status_for};

/// Whether the line asks for the approval to be written.
#[must_use]
pub(crate) fn requested(invocation: &Invocation) -> bool {
    invocation
        .options
        .iter()
        .any(|(option, _)| *option == "--write")
}

/// The response to `approve TARGET`, with and without `--write`: one check,
/// plan, and gate. Without `--write` the gate runs under a shared hold and
/// stops before the move; a refusal answers as the write's, and a renewal
/// the gate passes, or a target that does not check, is presented.
#[must_use]
pub(crate) fn run(invocation: &Invocation) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    let Some(operand) = invocation.operands.first() else {
        return refusal(format, name, &"name the binary target to approve");
    };
    let Some(target) = operand.to_str().filter(|text| is_target_atom(text)) else {
        return refusal(
            format,
            name,
            &format!(
                "`{}` is not a target: a target is an atom such as `@app`",
                operand.to_string_lossy()
            ),
        );
    };
    let expectations = invocation.expectations();
    let fits = |worst: &WorstApproval<'_>| worst_fits(invocation, worst);
    let request = ApprovalRequest {
        workspace: &invocation.globals.workspace,
        discovery: Discovery::Search,
        target,
        expectations: &expectations,
        fits: &fits,
    };
    if requested(invocation) {
        return respond(invocation, write_approval(&request));
    }
    let outcome = preview_approval(&request);
    match outcome.applied {
        Applied::Previewed(_) | Applied::Unplanned(_) => {
            super::presented(invocation, target, &outcome.capture)
        }
        _ => respond(invocation, outcome),
    }
}

/// The response of the outcome of a write.
fn respond(invocation: &Invocation, outcome: ApprovalOutcome) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    let ApprovalOutcome {
        capture,
        checked,
        applied,
    } = outcome;
    if let Applied::Blocked(diagnostics) = applied {
        // Nothing was read: no revision, and no payload.
        let mut busy = Response::new(
            format,
            name,
            CommandOutcome::OperationalFailure,
            Payload::Empty {},
        );
        busy.diagnostics = diagnostics;
        return busy;
    }
    if let Applied::Invalid(reason) = &applied {
        return refusal(format, name, reason);
    }
    let mut response = Response::captured(format, name.clone(), &capture);
    if let Applied::Stale(None, diagnostic) | Applied::Denied(None, diagnostic) =
        applied
    {
        // Refused before the check and the plan: no presentation.
        response.result = CommandOutcome::Diagnostics;
        response.status = status_for(CommandOutcome::Diagnostics);
        response.diagnostics = vec![diagnostic];
        response.approvals = approval_records(
            &capture
                .snapshot()
                .map(|snapshot| vibra_workspace::approval::state(snapshot, None))
                .unwrap_or_default(),
        );
        return response;
    }
    let renewal = match checked {
        None => return refusal(format, name, &"the workspace has no project"),
        Some(Checked::NotATarget(why)) => return refusal(format, name, &why),
        Some(Checked::Refused {
            diagnostics,
            approvals,
            limits_reached,
        }) => {
            // As the preview answers a target that does not check.
            let (result, status) =
                check_outcome(&diagnostics, &[], !limits_reached.is_empty());
            response.result = result;
            response.status = status;
            response.diagnostics = diagnostics;
            response.approvals = approval_records(&approvals);
            reach(&mut response, limits_reached);
            return response;
        }
        Some(Checked::Defect(defect)) => return trapped(response, &defect),
        Some(Checked::Renewal(renewal)) => renewal,
    };
    let preview = match payload(&renewal.presentation, &renewal.candidate) {
        Ok(preview) => preview,
        Err(defect) => return trapped(response, &defect),
    };
    response.approvals = approval_records(&renewal.approvals);
    let path = approval_path(&renewal.presentation.target);
    let refused = |mut response: Response,
                   result: CommandOutcome,
                   diagnostic: Option<Diagnostic>| {
        response.payload = Payload::Approve(Box::new(preview.clone()));
        response.result = result;
        response.status = status_for(result);
        response.diagnostics = diagnostic.into_iter().collect();
        response
    };
    match applied {
        Applied::Exhausted(_) => {
            let mut response = refused(response, CommandOutcome::Diagnostics, None);
            response.exhausted = true;
            response
        }
        Applied::Stale(_, diagnostic) | Applied::Denied(_, diagnostic) => {
            refused(response, CommandOutcome::Diagnostics, Some(diagnostic))
        }
        Applied::Failed(_, diagnostic) => refused(
            response,
            CommandOutcome::OperationalFailure,
            Some(diagnostic),
        ),
        Applied::Interrupted(written, diagnostic) => {
            let document = written.proposal.plan.documents.first();
            let moved = document.is_some_and(|document| document.written);
            let durable = document.is_some_and(|document| document.durable);
            // The installed object is the staged one unless the plan's facts
            // were emptied because it is not (Q47).
            let installed = moved && written.proposal.plan.complete;
            response.payload = Payload::Approve(Box::new(written_payload(
                &preview, &path, moved, durable, installed,
            )));
            response.result = CommandOutcome::OperationalFailure;
            response.status = status_for(CommandOutcome::OperationalFailure);
            response.diagnostics = vec![diagnostic];
            response.approvals = approval_records(&written.approvals);
            response.notice = Some(if moved && !durable {
                format!("{path} was written; its durability is not established")
            } else {
                format!(
                    "{path} was written, but it does not hold the approval computed"
                )
            });
            response
        }
        Applied::Applied(_) => {
            response.payload = Payload::Approve(Box::new(written_payload(
                &preview, &path, true, true, true,
            )));
            response.diagnostics.clone_from(&renewal.diagnostics);
            response.approvals = approval_records(&renewal.approvals_after());
            response
        }
        Applied::Unplanned(_) | Applied::Previewed(_) => {
            trapped(response, "the renewal was planned and no plan was answered")
        }
        Applied::Blocked(_) | Applied::Invalid(_) => trapped(
            response,
            "the write was refused its hold after it was planned",
        ),
    }
}

/// The payload of a write that moved its document: `preview` with `written`
/// and `durable` as the move and the flush left them, the document's path,
/// and the approval computed `@current` when the destination holds it.
fn written_payload(
    preview: &ApprovePayload,
    path: &str,
    written: bool,
    durable: bool,
    installed: bool,
) -> ApprovePayload {
    let mut payload = preview.clone();
    payload.written = written;
    payload.durable = written && durable;
    payload.path = written.then(|| path.to_owned());
    payload.approval.state = if installed {
        CandidateState::Current
    } else {
        CandidateState::None
    };
    payload
}

/// A defect of the toolchain, as the preview answers it.
fn trapped(mut response: Response, defect: &str) -> Response {
    response.result = CommandOutcome::Trap;
    response.status = status_for(CommandOutcome::Trap);
    response.payload = Payload::Empty {};
    response.notice = Some(format!("internal error: {defect}"));
    response
}

/// Whether the largest result the write can end with fits the output bound:
/// the payload with `written: true` and `durable: false`, the check's
/// diagnostics with the failure record of bounded size, and the approval
/// states of both captures (Q58).
fn worst_fits(invocation: &Invocation, worst: &WorstApproval<'_>) -> bool {
    let renewal: &Renewal = worst.renewal;
    let Ok(preview) = payload(&renewal.presentation, &renewal.candidate) else {
        return false;
    };
    let path = approval_path(&renewal.presentation.target);
    let mut response = Response::captured(
        invocation.globals.format,
        invocation.line.name(),
        worst.worst.capture,
    );
    response.payload = Payload::Approve(Box::new(written_payload(
        &preview, &path, true, false, true,
    )));
    response.diagnostics.clone_from(&renewal.diagnostics);
    response.diagnostics.push(worst.worst.failure.clone());
    response.result = CommandOutcome::OperationalFailure;
    response.status = status_for(CommandOutcome::OperationalFailure);
    response.approvals = worst
        .worst
        .approvals
        .iter()
        .flat_map(|states| approval_records(states))
        .collect();
    response_fits(&response)
}

/// The human lines of a write that moved the document: the path and both
/// identities, the approval found before it and the one written.
pub(crate) fn write_human<W: Write>(approve: &ApprovePayload, stdout: &mut W) {
    let path = approve.path.as_deref().unwrap_or_default();
    let _ = writeln!(
        stdout,
        "wrote {path}: the approval installed is {}",
        approve.approval.identity
    );
    let _ = match &approve.previous {
        None => writeln!(stdout, "  it replaced no approval"),
        Some(previous) => writeln!(stdout, "  it replaced {}", previous.identity),
    };
    if !approve.durable {
        let _ = writeln!(stdout, "  its durability is not established");
    }
}
