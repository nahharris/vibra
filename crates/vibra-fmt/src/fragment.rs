//! The canonical text of one node of a document and the ordinal of each of
//! its source tokens in it.
//!
//! `docs/spec/05-tooling.md`, "Snapshot, claim and witness identity": the
//! canonical source text of a node is the formatter's token sequence for
//! that node, with every comment dropped and the layout between tokens
//! replaced by the one rule of [`vibra_syntax::canonical::canonical_tokens`].
//! So the text promises exactly the equivalences of the canonical format:
//! layout, comments, the order the formatter gives sections and members, an
//! empty section it removes, and the one spelling of an atom.
//!
//! The tokens are taken from the formatter's output, never re-lexed from the
//! node's own text: the document is formatted, the formatted text is read
//! again, and its tokens are the text's tokens. The formatter keeps every
//! token it does not drop and reports, for each token it writes, the source
//! token it came from, so the node's image is the run of formatted tokens
//! whose sources lie in the node, in the formatter's order. Each formatted
//! token is checked to spell its source token as
//! [`canonical_tokens`] does,
//! which holds the formatter's tokens and the reader's to one text.
//!
//! A document with a diagnostic, which the formatter returns unchanged
//! because its recovery may have been ambiguous, has no canonical text, and
//! neither has a data document.

use vibra_diagnostics::ByteSpan;
use vibra_syntax::canonical::canonical_tokens;
use vibra_syntax::source::{Construct, SourceOptions};
use vibra_syntax::{CstNode, Document, DocumentMode, SyntaxKind, parse_source_with};

/// A source document in canonical form: its formatted text and, for each
/// token of that text, the span of the source token it came from.
///
/// Built once per document, it answers the canonical text and the ordinals
/// of every node of that document.
#[derive(Debug)]
pub struct CanonicalDocument {
    /// The formatted text.
    text: String,
    /// The tokens of the formatted text, read again: no whitespace, no
    /// comment.
    tokens: Vec<CstNode>,
    /// The span in the source document of each token of `tokens`.
    origins: Vec<ByteSpan>,
    /// The position of each token of `tokens` in `origins`, sorted by the
    /// start of its origin, so a node's image is found without a scan of
    /// the whole document.
    by_start: Vec<usize>,
}

/// Whether a leaf is a token of a canonical text.
fn is_token(leaf: &CstNode) -> bool {
    !matches!(
        leaf.kind(),
        SyntaxKind::Whitespace | SyntaxKind::Comment | SyntaxKind::Missing
    )
}

impl CanonicalDocument {
    /// The canonical form of `document`; `None` for a data document, a
    /// document with no text, and a document with a diagnostic, which the
    /// formatter returns unchanged.
    #[must_use]
    pub fn of(document: &Document) -> Option<Self> {
        Self::of_with(document, SourceOptions::default())
    }

    /// [`of`](Self::of) for a document read with the reader `options`, such
    /// as an embedded standard-library module: its formatted text is read
    /// again with the same reader.
    #[must_use]
    pub fn of_with(document: &Document, options: SourceOptions) -> Option<Self> {
        if document.mode() != DocumentMode::Source || !document.diagnostics().is_empty()
        {
            return None;
        }
        let source = document.text()?;
        let root = document.root()?;
        let (text, origins) = crate::source::format_with_origins(root, source)?;
        let formatted = parse_source_with(None, text.as_bytes(), options);
        if !formatted.diagnostics().is_empty() {
            return None;
        }
        let tokens: Vec<CstNode> = formatted
            .root()?
            .leaves()
            .into_iter()
            .filter(|leaf| is_token(leaf))
            .cloned()
            .collect();
        // One formatted token per token written, each spelling its source.
        if tokens.len() != origins.len() {
            return None;
        }
        let spelled_alike = tokens.iter().zip(&origins).all(|(token, origin)| {
            let written = CstNode::leaf(token.kind(), *origin);
            canonical_tokens(&text, &[token]) == canonical_tokens(source, &[&written])
        });
        let mut by_start: Vec<usize> = (0..origins.len()).collect();
        by_start.sort_by_key(|index| origins.get(*index).map(|origin| origin.start()));
        spelled_alike.then_some(Self {
            text,
            tokens,
            origins,
            by_start,
        })
    }

