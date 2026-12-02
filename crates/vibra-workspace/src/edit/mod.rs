//! Edits: the operation table, the plan, the staged tree, and the commit.
//!
//! `docs/spec/05-tooling.md`, "Transactional edit plans". One entry of
//! [`OPERATIONS`] per operation kind leads to the planner in the kind's own
//! module, so a step fills its planner and no other file; [`plan()`] walks the
//! table for every operation of a plan, and the conformance handler and the
//! command line reach the planners through it. Every planner answers
//! unavailable until its step.

pub mod apply;
pub mod coordination;
pub mod fix;
pub mod imports;
pub mod lint;
pub mod operations;
pub mod plan;
pub mod rename;
pub mod staged;

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};

use crate::format_plan::WorkspaceCapture;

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

/// What a planner is given: the capture the plan is made against, the
/// operation, and every operation of the plan, which are one unit.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    /// The capture of the workspace.
    pub capture: &'a WorkspaceCapture,
    /// The operation to plan: the plan's first.
    pub operation: &'a Operation,
    /// Every operation of the plan, in order, `operation` first.
    pub operations: &'a [Operation],
}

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
    /// An operation that is ill-formed: invalid input, and why (Q1).
    InvalidInput(String),
    /// A text that is not one node of its slot's kind, or a composed
    /// document the reader rejects: the syntax diagnostics, and no plan (Q1);
    /// with the text each diagnostic's spans index, by source identity: an
    /// operation's text, or a composed or printed document.
    Syntax(Vec<Diagnostic>, std::collections::BTreeMap<String, String>),
}

impl Planned {
    /// The unavailable answer of the planner of `kind`.
    #[must_use]
    pub fn unavailable(request: &Request<'_>, kind: OperationKind) -> Self {
        let _ = request;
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

/// A planner of one operation kind.
pub type Planner = fn(&Request<'_>) -> Planned;

/// The operation table: the planner of every kind, in [`OperationKind::ALL`]
/// order.
pub static OPERATIONS: [(OperationKind, Planner); 7] = [
    (OperationKind::Replace, operations::replace),
    (OperationKind::Insert, operations::insert),
    (OperationKind::Remove, operations::remove),
    (OperationKind::Rename, rename::plan),
    (OperationKind::Imports, imports::plan),
    (OperationKind::Fix, fix::plan),
    (OperationKind::Format, lint::plan),
];

/// The planner of `kind`, from [`OPERATIONS`].
#[must_use]
pub fn planner(kind: OperationKind) -> Option<Planner> {
    OPERATIONS
        .iter()
        .find(|(entry, _)| *entry == kind)
        .map(|(_, planner)| *planner)
}

/// Plans `operations` against `capture` as one unit, through the table: the
/// planner of the first operation's kind is given every operation, and
/// answers `@tool.unavailable` for a kind it does not plan. `None` for no
/// operation.
#[must_use]
pub fn plan(capture: &WorkspaceCapture, operations: &[Operation]) -> Option<Planned> {
    let operation = operations.first()?;
    let request = Request {
        capture,
        operation,
        operations,
    };
    Some(match planner(operation.kind()) {
        Some(planner) => planner(&request),
        None => Planned::Unavailable(Diagnostic::new(
            DiagnosticCode::ToolUnavailable,
            ByteSpan::empty_at(0),
            format!(
                "no planner for the edit operation `{}`",
                operation.kind().as_str()
            ),
        )),
    })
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
    /// table. The written operations of step 17 are planned; each other kind
    /// answers unavailable naming its kind.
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
            );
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
