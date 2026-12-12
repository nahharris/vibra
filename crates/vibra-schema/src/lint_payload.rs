//! The `lint` payload.
//!
//! `docs/spec/05-tooling.md`, "Command payloads": `accepted`, the verdict of
//! the result the command wrote or previewed; `plan`, the one plan of every
//! safe fix of the check's diagnostics, or `null` when there is none;
//! `applied` and `resultingRevision`, the commit fields every writer shares,
//! as for an `edit` (`docs/roadmap/v0.0.2/m3/spec-questions.md`, Q22, Q47,
//! Q50).

use serde::Serialize;

use crate::edit_plan::EditPlanDocument;

/// The `lint` payload.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LintPayload {
    /// The verdict of the result the command wrote or previewed: `true`
    /// exactly when the result is `@command.ok`.
    pub accepted: bool,
    /// The plan of every safe fix, or `null` when the check offers none or
    /// the command was refused before its plan.
    pub plan: Option<EditPlanDocument>,
    /// Whether the command was not refused and every document of the plan
    /// is written, as for an `edit`.
    pub applied: bool,
    /// The revision of the tree a write produced, `null` when that tree has
    /// no snapshot or no write produced one; for a command that was not
    /// refused and has no document to write, the snapshot's.
    pub resulting_revision: Option<String>,
}

impl LintPayload {
    /// The exhausted form (Q28): no plan, not accepted, since the result
    /// is then `@command.diagnostics`, and the commit fields `applied` and
    /// `resultingRevision` kept.
    #[must_use]
    pub fn exhausted(&self) -> Self {
        Self {
            accepted: false,
            plan: None,
            applied: self.applied,
            resulting_revision: self.resulting_revision.clone(),
        }
    }
}
