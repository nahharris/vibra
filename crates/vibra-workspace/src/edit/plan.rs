//! The edit plan: the operations as written, the documents with their change
//! and revision, the edits, the resulting diagnostics, the postconditions,
//! the approvals voided, and whether the plan's facts are complete.
//!
//! `docs/spec/05-tooling.md`, "Transactional edit plans" (`EditPlan`,
//! version 2), and `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q12, Q13,
//! Q18, Q19, Q42, Q47, Q49. [`PlanBuilder`] collects what a planner computed
//! and orders it: edits by path then span, postconditions by declaration
//! then kind, voids by target, each void's causes in the order of Q9. Two
//! edits whose spans overlap or nest are no plan: [`PlanBuilder::build`]
//! answers [`Planned::Invalid`] with the plan as built and
//! `@tool.invalidPlan`, a typed refusal and never a trap (Q18).
//!
//! Nothing here computes an edit or writes a file: the planners of steps
//! 17, 30, 31, and 32 compute the edits, and the publisher of step 19 sets
//! each document's `written` and `durable`. [`fixtures`] holds the plans the
//! tests of those steps reuse.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use sha2::{Digest, Sha256};
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, DocumentRevision};
use vibra_syntax::source::Atom;
use vibra_syntax::{CstNode, is_identifier, is_reserved_word, parse_data};
use vibra_types::PRELUDE;

use super::OperationKind;
use crate::approval::Cause;
use crate::slot::{Subject, is_confined, parse_subject};

/// The version of the `EditPlan` document.
pub const SCHEMA_VERSION: u32 = 2;

/// The side of a per-use fact that became unavailable (Q49).
pub const UNAVAILABLE: &str = "@unavailable";

/// `sha256:` and the lower-case hexadecimal SHA-256 of `bytes`: an edit's
/// fingerprint, the digest of the bytes it replaces (Q13).
#[must_use]
pub fn digest(bytes: &[u8]) -> String {
    let mut text = String::from("sha256:");
    for byte in Sha256::digest(bytes) {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// The revision of a document whose exact bytes are `bytes`: their
/// [`digest`], the preimage a `source` revision record contributes, and the
/// revision a fix's `expectedRevision` names (Q12).
#[must_use]
pub fn document_revision(bytes: &[u8]) -> DocumentRevision {
    DocumentRevision::new(digest(bytes))
}

/// An atom, held as its one canonical text, `@` included: the `subject` of
/// an operation record (Q48). Two spellings of one atom are one value.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AtomText(String);

impl AtomText {
    /// The atom `text` is, when it is exactly one atom of the data grammar,
    /// held as its canonical text; `None` for anything else.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let document = parse_data(None, text.as_bytes());
        if !document.diagnostics().is_empty() {
            return None;
        }
        let whole = ByteSpan::new(0, text.len());
        let atom = match document.root().map(CstNode::children) {
            Some([node]) if node.span() == whole => Atom::of(node, text)?,
            _ => return None,
        };
        atom.canonical().map(Self)
    }

    /// The canonical text, `@` included.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One operation record as the caller wrote it (05: "`operations` lists the
/// operation records as the caller wrote them, each `subject` an atom").
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operation {
    /// `{kind: @replace subject text}`: the node of a slot replaced by the
    /// text of one node of its kind.
    Replace {
        /// The slot.
        subject: AtomText,
        /// The source text of the new node.
        text: String,
    },
    /// `{kind: @insert subject text}`: items appended to a container.
    Insert {
        /// The container.
        subject: AtomText,
        /// The source text of the items.
        text: String,
    },
    /// `{kind: @remove subject}`: the node of a slot removed.
    Remove {
        /// The slot.
        subject: AtomText,
    },
    /// `{kind: @rename subject name}`: a declaration and every reference to
    /// it renamed.
    Rename {
        /// The declaration.
        subject: AtomText,
        /// The new name.
        name: String,
    },
    /// `{kind: @imports path}`: the imports of a module organized.
    Imports {
        /// The module's workspace path.
        path: String,
    },
    /// `{kind: @fix subject}`: one safe fix applied.
    Fix {
        /// The diagnostic's subject.
        subject: AtomText,
    },
    /// `{kind: @format path}`: a document formatted.
    Format {
        /// The document's workspace path.
        path: String,
    },
}

impl Operation {
    /// The operation's kind.
    #[must_use]
    pub const fn kind(&self) -> OperationKind {
        match self {
            Self::Replace { .. } => OperationKind::Replace,
            Self::Insert { .. } => OperationKind::Insert,
            Self::Remove { .. } => OperationKind::Remove,
            Self::Rename { .. } => OperationKind::Rename,
            Self::Imports { .. } => OperationKind::Imports,
            Self::Fix { .. } => OperationKind::Fix,
            Self::Format { .. } => OperationKind::Format,
        }
    }

    /// The `kind` atom of the record, `@` included.
    #[must_use]
    pub const fn kind_atom(&self) -> &'static str {
        match self {
            Self::Replace { .. } => "@replace",
            Self::Insert { .. } => "@insert",
            Self::Remove { .. } => "@remove",
            Self::Rename { .. } => "@rename",
            Self::Imports { .. } => "@imports",
            Self::Fix { .. } => "@fix",
            Self::Format { .. } => "@format",
        }
    }

    /// The `subject`, for the records that have one.
    #[must_use]
    pub const fn subject(&self) -> Option<&AtomText> {
        match self {
            Self::Replace { subject, .. }
            | Self::Insert { subject, .. }
            | Self::Remove { subject }
            | Self::Rename { subject, .. }
            | Self::Fix { subject } => Some(subject),
            Self::Imports { .. } | Self::Format { .. } => None,
        }
    }

    /// Why the record can be planned in no workspace: a fault of its
    /// spelling alone, which states nothing of the tree, so a command
    /// answers it as invalid input before it asks for its hold
    /// (`docs/roadmap/v0.0.2/m3/spec-questions.md`, Q68). A subject that is
    /// no slot atom (`@workspace`, a diagnostic code), a `NEWNAME` that is no
    /// identifier or is a reserved word or a prelude name, and a path that is
    /// not confined beneath the workspace root are such faults; `None` when
    /// only the capture can refuse the record.
    #[must_use]
    pub fn spelling_fault(&self) -> Option<String> {
        if let Some(subject) = self.subject() {
            match parse_subject(subject.as_str()) {
                Err(invalid) => return Some(invalid.reason().to_owned()),
                Ok(Subject::Atom(_)) => {}
                Ok(_) => {
                    return Some(format!(
                        "the subject {} is no atom: an edit's subject names a slot",
                        subject.as_str()
                    ));
                }
            }
        }
        match self {
            Self::Rename { name, .. } => name_fault(name),
            Self::Imports { path } | Self::Format { path } if !is_confined(path) => {
                Some(format!(
                    "`{path}` is no module of the workspace's local units: a \
                     module's path is confined beneath the workspace root"
                ))
            }
            _ => None,
        }
    }
}

/// Why `name` cannot be a `NEWNAME`: it is no identifier, or it is a
/// reserved word or a prelude name.
#[must_use]
pub fn name_fault(name: &str) -> Option<String> {
    if !is_identifier(name) {
        return Some(format!(
            "`{name}` is no identifier: `NEWNAME` is one letter, then letters and digits"
        ));
    }
    if is_reserved_word(name) {
        return Some(format!(
            "`{name}` is a reserved word: no declaration is named by one"
        ));
    }
    if PRELUDE.contains(&name) {
        return Some(format!(
            "`{name}` is a prelude name: resolution reserves it"
        ));
    }
    None
}

/// What a plan does to a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    /// An existing document whose bytes the plan changes.
    Changed,
    /// A document the plan creates.
    Created,
    /// A document the plan removes.
    Removed,
}

