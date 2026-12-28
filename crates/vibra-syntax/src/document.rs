//! Documents: the grammar chosen by extension, and the two parsers.
//!
//! `docs/spec/04-programs-and-packages.md`, "VIBON data documents": the file
//! extension selects the grammar before parsing, and contents are never used
//! to guess. A document presented to the wrong loader is
//! `@data.invalidExtension` before its contents are read.

use std::path::Path;

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};

use crate::cst::{CstNode, match_brackets};
use crate::data::{DataNode, DataShaper, report_atoms};
use crate::lexer::{check_encoding, lex};
use crate::source::SourceOptions;

/// The grammar of a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DocumentMode {
    /// A `.vib` source document.
    Source,
    /// A `.vibon` data document.
    Data,
}

impl DocumentMode {
    /// The mode of a path by its exact extension: `vib` or `vibon`, case
    /// included. Any other path has no mode.
    #[must_use]
    pub fn from_path(path: impl AsRef<Path>) -> Option<Self> {
        match path.as_ref().extension()?.to_str()? {
            "vib" => Some(Self::Source),
            "vibon" => Some(Self::Data),
            _ => None,
        }
    }

    /// The extension of this mode, without the dot.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Source => "vib",
            Self::Data => "vibon",
        }
    }
}

/// One parsed document: its text, its lossless tree, and its diagnostics.
///
/// A document that is not valid UTF-8 has no text and no tree, and a document
/// refused by its extension was never read.
#[derive(Debug)]
pub struct Document {
    mode: DocumentMode,
    source_id: Option<String>,
    text: Option<String>,
    root: Option<std::sync::Arc<CstNode>>,
    diagnostics: Vec<Diagnostic>,
    value: Option<DataNode>,
}

impl Document {
    /// The grammar the document was parsed with.
    #[must_use]
    pub const fn mode(&self) -> DocumentMode {
        self.mode
    }

    /// The source identity the diagnostics carry, when one was given.
    #[must_use]
    pub fn source_id(&self) -> Option<&str> {
        self.source_id.as_deref()
    }

    /// The text, when the bytes were read and are valid UTF-8.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// The document node of the lossless tree, when the document has text.
    #[must_use]
    pub fn root(&self) -> Option<&CstNode> {
        self.root.as_deref()
    }

    /// The diagnostics, sorted by primary start and end and then registry
    /// order.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Whether any diagnostic is an error.
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(Diagnostic::is_error)
    }

    /// The decoded value of a data document with no diagnostic.
    #[must_use]
    pub const fn value(&self) -> Option<&DataNode> {
        self.value.as_ref()
    }

    /// A document whose tree an edit composed rather than the reader read
    /// (`crate::slot::compose`): `text` is the texts of the tree's leaves in
    /// order, and it has no diagnostic, since nothing was read.
    pub(crate) fn composed(
        mode: DocumentMode,
        source_id: Option<&str>,
        text: String,
        root: CstNode,
    ) -> Self {
        Self::finish(mode, source_id, Some(text), Some(root), Vec::new(), None)
    }

    fn finish(
        mode: DocumentMode,
        source_id: Option<&str>,
        text: Option<String>,
        root: Option<CstNode>,
        mut diagnostics: Vec<Diagnostic>,
        value: Option<DataNode>,
    ) -> Self {
        diagnostics.sort_by_key(|diagnostic| {
            (
                diagnostic.primary_span().start(),
                diagnostic.primary_span().end(),
                diagnostic.code(),
            )
        });
        if let Some(source_id) = source_id {
            diagnostics = diagnostics
                .into_iter()
                .map(|diagnostic| diagnostic.with_source_id(source_id))
                .collect();
        }
        let value = if diagnostics.is_empty() { value } else { None };
        Self {
            mode,
            source_id: source_id.map(str::to_owned),
            text,
            root: root.map(std::sync::Arc::new),
            diagnostics,
            value,
        }
    }
}

