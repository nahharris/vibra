//! `vibra check [TARGET] [--feedback]`.
//!
//! `docs/spec/05-tooling.md`, "Command surface": without a target, `check`
//! covers every local target and the `@tests` unit; with one, that target
//! only. A target is an atom, never a path, and one that names no local
//! target is invalid input. A binary target's entry and `effects` list are
//! checked with its unit; one whose recipes the checker does not support
//! yet is `@tool.unavailable` at its `grants` field, and the other targets
//! are still checked. The work is the workspace engine's [`check_snapshot`].
//!
//! "Versioned envelope and results" fixes the status: the result fixes it,
//! except that a reached limit or a bare guard that is not established make
//! it `unknown`, and a disproved bare guard makes it `refuted`.

use std::collections::BTreeMap;

use vibra_diagnostics::{Diagnostic, DiagnosticCode, LineIndex, only_unavailable};
use vibra_schema::{
    CheckPayload, CommandOutcome, ObligationKind, ObligationRecord, Payload,
    SpanDocument, Status,
};
use vibra_workspace::approval::pin;
use vibra_workspace::{
    Discovery, Obligation, WorkspaceCapture, check_snapshot, is_target_atom,
};

use crate::args::Invocation;
use crate::refusal;
use crate::render::{Response, approval_records, reach, status_for};

/// The result and status of a check.
///
/// The result follows the diagnostics: none that is an error is
/// `@command.ok`; errors that are all `@tool.unavailable` are
/// `@command.unavailable`; any other error is `@command.diagnostics`. The
/// status is the result's, except that a refuted obligation makes it
/// `refuted`, and an obligation that is not established or a reached limit
/// makes it `unknown`. An unavailable result stays `unsupported`.
#[must_use]
pub fn outcome(
    diagnostics: &[Diagnostic],
    obligations: &[ObligationRecord],
    limit_reached: bool,
) -> (CommandOutcome, Status) {
    let result = if only_unavailable(diagnostics) {
        CommandOutcome::Unavailable
    } else if diagnostics.iter().any(Diagnostic::is_error) {
        CommandOutcome::Diagnostics
    } else {
        CommandOutcome::Ok
    };
    let has = |status: Status| obligations.iter().any(|record| record.status == status);
    let status = if result == CommandOutcome::Unavailable {
        Status::Unsupported
    } else if has(Status::Refuted) {
        Status::Refuted
    } else if has(Status::Unknown) || limit_reached {
        Status::Unknown
    } else {
        status_for(result)
    };
    (result, status)
}

fn checked(
    response: &mut Response,
    diagnostics: Vec<Diagnostic>,
    obligations: Vec<ObligationRecord>,
) {
    let limit_reached = diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code() == DiagnosticCode::ToolLimitExceeded);
    let (result, status) = outcome(&diagnostics, &obligations, limit_reached);
    response.result = result;
    response.status = status;
    response.diagnostics = diagnostics;
    response.payload = Payload::Check(CheckPayload {
        accepted: result == CommandOutcome::Ok,
        obligations,
    });
}

/// The obligation records of `obligations`, whose spans are rendered over
/// the source texts `sources`, by source identity.
pub(crate) fn records(
    obligations: &[Obligation],
    sources: &BTreeMap<String, String>,
) -> Vec<ObligationRecord> {
    obligations
        .iter()
        .filter_map(|obligation| {
            let kind = match obligation.kind().atom() {
                "requires" => ObligationKind::Requires,
                "ensures" => ObligationKind::Ensures,
                "where" => ObligationKind::Where,
                _ => return None,
            };
            let status = match obligation.status().atom() {
                "passed" => Status::Passed,
                "refuted" => Status::Refuted,
                "unknown" => Status::Unknown,
                _ => Status::Unsupported,
            };
            let text = sources
                .get(obligation.source_id())
                .map_or("", String::as_str);
            Some(ObligationRecord {
                kind,
                declaration: obligation.declaration().to_owned(),
                predicate_identity: obligation.predicate().to_owned(),
                source: SpanDocument::render(
                    obligation.span(),
                    &LineIndex::new(text),
                    Some(obligation.source_id()),
                ),
                status,
                rule_ids: obligation.rules().to_vec(),
                dependencies: obligation.dependencies().to_vec(),
                counterexample: obligation.counterexample().map(str::to_owned),
            })
        })
        .collect()
}

/// Captures the workspace of `invocation` as a reading command does: its
/// packages are held, shared, from before the first read until the capture
/// is complete, and released then, before anything is checked or run
/// (`docs/roadmap/v0.0.2/m3/spec-questions.md`, Q56).
pub(crate) fn capture(invocation: &Invocation) -> WorkspaceCapture {
    WorkspaceCapture::capture(&invocation.globals.workspace, Discovery::Search)
}

/// The target the first operand of `invocation` names, if it has one, and
/// the capture of the workspace.
///
/// # Errors
///
/// The refusal of an operand that is not a target atom, or of a target the
/// captured project does not declare.
pub(crate) fn captured_target(
    invocation: &Invocation,
) -> Result<(Option<String>, WorkspaceCapture), Box<Response>> {
    let target = target_operand(invocation)?;
    let capture = capture(invocation);
    if let Some(reason) = undeclared(target.as_deref(), &capture) {
        return Err(Box::new(refusal(
            invocation.globals.format,
            invocation.line.name(),
            &reason,
        )));
    }
    Ok((target, capture))
}