impl Change {
    /// The atom, `@` included.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Changed => "@changed",
            Self::Created => "@created",
            Self::Removed => "@removed",
        }
    }
}

/// One document a plan affects: `{path, change, revision, written,
/// durable}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanDocument {
    /// The confined workspace path.
    pub path: String,
    /// What the plan does to it.
    pub change: Change,
    /// The revision of the document's exact bytes in the capture (Q12);
    /// `None` exactly for a created document.
    pub revision: Option<DocumentRevision>,
    /// The one commit indicator of Q47: `false` in a preview, `true` once the
    /// document's move (its rename or its unlink) returned.
    pub written: bool,
    /// The durability statement of Q47: `true` once the document's directory
    /// was flushed after its move. Never `true` for a document not written.
    pub durable: bool,
}

/// The node an edit replaces, as the position query names it (Q13).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxIdentity {
    /// `<sourceId>#<start>-<end>` of the replaced node.
    pub node_id: String,
    /// The node's kind atom, `@` included.
    pub syntax_kind: String,
}

impl SyntaxIdentity {
    /// The identity of the node of kind `syntax_kind` at `span` of the
    /// document `path`.
    #[must_use]
    pub fn new(path: &str, span: ByteSpan, syntax_kind: impl Into<String>) -> Self {
        Self {
            node_id: format!("{path}#{}-{}", span.start(), span.end()),
            syntax_kind: syntax_kind.into(),
        }
    }
}

/// One edit: a half-open byte span of a document and the text that replaces
/// it, with the identity of the node it was computed against and the
/// fingerprint of the bytes it replaces (05; Q13).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    /// The confined workspace path.
    pub path: String,
    /// The replaced bytes.
    pub span: ByteSpan,
    /// The replacement text.
    pub replacement: String,
    /// The node the edit was computed against.
    pub syntax_identity: SyntaxIdentity,
    /// [`digest`] of the replaced bytes.
    pub fingerprint: String,
}

