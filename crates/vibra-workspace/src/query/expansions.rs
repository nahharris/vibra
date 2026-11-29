//! The `references`, `members`, `calls`, `applications`, and
//! `declarations` expansions. Step 29 fills them; until then each is
//! unavailable.

use super::{Member, QueryOptions, Resolved};
use crate::format_plan::WorkspaceCapture;

/// The `references` expansion.
#[must_use]
pub fn references(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}

/// The `members` expansion.
#[must_use]
pub fn members(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}

/// The `calls` expansion.
#[must_use]
pub fn calls(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}

/// The `applications` expansion.
#[must_use]
pub fn applications(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}

/// The `declarations` expansion.
#[must_use]
pub fn declarations(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}
