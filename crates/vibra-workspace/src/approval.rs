//! Approvals: the documents a capture reads, the state of each, and the pin
//! a command line names.
//!
//! `docs/spec/05-tooling.md`, "Snapshot, claim and witness identity" (the
//! `@approval.v2` table and the pinned set), "Versioned envelope and
//! results" (the `approvals` list), and "Command surface"
//! (`--expect-approval`); `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q7, Q9,
//! Q10, Q11, Q40, and Q61.
//!
//! 1. [`capture`] lists `approvals/` through the capture's one [`FileTree`]
//!    and reads each entry whose name ends `.vibon` and does not begin with
//!    `.` as an `approval` revision record; every other entry is ignored.
//! 2. [`pinned`] decides the pinned set by the kind of each record the
//!    snapshot read, by one rule over [`RevisionKind`].
//! 3. [`state`] states every approval: each voiding cause that is known, in
//!    the order of Q9, `@stale` when any is, `@current` when every cause was
//!    decided, and `@unchecked` when only the entry's claim is undecided
//!    because the check did not cover the target. It raises no diagnostic.
//!    The claims it compares are [`EntryClaims`], which the check hands in:
//!    nothing here checks.
//! 4. [`pin::admit`] is the one decision a pin makes; [`admit_test_run`] is
//!    that decision on the states of the run's check, with how the run's
//!    selection relates to each approved one.
//! 5. [`voided`] is [`state`] on a staged snapshot.
//!
//! An approval is data. Nothing here grants, acquires, or reaches the host:
//! it reads bytes and compares digests.

pub mod pin;

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use sha2::{Digest, Sha256};
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_syntax::source::Declaration;
use vibra_syntax::{
    FieldSchema, RecordSchema, Schema, Slot, TypedDocument, TypedNode,
    canonical_string, decode, parse_data, parse_source,
};

use crate::binding::recipe_identities;
use crate::discovery::DiscoveredProject;
use crate::nesting::nesting_fault;
use crate::project::{TargetKind, is_target_atom};
use crate::revision::{RevisionKind, RevisionRecord, embedded_toolchain_record};
use crate::selector::TestSelector;
use crate::snapshot::{CaptureFault, SourceFile, SourceSnapshot, UnitKind};
use crate::tree::FileTree;

/// The directory of the approval documents, at the project root.
pub const APPROVALS: &str = "approvals";

/// The format atom of an approval document.
pub const APPROVAL_FORMAT: &str = "@approval.v2";

/// The extension of an approval document's name.
const EXTENSION: &str = ".vibon";

/// What the command line expects of the workspace: `--expect-revision` and
/// `--expect-approval`, each a digest.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Expectations {
    /// The workspace revision a mutating command was planned against.
    pub revision: Option<String>,
    /// The approval the command is pinned to.
    pub approval: Option<String>,
}

/// The state of one approval document for the checked snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApprovalStatus {
    /// Every cause was decided and none is known.
    Current,
    /// A voiding cause is known.
    Stale,
    /// No cause is known, and the entry's claim needs a check that was not
    /// run.
    Unchecked,
}

impl ApprovalStatus {
    /// The atom, `@` included.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Current => "@current",
            Self::Stale => "@stale",
            Self::Unchecked => "@unchecked",
        }
    }
}

/// The kind of a voiding cause, in the order causes are listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CauseKind {
    /// A pinned file changed.
    File,
    /// A binding changed.
    Binding,
    /// The entry's claim changed.
    Claim,
    /// The selection changed.
    Selection,
    /// The toolchain changed.
    Toolchain,
}

impl CauseKind {
    /// The atom, `@` included.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::File => "@file",
            Self::Binding => "@binding",
            Self::Claim => "@claim",
            Self::Selection => "@selection",
            Self::Toolchain => "@toolchain",
        }
    }
}

/// One independently known voiding cause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cause {
    /// Its kind.
    pub kind: CauseKind,
    /// The file's source identity, the leaf's atom, the approved entry
    /// identity, the selector's canonical text, or the approved toolchain
    /// digest.
    pub subject: String,
}

