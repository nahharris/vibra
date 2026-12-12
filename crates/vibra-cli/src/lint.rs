//! `vibra lint [TARGET] [--write]`.
//!
//! `docs/spec/05-tooling.md`, "Command surface", "Versioned envelope and
//! results", and "Command payloads" (`lint`);
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q22, Q40, Q47, Q50.
//!
//! `lint` is the check `check` runs over the same coverage, followed by one
//! plan of every safe fix it offers ([`vibra_workspace::edit::lint`]). The
//! plan goes through the path every edit shares ([`crate::edit::write`]):
//! planned inside the command's hold, decided by the one gate of
//! [`vibra_workspace::edit::apply`], and written with `--write`; without
//! it, the same decisions under a shared hold, stopping before the first
//! move. Its result, its exit, and its pin decision are that path's.
//!
//! - A check that offers no safe fix answers as `check` would, with `plan:
//!   null`, nothing to write, `applied: true`, and the snapshot's revision.
//! - A plan's preview or write answers the verdict of its result, checked
//!   again over the same coverage: the result's diagnostics fill the
//!   envelope, so a fix that clears the only error is `@command.ok`.
//! - `accepted` is `true` exactly when the result is `@command.ok`.
//! - The envelope names the revision of the snapshot read first and states
//!   its approvals as the lint's check decided them.
//! - A refusal by the expected revision and the pin states every one that
//!   does not hold, beside the capture's faults where it took no snapshot.
//! - No write is begun whose largest result, rendered as `lint`'s own
//!   envelope, would not fit the output bound.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;

use vibra_diagnostics::{Diagnostic, DiagnosticCode};
use vibra_schema::{ChangeDocument, CommandOutcome, LintPayload, Payload};
use vibra_workspace::edit::Planned;
use vibra_workspace::edit::apply::{self, Applied, Destinations, Request, Worst};
use vibra_workspace::edit::lint::{Lint, plan_lint};
use vibra_workspace::{Discovery, WorkspaceCapture, WorkspaceCheck};

use crate::args::Invocation;
use crate::check::{outcome, target_operand, undeclared};
use crate::edit::plan::after_texts;
use crate::edit::write::{requested, respond, worst_response};
use crate::render::{Response, approval_records, reach, response_fits};

/// Whether this tool supports the command: the inventory reads it.
pub const SUPPORTED: bool = true;

/// What the planner answers the gate when the check offers no safe fix:
/// nothing to plan. The command never shows it; it answers the check.
const NO_FIX: &str = "the check offers no safe fix";

/// The lint the planner ran on the capture of revision `revision`, and
/// whether it planned.
struct Ran {
    revision: Option<String>,
    lint: Lint,
    planned: bool,
}

/// The response to a well-formed `lint` line.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    let target = match target_operand(invocation) {
        Ok(target) => target,
        Err(refused) => return *refused,
    };
    let expectations = invocation.expectations();
    // The largest result as `lint` answers it: the common path's, with the
    // lint payload (I31, Q58).
    let fits = |worst: &Worst<'_>| {
        worst_response(invocation, worst).is_some_and(|mut response| {
            lint_payload(&mut response);
            response_fits(&response)
        })
    };
    let ran: RefCell<Option<Ran>> = RefCell::new(None);
    let plan = |capture: &WorkspaceCapture| {
        if let Some(reason) = undeclared(target.as_deref(), capture) {
            ran.replace(None);
            return Planned::InvalidInput(reason);
        }
        let (lint, planned) = plan_lint(capture, target.as_deref());
        ran.replace(Some(Ran {
            revision: capture.revision().map(str::to_owned),
            lint,
            planned: planned.is_some(),
        }));
        planned.unwrap_or_else(|| Planned::InvalidInput(NO_FIX.to_owned()))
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
    // The lint of an earlier round, on a capture the answer is not about,
    // is not the command's.
    let ran = ran
        .into_inner()
        .filter(|ran| ran.revision.as_deref() == outcome.capture.revision());
    answer(invocation, outcome, ran)
}