impl Edit {
    /// The edit that replaces `replaced`, the bytes at `span` of `path`, by
    /// `replacement`; the node there has kind `syntax_kind`.
    #[must_use]
    pub fn new(
        path: impl Into<String>,
        span: ByteSpan,
        replacement: impl Into<String>,
        syntax_kind: impl Into<String>,
        replaced: &[u8],
    ) -> Self {
        let path = path.into();
        Self {
            syntax_identity: SyntaxIdentity::new(&path, span, syntax_kind),
            fingerprint: digest(replaced),
            path,
            span,
            replacement: replacement.into(),
        }
    }

    /// The edit of `span` of the document whose bytes are `document`;
    /// `None` when the span is not inside the document.
    #[must_use]
    pub fn of_document(
        path: impl Into<String>,
        span: ByteSpan,
        replacement: impl Into<String>,
        syntax_kind: impl Into<String>,
        document: &[u8],
    ) -> Option<Self> {
        let replaced = document.get(span.start()..span.end())?;
        Some(Self::new(path, span, replacement, syntax_kind, replaced))
    }

    /// The one edit of a document the plan creates: at `path#0-0`, with the
    /// fingerprint of the empty byte string (Q13).
    #[must_use]
    pub fn create(
        path: impl Into<String>,
        contents: impl Into<String>,
        syntax_kind: impl Into<String>,
    ) -> Self {
        Self::new(path, ByteSpan::empty_at(0), contents, syntax_kind, &[])
    }
}

/// The kind of a postcondition: an identity or a fact of the local units the
/// result changes (Q19, Q49).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostconditionKind {
    /// A declaration's anchor.
    Nominal,
    /// A declaration's claim.
    Claim,
    /// A declaration's witness, with the per-use facts that differ.
    Witness,
    /// A procedure's written `performs` row.
    Ceiling,
    /// A declaration's checked performed row.
    Effects,
    /// A target's admission ceiling, under its entry's identity.
    Admission,
    /// A binding's recipe identity, under its entry's identity.
    Recipe,
}

impl PostconditionKind {
    /// Every kind.
    pub const ALL: [Self; 7] = [
        Self::Nominal,
        Self::Claim,
        Self::Witness,
        Self::Ceiling,
        Self::Effects,
        Self::Admission,
        Self::Recipe,
    ];

    /// The atom, `@` included, by which postconditions of one declaration
    /// are ordered.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Nominal => "@nominal",
            Self::Claim => "@claim",
            Self::Witness => "@witness",
            Self::Ceiling => "@ceiling",
            Self::Effects => "@effects",
            Self::Admission => "@admission",
            Self::Recipe => "@recipe",
        }
    }
}

/// One use or checker choice of a declaration whose bound identity differs
/// between the two snapshots: `{site, before, after}` (Q49, Q57).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UseChange {
    /// The token ordinal of the use, or of the application's first token for
    /// a choice, in the canonical text of the declaration after the edit.
    pub site: u64,
    /// The identity bound there before: `None` when the use gains its
    /// target, [`UNAVAILABLE`] when the fact was unavailable.
    pub before: Option<String>,
    /// The identity bound there after: `None` when the use loses its
    /// target, [`UNAVAILABLE`] when the fact became unavailable.
    pub after: Option<String>,
}

/// One identity or fact of the local units the result changes:
/// `{declaration, kind, subject, before, after, uses}` (05; Q19, Q49).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Postcondition {
    /// The declaration's identity; the entry's for `@admission` and
    /// `@recipe`.
    pub declaration: String,
    /// What changed.
    pub kind: PostconditionKind,
    /// The binding's leaf for `@recipe`; `None` for every other kind.
    pub subject: Option<String>,
    /// The identity or the canonical text before; `None` when it appears.
    pub before: Option<String>,
    /// The identity or the canonical text after; `None` when it
    /// disappears.
    pub after: Option<String>,
    /// The per-use facts that differ, for `@witness`; the JSON form carries
    /// them for `@witness` only.
    pub uses: Vec<UseChange>,
}

impl Postcondition {
    /// A postcondition of `kind` with no subject and no uses: `@nominal`,
    /// `@claim`, `@ceiling`, `@effects`, or `@admission`.
    #[must_use]
    pub fn fact(
        declaration: impl Into<String>,
        kind: PostconditionKind,
        before: Option<String>,
        after: Option<String>,
    ) -> Self {
        Self {
            declaration: declaration.into(),
            kind,
            subject: None,
            before,
            after,
            uses: Vec::new(),
        }
    }

