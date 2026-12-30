//! The `index` member: the `@index.v2` document of the local package.
//!
//! `docs/spec/05-tooling.md`, "Index records";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q28, Q33, and Q34. The index
//! holds the workspace revision and three lists:
//!
//! - **`declarations`**, the declaration records of the local package,
//!   modules included, sorted by the UTF-8 bytes of `id`: the very list of
//!   the `declarations` expansion ([`Records::declaration_records`]), so the
//!   two never disagree. The index is whole wherever it is stated: `--include
//!   index` states every declaration, with or without
//!   `--expand declarations`;
//! - **`implementations`**, one index implementation record per `impl`
//!   block of the local package, sorted by the canonical bytes of its
//!   `implementation.contract`, then of its `implementation.receiver`,
//!   whose `id` is the block's identity and whose `members` are the block's
//!   members in written order, its choices among them, each with its own
//!   identity as `id`; no member of a block is a record of `declarations`;
//! - **`references`**, the reference records of every reference resolution
//!   binds in the local package, sorted by `source`, then `start`, then
//!   `end`.
//!
//! Every record reads the query's one check and resolution through the
//! record builders of [`expansions`]; nothing here checks, resolves, or
//! decides a fact. The implementation record is the one the checker built
//! ([`vibra_types::Facts::implementations`]); a member's contract member is
//! the pairing the checker decided ([`vibra_types::Facts::implemented`]) and
//! its signature record the one it kept ([`vibra_types::Facts::signature`]).
//! A reference's `to` is the declaration resolution bound the name to:
//! a name is bound by resolution alone, so every `to` is stated. The index
//! holds referential integrity: each field whose value is a declaration's
//! identity is a foreign key, and every such identity that names a
//! declaration of the local package is one a record of the same index
//! states, the `id` of a declaration record, of an implementation record,
//! or of an entry of its `members` (Q66). The block's identity is derived
//! once (`slot::block_identity`), and a member's is resolution's.
//!
//! The member is the index's JSON form: its fields in the order of the
//! VIBON document, atoms keeping their `@`, absent optional fields `null`.
//! The VIBON document is written from it by [`IndexDocument::from_json`],
//! led by the schema [`index_schema`], and its canonical bytes are those the
//! schema reader gives it. A record that cannot be stated whole makes the
//! member unavailable, so no list is ever silently shorter; an index past
//! the output bound is the renderer's exhausted envelope, whose `index` is
//! `null` (Q28).

use std::rc::Rc;

use vibra_diagnostics::ByteSpan;
use vibra_resolve::{DeclarationId, DeclarationKind, ResolvedDeclaration};
use vibra_syntax::source::{Declaration, Impl, Module};
use vibra_syntax::{
    DataValue, FieldSchema, IntegerSuffix, RecordSchema, Schema, Slot, TypedDocument,
    canonical_string, decode, module, parse_data, parse_source,
};

use super::effects::span_record;
use super::expansions::{self, Records};
use super::semantic::{member, object, vibon_json};
use super::subject::Json;
use super::{Member, QueryOptions, Resolved};
use crate::format_plan::WorkspaceCapture;
use crate::identity::claim::{implementation_record, open_type, signature_record};

/// The format atom of the index, `@` included.
pub const INDEX_FORMAT: &str = "@index.v2";

/// The declaration kinds of `docs/spec/02-type-system.md`, "Declared types".
const DECLARATION_KINDS: [&str; 9] = [
    "@module",
    "@type",
    "@interface",
    "@case",
    "@fn",
    "@proc",
    "@value",
    "@test",
    "@associatedType",
];

/// The kinds of an application fact.
const APPLICATION_KINDS: [&str; 6] = [
    "@function",
    "@procPlan",
    "@constructor",
    "@contract",
    "@recordProjection",
    "@collectionLookup",
];

/// The selections of a dispatch fact.
const SELECTIONS: [&str; 4] = ["@static", "@default", "@dynamic", "@closed"];

// ---------------------------------------------------------------------------
// The schema.

fn record(fields: Vec<FieldSchema>) -> Slot {
    Slot::Record(RecordSchema::new(fields))
}

fn required(name: &'static str, slot: Slot) -> FieldSchema {
    FieldSchema::required(name, slot)
}

fn optional(name: &'static str, slot: Slot) -> FieldSchema {
    FieldSchema::optional(name, slot)
}

fn string() -> Slot {
    Slot::Str(None)
}

