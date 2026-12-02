//! `vibra reference KIND`.
//!
//! `docs/spec/05-tooling.md`, "Command surface" and "Command payloads", and
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q38 and Q55. Each reference
//! document is computed from the toolchain's own tables at the call
//! ([`data`]): the reader's grammar tables, the diagnostic registry, the
//! support inventory, and the published schemas. The command takes no
//! snapshot and reads no file of the workspace, so its `workspaceRevision` is
//! `null` whatever the directory holds. Nothing it prints is committed.
//!
//! A kind outside [`Kind::ALL`] is invalid input. `card` renders the syntax
//! card from its template and the grammar data ([`card`]); `examples` gives
//! the checked examples with their registered verdicts ([`examples`]).

pub mod card;
pub mod data;
pub mod examples;

use std::fmt;

use vibra_schema::{CommandOutcome, Payload, ReferenceFormat, ReferencePayload};

use crate::args::Invocation;
use crate::refusal;
use crate::render::Response;

/// Whether this tool supports the command: the inventory reads it.
pub const SUPPORTED: bool = true;

/// The kind of a reference document, the one operand of the command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The reader's grammar tables, as VIBON.
    Grammar,
    /// The diagnostic registry, as VIBON.
    Diagnostics,
    /// The command inventory of `help`, as VIBON.
    Commands,
    /// Every published JSON schema, as one JSON object.
    Schemas,
    /// The syntax card, as Markdown.
    Card,
    /// The checked examples, as VIBON.
    Examples,
}

impl Kind {
    /// Every kind, in the order of the `KIND` operand of the command surface.
    pub const ALL: [Self; 6] = [
        Self::Grammar,
        Self::Diagnostics,
        Self::Commands,
        Self::Schemas,
        Self::Card,
        Self::Examples,
    ];

    /// The operand that names the kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Grammar => "grammar",
            Self::Diagnostics => "diagnostics",
            Self::Commands => "commands",
            Self::Schemas => "schemas",
            Self::Card => "card",
            Self::Examples => "examples",
        }
    }

    /// The kind `operand` names, or `None` for any other text.
    #[must_use]
    pub fn parse(operand: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == operand)
    }

    /// The format of the kind's document (Q38).
    #[must_use]
    pub const fn format(self) -> ReferenceFormat {
        match self {
            Self::Schemas => ReferenceFormat::Json,
            Self::Card => ReferenceFormat::Markdown,
            Self::Grammar | Self::Diagnostics | Self::Commands | Self::Examples => {
                ReferenceFormat::Vibon
            }
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// The reference document of `kind`, computed from the toolchain's tables,
/// its card template, and its embedded examples at the call; no file is
/// read.
///
/// # Errors
///
/// A defect of the toolchain: a document its own reader or formatter does not
/// accept back, an embedded schema that is not JSON, or a card template or
/// examples table the toolchain cannot render.
pub fn reference(kind: Kind) -> Result<ReferencePayload, data::Defect> {
    let text = match kind {
        Kind::Grammar => data::grammar()?,
        Kind::Diagnostics => data::diagnostics()?,
        Kind::Commands => data::commands()?,
        Kind::Schemas => data::schemas()?,
        Kind::Card => card::card()?,
        Kind::Examples => examples::examples()?,
    };
    Ok(ReferencePayload {
        kind: kind.as_str().to_owned(),
        format: kind.format(),
        text,
    })
}

/// The response to a well-formed `reference` line.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    let Some(kind) = invocation
        .operands
        .first()
        .and_then(|operand| operand.to_str())
        .and_then(Kind::parse)
    else {
        return refusal(format, name, &KindExpected);
    };
    match reference(kind) {
        Ok(payload) => Response::new(
            format,
            name,
            CommandOutcome::Ok,
            Payload::Reference(Box::new(payload)),
        ),
        Err(defect) => {
            let mut response =
                Response::new(format, name, CommandOutcome::Trap, Payload::Empty {});
            response.notice = Some(format!("internal error: {defect}"));
            response
        }
    }
}

/// The reason a `KIND` operand is refused.
struct KindExpected;

impl fmt::Display for KindExpected {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("`KIND` is one of")?;
        for (index, kind) in Kind::ALL.into_iter().enumerate() {
            let separator = if index == 0 { " " } else { ", " };
            write!(formatter, "{separator}`{kind}`")?;
        }
        Ok(())
    }
}
