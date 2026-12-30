//! The planners of `replace`, `insert`, and `remove`: the written
//! operations of an edit plan.
//!
//! `docs/spec/05-tooling.md`, "Transactional edit plans", and
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q1, Q18, Q45, Q49. Each
//! operation's subject is resolved by the one resolver ([`slot::resolve`]);
//! its text is parsed as exactly one node of the slot's kind
//! ([`vibra_syntax::slot::parse`]); the nodes are composed into each
//! document's tree ([`vibra_syntax::slot::compose`]), the composed document
//! is printed by the formatter and read again, and the print must keep the
//! composed tree's canonical shape ([`vibra_syntax::slot::same_shape`]). The
//! printed documents, the created modules, and the removals are laid over
//! the base tree ([`StagedTree`]), the staged tree is captured and checked
//! whole, and every field of the report is derived from the two captures:
//! the edits from the bytes before and after, the postconditions from the
//! identities and facts of the two checks, the voids from the approval
//! states. No field reads an operation's text.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_fmt::fragment::CanonicalDocument;
use vibra_syntax::position::Owner;
use vibra_syntax::slot::{
    Canonical, Change as TreeChange, DataTokens, Fragment, SlotKind as NodeKind,
    compose, enclosing, parse, same_shape,
};
use vibra_syntax::{
    CstNode, DataNode, DataValue, Document, DocumentMode, SyntaxKind, parse_data,
    parse_source,
};

use vibra_types::{BodyEffects, BodyKind};

use super::plan::{
    AtomText, Edit, EditPlan, Operation, PlanBuilder, Planned as Built, Postcondition,
    PostconditionKind, UNAVAILABLE, UseChange, Voided,
};
use super::staged::StagedTree;
use super::{Planned, Proposal};
use crate::approval::{self, ApprovalStatus, Cause, CauseKind, Expectations};
use crate::discovery::Discovery;
use crate::format_plan::WorkspaceCapture;
use crate::identity::{self, Identities};
use crate::project::{PROJECT_FILE_NAME, TargetKind};
use crate::revision::RevisionKind;
use crate::semantic::{WorkspaceCheck, check_snapshot, check_snapshot_with_facts};
use crate::slot::{self, Slot, SlotKind, SlotRefusal, Subject, parse_subject};
use crate::snapshot::{SourceSnapshot, UnitKind};
use crate::tree::{FileTree, RealTree};

/// The source identity of the text of the operation at `index` of a plan,
/// which a syntax rejection's diagnostics carry (Q1). The command line
/// names the text of a single-operation command `<text>`.
#[must_use]
pub fn text_source(index: usize) -> String {
    format!("<operations>[{index}].text")
}

/// The operation records of `text`, one VIBON list of records in the forms
/// of Q1: `{kind: @replace subject: Atom text: Str}`, `{kind: @insert
/// subject: Atom text: Str}`, `{kind: @remove subject: Atom}`, `{kind:
/// @rename subject: Atom name: Str}`, `{kind: @imports path: Str}`, `{kind:
/// @fix subject: Atom}`, and `{kind: @format path: Str}`, each with exactly
/// its fields.
///
/// # Errors
///
/// Why `text` is not such a list, for a person: a reader diagnostic, a
/// value that is not a list, an item that is not a record, an unknown kind,
/// or a field missing, repeated, unknown, or of the wrong form.
pub fn decode_operations(text: &str) -> Result<Vec<Operation>, String> {
    let document = parse_data(None, text.as_bytes());
    if let Some(diagnostic) = document.diagnostics().first() {
        return Err(format!(
            "the operations are not one VIBON value: {}",
            diagnostic.message()
        ));
    }
    let Some(DataValue::List(items)) = document.value().map(DataNode::value) else {
        return Err("the operations are not one VIBON list".to_owned());
    };
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            operation_record(item)
                .map_err(|reason| format!("operation {index}: {reason}"))
        })
        .collect()
}

/// The source text the operand `TEXT` of `edit replace` and `edit insert`
/// holds: `operand` is one canonical VIBON string (05, "Command surface";
/// Q1), its bytes the canonical spelling of the string they decode to.
///
/// # Errors
///
/// Why the operand is not one canonical VIBON string, for a person.
pub fn decode_text(operand: &str) -> Result<String, String> {
    let document = parse_data(None, operand.as_bytes());
    match document.value().map(DataNode::value) {
        Some(DataValue::String(text))
            if document.diagnostics().is_empty()
                && vibra_syntax::canonical_string(text) == operand =>
        {
            Ok(text.clone())
        }
        _ => Err("`TEXT` is not one canonical VIBON string".to_owned()),
    }
}

/// The operation records the operand `OPERATIONS` of `edit plan` holds:
/// [`decode_operations`] of an `operand` whose bytes are the canonical text
/// of the list they decode to (05, "Command surface"; 04, "Decoded values
/// and canonical bytes").
///
/// # Errors
///
/// Why the operand is not one canonical VIBON list of operation records.
pub fn decode_operations_operand(operand: &str) -> Result<Vec<Operation>, String> {
    let operations = decode_operations(operand)?;
    let document = parse_data(None, operand.as_bytes());
    let nodes = document
        .root()
        .map(|root| root.children().iter().collect::<Vec<_>>())
        .unwrap_or_default();
    if vibra_syntax::canonical::canonical_tokens(operand, &nodes) != operand {
        return Err("`OPERATIONS` is not canonical VIBON text".to_owned());
    }
    Ok(operations)
}

/// The operation one record of the list states.
fn operation_record(item: &DataNode) -> Result<Operation, String> {
    let DataValue::Record(fields) = item.value() else {
        return Err("not a record".to_owned());
    };
    let mut named = BTreeMap::new();
    for field in fields {
        if named.insert(field.name(), field.value().value()).is_some() {
            return Err(format!("the field `{}` is written twice", field.name()));
        }
    }
    let kind = match named.get("kind") {
        Some(DataValue::Atom(kind)) => kind.clone(),
        Some(_) => return Err("`kind` is not an atom".to_owned()),
        None => return Err("`kind` is missing".to_owned()),
    };
    let wanted: &[&str] = match kind.as_str() {
        "@replace" | "@insert" => &["kind", "subject", "text"],
        "@remove" | "@fix" => &["kind", "subject"],
        "@rename" => &["kind", "subject", "name"],
        "@imports" | "@format" => &["kind", "path"],
        _ => return Err(format!("`{kind}` is no operation kind")),
    };
    if let Some(extra) = named.keys().find(|name| !wanted.contains(name)) {
        return Err(format!("`{extra}` is no field of a `{kind}` record"));
    }
    let subject = || match named.get("subject") {
        Some(DataValue::Atom(atom)) => {
            AtomText::parse(atom).ok_or_else(|| "`subject` is not an atom".to_owned())
        }
        Some(_) => Err("`subject` is not an atom".to_owned()),
        None => Err("`subject` is missing".to_owned()),
    };
    let string = |name: &str| match named.get(name) {
        Some(DataValue::String(value)) => Ok(value.clone()),
        Some(_) => Err(format!("`{name}` is not a string")),
        None => Err(format!("`{name}` is missing")),
    };
    Ok(match kind.as_str() {
        "@replace" => Operation::Replace {
            subject: subject()?,
            text: string("text")?,
        },
        "@insert" => Operation::Insert {
            subject: subject()?,
            text: string("text")?,
        },
        "@remove" => Operation::Remove {
            subject: subject()?,
        },
        "@rename" => Operation::Rename {
            subject: subject()?,
            name: string("name")?,
        },
        "@fix" => Operation::Fix {
            subject: subject()?,
        },
        "@imports" => Operation::Imports {
            path: string("path")?,
        },
        _ => Operation::Format {
            path: string("path")?,
        },
    })
}

