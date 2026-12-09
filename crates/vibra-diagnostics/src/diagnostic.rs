//! The structured diagnostic record.
//!
//! `docs/spec/07-diagnostics-and-conformance.md` fixes the contents: schema
//! version, code, level, message, primary source span, related spans, notes,
//! and zero or more fixes.
//!
//! Two of those are not stored here.
//!
//! The **level** is derived from the code rather than stored, because the
//! chapter requires every emitted diagnostic to carry the level its code is
//! registered with. Deriving it makes that true by construction; storing it
//! would create a second place for the two to disagree.
//!
//! The **schema version** belongs to the wire format and is applied by
//! `vibra-schema` when a diagnostic is serialized. It describes the JSON
//! contract, not the language fact, and storing a constant on every in-memory
//! record would put a tooling concern inside the language crates — which the
//! roadmap's dependency direction forbids.
//!
//! # Documents
//!
//! A span may carry the case-relative source identity that owns it. The
//! identity is optional for the syntax-only APIs, which diagnose one document
//! at a time, but conformance and workspace adapters attach it
//! before comparing observations from more than one document. Keeping the
//! identity beside the byte span prevents equal offsets in different files
//! from being flattened into one location.

use crate::{ByteSpan, DiagnosticCode, Level};

/// An additional span that helps explain a diagnostic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelatedSpan {
    /// The source identity that owns the span, when known.
    pub source_id: Option<String>,
    /// Where the related construct is.
    pub span: ByteSpan,
    /// What that construct contributes to the diagnostic.
    pub message: String,
}

impl RelatedSpan {
    /// A related span with its explanation.
    #[must_use]
    pub fn new(span: ByteSpan, message: impl Into<String>) -> Self {
        Self {
            source_id: None,
            span,
            message: message.into(),
        }
    }
}

/// The revision of a document a fix was computed against.
///
/// Opaque to this crate. The workspace produces it, and the edit engine
/// rejects a fix whose expected revision no longer matches, which is what
/// makes an apply fail rather than write against a stale document.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DocumentRevision(String);

impl DocumentRevision {
    /// A revision identifier.
    #[must_use]
    pub fn new(identifier: impl Into<String>) -> Self {
        Self(identifier.into())
    }

    /// The identifier as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A fix offered for a diagnostic.
///
/// The fix describes itself and the document state it was computed against; it
/// does not carry edits. Producing edits is the edit engine's job, and a fix
/// that carried them would be a second, unversioned edit format alongside the
/// transactional plans the tooling chapter defines.
///
/// A fix is only offered for a code whose registered capability is
/// [`FixCapability::Safe`](crate::FixCapability::Safe).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fix {
    description: String,
    is_safe: bool,
    expected_revision: DocumentRevision,
}

impl Fix {
    /// A fix that is safe to apply without review.
    #[must_use]
    pub fn safe(
        description: impl Into<String>,
        expected_revision: DocumentRevision,
    ) -> Self {
        Self {
            description: description.into(),
            is_safe: true,
            expected_revision,
        }
    }

    /// A fix that changes meaning or needs review before it is applied.
    ///
    /// No command applies one. It exists so a fix can be described without an
    /// edit plan treating it as applicable.
    #[must_use]
    pub fn unsafe_to_apply(
        description: impl Into<String>,
        expected_revision: DocumentRevision,
    ) -> Self {
        Self {
            description: description.into(),
            is_safe: false,
            expected_revision,
        }
    }

    /// What the fix does.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Whether the fix may be applied without review.
    #[must_use]
    pub const fn is_safe(&self) -> bool {
        self.is_safe
    }

    /// The document revision the fix was computed against.
    #[must_use]
    pub const fn expected_revision(&self) -> &DocumentRevision {
        &self.expected_revision
    }
}

