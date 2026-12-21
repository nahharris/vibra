//! The `interpret` operation under `interpreterV2`.
//!
//! `docs/spec/07-diagnostics-and-conformance.md`, "Case operations and
//! inputs": an `interpret` case has one source, checked as the only module
//! of a one-module library workspace (`docs/spec/05-tooling.md`, "One source
//! alone"). An accepted source runs from the function its `entry` names
//! in the reference interpreter, and the case observes the
//! `@value.v2` document of the result. A run that ends with a host event
//! establishes no result: its verdict is `unknown`, and it observes the
//! event and its diagnostic. A run that ends in a trap is `unknown`, and
//! the case observes the trap's diagnostic by its code, its level and its
//! origin, and no result.

use vibra_diagnostics::{Diagnostic, DiagnosticCode, only_unavailable};
use vibra_interp::{MemoryBudget, RuntimeError};
use vibra_ir::SourceOrigin;
use vibra_types::interpret;

use crate::corpus::Case;
use crate::manifest::Verdict;
use crate::profile::{
    CaseObservation, ConformanceOperation, HandlerError, ProfileHandler,
};

/// The memory budget every `interpret` case runs under.
pub const INTERPRET_BUDGET: MemoryBudget = MemoryBudget::DEFAULT;

/// The verdict of a check with the diagnostics `diagnostics`: `unsupported`
/// when every error is `@tool.unavailable`; otherwise `unknown` when a bare`
/// guard is not established or a tool limit was reached, which
/// `docs/spec/05-tooling.md`, "Versioned envelope and results", makes the
/// status `unknown`; `refuted` for any other error; `accepted` otherwise.
pub(crate) fn check_verdict(diagnostics: &[Diagnostic]) -> Verdict {
    let mut errors = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.is_error())
        .peekable();
    if errors.peek().is_none() {
        Verdict::Accepted
    } else if only_unavailable(diagnostics) {
        Verdict::Unsupported
    } else if errors.any(|diagnostic| {
        matches!(
            diagnostic.code(),
            DiagnosticCode::ContractUnproved | DiagnosticCode::ToolLimitExceeded
        )
    }) {
        Verdict::Unknown
    } else {
        Verdict::Refuted
    }
}

/// What is wrong with a run of an `interpret` case that ended with `code`,
/// which is no result and no host event: no executor's handler observes it.
pub(crate) fn unobserved_ending(code: DiagnosticCode) -> String {
    format!(
        "the run ended with {}, which this handler does not observe yet",
        code.as_atom()
    )
}

/// The diagnostic of a root whose result `error` says cannot be shown
/// (`docs/spec/07-diagnostics-and-conformance.md`, "Case operations and
/// inputs"): `@tool.unsupportedValue` at `origin`, where the root function
/// was declared. The run returned, so the case keeps the verdict of its check
/// and observes no document.
pub(crate) fn unshowable(error: &RuntimeError, origin: &SourceOrigin) -> Diagnostic {
    let message = error.diagnostic().message().to_owned();
    Diagnostic::new(error.code(), origin.span(), message)
        .with_source_id(origin.source_id())
}

/// Observes one interpretation of an `interpret` case: the check, then the
/// run when the check accepted the source and it has an entry.
///
/// # Errors
///
/// [`HandlerError`] when a run that returned has no root function, and when
/// the run ended in a way this handler does not observe.
pub fn observe_interpretation(
    outcome: &vibra_types::Interpretation,
) -> Result<CaseObservation, HandlerError> {
    let check = &outcome.check;
    let mut observation = CaseObservation::new(check_verdict(check.diagnostics()));
    observation.diagnostics = check.diagnostics().to_vec();
    match &outcome.run {
        None if check.interpret_refusal().is_some() => {
            observation.verdict = Verdict::Refuted
        }
        None => {}
        Some(Ok(execution)) => observation.result = Some(execution.canonical.clone()),
        Some(Err(error)) if error.is_host_event() => {
            observation.verdict = Verdict::Unknown;
            observation.host_event = Some(error.code());
            observation.diagnostics.push(error.diagnostic());
        }
        Some(Err(error)) if error.code() == DiagnosticCode::ToolUnsupportedValue => {
            let root = check
                .module_set()
                .zip(outcome.root)
                .and_then(|(set, root)| set.functions().get(root))
                .ok_or_else(|| {
                    HandlerError::new("a run that returned has a root function")
                })?;
            observation
                .diagnostics
                .push(unshowable(error, &root.origin));
        }
        Some(Err(error)) if error.trap().is_some() => {
            observation.verdict = Verdict::Unknown;
            observation.diagnostics.push(error.diagnostic());
        }
        Some(Err(error)) => {
            return Err(HandlerError::new(unobserved_ending(error.code())));
        }
    }
    Ok(observation)
}

/// The root an `interpret` case names under `inputs`, which the loader holds
/// to its source.
///
/// # Errors
///
/// [`HandlerError`] for a case that names none.
pub fn case_entry(case: &Case) -> Result<&str, HandlerError> {
    case.manifest()
        .inputs
        .entry
        .as_deref()
        .ok_or_else(|| HandlerError::new("an interpret case names its entry"))
}

/// The `interpret` handler: checks the case's source and runs it.
#[derive(Clone, Copy, Debug, Default)]
pub struct InterpretHandler;

impl ProfileHandler for InterpretHandler {
    fn can_run(&self, case: &Case) -> bool {
        case.manifest().operation == ConformanceOperation::Interpret
    }

    fn run(&self, case: &Case) -> Result<CaseObservation, HandlerError> {
        let source_id = case.manifest().inputs.source.as_deref().ok_or_else(|| {
            HandlerError::new("an interpret case declares one source")
        })?;
        let source = case.read_file(source_id)?;
        let outcome =
            interpret(source_id, &source, case_entry(case)?, INTERPRET_BUDGET)
                .map_err(|error| HandlerError::new(error.to_string()))?;
        observe_interpretation(&outcome)
    }
}
