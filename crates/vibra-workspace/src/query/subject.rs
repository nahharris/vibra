//! The subject of a query, resolved against the capture, and the `diagnostic`
//! member of a code subject. Step 09 fills them: until then a subject
//! resolves to nothing and the member is unavailable.

use super::{Member, QueryOptions, QueryRefusal, Resolved};
use crate::format_plan::WorkspaceCapture;

/// The `diagnostic` member.
#[must_use]
pub fn diagnostic(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, resolved, options);
    Member::unavailable()
}

/// Resolves `subject` against `capture`: to no kind until step 09.
///
/// # Errors
///
/// None yet; step 09 refuses a subject that selects nothing as invalid input.
pub fn resolve(
    capture: &WorkspaceCapture,
    subject: &str,
) -> Result<Resolved, QueryRefusal> {
    let _ = capture;
    Ok(Resolved::new(subject))
}