/// What one operation does to its slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Replace,
    Insert,
    Remove,
    /// The document printed, its tree unchanged: no slot.
    Print,
}

/// One operation resolved: its slot, and the parse of its text.
struct Resolved {
    index: usize,
    act: Act,
    slot: Slot,
    /// The span the operation's change occupies in the document: the slot's,
    /// a data entry's for the removal of its value, the container's for an
    /// insert.
    span: ByteSpan,
    fragment: Option<Fragment>,
}

/// Plans `operations` against `capture` as one unit (Q1, Q18, Q45, Q49).
#[must_use]
pub fn plan(capture: &WorkspaceCapture, operations: &[Operation]) -> Planned {
    plan_derived(capture, operations, &BTreeMap::new())
}

/// A change of a captured document's tree that a derived operation computes
/// from the tree (a safe fix, Q21), planned in the place of the operation it
/// derives from by [`plan_derived`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Derived {
    /// The run of nodes at `span` of the captured document `path` removed;
    /// the print drops the whitespace that separated it.
    Remove {
        /// The workspace path of the document.
        path: String,
        /// The run removed.
        span: ByteSpan,
    },
    /// `text`, one or more items of a module, inserted into the captured
    /// module `path`: a `use` in sorted position in its import block.
    Insert {
        /// The workspace path of the module.
        path: String,
        /// The items' source text.
        text: String,
    },
    /// The run of top-level nodes at `span` of the captured module `path`,
    /// its import block, replaced by `text`, zero or more items of a module.
    /// It is a slot of the module: an insert into the module, and any change
    /// on the run or inside it, overlaps it.
    Replace {
        /// The workspace path of the module.
        path: String,
        /// The run replaced.
        span: ByteSpan,
        /// The items' source text.
        text: String,
    },
    /// The one token at `span` of the captured module `path` replaced by
    /// `text`, one token of the same kind: an identifier (a name a rename
    /// writes), or an atom (the locator of a `use`).
    Token {
        /// The workspace path of the module.
        path: String,
        /// The token replaced.
        span: ByteSpan,
        /// The token that takes its place.
        text: String,
    },
    /// The captured module `path` brought into the plan with no change of its
    /// tree. A plan prints every document it touches with the formatter, so
    /// the module is printed canonically; the change has no slot and overlaps
    /// nothing.
    Format {
        /// The workspace path of the module.
        path: String,
    },
}

/// Plans `operations` against `capture` as one unit, as [`plan`] does, the
/// operation at each index of `derived` planned as the changes given there,
/// each computed against the capture: composed into the tree, staged,
/// checked, and reported by the same path as a written operation, the
/// report stating every operation as written. A derived change and a
/// written one whose spans nest or overlap make the unit invalid, as two
/// written ones do (Q18).
#[must_use]
pub fn plan_derived(
    capture: &WorkspaceCapture,
    operations: &[Operation],
    derived: &BTreeMap<usize, Vec<Derived>>,
) -> Planned {
    let mut resolved = Vec::new();
    for (index, operation) in operations.iter().enumerate() {
        let prepared = match derived.get(&index) {
            Some(changes) => changes
                .iter()
                .map(|change| prepare_derived(capture, index, change))
                .collect::<Result<Vec<_>, _>>(),
            None => prepare_operation(capture, index, operation).map(|one| vec![one]),
        };
        match prepared {
            Ok(prepared) => resolved.extend(prepared),
            Err(answer) => return *answer,
        }
    }
    planned_unit(capture, operations, &resolved, None)
}

/// Plans `changes`, each derived by the tool against `capture` with no
/// operation written for it (the safe fixes `lint` collects), as one unit
/// through the path of [`plan_derived`]: composed into the tree, staged,
/// checked, and reported alike, the report's `operations` empty since the
/// caller wrote none. The change at index `i` is named `i` where a refusal
/// names operations. The resulting diagnostics are those of the check over
/// the coverage `target` selects, as `check` covers it; every other field
/// of the report is the whole tree's, as for any plan.
#[must_use]
pub fn plan_changes(
    capture: &WorkspaceCapture,
    changes: &[Derived],
    target: Option<&str>,
) -> Planned {
    let mut resolved = Vec::new();
    for (index, change) in changes.iter().enumerate() {
        match prepare_derived(capture, index, change) {
            Ok(one) => resolved.push(one),
            Err(answer) => return *answer,
        }
    }
    planned_unit(capture, &[], &resolved, target)
}

/// The unit of `resolved`, the changes of `operations`: refused when two of
/// them nest or overlap, else staged and reported, its resulting
/// diagnostics over the coverage `target` selects.
fn planned_unit(
    capture: &WorkspaceCapture,
    operations: &[Operation],
    resolved: &[Resolved],
    target: Option<&str>,
) -> Planned {
    if let Some(refusal) = nesting(capture, operations, resolved) {
        let plan = written_plan(capture, operations, resolved);
        return Planned::Invalid(
            Box::new(Proposal {
                plan,
                observations: capture.observations().to_vec(),
                overlay: BTreeMap::new(),
                texts: BTreeMap::new(),
                approvals: None,
            }),
            refusal,
        );
    }
    let staged = match stage(capture, resolved) {
        Ok(staged) => staged,
        Err(answer) => return *answer,
    };
    report(capture, operations, staged, target)
}

// ---------------------------------------------------------------------------
// Resolution.

/// The source identity of each document an edit may write (Q17, Q44): every
/// captured module, of a local unit or of a `@path` dependency, and every
/// captured project file. The embedded standard library is captured as no
/// module, and a dependency the capture does not hold is no document of it.
fn editable_documents(capture: &WorkspaceCapture) -> BTreeSet<String> {
    let Some(snapshot) = capture.snapshot() else {
        return BTreeSet::new();
    };
    snapshot
        .modules()
        .map(|module| module.source_id().to_owned())
        .chain(
            snapshot
                .revision_records()
                .into_iter()
                .filter(|record| {
                    matches!(
                        record.kind(),
                        RevisionKind::Project | RevisionKind::Dependency
                    )
                })
                .map(|record| record.source_id().to_owned()),
        )
        .collect()
}

/// The parsed document at `path` of the capture: one [`editable_documents`]
/// names, or the root's project file.
fn base_document(capture: &WorkspaceCapture, path: &str) -> Result<Document, String> {
    let editable =
        path == PROJECT_FILE_NAME || editable_documents(capture).contains(path);
    if !editable {
        return Err(format!(
            "`{path}` is no captured module or project file: an edit writes neither `@std` nor a document outside the capture"
        ));
    }
    slot::position_document(capture, path).map_err(|refusal| match refusal {
        SlotRefusal::InvalidInput(reason) => reason,
        SlotRefusal::Ambiguous(_) => format!("`{path}` is no document of the capture"),
    })
}

