//! `vibra fmt PATH [--write]`.
//!
//! `docs/spec/05-tooling.md`, "Formatting": the extension selects the
//! grammar, the path is confined beneath the workspace root, and a preview
//! is the default. The work is the workspace engine's [`plan_format`]; this
//! module maps the plan to the envelope. Both arms compute the plan inside
//! the command's hold and decide it by the one gate of
//! `vibra_workspace::edit::apply` as a one-document plan whose destination
//! is a module, a project file, or a syntax-only file of a held package
//! (Q63): the expected revision and the pin first, then the plan. A preview
//! holds shared and stops before the move (Q56); `--write` holds exclusive
//! and commits, only when the text changed and no error diagnostic is
//! present; its outcome follows the result matrix of a write (Q50),
//! `written` and `durable` the commit indicator and the durability statement
//! of its one document (Q47). Every answer indexes the sources the capture
//! read, so a related span of another document renders.

use std::cell::RefCell;

use vibra_diagnostics::Diagnostic;
use vibra_schema::{
    ApprovalCause, ApprovalCauseKind, CommandOutcome, FmtPayload, Payload, VoidedRecord,
};
use vibra_workspace::approval::CauseKind;
use vibra_workspace::edit::apply::{self, Applied, Destinations, Request, Worst};
use vibra_workspace::edit::plan::Voided;
use vibra_workspace::edit::{Planned, Proposal};
use vibra_workspace::{
    Discovery, FormatPlan, InvalidPath, WorkspaceCapture, format_mode, plan_format,
};

use crate::args::Invocation;
use crate::refusal;
use crate::render::{Response, approval_records, response_fits, status_for};

/// Whether this tool supports the command: the inventory reads it.
pub const SUPPORTED: bool = true;

/// The response to a well-formed `fmt` line.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    let Some(path) = invocation.operands.first().and_then(|path| path.to_str()) else {
        return refusal(format, name, &"`PATH` is a Unicode path");
    };
    if let Err(invalid) = format_mode(path) {
        return refusal(format, name, &invalid);
    }
    commit(invocation, path)
}

/// Whether the plan of `outcome` is complete, the payload's `complete`: the
/// mark the plan carries where one was made, else whether a plan made on
/// the capture would carry it, which it does not where no snapshot was
/// taken.
fn complete(outcome: &apply::Outcome) -> bool {
    match &outcome.applied {
        Applied::Previewed(proposal)
        | Applied::Exhausted(proposal)
        | Applied::Stale(proposal, _)
        | Applied::Denied(proposal, _)
        | Applied::Failed(proposal, _) => proposal.plan.complete,
        Applied::Interrupted(written, _) | Applied::Applied(written) => {
            written.proposal.plan.complete
        }
        Applied::Blocked(_)
        | Applied::Unplanned(_)
        | Applied::Invalid(_)
        | Applied::Unmet(_) => outcome.capture.snapshot().is_some(),
    }
}

/// A command refused its hold: nothing was read, no revision, no snapshot.
/// The answer of `@project.busy` is the crate's one answer of a refused
/// hold, with the empty payload, which replaces this one; a coordination
/// file that cannot be held, `@project.ioError`, keeps it.
fn busy(invocation: &Invocation, path: &str, diagnostics: Vec<Diagnostic>) -> Response {
    let mut response = Response::new(
        invocation.globals.format,
        invocation.line.name(),
        CommandOutcome::OperationalFailure,
        Payload::Fmt(FmtPayload {
            path: path.replace('\\', "/"),
            changed: false,
            written: false,
            durable: false,
            text: None,
            voids: Vec::new(),
            complete: false,
        }),
    );
    response.diagnostics = diagnostics;
    response
}

