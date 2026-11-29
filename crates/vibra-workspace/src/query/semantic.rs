//! The semantic members of a query: `context`, `source`, `signature`,
//! `type`, `visibility`, and `diagnostics`. Step 16 fills them; until then
//! each is unavailable.

use super::{Member, QueryOptions, Resolved};
use crate::format_plan::WorkspaceCapture;

/// The `context` member.
#[must_use]
pub fn context(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}

/// The `source` member.
#[must_use]
pub fn source(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}

/// The `signature` member.
#[must_use]
pub fn signature(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}

/// The `type` member.
#[must_use]
pub fn type_member(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}

/// The `visibility` member.
#[must_use]
pub fn visibility(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}

/// The `diagnostics` member.
#[must_use]
pub fn diagnostics(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}