    /// A `@witness` postcondition with the per-use facts that differ.
    #[must_use]
    pub fn witness(
        declaration: impl Into<String>,
        before: Option<String>,
        after: Option<String>,
        uses: Vec<UseChange>,
    ) -> Self {
        Self {
            uses,
            ..Self::fact(declaration, PostconditionKind::Witness, before, after)
        }
    }

    /// A `@recipe` postcondition: the binding `leaf` of the target whose
    /// entry is `entry`, with the recipe identities before and after.
    #[must_use]
    pub fn recipe(
        entry: impl Into<String>,
        leaf: impl Into<String>,
        before: Option<String>,
        after: Option<String>,
    ) -> Self {
        Self {
            subject: Some(leaf.into()),
            ..Self::fact(entry, PostconditionKind::Recipe, before, after)
        }
    }
}

/// One approval current for the snapshot before that the result would void:
/// `{target, identity, causes}` (05, "Command payloads"; Q49). The causes are
/// the one list of causes an approval's state uses (Q9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voided {
    /// The approved target, an atom.
    pub target: String,
    /// The approval document's identity.
    pub identity: String,
    /// Every independently known cause, in the order of Q9.
    pub causes: Vec<Cause>,
}

/// An edit plan, version 2 (05; Q49).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditPlan {
    /// The toolchain version.
    pub tool_version: String,
    /// The revision of the snapshot the plan was computed against; `None`
    /// when the state before had no snapshot (Q45).
    pub workspace_revision: Option<String>,
    /// The operation records as written, in order.
    pub operations: Vec<Operation>,
    /// Every affected document, sorted by path.
    pub documents: Vec<PlanDocument>,
    /// Every edit, sorted by path then span, no two overlapping.
    pub edits: Vec<Edit>,
    /// Every diagnostic of the staged workspace, or of the staged capture
    /// when it could not finish.
    pub resulting_diagnostics: Vec<Diagnostic>,
    /// Every identity and fact the result changes, sorted by declaration
    /// then kind; empty when the plan is incomplete.
    pub postconditions: Vec<Postcondition>,
    /// Every approval the result would void, sorted by target.
    pub voids: Vec<Voided>,
    /// `false` when the plan's semantic facts are unavailable (Q45, Q47).
    pub complete: bool,
}

impl EditPlan {
    /// The version of the plan document.
    #[must_use]
    pub const fn schema_version(&self) -> u32 {
        SCHEMA_VERSION
    }

    /// Whether every document of the plan is written: the `applied` of the
    /// `edit` payload (Q47).
    #[must_use]
    pub fn applied(&self) -> bool {
        self.documents.iter().all(|document| document.written)
    }

    /// Records that the move of the document `path` returned: it is
    /// `written`. `false` when the plan has no such document.
    pub fn record_move(&mut self, path: &str) -> bool {
        self.documents
            .iter_mut()
            .find(|document| document.path == path)
            .map(|document| document.written = true)
            .is_some()
    }

    /// Records that the directory flush after the move of the document
    /// `path` returned: it is `durable`. `false`, and nothing recorded, when
    /// the plan has no such document or it was not written.
    pub fn record_flush(&mut self, path: &str) -> bool {
        self.documents
            .iter_mut()
            .find(|document| document.path == path && document.written)
            .map(|document| document.durable = true)
            .is_some()
    }
}

/// What [`PlanBuilder::build`] answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Planned {
    /// A plan with sorted, non-overlapping edits and sorted postconditions
    /// and voids.
    Plan(EditPlan),
    /// The plan as built, two of whose edits overlap or nest, and the
    /// `@tool.invalidPlan` that refuses it (Q18, Q42): the caller answers
    /// `@command.diagnostics` with `applied: false`.
    Invalid(EditPlan, Diagnostic),
}

impl Planned {
    /// The plan, valid or not.
    #[must_use]
    pub fn plan(&self) -> &EditPlan {
        match self {
            Self::Plan(plan) | Self::Invalid(plan, _) => plan,
        }
    }

    /// The plan, valid or not, by value.
    #[must_use]
    pub fn into_plan(self) -> EditPlan {
        match self {
            Self::Plan(plan) | Self::Invalid(plan, _) => plan,
        }
    }
}

/// Collects what a planner computed and builds the plan: the documents are
/// derived from the edits' paths and the removals, each with the revision of
/// its captured bytes, and every list is ordered.
#[derive(Clone, Debug)]
pub struct PlanBuilder {
    tool_version: String,
    workspace_revision: Option<String>,
    captured: BTreeMap<String, DocumentRevision>,
    removed: BTreeMap<String, DocumentRevision>,
    operations: Vec<Operation>,
    edits: Vec<Edit>,
    diagnostics: Vec<Diagnostic>,
    postconditions: Vec<Postcondition>,
    voids: Vec<Voided>,
    complete: bool,
}