impl Cause {
    fn new(kind: CauseKind, subject: impl Into<String>) -> Self {
        Self {
            kind,
            subject: subject.into(),
        }
    }
}

/// One approval document the checked snapshot holds, as the envelope's
/// `approvals` list states it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalState {
    /// The approved target, an atom.
    pub target: String,
    /// The approval document's identity.
    pub identity: String,
    /// Its state.
    pub state: ApprovalStatus,
    /// Every independently known voiding cause, in kind order; empty for a
    /// current approval.
    pub causes: Vec<Cause>,
}

/// How a test run's selection relates to the selection an approval pins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionRelation {
    /// The same selection.
    Equal,
    /// The run covers the approved selection: a superset, the whole suite
    /// included.
    Covers,
    /// The run is part of it: a subset.
    Part,
    /// Neither.
    Other,
}

impl SelectionRelation {
    /// The atom, `@` included.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Equal => "@equal",
            Self::Covers => "@covers",
            Self::Part => "@part",
            Self::Other => "@other",
        }
    }

    /// How the selected tests `run` relate to the approved ones `approved`,
    /// both as canonical selector texts.
    #[must_use]
    pub fn of(run: &BTreeSet<String>, approved: &BTreeSet<String>) -> Self {
        if run == approved {
            Self::Equal
        } else if run.is_superset(approved) {
            Self::Covers
        } else if run.is_subset(approved) {
            Self::Part
        } else {
            Self::Other
        }
    }
}

/// One approval as a test run states it: its state, and how the run's
/// selection relates to the approved one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestApproval {
    /// The approval's state, as the envelope states it.
    pub approval: ApprovalState,
    /// How the run's selection relates to the approved one.
    pub selection: SelectionRelation,
}

/// One entry of `bindings`: a leaf and its approved recipe identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovedBinding {
    /// The leaf atom, as its canonical text.
    pub leaf: String,
    /// The recipe identity.
    pub recipe: String,
}

/// One entry of the pinned set: a file and the digest of its exact bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinnedFile {
    /// The file's source identity.
    pub source_id: String,
    /// `sha256:` and the lower-case hexadecimal SHA-256 of its bytes.
    pub digest: String,
}

/// A decoded `@approval.v2` document.
#[derive(Clone, Debug, PartialEq)]
pub struct Approval {
    source_id: String,
    identity: String,
    document: TypedDocument,
    target: String,
    entry: String,
    claim: String,
    bindings: Vec<(ApprovedBinding, ByteSpan)>,
    files: Vec<PinnedFile>,
    selection: Vec<(String, ByteSpan)>,
    toolchain: String,
}

/// `sha256:` and the lower-case hexadecimal SHA-256 of `bytes`.
pub(crate) fn digest(bytes: &[u8]) -> String {
    let mut text = String::from("sha256:");
    for byte in Sha256::digest(bytes) {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// A digest: `sha256:` and 64 lower-case hexadecimal digits.
fn digest_form(text: &str) -> Option<&'static str> {
    let valid = text.strip_prefix("sha256:").is_some_and(|hex| {
        hex.len() == 64
            && hex
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    });
    (!valid).then_some("a digest is `sha256:` and 64 lower-case hexadecimal digits")
}

/// A target: an atom of one part.
fn target_form(atom: &str) -> Option<&'static str> {
    (!is_target_atom(atom)).then_some("a target is an atom of one part, such as `@app`")
}

/// A test selector: `@tests`, module words, and the test's name as a string.
fn selector_form(atom: &str) -> Option<&'static str> {
    TestSelector::parse(atom).is_err().then_some(
        "a selection entry is a test selector, such as `@tests.main.\"prints\"`",
    )
}