/// Parses a `.vibon` document.
///
/// Reports the encoding, literal, name, and separator faults, unmatched
/// delimiters, forms outside the data grammar, repeated record fields, and
/// repeated dict keys.
#[must_use]
pub fn parse_data(source_id: Option<&str>, bytes: &[u8]) -> Document {
    parse_data_with(source_id, bytes, true)
}

/// Parses a `.vibon` document for a schema reader: as [`parse_data`], except
/// that repeated dict keys are not reported, because a schema compares keys
/// as typed values after it has typed them.
pub(crate) fn parse_data_for_schema(source_id: Option<&str>, bytes: &[u8]) -> Document {
    parse_data_with(source_id, bytes, false)
}

fn parse_data_with(
    source_id: Option<&str>,
    bytes: &[u8],
    check_keys: bool,
) -> Document {
    let (text, mut diagnostics) = check_encoding(bytes);
    let Some(text) = text else {
        return Document::finish(
            DocumentMode::Data,
            source_id,
            None,
            None,
            diagnostics,
            None,
        );
    };
    let lexed = lex(text);
    diagnostics.extend(lexed.diagnostics);
    report_atoms(text, &lexed.tokens, &mut diagnostics);
    let mut shaper = if check_keys {
        DataShaper::new(text)
    } else {
        DataShaper::without_key_check(text)
    };
    let items =
        match_brackets(&lexed.tokens, text.len(), &mut shaper, &mut diagnostics);
    let (root, value) = shaper.shape_document(items);
    diagnostics.extend(shaper.into_diagnostics());
    Document::finish(
        DocumentMode::Data,
        source_id,
        Some(text.to_owned()),
        Some(root),
        diagnostics,
        value,
    )
}

/// Parses a `.vib` document that is not a standard-library module.
///
/// Reports the encoding, literal, name, and separator faults, unmatched
/// delimiters and closers, top-level tokens that open no form, a late `use`,
/// malformed imports, repeated sections, `as` outside a `use`, and the
/// faults of the grammar of every form.
#[must_use]
pub fn parse_source(source_id: Option<&str>, bytes: &[u8]) -> Document {
    parse_source_with(source_id, bytes, SourceOptions::default())
}

/// Parses a `.vib` document with the reader `options`: whether it is an
/// embedded standard-library module, where `role`, `Intrinsic`, external
/// declarations, and `native` are admitted.
#[must_use]
pub fn parse_source_with(
    source_id: Option<&str>,
    bytes: &[u8],
    options: SourceOptions,
) -> Document {
    let Some(id) = source_id else {
        return parse_uncached(source_id, bytes, options);
    };
    let cached = TREES.with_borrow_mut(|slot| {
        let tree = slot.as_mut()?.trees.get_mut(id)?;
        if tree.standard_library != options.standard_library {
            return None;
        }
        if tree.text.as_bytes() != bytes {
            tree.text = relex_body_number(tree, bytes)?.to_owned();
        }
        Some(Document {
            mode: DocumentMode::Source,
            source_id: Some(id.to_owned()),
            text: Some(tree.text.clone()),
            root: Some(tree.root.clone()),
            diagnostics: Vec::new(),
            value: None,
        })
    });
    if let Some(document) = cached {
        return document;
    }
    let doc = parse_uncached(source_id, bytes, options);
    if let (Some(text), Some(root)) = (&doc.text, &doc.root)
        && doc.diagnostics.is_empty()
    {
        TREES.with_borrow_mut(|slot| {
            let Some(cache) = slot else {
                return;
            };
            // A session may replace the same module thousands of times.
            // Charge only the source bytes that remain after this replacement.
            let previous = cache.trees.get(id);
            let available =
                cache.remaining + previous.map_or(0, |tree| tree.text.len());
            if (previous.is_some() || cache.trees.len() < 512)
                && bytes.len() <= available
            {
                cache.remaining = available - bytes.len();
                cache.trees.insert(
                    id.to_owned(),
                    Parsed {
                        text: text.clone(),
                        standard_library: options.standard_library,
                        root: root.clone(),
                    },
                );
            }
        });
    }
    doc
}