/// A span record `{sourceId start end}`.
fn span() -> Slot {
    record(vec![
        required("sourceId", string()),
        required("start", Slot::Integer(IntegerSuffix::U64)),
        required("end", Slot::Integer(IntegerSuffix::U64)),
    ])
}

/// A row `{roots}`: entity reference records `{path seed}`.
fn row() -> Slot {
    record(vec![required(
        "roots",
        Slot::list(record(vec![
            required("path", Slot::Atom(None)),
            required("seed", string()),
        ])),
    )])
}

/// An application fact, in the chapter's order.
fn application() -> Slot {
    record(vec![
        required("source", span()),
        required("kind", Slot::AtomOf(APPLICATION_KINDS.to_vec())),
        optional("callee", string()),
        optional("calleeType", open_type()),
        required("positional", Slot::list(open_type())),
        required("labels", Slot::dict(string(), open_type())),
        required("resultType", open_type()),
        optional(
            "dispatch",
            record(vec![
                required("contract", string()),
                required("member", string()),
                required("receiver", open_type()),
                required("selection", Slot::AtomOf(SELECTIONS.to_vec())),
                required("destination", Slot::Bool),
                optional("selected", string()),
            ]),
        ),
    ])
}

/// The `facts` record, in the chapter's order.
fn facts() -> Slot {
    record(vec![
        optional("signature", signature_record()),
        optional("ceiling", row()),
        optional("effects", row()),
        required("errors", Slot::list(open_type())),
        optional("applications", Slot::list(application())),
        required(
            "contracts",
            Slot::list(record(vec![
                required("kind", Slot::Atom(None)),
                required("predicate", string()),
                optional("consequence", string()),
            ])),
        ),
        optional("claimIdentity", string()),
        optional("witnessIdentity", string()),
    ])
}

/// A declaration record.
fn declaration() -> Slot {
    record(vec![
        required("id", string()),
        required("kind", Slot::AtomOf(DECLARATION_KINDS.to_vec())),
        required("module", Slot::Atom(None)),
        optional("owner", string()),
        optional("access", Slot::AtomOf(vec!["@public", "@private"])),
        required("source", span()),
        required("text", string()),
        optional(
            "binding",
            record(vec![
                required("provider", Slot::Atom(None)),
                required("wireSymbol", string()),
            ]),
        ),
        optional("facts", facts()),
    ])
}

/// An index implementation record.
fn implementation() -> Slot {
    record(vec![
        required("id", string()),
        required("implementation", implementation_record()),
        required("source", span()),
        required("text", string()),
        required(
            "members",
            Slot::list(record(vec![
                required("id", string()),
                required("member", string()),
                required("source", span()),
                optional("signature", signature_record()),
                required("text", string()),
                optional(
                    "facts",
                    record(vec![
                        optional("effects", row()),
                        optional("applications", Slot::list(application())),
                    ]),
                ),
            ])),
        ),
    ])
}

/// A reference record.
fn reference() -> Slot {
    record(vec![
        required("from", string()),
        required("written", string()),
        required("source", span()),
        required("to", string()),
    ])
}

/// The closed schema of `@index.v2`: the fields of the chapter's tables in
/// order. The schema reader is the index's decoder.
#[must_use]
pub fn index_schema() -> Schema {
    Schema::new(
        INDEX_FORMAT,
        vec![
            required("revision", string()),
            required("declarations", Slot::list(declaration())),
            required("implementations", Slot::list(implementation())),
            required("references", Slot::list(reference())),
        ],
    )
}

// ---------------------------------------------------------------------------
// The document.

/// One step of the walk that writes a JSON value as VIBON text.
enum Write<'j> {
    /// Write `value` as a value of `slot`.
    Value(Rc<Slot>, &'j Json),
    /// Write this text.
    Text(&'static str),
    /// Write this name and `: `.
    Name(String),
}

/// The fields of `object` written as the record `schema` lists them, each
/// with its slot, in schema order: an absent or `null` optional field is
/// not written, and a field the schema does not list is no record of it.
fn record_steps<'j>(
    schema: &RecordSchema,
    object: &'j [(String, Json)],
) -> Option<Vec<Write<'j>>> {
    let listed = |name: &str| schema.fields().iter().any(|field| field.name() == name);
    if !object.iter().all(|(name, _)| listed(name)) {
        return None;
    }
    let mut steps = vec![Write::Text("{")];
    let mut first = true;
    for field in schema.fields() {
        let value = object
            .iter()
            .find(|(name, _)| name == field.name())
            .map(|(_, value)| value);
        match value {
            None | Some(Json::Null) if !field.is_required() => continue,
            None | Some(Json::Null) => return None,
            Some(value) => {
                if !first {
                    steps.push(Write::Text(" "));
                }
                first = false;
                steps.push(Write::Name(field.name().to_owned()));
                steps.push(Write::Value(Rc::new(field.slot().clone()), value));
            }
        }
    }
    steps.push(Write::Text("}"));
    Some(steps)
}