/// The `@tool.invalidPlan` of a subject that selects several candidates,
/// each related.
pub(crate) fn ambiguous(subject: &str, candidates: &[slot::Candidate]) -> Diagnostic {
    candidates.iter().fold(
        Diagnostic::new(
            DiagnosticCode::ToolInvalidPlan,
            ByteSpan::empty_at(0),
            format!("the subject {subject} selects several candidates and no ordinal part settles which"),
        ),
        |diagnostic, candidate| {
            diagnostic.with_related_source(candidate.path.clone(), candidate.span, "a candidate")
        },
    )
}

/// The opener a declaration slot's node is written with.
const fn opener(kind: SlotKind) -> Option<&'static str> {
    Some(match kind {
        SlotKind::Use => "use",
        SlotKind::Type | SlotKind::AssociatedType | SlotKind::AssociatedChoice => {
            "type"
        }
        SlotKind::Interface => "interface",
        SlotKind::Fn => "fn",
        SlotKind::Proc => "proc",
        SlotKind::Let => "let",
        SlotKind::Test => "test",
        SlotKind::Impl => "impl",
        _ => return None,
    })
}

/// The owner a declaration at `span` of `document` is declared in.
fn owner_of(document: &Document, span: ByteSpan) -> Owner {
    match enclosing(document, span).map(|outer| outer.opener) {
        Some("type") => Owner::Type,
        Some("interface") => Owner::Interface,
        Some("impl") => Owner::Impl,
        _ => Owner::Module,
    }
}

/// The node of `document` whose span is `span`, the outermost.
fn node_at(document: &Document, span: ByteSpan) -> Option<&CstNode> {
    let mut node = document.root()?;
    loop {
        if node.span() == span && !node.kind().is_leaf() {
            return Some(node);
        }
        node = node.children().iter().find(|child| {
            !child.kind().is_leaf() && child.span().contains_span(span)
        })?;
    }
}

/// The parent of the node of `document` at `span`.
fn parent_of(document: &Document, span: ByteSpan) -> Option<&CstNode> {
    let mut node = document.root()?;
    loop {
        if node.children().iter().any(|child| child.span() == span) {
            return Some(node);
        }
        node = node.children().iter().find(|child| {
            !child.kind().is_leaf() && child.span().contains_span(span)
        })?;
    }
}

/// Whether the section `keyword` of `construct` is one the grammar
/// requires: its removal is ill-formed (Q1).
fn required(construct: &str, keyword: &str) -> bool {
    matches!(
        (construct, keyword),
        ("fn" | "proc", "signature") | ("let" | "type", "=")
    )
}

/// The kind of node the text of an operation on `slot` is parsed as.
fn node_kind(
    act: Act,
    slot: &Slot,
    document: Option<&Document>,
) -> Result<NodeKind, String> {
    let construct = |document: &Document| {
        enclosing(document, slot.span)
            .map(|outer| outer.opener)
            .ok_or_else(|| "the section belongs to no construct".to_owned())
    };
    match (act, slot.kind) {
        (Act::Replace, SlotKind::Module) => Ok(NodeKind::Module),
        (Act::Replace, SlotKind::Case) => Ok(NodeKind::Case),
        (Act::Replace, SlotKind::Section(keyword)) => {
            let document = document.ok_or("the section's document is not captured")?;
            Ok(NodeKind::Section {
                construct: construct(document)?,
                keyword,
            })
        }
        (Act::Replace, SlotKind::DataDocument) => Ok(NodeKind::DataDocument),
        (Act::Replace, SlotKind::DataValue) => Ok(NodeKind::DataValue),
        (Act::Replace, kind) => {
            let opener =
                opener(kind).ok_or("the subject names no node an edit replaces")?;
            let document =
                document.ok_or("the declaration's document is not captured")?;
            Ok(NodeKind::Declaration {
                opener,
                owner: owner_of(document, slot.span),
            })
        }
        (Act::Insert, SlotKind::Module) => Ok(NodeKind::Items {
            container: "module",
        }),
        (Act::Insert, SlotKind::Type) => Ok(NodeKind::Items { container: "type" }),
        (Act::Insert, SlotKind::Interface) => Ok(NodeKind::Items {
            container: "interface",
        }),
        (Act::Insert, SlotKind::Impl) => Ok(NodeKind::Items { container: "impl" }),
        (Act::Insert, SlotKind::DataValue) => {
            let document = document.ok_or("the value's document is not captured")?;
            match node_at(document, slot.span).map(CstNode::kind) {
                Some(SyntaxKind::List | SyntaxKind::Dict) => {
                    Ok(NodeKind::DataItems { record: false })
                }
                Some(SyntaxKind::Record) => Ok(NodeKind::DataItems { record: true }),
                _ => Err(
                    "the subject is no list, dict, or record: no container of items"
                        .to_owned(),
                ),
            }
        }
        (Act::Insert, _) => Err("the subject is no container of items".to_owned()),
        (Act::Remove, _) => Err("a removal parses no text".to_owned()),
        (Act::Print, _) => Err("a print parses no text".to_owned()),
    }
}

/// Checks a removal of `slot` and gives the span it removes.
fn removal(slot: &Slot, document: Option<&Document>) -> Result<ByteSpan, String> {
    match slot.kind {
        SlotKind::ModuleDirectory | SlotKind::Position | SlotKind::DataDocument => {
            Err("the subject names nothing an edit removes".to_owned())
        }
        SlotKind::Module if !slot.exists => {
            Err("the module selects nothing to remove".to_owned())
        }
        SlotKind::Module => Ok(slot.span),
        SlotKind::Section(keyword) => {
            if slot.span.is_empty() {
                return Err(format!(
                    "the section `{keyword}` is not written: it selects nothing"
                ));
            }
            let document = document.ok_or("the section's document is not captured")?;
            let construct = enclosing(document, slot.span)
                .map(|outer| outer.opener)
                .ok_or("the section belongs to no construct")?;
            if required(construct, keyword) {
                return Err(format!(
                    "the section `{keyword}` is required in a `{construct}`: it cannot be removed"
                ));
            }
            Ok(slot.span)
        }
        SlotKind::DataValue => {
            let document = document.ok_or("the value's document is not captured")?;
            // A dict entry or a record field goes with its value.
            Ok(parent_of(document, slot.span)
                .filter(|parent| {
                    matches!(parent.kind(), SyntaxKind::Entry | SyntaxKind::Field)
                })
                .map_or(slot.span, CstNode::span))
        }
        _ => Ok(slot.span),
    }
}

