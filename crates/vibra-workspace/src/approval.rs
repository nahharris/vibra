//! Approvals: the documents a capture reads, the state of each, and the pin
//! a command line names.
//!
//! `docs/spec/05-tooling.md`, "Versioned envelope and results" (the
//! `approvals` list) and "Command surface" (`--expect-approval`), and
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q40. The hooks here answer
//! "no approval, no pin" until step 14 fills them: [`capture`] reads no
//! document, [`pin::admit`] admits every command, [`state`] finds no
//! approval, and [`admit_test_run`] refuses no run.

pub mod pin;

use std::path::Path;

use vibra_diagnostics::Diagnostic;
use vibra_types::CheckResult;

use crate::revision::RevisionRecord;
use crate::snapshot::SourceSnapshot;
use crate::test_runner::TestSelector;
use crate::tree::FileTree;

/// The directory of the approval documents, at the project root.
pub const APPROVALS: &str = "approvals";

/// What the command line expects of the workspace: `--expect-revision` and
/// `--expect-approval`, each a digest.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Expectations {
    /// The workspace revision a mutating command was planned against.
    pub revision: Option<String>,
    /// The approval the command is pinned to.
    pub approval: Option<String>,
}

/// The state of one approval document for the checked snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalStatus {
    /// No voiding cause is known.
    Current,
    /// A voiding cause is known.
    Stale,
    /// No cause is known, and the entry's claim needs a check that was not
    /// run.
    Unchecked,
}

impl ApprovalStatus {
    /// The atom, `@` included.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Current => "@current",
            Self::Stale => "@stale",
            Self::Unchecked => "@unchecked",
        }
    }
}

/// The kind of a voiding cause, in the order causes are listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CauseKind {
    /// A pinned file changed.
    File,
    /// A binding changed.
    Binding,
    /// The entry's claim changed.
    Claim,
    /// The selection changed.
    Selection,
    /// The toolchain changed.
    Toolchain,
}

impl CauseKind {
    /// The atom, `@` included.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::File => "@file",
            Self::Binding => "@binding",
            Self::Claim => "@claim",
            Self::Selection => "@selection",
            Self::Toolchain => "@toolchain",
        }
    }
}

/// One independently known voiding cause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cause {
    /// Its kind.
    pub kind: CauseKind,
    /// The file, the leaf, the entry, the selector, or the toolchain digest.
    pub subject: String,
}

/// One approval document the checked snapshot holds, as the envelope's
/// `approvals` list states it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalState {
    /// The approved target, an atom.
    pub target: String,
    /// The approval document's identity.
    pub identity: String,
    /// Its state.
    pub state: ApprovalStatus,
    /// Every independently known voiding cause, in kind order; empty for a
    /// current approval.
    pub causes: Vec<Cause>,
}

/// How a test run's selection relates to the selection an approval pins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionRelation {
    /// The same selection.
    Equal,
    /// The run covers the approved selection.
    Covers,
    /// The run is part of it.
    Part,
    /// Neither.
    Other,
}

impl SelectionRelation {
    /// The atom, `@` included.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Equal => "@equal",
            Self::Covers => "@covers",
            Self::Part => "@part",
            Self::Other => "@other",
        }
    }
}

/// One approval as the `test` payload's `approvals` list states it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestApproval {
    /// The approved target, an atom.
    pub target: String,
    /// The approval document's identity.
    pub identity: String,
    /// Its state.
    pub state: ApprovalStatus,
    /// How the run's selection relates to the approved one.
    pub selection: SelectionRelation,
}

/// The revision records of the approval documents under `root`, read
/// through `tree`: the directory [`APPROVALS`] is listed when it exists, and
/// no document is read until step 14.
///
/// # Errors
///
/// None yet; step 14 reports a document that cannot be read or decoded.
pub fn capture(
    tree: &dyn FileTree,
    root: &Path,
) -> Result<Vec<RevisionRecord>, Vec<Diagnostic>> {
    let directory = root.join(APPROVALS);
    if let Ok(Some(kind)) = tree.kind(&directory)
        && kind.is_directory()
    {
        let _ = tree.list(&directory);
    }
    Ok(Vec::new())
}

/// The state of every approval document `snapshot` holds, for the check
/// `check`: none until step 14.
#[must_use]
pub fn state(
    snapshot: &SourceSnapshot,
    check: Option<&CheckResult>,
) -> Vec<ApprovalState> {
    let _ = (snapshot, check);
    Vec::new()
}

/// The admission of a test run of `selector` over `snapshot`, after its
/// selection was checked: the refusal of a pin `expectations` names, and the
/// approvals the run's payload states. No refusal and no approval until
/// step 14.
#[must_use]
pub fn admit_test_run(
    snapshot: &SourceSnapshot,
    selector: Option<&TestSelector>,
    check: Option<&CheckResult>,
    expectations: &Expectations,
) -> (Vec<Diagnostic>, Vec<TestApproval>) {
    let _ = (snapshot, selector, check, expectations);
    (Vec::new(), Vec::new())
}
