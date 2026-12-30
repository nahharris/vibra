//! The construct tree: keyword-led constructs, sections, and brackets.
//!
//! `docs/spec/01-source-language.md`, "Design of the surface": every
//! construct opens with a keyword and ends with the closer named after it; a
//! section is a keyword followed by its operand. This module builds that
//! structure generically, with no knowledge of any one form:
//!
//! - an opener keyword ([`super::keyword::CONSTRUCTS`]) opens a construct
//!   closed by its typed closer, and a bracket opens a bracket group;
//! - inside a construct, a section keyword starts a section whose operand runs
//!   to the next section keyword, closer, or nested opener at the same depth;
//!   `do` introduces a callable body and separates a condition from its
//!   body. An expression block opens with `block` and closes with `endblock`.
//! - the word after `as` or `returns`, the first word of a `type`, an
//!   `interface`, or a `let`, and the word after `case` in a `match` are name
//!   positions: a reserved word there other than the construct's own closer
//!   is taken as the name or binder;
//! - a reserved word followed by `:` directly in a bracket group, and an
//!   opener or a section keyword followed by `:` anywhere, is a label, a
//!   binder, or a result name, which the shaper recovers and reports: no
//!   opener or section keyword is ever followed by `:`;
//! - a closer is resolved by kind (`docs/spec/07-diagnostics-and-conformance.md`,
//!   "Recovery"), over constructs and brackets alike.
//!
//! A section's trailing whitespace and comments belong to its construct, and
//! a construct closed as missing ends at its last written token, so trivia
//! never sits inside a node that does not need it. The matcher is iterative.

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};

use super::keyword::{
    BODY_CONSTRUCTS, TOP_LEVEL, closer_of, is_section, opener_keyword, opener_of,
};

/// The constructs whose first word is always a name position: a `type` or an
/// `interface` is never anonymous, and a `let` starts with its name or
/// pattern, so a reserved word written there is its recovered name or
/// binder, not a section or an opener.
const NAMED_CONSTRUCTS: &[&str] = &["type", "interface", "let"];

use crate::cst::{CstNode, SyntaxKind};
use crate::lexer::{Token, TokenKind};

/// What an open frame is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FrameKind {
    /// A bracket group, by its opening token.
    Group(TokenKind),
    /// A keyword-led construct, by its opener keyword.
    Construct(&'static str),
}

/// One open construct or bracket group.
struct Frame {
    kind: FrameKind,
    /// The opener token.
    opener: ByteSpan,
    /// Whether it was opened at the top level of the document.
    top_level: bool,
    /// The items written so far, outside the open section.
    items: Vec<CstNode>,
    /// The open section: its keyword first, then its operand.
    section: Option<Vec<CstNode>>,
    /// Whether the open section is the body section `do`.
    body: bool,
    /// Whether the next token is a name position.
    expect_name: bool,
    initializer: bool,
    has_tail: bool,
}

impl Frame {
    fn target(&mut self) -> &mut Vec<CstNode> {
        match &mut self.section {
            Some(section) => section,
            None => &mut self.items,
        }
    }

    /// Closes the open section, if any; its trailing trivia stays in the
    /// frame, after the section.
    fn close_section(&mut self) {
        let Some(mut section) = self.section.take() else {
            return;
        };
        self.body = false;
        let trivia = split_trailing_trivia(&mut section);
        let at = section.first().map_or(0, |item| item.span().start());
        self.items
            .push(CstNode::interior(SyntaxKind::Section, section, at));
        self.items.extend(trivia);
    }

    fn opener_word(&self) -> Option<&'static str> {
        match self.kind {
            FrameKind::Construct(word) => Some(word),
            FrameKind::Group(_) => None,
        }
    }
}

/// Removes the whitespace and comments at the end of `items` and returns
/// them, in order.
fn split_trailing_trivia(items: &mut Vec<CstNode>) -> Vec<CstNode> {
    let keep = items
        .iter()
        .rposition(|item| !is_trivia(item))
        .map_or(0, |last| last + 1);
    items.split_off(keep)
}

