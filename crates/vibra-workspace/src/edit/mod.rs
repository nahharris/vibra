//! Edits: the operation table, the plan, the staged tree, and the commit.
//!
//! `docs/spec/05-tooling.md`, "Transactional edit plans": a plan is a list of
//! operations applied as one unit, whatever their order. [`planner`] is the
//! operation table: one arm per operation kind says how its operations are
//! planned, and the compiler holds it complete. A written kind (`replace`,
//! `insert`, `remove`) is resolved against its slot as written, and a
//! derived kind names the deriver in the kind's own module, which computes
//! the changes of the tree one operation makes. [`plan()`] asks each
//! operation's deriver for its changes and then plans the whole list through
//! [`operations::plan_derived`], so a kind is one deriver and one arm, and
//! writes no dispatch. The conformance handler and the command line reach
//! the planners through [`plan()`].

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

use vibra_diagnostics::Diagnostic;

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

/// The operation table: how the operations of `kind` are planned. Every
/// kind has its arm, so a kind without a planner does not compile.
#[must_use]
pub fn planner(kind: OperationKind) -> Planner {
    match kind {
        OperationKind::Replace | OperationKind::Insert | OperationKind::Remove => {
            Planner::Written
        }
        OperationKind::Rename => Planner::Derived(rename::derive),
        OperationKind::Imports => Planner::Derived(imports::derive),
        OperationKind::Fix => Planner::Derived(fix::derive),
        OperationKind::Format => Planner::Derived(lint::derive),
    }
}

/// Plans `operations` against `capture` as one unit, through the table:
/// each operation of a derived kind is derived by its kind's deriver, every
/// change against the capture, and the whole list is then planned through
/// [`operations::plan_derived`], so the order of the operations decides
/// nothing. A derivation that refuses answers, the first in list order.
/// `None` for no operation.
#[must_use]
pub fn plan(capture: &WorkspaceCapture, operations: &[Operation]) -> Option<Planned> {
    if operations.is_empty() {
        return None;
    }
    let mut derived = BTreeMap::new();
    for (index, operation) in operations.iter().enumerate() {
        if let Planner::Derived(derive) = planner(operation.kind()) {
            match derive(capture, operation) {
                Ok(changes) => {
                    derived.insert(index, changes);
                }
                Err(answer) => return Some(*answer),
            }
        }
    }
    Some(operations::plan_derived(capture, operations, &derived))
}
#[cfg(test)]
mod tests {
    use super::plan::AtomText;
    use super::{Operation, OperationKind, Planned, Planner, plan, planner};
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
    /// table, written exactly for `replace`, `insert`, and `remove`. In a
    /// project with no target, every operation, written or derived, selects
    /// nothing and is invalid input; no kind answers unavailable.
    #[test]
    fn every_kind_is_planned_through_the_table() -> Result<(), String> {
        let tree = Tree::new(&[(
            "project.vibon",
            "{format = @project.v2 package = {name = \"a\" version = \"0.1.0\"} targets = [] dependencies = [=]}",
        )])?;
        let capture = WorkspaceCapture::capture(tree.path(), Discovery::Exact);
        for kind in OperationKind::ALL {
            let written = matches!(
                kind,
                OperationKind::Replace | OperationKind::Insert | OperationKind::Remove
            );
            assert_eq!(
                matches!(planner(kind), Planner::Written),
                written,
                "{kind:?}"
            );
            match plan(&capture, &[sample(kind)?]) {
                Some(Planned::InvalidInput(_)) => {}
                other => return Err(format!("{kind:?} planned: {other:?}")),
            }
        }
        assert_eq!(plan(&capture, &[]), None);
        Ok(())
    }
}