/// The closed `@approval.v2` schema of Q7: `format`, `target`, `entry`,
/// `claim`, `bindings`, `files`, `selection`, and `toolchain`, in this order.
#[must_use]
pub fn approval_schema() -> Schema {
    Schema::new(
        APPROVAL_FORMAT,
        vec![
            FieldSchema::required("target", Slot::Atom(Some(target_form))),
            FieldSchema::required("entry", Slot::Str(Some(digest_form))),
            FieldSchema::required("claim", Slot::Str(Some(digest_form))),
            FieldSchema::required(
                "bindings",
                Slot::list(Slot::Record(RecordSchema::new(vec![
                    FieldSchema::required("leaf", Slot::Atom(None)),
                    FieldSchema::required("recipe", Slot::Str(Some(digest_form))),
                ]))),
            ),
            FieldSchema::required(
                "files",
                Slot::list(Slot::Record(RecordSchema::new(vec![
                    FieldSchema::required("sourceId", Slot::Str(None)),
                    FieldSchema::required("digest", Slot::Str(Some(digest_form))),
                ]))),
            ),
            FieldSchema::required(
                "selection",
                Slot::list(Slot::Atom(Some(selector_form))),
            ),
            FieldSchema::required("toolchain", Slot::Str(Some(digest_form))),
        ],
    )
}

/// `@data.invalidValue` at each element of `keys` that does not follow the
/// one before it in ascending UTF-8 byte order: a list the table sorts that
/// is out of order or repeats an entry relates its elements wrongly.
fn ascending(
    faults: &mut Vec<Diagnostic>,
    source_id: &str,
    keys: &[(&str, ByteSpan)],
    what: &str,
) {
    for pair in keys.windows(2) {
        if let [(before, _), (after, span)] = pair
            && before.as_bytes().cmp(after.as_bytes()) != Ordering::Less
        {
            faults.push(
                Diagnostic::new(
                    DiagnosticCode::DataInvalidValue,
                    *span,
                    format!("`{what}` is sorted, with no repeated entry: `{after}` follows `{before}`"),
                )
                .with_source_id(source_id),
            );
        }
    }
}

impl Approval {
    /// Decodes the approval document `bytes`, read as `source_id`, under
    /// [`approval_schema`]: the reader's six steps, then the order of the
    /// three sorted lists. A document nested past the source nesting limit
    /// is that limit alone.
    ///
    /// # Errors
    ///
    /// The faults of the first step that found any.
    pub fn decode(source_id: &str, bytes: &[u8]) -> Result<Self, Vec<Diagnostic>> {
        if let Some(fault) = nesting_fault(&parse_data(Some(source_id), bytes)) {
            return Err(vec![fault]);
        }
        let (document, diagnostics) =
            decode(&approval_schema(), Some(source_id), bytes).into_parts();
        let Some(document) = document else {
            return Err(diagnostics);
        };
        let root = document.root();
        let text = |name: &str| {
            root.get(name)
                .and_then(|node| node.as_str().or_else(|| node.as_atom()))
                .unwrap_or_default()
                .to_owned()
        };
        let list = |name: &str| {
            root.get(name)
                .and_then(TypedNode::as_list)
                .unwrap_or_default()
        };
        let field = |node: &TypedNode, name: &str| {
            node.get(name)
                .and_then(|value| value.as_str().or_else(|| value.as_atom()))
                .unwrap_or_default()
                .to_owned()
        };
        let bindings = list("bindings")
            .iter()
            .map(|entry| {
                (
                    ApprovedBinding {
                        leaf: field(entry, "leaf"),
                        recipe: field(entry, "recipe"),
                    },
                    entry.span(),
                )
            })
            .collect::<Vec<_>>();
        let files = list("files")
            .iter()
            .map(|entry| {
                (
                    PinnedFile {
                        source_id: field(entry, "sourceId"),
                        digest: field(entry, "digest"),
                    },
                    entry.span(),
                )
            })
            .collect::<Vec<_>>();
        let selection = list("selection")
            .iter()
            .map(|entry| (entry.as_atom().unwrap_or_default().to_owned(), entry.span()))
            .collect::<Vec<_>>();
        let mut faults = Vec::new();
        let leaves = bindings
            .iter()
            .map(|(binding, span)| (binding.leaf.as_str(), *span))
            .collect::<Vec<_>>();
        ascending(&mut faults, source_id, &leaves, "bindings");
        let sources = files
            .iter()
            .map(|(file, span)| (file.source_id.as_str(), *span))
            .collect::<Vec<_>>();
        ascending(&mut faults, source_id, &sources, "files");
        let selectors = selection
            .iter()
            .map(|(selector, span)| (selector.as_str(), *span))
            .collect::<Vec<_>>();
        ascending(&mut faults, source_id, &selectors, "selection");
        if !faults.is_empty() {
            faults.sort_by_key(|fault| {
                (fault.primary_span().start(), fault.primary_span().end())
            });
            return Err(faults);
        }
        Ok(Self {
            source_id: source_id.to_owned(),
            identity: digest(bytes),
            target: text("target"),
            entry: text("entry"),
            claim: text("claim"),
            bindings,
            files: files.into_iter().map(|(file, _)| file).collect(),
            selection,
            toolchain: text("toolchain"),
            document,
        })
    }

