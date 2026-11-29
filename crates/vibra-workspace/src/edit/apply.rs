//! The commit of a plan: the replay of its observations, the moves, and the
//! flushes. Step 19 fills [`apply`] and [`publish_source`]; step 20 calls
//! [`publish_approval`]. Until then each answers [`Applied::Failed`].

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};

use super::coordination::Hold;

/// What a commit did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Applied {
    /// Nothing was moved: the diagnostic says why.
    Failed(Diagnostic),
}

fn not_yet(what: &str) -> Applied {
    Applied::Failed(Diagnostic::new(
        DiagnosticCode::ToolUnavailable,
        ByteSpan::empty_at(0),
        format!("{what} is not available in this release; step 19 adds it"),
    ))
}

/// Commits a plan under `hold`, which it releases after its last move.
#[must_use]
pub fn apply(hold: Hold) -> Applied {
    hold.release();
    not_yet("writing an edit plan")
}

/// Publishes one source document of a plan.
#[must_use]
pub fn publish_source() -> Applied {
    not_yet("publishing a source document")
}

/// Publishes one approval document.
#[must_use]
pub fn publish_approval() -> Applied {
    not_yet("publishing an approval document")
}