// The CST contains kinds and byte spans. Shared root identity across edits
// certifies that only body literal spellings changed (see module_difference).
// Restrict replacements to digits within one token. This preserves UTF-8,
// separators and both neighboring tokens. Relex to catch invalid spellings.
fn relex_body_number<'a>(tree: &Parsed, bytes: &'a [u8]) -> Option<&'a str> {
    use crate::{SyntaxKind, TokenKind};
    let old = tree.text.as_bytes();
    if old.len() != bytes.len() {
        return None;
    }
    let at = old.iter().zip(bytes).position(|(a, b)| a != b)?;
    let mut node = tree.root.as_ref();
    let mut body = false;
    while !node.children().is_empty() {
        body |= node.kind() == SyntaxKind::Body;
        let children = node.children();
        node = children.get(children.partition_point(|n| n.span().end() <= at))?;
        if node.span().start() > at {
            return None;
        }
    }
    let kind = match node.kind() {
        SyntaxKind::Integer => TokenKind::Integer,
        SyntaxKind::Float => TokenKind::Float,
        _ => return None,
    };
    let end = node.span().end();
    if !body
        || old.get(end..)? != bytes.get(end..)?
        || old
            .get(at..end)?
            .iter()
            .zip(bytes.get(at..end)?)
            .any(|(a, b)| a != b && !(a.is_ascii_digit() && b.is_ascii_digit()))
    {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let tokens = lex(node.span().text(text)?);
    (tokens.diagnostics.is_empty()
        && matches!(tokens.tokens.as_slice(), [token] if token.kind == kind))
    .then_some(text)
}

struct Parsed {
    text: String,
    standard_library: bool,
    root: std::sync::Arc<CstNode>,
}
struct Trees {
    remaining: usize,
    trees: std::collections::BTreeMap<String, Parsed>,
}
thread_local! {
    static TREES: std::cell::RefCell<Option<Trees>> = const { std::cell::RefCell::new(None) };
}

/// Share successful trees within this command or session. The budget counts
/// source bytes, not heap bytes. Restore any surrounding scope even on unwind.
pub fn with_source_cache<T>(run: impl FnOnce() -> T) -> T {
    struct Restore(Option<Trees>);
    impl Drop for Restore {
        fn drop(&mut self) {
            TREES.set(self.0.take());
        }
    }
    let _guard = Restore(TREES.replace(Some(Trees {
        remaining: 4 * 1024 * 1024,
        trees: std::collections::BTreeMap::new(),
    })));
    run()
}

fn parse_uncached(
    source_id: Option<&str>,
    bytes: &[u8],
    options: SourceOptions,
) -> Document {
    let (text, mut diagnostics) = check_encoding(bytes);
    let Some(text) = text else {
        return Document::finish(
            DocumentMode::Source,
            source_id,
            None,
            None,
            diagnostics,
            None,
        );
    };
    let lexed = lex(text);
    diagnostics.extend(lexed.diagnostics);
    report_atoms(text, &lexed.tokens, &mut diagnostics);
    let root = crate::source::parse(text, &lexed.tokens, options, &mut diagnostics);
    Document::finish(
        DocumentMode::Source,
        source_id,
        Some(text.to_owned()),
        Some(root),
        diagnostics,
        None,
    )
}

/// Parses `bytes` with the parser of `mode`.
#[must_use]
pub fn parse(mode: DocumentMode, source_id: Option<&str>, bytes: &[u8]) -> Document {
    match mode {
        DocumentMode::Source => parse_source(source_id, bytes),
        DocumentMode::Data => parse_data(source_id, bytes),
    }
}