    /// The document's source identity, `approvals/<target>.vibon`.
    #[must_use]
    pub fn source_id(&self) -> &str {
        &self.source_id
    }

    /// The document's identity: `sha256:` and the SHA-256 of the file's
    /// bytes as captured (05; Q7, Q40), canonical or not; a document the
    /// tool wrote holds the canonical bytes of its record.
    #[must_use]
    pub fn identity(&self) -> &str {
        &self.identity
    }

    /// The canonical bytes of the decoded document: one line, its fields in
    /// schema order.
    #[must_use]
    pub fn canonical_bytes(&self) -> String {
        self.document.canonical_bytes()
    }

    /// The approved target, an atom.
    #[must_use]
    pub fn target(&self) -> &str {
        &self.target
    }

    /// The entry's approved declaration identity.
    #[must_use]
    pub fn entry(&self) -> &str {
        &self.entry
    }

    /// The entry's approved claim identity.
    #[must_use]
    pub fn claim(&self) -> &str {
        &self.claim
    }

    /// The approved recipe identity of every leaf, sorted by leaf.
    pub fn bindings(&self) -> impl Iterator<Item = &ApprovedBinding> {
        self.bindings.iter().map(|(binding, _)| binding)
    }

    /// The approved pinned set, sorted by source identity.
    #[must_use]
    pub fn files(&self) -> &[PinnedFile] {
        &self.files
    }

    /// The acceptance selection, each selector as its canonical text.
    pub fn selection(&self) -> impl Iterator<Item = &str> {
        self.selection.iter().map(|(selector, _)| selector.as_str())
    }

    /// The approved toolchain digest.
    #[must_use]
    pub fn toolchain(&self) -> &str {
        &self.toolchain
    }

    /// Where the field `name` is written.
    fn field_span(&self, name: &str) -> Option<ByteSpan> {
        self.document.root().get(name).map(TypedNode::span)
    }

    /// Where the `bindings` entry of `leaf` is written.
    fn binding_span(&self, leaf: &str) -> Option<ByteSpan> {
        self.bindings
            .iter()
            .find(|(binding, _)| binding.leaf == leaf)
            .map(|(_, span)| *span)
    }

    /// Where the `selection` entry `selector` is written.
    fn selection_span(&self, selector: &str) -> Option<ByteSpan> {
        self.selection
            .iter()
            .find(|(written, _)| written == selector)
            .map(|(_, span)| *span)
    }
}

/// `@project.ioError` at offset 0 of `source_id`.
fn io_fault(source_id: &str, message: String) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::ProjectIoError,
        ByteSpan::empty_at(0),
        message,
    )
    .with_source_id(source_id)
}

