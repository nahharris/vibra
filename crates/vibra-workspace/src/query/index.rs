//! The `index` member. Step 33 fills it; until then it is unavailable.

use super::{Member, QueryOptions, Resolved};
use crate::format_plan::WorkspaceCapture;

/// The `index` member.
#[must_use]
pub fn index(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}
