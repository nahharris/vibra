//! The four data kinds of `vibra reference`, each read at the call from the
//! table it describes, never from a copy (Q38).
//!
//! - [`grammar`]: the reader's tables in `vibra_syntax::source::keyword` and
//!   its reserved words, a `@referenceGrammar.v2` document.
//! - [`diagnostics`]: the closed registry, one entry per code in registry
//!   order, each the record a `query` of the code answers (Q37), a
//!   `@referenceDiagnostics.v2` document.
//! - [`commands`]: the capabilities `help` answers, a
//!   `@referenceCommands.v2` document.
//! - [`schemas`]: every schema the toolchain publishes, by identifier, as
//!   one JSON object.
//!
//! Each VIBON document is a compiler-owned format
//! (`docs/spec/04-programs-and-packages.md`, "Schemas"): a closed record
//! whose first field is `format`, decoded under its schema
//! ([`grammar_schema`], [`diagnostics_schema`], [`commands_schema`]) so that
//! its canonical bytes come from the one VIBON writer and a field the schema
//! does not name is refused. The canonical bytes are then laid out by the
//! formatter's rules with one final LF, as a document the toolchain writes
//! with no human author is ("Decoded values and canonical bytes").

use std::fmt;

use serde_json::{Map, Value};
use vibra_diagnostics::DiagnosticCode;
use vibra_schema::{
    COMMAND_RESULT_SCHEMA, COMMAND_RESULT_SCHEMA_ID, CommandCapability,
    REFERENCED_SCHEMAS,
};
use vibra_workspace::query::subject::RegistryEntry;
use vibra_workspace::{
    FieldSchema, RESERVED_WORDS, RecordSchema, Schema, Slot, canonical_string, decode,
    format_document, keyword, parse_data,
};

use crate::inventory::capabilities;

/// The format atom of the `grammar` document.
pub const GRAMMAR_FORMAT: &str = "@referenceGrammar.v2";

/// The format atom of the `diagnostics` document.
pub const DIAGNOSTICS_FORMAT: &str = "@referenceDiagnostics.v2";

/// The format atom of the `commands` document.
pub const COMMANDS_FORMAT: &str = "@referenceCommands.v2";

/// A defect of the toolchain: a reference document it cannot produce from
/// its own tables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Defect(String);