/// The approval document `bytes` named `approvals/<stem>.vibon`, decoded and
/// held to its name: a name that is no target of the project, or a document
/// that approves another target than its name, is `@data.invalidValue` at
/// the document's `target`.
fn named_document(
    source_id: &str,
    stem: &str,
    bytes: &[u8],
    targets: &BTreeSet<&str>,
) -> Result<(), Vec<Diagnostic>> {
    let approval = Approval::decode(source_id, bytes)?;
    let named = format!("@{stem}");
    let at = approval
        .field_span("target")
        .unwrap_or(ByteSpan::empty_at(0));
    let message = if !targets.contains(named.as_str()) {
        format!("`{source_id}` names no target of the project")
    } else if approval.target() != named {
        format!(
            "`{source_id}` is the approval of `{named}`, but the document approves `{}`",
            approval.target()
        )
    } else {
        return Ok(());
    };
    Err(vec![
        Diagnostic::new(DiagnosticCode::DataInvalidValue, at, message)
            .with_source_id(source_id),
    ])
}

/// The `approval` revision records of `project`, read through `tree`: the
/// entries of [`APPROVALS`] whose name ends `.vibon` and does not begin with
/// `.`, in sorted order, each identified by its project-relative path; every
/// other entry is ignored. Capture lists and reads through `tree` alone and
/// writes nothing.
///
/// # Errors
///
/// `@project.ioError` at the document for one that is a symbolic link or a
/// junction or cannot be read, and at `approvals` for a directory that is a
/// link or cannot be listed; a document's decoding faults; and
/// `@data.invalidValue` at the `target` of a document whose name is not
/// `<target>.vibon` for the target it approves. The fault carries the bytes
/// of every document read, so each span renders against its text.
pub fn capture(
    tree: &dyn FileTree,
    project: &DiscoveredProject,
) -> Result<Vec<RevisionRecord>, CaptureFault> {
    let directory = project.root().join(APPROVALS);
    let kind = match tree.kind(&directory) {
        Ok(Some(kind)) => kind,
        Ok(None) => return Ok(Vec::new()),
        Err(error) => {
            return Err(vec![io_fault(
                APPROVALS,
                format!("cannot inspect the approvals directory: {error}"),
            )]
            .into());
        }
    };
    if kind.is_link() {
        return Err(vec![io_fault(
            APPROVALS,
            "the approvals directory is a symbolic link or a junction".to_owned(),
        )]
        .into());
    }
    if !kind.is_directory() {
        return Ok(Vec::new());
    }
    let names = tree.list(&directory).map_err(|error| {
        CaptureFault::from(vec![io_fault(
            APPROVALS,
            format!("cannot list the approvals directory: {error}"),
        )])
    })?;
    let targets = project
        .project()
        .targets()
        .iter()
        .map(crate::project::Target::name)
        .collect::<BTreeSet<_>>();
    let mut records = Vec::new();
    let mut faults = Vec::new();
    let mut documents = Vec::new();
    for name in &names {
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some(stem) = name.strip_suffix(EXTENSION) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let source_id = format!("{APPROVALS}/{name}");
        let path = directory.join(name);
        match tree.kind(&path) {
            Ok(Some(kind)) if kind.is_link() => {
                faults.push(io_fault(
                    &source_id,
                    "an approval document is a symbolic link or a junction".to_owned(),
                ));
                continue;
            }
            Ok(Some(kind)) if kind.is_plain_file() => {}
            Ok(_) => continue,
            Err(error) => {
                faults.push(io_fault(
                    &source_id,
                    format!("cannot inspect the approval document: {error}"),
                ));
                continue;
            }
        }
        let bytes = match tree.read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                faults.push(io_fault(
                    &source_id,
                    format!("cannot read the approval document: {error}"),
                ));
                continue;
            }
        };
        documents.push((source_id.clone(), bytes.clone()));
        match named_document(&source_id, stem, &bytes, &targets) {
            Ok(()) => records.push(RevisionRecord::new(
                RevisionKind::Approval,
                source_id,
                bytes,
            )),
            Err(found) => faults.extend(found),
        }
    }
    if faults.is_empty() {
        Ok(records)
    } else {
        Err(CaptureFault {
            diagnostics: faults,
            documents,
        })
    }
}