/// One structured diagnostic.
///
/// Built with [`Diagnostic::new`] and refined with the `with_` methods, so the
/// code, primary span, and message — the three fields every diagnostic has —
/// cannot be omitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    code: DiagnosticCode,
    message: String,
    source_id: Option<String>,
    primary_span: ByteSpan,
    related: Vec<RelatedSpan>,
    notes: Vec<String>,
    fixes: Vec<Fix>,
    /// Whether the producer withheld the fix the code registers.
    fix_withheld: bool,
}

impl Diagnostic {
    /// A diagnostic for `code` at `primary_span`.
    ///
    /// The message helps a person. Tests assert codes, levels, spans, and
    /// related identities rather than its wording.
    #[must_use]
    pub fn new(
        code: DiagnosticCode,
        primary_span: ByteSpan,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            message: message.into(),
            source_id: None,
            primary_span,
            related: Vec::new(),
            notes: Vec::new(),
            fixes: Vec::new(),
            fix_withheld: false,
        }
    }

    /// The same diagnostic under another code.
    ///
    /// A checker may learn only after emitting a diagnostic which of two
    /// registered conditions it describes, such as a type disagreement that
    /// turns out to be an operand binding to a parameter.
    #[must_use]
    pub fn with_code(mut self, code: DiagnosticCode) -> Self {
        self.code = code;
        self
    }

    /// Attaches the source identity that owns this diagnostic.
    ///
    /// Related spans created before this call inherit the same identity when
    /// they do not already have one. A later workspace phase can attach a
    /// different identity to an individual related span if it crosses a
    /// document boundary.
    #[must_use]
    pub fn with_source_id(mut self, source_id: impl Into<String>) -> Self {
        let source_id = source_id.into();
        self.source_id = Some(source_id.clone());
        for related in &mut self.related {
            if related.source_id.is_none() {
                related.source_id = Some(source_id.clone());
            }
        }
        self
    }

    /// Adds a related span.
    #[must_use]
    pub fn with_related(mut self, span: ByteSpan, message: impl Into<String>) -> Self {
        let mut related = RelatedSpan::new(span, message);
        related.source_id = self.source_id.clone();
        self.related.push(related);
        self
    }

    /// Adds a related span owned by an explicitly named source document.
    #[must_use]
    pub fn with_related_source(
        mut self,
        source_id: impl Into<String>,
        span: ByteSpan,
        message: impl Into<String>,
    ) -> Self {
        self.related.push(RelatedSpan {
            source_id: Some(source_id.into()),
            span,
            message: message.into(),
        });
        self
    }

    /// Adds a note.
    #[must_use]
    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    /// Adds a fix.
    #[must_use]
    pub fn with_fix(mut self, fix: Fix) -> Self {
        self.fixes.push(fix);
        self
    }

    /// This diagnostic offering the one fix its code registers
    /// ([`DiagnosticCode::fix_description`]), computed against the document
    /// at `revision`: a [`Fix::safe`] for a code of capability
    /// [`FixCapability::Safe`](crate::FixCapability::Safe), and the
    /// diagnostic unchanged for every other code, so a `fixes` entry appears
    /// only for a `@safe` code. A diagnostic that already offers a fix is
    /// unchanged, and so is one whose producer withheld it
    /// ([`Self::without_fix`]).
    #[must_use]
    pub fn with_registered_fix(self, revision: DocumentRevision) -> Self {
        match self.code.fix_description() {
            Some(description) if self.fixes.is_empty() && !self.fix_withheld => {
                self.with_fix(Fix::safe(description, revision))
            }
            _ => self,
        }
    }

    /// This diagnostic offering no fix, whatever its code registers: its
    /// producer found that the text the fix would write is not determined
    /// where it stands, or binds a name the module already binds
    /// (`docs/spec/07-diagnostics-and-conformance.md`, "Diagnostics are a
    /// language surface"). [`Self::with_registered_fix`] leaves it unchanged.
    #[must_use]
    pub fn without_fix(mut self) -> Self {
        self.fixes.clear();
        self.fix_withheld = true;
        self
    }

    /// The diagnostic's code.
    #[must_use]
    pub const fn code(&self) -> DiagnosticCode {
        self.code
    }

    /// The level registered for this diagnostic's code.
    #[must_use]
    pub const fn level(&self) -> Level {
        self.code.level()
    }

    /// The source identity that owns the primary span, when known.
    #[must_use]
    pub fn source_id(&self) -> Option<&str> {
        self.source_id.as_deref()
    }

    /// The human-facing message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Where the diagnostic is reported.
    #[must_use]
    pub const fn primary_span(&self) -> ByteSpan {
        self.primary_span
    }

    /// Additional spans that explain the diagnostic.
    #[must_use]
    pub fn related(&self) -> &[RelatedSpan] {
        &self.related
    }

    /// Additional explanation carrying no span.
    #[must_use]
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Fixes offered for this diagnostic.
    #[must_use]
    pub fn fixes(&self) -> &[Fix] {
        &self.fixes
    }

    /// Whether this diagnostic rejects the construct it reports.
    #[must_use]
    pub fn is_error(&self) -> bool {
        self.level() == Level::Error
    }
}

