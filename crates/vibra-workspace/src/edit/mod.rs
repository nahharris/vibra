//! Edits: the operation table, the plan, the staged tree, and the commit.
//!
//! `docs/spec/05-tooling.md`, "Transactional edit plans": a plan is a list of
//! operations applied as one unit, whatever their order. One entry of
//! [`OPERATIONS`] per operation kind says how its operations are planned: a
//! written kind (`replace`, `insert`, `remove`) is resolved against its slot
//! as written, and a derived kind names the deriver in the kind's own module,
//! which computes the changes of the tree one operation makes. [`plan()`]
//! asks each operation's deriver for its changes and then plans the whole
//! list through [`operations::plan_derived`], so a step fills its deriver and
//! one table entry, and writes no dispatch. The conformance handler and the
//! command line reach the planners through [`plan()`]. A derived kind
//! answers unavailable until its step.

pub mod apply;
pub mod coordination;
pub mod fix;
pub mod imports;
pub mod lint;
pub mod operations;
pub mod plan;
pub mod rename;
pub mod staged;

use std::collections::BTreeMap;

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};

use crate::format_plan::WorkspaceCapture;
use operations::Derived;

/// The kind of one operation of an edit plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OperationKind {
    /// Replaces the node of a slot.
    Replace,
    /// Inserts items into a container.
    Insert,
    /// Removes the node of a slot.
    Remove,
    /// Renames a declaration and every reference to it.
    Rename,
    /// Organizes the imports of a module.
    Imports,
    /// Applies one safe fix.
    Fix,
    /// Formats a document.
    Format,
}

impl OperationKind {
    /// Every kind, in table order.
    pub const ALL: [Self; 7] = [
        Self::Replace,
        Self::Insert,
        Self::Remove,
        Self::Rename,
        Self::Imports,
        Self::Fix,
        Self::Format,
    ];

    /// The kind's name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Replace => "replace",
            Self::Insert => "insert",
            Self::Remove => "remove",
            Self::Rename => "rename",
            Self::Imports => "imports",
            Self::Fix => "fix",
            Self::Format => "format",
        }
    }
}

/// One operation of a plan: the operation record as the caller wrote it.
pub use plan::Operation;

/// A plan computed against a capture, with what the commit of step 19
/// replays and writes: the observations of the capture before and of the
/// staged capture, and the overlay of the staged tree, each workspace path
/// with the bytes the plan writes there or `None` for a removal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal {
    /// The plan.
    pub plan: plan::EditPlan,
    /// The observations of both captures, the capture before first.
    pub observations: Vec<crate::tree::Observation>,
    /// The documents the plan writes or removes, by workspace path.
    pub overlay: std::collections::BTreeMap<String, Option<Vec<u8>>>,
    /// The staged text of each document a resulting diagnostic names, by
    /// source identity, as the staged capture read it: the text its spans
    /// index, a document no capture before held included.
    pub texts: std::collections::BTreeMap<String, String>,
    /// The state of every approval of the capture the plan was computed
    /// against, as the check the planner ran on it decided; `None` when the
    /// planner checked nothing.
    pub approvals: Option<Vec<crate::approval::ApprovalState>>,
}

/// What a planner answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Planned {
    /// The operation's kind is outside this release: one `@tool.unavailable`.
    Unavailable(Diagnostic),
    /// The plan: valid as a unit, whatever its resulting diagnostics.
    Plan(Box<Proposal>),
    /// The plan as computed, which two of its operations make invalid (their
    /// slots nest or overlap), and the `@tool.invalidPlan` that refuses it
    /// (Q18).
    Invalid(Box<Proposal>, Diagnostic),
    /// A subject that selects several candidates: `@tool.invalidPlan` with
    /// each candidate related, and no plan (Q1).
    Ambiguous(Diagnostic),
    /// A derived change computed against a document that changed since, as
    /// a fix whose `expectedRevision` the document no longer has:
    /// `@tool.stalePlan`, and no plan (07).
    Stale(Diagnostic),
    /// An operation that is ill-formed: invalid input, and why (Q1).
    InvalidInput(String),
    /// A text that is not one node of its slot's kind, or a composed
    /// document the reader rejects: the syntax diagnostics, and no plan (Q1);
    /// with the text each diagnostic's spans index, by source identity: an
    /// operation's text, or a composed or printed document.
    Syntax(Vec<Diagnostic>, std::collections::BTreeMap<String, String>),
}

impl Planned {
    /// The unavailable answer of an operation of `kind`.
    #[must_use]
    pub fn unavailable(kind: OperationKind) -> Self {
        Self::Unavailable(Diagnostic::new(
            DiagnosticCode::ToolUnavailable,
            ByteSpan::empty_at(0),
            format!(
                "the edit operation `{}` is not available in this release",
                kind.as_str()
            ),
        ))
    }
}

/// The deriver of one kind: the changes of the captured tree that one
/// operation of the kind makes, computed against the capture, or the answer
/// that refuses it. It is given one operation, never the list.
pub type Deriver =
    fn(&WorkspaceCapture, &Operation) -> Result<Vec<Derived>, Box<Planned>>;

