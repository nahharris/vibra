//! The deriver of `fix`: the one safe fix at a subject, as a change.
//!
//! `docs/spec/05-tooling.md`, "Command surface" ("`edit fix` needs exactly
//! one applicable safe fix") and "Transactional edit plans";
//! `docs/spec/07-diagnostics-and-conformance.md`, "Diagnostics are a language
//! surface" and "Diagnostic documents and spans";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q1, Q21, Q44, Q49.
//!
//! A fix is described by a diagnostic of the check and never applied by it:
//! the check attaches to each diagnostic of a `@safe` code the fix its code
//! registers, with the revision of the document it was computed against.
//! [`applicable_fixes`] gives the diagnostics of the check of the capture
//! that lie in the slot the subject resolves to and offer a safe fix;
//! [`plan_fix`] turns the one fix into a change of the document's tree,
//! after checking that the document is still at the fix's revision; and
//! [`derive()`], the table's deriver of `fix`, gives that change to
//! [`super::plan()`], which plans it with the other operations of the list
//! through [`operations::plan_derived`], so a fix is composed from the tree,
//! staged, checked, and reported as an edit of the same document by hand
//! would be. The two fixes of Q21:
//!
//! - `@effect.duplicateRoot` removes the entry the check reports, which is
//!   the later repeat of a row or of a target's `effects` list as the check
//!   decides it by what the entries resolve to, whatever their spelling; the
//!   set the row or list names is unchanged.
//! - `@module.missingRequiredImport` inserts `use @std.assert enduse` into
//!   the test module, in sorted position in its import block; the checker
//!   withholds it where the module already binds `assert`, so no such
//!   diagnostic offers it there.
//!
//! An edit subject is an atom (Q1): a declaration, a section, a module, or a
//! data slot of a project file.

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, FixCapability};

use super::Planned;
use super::operations::{self, Derived};
use super::plan::{AtomText, Operation, document_revision};
use crate::approval::Expectations;
use crate::format_plan::WorkspaceCapture;
use crate::semantic::check_snapshot;
use crate::slot::{self, SlotKind, SlotRefusal, Subject, parse_subject};

/// The import the fix of `@module.missingRequiredImport` inserts.
pub const ASSERT_IMPORT: &str = "use @std.assert enduse";

/// The deriver of `fix`: the change of the one safe fix applicable at the
/// operation's subject, computed against `capture`.
///
/// # Errors
///
/// Invalid input for an operation that is no `fix`, or a subject at which
/// no safe fix, or more than one, applies; the refusals of
/// [`applicable_fixes`] and [`plan_fix`].
pub fn derive(
    capture: &WorkspaceCapture,
    operation: &Operation,
) -> Result<Vec<Derived>, Box<Planned>> {
    let Operation::Fix { subject } = operation else {
        return Err(invalid(format!(
            "`{}` is no `fix` operation",
            operation.kind_atom()
        )));
    };
    let found = applicable_fixes(capture, subject)?;
    match found.as_slice() {
        [one] => Ok(vec![plan_fix(capture, one)?]),
        [] => Err(invalid(format!(
            "no safe fix applies at {}: `edit fix` needs exactly one",
            subject.as_str()
        ))),
        several => Err(invalid(format!(
            "{} safe fixes apply at {}: `edit fix` needs exactly one",
            several.len(),
            subject.as_str()
        ))),
    }
}
/// The diagnostics of the check of `capture`'s snapshot, every local target
/// and the `@tests` unit, each with the fix its code registers; none when the
/// capture holds no snapshot.
fn check_diagnostics(capture: &WorkspaceCapture) -> Vec<Diagnostic> {
    capture
        .snapshot()
        .map(|snapshot| {
            check_snapshot(snapshot, None, &Expectations::default())
                .diagnostics()
                .to_vec()
        })
        .unwrap_or_default()
}

/// The diagnostics of the check of `capture` that lie in the slot `subject`
/// resolves to (their primary span in its document and inside its node) and
/// whose code's fix capability is `@safe`, in the check's order: the fixes
/// applicable at the subject. `edit fix` needs exactly one.
///
/// # Errors
///
/// The answer of a subject that is no atom, that selects nothing or a
/// directory of modules (invalid input), or that selects several candidates
/// (`@tool.invalidPlan`, each candidate related).
pub fn applicable_fixes(
    capture: &WorkspaceCapture,
    subject: &AtomText,
) -> Result<Vec<Diagnostic>, Box<Planned>> {
    applicable_in(capture, &check_diagnostics(capture), subject)
}