    /// The indices of the formatted tokens whose source token lies in
    /// `span`, in the order of the formatted text.
    fn image(&self, span: ByteSpan) -> Vec<usize> {
        let start =
            |index: &usize| self.origins.get(*index).map(|origin| origin.start());
        let first = self
            .by_start
            .partition_point(|index| start(index) < Some(span.start()));
        let mut image: Vec<usize> = self
            .by_start
            .get(first..)
            .unwrap_or_default()
            .iter()
            .take_while(|index| start(index) <= Some(span.end()))
            .filter(|index| {
                self.origins
                    .get(**index)
                    .is_some_and(|origin| origin.end() <= span.end())
            })
            .copied()
            .collect();
        image.sort_unstable();
        image
    }

    /// The canonical text of the source tokens in `span` of the document
    /// this was built from: the canonical text of a run of sibling nodes,
    /// such as the head and the `(…)` of a type expression.
    #[must_use]
    pub fn text_at(&self, span: ByteSpan) -> String {
        let tokens: Vec<&CstNode> = self
            .image(span)
            .into_iter()
            .filter_map(|index| self.tokens.get(index))
            .collect();
        canonical_tokens(&self.text, &tokens)
    }

    /// The canonical text of `node`, a node of the document this was built
    /// from.
    #[must_use]
    pub fn text(&self, node: &CstNode) -> String {
        self.text_at(node.span())
    }

    /// For each source token of `node`, a node of the document this was
    /// built from, in source order: its span and its ordinal in the
    /// canonical text of `node`, counting every token from 0, or `None` for
    /// a comment and for a token the formatter drops (the keyword and braces
    /// of an empty section). Whitespace is no token.
    #[must_use]
    pub fn ordinals(&self, node: &CstNode) -> Vec<(ByteSpan, Option<u64>)> {
        let mut ordinal_of: Vec<(ByteSpan, u64)> = Vec::new();
        for (ordinal, index) in (0_u64..).zip(self.image(node.span())) {
            if let Some(origin) = self.origins.get(index) {
                ordinal_of.push((*origin, ordinal));
            }
        }
        ordinal_of.sort_by_key(|(origin, _)| (origin.start(), origin.end()));
        node.leaves()
            .into_iter()
            .filter(|leaf| leaf.kind() != SyntaxKind::Whitespace)
            .map(|leaf| {
                let span = leaf.span();
                let ordinal = ordinal_of
                    .binary_search_by_key(&(span.start(), span.end()), |(origin, _)| {
                        (origin.start(), origin.end())
                    })
                    .ok()
                    .and_then(|at| ordinal_of.get(at))
                    .map(|(_, ordinal)| *ordinal);
                (span, ordinal)
            })
            .collect()
    }
}

/// The canonical source text of `node`, a node of `document`: the
/// formatter's tokens of the node, comments dropped, laid out by the one
/// rule of [`canonical_tokens`]. `None` when `document` has no canonical form
/// ([`CanonicalDocument::of`]).
#[must_use]
pub fn canonical_text(document: &Document, node: &CstNode) -> Option<String> {
    CanonicalDocument::of(document).map(|canonical| canonical.text(node))
}

/// For each source token of `node`, a node of `document`, its ordinal in
/// the canonical text of `node`, or `None` for a token the formatter drops
/// ([`CanonicalDocument::ordinals`]). `None` when `document` has no
/// canonical form.
#[must_use]
pub fn canonical_ordinals(
    document: &Document,
    node: &CstNode,
) -> Option<Vec<(ByteSpan, Option<u64>)>> {
    CanonicalDocument::of(document).map(|canonical| canonical.ordinals(node))
}

/// The canonical source text of the whole declaration `construct`, a
/// construct of `document`, from its opener to its closer: the `body` a
/// witness records.
#[must_use]
pub fn canonical_declaration_text(
    document: &Document,
    construct: &Construct<'_>,
) -> Option<String> {
    canonical_text(document, construct.node())
}