/// Prepares the operation at `index`: its slot by the one resolver,
/// [`slot::resolve`], and the parse of its text.
fn prepare_operation(
    capture: &WorkspaceCapture,
    index: usize,
    operation: &Operation,
) -> Result<Resolved, Box<Planned>> {
    let invalid = |reason: String| Box::new(Planned::InvalidInput(reason));
    let (act, text) = match operation {
        Operation::Replace { text, .. } => (Act::Replace, Some(text.as_str())),
        Operation::Insert { text, .. } => (Act::Insert, Some(text.as_str())),
        Operation::Remove { .. } => (Act::Remove, None),
        other => {
            return Err(invalid(format!(
                "`{}` is a derived operation: it is planned through its deriver",
                other.kind_atom()
            )));
        }
    };
    let Some(atom) = operation.subject() else {
        return Err(invalid("the operation has no subject".to_owned()));
    };
    let subject = parse_subject(atom.as_str())
        .map_err(|error| invalid(error.reason().to_owned()))?;
    if !matches!(subject, Subject::Atom(_)) {
        return Err(invalid(format!(
            "the subject {} is no atom: an edit's subject names a slot",
            atom.as_str()
        )));
    }
    let slot = match slot::resolve(capture, &subject) {
        Ok(slot) => slot,
        Err(SlotRefusal::InvalidInput(reason)) => return Err(invalid(reason)),
        Err(SlotRefusal::Ambiguous(candidates)) => {
            return Err(Box::new(Planned::Ambiguous(ambiguous(
                atom.as_str(),
                &candidates,
            ))));
        }
    };
    if matches!(slot.kind, SlotKind::ModuleDirectory | SlotKind::Position) {
        return Err(invalid(format!(
            "the subject {} selects a directory of modules, which is no slot of an edit",
            atom.as_str()
        )));
    }
    // A module that does not exist is a place for `insert` alone: `replace`
    // of one selects nothing, as `remove` of one does.
    if act == Act::Replace && slot.kind == SlotKind::Module && !slot.exists {
        return Err(invalid(format!(
            "the module {} selects nothing to replace: `insert` creates a module",
            atom.as_str()
        )));
    }
    let document = if slot.exists {
        Some(base_document(capture, &slot.path).map_err(invalid)?)
    } else {
        None
    };
    if act == Act::Remove {
        let span = removal(&slot, document.as_ref()).map_err(invalid)?;
        return Ok(Resolved {
            index,
            act,
            slot,
            span,
            fragment: None,
        });
    }
    let kind = node_kind(act, &slot, document.as_ref()).map_err(invalid)?;
    let written = text.unwrap_or_default();
    let fragment = parse(kind, written).map_err(|diagnostics| {
        Box::new(Planned::Syntax(
            diagnostics
                .into_iter()
                .map(|diagnostic| diagnostic.with_source_id(text_source(index)))
                .collect(),
            BTreeMap::from([(text_source(index), written.to_owned())]),
        ))
    })?;
    Ok(Resolved {
        index,
        act,
        span: slot.span,
        slot,
        fragment: Some(fragment),
    })
}

/// Prepares the derived change at `index`: the node it removes, or the
/// module it inserts into with the parse of its items.
fn prepare_derived(
    capture: &WorkspaceCapture,
    index: usize,
    change: &Derived,
) -> Result<Resolved, Box<Planned>> {
    let invalid = |reason: String| Box::new(Planned::InvalidInput(reason));
    match change {
        Derived::Remove { path, span } => {
            base_document(capture, path).map_err(invalid)?;
            Ok(Resolved {
                index,
                act: Act::Remove,
                slot: Slot {
                    path: path.clone(),
                    span: *span,
                    kind: SlotKind::Position,
                    exists: true,
                },
                span: *span,
                fragment: None,
            })
        }
        Derived::Insert { path, text } => {
            let document = base_document(capture, path).map_err(invalid)?;
            let span = document
                .root()
                .map(CstNode::span)
                .ok_or_else(|| invalid(format!("`{path}` has no tree")))?;
            let fragment = parse(
                NodeKind::Items {
                    container: "module",
                },
                text,
            )
            .map_err(|diagnostics| {
                Box::new(Planned::Syntax(
                    diagnostics
                        .into_iter()
                        .map(|diagnostic| diagnostic.with_source_id(text_source(index)))
                        .collect(),
                    BTreeMap::from([(text_source(index), text.clone())]),
                ))
            })?;
            Ok(Resolved {
                index,
                act: Act::Insert,
                slot: Slot {
                    path: path.clone(),
                    span,
                    kind: SlotKind::Module,
                    exists: true,
                },
                span,
                fragment: Some(fragment),
            })
        }
        Derived::Replace { path, span, text } => {
            base_document(capture, path).map_err(invalid)?;
            let fragment = module_items(index, text)?;
            Ok(Resolved {
                index,
                act: Act::Replace,
                slot: Slot {
                    path: path.clone(),
                    span: *span,
                    kind: SlotKind::Module,
                    exists: true,
                },
                span: *span,
                fragment: Some(fragment),
            })
        }
        Derived::Token { path, span, text } => {
            base_document(capture, path).map_err(invalid)?;
            let kind = if text.starts_with('@') {
                NodeKind::Locator
            } else {
                NodeKind::Name
            };
            let fragment = parse(kind, text).map_err(|diagnostics| {
                Box::new(Planned::Syntax(
                    diagnostics
                        .into_iter()
                        .map(|diagnostic| diagnostic.with_source_id(text_source(index)))
                        .collect(),
                    BTreeMap::from([(text_source(index), text.clone())]),
                ))
            })?;
            Ok(Resolved {
                index,
                act: Act::Replace,
                slot: Slot {
                    path: path.clone(),
                    span: *span,
                    kind: SlotKind::Position,
                    exists: true,
                },
                span: *span,
                fragment: Some(fragment),
            })
        }
        Derived::Format { path } => {
            base_document(capture, path).map_err(invalid)?;
            Ok(Resolved {
                index,
                act: Act::Print,
                slot: Slot {
                    path: path.clone(),
                    span: ByteSpan::empty_at(0),
                    kind: SlotKind::Position,
                    exists: true,
                },
                span: ByteSpan::empty_at(0),
                fragment: None,
            })
        }
    }
}

/// The parse of `text`, the items a derived change at `index` writes into a
/// module.
fn module_items(index: usize, text: &str) -> Result<Fragment, Box<Planned>> {
    parse(
        NodeKind::Items {
            container: "module",
        },
        text,
    )
    .map_err(|diagnostics| {
        Box::new(Planned::Syntax(
            diagnostics
                .into_iter()
                .map(|diagnostic| diagnostic.with_source_id(text_source(index)))
                .collect(),
            BTreeMap::from([(text_source(index), text.to_owned())]),
        ))
    })
}

/// The `@tool.invalidPlan` of the first two operations whose slots nest or
/// overlap (Q18): one slot named twice, a change inside a node another
/// replaces or removes, or an insert into a container another replaces or
/// removes. Overlap is a relation between slots: an absent section is a
/// slot of its own at the empty place where it would be written, so two
/// different sections of one declaration never overlap, present or absent,
/// and are composed in canonical order. Two inserts into one container are
/// composed in list order. The slot an operation names is decided by the
/// operation, never by whether it changes anything: `imports` names its
/// module's import block ([`import_block_overlap`]), whether the block
/// changes or not.
fn nesting(
    capture: &WorkspaceCapture,
    operations: &[Operation],
    resolved: &[Resolved],
) -> Option<Diagnostic> {
    if let Some(refusal) = import_block_overlap(capture, operations, resolved) {
        return Some(refusal);
    }
    let organizes = |one: &Resolved| {
        matches!(operations.get(one.index), Some(Operation::Imports { .. }))
    };
    for (at, first) in resolved.iter().enumerate() {
        for second in resolved.iter().skip(at + 1) {
            if first.slot.path != second.slot.path
                || organizes(first)
                || organizes(second)
            {
                continue;
            }
            let clash = match (first.act, second.act) {
                // A print changes no slot.
                (Act::Print, _) | (_, Act::Print) | (Act::Insert, Act::Insert) => false,
                // A module's slot replaced or removed, the whole module or its
                // import block, is where an insert into it would go.
                (Act::Insert, _) | (_, Act::Insert)
                    if first.slot.kind == SlotKind::Module
                        && second.slot.kind == SlotKind::Module =>
                {
                    true
                }
                (Act::Insert, _) => {
                    second.span.contains_span(first.span) && !second.span.is_empty()
                }
                (_, Act::Insert) => {
                    first.span.contains_span(second.span) && !first.span.is_empty()
                }
                _ => {
                    (first.slot.kind == second.slot.kind && first.span == second.span)
                        || first.span.start() < second.span.end()
                            && second.span.start() < first.span.end()
                }
            };
            if clash {
                return Some(
                    Diagnostic::new(
                        DiagnosticCode::ToolInvalidPlan,
                        ByteSpan::empty_at(0),
                        format!(
                            "the slots of operations {} and {} of `{}` nest or overlap",
                            first.index, second.index, first.slot.path
                        ),
                    )
                    .with_related_source(
                        first.slot.path.clone(),
                        first.span,
                        "the first slot",
                    )
                    .with_related_source(
                        second.slot.path.clone(),
                        second.span,
                        "the second slot",
                    ),
                );
            }
        }
    }
    None
}

