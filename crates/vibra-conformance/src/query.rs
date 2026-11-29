//! The `query` operation under `toolingV2`.
//!
//! `docs/spec/07-diagnostics-and-conformance.md`, "Case operations and
//! inputs": a `query` case names a captured tree, a `subject`, and its
//! `include` and `expand` options, and its expectation `query` is the VIBON
//! projection of the payload ([`crate::projection`]). The `query` command is
//! outside this release, so the handler answers every case unavailable; step
//! 09 runs the engine and projects its result.

use crate::corpus::Case;
use crate::profile::{
    CaseObservation, ConformanceOperation, HandlerError, ProfileHandler,
};

/// The `query` handler: unavailable until the command is supported.
#[derive(Clone, Copy, Debug, Default)]
pub struct QueryHandler;

impl ProfileHandler for QueryHandler {
    fn can_run(&self, case: &Case) -> bool {
        case.manifest().operation == ConformanceOperation::Query
    }

    fn run(&self, case: &Case) -> Result<CaseObservation, HandlerError> {
        Err(HandlerError::unavailable(format!(
            "the `query` operation is not available in this release: case `{}`",
            case.manifest().id
        )))
    }
}