/// Every approval document `snapshot` holds, decoded, in the order of their
/// names. Capture decoded each already, so none is dropped.
#[must_use]
pub fn approvals(snapshot: &SourceSnapshot) -> Vec<Approval> {
    snapshot
        .approval_records()
        .iter()
        .filter_map(|record| Approval::decode(record.source_id(), record.bytes()).ok())
        .collect()
}

/// The files an approval of `snapshot` pins, sorted by source identity, each
/// with the digest of the snapshot's bytes. One rule over the kind of each
/// record the snapshot read decides: every `project`, `dependency`, and
/// `lock` record, and every `source` record of `@tests` and of a dependency
/// unit; never a `source` record of the project's own targets, an
/// `approval`, `policy`, or the `toolchain` record. A lock is pinned exactly
/// when the snapshot read one.
#[must_use]
pub fn pinned(snapshot: &SourceSnapshot) -> Vec<PinnedFile> {
    let protected = snapshot
        .units()
        .iter()
        .filter(|unit| matches!(unit.kind(), UnitKind::Tests | UnitKind::Dependency))
        .flat_map(|unit| unit.modules())
        .map(SourceFile::source_id)
        .collect::<BTreeSet<_>>();
    let mut files = snapshot
        .revision_records()
        .iter()
        .filter(|record| match record.kind() {
            RevisionKind::Project | RevisionKind::Dependency | RevisionKind::Lock => {
                true
            }
            RevisionKind::Source => protected.contains(record.source_id()),
            RevisionKind::Policy | RevisionKind::Approval | RevisionKind::Toolchain => {
                false
            }
        })
        .map(|record| PinnedFile {
            source_id: record.source_id().to_owned(),
            digest: digest(record.bytes()),
        })
        .collect::<Vec<_>>();
    files.sort_by(|left, right| {
        left.source_id.as_bytes().cmp(right.source_id.as_bytes())
    });
    files
}

/// The canonical selector text of every test the modules of `@tests`
/// declare: the bytes decide it, whatever was checked.
pub(crate) fn declared_tests(snapshot: &SourceSnapshot) -> BTreeSet<String> {
    let mut tests = BTreeSet::new();
    for module in snapshot
        .units()
        .iter()
        .filter(|unit| unit.kind() == UnitKind::Tests)
        .flat_map(|unit| unit.modules())
    {
        let document = parse_source(Some(module.source_id()), module.bytes());
        let Some(view) = vibra_syntax::module(&document) else {
            continue;
        };
        for declaration in view.declarations() {
            if let Declaration::Test(test) = declaration
                && let Some(name) = test.name_value()
            {
                tests.insert(format!("{}.{}", module.path(), canonical_string(&name)));
            }
        }
    }
    tests
}

/// The entry's declaration identity and claim identity of each binary
/// target a check covered and whose claim it decided: what [`state`]
/// compares an approval's `entry` and `claim` with; and each other target
/// it covered, whose entry it found to have no claim. A target that is in
/// neither was not checked, so nothing about its claim is known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EntryClaims {
    claims: BTreeMap<String, (String, String)>,
    undecided: BTreeSet<String>,
}

impl EntryClaims {
    /// Records the entry identity `entry` and the claim identity `claim` of
    /// the target `target`.
    pub fn insert(&mut self, target: &str, entry: &str, claim: &str) {
        self.undecided.remove(target);
        self.claims
            .insert(target.to_owned(), (entry.to_owned(), claim.to_owned()));
    }

    /// Records that a check covered the target `target` and found its entry
    /// to have no claim: a field of it is not decided.
    pub fn undecided(&mut self, target: &str) {
        self.claims.remove(target);
        self.undecided.insert(target.to_owned());
    }

    /// The entry and claim identities of `target`, when its claim was
    /// decided.
    #[must_use]
    pub fn get(&self, target: &str) -> Option<(&str, &str)> {
        self.claims
            .get(target)
            .map(|(entry, claim)| (entry.as_str(), claim.as_str()))
    }

