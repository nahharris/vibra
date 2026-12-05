//! `lint`: the check `check` runs, followed by one plan of every safe fix it
//! offers; and the deriver of `format`, the canonical print of a module.
//!
//! `docs/spec/05-tooling.md`, "Command surface" (without a target, `lint`
//! covers every local target and the `@tests` unit; with one, that target
//! only), "Transactional edit plans" ("The derived operations are canonical
//! format, safe diagnostic fix, rename, and organize imports"), and "Command
//! payloads"; `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q21, Q22, Q47,
//! Q50.
//!
//! `lint` is no kind of the operation table and adds none. [`plan_lint`]
//! checks the capture over the coverage of [`check_snapshot`], the one place
//! the coverage is decided; derives the change of each diagnostic that
//! [`fix::offers_safe_fix`] with [`fix::plan_fix`], in the check's order;
//! and plans the list through [`operations::plan_changes`], so the fixes are
//! composed, staged, checked, and reported by the one planner, with the
//! postconditions and the voids of every other plan. The plan's result is
//! checked again by the same function over the same coverage: its verdict
//! is what `lint` answers, and its diagnostics are the plan's resulting
//! diagnostics.
//!
//! [`derive()`] is the deriver of `{kind: @format path}`, the table's arm of
//! the `format` kind. A plan prints every document it touches with the
//! formatter, so `format` changes no slot: it brings the module into the
//! plan, and the print does the rest.
//!
//! Two fixes on one place of one document make one edit: the first in the
//! check's order is kept, and the later one is left to the plan's result,
//! whose check reports it when the kept change does not repair it. The
//! check's order is computed from the tree, never from a list the user
//! wrote.

use super::fix;
use super::operations::{self, Derived};
use super::{Operation, Planned};
use crate::approval::Expectations;
use crate::edit::apply::staged_capture;
use crate::format_plan::WorkspaceCapture;
use crate::semantic::{WorkspaceCheck, check_snapshot};

/// The checks of one `lint`.
#[derive(Clone, Debug)]
pub struct Lint {
    check: Option<WorkspaceCheck>,
    result: Option<WorkspaceCheck>,
}

impl Lint {
    /// The check of the capture over the lint's coverage; `None` when the
    /// capture holds no snapshot.
    #[must_use]
    pub const fn check(&self) -> Option<&WorkspaceCheck> {
        self.check.as_ref()
    }

    /// The check of the plan's result over the same coverage, when the
    /// planner staged a plan whose result has a snapshot: the verdict of
    /// what the command writes or previews.
    #[must_use]
    pub const fn result(&self) -> Option<&WorkspaceCheck> {
        self.result.as_ref()
    }
}

/// The lint of `capture` over the targets `target` selects, as `check`
/// covers them: the checks, and the planner's answer to the safe fixes, or
/// `None` when the check offers none or the capture holds no snapshot.
///
/// Every diagnostic that offers a safe fix becomes one change, in the
/// check's order; a later change on the same place of the same document as
/// a kept one is dropped: two insertions of the same import into one
/// module, or two removals whose runs overlap. The answer is a refusal when
/// a fix cannot be derived ([`fix::plan_fix`]) or the planner refuses the
/// unit.
#[must_use]
pub fn plan_lint(
    capture: &WorkspaceCapture,
    target: Option<&str>,
) -> (Lint, Option<Planned>) {
    let Some(snapshot) = capture.snapshot() else {
        return (
            Lint {
                check: None,
                result: None,
            },
            None,
        );
    };
    let check = check_snapshot(snapshot, target, &Expectations::default());
    let mut changes: Vec<Derived> = Vec::new();
    for diagnostic in check.diagnostics() {
        if !fix::offers_safe_fix(diagnostic) {
            continue;
        }
        let change = match fix::plan_fix(capture, diagnostic) {
            Ok(change) => change,
            Err(answer) => {
                return (
                    Lint {
                        check: Some(check),
                        result: None,
                    },
                    Some(*answer),
                );
            }
        };
        if !changes.iter().any(|kept| same_place(kept, &change)) {
            changes.push(change);
        }
    }
    if changes.is_empty() {
        return (
            Lint {
                check: Some(check),
                result: None,
            },
            None,
        );
    }
    let planned = operations::plan_changes(capture, &changes, target);
    let result = match &planned {
        Planned::Plan(proposal) => staged_capture(capture, proposal)
            .snapshot()
            .map(|staged| check_snapshot(staged, target, &Expectations::default())),
        _ => None,
    };
    (
        Lint {
            check: Some(check),
            result,
        },
        Some(planned),
    )
}