/// How the operations of one kind are planned.
#[derive(Clone, Copy)]
pub enum Planner {
    /// Resolved against its slot and composed as written: `replace`,
    /// `insert`, and `remove`.
    Written,
    /// Derived by the kind's own module into changes of the tree.
    Derived(Deriver),
}

impl std::fmt::Debug for Planner {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Written => "Written",
            Self::Derived(_) => "Derived",
        })
    }
}

/// The operation table: how every kind is planned, in [`OperationKind::ALL`]
/// order.
pub static OPERATIONS: [(OperationKind, Planner); 7] = [
    (OperationKind::Replace, Planner::Written),
    (OperationKind::Insert, Planner::Written),
    (OperationKind::Remove, Planner::Written),
    (OperationKind::Rename, Planner::Derived(rename::derive)),
    (OperationKind::Imports, Planner::Derived(imports::derive)),
    (OperationKind::Fix, Planner::Derived(fix::derive)),
    (OperationKind::Format, Planner::Derived(lint::derive)),
];

/// The planner of `kind`, from [`OPERATIONS`].
#[must_use]
pub fn planner(kind: OperationKind) -> Option<Planner> {
    OPERATIONS
        .iter()
        .find(|(entry, _)| *entry == kind)
        .map(|(_, planner)| *planner)
}

/// Plans `operations` against `capture` as one unit, through the table:
/// each operation of a derived kind is derived by its kind's deriver, every
/// change against the capture, and the whole list is then planned through
/// [`operations::plan_derived`], so the order of the operations decides
/// nothing. An unavailable operation answers before any other refusal,
/// wherever it stands; then the first refusal of a derivation, in list
/// order. `None` for no operation.
#[must_use]
pub fn plan(capture: &WorkspaceCapture, operations: &[Operation]) -> Option<Planned> {
    if operations.is_empty() {
        return None;
    }
    let mut derived = BTreeMap::new();
    let mut refused: Option<Planned> = None;
    for (index, operation) in operations.iter().enumerate() {
        let answer = match planner(operation.kind()) {
            Some(Planner::Written) => continue,
            Some(Planner::Derived(derive)) => match derive(capture, operation) {
                Ok(changes) => {
                    derived.insert(index, changes);
                    continue;
                }
                Err(answer) => *answer,
            },
            None => Planned::Unavailable(Diagnostic::new(
                DiagnosticCode::ToolUnavailable,
                ByteSpan::empty_at(0),
                format!(
                    "no planner for the edit operation `{}`",
                    operation.kind().as_str()
                ),
            )),
        };
        if matches!(answer, Planned::Unavailable(_)) {
            return Some(answer);
        }
        refused.get_or_insert(answer);
    }
    Some(
        refused
            .unwrap_or_else(|| operations::plan_derived(capture, operations, &derived)),
    )
}
#[cfg(test)]
mod tests {
    use super::plan::AtomText;
    use super::{OPERATIONS, Operation, OperationKind, Planned, plan};
    use crate::discovery::Discovery;
    use crate::format_plan::WorkspaceCapture;
    use crate::test_tree::Tree;

    /// One operation record of `kind`, its subject `@app.missing`.
    fn sample(kind: OperationKind) -> Result<Operation, String> {
        let subject = AtomText::parse("@app.missing").ok_or("an atom")?;
        Ok(match kind {
            OperationKind::Replace => Operation::Replace {
                subject,
                text: String::new(),
            },
            OperationKind::Insert => Operation::Insert {
                subject,
                text: String::new(),
            },
            OperationKind::Remove => Operation::Remove { subject },
            OperationKind::Rename => Operation::Rename {
                subject,
                name: "other".to_owned(),
            },
            OperationKind::Imports => Operation::Imports {
                path: "src/app/main.vib".to_owned(),
            },
            OperationKind::Fix => Operation::Fix { subject },
            OperationKind::Format => Operation::Format {
                path: "src/app/main.vib".to_owned(),
            },
        })
    }

    /// The seams of step 02: every kind reaches its own planner through the
    /// table. The written operations of step 17, `fix`, `rename`, and
    /// `imports` are planned; each other kind answers unavailable naming its
    /// kind.
    #[test]
    fn every_kind_is_planned_through_the_table() -> Result<(), String> {
        let tree = Tree::new(&[(
            "project.vibon",
            "{format: @project.v2 package: {name: \"a\" version: \"0.1.0\"} targets: [] dependencies: [:]}",
        )])?;
        let capture = WorkspaceCapture::capture(tree.path(), Discovery::Exact);
        assert_eq!(
            OPERATIONS.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(),
            OperationKind::ALL
        );
        for kind in OperationKind::ALL {
            let answer = plan(&capture, &[sample(kind)?]);
            let written = matches!(
                kind,
                OperationKind::Replace | OperationKind::Insert | OperationKind::Remove
            ) || kind == OperationKind::Fix
                || kind == OperationKind::Rename
                || kind == OperationKind::Imports;
            match answer {
                Some(Planned::InvalidInput(_)) if written => {}
                Some(Planned::Unavailable(diagnostic)) if !written => assert_eq!(
                    diagnostic.message(),
                    format!(
                        "the edit operation `{}` is not available in this release",
                        kind.as_str()
                    )
                ),
                other => return Err(format!("{kind:?} planned: {other:?}")),
            }
        }
        assert_eq!(plan(&capture, &[]), None);
        Ok(())
    }
}