/// The response of `outcome`, with `ran`, the lint the planner ran on its
/// capture.
fn answer(
    invocation: &Invocation,
    outcome: apply::Outcome,
    ran: Option<Ran>,
) -> Response {
    if let (Applied::Unplanned(Planned::InvalidInput(_)), Some(ran)) =
        (&outcome.applied, &ran)
        && !ran.planned
    {
        return unfixed(invocation, &outcome.capture, &ran.lint);
    }
    // The texts the result's diagnostics index: the plan's after the
    // snapshot's.
    let after = match &outcome.applied {
        Applied::Previewed(proposal) => Some(proposal.as_ref()),
        Applied::Applied(written) => Some(&written.proposal),
        _ => None,
    }
    .map(|proposal| {
        let before =
            Response::captured(invocation.globals.format, "lint", &outcome.capture)
                .sources;
        after_texts(&before, proposal)
    });
    // A refusal by the preconditions states them beside the capture's
    // faults, which `lint` reports as `check` does (Q40).
    let unmet = match &outcome.applied {
        Applied::Unmet(unmet) => Some(outcome.capture.faults_with(unmet.clone())),
        _ => None,
    };
    let mut response = respond(invocation, outcome, false);
    if let Some(unmet) = unmet {
        response.diagnostics = unmet;
    }
    if let Some(ran) = &ran {
        if let Some(check) = ran.lint.check()
            && response.workspace_revision.is_some()
        {
            response.approvals = approval_records(check.approvals());
        }
        if let (Some(after), Some(result)) = (after, ran.lint.result()) {
            verdict(&mut response, after, result);
        }
    }
    lint_payload(&mut response);
    response
}

/// `response` answering the verdict of the plan's result: its diagnostics
/// over the texts `after` the plan, and the result and status they fix.
fn verdict(
    response: &mut Response,
    after: BTreeMap<String, String>,
    result: &WorkspaceCheck,
) {
    response.sources = after;
    decided(
        response,
        result.diagnostics().to_vec(),
        result.limits_reached().to_vec(),
    );
}

/// `response` with `diagnostics`, and the result and status a check with
/// them and the limits `reached` has.
fn decided(
    response: &mut Response,
    diagnostics: Vec<Diagnostic>,
    reached: Vec<String>,
) {
    let limit_reached = diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code() == DiagnosticCode::ToolLimitExceeded);
    let (result, status) = outcome(&diagnostics, &[], limit_reached);
    response.result = result;
    response.status = status;
    response.diagnostics = diagnostics;
    reach(response, reached);
}

/// The answer of a check that offers no safe fix: the check's, as `check`
/// over the same coverage gives it, with no plan; nothing was refused and
/// nothing is to be written, so the command is applied and the tree is the
/// snapshot's.
fn unfixed(
    invocation: &Invocation,
    capture: &WorkspaceCapture,
    lint: &Lint,
) -> Response {
    let mut response =
        Response::captured(invocation.globals.format, invocation.line.name(), capture);
    match lint.check() {
        Some(check) => {
            decided(
                &mut response,
                check.diagnostics().to_vec(),
                check.limits_reached().to_vec(),
            );
            response.approvals = approval_records(check.approvals());
        }
        None => decided(
            &mut response,
            capture.diagnostics().to_vec(),
            capture.limits_reached(),
        ),
    }
    response.payload = Payload::Lint(Box::new(LintPayload {
        accepted: response.result == CommandOutcome::Ok,
        plan: None,
        applied: true,
        resulting_revision: capture.revision().map(str::to_owned),
    }));
    response
}

/// The payload of `response` as `lint` carries it: the edit payload's plan
/// and commit fields, with `accepted`; the empty payload of a result that
/// carries the lint payload becomes the payload of no plan. Invalid input
/// and a trap keep the empty payload.
fn lint_payload(response: &mut Response) {
    let accepted = response.result == CommandOutcome::Ok;
    let carries = matches!(
        response.result,
        CommandOutcome::Ok
            | CommandOutcome::Diagnostics
            | CommandOutcome::OperationalFailure
            | CommandOutcome::Unavailable
    );
    response.payload = match std::mem::replace(&mut response.payload, Payload::Empty {})
    {
        Payload::Edit(edit) => Payload::Lint(Box::new(LintPayload {
            accepted,
            plan: edit.plan,
            applied: edit.applied,
            resulting_revision: edit.resulting_revision,
        })),
        Payload::Empty {} if carries => Payload::Lint(Box::new(LintPayload {
            accepted,
            ..LintPayload::default()
        })),
        other => other,
    };
}

/// The human report of a lint: each document of its plan, planned or
/// written, and each approval the plan voids. Its exact wording is not a
/// contract; the diagnostics follow on standard error.
pub(crate) fn write_human<W: Write>(payload: &LintPayload, stdout: &mut W) {
    let Some(plan) = &payload.plan else {
        return;
    };
    for document in &plan.documents {
        let _ = writeln!(
            stdout,
            "{} {} {}",
            if document.written {
                "written"
            } else {
                "planned"
            },
            match document.change {
                ChangeDocument::Changed => "@changed",
                ChangeDocument::Created => "@created",
                ChangeDocument::Removed => "@removed",
            },
            document.path
        );
    }
    for voided in &plan.voids {
        let _ = writeln!(stdout, "voids the approval of {}", voided.target);
    }
}