    /// Whether a check covered `target` and found its entry to have no
    /// claim.
    #[must_use]
    pub fn has_no_claim(&self, target: &str) -> bool {
        self.undecided.contains(target)
    }
}
/// What the state of every approval of one snapshot is compared against.
struct Facts {
    pinned: BTreeMap<String, String>,
    recipes: BTreeMap<String, BTreeMap<String, Option<String>>>,
    claims: EntryClaims,
    tests: BTreeSet<String>,
    toolchain: Option<String>,
}

impl Facts {
    fn of(
        snapshot: &SourceSnapshot,
        claims: Option<&EntryClaims>,
        found: &[Approval],
    ) -> Self {
        let targets = found.iter().map(Approval::target).collect::<BTreeSet<_>>();
        let recipes = snapshot
            .project()
            .project()
            .targets()
            .iter()
            .filter(|target| targets.contains(target.name()))
            .map(|target| {
                let leaves = if target.kind() == TargetKind::Bin {
                    recipe_identities(target).into_iter().collect()
                } else {
                    BTreeMap::new()
                };
                (target.name().to_owned(), leaves)
            })
            .collect();
        Self {
            pinned: pinned(snapshot)
                .into_iter()
                .map(|file| (file.source_id, file.digest))
                .collect(),
            recipes,
            claims: claims.cloned().unwrap_or_default(),
            tests: declared_tests(snapshot),
            toolchain: embedded_toolchain_record().map(|record| digest(record.bytes())),
        }
    }

    /// The state of `approval`: every known cause in the order of Q9.
    fn state_of(&self, approval: &Approval) -> ApprovalState {
        let mut causes = Vec::new();
        let approved = approval
            .files()
            .iter()
            .map(|file| (file.source_id.as_str(), file.digest.as_str()))
            .collect::<BTreeMap<_, _>>();
        let files = approved
            .keys()
            .copied()
            .chain(self.pinned.keys().map(String::as_str))
            .collect::<BTreeSet<_>>();
        for file in files {
            if approved.get(file).copied() != self.pinned.get(file).map(String::as_str)
            {
                causes.push(Cause::new(CauseKind::File, file));
            }
        }
        let current = self.recipes.get(approval.target());
        let approved = approval
            .bindings()
            .map(|binding| (binding.leaf.as_str(), binding.recipe.as_str()))
            .collect::<BTreeMap<_, _>>();
        let leaves = approved
            .keys()
            .copied()
            .chain(
                current
                    .into_iter()
                    .flat_map(|leaves| leaves.keys().map(String::as_str)),
            )
            .collect::<BTreeSet<_>>();
        for leaf in leaves {
            let now = current
                .and_then(|leaves| leaves.get(leaf))
                .and_then(Option::as_deref);
            if now.is_none() || approved.get(leaf).copied() != now {
                causes.push(Cause::new(CauseKind::Binding, leaf));
            }
        }
        let claim = self.claims.get(approval.target());
        let differs = claim.is_some_and(|(entry, identity)| {
            entry != approval.entry() || identity != approval.claim()
        });
        if differs || self.claims.has_no_claim(approval.target()) {
            causes.push(Cause::new(CauseKind::Claim, approval.entry()));
        }
        for selector in approval.selection() {
            if !self.tests.contains(selector) {
                causes.push(Cause::new(CauseKind::Selection, selector));
            }
        }
        if self.toolchain.as_deref() != Some(approval.toolchain()) {
            causes.push(Cause::new(CauseKind::Toolchain, approval.toolchain()));
        }
        let state = if !causes.is_empty() {
            ApprovalStatus::Stale
        } else if claim.is_some() {
            ApprovalStatus::Current
        } else {
            ApprovalStatus::Unchecked
        };
        ApprovalState {
            target: approval.target().to_owned(),
            identity: approval.identity().to_owned(),
            state,
            causes,
        }
    }
}

