//! `vibra eval SUBJECT [--arg VIBON]...`.
//!
//! `docs/spec/05-tooling.md`, "Program arguments, execution and evaluation"
//! and "Limits"; `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q23 to Q26. The
//! subject and its arguments are answered by the workspace engine's
//! [`vibra_workspace::eval::eval`] over one capture taken for this command
//! alone. Each `--arg` is one `@value.v2` document, in parameter order. A
//! result that is shown or that cannot be shown is `@command.ok`; a workspace
//! that does not check, a refuted or stopped bare `requires`, and a reached
//! reduction limit are `@command.diagnostics` with the empty payload; memory
//! exhaustion is `@command.operationalFailure`; a subject or an argument that
//! is not one is invalid input.

use std::io::Write;

use vibra_schema::{
    CommandOutcome, EvalPayload, ObservationError, ObservationErrorCode, Payload,
    QueryIdentity, Status,
};
use vibra_workspace::Expectations;
use vibra_workspace::eval::{EVAL_LIMITS, EvalOutcome, EvalRequest, MEMORY, eval};
use vibra_workspace::query::Identity;

use crate::args::Invocation;
use crate::check::capture;
use crate::refusal;
use crate::render::{Response, approval_records, reach, status_for};

/// Whether this tool supports the command: the inventory reads it.
pub const SUPPORTED: bool = true;

/// The response to a well-formed `eval` line.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    let Some(subject) = invocation
        .operands
        .first()
        .and_then(|operand| operand.to_str())
    else {
        return refusal(format, name, &"the subject is not UTF-8");
    };
    let mut arguments = Vec::new();
    for (option, value) in &invocation.options {
        let Some(text) = value.as_ref().and_then(|value| value.to_str()) else {
            return refusal(
                format,
                name,
                &format!("the value of `{option}` is not UTF-8"),
            );
        };
        arguments.push(text.to_owned());
    }
    let capture = capture(invocation);
    let expectations = Expectations::default();
    let request = EvalRequest {
        subject,
        arguments: &arguments,
        expectations: &expectations,
    };
    let result = eval(&capture, &request, EVAL_LIMITS);
    let mut response = Response::captured(format, name.clone(), &capture);
    response.workspace_revision.clone_from(&result.revision);
    // An answer from the checked snapshot states its approvals.
    response.approvals = approval_records(&result.approvals);
    let end = |response: &mut Response, outcome: CommandOutcome| {
        response.result = outcome;
        response.status = status_for(outcome);
    };
    match result.outcome {
        EvalOutcome::Value { subject, value } => {
            response.payload = Payload::Eval(Box::new(EvalPayload {
                subject: Some(identity(subject)),
                value: Some(value),
                observation_error: None,
            }));
        }
        EvalOutcome::Unobservable {
            subject,
            value_type,
        } => {
            response.payload = Payload::Eval(Box::new(EvalPayload {
                subject: Some(identity(subject)),
                value: None,
                observation_error: Some(ObservationError {
                    code: ObservationErrorCode::UnsupportedValue,
                    value_type,
                    origin: None,
                }),
            }));
        }
        EvalOutcome::Diagnostics {
            diagnostics,
            reached,
            unknown,
        } => {
            end(&mut response, CommandOutcome::Diagnostics);
            response.diagnostics = diagnostics;
            if unknown {
                response.status = Status::Unknown;
            }
            reach(&mut response, reached);
        }
        EvalOutcome::Unavailable(diagnostics) => {
            end(&mut response, CommandOutcome::Unavailable);
            response.diagnostics = diagnostics;
        }
        EvalOutcome::MemoryExhausted(diagnostic) => {
            end(&mut response, CommandOutcome::OperationalFailure);
            response.diagnostics = vec![diagnostic];
            reach(&mut response, vec![MEMORY.to_owned()]);
        }
        EvalOutcome::Trap(diagnostic) => {
            end(&mut response, CommandOutcome::Trap);
            response.diagnostics = vec![diagnostic];
        }
        EvalOutcome::InvalidInput(reason) => return refusal(format, name, &reason),
    }
    response
}

/// The envelope record of the subject's identity.
fn identity(subject: Identity) -> QueryIdentity {
    QueryIdentity {
        kind: subject.kind,
        canonical: subject.canonical,
    }
}

/// The human report of an evaluation: the subject's identity, then the
/// value or the observation error. Its exact wording is not a contract.
pub(crate) fn write_human<W: Write>(payload: &EvalPayload, stdout: &mut W) {
    if let Some(subject) = &payload.subject {
        let _ = writeln!(stdout, "{} {}", subject.kind, subject.canonical);
    }
    if let Some(value) = &payload.value {
        let _ = writeln!(stdout, "{value}");
    }
    if let Some(error) = &payload.observation_error {
        let _ = writeln!(
            stdout,
            "@tool.unsupportedValue: the result of type {} cannot be shown",
            error.value_type.as_deref().unwrap_or("unknown")
        );
    }
}