/// The VIBON text of the JSON value `value` read as a value of `slot`: a
/// string of an atom slot is the atom, a number of an integer slot carries
/// the slot's suffix, an object of a record slot is the record in schema
/// order without its `null` optional fields, of a dict slot the dict, and an
/// array the list. The walk keeps its own stack. `None` when the value is no
/// value of the slot.
fn write_vibon(slot: Slot, value: &Json) -> Option<String> {
    let mut out = String::new();
    let mut walk = vec![Write::Value(Rc::new(slot), value)];
    while let Some(step) = walk.pop() {
        let slot = match step {
            Write::Text(text) => {
                out.push_str(text);
                continue;
            }
            Write::Name(name) => {
                out.push_str(&name);
                out.push_str(" = ");
                continue;
            }
            Write::Value(slot, value) => (slot, value),
        };
        let (slot, value) = slot;
        let mut steps: Vec<Write<'_>> = Vec::new();
        match (&*slot, value) {
            (Slot::Lazy(make), _) => steps.push(Write::Value(Rc::new(make()), value)),
            (Slot::Bool, Json::Bool(flag)) => {
                out.push_str(if *flag { "true" } else { "false" });
            }
            (Slot::Str(_), Json::String(text)) => out.push_str(&canonical_string(text)),
            (Slot::Integer(IntegerSuffix::U64), Json::Integer(number)) => {
                out.push_str(&number.to_string());
                out.push_str("u64");
            }
            (Slot::Atom(_), Json::String(atom)) if atom.starts_with('@') => {
                out.push_str(atom);
            }
            (Slot::AtomOf(atoms), Json::String(atom))
                if atoms.contains(&atom.as_str()) =>
            {
                out.push_str(atom);
            }
            (Slot::List { element, .. }, Json::Array(items)) => {
                let element = Rc::new((**element).clone());
                steps.push(Write::Text("["));
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        steps.push(Write::Text(" "));
                    }
                    steps.push(Write::Value(Rc::clone(&element), item));
                }
                steps.push(Write::Text("]"));
            }
            (Slot::Dict { key, value: entry }, Json::Object(entries)) => {
                if !matches!(**key, Slot::Str(_)) {
                    return None;
                }
                if entries.is_empty() {
                    out.push_str("[=]");
                    continue;
                }
                let entry = Rc::new((**entry).clone());
                steps.push(Write::Text("["));
                for (index, (name, item)) in entries.iter().enumerate() {
                    if index > 0 {
                        steps.push(Write::Text(" "));
                    }
                    steps.push(Write::Name(canonical_string(name)));
                    steps.push(Write::Value(Rc::clone(&entry), item));
                }
                steps.push(Write::Text("]"));
            }
            (Slot::Record(schema), Json::Object(fields)) => {
                steps = record_steps(schema, fields)?;
            }
            (Slot::Variant(variant), Json::String(atom))
                if variant.atoms().contains(&atom.as_str()) =>
            {
                out.push_str(atom);
            }
            (Slot::Variant(variant), Json::Object(fields)) => {
                let tag = fields
                    .iter()
                    .find(|(name, _)| name == variant.tag())
                    .and_then(|(_, tag)| match tag {
                        Json::String(tag) => Some(tag.as_str()),
                        _ => None,
                    })?;
                let (_, schema) =
                    variant.cases().iter().find(|(atom, _)| *atom == tag)?;
                steps = record_steps(schema, fields)?;
            }
            (Slot::Fields(inner), Json::Object(fields)) => {
                let inner = Rc::new((**inner).clone());
                steps.push(Write::Text("{"));
                for (index, (name, item)) in fields.iter().enumerate() {
                    if index > 0 {
                        steps.push(Write::Text(" "));
                    }
                    steps.push(Write::Name(name.clone()));
                    steps.push(Write::Value(Rc::clone(&inner), item));
                }
                steps.push(Write::Text("}"));
            }
            _ => return None,
        }
        walk.extend(steps.into_iter().rev());
    }
    Some(out)
}

/// An `@index.v2` document: its JSON form and its canonical bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexDocument {
    json: Json,
    canonical: String,
}

