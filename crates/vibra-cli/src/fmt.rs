//! `vibra fmt PATH [--write]`.
//!
//! `docs/spec/05-tooling.md`, "Formatting": the extension selects the
//! grammar, the path is confined beneath the workspace root, and a preview
//! is the default. The work is the workspace engine's [`plan_format`]; this
//! module maps the plan to the envelope. A preview holds the packages of the
//! capture and the file's own package, the nearest `project.vibon` above it,
//! shared, while it reads (Q56). `--write` computes the plan inside the
//! writer's hold and commits it through `vibra_workspace::edit::apply` as a
//! one-document plan whose destination is a module, a project file, or a
//! syntax-only file of a held package (Q63), only when the text changed and
//! no error diagnostic is present; its outcome follows the result matrix of
//! a write (Q50), `written` and `durable` the commit indicator and the
//! durability statement of its one document (Q47).

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use vibra_diagnostics::{Diagnostic, DiagnosticCode};
use vibra_schema::{
    ApprovalCause, ApprovalCauseKind, CommandOutcome, FmtPayload, Payload, VoidedRecord,
};
use vibra_workspace::approval::CauseKind;
use vibra_workspace::edit::apply::{self, Applied, Destinations, Request, Worst};
use vibra_workspace::edit::coordination::{ROUNDS, Released};
use vibra_workspace::edit::plan::Voided;
use vibra_workspace::edit::{Planned, Proposal};
use vibra_workspace::{
    Discovery, FormatPlan, InvalidPath, Mode, WorkspaceCapture, format_mode,
    plan_format,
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
    if crate::edit::write::requested(invocation) {
        write(invocation, path)
    } else {
        preview(invocation, path)
    }
}

/// The package of `path` beneath `workspace`: the directory of the nearest
/// `project.vibon` above the file, when there is one.
fn own_package(workspace: &Path, path: &str) -> Option<PathBuf> {
    let file = workspace.join(path);
    file.ancestors()
        .skip(1)
        .find(|directory| directory.join("project.vibon").is_file())
        .and_then(|directory| std::fs::canonicalize(directory).ok())
}

/// The preview: the plan computed under a shared hold of the capture's
/// packages and the file's own package, released once the file was read,
/// begun again when a writer started in the interval.
fn preview(invocation: &Invocation, path: &str) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    let workspace = &invocation.globals.workspace;
    let also = own_package(workspace, path).into_iter().collect::<Vec<_>>();
    let mut tries = 0;
    let planned = loop {
        let (capture, hold) = WorkspaceCapture::capture_holding_also(
            workspace,
            Discovery::Search,
            Mode::Shared,
            &also,
        );
        if hold.is_none() && is_busy(&capture) {
            return busy(invocation, path, capture.diagnostics().to_vec());
        }
        let planned =
            plan_format(workspace, &capture, path, &invocation.expectations());
        let retry = hold.is_some_and(|hold| hold.finish() == Released::Retry);
        if retry && tries < ROUNDS {
            tries += 1;
            continue;
        }
        break planned;
    };
    match planned {
        Ok(plan) => unwritten(invocation, &plan, None),
        Err(invalid) => refusal(format, name, &invalid),
    }
}

/// Whether the capture was refused its hold.
fn is_busy(capture: &WorkspaceCapture) -> bool {
    capture.diagnostics().iter().any(|diagnostic| {
        matches!(
            diagnostic.code(),
            DiagnosticCode::ProjectBusy | DiagnosticCode::ProjectIoError
        ) && diagnostic.source_id().is_none_or(|source| {
            source.ends_with(vibra_workspace::edit::coordination::COORDINATION)
        })
    })
}

/// A command refused its hold: nothing was read, no revision.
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
        }),
    );
    response.diagnostics = diagnostics;
    response
}

/// The response of a plan nothing was written for: a preview, or a write
/// whose plan has nothing to write or an error that prevents writing;
/// `refusal`, when given, is the write's refusal before its move.
fn unwritten(
    invocation: &Invocation,
    plan: &FormatPlan,
    refusal: Option<(CommandOutcome, Diagnostic)>,
) -> Response {
    let mut diagnostics = plan.diagnostics().to_vec();
    let result = match refusal {
        Some((result, diagnostic)) => {
            diagnostics.push(diagnostic);
            result
        }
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

/// `fmt --write`: the plan computed inside the writer's hold and committed
/// as a one-document plan.
fn write(invocation: &Invocation, path: &str) -> Response {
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
    let outcome = apply::publish_source(&Request {
        workspace,
        discovery: Discovery::Search,
        expectations: &expectations,
        destinations: Destinations::SyntaxOnly,
        fits: &fits,
        plan: &plan,
    });
    let planned = computed.into_inner();
    let format_plan = match (&outcome.applied, planned) {
        (Applied::Blocked(diagnostics), _) => {
            return busy(invocation, path, diagnostics.clone());
        }
        (Applied::Killed, _) => {
            let mut killed =
                Response::new(format, name, CommandOutcome::Trap, Payload::Empty {});
            killed.notice = Some("the write was ended by a test hook".to_owned());
            return killed;
        }
        (Applied::Invalid(reason), _) => return refusal(format, name, reason),
        (_, Some(Err(invalid))) => return refusal(format, name, &invalid),
        (_, Some(Ok(plan))) => plan,
        (_, None) => return refusal(format, name, &"the workspace has no project"),
    };
    let mut response = written_or_refused(invocation, &format_plan, outcome.applied);
    // A span of another document indexes the bytes the capture read.
    for (source, text) in Response::captured(format, name, &outcome.capture).sources {
        response.sources.entry(source).or_insert(text);
    }
    response
}

/// The response of the outcome `applied` of the write of `format_plan`.
fn written_or_refused(
    invocation: &Invocation,
    format_plan: &FormatPlan,
    applied: Applied,
) -> Response {
    let refused = |result: CommandOutcome, diagnostic: Diagnostic| {
        unwritten(invocation, format_plan, Some((result, diagnostic)))
    };
    match applied {
        Applied::Unplanned(_) => unwritten(invocation, format_plan, None),
        Applied::Exhausted(_) => {
            let mut response = unwritten(invocation, format_plan, None);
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
            response.approvals = approval_records(&written.approvals);
            response.notice = Some(format!(
                "{} was written; its durability is not established",
                format_plan.path()
            ));
            response
        }
        Applied::Applied(written) => {
            let mut response =
                written_response(invocation, format_plan, &written.proposal);
            response.approvals = approval_records(&written.approvals);
            response.notice = Some(format!("formatted {}", format_plan.path()));
            response
        }
        Applied::Blocked(_) | Applied::Invalid(_) | Applied::Killed => {
            unwritten(invocation, format_plan, None)
        }
    }
}

/// The response of a write that moved the document: its bits from the plan,
/// no text, and the approvals it voids.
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
        }),
    );
    response.workspace_revision = plan.revision().map(str::to_owned);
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
/// failure record, and the approval states of both captures (Q58).
fn worst_fits(invocation: &Invocation, plan: &FormatPlan, worst: &Worst<'_>) -> bool {
    let mut response = unwritten(
        invocation,
        plan,
        Some((CommandOutcome::OperationalFailure, worst.failure.clone())),
    );
    response.payload = Payload::Fmt(FmtPayload {
        path: plan.path().to_owned(),
        changed: plan.changed(),
        written: false,
        durable: false,
        text: plan.text().map(str::to_owned),
        voids: voided_records(&worst.proposal.plan.voids),
    });
    response.approvals = worst
        .approvals
        .iter()
        .flat_map(|states| approval_records(states))
        .collect();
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