/// The `@tool.invalidPlan` of the first `imports` operation and another
/// change of the same module that overlap (05, "Transactional edit
/// plans"). `imports` names the module's import block: the place of every
/// `use` of the module, whether its imports change or not. An insert names
/// the place its items go, so it overlaps the block exactly when its text
/// holds a `use`, whose place is in the block; an insert of other forms
/// names the place after the module's items and is composed with it. Any
/// other change overlaps the block when it touches a `use` of the module.
fn import_block_overlap(
    capture: &WorkspaceCapture,
    operations: &[Operation],
    resolved: &[Resolved],
) -> Option<Diagnostic> {
    for (index, operation) in operations.iter().enumerate() {
        let Operation::Imports { path } = operation else {
            continue;
        };
        let uses = slot::position_document(capture, path)
            .ok()
            .and_then(|document| {
                document.root().map(|root| {
                    root.children()
                        .iter()
                        .filter(|node| node.kind() == SyntaxKind::Use)
                        .map(CstNode::span)
                        .collect::<Vec<_>>()
                })
            })
            .unwrap_or_default();
        let Some(other) = resolved.iter().find(|one| {
            one.index != index
                && one.slot.path == *path
                && match one.act {
                    Act::Print => false,
                    Act::Insert => one.fragment.as_ref().is_some_and(|fragment| {
                        fragment
                            .nodes()
                            .iter()
                            .any(|node| node.kind() == SyntaxKind::Use)
                    }),
                    _ => uses.iter().any(|span| {
                        span.start() < one.span.end() && one.span.start() < span.end()
                    }),
                }
        }) else {
            continue;
        };
        let (first, second) = (index.min(other.index), index.max(other.index));
        return Some(
            Diagnostic::new(
                DiagnosticCode::ToolInvalidPlan,
                ByteSpan::empty_at(0),
                format!(
                    "the slots of operations {first} and {second} of `{path}` nest or overlap: an import is written into the import block `imports` organizes"
                ),
            )
            .with_related_source(path.clone(), other.span, "the change of the import block"),
        );
    }
    None
}

/// The plan of an invalid unit, returned with its refusal: the operations
/// and, for each, the edit of its slot as written.
fn written_plan(
    capture: &WorkspaceCapture,
    operations: &[Operation],
    resolved: &[Resolved],
) -> EditPlan {
    let mut builder = PlanBuilder::new(
        env!("CARGO_PKG_VERSION"),
        capture.revision().map(str::to_owned),
    );
    for operation in operations {
        builder = builder.operation(operation.clone());
    }
    for one in resolved.iter().filter(|one| one.act != Act::Print) {
        let bytes = base_document(capture, &one.slot.path)
            .ok()
            .and_then(|document| document.text().map(|text| text.as_bytes().to_vec()))
            .unwrap_or_default();
        builder = builder.captured(one.slot.path.clone(), &bytes);
        let replacement = one.fragment.as_ref().map(fragment_text).unwrap_or_default();
        if let Some(edit) = Edit::of_document(
            one.slot.path.clone(),
            one.span,
            replacement,
            "@source",
            &bytes,
        ) {
            builder = builder.edit(edit);
        }
    }
    builder.build().into_plan()
}

/// The text of a fragment's nodes in its host.
fn fragment_text(fragment: &Fragment) -> String {
    let span = fragment.span();
    fragment
        .host()
        .text()
        .and_then(|text| text.get(span.start()..span.end()))
        .unwrap_or_default()
        .to_owned()
}

// ---------------------------------------------------------------------------
// Composition and staging.

/// The bytes of a document before (`None` for a created module) and after
/// (`None` for a removal).
type Sides = (Option<Vec<u8>>, Option<Vec<u8>>);

/// The documents the plan changes, by path.
struct Staged {
    documents: BTreeMap<String, Sides>,
}

/// The canonical text of a document: the formatter's for a source document,
/// its tokens for a data document.
enum Canon<'d> {
    Source(CanonicalDocument),
    Data(DataTokens<'d>),
}

impl<'d> Canon<'d> {
    fn of(document: &'d Document) -> Option<Self> {
        match document.mode() {
            DocumentMode::Source => CanonicalDocument::of(document).map(Self::Source),
            DocumentMode::Data => Some(Self::Data(DataTokens(document))),
        }
    }
}

impl Canonical for Canon<'_> {
    fn text_at(&self, span: ByteSpan) -> String {
        match self {
            Self::Source(canonical) => canonical.text_at(span),
            Self::Data(tokens) => tokens.text_at(span),
        }
    }

    fn ordinals(&self, node: &CstNode) -> Vec<(ByteSpan, Option<u64>)> {
        match self {
            Self::Source(canonical) => canonical.ordinals(node),
            Self::Data(tokens) => tokens.ordinals(node),
        }
    }
}

/// `@syntax.invalidForm` over the whole of `printed`, the print of the
/// document `path`: a print that does not keep the composed tree's shape.
fn misshapen(path: &str, printed: &str, reason: &str) -> Box<Planned> {
    Box::new(Planned::Syntax(
        vec![
            Diagnostic::new(
                DiagnosticCode::SyntaxInvalidForm,
                ByteSpan::new(0, printed.len()),
                format!(
                    "the printed document does not keep the shape of the composed tree: {reason}"
                ),
            )
            .with_source_id(path),
        ],
        BTreeMap::from([(path.to_owned(), printed.to_owned())]),
    ))
}

/// The reader of `mode`.
fn read(mode: DocumentMode, path: &str, bytes: &[u8]) -> Document {
    match mode {
        DocumentMode::Source => parse_source(Some(path), bytes),
        DocumentMode::Data => parse_data(Some(path), bytes),
    }
}