/// The deriver of `{kind: @format path}`: the module `path` brought into the
/// plan with no change of its tree ([`Derived::Format`]), so the plan prints
/// it with the formatter, as it prints every document it touches. A module
/// already canonical prints to its own bytes, and the plan holds no document
/// for it.
///
/// # Errors
///
/// Invalid input for an operation that is no `format`, a workspace with no
/// snapshot, and a path that is no module of the capture's local units: the
/// project file, a module of a dependency, a file outside every unit.
pub fn derive(
    capture: &WorkspaceCapture,
    operation: &Operation,
) -> Result<Vec<Derived>, Box<Planned>> {
    let invalid = |reason: String| Box::new(Planned::InvalidInput(reason));
    let Operation::Format { path } = operation else {
        return Err(invalid(format!(
            "`{}` is no `format` operation",
            operation.kind_atom()
        )));
    };
    let Some(snapshot) = capture.snapshot() else {
        return Err(invalid(
            "the workspace has no snapshot: its project does not decode".to_owned(),
        ));
    };
    if !snapshot.modules().any(|module| module.source_id() == path) {
        return Err(invalid(format!(
            "`{path}` is no module of the workspace's local units"
        )));
    }
    Ok(vec![Derived::Format { path: path.clone() }])
}

/// Whether `later` changes the place of the same document `kept` changes:
/// two insertions of the same import into one module, or two removals whose
/// runs overlap. Any other pair changes two places.
fn same_place(kept: &Derived, later: &Derived) -> bool {
    match (kept, later) {
        (
            Derived::Insert { path, text },
            Derived::Insert {
                path: other,
                text: other_text,
            },
        ) => path == other && text == other_text,
        (
            Derived::Remove { path, span },
            Derived::Remove {
                path: other,
                span: other_span,
            },
        ) => {
            path == other
                && span.start() < other_span.end()
                && other_span.start() < span.end()
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use vibra_diagnostics::ByteSpan;

    use super::*;

    fn remove(path: &str, start: usize, end: usize) -> Derived {
        Derived::Remove {
            path: path.to_owned(),
            span: ByteSpan::new(start, end),
        }
    }

    fn insert(path: &str, text: &str) -> Derived {
        Derived::Insert {
            path: path.to_owned(),
            text: text.to_owned(),
        }
    }

    /// Two fixes on one place of one document: the same import into one
    /// module, or removals whose runs overlap.
    #[test]
    fn one_place_is_one_document_and_one_run() {
        let import = fix::ASSERT_IMPORT;
        assert!(same_place(
            &insert("tests/a.vib", import),
            &insert("tests/a.vib", import)
        ));
        assert!(!same_place(
            &insert("tests/a.vib", import),
            &insert("tests/b.vib", import)
        ));
        assert!(!same_place(
            &insert("tests/a.vib", import),
            &insert("tests/a.vib", "use @std.text enduse")
        ));
        assert!(same_place(&remove("a.vib", 4, 9), &remove("a.vib", 8, 12)));
        assert!(same_place(&remove("a.vib", 4, 9), &remove("a.vib", 4, 9)));
        assert!(!same_place(&remove("a.vib", 4, 9), &remove("a.vib", 9, 12)));
        assert!(!same_place(&remove("a.vib", 4, 9), &remove("b.vib", 4, 9)));
        assert!(!same_place(
            &remove("tests/a.vib", 0, 3),
            &insert("tests/a.vib", import)
        ));
    }
}