impl IndexDocument {
    /// The document whose JSON form is `json`: written as VIBON led by
    /// [`index_schema`] and read back by the schema reader, whose canonical
    /// bytes it keeps. `None` when `json` is no index in its JSON form.
    #[must_use]
    pub fn from_json(json: &Json) -> Option<Self> {
        let text = write_vibon(Slot::Record(index_schema().root().clone()), json)?;
        let canonical = decode_index(text.as_bytes()).ok()?.canonical_bytes();
        Some(Self {
            json: json.clone(),
            canonical,
        })
    }

    /// The JSON form: the member `metadata.index` holds.
    #[must_use]
    pub const fn json(&self) -> &Json {
        &self.json
    }

    /// The canonical bytes of the VIBON document: one line, no comment, no
    /// trailing newline.
    #[must_use]
    pub fn canonical_bytes(&self) -> &str {
        &self.canonical
    }
}

/// Reads `bytes` as an `@index.v2` document under [`index_schema`].
///
/// # Errors
///
/// The diagnostics of the first step of the schema reader that found a
/// fault.
pub fn decode_index(
    bytes: &[u8],
) -> Result<TypedDocument, Vec<vibra_diagnostics::Diagnostic>> {
    let (document, diagnostics) = decode(&index_schema(), None, bytes).into_parts();
    document.ok_or(diagnostics)
}

/// The canonical bytes of the index a query `payload` states under
/// `metadata.index`; `None` when the payload states none.
#[must_use]
pub fn index_text(payload: &Json) -> Option<String> {
    let field = |value: &Json, name: &str| match value {
        Json::Object(fields) => fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value.clone()),
        _ => None,
    };
    let index = field(&field(payload, "metadata")?, "index")?;
    IndexDocument::from_json(&index).map(|document| document.canonical)
}

// ---------------------------------------------------------------------------
// The records.

/// The canonical bytes of the field `name` of the canonical VIBON record
/// `record`.
fn field_bytes<'t>(record: &'t str, name: &str) -> Option<&'t str> {
    let parsed = parse_data(None, record.as_bytes());
    let DataValue::Record(fields) = parsed.value()?.value() else {
        return None;
    };
    let span = fields
        .iter()
        .find(|field| field.name() == name)?
        .value()
        .span();
    record.get(span.start()..span.end())
}

/// Every `impl` block written in the module `module_view`, in written order.
fn impl_blocks<'a>(module_view: &Module<'a>) -> Vec<Impl<'a>> {
    module_view
        .declarations()
        .into_iter()
        .flat_map(|declaration| match declaration {
            Declaration::Type(view) => view.impls(),
            Declaration::Interface(view) => view.impls(),
            _ => Vec::new(),
        })
        .collect()
}

/// The identity of the `impl` block `block` of the module `source_id`,
/// whose text is `text`: the one derivation of a block's identity
/// ([`crate::slot::block_identity`]) under the anchor of the type or
/// interface resolution records around it. `None` when no such declaration
/// is resolved or the block has no target.
fn block_identity(
    records: &Records<'_>,
    source_id: &str,
    text: &str,
    block: Impl<'_>,
) -> Option<DeclarationId> {
    let whole = block.node().span();
    let owner = records
        .resolution()
        .declarations()
        .iter()
        .filter(|declaration| {
            declaration.implementation().is_none()
                && matches!(
                    declaration.anchor().kind(),
                    DeclarationKind::Type | DeclarationKind::Interface
                )
                && declaration.source_id() == source_id
                && declaration.span().contains_span(whole)
        })
        .min_by_key(|declaration| declaration.span().len())?;
    crate::slot::block_identity(owner.anchor(), text, block)
}

