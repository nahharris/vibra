//! The `eval` operation under `interpreterV2`.
//!
//! `docs/spec/07-diagnostics-and-conformance.md`, "Case operations and
//! inputs": an `eval` case names a confined tree, a `subject`, and its
//! `arguments`, each a `@value.v2` document, and its expectation `eval` is a
//! `@value.v2` document. The `eval` command is outside this release, so the
//! handler answers every case unavailable; step 15 runs the evaluation.

use crate::corpus::Case;
use crate::profile::{
    CaseObservation, ConformanceOperation, HandlerError, ProfileHandler,
};

/// The `eval` handler: unavailable until the command is supported.
#[derive(Clone, Copy, Debug, Default)]
pub struct EvalHandler;

impl ProfileHandler for EvalHandler {
    fn can_run(&self, case: &Case) -> bool {
        case.manifest().operation == ConformanceOperation::Eval
    }

    fn run(&self, case: &Case) -> Result<CaseObservation, HandlerError> {
        Err(HandlerError::unavailable(format!(
            "the `eval` operation is not available in this release: case `{}`",
            case.manifest().id
        )))
    }
}