/// Whether a node is a whitespace or comment leaf.
pub(crate) fn is_trivia(node: &CstNode) -> bool {
    matches!(node.kind(), SyntaxKind::Whitespace | SyntaxKind::Comment)
}

/// The node kind of a closed construct: a top-level form opened at the top
/// level, otherwise a generic construct.
fn construct_kind(opener: &str, top_level: bool) -> SyntaxKind {
    if !top_level || !TOP_LEVEL.contains(&opener) {
        return SyntaxKind::Construct;
    }
    match opener {
        "use" => SyntaxKind::Use,
        "type" => SyntaxKind::TypeDecl,
        "interface" => SyntaxKind::InterfaceDecl,
        "fn" => SyntaxKind::FnDecl,
        "proc" => SyntaxKind::ProcDecl,
        "let" => SyntaxKind::ModuleLet,
        _ => SyntaxKind::Test,
    }
}

const fn group_kind(opener: TokenKind) -> SyntaxKind {
    match opener {
        TokenKind::OpenBrace => SyntaxKind::Brace,
        TokenKind::OpenBracket => SyntaxKind::Bracket,
        _ => SyntaxKind::Paren,
    }
}

const fn group_opened_by(closer: TokenKind) -> Option<TokenKind> {
    match closer {
        TokenKind::CloseBrace => Some(TokenKind::OpenBrace),
        TokenKind::CloseBracket => Some(TokenKind::OpenBracket),
        TokenKind::CloseParen => Some(TokenKind::OpenParen),
        _ => None,
    }
}

/// The matcher's state.
struct Matcher<'a> {
    text: &'a str,
    top: Vec<CstNode>,
    stack: Vec<Frame>,
    diagnostics: &'a mut Vec<Diagnostic>,
}

