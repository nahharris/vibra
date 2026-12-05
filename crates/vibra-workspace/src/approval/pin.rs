//! The pin of `--expect-approval`.
//!
//! `docs/spec/05-tooling.md`, "Command surface" and "Snapshot, claim and
//! witness identity", and `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q9,
//! Q10, and Q40. One decision is made on the snapshot a command read first,
//! before it plans, runs, or writes, [`admit`]: the pinned approval must be
//! among those found, be `@current`, and be the approval of the command's
//! target, or, for a command over the whole workspace, be in force for its
//! own target. Where no snapshot was taken no approval is current for it, so
//! a pin never holds there. A writer repeats it on its staged result,
//! [`admit_result`]. These two functions, and [`requested`], are the only
//! readers of [`Expectations::approval`]. One fault gives one diagnostic,
//! and an empty list of voided approvals is never read as admission: the
//! decision reads the states alone.
//!
//! The pin and the expected revision are both preconditions on that
//! snapshot, and preconditions commute: [`preconditions`] decides them
//! together, and every one that does not hold is stated in the one refusal,
//! in the envelope's order, with no code first by a rule of its own.

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};

use super::{
    Approval, ApprovalState, ApprovalStatus, Cause, CauseKind, Expectations, approvals,
};
use crate::snapshot::SourceSnapshot;

/// The approval a command is pinned to, once admitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pinned {
    target: String,
    identity: String,
}

impl Pinned {
    /// The approved target, an atom.
    #[must_use]
    pub fn target(&self) -> &str {
        &self.target
    }

    /// The approval document's identity.
    #[must_use]
    pub fn identity(&self) -> &str {
        &self.identity
    }
}

/// Whether `expectations` names a pin: a caller that states approvals from
/// the bytes alone (a syntax-only `fmt`) checks the snapshot first when one
/// is named, so that [`admit`] can decide the claim.
#[must_use]
pub const fn requested(expectations: &Expectations) -> bool {
    expectations.approval.is_some()
}

/// The related span of `cause` of `approval`: offset 0 of a pinned file,
/// the recipe of a leaf in the project file (or the approval's `bindings`
/// entry when the project has no such recipe), and the approval's `claim`,
/// `selection` entry, or `toolchain` field otherwise.
fn related(
    diagnostic: Diagnostic,
    cause: &Cause,
    approval: Option<&Approval>,
    snapshot: Option<&SourceSnapshot>,
) -> Diagnostic {
    let subject = &cause.subject;
    let in_approval =
        |span: Option<ByteSpan>, message: String, diagnostic: Diagnostic| match (
            approval, span,
        ) {
            (Some(approval), Some(span)) => {
                diagnostic.with_related_source(approval.source_id(), span, message)
            }
            _ => diagnostic,
        };
    match cause.kind {
        CauseKind::File => diagnostic.with_related_source(
            subject,
            ByteSpan::empty_at(0),
            format!("the pinned file `{subject}` changed"),
        ),
        CauseKind::Binding => match recipe_span(snapshot, approval, subject) {
            Some((source_id, span)) => diagnostic.with_related_source(
                source_id,
                span,
                format!("the binding of `{subject}` is not the approved one"),
            ),
            None => diagnostic,
        },
        CauseKind::Claim => in_approval(
            approval.and_then(|approval| approval.field_span("claim")),
            "the entry's claim is not the approved one".to_owned(),
            diagnostic,
        ),
        CauseKind::Selection => in_approval(
            approval.and_then(|approval| approval.selection_span(subject)),
            format!("`{subject}` names no test"),
            diagnostic,
        ),
        CauseKind::Toolchain => in_approval(
            approval.and_then(|approval| approval.field_span("toolchain")),
            "the toolchain is not the approved one".to_owned(),
            diagnostic,
        ),
    }
}

