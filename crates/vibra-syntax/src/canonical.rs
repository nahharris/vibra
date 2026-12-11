//! The canonical text of a run of tokens: the one layout rule that every
//! claim, witness, `impl` anchor, and subject key is computed from.
//!
//! `docs/spec/05-tooling.md`, "Snapshot, claim and witness identity", and
//! `docs/spec/01-source-language.md`, "Canonical format": the canonical
//! source text of a node is its tokens with every comment and every run of
//! whitespace dropped and one rule between two adjacent tokens:
//!
//! - one space, except
//! - none after `(`, `[`, or `{`;
//! - none before `)`, `]`, or `}`;
//! - none before `:`, and one after it;
//! - none before `(`, so a postfix operand and its application touch;
//! - none before or after `.`, so a postfix operand and its field read touch.
//!
//! Every token keeps its spelling, a doc string, a string, a character, and
//! a number with its suffix included, so a line ending inside a string is
//! data and stays; an atom is the one token printed otherwise, as its one
//! canonical text ([`Atom::canonical`]), with no layout inside it.
//!
//! [`canonical_tokens`] is the one function of that rule. The canonical text
//! of a node of a formatted document (`vibra_fmt::fragment`), the anchor name
//! of an `impl` block, and the subject key of that block are all this
//! function over a run of tokens, so they never disagree.

use crate::cst::{CstNode, SyntaxKind};
use crate::source::{Atom, TypeExpr};

/// The canonical text of the tokens below `nodes`, nodes of the document
/// `text`, in order: every whitespace, comment, and `@missing` leaf dropped,
/// every other token spelled as written except an atom, which is its
/// canonical text, and one space between two adjacent tokens except none
/// after `(`, `[`, `{`, or `.`, and none before `)`, `]`, `}`, `(`, `:`, or
/// `.`.
///
/// `Iter( U8 )`, `Iter(U8)`, and `Iter(// c` and a line end and `U8)` give
/// `Iter(U8)`; `Feed(@"\u{41}")` and `Feed(@"A")` give `Feed(@"A")`;
/// `Feed(@"a  b")` and `Feed(@"a b")` give two texts. The walk over each
/// node is iterative ([`CstNode::leaves`]).
#[must_use]
pub fn canonical_tokens(text: &str, nodes: &[&CstNode]) -> String {
    let mut out = String::new();
    // The punctuation of the token before, or the empty text for any other
    // token; `None` before the first token.
    let mut previous: Option<&str> = None;
    for leaf in nodes.iter().flat_map(|node| node.leaves()) {
        if matches!(
            leaf.kind(),
            SyntaxKind::Whitespace | SyntaxKind::Comment | SyntaxKind::Missing
        ) {
            continue;
        }
        let written = leaf.text(text);
        let punctuation = leaf.kind() == SyntaxKind::Punctuation;
        if let Some(previous) = previous {
            let glued_after = matches!(previous, "(" | "[" | "{" | ".");
            let glued_before =
                punctuation && matches!(written, ")" | "]" | "}" | "(" | ":" | ".");
            if !glued_after && !glued_before {
                out.push(' ');
            }
        }
        match Atom::of(leaf, text).and_then(|atom| atom.canonical()) {
            Some(canonical) => out.push_str(&canonical),
            None => out.push_str(written),
        }
        previous = Some(if punctuation { written } else { "" });
    }
    out
}

/// The nodes of the type expression `target` in source order, its head and
/// the `(…)` applied to it when written: the run of tokens whose
/// [`canonical_tokens`] names an `impl` block whose target it is.
#[must_use]
pub fn type_expr_nodes<'a>(target: &TypeExpr<'a>) -> Vec<&'a CstNode> {
    let mut nodes = vec![target.head()];
    nodes.extend(target.applied());
    nodes
}