impl Matcher<'_> {
    fn target(&mut self) -> &mut Vec<CstNode> {
        match self.stack.last_mut() {
            Some(frame) => frame.target(),
            None => &mut self.top,
        }
    }

    fn leaf(&mut self, token: Token) {
        let leaf = CstNode::leaf(SyntaxKind::of_token(token.kind), token.span);
        self.target().push(leaf);
    }

    fn open(&mut self, kind: FrameKind, token: Token) {
        let top_level = self.stack.is_empty();
        let expect_name = matches!(kind, FrameKind::Construct(opener) if NAMED_CONSTRUCTS.contains(&opener));
        self.stack.push(Frame {
            kind,
            opener: token.span,
            top_level,
            items: vec![CstNode::leaf(SyntaxKind::of_token(token.kind), token.span)],
            section: None,
            body: false,
            expect_name,
            initializer: false,
            has_tail: false,
        });
    }

    /// Reads one token; `colon` says whether the next significant token is a
    /// `:`.
    fn token(&mut self, token: Token, colon: bool) {
        if token.kind.is_trivia() {
            self.leaf(token);
            return;
        }
        // A clause marker is a plain identifier until the current
        // declaration has a complete operand. In particular the first
        // identifier after `requires` can itself be named `requires`.
        if token.kind == TokenKind::Identifier
            && !colon
            && let Some(word) =
                token.span.text(self.text).filter(|word| is_section(word))
            && let Some(frame) = self.stack.last_mut()
            && matches!(
                frame.opener_word(),
                Some(
                    "use"
                        | "let"
                        | "test"
                        | "type"
                        | "interface"
                        | "impl"
                        | "fn"
                        | "proc"
                        | "lambda"
                        | "procLambda"
                )
            )
            && !frame.expect_name
            && !frame.body
        {
            let region = frame.section.as_ref().unwrap_or(&frame.items);
            let mut operands = region.iter().rev().filter(|n| !is_trivia(n));
            let previous = operands.next().map(|n| n.text(self.text));
            if operands.next().is_some()
                && !matches!(
                    previous,
                    Some(
                        ":" | "." | "=" | "else" | "try" | "await" | "return" | "enum"
                    )
                )
            {
                frame.expect_name = word == "as";
                self.start_section(token, false);
                return;
            }
        }
        let word = if token.kind == TokenKind::ReservedWord {
            token.span.text(self.text).unwrap_or_default()
        } else {
            ""
        };
        if let Some(frame) = self.stack.last_mut()
            && std::mem::take(&mut frame.expect_name)
            && token.kind == TokenKind::ReservedWord
            && frame.opener_word().and_then(closer_of) != Some(word)
        {
            self.leaf(token);
            return;
        }
        if token.kind == TokenKind::ReservedWord
            && colon
            && self.names_before_colon(word)
        {
            self.leaf(token);
            return;
        }
        if token.kind == TokenKind::Equals
            && self.stack.last().and_then(Frame::opener_word) == Some("type")
        {
            self.start_section(token, false);
            return;
        }
        if word == "do"
            && let Some(frame) = self.stack.last_mut()
            && matches!(frame.opener_word(), Some("type" | "interface" | "impl"))
        {
            frame.close_section();
            frame.body = true;
            self.leaf(token);
            return;
        }
        match token.kind {
            TokenKind::OpenBrace | TokenKind::OpenBracket | TokenKind::OpenParen => {
                self.open(FrameKind::Group(token.kind), token);
            }
            TokenKind::CloseBrace | TokenKind::CloseBracket | TokenKind::CloseParen => {
                let opener = group_opened_by(token.kind);
                self.close_by_kind(token, |kind| {
                    opener.is_some_and(|opener| kind == FrameKind::Group(opener))
                });
            }
            TokenKind::ReservedWord => self.reserved(token, word),
            _ => self.leaf(token),
        }
    }

    fn reserved(&mut self, token: Token, word: &str) {
        if let Some(opener) = opener_of(word) {
            self.close_by_kind(token, |kind| kind == FrameKind::Construct(opener));
            return;
        }
        let in_construct = self.stack.last().and_then(|frame| {
            let opener = frame.opener_word()?;
            Some((opener, BODY_CONSTRUCTS.contains(&opener) && !frame.body))
        });
        if word == "do"
            && let Some((_, true)) = in_construct
        {
            self.start_section(token, true);
            return;
        }
        if let Some(opener) = opener_keyword(word) {
            if let Some(frame) = self.stack.last_mut()
                && !frame.body
            {
                frame.close_section();
            }
            self.open(FrameKind::Construct(opener), token);
            return;
        }
        if is_section(word) && in_construct.is_some() {
            self.start_section(token, false);
            if word == "as"
                && let Some(frame) = self.stack.last_mut()
            {
                frame.expect_name = true;
            }
            return;
        }
        self.leaf(token);
        // The pattern of a `match` arm starts after `case`: a reserved word
        // there is a recovered binder.
        if word == "case"
            && let Some(frame) = self.stack.last_mut()
            && frame.opener_word() == Some("match")
        {
            frame.expect_name = true;
        }
    }

    /// Whether the reserved word `word`, followed by `:`, is a name: a label,
    /// a binder, or a result name, recovered by the shaper. Directly in a
    /// bracket group every word before `:` is a label or a binder. Elsewhere
    /// an opener or a section keyword is, since none is ever followed by
    /// `:`; a closer there still closes its construct, as an `if` may be a
    /// dict key.
    fn names_before_colon(&self, word: &str) -> bool {
        let in_group = self
            .stack
            .last()
            .is_some_and(|frame| matches!(frame.kind, FrameKind::Group(_)));
        let result = self.stack.last().is_some_and(|frame| {
            matches!(
                frame.opener_word(),
                Some("fn" | "proc" | "lambda" | "procLambda")
            ) && frame.section.is_none()
                && frame
                    .items
                    .iter()
                    .rev()
                    .find(|n| !is_trivia(n))
                    .is_some_and(|n| n.kind() == SyntaxKind::Brace)
        });
        in_group || result || opener_keyword(word).is_some() || is_section(word)
    }

    fn start_section(&mut self, token: Token, body: bool) {
        let Some(frame) = self.stack.last_mut() else {
            return;
        };
        frame.close_section();
        frame.has_tail |= token.kind != TokenKind::Equals;
        frame.section = Some(vec![CstNode::leaf(
            SyntaxKind::of_token(token.kind),
            token.span,
        )]);
        frame.body = body;
    }

    /// Resolves a closer by kind: `matches` selects the frames it can close.
    fn close_by_kind(&mut self, closer: Token, matches: impl Fn(FrameKind) -> bool) {
        let Some(position) = self.stack.iter().rposition(|frame| matches(frame.kind))
        else {
            self.diagnostics.push(Diagnostic::new(
                DiagnosticCode::SyntaxUnmatchedDelimiter,
                closer.span,
                "this closer closes nothing",
            ));
            let error = CstNode::interior(
                SyntaxKind::Error,
                vec![CstNode::leaf(
                    SyntaxKind::of_token(closer.kind),
                    closer.span,
                )],
                closer.span.start(),
            );
            self.target().push(error);
            return;
        };
        if position + 1 != self.stack.len()
            && let Some(innermost) = self.stack.last()
        {
            self.diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::SyntaxUnmatchedDelimiter,
                    closer.span,
                    "this closer does not match the innermost open construct",
                )
                .with_related(innermost.opener, "the innermost open construct"),
            );
        }
        while self.stack.len() > position + 1 {
            self.close(None);
        }
        self.close(Some(closer));
    }

    /// Only declarations with a tail own a typed closer. A group or
    /// nested construct counts once, when it returns to this frame.
    fn declaration_boundary(&mut self, token: Token, next: &str) {
        let Some(frame) = self.stack.last() else {
            return;
        };
        let Some(opener) = frame.opener_word() else {
            return;
        };
        if frame.body
            || frame.has_tail
            || next == "."
            || next == "do"
            || is_section(next)
            || matches!(
                token.kind,
                TokenKind::Dot | TokenKind::Colon | TokenKind::Equals
            )
            || token.span.text(self.text) == Some("enum")
        {
            return;
        }
        let finished = match opener {
            "let"
                if !frame.initializer
                    && next != "="
                    && self.stack.iter().rev().nth(1).and_then(Frame::opener_word)
                        == Some("interface") =>
            {
                frame.items.iter().any(|n| {
                    n.kind() == SyntaxKind::Punctuation && n.text(self.text) == ":"
                })
            }
            "type" if frame.section.is_some() => {
                frame.section.as_ref().is_some_and(|section| {
                    section.first().is_some_and(|n| n.text(self.text) == "=")
                })
            }
            "type" | "interface" | "impl" => {
                frame.section.is_none() && frame.items.len() > 1 && next != "="
            }
            "fn" | "proc" => {
                frame.section.is_none()
                    && frame.items.iter().any(|n| {
                        n.kind() == SyntaxKind::Punctuation && n.text(self.text) == ":"
                    })
            }
            _ => false,
        };
        if !finished {
            return;
        }
        if let Some(mut frame) = self.stack.pop() {
            frame.close_section();
            self.target().push(CstNode::interior(
                construct_kind(opener, frame.top_level),
                frame.items,
                frame.opener.start(),
            ));
        }
    }

    /// A binding ends with its single initializer. Groups and nested
    /// constructs become one child only when their own frame closes.
    fn binding_boundary(&mut self, token: Token, next: &str) {
        let Some(frame) = self.stack.last_mut() else {
            return;
        };
        if frame.opener_word() != Some("let") || frame.section.is_some() || frame.body {
            return;
        }
        if token.span.text(self.text) == Some("otherwise") {
            frame.body = true;
            return;
        }
        if token.kind == TokenKind::Equals {
            frame.initializer = true;
            return;
        }
        if !frame.initializer
            || token.kind == TokenKind::Dot
            || matches!(token.span.text(self.text), Some("await" | "try" | "return"))
            || next == "."
        {
            return;
        }
        frame.initializer = false;
        if next == "otherwise"
            || (frame.top_level && matches!(next, "visibility" | "doc"))
        {
            frame.body = next == "otherwise";
            return;
        }
        while let Some(frame) = self.stack.pop() {
            self.target().push(CstNode::interior(
                construct_kind("let", frame.top_level),
                frame.items,
                frame.opener.start(),
            ));
            // Recover a misplaced nested binding as one complete operand.
            if !self.stack.last().is_some_and(|parent| parent.initializer) {
                break;
            }
        }
    }

    /// Finish a positional import at its locator. Trivia following the
    /// atom belongs to the module unless the next token introduces an alias.
    fn finish_import(&mut self) {
        let Some(frame) = self.stack.last() else {
            return;
        };
        if frame.opener_word() != Some("use")
            || frame.section.is_some()
            || !matches!(frame.items.last(), Some(item) if item.kind() == SyntaxKind::Atom)
        {
            return;
        }
        if let Some(frame) = self.stack.pop() {
            let kind = construct_kind("use", frame.top_level);
            self.target().push(CstNode::interior(
                kind,
                frame.items,
                frame.opener.start(),
            ));
        }
    }

    /// Closes the innermost frame with its closer, or as missing.
    fn close(&mut self, closer: Option<Token>) {
        let Some(mut frame) = self.stack.pop() else {
            return;
        };
        frame.close_section();
        let mut trivia = Vec::new();
        match closer {
            Some(closer) => frame.items.push(CstNode::leaf(
                SyntaxKind::of_token(closer.kind),
                closer.span,
            )),
            None => {
                trivia = split_trailing_trivia(&mut frame.items);
                let at = frame
                    .items
                    .last()
                    .map_or(frame.opener.end(), |item| item.span().end());
                frame
                    .items
                    .push(CstNode::leaf(SyntaxKind::Missing, ByteSpan::empty_at(at)));
            }
        }
        let kind = match frame.kind {
            FrameKind::Group(opener) => group_kind(opener),
            FrameKind::Construct(opener) => construct_kind(opener, frame.top_level),
        };
        let node = CstNode::interior(kind, frame.items, frame.opener.start());
        let target = self.target();
        target.push(node);
        target.extend(trivia);
    }

    fn finish(mut self) -> Vec<CstNode> {
        while let Some(frame) = self.stack.last() {
            self.diagnostics.push(Diagnostic::new(
                DiagnosticCode::SyntaxUnmatchedDelimiter,
                frame.opener,
                "this construct is never closed",
            ));
            self.close(None);
        }
        self.top
    }
}

