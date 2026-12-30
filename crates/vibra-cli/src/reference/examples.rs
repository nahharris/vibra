//! The checked examples of `vibra reference examples` (Q38).
//!
//! Each example is one module of Vibra source, embedded in the toolchain
//! from `crates/vibra-cli/reference/examples/`, with its registered verdict
//! and codes in that directory's `examples.tsv` (`path`, `verdict`, `codes`).
//! An example is checked as the one module of a one-module library workspace
//! with the embedded standard library (`docs/spec/05-tooling.md`, "One
//! source alone"); its verdict is one of the four of
//! `docs/spec/07-diagnostics-and-conformance.md` ("The observed verdict of a
//! check"), and its codes are those of every diagnostic the check reports, in
//! order. A host test runs every example through the engine and fails when
//! either differs from what the table registers.
//!
//! The document is a `@referenceExamples.v2` record whose `examples` list
//! holds one `{path, verdict, codes, source}` per row of the table, in table
//! order, decoded under its closed schema ([`examples_schema`]) as the other
//! VIBON reference documents are ([`super::data`]).

use std::fmt;

use vibra_workspace::{FieldSchema, RecordSchema, Schema, Slot, canonical_string};

use super::data::{self, Defect};

/// The format atom of the `examples` document.
pub const EXAMPLES_FORMAT: &str = "@referenceExamples.v2";

/// The registered verdict and codes of every example: one header line
/// `path`, `verdict`, `codes`, then one row per example, its codes separated
/// by one space. A row with no codes ends after its verdict, so that no line
/// ends in white space.
pub const TABLE: &str = include_str!("../../reference/examples/examples.tsv");

/// The source of every example, by its path in the table.
pub const SOURCES: &[(&str, &str)] = &[
    (
        "inventory.vib",
        include_str!("../../reference/examples/inventory.vib"),
    ),
    (
        "bindings.vib",
        include_str!("../../reference/examples/bindings.vib"),
    ),
    (
        "branches.vib",
        include_str!("../../reference/examples/branches.vib"),
    ),
    (
        "patterns.vib",
        include_str!("../../reference/examples/patterns.vib"),
    ),
    (
        "imports.vib",
        include_str!("../../reference/examples/imports.vib"),
    ),
    (
        "awaits.vib",
        include_str!("../../reference/examples/awaits.vib"),
    ),
    (
        "recordAsTuple.vib",
        include_str!("../../reference/examples/recordAsTuple.vib"),
    ),
    (
        "importMissing.vib",
        include_str!("../../reference/examples/importMissing.vib"),
    ),
    (
        "moduleLine.vib",
        include_str!("../../reference/examples/moduleLine.vib"),
    ),
];

/// The header line of [`TABLE`].
const HEADER: &str = "path\tverdict\tcodes";

/// The verdict of a check (`docs/spec/07-diagnostics-and-conformance.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The check reports no error.
    Accepted,
    /// The check reports an error that is none of the others.
    Refuted,
    /// An error is `@contract.unproved` or `@tool.limitExceeded`.
    Unknown,
    /// Every error is `@tool.unavailable`.
    Unsupported,
}

impl Verdict {
    /// Every verdict, in the order of the chapter.
    pub const ALL: [Self; 4] = [
        Self::Accepted,
        Self::Refuted,
        Self::Unknown,
        Self::Unsupported,
    ];

    /// The verdict's word, as the table and the chapter write it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Refuted => "refuted",
            Self::Unknown => "unknown",
            Self::Unsupported => "unsupported",
        }
    }

    /// The verdict's atom in the document.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Accepted => "@accepted",
            Self::Refuted => "@refuted",
            Self::Unknown => "@unknown",
            Self::Unsupported => "@unsupported",
        }
    }

    /// The verdict the word `word` names, or `None` for any other text.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|verdict| verdict.as_str() == word)
    }
}

impl fmt::Display for Verdict {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// One example with what the table registers for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Example<'text> {
    /// The path of the example under the examples directory.
    pub path: &'text str,
    /// The registered verdict.
    pub verdict: Verdict,
    /// The registered codes, in the order the check reports them.
    pub codes: Vec<&'text str>,
    /// The example's source.
    pub source: &'text str,
}