/// [`applicable_fixes`] among `diagnostics`, the check of `capture`.
fn applicable_in(
    capture: &WorkspaceCapture,
    diagnostics: &[Diagnostic],
    subject: &AtomText,
) -> Result<Vec<Diagnostic>, Box<Planned>> {
    let parsed = parse_subject(subject.as_str())
        .map_err(|error| invalid(error.reason().to_owned()))?;
    if !matches!(parsed, Subject::Atom(_)) {
        return Err(invalid(format!(
            "the subject {} is no atom: an edit's subject names a slot",
            subject.as_str()
        )));
    }
    let slot = match slot::resolve(capture, &parsed) {
        Ok(slot) => slot,
        Err(SlotRefusal::InvalidInput(reason)) => {
            return Err(invalid(reason));
        }
        Err(SlotRefusal::Ambiguous(candidates)) => {
            return Err(Box::new(Planned::Ambiguous(operations::ambiguous(
                subject.as_str(),
                &candidates,
            ))));
        }
    };
    if !slot.exists
        || matches!(slot.kind, SlotKind::ModuleDirectory | SlotKind::Position)
    {
        return Err(invalid(format!(
            "the subject {} selects no node of a document",
            subject.as_str()
        )));
    }
    Ok(diagnostics
        .iter()
        .filter(|diagnostic| {
            offers_safe_fix(diagnostic)
                && diagnostic.source_id() == Some(slot.path.as_str())
                && slot.span.contains_span(diagnostic.primary_span())
        })
        .cloned()
        .collect())
}

/// Whether `diagnostic` offers a safe fix: its code's fix capability is
/// `@safe` and the check attached a safe fix to it. `edit fix` and `lint`
/// apply exactly these.
#[must_use]
pub fn offers_safe_fix(diagnostic: &Diagnostic) -> bool {
    diagnostic.code().fix_capability() == FixCapability::Safe
        && diagnostic.fixes().iter().any(|fix| fix.is_safe())
}

/// The invalid-input answer, and why.
fn invalid(reason: String) -> Box<Planned> {
    Box::new(Planned::InvalidInput(reason))
}

/// The change of the one safe fix `diagnostic` offers, computed from the
/// tree of its document as `capture` holds it.
///
/// # Errors
///
/// `@tool.stalePlan`, with no location, when the document's revision in
/// `capture` is not the fix's `expectedRevision`: a fix describes the
/// document it was computed against, and a plan checks revisions (07):
/// [`Planned::Stale`].
/// Invalid input for a diagnostic that offers no safe fix or names no
/// captured document.
pub fn plan_fix(
    capture: &WorkspaceCapture,
    diagnostic: &Diagnostic,
) -> Result<Derived, Box<Planned>> {
    let fix = diagnostic
        .fixes()
        .iter()
        .find(|fix| fix.is_safe())
        .ok_or_else(|| invalid("the diagnostic offers no safe fix".to_owned()))?;
    let path = diagnostic
        .source_id()
        .ok_or_else(|| invalid("the diagnostic names no document".to_owned()))?;
    let document = slot::position_document(capture, path).map_err(|_| {
        invalid(format!("`{path}` is no captured document an edit writes"))
    })?;
    let revision = document_revision(document.text().unwrap_or_default().as_bytes());
    if &revision != fix.expected_revision() {
        return Err(Box::new(Planned::Stale(Diagnostic::new(
            DiagnosticCode::ToolStalePlan,
            ByteSpan::empty_at(0),
            format!(
                "the fix was computed against `{path}` at {}, which is now at {}",
                fix.expected_revision().as_str(),
                revision.as_str()
            ),
        ))));
    }
    match diagnostic.code() {
        DiagnosticCode::EffectDuplicateRoot => Ok(Derived::Remove {
            path: path.to_owned(),
            span: diagnostic.primary_span(),
        }),
        DiagnosticCode::ModuleMissingRequiredImport => Ok(Derived::Insert {
            path: path.to_owned(),
            text: ASSERT_IMPORT.to_owned(),
        }),
        other => Err(invalid(format!(
            "`{other}` registers no fix this release computes"
        ))),
    }
}
