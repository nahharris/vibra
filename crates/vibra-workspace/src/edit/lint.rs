//! The planner of `format`, the operation `lint --write` and a plan's
//! formatting use. Step 34 fills it; until then it answers unavailable.

use super::{OperationKind, Planned, Request};

/// The planner of `format`.
#[must_use]
pub fn plan(request: &Request<'_>) -> Planned {
    Planned::unavailable(request, OperationKind::Format)
}