/// The examples [`TABLE`] registers, each with its source from [`SOURCES`].
///
/// # Errors
///
/// A defect of the toolchain's data: see [`read`].
pub fn registered() -> Result<Vec<Example<'static>>, Defect> {
    read(TABLE, SOURCES)
}

/// The examples `table` registers, each with its source from `sources`, in
/// table order.
///
/// # Errors
///
/// The header is not `path`, `verdict`, `codes`; a row has neither two
/// fields nor three with non-empty codes, a word that is no verdict, a code that is no atom, codes with an
/// `accepted` verdict, or no codes with any other; a path is registered
/// twice or has no source; or a source is registered by no row.
pub fn read<'text>(
    table: &'text str,
    sources: &[(&'text str, &'text str)],
) -> Result<Vec<Example<'text>>, Defect> {
    let mut lines = table.lines();
    if lines.next() != Some(HEADER) {
        return Err(defect("the examples table does not begin with its header"));
    }
    let mut examples: Vec<Example<'text>> = Vec::new();
    for line in lines {
        let fields = line.split('\t').collect::<Vec<_>>();
        let (path, verdict, codes) = match fields.as_slice() {
            [path, verdict] => (*path, *verdict, ""),
            [path, verdict, codes] if !codes.is_empty() => (*path, *verdict, *codes),
            _ => {
                return Err(defect(format!(
                    "the examples row `{line}` is not a path, a verdict, and its codes"
                )));
            }
        };
        let verdict = Verdict::parse(verdict).ok_or_else(|| {
            defect(format!(
                "`{path}` registers `{verdict}`, which is no verdict"
            ))
        })?;
        let codes = codes
            .split(' ')
            .filter(|code| !code.is_empty())
            .collect::<Vec<_>>();
        if let Some(code) = codes.iter().find(|code| !code.starts_with('@')) {
            return Err(defect(format!(
                "`{path}` registers `{code}`, which is no code"
            )));
        }
        if (verdict == Verdict::Accepted) != codes.is_empty() {
            return Err(defect(format!(
                "`{path}` registers `{verdict}` with {} codes",
                codes.len()
            )));
        }
        if examples.iter().any(|example| example.path == path) {
            return Err(defect(format!("`{path}` is registered twice")));
        }
        let source = sources
            .iter()
            .find(|(source_path, _)| *source_path == path)
            .map(|(_, source)| *source)
            .ok_or_else(|| defect(format!("`{path}` has no embedded source")))?;
        examples.push(Example {
            path,
            verdict,
            codes,
            source,
        });
    }
    if let Some((path, _)) = sources
        .iter()
        .find(|(path, _)| !examples.iter().any(|example| example.path == *path))
    {
        return Err(defect(format!(
            "the source `{path}` has no registered verdict"
        )));
    }
    Ok(examples)
}

/// The `@referenceExamples.v2` schema: `format`, then `examples`, a list of
/// `{path, verdict, codes, source}`.
#[must_use]
pub fn examples_schema() -> Schema {
    Schema::new(
        EXAMPLES_FORMAT,
        vec![FieldSchema::required(
            "examples",
            Slot::list(Slot::Record(RecordSchema::new(vec![
                FieldSchema::required("path", Slot::Str(None)),
                FieldSchema::required(
                    "verdict",
                    Slot::AtomOf(Verdict::ALL.map(Verdict::as_atom).to_vec()),
                ),
                FieldSchema::required("codes", Slot::list(Slot::Atom(None))),
                FieldSchema::required("source", Slot::Str(None)),
            ]))),
        )],
    )
}

/// The `examples` document: every registered example with its verdict, its
/// codes, and its source.
///
/// # Errors
///
/// The table or the sources are defective ([`read`]), or the text they give
/// is not a `@referenceExamples.v2` document.
pub fn examples() -> Result<String, Defect> {
    let entries = data::list(registered()?.iter().map(|example| {
        format!(
            "{{path = {} verdict = {} codes = {} source = {}}}",
            canonical_string(example.path),
            example.verdict.as_atom(),
            data::list(example.codes.iter().map(|code| (*code).to_owned())),
            canonical_string(example.source)
        )
    }));
    data::written(
        &examples_schema(),
        &format!("{{format = {EXAMPLES_FORMAT} examples = {entries}}}"),
    )
}

/// A defect of the examples' data.
fn defect(message: impl Into<String>) -> Defect {
    Defect::new(message)
}
