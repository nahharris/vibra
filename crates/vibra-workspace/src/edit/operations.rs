//! The planners of `replace`, `insert`, and `remove`. Step 17 fills them;
//! until then each answers unavailable.

use super::{OperationKind, Planned, Request};

/// The planner of `replace`.
#[must_use]
pub fn replace(request: &Request<'_>) -> Planned {
    Planned::unavailable(request, OperationKind::Replace)
}

/// The planner of `insert`.
#[must_use]
pub fn insert(request: &Request<'_>) -> Planned {
    Planned::unavailable(request, OperationKind::Insert)
}

/// The planner of `remove`.
#[must_use]
pub fn remove(request: &Request<'_>) -> Planned {
    Planned::unavailable(request, OperationKind::Remove)
}