impl PlanBuilder {
    /// A builder of a plan of the toolchain `tool_version` against the
    /// snapshot of revision `workspace_revision`, or against a state that had
    /// no snapshot.
    #[must_use]
    pub fn new(
        tool_version: impl Into<String>,
        workspace_revision: Option<String>,
    ) -> Self {
        Self {
            tool_version: tool_version.into(),
            workspace_revision,
            captured: BTreeMap::new(),
            removed: BTreeMap::new(),
            operations: Vec::new(),
            edits: Vec::new(),
            diagnostics: Vec::new(),
            postconditions: Vec::new(),
            voids: Vec::new(),
            complete: true,
        }
    }

    /// The capture holds `bytes` at `path`: an edit of `path` changes an
    /// existing document of that revision. An edited path the capture does
    /// not hold is a document the plan creates.
    #[must_use]
    pub fn captured(mut self, path: impl Into<String>, bytes: &[u8]) -> Self {
        self.captured.insert(path.into(), document_revision(bytes));
        self
    }

    /// The operation record `operation`, after those added before.
    #[must_use]
    pub fn operation(mut self, operation: Operation) -> Self {
        self.operations.push(operation);
        self
    }

    /// The edit `edit`.
    #[must_use]
    pub fn edit(mut self, edit: Edit) -> Self {
        self.edits.push(edit);
        self
    }

    /// The plan removes the captured document `path`, whose bytes are
    /// `bytes`.
    #[must_use]
    pub fn remove(mut self, path: impl Into<String>, bytes: &[u8]) -> Self {
        self.removed.insert(path.into(), document_revision(bytes));
        self
    }

    /// The diagnostics of the staged workspace.
    #[must_use]
    pub fn diagnostics(
        mut self,
        diagnostics: impl IntoIterator<Item = Diagnostic>,
    ) -> Self {
        self.diagnostics.extend(diagnostics);
        self
    }

    /// The postcondition `postcondition`.
    #[must_use]
    pub fn postcondition(mut self, postcondition: Postcondition) -> Self {
        self.postconditions.push(postcondition);
        self
    }

    /// The approval `voided` would void.
    #[must_use]
    pub fn voided(mut self, voided: Voided) -> Self {
        self.voids.push(voided);
        self
    }

    /// The plan's semantic facts are unavailable: its postconditions are
    /// empty, whatever was added (Q45).
    #[must_use]
    pub const fn incomplete(mut self) -> Self {
        self.complete = false;
        self
    }

    /// The plan. Edits are sorted by path, then span start, then span end,
    /// edits with one span keeping their order; postconditions by
    /// declaration, then the kind's atom; voids by target, and each void's
    /// causes by kind. Two edits of one path whose spans overlap or nest,
    /// and an edit of a document the plan removes, are
    /// [`Planned::Invalid`]; spans that only touch, `3..5` and `5..7`, do
    /// not overlap.
    #[must_use]
    pub fn build(self) -> Planned {
        let Self {
            tool_version,
            workspace_revision,
            captured,
            removed,
            operations,
            mut edits,
            diagnostics,
            mut postconditions,
            mut voids,
            complete,
        } = self;
        edits.sort_by(|left, right| {
            (left.path.as_str(), left.span.start(), left.span.end()).cmp(&(
                right.path.as_str(),
                right.span.start(),
                right.span.end(),
            ))
        });
        if complete {
            postconditions.sort_by(|left, right| {
                (left.declaration.as_str(), left.kind.as_atom())
                    .cmp(&(right.declaration.as_str(), right.kind.as_atom()))
            });
        } else {
            postconditions.clear();
        }
        for voided in &mut voids {
            voided.causes.sort_by_key(|cause| cause.kind);
        }
        voids.sort_by(|left, right| left.target.cmp(&right.target));
        let documents = documents(&edits, &captured, &removed);
        let refusal = overlap(&edits, &removed);
        let plan = EditPlan {
            tool_version,
            workspace_revision,
            operations,
            documents,
            edits,
            resulting_diagnostics: diagnostics,
            postconditions,
            voids,
            complete,
        };
        match refusal {
            Some(diagnostic) => Planned::Invalid(plan, diagnostic),
            None => Planned::Plan(plan),
        }
    }
}