/// What `check`, `test`, and `run` report on `capture` when it took no
/// snapshot: its faults and every precondition of the line that cannot hold
/// there, since a pin is never current where no snapshot was taken
/// ([`pin::preconditions`]), in the envelope's order.
pub(crate) fn capture_faults(
    invocation: &Invocation,
    capture: &WorkspaceCapture,
) -> Vec<Diagnostic> {
    let unmet = pin::preconditions(
        &invocation.expectations(),
        capture.revision(),
        capture.snapshot(),
        &[],
        None,
    )
    .err()
    .unwrap_or_default();
    capture.faults_with(unmet)
}

/// The target the first operand of `invocation` names, if it has one,
/// decided before anything is read.
///
/// # Errors
///
/// The refusal of an operand that is not a target atom.
pub(crate) fn target_operand(
    invocation: &Invocation,
) -> Result<Option<String>, Box<Response>> {
    match invocation.operands.first() {
        None => Ok(None),
        Some(operand) => match operand.to_str().filter(|text| is_target_atom(text)) {
            Some(text) => Ok(Some(text.to_owned())),
            None => Err(Box::new(refusal(
                invocation.globals.format,
                invocation.line.name(),
                &format!(
                    "`{}` is not a target: a target is an atom such as `@app`",
                    operand.to_string_lossy()
                ),
            ))),
        },
    }
}

/// Why `target` is refused on `capture`: it names no target the captured
/// project declares. `None` with no target, no captured project, or a
/// declared target.
pub(crate) fn undeclared(
    target: Option<&str>,
    capture: &WorkspaceCapture,
) -> Option<String> {
    let (target, project) = (target?, capture.project()?);
    let declared = project
        .project()
        .targets()
        .iter()
        .any(|declared| declared.name() == target);
    (!declared).then(|| format!("`{target}` names no local target"))
}

/// Whether this tool supports the command: the inventory reads it.
pub const SUPPORTED: bool = true;

/// The response to a well-formed `check` line.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    let (target, capture) = match captured_target(invocation) {
        Ok(captured) => captured,
        Err(refused) => return *refused,
    };
    let mut response =
        Response::captured(invocation.globals.format, invocation.line.name(), &capture);
    let Some(snapshot) = capture.snapshot() else {
        checked(
            &mut response,
            capture_faults(invocation, &capture),
            Vec::new(),
        );
        reach(&mut response, capture.limits_reached());
        return response;
    };
    let check = if invocation
        .options
        .iter()
        .any(|(key, _)| *key == "--feedback")
    {
        vibra_workspace::check_feedback(
            snapshot,
            target.as_deref(),
            &invocation.expectations(),
        )
    } else {
        check_snapshot(snapshot, target.as_deref(), &invocation.expectations())
    };
    let obligations = check
        .check()
        .map(|result| records(result.obligations(), &response.sources))
        .unwrap_or_default();
    checked(&mut response, check.diagnostics().to_vec(), obligations);
    reach(&mut response, check.limits_reached().to_vec());
    response.approvals = approval_records(check.approvals());
    if response.result == CommandOutcome::Ok {
        response.notice = Some("check passed".to_owned());
    }
    response
}

#[cfg(test)]
mod tests {
    use vibra_diagnostics::ByteSpan;

    use super::*;

    fn obligation(status: Status) -> ObligationRecord {
        ObligationRecord {
            kind: ObligationKind::Requires,
            declaration: "sha256:00".to_owned(),
            predicate_identity: "sha256:01".to_owned(),
            source: SpanDocument::render(
                ByteSpan::new(0, 1),
                &LineIndex::new("x"),
                Some("src/app/main.vib"),
            ),
            status,
            rule_ids: Vec::new(),
            dependencies: Vec::new(),
            counterexample: None,
        }
    }

    fn error(code: DiagnosticCode) -> Diagnostic {
        Diagnostic::new(code, ByteSpan::new(0, 1), "fault")
    }

    #[test]
    fn the_status_mapping_covers_the_four_statuses() {
        assert_eq!(
            outcome(&[], &[obligation(Status::Passed)], false),
            (CommandOutcome::Ok, Status::Passed)
        );
        assert_eq!(
            outcome(
                &[error(DiagnosticCode::TypeMismatch)],
                &[obligation(Status::Refuted), obligation(Status::Unknown)],
                false
            ),
            (CommandOutcome::Diagnostics, Status::Refuted)
        );
        assert_eq!(
            outcome(
                &[error(DiagnosticCode::TypeMismatch)],
                &[obligation(Status::Passed), obligation(Status::Unknown)],
                false
            ),
            (CommandOutcome::Diagnostics, Status::Unknown)
        );
        assert_eq!(
            outcome(&[error(DiagnosticCode::ToolLimitExceeded)], &[], true),
            (CommandOutcome::Diagnostics, Status::Unknown)
        );
        assert_eq!(
            outcome(&[error(DiagnosticCode::ToolUnavailable)], &[], false),
            (CommandOutcome::Unavailable, Status::Unsupported)
        );
        assert_eq!(
            outcome(&[error(DiagnosticCode::TypeMismatch)], &[], false),
            (CommandOutcome::Diagnostics, Status::Refuted)
        );
        assert_eq!(
            outcome(
                &[
                    error(DiagnosticCode::ToolUnavailable),
                    error(DiagnosticCode::TypeMismatch)
                ],
                &[],
                false
            ),
            (CommandOutcome::Diagnostics, Status::Refuted)
        );
    }
}