/// The response of a plan nothing was written for: a preview, or a write
/// whose plan has nothing to write or an error that prevents writing;
/// `refusal`, when given, is the refusal before the move; `complete`, the
/// plan's mark.
fn unwritten(
    invocation: &Invocation,
    plan: &FormatPlan,
    refusal: Option<(CommandOutcome, Diagnostic)>,
    complete: bool,
) -> Response {
    let mut diagnostics = plan.diagnostics().to_vec();
    let result = match refusal {
        Some((result, diagnostic)) => {
            diagnostics.push(diagnostic);
            result
        }
        // A path refused as an edit's destination is refused (Q17): the
        // answer an edit gives a destination with a link on its path.
        None if plan.refuses_its_path() => CommandOutcome::OperationalFailure,
        None if diagnostics.iter().any(Diagnostic::is_error) => {
            CommandOutcome::Diagnostics
        }
        None => CommandOutcome::Ok,
    };
    let mut response = Response::new(
        invocation.globals.format,
        invocation.line.name(),
        result,
        Payload::Fmt(FmtPayload {
            path: plan.path().to_owned(),
            changed: plan.changed(),
            written: false,
            durable: false,
            text: plan.text().map(str::to_owned),
            voids: Vec::new(),
            complete,
        }),
    );
    response.status = status_for(result);
    response.workspace_revision = plan.revision().map(str::to_owned);
    response.approvals = approval_records(plan.approvals());
    if let Some(text) = plan.text() {
        response
            .sources
            .insert(plan.path().to_owned(), text.to_owned());
    }
    response.diagnostics = diagnostics;
    response
}

/// `fmt`: the plan computed inside the command's hold and decided by the
/// one gate of `apply` as a one-document plan, committed with `--write`; a
/// preview makes the same decisions under a shared hold and stops before
/// the move.
fn commit(invocation: &Invocation, path: &str) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    let workspace = &invocation.globals.workspace;
    let expectations = invocation.expectations();
    let computed: RefCell<Option<Result<FormatPlan, InvalidPath>>> = RefCell::new(None);
    let plan = |capture: &WorkspaceCapture| {
        let planned = plan_format(workspace, capture, path, &expectations);
        let answer = match &planned {
            Ok(format) => apply::format_proposal(capture, format),
            Err(invalid) => Planned::InvalidInput(invalid.reason().to_owned()),
        };
        *computed.borrow_mut() = Some(planned);
        answer
    };
    let fits = |worst: &Worst<'_>| {
        computed
            .borrow()
            .as_ref()
            .and_then(|planned| planned.as_ref().ok())
            .is_some_and(|format| worst_fits(invocation, format, worst))
    };
    let request = Request {
        workspace,
        discovery: Discovery::Search,
        expectations: &expectations,
        destinations: Destinations::SyntaxOnly,
        fits: &fits,
        plan: &plan,
    };
    let outcome = if crate::edit::write::requested(invocation) {
        apply::publish_source(&request)
    } else {
        apply::preview(&request)
    };
    let planned = computed.into_inner();
    let complete = complete(&outcome);
    let mut response = match (&outcome.applied, planned) {
        (Applied::Blocked(diagnostics), _) => {
            return busy(invocation, path, diagnostics.clone());
        }
        (Applied::Invalid(reason), _) => return refusal(format, name, reason),
        (Applied::Unmet(unmet), _) => {
            refused_before_plan(invocation, path, &outcome, unmet.clone(), complete)
        }
        (_, Some(Err(invalid))) => return refusal(format, name, &invalid),
        (_, Some(Ok(plan))) => {
            written_or_refused(invocation, &plan, outcome.applied, complete)
        }
        (_, None) => return refusal(format, name, &"the workspace has no project"),
    };
    // A span of another document indexes the bytes the capture read.
    for (source, text) in Response::captured(format, name, &outcome.capture).sources {
        response.sources.entry(source).or_insert(text);
    }
    response
}

/// A command refused before its plan by its preconditions, `unmet`, each
/// that does not hold of the expected revision and the pin on the
/// pre-state: nothing formatted, nothing written. A syntax-only `fmt`
/// reports no fault of the capture of its own.
fn refused_before_plan(
    invocation: &Invocation,
    path: &str,
    outcome: &apply::Outcome,
    unmet: Vec<Diagnostic>,
    complete: bool,
) -> Response {
    let mut response = Response::new(
        invocation.globals.format,
        invocation.line.name(),
        CommandOutcome::Diagnostics,
        Payload::Fmt(FmtPayload {
            path: path.replace('\\', "/"),
            changed: false,
            written: false,
            durable: false,
            text: None,
            voids: Vec::new(),
            complete,
        }),
    );
    response.workspace_revision = outcome.capture.revision().map(str::to_owned);
    response.approvals = approval_records(&outcome.approvals);
    response.diagnostics = unmet;
    response
}