/// The documents of `edits` and `removed`, sorted by path: a removed one
/// with its captured revision, an edited one the capture holds as changed
/// with its revision, any other edited one as created.
fn documents(
    edits: &[Edit],
    captured: &BTreeMap<String, DocumentRevision>,
    removed: &BTreeMap<String, DocumentRevision>,
) -> Vec<PlanDocument> {
    let paths = edits
        .iter()
        .map(|edit| edit.path.as_str())
        .chain(removed.keys().map(String::as_str))
        .collect::<BTreeSet<_>>();
    paths
        .into_iter()
        .map(|path| {
            let (change, revision) = match (removed.get(path), captured.get(path)) {
                (Some(revision), _) => (Change::Removed, Some(revision.clone())),
                (None, Some(revision)) => (Change::Changed, Some(revision.clone())),
                (None, None) => (Change::Created, None),
            };
            PlanDocument {
                path: path.to_owned(),
                change,
                revision,
                written: false,
                durable: false,
            }
        })
        .collect()
}

/// The `@tool.invalidPlan` of the first pair of sorted edits of one path
/// whose spans overlap or nest, or of the first edit of a removed document;
/// `None` when there is none. The diagnostic has no location and relates
/// both spans, each in its document.
fn overlap(
    edits: &[Edit],
    removed: &BTreeMap<String, DocumentRevision>,
) -> Option<Diagnostic> {
    if let Some(edit) = edits.iter().find(|edit| removed.contains_key(&edit.path)) {
        return Some(
            Diagnostic::new(
                DiagnosticCode::ToolInvalidPlan,
                ByteSpan::empty_at(0),
                format!(
                    "the plan removes `{}` and edits it at {}..{}: the two operations nest",
                    edit.path,
                    edit.span.start(),
                    edit.span.end()
                ),
            )
            .with_related_source(edit.path.clone(), edit.span, "this edit lies in the removed document"),
        );
    }
    edits.windows(2).find_map(|pair| {
        let [first, second] = pair else {
            return None;
        };
        let overlaps =
            first.path == second.path && second.span.start() < first.span.end();
        overlaps.then(|| {
            let relation = if first.span.contains_span(second.span) {
                "nest"
            } else {
                "overlap"
            };
            Diagnostic::new(
                DiagnosticCode::ToolInvalidPlan,
                ByteSpan::empty_at(0),
                format!(
                    "the edits of `{}` at {}..{} and {}..{} {relation}",
                    first.path,
                    first.span.start(),
                    first.span.end(),
                    second.span.start(),
                    second.span.end()
                ),
            )
            .with_related_source(first.path.clone(), first.span, "the first edit")
            .with_related_source(
                second.path.clone(),
                second.span,
                "the second edit",
            )
        })
    })
}