/// The state of every approval document `snapshot` holds, in the order of
/// their names, under the entry claims `claims` a check decided, `None`
/// when nothing was checked.
///
/// Each cause is listed when it is known, in the order of Q9: `@file` for
/// each file whose digest differs, or that is in only one of the approved
/// set and [`pinned`]; `@binding` for each leaf whose recipe identity, read
/// from the project file alone, differs or is in only one of the approval
/// and the target's recipes; `@claim`, with the approved entry, when
/// `claims` decided the target's claim and its entry or claim identity
/// differs, or when the check that ran on the target found its entry to
/// have no claim ([`EntryClaims::has_no_claim`]); `@selection` for each
/// selector that names no test the modules of `@tests` declare;
/// `@toolchain` when the embedded record's digest differs. An error
/// elsewhere in the workspace changes none of these. The approval is
/// `@stale` when any cause is known, `@current` when the claim was decided
/// and no cause is, and `@unchecked` otherwise: no cause is known and the
/// one undecided cause, the claim, needs a check that was not run. It
/// raises no diagnostic.
#[must_use]
pub fn state(
    snapshot: &SourceSnapshot,
    claims: Option<&EntryClaims>,
) -> Vec<ApprovalState> {
    let found = approvals(snapshot);
    if found.is_empty() {
        return Vec::new();
    }
    let facts = Facts::of(snapshot, claims, &found);
    found
        .iter()
        .map(|approval| facts.state_of(approval))
        .collect()
}

/// The admission of a test run of `selector`, every test when it is
/// `None`, over `snapshot`, whose approvals are `states`: the refusal of the
/// pin `expectations` names, and every approval with how the run's
/// selection relates to its own.
///
/// The run hands in the states of its check of every target and `@tests`,
/// so a selected and a whole-suite run state the same approvals and decide
/// the same pin. Nothing is checked here.
#[must_use]
pub fn admit_test_run(
    snapshot: &SourceSnapshot,
    selector: Option<&TestSelector>,
    expectations: &Expectations,
    states: Vec<ApprovalState>,
) -> (Vec<Diagnostic>, Vec<TestApproval>) {
    let found = approvals(snapshot);
    let refusal = pin::admit(expectations, Some(snapshot), &states, None).err();
    let run = selector.map_or_else(
        || declared_tests(snapshot),
        |selector| BTreeSet::from([selector.to_string()]),
    );
    let approvals = states
        .into_iter()
        .map(|approval| {
            let approved = found
                .iter()
                .find(|document| document.identity() == approval.identity)
                .map(|document| document.selection().map(str::to_owned).collect())
                .unwrap_or_default();
            TestApproval {
                selection: SelectionRelation::of(&run, &approved),
                approval,
            }
        })
        .collect();
    (
        refusal.into_iter().map(|refusal| *refusal).collect(),
        approvals,
    )
}

/// The approvals current in `before`, the states of the capture a plan
/// starts from, that the staged snapshot `after` makes `@stale`, sorted by
/// target, each with its approved identity and every cause [`state`] knows
/// on `after` under the claims `claims` of its check. With no check (an
/// incomplete staged capture, Q45) the causes the bytes decide are kept. It
/// is [`state`] on the staged snapshot and nothing else, so a plan never
/// reports a void that a check after applying it would not state.
#[must_use]
pub fn voided(
    before: &[ApprovalState],
    after: &SourceSnapshot,
    claims: Option<&EntryClaims>,
) -> Vec<ApprovalState> {
    let staged = state(after, claims);
    let mut voids = before
        .iter()
        .filter(|approval| approval.state == ApprovalStatus::Current)
        .filter_map(|approval| {
            staged
                .iter()
                .find(|now| {
                    now.target == approval.target && now.state == ApprovalStatus::Stale
                })
                .map(|now| ApprovalState {
                    target: approval.target.clone(),
                    identity: approval.identity.clone(),
                    state: ApprovalStatus::Stale,
                    causes: now.causes.clone(),
                })
        })
        .collect::<Vec<_>>();
    voids.sort_by(|left, right| left.target.as_bytes().cmp(right.target.as_bytes()));
    voids
}
