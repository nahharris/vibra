//! The planner of `imports`. Step 31 fills it; until then it answers
//! unavailable.

use super::{OperationKind, Planned, Request};

/// The planner of `imports`.
#[must_use]
pub fn plan(request: &Request<'_>) -> Planned {
    Planned::unavailable(request, OperationKind::Imports)
}
