//! The planner of `fix`. Step 32 fills it; until then it answers
//! unavailable.

use super::{OperationKind, Planned, Request};

/// The planner of `fix`.
#[must_use]
pub fn plan(request: &Request<'_>) -> Planned {
    Planned::unavailable(request, OperationKind::Fix)
}