/// Builds the construct tree of `tokens`, the tokens of `text`, and returns
/// the items of the document's top level.
pub(crate) fn match_constructs(
    text: &str,
    tokens: &[Token],
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<CstNode> {
    let mut matcher = Matcher {
        text,
        top: Vec::new(),
        stack: Vec::new(),
        diagnostics,
    };
    // Whether each token is followed, after trivia, by a `:` or `=`.
    let mut colon_after = vec![false; tokens.len()];
    let mut next_is_colon = false;
    for (slot, token) in colon_after.iter_mut().zip(tokens).rev() {
        *slot = next_is_colon;
        if !token.kind.is_trivia() {
            next_is_colon = matches!(token.kind, TokenKind::Colon | TokenKind::Equals);
        }
    }
    for (index, (token, colon)) in tokens.iter().zip(colon_after).enumerate() {
        matcher.token(*token, colon);
        if token.kind.is_trivia() {
            continue;
        }
        let next = tokens
            .get(index + 1..)
            .unwrap_or_default()
            .iter()
            .find(|next| !next.kind.is_trivia())
            .and_then(|next| next.span.text(text))
            .unwrap_or_default();
        matcher.declaration_boundary(*token, next);
        matcher.binding_boundary(*token, next);
        if token.kind == TokenKind::Atom && next != "as" {
            matcher.finish_import();
        }
    }
    matcher.finish()
}