/// Where the binding of `leaf` is written: its recipe in the project file,
/// or else the approval's `bindings` entry of it.
fn recipe_span(
    snapshot: Option<&SourceSnapshot>,
    approval: Option<&Approval>,
    leaf: &str,
) -> Option<(String, ByteSpan)> {
    let approval = approval?;
    let project = snapshot.map(|snapshot| snapshot.project().project());
    project
        .and_then(|project| {
            let target = project
                .targets()
                .iter()
                .find(|target| target.name() == approval.target())?;
            let recipe = target
                .recipes()
                .iter()
                .find(|recipe| recipe.key() == leaf)?;
            Some((project.source_id().to_owned(), recipe.span()))
        })
        .or_else(|| {
            approval
                .binding_span(leaf)
                .map(|span| (approval.source_id().to_owned(), span))
        })
}

/// `@project.staleApproval`, at the `format` field of `approval` when the
/// document exists and with no location otherwise, related to each of
/// `causes`.
fn stale(
    message: String,
    approval: Option<&Approval>,
    causes: &[Cause],
    snapshot: Option<&SourceSnapshot>,
) -> Diagnostic {
    let mut diagnostic = match approval.and_then(|approval| {
        approval
            .field_span("format")
            .map(|span| (approval.source_id(), span))
    }) {
        Some((source_id, span)) => {
            Diagnostic::new(DiagnosticCode::ProjectStaleApproval, span, message)
                .with_source_id(source_id)
        }
        None => Diagnostic::new(
            DiagnosticCode::ProjectStaleApproval,
            ByteSpan::empty_at(0),
            message,
        ),
    };
    for cause in causes {
        diagnostic = related(diagnostic, cause, approval, snapshot);
    }
    diagnostic
}

/// `@grant.invalidBinding` at the recipe of the first `@binding` cause of
/// `causes`, related to every other cause: an unapproved grant binding.
fn unapproved(
    approval: Option<&Approval>,
    causes: &[Cause],
    snapshot: Option<&SourceSnapshot>,
) -> Option<Diagnostic> {
    let first = causes
        .iter()
        .position(|cause| cause.kind == CauseKind::Binding)?;
    let leaf = &causes.get(first)?.subject;
    let message =
        format!("the binding of `{leaf}` is not the one the pinned approval approved");
    let mut diagnostic = match recipe_span(snapshot, approval, leaf) {
        Some((source_id, span)) => {
            Diagnostic::new(DiagnosticCode::GrantInvalidBinding, span, message)
                .with_source_id(source_id)
        }
        None => Diagnostic::new(
            DiagnosticCode::GrantInvalidBinding,
            ByteSpan::empty_at(0),
            message,
        ),
    };
    for (index, cause) in causes.iter().enumerate() {
        if index != first {
            diagnostic = related(diagnostic, cause, approval, snapshot);
        }
    }
    Some(diagnostic)
}

/// The pin `expectations` names, decided over the approvals `found` in
/// `snapshot` for a command whose target is `target`, `None` for a command
/// over the whole workspace. With no pin, `Ok(None)`. With
/// `--expect-approval D`, three conditions: `D` is among `found`; it is
/// `@current`; and it is the approval of `target` when the command names
/// one, or in force for its own target otherwise.
///
/// # Errors
///
/// The one diagnostic of the first condition that fails: `@grant.invalidBinding`
/// at the recipe when `D`'s causes hold `@binding`, related to the other
/// causes; otherwise `@project.staleApproval` at `D`'s `format` field (or
/// that of the approval found in its place, or no location when there is
/// none), related to each cause.
pub fn admit(
    expectations: &Expectations,
    snapshot: Option<&SourceSnapshot>,
    found: &[ApprovalState],
    target: Option<&str>,
) -> Result<Option<Pinned>, Box<Diagnostic>> {
    let Some(pin) = expectations.approval.as_deref() else {
        return Ok(None);
    };
    let documents = snapshot.map(approvals).unwrap_or_default();
    let document_of = |target: &str| {
        documents
            .iter()
            .find(|document| document.target() == target)
    };
    let Some(pinned) = found.iter().find(|approval| approval.identity == pin) else {
        // Missing or replaced: the document found in its place, if any.
        let in_place = match target {
            Some(target) => document_of(target),
            None if documents.len() == 1 => documents.first(),
            None => None,
        };
        return Err(Box::new(stale(
            format!("the pinned approval `{pin}` is not among the approvals found"),
            in_place,
            &[],
            snapshot,
        )));
    };
    let document = document_of(&pinned.target);
    if pinned.state != ApprovalStatus::Current {
        if let Some(diagnostic) = unapproved(document, &pinned.causes, snapshot) {
            return Err(Box::new(diagnostic));
        }
        return Err(Box::new(stale(
            format!(
                "the pinned approval `{pin}` of `{}` is {}",
                pinned.target,
                pinned.state.as_atom()
            ),
            document,
            &pinned.causes,
            snapshot,
        )));
    }
    if let Some(target) = target
        && target != pinned.target
    {
        return Err(Box::new(stale(
            format!(
                "the pinned approval `{pin}` is the approval of `{}`, not of `{target}`",
                pinned.target
            ),
            document,
            &[],
            snapshot,
        )));
    }
    Ok(Some(Pinned {
        target: pinned.target.clone(),
        identity: pinned.identity.clone(),
    }))
}

