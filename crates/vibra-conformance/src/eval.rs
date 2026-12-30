//! The `eval` operation under `interpreterV2`.
//!
//! `docs/spec/07-diagnostics-and-conformance.md`, "Case operations and
//! inputs": an `eval` case names a confined tree, a `subject`, and its
//! `arguments`, each a `@value.v2` document, and its expectation `eval` is a
//! `@value.v2` document, compared as its decoded value
//! (`docs/roadmap/v0.0.2/m3/spec-questions.md`, Q31). The handler captures
//! the tree as a project root, reads each argument file, and runs the
//! workspace engine's [`vibra_workspace::eval::eval`], the one `vibra eval`
//! runs.
//!
//! A shown result is accepted with its `@value.v2` text, the expectation
//! `eval`; a result that cannot be shown is accepted with the observation
//! error record of a test record, the expectation `observationError`. Each
//! is compared as a decoded value, so a case that expects one fails on the
//! other. A workspace that does not check and a
//! refuted bare `requires` are refuted with their diagnostics; a reached
//! limit is unknown with its diagnostic; memory exhaustion is unknown with
//! the host event `@runtime.memoryExhausted`; a subject or an argument that
//! is not one is refuted with no diagnostic, as invalid input is.

use vibra_diagnostics::DiagnosticCode;
use vibra_workspace::eval::{EVAL_LIMITS, EvalOutcome, EvalRequest, eval};
use vibra_workspace::{Discovery, Expectations, WorkspaceCapture};

use crate::corpus::Case;
use crate::manifest::Verdict;
use crate::profile::{
    CaseObservation, ConformanceOperation, HandlerError, ProfileHandler,
};

/// The observation error record of a test record
/// (`docs/spec/07-diagnostics-and-conformance.md`, "Persistent
/// observations"): `code: @tool.unsupportedValue`, and `typeInfo`, the
/// static type of the result that could not be shown, when it has an
/// encoding.
fn observation_error(value_type: Option<String>) -> String {
    let type_info = value_type
        .map(|encoded| format!(" typeInfo = {encoded}"))
        .unwrap_or_default();
    format!(
        "{{code = {}{type_info}}}",
        DiagnosticCode::ToolUnsupportedValue.as_atom()
    )
}

/// The `eval` handler: captures the declared tree and evaluates the
/// declared subject on the declared arguments.
#[derive(Clone, Copy, Debug, Default)]
pub struct EvalHandler;

impl ProfileHandler for EvalHandler {
    fn can_run(&self, case: &Case) -> bool {
        case.manifest().operation == ConformanceOperation::Eval
    }

    fn run(&self, case: &Case) -> Result<CaseObservation, HandlerError> {
        let inputs = &case.manifest().inputs;
        let subject = inputs
            .subject
            .as_deref()
            .ok_or_else(|| HandlerError::new("an eval case declares its subject"))?;
        let arguments = inputs
            .arguments
            .iter()
            .map(|file| case.read_file(file))
            .collect::<Result<Vec<_>, _>>()?;
        let directory = case.tree()?;
        let capture = WorkspaceCapture::capture(&directory, Discovery::Exact);
        let expectations = Expectations::default();
        let request = EvalRequest {
            subject,
            arguments: &arguments,
            expectations: &expectations,
        };
        Ok(match eval(&capture, &request, EVAL_LIMITS).outcome {
            EvalOutcome::Value { value, .. } => {
                let mut observation = CaseObservation::new(Verdict::Accepted);
                observation.eval = Some(value);
                observation
            }
            EvalOutcome::Unobservable { value_type, .. } => {
                let mut observation = CaseObservation::new(Verdict::Accepted);
                observation.observation_error = Some(observation_error(value_type));
                observation
            }
            EvalOutcome::Diagnostics {
                diagnostics,
                unknown,
                ..
            } => {
                let verdict = if unknown {
                    Verdict::Unknown
                } else {
                    Verdict::Refuted
                };
                let mut observation = CaseObservation::new(verdict);
                observation.diagnostics = diagnostics;
                observation
            }
            EvalOutcome::Unavailable(diagnostics) => {
                let mut observation = CaseObservation::new(Verdict::Unsupported);
                observation.diagnostics = diagnostics;
                observation
            }
            EvalOutcome::MemoryExhausted(diagnostic) => {
                let mut observation = CaseObservation::new(Verdict::Unknown);
                observation.host_event = Some(diagnostic.code());
                observation.diagnostics = vec![diagnostic];
                observation
            }
            EvalOutcome::InvalidInput(_) => CaseObservation::new(Verdict::Refuted),
            EvalOutcome::Trap(diagnostic) => {
                return Err(HandlerError::new(format!(
                    "the evaluation ended with {}, which this handler does not observe",
                    diagnostic.code().as_atom()
                )));
            }
        })
    }
}
