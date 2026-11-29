//! The pin of `--expect-approval`.
//!
//! `docs/spec/05-tooling.md`, "Command surface": with `--expect-approval`
//! one decision is made before the command does anything; the approval must
//! exist, be current for the snapshot, and be the approval of the command's
//! target or in force for its own, else `@project.staleApproval`. [`admit`]
//! admits every command until step 14 fills it.

use vibra_diagnostics::Diagnostic;

use super::Expectations;
use crate::snapshot::SourceSnapshot;

/// The approval a command is pinned to, once found current.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pin {
    identity: String,
}

impl Pin {
    /// The approval document's identity.
    #[must_use]
    pub fn identity(&self) -> &str {
        &self.identity
    }
}

/// The pin `expectations` names over `snapshot`: no pin, and no refusal,
/// until step 14.
///
/// # Errors
///
/// None yet; step 14 refuses a pin that is not current as
/// `@project.staleApproval`.
pub fn admit(
    expectations: &Expectations,
    snapshot: &SourceSnapshot,
) -> Result<Option<Pin>, Vec<Diagnostic>> {
    let _ = (expectations, snapshot);
    Ok(None)
}
