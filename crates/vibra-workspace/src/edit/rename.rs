//! The planner of `rename`. Step 30 fills it; until then it answers
//! unavailable.

use super::{OperationKind, Planned, Request};

/// The planner of `rename`.
#[must_use]
pub fn plan(request: &Request<'_>) -> Planned {
    Planned::unavailable(request, OperationKind::Rename)
}