/// Composes every operation into its document, prints each, reads each
/// print again, and checks its shape.
fn stage(
    capture: &WorkspaceCapture,
    resolved: &[Resolved],
) -> Result<Staged, Box<Planned>> {
    let mut by_path: BTreeMap<&str, Vec<&Resolved>> = BTreeMap::new();
    for one in resolved {
        by_path.entry(one.slot.path.as_str()).or_default().push(one);
    }
    let mut documents = BTreeMap::new();
    let mut rejected = Vec::new();
    let mut rejected_texts = BTreeMap::new();
    for (path, operations) in by_path {
        let exists = operations.iter().any(|one| one.slot.exists);
        let base = if exists {
            Some(
                base_document(capture, path)
                    .map_err(|reason| Box::new(Planned::InvalidInput(reason)))?,
            )
        } else {
            None
        };
        let before = base
            .as_ref()
            .and_then(Document::text)
            .map(|text| text.as_bytes().to_vec());
        // A whole module removed.
        if operations
            .iter()
            .any(|one| one.act == Act::Remove && one.slot.kind == SlotKind::Module)
        {
            documents.insert(path.to_owned(), (before, None));
            continue;
        }
        let document = base.unwrap_or_else(|| parse_source(Some(path), b""));
        let mut changes = Vec::new();
        for one in &operations {
            let change = match (one.act, &one.fragment) {
                // The document is printed, as every document a plan touches.
                (Act::Print, _) => continue,
                (Act::Replace, Some(fragment)) => TreeChange::Replace {
                    span: one.span,
                    fragment,
                },
                (Act::Insert, Some(fragment)) => TreeChange::Insert {
                    container: if one.slot.exists {
                        one.span
                    } else {
                        document.root().map_or(one.span, CstNode::span)
                    },
                    fragment,
                },
                _ => TreeChange::Remove { span: one.span },
            };
            changes.push(change);
        }
        let composed = compose(&document, &changes)
            .map_err(|error| misshapen(path, "", &error.to_string()))?;
        let composed_text = composed.document().text().unwrap_or_default();
        // The reader's own tree of the composed text: a composed document the
        // reader rejects is a syntax rejection of the plan (Q1).
        let read_back = read(document.mode(), path, composed_text.as_bytes());
        if read_back.has_errors() {
            rejected.extend(read_back.diagnostics().iter().cloned());
            rejected_texts.insert(path.to_owned(), composed_text.to_owned());
            continue;
        }
        let printed = vibra_fmt::format_document(&read_back)
            .unwrap_or_else(|| composed_text.to_owned());
        let reprinted = read(document.mode(), path, printed.as_bytes());
        if reprinted.has_errors() {
            rejected.extend(reprinted.diagnostics().iter().cloned());
            rejected_texts.insert(path.to_owned(), printed);
            continue;
        }
        let (Some(composed_canonical), Some(printed_canonical)) =
            (Canon::of(composed.document()), Canon::of(&reprinted))
        else {
            return Err(misshapen(path, &printed, "no canonical text"));
        };
        let mut placed = Vec::new();
        for (change, span) in changes.iter().zip(composed.placed()) {
            let fragment = match change {
                TreeChange::Replace { fragment, .. }
                | TreeChange::Insert { fragment, .. } => fragment,
                TreeChange::Remove { .. } => continue,
            };
            let (Some(span), Some(canonical)) = (span, Canon::of(fragment.host()))
            else {
                continue;
            };
            placed.push((*span, canonical.text_at(fragment.span())));
        }
        same_shape(
            composed.document(),
            &reprinted,
            &placed,
            &composed_canonical,
            &printed_canonical,
        )
        .map_err(|error| misshapen(path, &printed, error.reason()))?;
        documents.insert(path.to_owned(), (before, Some(printed.into_bytes())));
    }
    if !rejected.is_empty() {
        return Err(Box::new(Planned::Syntax(rejected, rejected_texts)));
    }
    Ok(Staged { documents })
}

/// The workspace path `path` under `root`, one component per part.
fn under(root: &Path, path: &str) -> PathBuf {
    path.split('/')
        .fold(root.to_path_buf(), |joined, part| joined.join(part))
}

// ---------------------------------------------------------------------------
// The edits.

/// The smallest node of `root` with a tree kind whose span holds `span`.
fn smallest(root: &CstNode, span: ByteSpan) -> (&CstNode, &'static str) {
    let mut found = (root, root.kind().tree_kind().unwrap_or("@source"));
    let mut node = root;
    while let Some(child) = node.children().iter().find(|child| {
        child.span().contains_span(span)
            && !(span.is_empty()
                && child.span().end() == span.start()
                && child.span().start() != span.start())
    }) {
        if let Some(kind) = child.kind().tree_kind()
            && !child.kind().is_leaf()
        {
            found = (child, kind);
        }
        node = child;
    }
    found
}

/// The one edit of a changed document: the bytes before and after share a
/// prefix and a suffix; the smallest node of the document before that holds
/// the bytes between is replaced by the bytes the print has there.
fn changed_edit(
    path: &str,
    mode: DocumentMode,
    before: &[u8],
    after: &[u8],
) -> Option<Edit> {
    if before == after {
        return None;
    }
    let prefix = before
        .iter()
        .zip(after)
        .take_while(|(left, right)| left == right)
        .count();
    let room = before.len().min(after.len()) - prefix;
    let suffix = before
        .iter()
        .rev()
        .zip(after.iter().rev())
        .take(room)
        .take_while(|(left, right)| left == right)
        .count();
    let changed = ByteSpan::new(prefix, before.len() - suffix);
    let document = read(mode, path, before);
    let (span, kind) =
        document
            .root()
            .map_or((ByteSpan::new(0, before.len()), "@source"), |root| {
                let (node, kind) = smallest(root, changed);
                (node.span(), kind)
            });
    let end = (span.end() + after.len()).checked_sub(before.len())?;
    let replacement = std::str::from_utf8(after.get(span.start()..end)?).ok()?;
    Edit::of_document(path, span, replacement, kind, before)
}

// ---------------------------------------------------------------------------
// The report.

/// What a check of one snapshot establishes: the identities and the facts
/// the postconditions compare.
struct Facts {
    check: WorkspaceCheck,
    identities: Option<Identities>,
    local: BTreeSet<String>,
    local_identities: BTreeSet<String>,
    ceilings: BTreeMap<String, String>,
    performed: BTreeMap<String, String>,
    admissions: BTreeMap<String, String>,
    recipes: BTreeMap<(String, String), Option<String>>,
}

impl Facts {
    fn of(snapshot: &SourceSnapshot) -> Self {
        // The facts record each body's performed row, which `@effects`
        // compares.
        let check = check_snapshot_with_facts(snapshot, None, &Expectations::default());
        let resolved = crate::resolve::resolve_input(snapshot).ok().map(|input| {
            let resolution = vibra_resolve::resolve(&input);
            (input, resolution)
        });
        let identities = resolved.as_ref().and_then(|(input, resolution)| {
            identity::identities(
                snapshot,
                input,
                resolution,
                check.check(),
                check.entries(),
                check.covered(),
            )
            .ok()
        });
        let local = snapshot
            .units()
            .iter()
            .filter(|unit| unit.kind() != UnitKind::Dependency)
            .flat_map(|unit| {
                unit.modules()
                    .iter()
                    .map(|module| module.source_id().to_owned())
            })
            .collect::<BTreeSet<_>>();
        let mut facts = Self {
            check,
            identities,
            local_identities: resolved
                .as_ref()
                .map(|(_, resolution)| {
                    resolution
                        .declarations()
                        .iter()
                        .filter(|declaration| local.contains(declaration.source_id()))
                        .map(|declaration| declaration.identity().as_str().to_owned())
                        .collect()
                })
                .unwrap_or_default(),
            local,
            ceilings: BTreeMap::new(),
            performed: BTreeMap::new(),
            admissions: BTreeMap::new(),
            recipes: BTreeMap::new(),
        };
        if let Some((_, resolution)) = &resolved {
            facts.ceilings = proc_rows(&facts.check, &facts.local, |body| {
                body.ceiling.value.as_ref()
            });
            facts.performed = proc_rows(&facts.check, &facts.local, |body| {
                body.performed.value.as_ref()
            });
            // A target's admission ceiling and recipes are written in the
            // project file, so they are known whether or not its entry
            // checks.
            for target in snapshot.project().project().targets() {
                if target.kind() != TargetKind::Bin {
                    continue;
                }
                let Some(identity) = target.entry().and_then(|(atom, _)| {
                    entry_identity(resolution, &facts.local, atom)
                }) else {
                    continue;
                };
                facts
                    .admissions
                    .insert(identity.clone(), admission_text(target));
                for (leaf, recipe) in crate::binding::recipe_identities(target) {
                    facts.recipes.insert((identity.clone(), leaf), recipe);
                }
            }
        }
        facts
    }