impl Defect {
    /// The defect `message` describes.
    pub(super) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for Defect {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Defect {}

/// A list of strings.
fn strings_slot() -> Slot {
    Slot::list(Slot::Str(None))
}

/// A list of closed records of `fields`.
fn records(fields: Vec<FieldSchema>) -> Slot {
    Slot::list(Slot::Record(RecordSchema::new(fields)))
}

/// The `@referenceGrammar.v2` schema: `format`, then `reservedWords`,
/// `constructs` (`{opener, closer}`), `sections`, `admissibleSections`
/// (`{kind, sections}`), `tagSets` (`{section, tags}`), `typeHeads`, and
/// `expressionWords`.
#[must_use]
pub fn grammar_schema() -> Schema {
    Schema::new(
        GRAMMAR_FORMAT,
        vec![
            FieldSchema::required("reservedWords", strings_slot()),
            FieldSchema::required(
                "constructs",
                records(vec![
                    FieldSchema::required("opener", Slot::Str(None)),
                    FieldSchema::required("closer", Slot::Str(None)),
                ]),
            ),
            FieldSchema::required("sections", strings_slot()),
            FieldSchema::required(
                "admissibleSections",
                records(vec![
                    FieldSchema::required("kind", Slot::Str(None)),
                    FieldSchema::required("sections", strings_slot()),
                ]),
            ),
            FieldSchema::required(
                "tagSets",
                records(vec![
                    FieldSchema::required("section", Slot::Str(None)),
                    FieldSchema::required("tags", Slot::list(Slot::Atom(None))),
                ]),
            ),
            FieldSchema::required("typeHeads", strings_slot()),
            FieldSchema::required("expressionWords", strings_slot()),
        ],
    )
}

/// The `@referenceDiagnostics.v2` schema: `format`, then `diagnostics`, a
/// list of `{code, level, domain, summary, fixCapability}` (Q37).
#[must_use]
pub fn diagnostics_schema() -> Schema {
    Schema::new(
        DIAGNOSTICS_FORMAT,
        vec![FieldSchema::required(
            "diagnostics",
            records(vec![
                FieldSchema::required("code", Slot::Atom(None)),
                FieldSchema::required(
                    "level",
                    Slot::AtomOf(vec!["@error", "@warning"]),
                ),
                FieldSchema::required("domain", Slot::Str(None)),
                FieldSchema::required("summary", Slot::Str(None)),
                FieldSchema::required(
                    "fixCapability",
                    Slot::AtomOf(vec!["@safe", "@none"]),
                ),
            ]),
        )],
    )
}

/// The `@referenceCommands.v2` schema: `format`, then `commands`, a list of
/// `CommandCapability` records `{command, operations, profiles, supported,
/// schemaIds}`.
#[must_use]
pub fn commands_schema() -> Schema {
    Schema::new(
        COMMANDS_FORMAT,
        vec![FieldSchema::required(
            "commands",
            records(vec![
                FieldSchema::required("command", Slot::Str(None)),
                FieldSchema::required("operations", strings_slot()),
                FieldSchema::required("profiles", strings_slot()),
                FieldSchema::required("supported", Slot::Bool),
                FieldSchema::required("schemaIds", strings_slot()),
            ]),
        )],
    )
}

/// The grammar tables, each list as the table holds it.
///
/// # Errors
///
/// The text the tables give is not a `@referenceGrammar.v2` document.
pub fn grammar() -> Result<String, Defect> {
    let constructs = list(keyword::CONSTRUCTS.iter().map(|(opener, closer)| {
        format!(
            "{{opener = {} closer = {}}}",
            canonical_string(opener),
            canonical_string(closer)
        )
    }));
    let admissible =
        list(keyword::ADMISSIBLE_SECTIONS.iter().map(|(kind, sections)| {
            format!(
                "{{kind = {} sections = {}}}",
                canonical_string(kind),
                strings(sections)
            )
        }));
    let tag_sets = list(keyword::TAG_SETS.iter().map(|(section, tags)| {
        format!(
            "{{section = {} tags = {}}}",
            canonical_string(section),
            list(tags.iter().map(|tag| (*tag).to_owned()))
        )
    }));
    written(
        &grammar_schema(),
        &format!(
            "{{format = {GRAMMAR_FORMAT} reservedWords = {} constructs = {constructs} \
             sections = {} admissibleSections = {admissible} tagSets = {tag_sets} \
             typeHeads = {} expressionWords = {}}}",
            strings(RESERVED_WORDS),
            strings(keyword::SECTIONS),
            strings(keyword::TYPE_HEADS),
            strings(keyword::EXPRESSION_WORDS),
        ),
    )
}

/// The registry: one record per code, in registry order, each as the
/// registry holds it.
///
/// # Errors
///
/// The text the registry gives is not a `@referenceDiagnostics.v2` document.
pub fn diagnostics() -> Result<String, Defect> {
    let entries = list(DiagnosticCode::ALL.iter().map(|code| {
        let entry = RegistryEntry::of(*code);
        format!(
            "{{code = {} level = {} domain = {} summary = {} fixCapability = {}}}",
            entry.code,
            entry.level,
            canonical_string(entry.domain),
            canonical_string(entry.summary),
            entry.fix_capability
        )
    }));
    written(
        &diagnostics_schema(),
        &format!("{{format = {DIAGNOSTICS_FORMAT} diagnostics = {entries}}}"),
    )
}

/// The command inventory: one record per line of the command surface, in its
/// order, each the `CommandCapability` `help` answers.
///
/// # Errors
///
/// The text the inventory gives is not a `@referenceCommands.v2` document.
pub fn commands() -> Result<String, Defect> {
    let entries = list(capabilities().iter().map(capability));
    written(
        &commands_schema(),
        &format!("{{format = {COMMANDS_FORMAT} commands = {entries}}}"),
    )
}

/// Every published schema: one JSON object from each schema identifier to
/// the schema as the toolchain embeds it, pretty-printed with one final LF.
///
/// # Errors
///
/// An embedded schema is not JSON.
pub fn schemas() -> Result<String, Defect> {
    let mut published = Map::new();
    for (id, text) in std::iter::once((COMMAND_RESULT_SCHEMA_ID, COMMAND_RESULT_SCHEMA))
        .chain(REFERENCED_SCHEMAS.iter().copied())
    {
        let schema: Value = serde_json::from_str(text).map_err(|error| {
            Defect(format!("the schema `{id}` is not JSON: {error}"))
        })?;
        published.insert(id.to_owned(), schema);
    }
    let mut text = serde_json::to_string_pretty(&Value::Object(published))
        .map_err(|error| Defect(error.to_string()))?;
    text.push('\n');
    Ok(text)
}

/// One `CommandCapability` as a VIBON record.
fn capability(capability: &CommandCapability) -> String {
    format!(
        "{{command = {} operations = {} profiles = {} supported = {} schemaIds = {}}}",
        canonical_string(&capability.command),
        strings(&capability.operations),
        strings(&capability.profiles),
        capability.supported,
        strings(&capability.schema_ids)
    )
}

/// A VIBON list of the texts `items`.
pub(super) fn list(items: impl IntoIterator<Item = String>) -> String {
    let mut out = String::from("[");
    for (index, item) in items.into_iter().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        out.push_str(&item);
    }
    out.push(']');
    out
}

/// A VIBON list of strings.
fn strings<S: AsRef<str>>(items: &[S]) -> String {
    list(items.iter().map(|item| canonical_string(item.as_ref())))
}

/// The document `text` decoded under `schema`, written as its canonical
/// bytes, and laid out by the formatter's rules.
pub(super) fn written(schema: &Schema, text: &str) -> Result<String, Defect> {
    let (document, faults) = decode(schema, None, text.as_bytes()).into_parts();
    let Some(document) = document else {
        let fault = faults.first().map_or_else(String::new, |fault| {
            format!("{} {}", fault.code().as_atom(), fault.message())
        });
        return Err(Defect(format!(
            "a reference document is not a `{}` document: {fault}",
            schema.format()
        )));
    };
    let canonical = document.canonical_bytes();
    let parsed = parse_data(None, canonical.as_bytes());
    if !parsed.diagnostics().is_empty() {
        return Err(Defect(format!(
            "the canonical bytes of a `{}` document do not read back",
            schema.format()
        )));
    }
    format_document(&parsed).ok_or_else(|| {
        Defect(format!("a `{}` document has no layout", schema.format()))
    })
}