/// The preconditions `expectations` names, decided together on the snapshot
/// a command read first, before it plans, runs, or writes: the expected
/// revision against `revision`, the snapshot's (`None` where no snapshot
/// was taken, which no expected revision equals), and the pin, by
/// [`admit`] over the approvals `found` in `snapshot` for `target`. With
/// neither, `Ok(None)`.
///
/// # Errors
///
/// Every precondition that does not hold, in the envelope's order: a
/// `@tool.stalePlan` for the expected revision, with no location, and the
/// one diagnostic of the pin.
pub fn preconditions(
    expectations: &Expectations,
    revision: Option<&str>,
    snapshot: Option<&SourceSnapshot>,
    found: &[ApprovalState],
    target: Option<&str>,
) -> Result<Option<Pinned>, Vec<Diagnostic>> {
    let mut unmet = Vec::new();
    if let Some(expected) = &expectations.revision
        && revision != Some(expected.as_str())
    {
        let message = match revision {
            Some(revision) => format!(
                "the workspace is at revision `{revision}`, not the expected `{expected}`"
            ),
            None => format!(
                "the workspace has no revision, since no snapshot was taken: the expected \
                 `{expected}` matches nothing"
            ),
        };
        unmet.push(Diagnostic::new(
            DiagnosticCode::ToolStalePlan,
            ByteSpan::empty_at(0),
            message,
        ));
    }
    let pinned = match admit(expectations, snapshot, found, target) {
        Ok(pinned) => pinned,
        Err(refusal) => {
            unmet.push(*refusal);
            None
        }
    };
    if unmet.is_empty() {
        Ok(pinned)
    } else {
        Err(crate::snapshot::sorted(unmet))
    }
}

/// The writer's second decision, on the states `after` of its staged
/// result `snapshot`, before its first move: the pinned approval must still
/// be `@current` there.
///
/// # Errors
///
/// `@tool.actionDenied`, with no location, related to every cause the staged
/// result knows, in the order of Q9.
pub fn admit_result(
    pinned: &Pinned,
    snapshot: &SourceSnapshot,
    after: &[ApprovalState],
) -> Result<(), Box<Diagnostic>> {
    let now = after
        .iter()
        .find(|approval| approval.target == pinned.target);
    if now.is_some_and(|approval| approval.state == ApprovalStatus::Current) {
        return Ok(());
    }
    let documents = approvals(snapshot);
    let document = documents
        .iter()
        .find(|document| document.target() == pinned.target);
    let mut diagnostic = Diagnostic::new(
        DiagnosticCode::ToolActionDenied,
        ByteSpan::empty_at(0),
        format!(
            "the result would void the pinned approval `{}` of `{}`",
            pinned.identity, pinned.target
        ),
    );
    for cause in now
        .map(|approval| approval.causes.as_slice())
        .unwrap_or_default()
    {
        diagnostic = related(diagnostic, cause, document, Some(snapshot));
    }
    Err(Box::new(diagnostic))
}
