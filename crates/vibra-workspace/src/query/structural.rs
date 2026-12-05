//! The structural record of a position, the `syntax` member.
//!
//! `docs/spec/05-tooling.md`, "Structural position and semantic envelope":
//! `sourcePositionQuery`, version 2, is `{schemaVersion, offset, sourceId,
//! span, mode, syntaxKind, category, status, permittedForms,
//! permittedLabels}`. The record is the reader's
//! ([`vibra_syntax::position::at`]) over the captured bytes of the document
//! the subject names; nothing here computes a fact of its own. It is a
//! structural fact: it does not imply the source checked, so a module with
//! a type error has an exact record. A subject that is no position has no
//! structural record, and its member is unavailable.

use vibra_diagnostics::{ByteSpan, LineIndex, Position};
use vibra_syntax::DocumentMode;
use vibra_syntax::position::{Category, Status, at};

use super::subject::Json;
use super::{Member, MemberStatus, MemberValue, QueryOptions, Resolved, ResolvedKind};
use crate::format_plan::WorkspaceCapture;
use crate::slot::{Subject, parse_subject, position_document};

/// The version of the structural record.
pub const SCHEMA_VERSION: u64 = 2;

/// One structural record, `sourcePositionQuery` version 2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// The byte offset of the subject.
    pub offset: usize,
    /// The workspace path of the document.
    pub source_id: String,
    /// The span of the selected node.
    pub span: ByteSpan,
    /// The display position of the span's start.
    pub start_position: Position,
    /// The display position of the span's end.
    pub end_position: Position,
    /// The grammar the document is read with.
    pub mode: DocumentMode,
    /// The `@tree.v2` kind atom of the node.
    pub syntax_kind: &'static str,
    /// The grammar category of the slot the node fills.
    pub category: Category,
    /// Whether the structure there is the one written.
    pub status: Status,
    /// The forms the place admits; `None` when unavailable.
    pub permitted_forms: Option<Vec<&'static str>>,
    /// The labels the place admits; `None` when the grammar gives none.
    pub permitted_labels: Option<Vec<&'static str>>,
}

impl Record {
    /// The record as a JSON value, its fields in the chapter's order; the
    /// span is a `SpanDocument`.
    #[must_use]
    pub fn json(&self) -> Json {
        let position = |position: Position| {
            Json::Object(vec![
                ("line".to_owned(), Json::count(position.line)),
                ("column".to_owned(), Json::count(position.column)),
            ])
        };
        let span = Json::Object(vec![
            ("sourceId".to_owned(), Json::string(&self.source_id)),
            ("start".to_owned(), Json::count(self.span.start())),
            ("end".to_owned(), Json::count(self.span.end())),
            ("startPosition".to_owned(), position(self.start_position)),
            ("endPosition".to_owned(), position(self.end_position)),
        ]);
        let mode = match self.mode {
            DocumentMode::Source => "source",
            DocumentMode::Data => "data",
        };
        Json::Object(vec![
            ("schemaVersion".to_owned(), Json::Integer(SCHEMA_VERSION)),
            ("offset".to_owned(), Json::count(self.offset)),
            ("sourceId".to_owned(), Json::string(&self.source_id)),
            ("span".to_owned(), span),
            ("mode".to_owned(), Json::string(mode)),
            ("syntaxKind".to_owned(), Json::string(self.syntax_kind)),
            ("category".to_owned(), Json::string(self.category.as_str())),
            ("status".to_owned(), Json::string(self.status.as_str())),
            (
                "permittedForms".to_owned(),
                Json::strings(self.permitted_forms.as_deref()),
            ),
            (
                "permittedLabels".to_owned(),
                Json::strings(self.permitted_labels.as_deref()),
            ),
        ])
    }
}

/// The structural record of a position subject; `None` for any other
/// subject, or for a position whose document no longer answers it.
#[must_use]
pub fn record(capture: &WorkspaceCapture, resolved: &Resolved) -> Option<Record> {
    if resolved.kind() != ResolvedKind::Position {
        return None;
    }
    let Ok(Subject::Position { path, offset }) = parse_subject(resolved.subject())
    else {
        return None;
    };
    let document = position_document(capture, path).ok()?;
    let text = document.text()?;
    let structural = at(&document, offset).ok()?;
    let index = LineIndex::new(text);
    let span = structural.span();
    Some(Record {
        offset,
        source_id: path.to_owned(),
        span,
        start_position: index.position(span.start()),
        end_position: index.position(span.end()),
        mode: structural.mode(),
        syntax_kind: structural.syntax_kind()?,
        category: structural.category(),
        status: structural.status(),
        permitted_forms: structural.permitted_forms().map(<[_]>::to_vec),
        permitted_labels: structural.permitted_labels().map(<[_]>::to_vec),
    })
}

/// The `syntax` member: the structural record, exact or recovered as the
/// structure is; unavailable for a subject that is no position.
#[must_use]
pub fn syntax(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = options;
    record(capture, resolved).map_or_else(Member::unavailable, |record| Member {
        status: match record.status {
            Status::Exact => MemberStatus::Exact,
            Status::Recovered => MemberStatus::Recovered,
        },
        value: Some(MemberValue::Syntax(record)),
    })
}