/// Loads the document `source_id` with the loader of `expected`.
///
/// When the extension of `source_id` does not select `expected`, the document
/// is refused with `@data.invalidExtension`, which has no location, and
/// `read` is never called. Otherwise `read` supplies the bytes.
pub fn load<E>(
    source_id: &str,
    expected: DocumentMode,
    read: impl FnOnce() -> Result<Vec<u8>, E>,
) -> Result<Document, E> {
    if DocumentMode::from_path(source_id) != Some(expected) {
        let diagnostic = Diagnostic::new(
            DiagnosticCode::DataInvalidExtension,
            ByteSpan::empty_at(0),
            format!(
                "a document read by this loader has the extension `.{}`",
                expected.extension()
            ),
        );
        return Ok(Document::finish(
            expected,
            Some(source_id),
            None,
            None,
            vec![diagnostic],
            None,
        ));
    }
    let bytes = read()?;
    Ok(parse(expected, Some(source_id), &bytes))
}

#[cfg(test)]
mod cache_tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn replacing_one_document_charges_only_its_retained_bytes() {
        with_source_cache(|| {
            let a = b"type Box of I32 endtype";
            let b = b"type Box of U32 endtype";
            let capacity = a.len();
            TREES.with_borrow_mut(|slot| slot.as_mut().unwrap().remaining = capacity);
            let first = parse_source(Some("a"), a);
            let edited = parse_source(Some("a"), b);
            let repeated = parse_source(Some("a"), b);
            assert!(!std::ptr::eq(first.root().unwrap(), edited.root().unwrap()));
            assert!(std::ptr::eq(
                edited.root().unwrap(),
                repeated.root().unwrap()
            ));
            let _other = parse_source(Some("b"), a);
            TREES.with_borrow(|slot| {
                let cache = slot.as_ref().unwrap();
                assert_eq!(cache.remaining, 0);
                assert_eq!(cache.trees.len(), 1);
            });
        });
    }

    #[test]
    fn reuse_requires_same_mode_identity_and_bytes() {
        let parse = |id, bytes| parse_source(Some(id), bytes);
        let source = b"type Box of I32 endtype";
        let first = with_source_cache(|| {
            let first = parse("a", source);
            let same = |doc: &Document| {
                std::ptr::eq(first.root().unwrap(), doc.root().unwrap())
            };
            assert!(same(&parse("a", source)));
            assert!(!same(&parse("b", source)));
            assert!(!same(&parse_source_with(
                Some("a"),
                source,
                SourceOptions {
                    standard_library: true
                }
            )));
            assert!(!same(&parse("a", b"type Box of U32 endtype")));
            assert!(!parse("a", b"type").diagnostics().is_empty());
            first
        });
        assert!(!std::ptr::eq(
            first.root().unwrap(),
            parse("a", source).root().unwrap()
        ));
    }
}

#[cfg(test)]
mod edit_tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn relex_preserves_the_full_parse_and_old_snapshot() {
        let original = "fn leaf returns r: U64 do return 511u64 endfn\n";
        for (from, to, shared) in [
            ("511", "510", true),
            ("511", "123", true),
            ("511", "1", false),
            ("u64", "u65", false),
            ("leaf", "left", false),
            ("511", "abc", false),
            ("511", "5 1", false),
        ] {
            with_source_cache(|| {
                let before = parse_source(Some("leaf"), original.as_bytes());
                assert!(
                    before.diagnostics().is_empty(),
                    "{:?}",
                    before.diagnostics()
                );
                let text = original.replace(from, to);
                let next = parse_source(Some("leaf"), text.as_bytes());
                let full = parse_uncached(
                    Some("leaf"),
                    text.as_bytes(),
                    SourceOptions::default(),
                );
                assert_eq!(next.root(), full.root());
                assert_eq!(next.diagnostics(), full.diagnostics());
                assert_eq!(before.text(), Some(original));
                assert_eq!(next.text(), Some(text.as_str()));
                assert_eq!(
                    std::ptr::eq(before.root().unwrap(), next.root().unwrap()),
                    shared,
                    "{text}"
                );
            });
        }
    }
}