    /// Every declaration of the local units, with its claim and its
    /// witness, each `None` when it is not decided
    /// ([`identity::identities`]).
    fn declarations(&self) -> BTreeMap<String, (Option<String>, Option<String>)> {
        let Some(identities) = &self.identities else {
            return BTreeMap::new();
        };
        identities
            .declarations
            .iter()
            .filter(|(identity, _)| self.local_identities.contains(*identity))
            .map(|(identity, found)| {
                (
                    identity.clone(),
                    (
                        found.claim().map(str::to_owned),
                        found.witness().map(str::to_owned),
                    ),
                )
            })
            .collect()
    }

    /// The uses and checker choices of `declaration`'s body: each site,
    /// with what is bound there (empty for a use, the choice's kind for a
    /// choice), to the bound identity.
    fn uses(&self, declaration: &str) -> BTreeMap<(u64, &'static str), String> {
        self.identities
            .as_ref()
            .and_then(|identities| identities.witnesses.record(declaration))
            .and_then(|record| {
                record
                    .members()
                    .iter()
                    .find(|member| member.declaration == declaration)
            })
            .map(|member| {
                member
                    .uses
                    .iter()
                    .map(|found| ((found.token, ""), found.declaration.clone()))
                    .chain(member.choices.iter().map(|choice| {
                        (
                            (choice.site, choice.kind.as_atom()),
                            choice.declaration.clone(),
                        )
                    }))
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// The canonical text of a row: its roots as atoms, sorted, in braces.
fn row_text(row: &vibra_ir::Row) -> String {
    let mut roots = row
        .roots()
        .iter()
        .map(|root| format!("@{}", root.path()))
        .collect::<Vec<_>>();
    roots.sort();
    format!("{{{}}}", roots.join(" "))
}

/// The identity of the top-level declaration of the local units that the
/// entry atom `atom` (`@unit.module.name`) names.
fn entry_identity(
    resolution: &vibra_resolve::Resolution,
    local: &BTreeSet<String>,
    atom: &str,
) -> Option<String> {
    let path = atom.strip_prefix('@').unwrap_or(atom);
    let (module, name) = path.rsplit_once('.')?;
    let module = format!("@{module}");
    resolution
        .declarations()
        .iter()
        .find(|declaration| {
            let anchor = declaration.anchor();
            local.contains(declaration.source_id())
                && anchor.owner().is_empty()
                && anchor.module() == module
                && anchor.name() == name
        })
        .map(|declaration| declaration.identity().as_str().to_owned())
}

/// The canonical text of a target's admission ceiling, as its `effects`
/// list is written: the roots as atoms, sorted, in braces.
fn admission_text(target: &crate::project::Target) -> String {
    let mut roots = target
        .effects()
        .iter()
        .map(|(root, _)| {
            if root.starts_with('@') {
                root.clone()
            } else {
                format!("@{root}")
            }
        })
        .collect::<Vec<_>>();
    roots.sort();
    roots.dedup();
    format!("{{{}}}", roots.join(" "))
}
/// A row of every `proc` of the local units, read by `side` from the
/// check's effect facts, as its canonical text: the resolved roots, which
/// do not depend on how a module spelled them; `@unavailable` when the
/// check decided none.
fn proc_rows(
    check: &WorkspaceCheck,
    local: &BTreeSet<String>,
    side: fn(&BodyEffects) -> Option<&vibra_ir::Row>,
) -> BTreeMap<String, String> {
    let Some(result) = check.check() else {
        return BTreeMap::new();
    };
    result
        .facts()
        .effects()
        .iter()
        .filter(|body| body.kind == BodyKind::Proc && local.contains(&*body.source_id))
        .filter_map(|body| {
            let identity = body.identity.clone()?;
            let row = side(body).map_or_else(|| UNAVAILABLE.to_owned(), row_text);
            Some((identity, row))
        })
        .collect()
}
/// The postconditions: every identity and fact of the local units that
/// differs between the two checks (Q19, Q49).
fn postconditions(before: &Facts, after: &Facts) -> Vec<Postcondition> {
    let mut found = Vec::new();
    let old = before.declarations();
    let new = after.declarations();
    let keys = old.keys().chain(new.keys()).collect::<BTreeSet<_>>();
    let unavailable = || UNAVAILABLE.to_owned();
    for identity in keys {
        match (old.get(identity), new.get(identity)) {
            (Some(_), None) => found.push(Postcondition::fact(
                identity.clone(),
                PostconditionKind::Nominal,
                Some(identity.clone()),
                None,
            )),
            (None, Some(_)) => found.push(Postcondition::fact(
                identity.clone(),
                PostconditionKind::Nominal,
                None,
                Some(identity.clone()),
            )),
            (Some(was), Some(now)) => {
                let claim = |side: &(Option<String>, Option<String>)| {
                    side.0.clone().unwrap_or_else(unavailable)
                };
                let witness = |side: &(Option<String>, Option<String>)| {
                    side.1.clone().unwrap_or_else(unavailable)
                };
                if claim(was) != claim(now) {
                    found.push(Postcondition::fact(
                        identity.clone(),
                        PostconditionKind::Claim,
                        Some(claim(was)),
                        Some(claim(now)),
                    ));
                }
                if witness(was) != witness(now) {
                    let old_uses = before.uses(identity);
                    let new_uses = after.uses(identity);
                    let sites = old_uses
                        .keys()
                        .chain(new_uses.keys())
                        .collect::<BTreeSet<_>>();
                    let uses = sites
                        .into_iter()
                        .filter(|site| old_uses.get(site) != new_uses.get(site))
                        .map(|site| UseChange {
                            site: site.0,
                            before: old_uses.get(site).cloned(),
                            after: new_uses.get(site).cloned(),
                        })
                        .collect();
                    found.push(Postcondition::witness(
                        identity.clone(),
                        Some(witness(was)),
                        Some(witness(now)),
                        uses,
                    ));
                }
            }
            (None, None) => {}
        }
    }
    for (identity, was) in &before.ceilings {
        if let Some(now) = after.ceilings.get(identity)
            && was != now
        {
            found.push(Postcondition::fact(
                identity.clone(),
                PostconditionKind::Ceiling,
                Some(was.clone()),
                Some(now.clone()),
            ));
        }
    }
    for (identity, was) in &before.performed {
        if let Some(now) = after.performed.get(identity)
            && was != now
        {
            found.push(Postcondition::fact(
                identity.clone(),
                PostconditionKind::Effects,
                Some(was.clone()),
                Some(now.clone()),
            ));
        }
    }
    let entries = before
        .admissions
        .keys()
        .chain(after.admissions.keys())
        .collect::<BTreeSet<_>>();
    for entry in entries {
        let (was, now) = (before.admissions.get(entry), after.admissions.get(entry));
        if was != now {
            found.push(Postcondition::fact(
                entry.clone(),
                PostconditionKind::Admission,
                was.cloned(),
                now.cloned(),
            ));
        }
    }
    let leaves = before
        .recipes
        .keys()
        .chain(after.recipes.keys())
        .collect::<BTreeSet<_>>();
    for key in leaves {
        let (was, now) = (
            before.recipes.get(key).cloned().flatten(),
            after.recipes.get(key).cloned().flatten(),
        );
        if was != now {
            found.push(Postcondition::recipe(
                key.0.clone(),
                key.1.clone(),
                was,
                now,
            ));
        }
    }
    found
}

/// The text of each document `diagnostics` name, primary or related, as the
/// capture `proposed` read it.
fn named_texts(
    proposed: &WorkspaceCapture,
    diagnostics: &[Diagnostic],
) -> BTreeMap<String, String> {
    let named = diagnostics
        .iter()
        .flat_map(|diagnostic| {
            diagnostic.source_id().into_iter().chain(
                diagnostic
                    .related()
                    .iter()
                    .filter_map(|related| related.source_id.as_deref()),
            )
        })
        .collect::<BTreeSet<_>>();
    let records = proposed
        .snapshot()
        .map(SourceSnapshot::revision_records)
        .unwrap_or_default();
    records
        .iter()
        .map(|record| (record.source_id(), record.bytes()))
        .chain(
            proposed
                .documents()
                .iter()
                .map(|(source_id, bytes)| (source_id.as_str(), bytes.as_slice())),
        )
        .filter(|(source_id, _)| named.contains(source_id))
        .map(|(source_id, bytes)| {
            (
                source_id.to_owned(),
                String::from_utf8_lossy(bytes).into_owned(),
            )
        })
        .collect()
}

/// The voids the bytes alone decide: each approval current before whose
/// pinned file the plan changes, with one `@file` cause per such file
/// (Q45).
fn byte_voids(
    snapshot: &SourceSnapshot,
    before: &WorkspaceCheck,
    changed: &BTreeSet<String>,
) -> Vec<Voided> {
    approval::approvals(snapshot)
        .iter()
        .filter(|document| {
            before.approvals().iter().any(|state| {
                state.identity == document.identity()
                    && state.state == ApprovalStatus::Current
            })
        })
        .filter_map(|document| {
            let causes = document
                .files()
                .iter()
                .filter(|file| changed.contains(&file.source_id))
                .map(|file| Cause {
                    kind: CauseKind::File,
                    subject: file.source_id.clone(),
                })
                .collect::<Vec<_>>();
            (!causes.is_empty()).then(|| Voided {
                target: document.target().to_owned(),
                identity: document.identity().to_owned(),
                causes,
            })
        })
        .collect()
}

/// Lays the staged documents over the base tree, captures and checks the
/// staged tree, and derives every field of the report from the two
/// captures: the resulting diagnostics over the coverage `target` selects
/// (`None`, every local target and `@tests`), every other field over the
/// whole tree.
fn report(
    capture: &WorkspaceCapture,
    operations: &[Operation],
    staged: Staged,
    target: Option<&str>,
) -> Planned {
    let Some(root) = capture.root() else {
        return Planned::InvalidInput("the workspace has no project".to_owned());
    };
    let real = RealTree::new();
    let mut tree = StagedTree::new(&real);
    let mut overlay = BTreeMap::new();
    let mut builder = PlanBuilder::new(
        env!("CARGO_PKG_VERSION"),
        capture.revision().map(str::to_owned),
    );
    for operation in operations {
        builder = builder.operation(operation.clone());
    }
    let mut changed = BTreeSet::new();
    for (path, (before, after)) in staged.documents {
        let mode = DocumentMode::from_path(&path).unwrap_or(DocumentMode::Source);
        match (&before, &after) {
            (Some(before), Some(after)) => {
                builder = builder.captured(path.clone(), before);
                if let Some(edit) = changed_edit(&path, mode, before, after) {
                    builder = builder.edit(edit);
                    changed.insert(path.clone());
                    tree.write(under(root, &path), after.clone());
                    overlay.insert(path, Some(after.clone()));
                }
            }
            (None, Some(after)) => {
                let kind = if mode == DocumentMode::Data {
                    "@data"
                } else {
                    "@source"
                };
                builder = builder.edit(Edit::create(
                    path.clone(),
                    String::from_utf8_lossy(after).into_owned(),
                    kind,
                ));
                changed.insert(path.clone());
                tree.write(under(root, &path), after.clone());
                overlay.insert(path, Some(after.clone()));
            }
            (Some(before), None) => {
                builder = builder.remove(path.clone(), before);
                changed.insert(path.clone());
                tree.remove(under(root, &path));
                overlay.insert(path, None);
            }
            (None, None) => {}
        }
    }
    let proposed = WorkspaceCapture::capture_in(&tree, root, Discovery::Exact);
    let mut observations = capture.observations().to_vec();
    observations.extend(tree.observations());
    // The plan, and the approval states of the check of the capture before
    // when one ran.
    let (built, checked) = match (capture.snapshot(), proposed.snapshot()) {
        // The route back, or a staged capture that could not finish.
        (None, after) => {
            let diagnostics = after.map_or_else(
                || proposed.diagnostics().to_vec(),
                |snapshot| {
                    check_snapshot(snapshot, None, &Expectations::default())
                        .diagnostics()
                        .to_vec()
                },
            );
            (builder.diagnostics(diagnostics).incomplete().build(), None)
        }
        (Some(base), None) => {
            let before = check_snapshot(base, None, &Expectations::default());
            let mut builder = builder
                .diagnostics(proposed.diagnostics().to_vec())
                .incomplete();
            for voided in byte_voids(base, &before, &changed) {
                builder = builder.voided(voided);
            }
            (builder.build(), Some(before.approvals().to_vec()))
        }
        (Some(base), Some(after)) => {
            let before = Facts::of(base);
            let now = Facts::of(after);
            let resulting = match target {
                None => now.check.diagnostics().to_vec(),
                Some(_) => check_snapshot(after, target, &Expectations::default())
                    .diagnostics()
                    .to_vec(),
            };
            let mut builder = builder.diagnostics(resulting);
            for postcondition in postconditions(&before, &now) {
                builder = builder.postcondition(postcondition);
            }
            for voided in approval::voided(
                before.check.approvals(),
                after,
                Some(now.check.claims()),
            ) {
                builder = builder.voided(Voided {
                    target: voided.target,
                    identity: voided.identity,
                    causes: voided.causes,
                });
            }
            if before.identities.is_none() || now.identities.is_none() {
                builder = builder.incomplete();
            }
            (builder.build(), Some(before.check.approvals().to_vec()))
        }
    };
    let proposal = |plan: EditPlan| {
        let texts = named_texts(&proposed, &plan.resulting_diagnostics);
        Box::new(Proposal {
            plan,
            observations,
            overlay,
            texts,
            approvals: checked,
        })
    };
    match built {
        Built::Plan(plan) => Planned::Plan(proposal(plan)),
        Built::Invalid(plan, refusal) => Planned::Invalid(proposal(plan), refusal),
    }
}
