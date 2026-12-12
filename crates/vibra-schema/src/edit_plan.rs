//! The edit plan document and the payload of `project add`, `project
//! remove`, and every `edit`.
//!
//! `urn:vibra:schema:v2:editPlan` is `EditPlan`, version 2
//! (`docs/spec/05-tooling.md`, "Transactional edit plans";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q49): `{schemaVersion,
//! toolVersion, workspaceRevision, operations, documents, edits,
//! resultingDiagnostics, postconditions, voids, complete}`. The `edit`
//! payload is `{plan, applied, resultingRevision}` ("Command payloads"), and
//! its exhausted form keeps `applied` and `resultingRevision` and drops the
//! plan (Q28). An edit's span is a [`SpanDocument`] and a resulting
//! diagnostic a [`DiagnosticDocument`], the one JSON form of each; a void's
//! causes are the [`ApprovalCause`]s an approval's state uses.

use serde::Serialize;

use crate::diagnostic::{DiagnosticDocument, SpanDocument};
use crate::envelope::ApprovalCause;

/// One operation record as the caller wrote it, `kind` its atom and
/// `subject` an atom's canonical text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind")]
pub enum OperationDocument {
    /// The node of a slot replaced.
    #[serde(rename = "@replace")]
    Replace {
        /// The slot.
        subject: String,
        /// The source text of the new node.
        text: String,
    },
    /// Items appended to a container.
    #[serde(rename = "@insert")]
    Insert {
        /// The container.
        subject: String,
        /// The source text of the items.
        text: String,
    },
    /// The node of a slot removed.
    #[serde(rename = "@remove")]
    Remove {
        /// The slot.
        subject: String,
    },
    /// A declaration and every reference to it renamed.
    #[serde(rename = "@rename")]
    Rename {
        /// The declaration.
        subject: String,
        /// The new name.
        name: String,
    },
    /// The imports of a module organized.
    #[serde(rename = "@imports")]
    Imports {
        /// The module's workspace path.
        path: String,
    },
    /// One safe fix applied.
    #[serde(rename = "@fix")]
    Fix {
        /// The diagnostic's subject.
        subject: String,
    },
    /// A document formatted.
    #[serde(rename = "@format")]
    Format {
        /// The document's workspace path.
        path: String,
    },
}

/// What a plan does to a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ChangeDocument {
    /// An existing document whose bytes change.
    #[serde(rename = "@changed")]
    Changed,
    /// A document the plan creates.
    #[serde(rename = "@created")]
    Created,
    /// A document the plan removes.
    #[serde(rename = "@removed")]
    Removed,
}

/// One affected document: `{path, change, revision, written, durable}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PlanDocumentRecord {
    /// The confined workspace path.
    pub path: String,
    /// What the plan does to it.
    pub change: ChangeDocument,
    /// The digest of its exact bytes; `null` exactly for a created document.
    pub revision: Option<String>,
    /// Whether its move returned.
    pub written: bool,
    /// Whether its directory was flushed after its move.
    pub durable: bool,
}

/// The node an edit was computed against.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyntaxIdentityDocument {
    /// `<sourceId>#<start>-<end>`.
    pub node_id: String,
    /// The node's kind atom.
    pub syntax_kind: String,
}

/// One edit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditDocument {
    /// The confined workspace path.
    pub path: String,
    /// The replaced bytes, a half-open UTF-8 byte span of the document as
    /// captured.
    pub span: SpanDocument,
    /// The replacement text.
    pub replacement: String,
    /// The node the edit was computed against.
    pub syntax_identity: SyntaxIdentityDocument,
    /// The digest of the replaced bytes.
    pub fingerprint: String,
}

/// The kind of a postcondition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum PostconditionKindDocument {
    /// A declaration's anchor.
    #[serde(rename = "@nominal")]
    Nominal,
    /// A declaration's claim.
    #[serde(rename = "@claim")]
    Claim,
    /// A declaration's witness.
    #[serde(rename = "@witness")]
    Witness,
    /// A procedure's written `performs` row.
    #[serde(rename = "@ceiling")]
    Ceiling,
    /// A declaration's checked performed row.
    #[serde(rename = "@effects")]
    Effects,
    /// A target's admission ceiling.
    #[serde(rename = "@admission")]
    Admission,
    /// A binding's recipe identity.
    #[serde(rename = "@recipe")]
    Recipe,
}

/// One use or checker choice whose bound identity differs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UseDocument {
    /// The token ordinal.
    pub site: u64,
    /// The identity bound before, `null` when the use gains its target.
    pub before: Option<String>,
    /// The identity bound after, `null` when the use loses its target.
    pub after: Option<String>,
}

/// One identity or fact the result changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PostconditionDocument {
    /// The declaration's identity, or the entry's.
    pub declaration: String,
    /// What changed.
    pub kind: PostconditionKindDocument,
    /// The leaf of a `@recipe`; `null` for every other kind.
    pub subject: Option<String>,
    /// The identity or canonical text before.
    pub before: Option<String>,
    /// The identity or canonical text after.
    pub after: Option<String>,
    /// The per-use facts of a `@witness`; `null` for every other kind.
    pub uses: Option<Vec<UseDocument>>,
}

/// `Voided`: one approval current for the snapshot before that the result
/// would void.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VoidedRecord {
    /// The approved target.
    pub target: String,
    /// The approval document's identity.
    pub identity: String,
    /// Every independently known cause, in kind order; never empty.
    pub causes: Vec<ApprovalCause>,
}

/// `EditPlan`, version 2.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditPlanDocument {
    /// The version of this contract.
    pub schema_version: u32,
    /// The toolchain version.
    pub tool_version: String,
    /// The revision of the snapshot before, or `null`.
    pub workspace_revision: Option<String>,
    /// The operation records as written.
    pub operations: Vec<OperationDocument>,
    /// Every affected document, sorted by path.
    pub documents: Vec<PlanDocumentRecord>,
    /// Every edit, sorted by path then span.
    pub edits: Vec<EditDocument>,
    /// Every diagnostic of the staged workspace.
    pub resulting_diagnostics: Vec<DiagnosticDocument>,
    /// Every identity and fact the result changes.
    pub postconditions: Vec<PostconditionDocument>,
    /// Every approval the result would void.
    pub voids: Vec<VoidedRecord>,
    /// Whether the plan's semantic facts are available.
    pub complete: bool,
}

/// The payload of `project add`, `project remove`, and every `edit`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditPayload {
    /// The plan, or `null` when none was staged.
    pub plan: Option<EditPlanDocument>,
    /// Whether the command was not refused and every document of the plan
    /// is written.
    pub applied: bool,
    /// The revision of the tree a write produced, `null` when that tree has
    /// no snapshot or no write produced one; for a plan with no document
    /// that was not refused, the snapshot's.
    pub resulting_revision: Option<String>,
}

impl EditPayload {
    /// The exhausted form (Q28): no plan, and the commit fields `applied`
    /// and `resultingRevision` kept.
    #[must_use]
    pub fn exhausted(&self) -> Self {
        Self {
            plan: None,
            applied: self.applied,
            resulting_revision: self.resulting_revision.clone(),
        }
    }
}