/// Whether `diagnostics` hold an error and every error is
/// `@tool.unavailable`: the input uses something the toolchain does not
/// support yet, and nothing it does support is wrong.
#[must_use]
pub fn only_unavailable(diagnostics: &[Diagnostic]) -> bool {
    let mut errors = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.is_error());
    let unavailable =
        |diagnostic: &Diagnostic| diagnostic.code() == DiagnosticCode::ToolUnavailable;
    errors.next().is_some_and(unavailable) && errors.all(unavailable)
}

#[cfg(test)]
mod tests {
    use super::{Diagnostic, DocumentRevision, Fix};
    use crate::{ByteSpan, DiagnosticCode, FixCapability, Level};

    #[test]
    fn a_diagnostic_keeps_its_code_span_and_message() {
        let diagnostic = Diagnostic::new(
            DiagnosticCode::SyntaxUnmatchedDelimiter,
            ByteSpan::new(4, 5),
            "this list is never closed",
        );

        assert_eq!(diagnostic.code(), DiagnosticCode::SyntaxUnmatchedDelimiter);
        assert_eq!(diagnostic.primary_span(), ByteSpan::new(4, 5));
        assert_eq!(diagnostic.message(), "this list is never closed");
        assert!(diagnostic.related().is_empty());
        assert!(diagnostic.notes().is_empty());
        assert!(diagnostic.fixes().is_empty());
    }

    #[test]
    fn the_level_comes_from_the_registry_and_cannot_be_set() {
        // The chapter requires every emitted diagnostic to carry its code's
        // registered level. Deriving it is what makes that unconditional.
        let error = Diagnostic::new(
            DiagnosticCode::SyntaxInvalidForm,
            ByteSpan::empty_at(0),
            "the grammar does not admit this form",
        );
        assert_eq!(error.level(), Level::Error);
        assert!(error.is_error());

        let warning = Diagnostic::new(
            DiagnosticCode::StyleCasing,
            ByteSpan::empty_at(0),
            "the name departs from the casing convention",
        );
        assert_eq!(warning.level(), Level::Warning);
        assert!(!warning.is_error());
    }

    #[test]
    fn related_spans_and_notes_accumulate_in_order() {
        let diagnostic = Diagnostic::new(
            DiagnosticCode::NameMemberCollision,
            ByteSpan::new(10, 14),
            "two members share a name",
        )
        .with_related(ByteSpan::new(2, 6), "first declared here")
        .with_related(ByteSpan::new(20, 24), "and again here")
        .with_note("member names are flat within one owner");

        assert_eq!(diagnostic.related().len(), 2);
        assert_eq!(diagnostic.related()[0].span, ByteSpan::new(2, 6));
        assert_eq!(diagnostic.related()[0].message, "first declared here");
        assert_eq!(diagnostic.related()[1].span, ByteSpan::new(20, 24));
        assert_eq!(
            diagnostic.notes(),
            ["member names are flat within one owner"]
        );
    }