/// The fixture plans the tests of steps 11, 17, 19, 30, 31, 32, and 34
/// reuse, each built through [`PlanBuilder`] over the fixture documents of
/// [`documents`](fixtures::documents). Their identities are digests of
/// labels: the plans are data, not the result of a planner.
pub mod fixtures {
    use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};

    use super::{
        AtomText, Edit, EditPlan, Operation, PlanBuilder, Postcondition,
        PostconditionKind, UseChange, Voided, digest,
    };
    use crate::approval::{Cause, CauseKind};

    /// The workspace revision every fixture plan was computed against.
    #[must_use]
    pub fn revision() -> String {
        id("workspace")
    }

    /// The fixture identity of `label`: `sha256:` and its digest.
    #[must_use]
    pub fn id(label: &str) -> String {
        digest(label.as_bytes())
    }

    /// `src/app/math.vib`: `double` at `3..9`, its body `return x + x` at
    /// `41..53`, and two calls of `double` in `quad` at `106..112` and
    /// `118..124`.
    pub const MATH: &str = "fn double takes {x: U8} returns r: U8 do return x + x endfn\n\
fn quad takes {x: U8} returns r: U8 do return double(x) + double(x) endfn\n";

    /// `src/app/main.vib`: the import of `@app.math.double` at `4..20`.
    pub const MAIN: &str =
        "use @app.math.double enduse\nfn main returns r: I32 do return 0i32 endfn\n";

    /// `src/app/old.vib`, which the fixture `C` removes.
    pub const OLD: &str = "fn old returns r: I32 do return 0i32 endfn\n";

    /// The module the fixture `C` creates at `src/app/text.vib`.
    pub const TEXT: &str = "fn shout returns r: I32 do return 1i32 endfn\n";

    /// `src/app/io.vib`: the `performs {}` row of `log` at `24..35`.
    pub const IO: &str = "proc log returns r: I32 performs {} do return 0i32 endproc\n";

    /// `project.vibon`: the `path` of the binding `store` of the target
    /// `gate`, `"data"`, at `197..203`.
    pub const PROJECT: &str = "{format = @project.v2 package = {name = \"gate\" version = \"0.1.0\"} \
targets = [{name = @gate kind = @program root = \"src/gate\" entry = @gate.main.main effects = [] \
grants = {store = {provider = @std.fs.dir path = \"data\"}}}] dependencies = [=]}\n";

    /// Every fixture document, by workspace path.
    #[must_use]
    pub const fn documents() -> [(&'static str, &'static str); 5] {
        [
            ("project.vibon", PROJECT),
            ("src/app/io.vib", IO),
            ("src/app/main.vib", MAIN),
            ("src/app/math.vib", MATH),
            ("src/app/old.vib", OLD),
        ]
    }

    fn atom(text: &str) -> AtomText {
        AtomText::parse(text).unwrap_or_else(|| AtomText(text.to_owned()))
    }

    fn bytes_at(text: &str, span: ByteSpan) -> &[u8] {
        text.as_bytes()
            .get(span.start()..span.end())
            .unwrap_or_default()
    }

    fn edit(
        path: &str,
        text: &str,
        span: ByteSpan,
        replacement: &str,
        kind: &str,
    ) -> Edit {
        Edit::new(path, span, replacement, kind, bytes_at(text, span))
    }

    fn builder() -> PlanBuilder {
        PlanBuilder::new(env!("CARGO_PKG_VERSION"), Some(revision()))
    }

    /// `P`: one document, one edit, the body of `@app.math.double`
    /// replaced.
    #[must_use]
    pub fn p() -> EditPlan {
        builder()
            .captured("src/app/math.vib", MATH.as_bytes())
            .operation(Operation::Replace {
                subject: atom("@app.math.double.do"),
                text: "return x * 2u8".to_owned(),
            })
            .edit(edit(
                "src/app/math.vib",
                MATH,
                ByteSpan::new(41, 53),
                "return x * 2u8",
                "@block",
            ))
            .build()
            .into_plan()
    }

    /// `S`: `@app.math.double` renamed `twice`, then the imports of
    /// `src/app/main.vib` organized: two documents and four edits, a `@claim`
    /// and three `@witness` postconditions, each witness with its `uses`.
    #[must_use]
    pub fn s() -> EditPlan {
        let math = "src/app/math.vib";
        builder()
            .captured(math, MATH.as_bytes())
            .captured("src/app/main.vib", MAIN.as_bytes())
            .operation(Operation::Rename {
                subject: atom("@app.math.double"),
                name: "twice".to_owned(),
            })
            .operation(Operation::Imports {
                path: "src/app/main.vib".to_owned(),
            })
            .edit(edit(math, MATH, ByteSpan::new(118, 124), "twice", "@name"))
            .edit(edit(
                "src/app/main.vib",
                MAIN,
                ByteSpan::new(4, 20),
                "@app.math.twice",
                "@atom",
            ))
            .edit(edit(math, MATH, ByteSpan::new(3, 9), "twice", "@name"))
            .edit(edit(math, MATH, ByteSpan::new(106, 112), "twice", "@name"))
            .postcondition(Postcondition::witness(
                id("app.main.main"),
                Some(id("witness main before")),
                Some(id("witness main after")),
                vec![UseChange {
                    site: 1,
                    before: Some(id("app.math.double")),
                    after: None,
                }],
            ))
            .postcondition(Postcondition::fact(
                id("app.math.double"),
                PostconditionKind::Claim,
                Some(id("claim double")),
                Some(id("claim twice")),
            ))
            .postcondition(Postcondition::witness(
                id("app.math.quad"),
                Some(id("witness quad before")),
                Some(id("witness quad after")),
                vec![
                    UseChange {
                        site: 14,
                        before: Some(id("app.math.double")),
                        after: Some(id("app.math.twice")),
                    },
                    UseChange {
                        site: 19,
                        before: Some(id("app.math.double")),
                        after: Some(id("app.math.twice")),
                    },
                ],
            ))
            .postcondition(Postcondition::witness(
                id("app.math.double"),
                Some(id("witness double before")),
                Some(id("witness twice after")),
                vec![UseChange {
                    site: 2,
                    before: None,
                    after: Some(id("app.math.twice")),
                }],
            ))
            .build()
            .into_plan()
    }

    /// `C`: the module `src/app/text.vib` created and `src/app/old.vib`
    /// removed.
    #[must_use]
    pub fn c() -> EditPlan {
        builder()
            .operation(Operation::Insert {
                subject: atom("@app.text"),
                text: TEXT.to_owned(),
            })
            .operation(Operation::Remove {
                subject: atom("@app.old"),
            })
            .edit(Edit::create("src/app/text.vib", TEXT, "@module"))
            .remove("src/app/old.vib", OLD.as_bytes())
            .build()
            .into_plan()
    }

    /// The approval of the target `@gate` that the fixtures `V` and `I`
    /// void, with `causes`.
    fn gate_voided(causes: Vec<Cause>) -> Voided {
        Voided {
            target: "@gate".to_owned(),
            identity: id("approval gate"),
            causes,
        }
    }

    fn cause(kind: CauseKind, subject: &str) -> Cause {
        Cause {
            kind,
            subject: subject.to_owned(),
        }
    }

    /// The replacement of the binding path of `store`, `"data"`, by
    /// `"cache"`.
    fn binding_edit() -> Edit {
        edit(
            "project.vibon",
            PROJECT,
            ByteSpan::new(197, 203),
            "\"cache\"",
            "@string",
        )
    }

    fn binding_operation() -> Operation {
        Operation::Replace {
            subject: atom("@\"project.vibon\".targets.(@gate).grants.store.path"),
            text: "\"cache\"".to_owned(),
        }
    }

    /// `V`: one edit, of the binding `store`, and one `voids` entry whose
    /// causes are `@file` and `@binding`, given in the other order.
    #[must_use]
    pub fn v() -> EditPlan {
        builder()
            .captured("project.vibon", PROJECT.as_bytes())
            .operation(binding_operation())
            .edit(binding_edit())
            .voided(gate_voided(vec![
                cause(CauseKind::Binding, "@gate.store"),
                cause(CauseKind::File, "project.vibon"),
            ]))
            .build()
            .into_plan()
    }

    /// `R`: the same edit with one `@recipe` postcondition, `subject` the
    /// leaf and both recipe identities.
    #[must_use]
    pub fn r() -> EditPlan {
        builder()
            .captured("project.vibon", PROJECT.as_bytes())
            .operation(binding_operation())
            .edit(binding_edit())
            .postcondition(Postcondition::recipe(
                id("gate.main.main"),
                "@gate.store",
                Some(id("recipe store data")),
                Some(id("recipe store cache")),
            ))
            .build()
            .into_plan()
    }

    /// `L`: the `performs` row of `@app.io.log` widened: one `@ceiling`
    /// with the two rows' canonical texts beside a `@claim`, and no
    /// `@effects`.
    #[must_use]
    pub fn l() -> EditPlan {
        let log = id("app.io.log");
        builder()
            .captured("src/app/io.vib", IO.as_bytes())
            .operation(Operation::Replace {
                subject: atom("@app.io.log.performs"),
                text: "performs {Console}".to_owned(),
            })
            .edit(edit(
                "src/app/io.vib",
                IO,
                ByteSpan::new(24, 35),
                "performs {Console}",
                "@performs",
            ))
            .postcondition(Postcondition::fact(
                log.clone(),
                PostconditionKind::Claim,
                Some(id("claim log before")),
                Some(id("claim log after")),
            ))
            .postcondition(Postcondition::fact(
                log,
                PostconditionKind::Ceiling,
                Some("{}".to_owned()),
                Some("{Console}".to_owned()),
            ))
            .build()
            .into_plan()
    }

    /// The capture's diagnostic of the fixture `I`: the edited project's
    /// target roots overlap.
    #[must_use]
    pub fn incomplete_diagnostic() -> Diagnostic {
        Diagnostic::new(
            DiagnosticCode::ProjectOverlappingTargetRoots,
            ByteSpan::new(0, 1),
            "the roots of two targets overlap",
        )
        .with_source_id("project.vibon")
    }

    /// `I`: a project edit after which the staged capture could not finish:
    /// `complete: false`, the capture's diagnostics, no postcondition though
    /// one was computed, and a `voids` entry with the one cause `@file`.
    #[must_use]
    pub fn i() -> EditPlan {
        builder()
            .captured("project.vibon", PROJECT.as_bytes())
            .operation(binding_operation())
            .edit(binding_edit())
            .diagnostics([incomplete_diagnostic()])
            .postcondition(Postcondition::fact(
                id("gate.main.main"),
                PostconditionKind::Claim,
                None,
                None,
            ))
            .voided(gate_voided(vec![cause(CauseKind::File, "project.vibon")]))
            .incomplete()
            .build()
            .into_plan()
    }

    /// `W`: the plan `S` after a write whose first document was written and
    /// flushed and whose second was not written.
    #[must_use]
    pub fn w() -> EditPlan {
        let mut plan = s();
        let first = plan.documents.first().map(|document| document.path.clone());
        if let Some(path) = first {
            plan.record_move(&path);
            plan.record_flush(&path);
        }
        plan
    }

    /// `F`: the plan `S` after a write whose two documents were written and
    /// whose second directory flush then failed.
    #[must_use]
    pub fn f() -> EditPlan {
        let mut plan = w();
        let second = plan.documents.get(1).map(|document| document.path.clone());
        if let Some(path) = second {
            plan.record_move(&path);
        }
        plan
    }

    /// Every fixture plan by its letter.
    #[must_use]
    pub fn all() -> [(&'static str, EditPlan); 9] {
        [
            ("P", p()),
            ("S", s()),
            ("C", c()),
            ("V", v()),
            ("R", r()),
            ("L", l()),
            ("I", i()),
            ("W", w()),
            ("F", f()),
        ]
    }
}
