//! The `reference` payload.
//!
//! `docs/spec/05-tooling.md`, "Command payloads": `kind`, a string; `format`,
//! one of `@vibon`, `@json`, `@markdown`; `text`, a string. The document is
//! `text` alone, so the human format prints it and nothing else
//! (`docs/roadmap/v0.0.2/m3/spec-questions.md`, Q38).
//!
//! A `@vibon` document is a compiler-owned format, a closed record whose
//! first field is `format`: `grammar` is `@referenceGrammar.v2`,
//! `diagnostics` is `@referenceDiagnostics.v2` with its list under
//! `diagnostics`, `commands` is `@referenceCommands.v2` with its list under
//! `commands`, and `examples` is `@referenceExamples.v2` with its list under
//! `examples`. `schemas` (JSON) and `card` (Markdown) carry no format field.

use serde::Serialize;

/// The format of a reference document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ReferenceFormat {
    /// Canonical VIBON laid out by the formatter's rules.
    #[serde(rename = "@vibon")]
    Vibon,
    /// One JSON object.
    #[serde(rename = "@json")]
    Json,
    /// Markdown.
    #[serde(rename = "@markdown")]
    Markdown,
}

impl ReferenceFormat {
    /// The exact atom spelling.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Vibon => "@vibon",
            Self::Json => "@json",
            Self::Markdown => "@markdown",
        }
    }
}

/// The `reference` payload: one reference document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReferencePayload {
    /// The kind of the document, the operand of the command line.
    pub kind: String,
    /// The format of `text`.
    pub format: ReferenceFormat,
    /// The document.
    pub text: String,
}

impl ReferencePayload {
    /// The exhausted form (Q28): the kind and the format kept, and the text
    /// empty, since the specification gives `text` the type string and no
    /// `null`.
    #[must_use]
    pub fn exhausted(&self) -> Self {
        Self {
            kind: self.kind.clone(),
            format: self.format,
            text: String::new(),
        }
    }
}