/// The index implementation record of each `impl` block of the local
/// package, each with its sort key: the canonical bytes of its contract and
/// of its receiver. The record states the block's identity as `id`, and
/// each entry of its `members` the identity of its member or choice, so
/// every reference's `from` inside the block names an identity a record of
/// the index states (Q66). `None` when a block has no implementation record
/// the checker built or no identity, or a member's contract member or
/// signature record is not decided.
fn implementations(records: &Records<'_>) -> Option<Vec<((String, String), Json)>> {
    let facts = records.check().facts();
    let mut found = Vec::new();
    for (source_id, bytes) in records.local_modules() {
        let document = parse_source(Some(source_id), bytes);
        let Some(view) = module(&document) else {
            continue;
        };
        for block in impl_blocks(&view) {
            let whole = block.node().span();
            let written = facts.implementations().iter().find(|written| {
                written.source_id.as_ref() == source_id
                    && whole.contains_span(written.head)
            })?;
            let identity = block_identity(records, source_id, view.text(), block)?;
            let mut written_members = block
                .choices()
                .iter()
                .map(|choice| choice.node().span())
                .chain(
                    block
                        .members()
                        .iter()
                        .map(|callable| callable.node().span()),
                )
                .collect::<Vec<_>>();
            written_members.sort_by_key(|span| (span.start(), span.end()));
            let members = written_members
                .into_iter()
                .map(|span| member_record(records, source_id, span))
                .collect::<Option<Vec<_>>>()?;
            let key = (
                field_bytes(&written.record, "contract")?.to_owned(),
                field_bytes(&written.record, "receiver")?.to_owned(),
            );
            found.push((
                key,
                object(vec![
                    ("id", Json::String(identity.as_str().to_owned())),
                    ("implementation", vibon_json(&written.record)?),
                    ("source", span_record(source_id, whole)),
                    ("text", Json::String(records.text_at(source_id, whole)?)),
                    ("members", Json::Array(members)),
                ]),
            ));
        }
    }
    found.sort_by(|(left, _), (right, _)| {
        (left.0.as_bytes(), left.1.as_bytes())
            .cmp(&(right.0.as_bytes(), right.1.as_bytes()))
    });
    Some(found)
}

/// The member record `{id, member, source, signature?, text, facts?}` of the member
/// of an `impl` block written at `span` of `source_id`: its own identity,
/// the one resolution gives it and a reference's `from` carries (its
/// block's identity, `.`, and its name), the contract member it implements,
/// its span, the signature record the check kept of it, over its block's
/// binders, and its formatted text. A choice is a member: its
/// `member` is the associated type it chooses
/// ([`vibra_resolve::Resolution::chooses`]), and it has no `signature`, as
/// an associated type has none. `facts` is the body side of its body
/// ([`Records::entry_facts`]), absent for a choice.
fn member_record(
    records: &Records<'_>,
    source_id: &str,
    span: ByteSpan,
) -> Option<Json> {
    let facts = records.check().facts();
    let declaration: &ResolvedDeclaration = records
        .resolution()
        .declarations()
        .iter()
        .find(|declaration| {
            declaration.implementation().is_some()
                && declaration.source_id() == source_id
                && declaration.span() == span
        })?;
    let identity = declaration.identity().as_str();
    let (member, signature) =
        if let Some(chosen) = records.resolution().chooses(identity) {
            (chosen.as_str().to_owned(), Json::Null)
        } else {
            if !facts.decided(source_id, span) {
                return None;
            }
            (
                facts.implemented(identity)?.to_owned(),
                vibon_json(facts.signature(identity)?)?,
            )
        };
    Some(object(vec![
        ("id", Json::string(identity)),
        ("member", Json::String(member)),
        ("source", span_record(source_id, span)),
        ("signature", signature),
        ("text", Json::String(records.text_at(source_id, span)?)),
        ("facts", records.entry_facts(declaration)?),
    ]))
}

/// The reference records of every reference resolution binds in the local
/// package, sorted by `source`, then `start`, then `end`; `None` when one
/// cannot be stated.
fn references(records: &Records<'_>) -> Option<Vec<Json>> {
    let mut found = records
        .resolution()
        .references()
        .iter()
        .filter(|reference| records.is_local(reference.source_id()))
        .collect::<Vec<_>>();
    found.sort_by(|left, right| {
        (left.source_id(), left.span().start(), left.span().end()).cmp(&(
            right.source_id(),
            right.span().start(),
            right.span().end(),
        ))
    });
    found
        .into_iter()
        .map(|reference| records.reference_record(reference))
        .collect()
}

/// The JSON form of the index of the query's check; `None` when the check
/// did not run, the snapshot has no revision, or a record cannot be stated.
fn index_json(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Option<Json> {
    let _ = options;
    let records = expansions::parsed_package(capture, resolved)?;
    let revision = resolved.revision.as_deref()?;
    let declarations = Json::Array(records.declaration_records()?);
    let implementations = implementations(&records)?
        .into_iter()
        .map(|(_, record)| record)
        .collect();
    Some(object(vec![
        ("format", Json::string(INDEX_FORMAT)),
        ("revision", Json::string(revision)),
        ("declarations", declarations),
        ("implementations", Json::Array(implementations)),
        ("references", Json::Array(references(&records)?)),
    ]))
}

/// The `index` member: the JSON form of the local package's index,
/// unavailable when the check did not run or a record cannot be stated.
#[must_use]
pub fn index(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    index_json(capture, resolved, options).map_or_else(Member::unavailable, member)
}
