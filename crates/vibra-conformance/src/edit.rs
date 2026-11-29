//! The `edit` operation under `toolingV2`.
//!
//! `docs/spec/07-diagnostics-and-conformance.md`, "Case operations and
//! inputs": an `edit` case names a captured tree and `operations`, one file
//! holding the VIBON operation list, and its expectation `edit` is the VIBON
//! projection of the `edit` payload, previewed. Every operation is planned
//! through the operation table of `vibra_workspace::edit` ([`answer`]); the
//! operation list is decoded from step 11, so until then the handler answers
//! every case unavailable.

use vibra_workspace::WorkspaceCapture;
use vibra_workspace::edit::{Operation, Planned, plan};

use crate::corpus::Case;
use crate::profile::{
    CaseObservation, ConformanceOperation, HandlerError, ProfileHandler,
};

/// The `edit` handler: unavailable until the operation list is decoded and
/// its operations are planned.
#[derive(Clone, Copy, Debug, Default)]
pub struct EditHandler;

impl ProfileHandler for EditHandler {
    fn can_run(&self, case: &Case) -> bool {
        case.manifest().operation == ConformanceOperation::Edit
    }

    fn run(&self, case: &Case) -> Result<CaseObservation, HandlerError> {
        Err(HandlerError::unavailable(format!(
            "the `edit` operation list is not decoded in this release: case `{}`",
            case.manifest().id
        )))
    }
}

/// The handler's answer for `operations` planned against `capture` through
/// the operation table: an unavailable operation is the unavailable answer
/// with its diagnostic's message.
///
/// # Errors
///
/// Every answer is an error until a planner returns a plan: the
/// unavailable answer of the first operation that is not planned, or of an
/// empty list.
pub fn answer(
    capture: &WorkspaceCapture,
    operations: &[Operation],
) -> Result<CaseObservation, HandlerError> {
    match plan(capture, operations) {
        Some(Planned::Unavailable(diagnostic)) => {
            Err(HandlerError::unavailable(diagnostic.message().to_owned()))
        }
        None => Err(HandlerError::unavailable("the operation list is empty")),
    }
}
