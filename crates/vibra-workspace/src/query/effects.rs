//! The `effects` member and the `effectWitnesses` expansion. Step 21 fills
//! them; until then each is unavailable.

use super::{Member, QueryOptions, Resolved};
use crate::format_plan::WorkspaceCapture;

/// The `effects` member.
#[must_use]
pub fn effects(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}

/// The `effectWitnesses` expansion.
#[must_use]
pub fn witnesses(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}
