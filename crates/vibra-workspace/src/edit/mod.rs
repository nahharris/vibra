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

/// One operation of a plan. Its fields beside the kind are the operation
/// record's, which step 11 defines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    kind: OperationKind,
}

impl Operation {
    /// An operation of `kind`.
    #[must_use]
    pub const fn new(kind: OperationKind) -> Self {
        Self { kind }
    }

    /// Its kind.
    #[must_use]
    pub const fn kind(&self) -> OperationKind {
        self.kind
    }
}

/// What a planner is given: the capture the plan is made against and the
/// operation.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    /// The capture of the workspace.
    pub capture: &'a WorkspaceCapture,
    /// The operation to plan.
    pub operation: &'a Operation,
}

/// What a planner answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Planned {
    /// The operation's kind is outside this release: one `@tool.unavailable`.
    Unavailable(Diagnostic),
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

/// Plans `operations` against `capture`, each through the table: the first
/// answer that is not a plan, or `@tool.unavailable` for a kind the table
/// does not hold.
#[must_use]
pub fn plan(capture: &WorkspaceCapture, operations: &[Operation]) -> Option<Planned> {
    let mut answer = None;
    for operation in operations {
        let request = Request { capture, operation };
        let planned = match planner(operation.kind()) {
            Some(planner) => planner(&request),
            None => Planned::Unavailable(Diagnostic::new(
                DiagnosticCode::ToolUnavailable,
                ByteSpan::empty_at(0),
                format!(
                    "no planner for the edit operation `{}`",
                    operation.kind().as_str()
                ),
            )),
        };
        let stops = matches!(planned, Planned::Unavailable(_));
        answer = Some(planned);
        if stops {
            break;
        }
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::{OPERATIONS, Operation, OperationKind, Planned, plan};
    use crate::discovery::Discovery;
    use crate::format_plan::WorkspaceCapture;
    use crate::test_tree::Tree;

    /// The seams of step 02: every kind reaches its own planner through the
    /// table, and each answers unavailable naming its kind.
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
            let answer = plan(&capture, &[Operation::new(kind)]);
            let Some(Planned::Unavailable(diagnostic)) = answer else {
                return Err(format!("{kind:?} planned: {answer:?}"));
            };
            assert_eq!(
                diagnostic.message(),
                format!(
                    "the edit operation `{}` is not available in this release",
                    kind.as_str()
                )
            );
        }
        assert_eq!(plan(&capture, &[]), None);
        Ok(())
    }
}
