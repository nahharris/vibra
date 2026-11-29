//! The structural record of a position, the `syntax` member. Step 10 fills
//! it; until then it is unavailable.

use super::{Member, QueryOptions, Resolved};
use crate::format_plan::WorkspaceCapture;

/// The `syntax` member.
#[must_use]
pub fn syntax(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}