/// The response of the outcome `applied` of the write of `format_plan`,
/// whose plan's mark is `complete`.
fn written_or_refused(
    invocation: &Invocation,
    format_plan: &FormatPlan,
    applied: Applied,
    complete: bool,
) -> Response {
    let refused = |result: CommandOutcome, diagnostic: Diagnostic| {
        unwritten(
            invocation,
            format_plan,
            Some((result, diagnostic)),
            complete,
        )
    };
    match applied {
        Applied::Unplanned(_) | Applied::Previewed(_) => {
            unwritten(invocation, format_plan, None, complete)
        }
        Applied::Exhausted(_) => {
            let mut response = unwritten(invocation, format_plan, None, complete);
            response.exhausted = true;
            response
        }
        Applied::Stale(_, diagnostic) | Applied::Denied(_, diagnostic) => {
            refused(CommandOutcome::Diagnostics, diagnostic)
        }
        Applied::Failed(_, diagnostic) => {
            refused(CommandOutcome::OperationalFailure, diagnostic)
        }
        Applied::Interrupted(written, diagnostic) => {
            let mut response =
                written_response(invocation, format_plan, &written.proposal);
            response.result = CommandOutcome::OperationalFailure;
            response.status = status_for(CommandOutcome::OperationalFailure);
            response.diagnostics.push(diagnostic);
            response.notice = Some(format!(
                "{} was written; its durability is not established",
                format_plan.path()
            ));
            response
        }
        Applied::Applied(written) => {
            let mut response =
                written_response(invocation, format_plan, &written.proposal);
            response.notice = Some(format!("formatted {}", format_plan.path()));
            response
        }
        // Answered before the plan, by `commit`.
        Applied::Blocked(_) | Applied::Invalid(_) | Applied::Unmet(_) => {
            unwritten(invocation, format_plan, None, complete)
        }
    }
}

/// The response of a write that moved the document: its bits from the plan,
/// no text, the approvals it voids, and the states of the approvals of the
/// tree it read.
fn written_response(
    invocation: &Invocation,
    plan: &FormatPlan,
    proposal: &Proposal,
) -> Response {
    let document = proposal.plan.documents.first();
    let mut response = Response::new(
        invocation.globals.format,
        invocation.line.name(),
        CommandOutcome::Ok,
        Payload::Fmt(FmtPayload {
            path: plan.path().to_owned(),
            changed: plan.changed(),
            written: document.is_some_and(|document| document.written),
            durable: document.is_some_and(|document| document.durable),
            text: None,
            voids: voided_records(&proposal.plan.voids),
            complete: proposal.plan.complete,
        }),
    );
    response.workspace_revision = plan.revision().map(str::to_owned);
    response.approvals = approval_records(plan.approvals());
    if let Some(text) = plan.text() {
        response
            .sources
            .insert(plan.path().to_owned(), text.to_owned());
    }
    response.diagnostics = plan.diagnostics().to_vec();
    response
}

/// Whether the largest result of the write fits the output bound: the
/// payload with its text and every void, the plan's diagnostics with the
/// failure record, and the approval states the envelope states (Q58).
fn worst_fits(invocation: &Invocation, plan: &FormatPlan, worst: &Worst<'_>) -> bool {
    let mut response = unwritten(
        invocation,
        plan,
        Some((CommandOutcome::OperationalFailure, worst.failure.clone())),
        worst.proposal.plan.complete,
    );
    response.payload = Payload::Fmt(FmtPayload {
        path: plan.path().to_owned(),
        changed: plan.changed(),
        written: false,
        durable: false,
        text: plan.text().map(str::to_owned),
        voids: voided_records(&worst.proposal.plan.voids),
        complete: worst.proposal.plan.complete,
    });
    response.approvals = approval_records(worst.approvals);
    response_fits(&response)
}

/// The JSON records of `voids`.
fn voided_records(voids: &[Voided]) -> Vec<VoidedRecord> {
    voids
        .iter()
        .map(|voided| VoidedRecord {
            target: voided.target.clone(),
            identity: voided.identity.clone(),
            causes: voided
                .causes
                .iter()
                .map(|cause| ApprovalCause {
                    kind: match cause.kind {
                        CauseKind::File => ApprovalCauseKind::File,
                        CauseKind::Binding => ApprovalCauseKind::Binding,
                        CauseKind::Claim => ApprovalCauseKind::Claim,
                        CauseKind::Selection => ApprovalCauseKind::Selection,
                        CauseKind::Toolchain => ApprovalCauseKind::Toolchain,
                    },
                    subject: cause.subject.clone(),
                })
                .collect(),
        })
        .collect()
}