    #[test]
    fn a_safe_fix_records_its_expected_revision() {
        let revision = DocumentRevision::new("sha256:abc");
        let fix = Fix::safe("rename to the canonical casing", revision.clone());

        assert!(fix.is_safe());
        assert_eq!(fix.description(), "rename to the canonical casing");
        assert_eq!(fix.expected_revision(), &revision);
        assert_eq!(revision.as_str(), "sha256:abc");
    }

    #[test]
    fn a_fix_can_declare_itself_unsafe_to_apply() {
        let fix = Fix::unsafe_to_apply(
            "rewrite the call",
            DocumentRevision::new("sha256:def"),
        );
        assert!(!fix.is_safe());
    }

    #[test]
    fn two_codes_are_registered_as_fixable() {
        // The invariant the emitting code must respect: a diagnostic offers a
        // fix only where the registry says the compiler can produce one, and
        // two codes have fix capability `@safe`
        // (`docs/roadmap/v0.0.2/m3/spec-questions.md`, Q21).
        let fixable: Vec<DiagnosticCode> = DiagnosticCode::ALL
            .iter()
            .copied()
            .filter(|code| code.fix_capability() == FixCapability::Safe)
            .collect();

        assert_eq!(
            fixable,
            [
                DiagnosticCode::ModuleMissingRequiredImport,
                DiagnosticCode::EffectDuplicateRoot,
            ]
        );
    }

    #[test]
    fn a_registered_fix_is_offered_for_a_safe_code_alone() {
        let revision = DocumentRevision::new("sha256:abc");
        for code in DiagnosticCode::ALL {
            let diagnostic = Diagnostic::new(*code, ByteSpan::new(1, 2), "a fault")
                .with_registered_fix(revision.clone());
            match code.fix_capability() {
                FixCapability::Safe => {
                    assert_eq!(diagnostic.fixes().len(), 1, "for {code}");
                    let fix = &diagnostic.fixes()[0];
                    assert!(fix.is_safe(), "for {code}");
                    assert_eq!(fix.expected_revision(), &revision, "for {code}");
                    assert_eq!(Some(fix.description()), code.fix_description());
                    // Attaching it again offers no second fix.
                    let again =
                        diagnostic.clone().with_registered_fix(revision.clone());
                    assert_eq!(again.fixes().len(), 1, "for {code}");
                }
                FixCapability::None => {
                    assert!(diagnostic.fixes().is_empty(), "for {code}");
                }
            }
        }
    }

    #[test]
    fn diagnostics_compare_by_value() {
        let build = || {
            Diagnostic::new(
                DiagnosticCode::TypeNotApplicable,
                ByteSpan::new(1, 2),
                "not applicable",
            )
            .with_note("only closed categories are applicable")
        };
        assert_eq!(build(), build());
        assert_ne!(
            build(),
            Diagnostic::new(
                DiagnosticCode::TypeNotApplicable,
                ByteSpan::new(1, 3),
                "not applicable",
            )
        );
    }

    #[test]
    fn a_source_identity_is_carried_to_the_primary_and_related_spans() {
        let diagnostic = Diagnostic::new(
            DiagnosticCode::NameUnknownSymbol,
            ByteSpan::new(2, 3),
            "unknown symbol",
        )
        .with_related(ByteSpan::new(8, 9), "declaration")
        .with_source_id("src/one.vib");

        assert_eq!(diagnostic.source_id(), Some("src/one.vib"));
        assert_eq!(
            diagnostic.related()[0].source_id.as_deref(),
            Some("src/one.vib")
        );

        let cross_document = Diagnostic::new(
            DiagnosticCode::NameUnknownSymbol,
            ByteSpan::new(2, 3),
            "unknown symbol",
        )
        .with_source_id("src/one.vib")
        .with_related_source("src/two.vib", ByteSpan::new(8, 9), "declaration");
        assert_eq!(
            cross_document.related()[0].source_id.as_deref(),
            Some("src/two.vib")
        );
    }
}
