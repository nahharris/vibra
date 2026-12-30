//! Bytes to tokens.
//!
//! The lexical structure is the source chapter's "Lexical structure"
//! (`docs/spec/01-source-language.md`), shared by `.vib` and `.vibon`
//! documents. Lexing is lossless: every byte of the input is in exactly one
//! token, so the concatenation of the token texts is the input.
//!
//! Lexing happens in two stages. [`check_encoding`] turns bytes into text: a
//! document that is not valid UTF-8 has no text and no tree. A byte-order mark
//! and a NUL are valid UTF-8 but are `@syntax.invalidEncoding` all the same;
//! their characters stay in the text as tokens that start nothing, so the
//! tree still holds every byte. [`lex`] then turns the text into tokens and
//! reports the literal, name, and separator faults.

use std::fmt;

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};

use crate::literal::{
    NumberKind, continues_word, scan_character, scan_number, scan_quoted,
};
use crate::literal::{decode_character, decode_string};

/// The reserved words of the source chapter, in its order.
pub const RESERVED_WORDS: &[&str] = &[
    "as",
    "await",
    "case",
    "do",
    "doc",
    "else",
    "endcase",
    "endrequires",
    "endensures",
    "endinvariant",
    "endfn",
    "endblock",
    "endif",
    "endimpl",
    "endinterface",
    "endlambda",
    "endlet",
    "endmatch",
    "endproc",
    "endprocLambda",
    "endtest",
    "endtype",
    "enduse",
    "ensures",
    "external",
    "fn",
    "if",
    "impl",
    "interface",
    "lambda",
    "let",
    "match",
    "native",
    "enum",
    "otherwise",
    "performs",
    "proc",
    "procLambda",
    "representation",
    "requires",
    "return",
    "role",
    "symbol",
    "test",
    "elseif",
    "block",
    "try",
    "type",
    "use",
    "visibility",
    "void",
];

/// Whether `text` is one of the [`RESERVED_WORDS`].
#[must_use]
pub fn is_reserved_word(text: &str) -> bool {
    RESERVED_WORDS.contains(&text)
}

/// The class of one token.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenKind {
    /// A run of spaces, tabs, carriage returns, and line feeds.
    Whitespace,
    /// `//` to the end of the line, without the line break.
    Comment,
    /// An identifier, well formed or not.
    Identifier,
    /// One of the [`RESERVED_WORDS`].
    ReservedWord,
    /// `@` followed by dot-separated parts, well formed or not.
    Atom,
    /// The discard `_`.
    Discard,
    /// An integer literal, well formed or not.
    Integer,
    /// A float literal, well formed or not.
    Float,
    /// A string literal, terminated or not.
    String,
    /// A doc string, terminated or not.
    DocString,
    /// A character literal, well formed or not.
    Character,
    /// `(`.
    OpenParen,
    /// `)`.
    CloseParen,
    /// `{`.
    OpenBrace,
    /// `}`.
    CloseBrace,
    /// `[`.
    OpenBracket,
    /// `]`.
    CloseBracket,
    /// `:`.
    Colon,
    /// `=`.
    Equals,
    /// `.`.
    Dot,
    /// A character that starts no token.
    Stray,
    /// A byte-order mark or a NUL: a character that starts no token and that
    /// [`check_encoding`] already reported.
    Undecodable,
}

impl TokenKind {
    /// Whether two tokens of this class must be separated: identifier,
    /// reserved word, number, atom, string, character, and doc string.
    #[must_use]
    pub const fn needs_separation(self) -> bool {
        matches!(
            self,
            Self::Identifier
                | Self::ReservedWord
                | Self::Integer
                | Self::Float
                | Self::Atom
                | Self::String
                | Self::DocString
                | Self::Character
        )
    }

    /// Whether this token is whitespace or a comment.
    #[must_use]
    pub const fn is_trivia(self) -> bool {
        matches!(self, Self::Whitespace | Self::Comment)
    }
}

impl fmt::Display for TokenKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, formatter)
    }
}

/// One token: its class and its bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Token {
    /// The class.
    pub kind: TokenKind,
    /// The bytes of the token in the document.
    pub span: ByteSpan,
}

/// The tokens of a text and the faults found while lexing it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lexed {
    /// Every token, in order; their texts concatenate to the input.
    pub tokens: Vec<Token>,
    /// The literal, name, and separator diagnostics, in input order.
    pub diagnostics: Vec<Diagnostic>,
}

/// The UTF-8 byte-order mark.
const BYTE_ORDER_MARK: &[u8] = &[0xEF, 0xBB, 0xBF];

/// Checks the encoding of a document.
///
/// Returns the text when the bytes are valid UTF-8, and one
/// `@syntax.invalidEncoding` over the offending bytes of a leading byte-order
/// mark, of each NUL, and of each invalid UTF-8 sequence.
#[must_use]
pub fn check_encoding(bytes: &[u8]) -> (Option<&str>, Vec<Diagnostic>) {
    let mut diagnostics = Vec::new();
    if bytes.starts_with(BYTE_ORDER_MARK) {
        diagnostics.push(Diagnostic::new(
            DiagnosticCode::SyntaxInvalidEncoding,
            ByteSpan::new(0, BYTE_ORDER_MARK.len()),
            "a document must not start with a byte-order mark",
        ));
    }
    let mut offset = 0;
    let mut valid = true;
    loop {
        let rest = bytes.get(offset..).unwrap_or_default();
        match std::str::from_utf8(rest) {
            Ok(text) => {
                push_nuls(&mut diagnostics, text, offset);
                break;
            }
            Err(error) => {
                valid = false;
                let good = error.valid_up_to();
                if let Some(text) = rest
                    .get(..good)
                    .and_then(|prefix| std::str::from_utf8(prefix).ok())
                {
                    push_nuls(&mut diagnostics, text, offset);
                }
                let bad = error.error_len().unwrap_or(rest.len() - good);
                diagnostics.push(Diagnostic::new(
                    DiagnosticCode::SyntaxInvalidEncoding,
                    ByteSpan::new(offset + good, offset + good + bad),
                    "these bytes are not valid UTF-8",
                ));
                offset += good + bad;
            }
        }
    }
    let text = if valid {
        std::str::from_utf8(bytes).ok()
    } else {
        None
    };
    (text, diagnostics)
}

fn push_nuls(diagnostics: &mut Vec<Diagnostic>, text: &str, offset: usize) {
    for (at, _) in text.match_indices('\0') {
        diagnostics.push(Diagnostic::new(
            DiagnosticCode::SyntaxInvalidEncoding,
            ByteSpan::sized(offset + at, 1),
            "a document must not contain a NUL",
        ));
    }
}

/// Whether `character` starts an identifier token: an ASCII letter, a
/// non-ASCII letter, or `_` followed by a word character.
fn starts_identifier(character: char, next: Option<char>) -> bool {
    character.is_ascii_alphabetic()
        || (!character.is_ascii() && character.is_alphabetic())
        || (character == '_' && next.is_some_and(continues_identifier))
}

/// Whether `character` continues an identifier token. The hyphen, `?`, and
/// `!` are not identifier characters, but a token that holds one is one
/// malformed identifier, `@syntax.invalidName`, not several tokens.
fn continues_identifier(character: char) -> bool {
    continues_word(character) || matches!(character, '-' | '?' | '!')
}

/// Whether `text` matches the identifier production.
#[must_use]
pub fn is_identifier(text: &str) -> bool {
    let mut characters = text.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && characters.all(|character| character.is_ascii_alphanumeric())
}

/// Whether `character`, directly after `@`, starts an atom: a letter, a
/// digit, `_`, `"`, or `(`.
fn starts_atom(character: char) -> bool {
    continues_word(character) || matches!(character, '"' | '(')
}

/// One step of the scan of an atom, in source order.
///
/// A nested atom, one written inside a value part, is reported by its own
/// [`AtomEvent::Start`] to [`AtomEvent::End`]; its tokens are no
/// [`AtomEvent::Token`] of the part that holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AtomEvent {
    /// An atom starts at this offset, its `@`.
    Start(usize),
    /// A word part, as written, and its nesting below the outermost atom.
    Word(ByteSpan, usize),
    /// A string part, its string token, and its nesting below the outermost
    /// atom.
    Text(ByteSpan, usize),
    /// The `(` of a value part.
    Open(ByteSpan),
    /// One token inside the innermost value part, trivia included, and its
    /// nesting below the outermost atom: one level for each value part and
    /// each bracket form around it.
    Token(Token, usize),
    /// The `)` of a value part.
    Close(ByteSpan),
    /// The atom that started last ends at this offset.
    End(usize),
}

/// The extent of an atom and whether its parts are lexically well formed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AtomScan {
    /// The atom's length in bytes.
    pub(crate) len: usize,
    /// Whether every word part is a word, every string part a terminated
    /// string literal, every value part closed and its tokens well formed,
    /// and no part is empty. Whether a value part holds exactly one value of
    /// the data grammar is the reader's to decide.
    pub(crate) well_formed: bool,
}

/// One open value part: the bracket forms open inside it.
struct OpenPart {
    brackets: Vec<TokenKind>,
}

const fn closes(opener: TokenKind, closer: TokenKind) -> bool {
    matches!(
        (opener, closer),
        (TokenKind::OpenParen, TokenKind::CloseParen)
            | (TokenKind::OpenBrace, TokenKind::CloseBrace)
            | (TokenKind::OpenBracket, TokenKind::CloseBracket)
    )
}

/// Scans the atom whose `@` is at `at` in `text`, reporting each step to
/// `event`.
///
/// `atom = "@", atom-part, { ".", atom-part }`, a part being a word, a
/// string literal, or `(`, one value, `)`. A value part's tokens are lexed
/// by this lexer, one at a time; an atom written inside one is scanned by
/// the same loop, so nesting needs no host stack. A `(` opens a part only
/// directly after `@` or `.`. A value part that is never closed runs to the
/// end of the text, as an unterminated string does.
pub(crate) fn scan_atom(
    text: &str,
    at: usize,
    mut event: impl FnMut(AtomEvent),
) -> AtomScan {
    /// Where the scan stands.
    enum State {
        /// A part starts here, after `@` or `.`.
        Part,
        /// A part just ended: a `.` continues its atom, anything else ends
        /// it.
        After,
        /// Inside the innermost open value part.
        Inside,
    }
    let mut well_formed = true;
    let mut parts: Vec<OpenPart> = Vec::new();
    let mut scratch = Vec::new();
    let mut cursor = at + 1;
    let mut state = State::Part;
    let depth = |parts: &[OpenPart]| {
        parts
            .iter()
            .map(|part| 1 + part.brackets.len())
            .sum::<usize>()
    };
    event(AtomEvent::Start(at));
    loop {
        let rest = text.get(cursor..).unwrap_or_default();
        match state {
            State::Part => {
                match rest.chars().next() {
                    Some('"') => {
                        let scan = scan_quoted(rest);
                        well_formed &= scan.terminated
                            && !scan.doc
                            && rest.get(..scan.len).and_then(decode_string).is_some();
                        event(AtomEvent::Text(
                            ByteSpan::sized(cursor, scan.len),
                            depth(&parts),
                        ));
                        cursor += scan.len;
                    }
                    Some('(') => {
                        event(AtomEvent::Open(ByteSpan::sized(cursor, 1)));
                        cursor += 1;
                        parts.push(OpenPart {
                            brackets: Vec::new(),
                        });
                        state = State::Inside;
                        continue;
                    }
                    Some(character) if continues_identifier(character) => {
                        let len = run_length(rest, continues_identifier);
                        well_formed &= rest.get(..len).is_some_and(is_identifier);
                        event(AtomEvent::Word(
                            ByteSpan::sized(cursor, len),
                            depth(&parts),
                        ));
                        cursor += len;
                    }
                    // An empty part, as in `@a.` or `@a..b`.
                    _ => well_formed = false,
                }
                state = State::After;
            }
            State::After => {
                if rest.starts_with('.') {
                    cursor += 1;
                    state = State::Part;
                    continue;
                }
                event(AtomEvent::End(cursor));
                if parts.is_empty() {
                    break;
                }
                state = State::Inside;
            }
            State::Inside => {
                let Some(character) = rest.chars().next() else {
                    // A value part that is never closed.
                    well_formed = false;
                    break;
                };
                if character == '@'
                    && char_at(text, cursor + 1).is_some_and(starts_atom)
                {
                    event(AtomEvent::Start(cursor));
                    cursor += 1;
                    state = State::Part;
                    continue;
                }
                scratch.clear();
                let (kind, len) = scan_token(text, cursor, &mut scratch);
                well_formed &= scratch.is_empty();
                let token = Token {
                    kind,
                    span: ByteSpan::sized(cursor, len),
                };
                cursor += len;
                if matches!(
                    kind,
                    TokenKind::OpenParen
                        | TokenKind::OpenBrace
                        | TokenKind::OpenBracket
                ) {
                    event(AtomEvent::Token(token, depth(&parts)));
                    if let Some(part) = parts.last_mut() {
                        part.brackets.push(kind);
                    }
                    continue;
                }
                if !matches!(
                    kind,
                    TokenKind::CloseParen
                        | TokenKind::CloseBrace
                        | TokenKind::CloseBracket
                ) {
                    event(AtomEvent::Token(token, depth(&parts)));
                    continue;
                }
                let Some(part) = parts.last_mut() else {
                    break;
                };
                let open = part
                    .brackets
                    .iter()
                    .rposition(|opener| closes(*opener, kind));
                let closes_part = match open {
                    Some(position) => {
                        well_formed &= position + 1 == part.brackets.len();
                        part.brackets.truncate(position);
                        false
                    }
                    None if kind == TokenKind::CloseParen => {
                        well_formed &= part.brackets.is_empty();
                        true
                    }
                    None => {
                        // A closer that closes nothing inside the part.
                        well_formed = false;
                        false
                    }
                };
                if closes_part {
                    parts.pop();
                    event(AtomEvent::Close(token.span));
                    state = State::After;
                } else {
                    event(AtomEvent::Token(token, depth(&parts)));
                }
            }
        }
    }
    AtomScan {
        len: cursor - at,
        well_formed,
    }
}

/// The nesting of the tokens inside the atom `atom`, below the atom itself:
/// the greatest, and the first token, in source order, nested more than
/// `limit` levels below it, as a span of `atom`.
pub(crate) fn atom_nesting(atom: &str, limit: usize) -> (usize, Option<ByteSpan>) {
    let mut deepest = 0;
    let mut first_over = None;
    scan_atom(atom, 0, |event| {
        let (span, depth) = match event {
            AtomEvent::Token(token, depth) if !token.kind.is_trivia() => {
                (token.span, depth)
            }
            AtomEvent::Word(span, depth) | AtomEvent::Text(span, depth) => {
                (span, depth)
            }
            _ => return,
        };
        deepest = deepest.max(depth);
        if depth > limit && first_over.is_none() {
            first_over = Some(span);
        }
    });
    (deepest, first_over)
}

fn char_at(text: &str, at: usize) -> Option<char> {
    text.get(at..)?.chars().next()
}

fn run_length(rest: &str, mut accepts: impl FnMut(char) -> bool) -> usize {
    rest.chars()
        .take_while(|character| accepts(*character))
        .map(char::len_utf8)
        .sum()
}

/// Lexes a text into tokens.
///
/// The concatenation of the token texts is `text`. Diagnostics are in input
/// order: `@syntax.invalidNumericLiteral`, `@syntax.invalidName`,
/// `@syntax.invalidStringLiteral`, and `@syntax.invalidCharacterLiteral` over
/// a malformed token, `@syntax.unmatchedDelimiter` over a string or doc string
/// that reaches the end of the file, and `@syntax.missingSeparator` at a
/// zero-width span where the second of two adjacent tokens that need
/// separation starts.
///
/// An atom is one token, its value parts included. Whether it is an atom at
/// all, which takes the data grammar to decide for a value part, is the
/// reader's: an atom token is never reported here.
#[must_use]
pub fn lex(text: &str) -> Lexed {
    let mut tokens = Vec::new();
    let mut diagnostics = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let (kind, len) = scan_token(text, at, &mut diagnostics);
        tokens.push(Token {
            kind,
            span: ByteSpan::sized(at, len),
        });
        at += len.max(1);
    }
    for pair in tokens.windows(2) {
        if let [first, second] = pair
            && first.kind.needs_separation()
            && second.kind.needs_separation()
        {
            diagnostics.push(Diagnostic::new(
                DiagnosticCode::SyntaxMissingSeparator,
                ByteSpan::empty_at(second.span.start()),
                "two tokens must be separated by whitespace, a bracket, or `:`",
            ));
        }
    }
    diagnostics.sort_by_key(|diagnostic| {
        (
            diagnostic.primary_span().start(),
            diagnostic.primary_span().end(),
        )
    });
    Lexed {
        tokens,
        diagnostics,
    }
}

/// Scans the one token at `at` in `text`, pushing the faults of its text to
/// `diagnostics`. Returns its class and its length, at least one byte.
fn scan_token(
    text: &str,
    at: usize,
    diagnostics: &mut Vec<Diagnostic>,
) -> (TokenKind, usize) {
    let Some(character) = char_at(text, at) else {
        return (TokenKind::Stray, 0);
    };
    let rest = text.get(at..).unwrap_or_default();
    let next = char_at(text, at + character.len_utf8());
    match character {
        ' ' | '\t' | '\r' | '\n' => (
            TokenKind::Whitespace,
            run_length(rest, |c| matches!(c, ' ' | '\t' | '\r' | '\n')),
        ),
        '/' if next == Some('/') => (
            TokenKind::Comment,
            run_length(rest, |c| !matches!(c, '\n' | '\r')),
        ),
        '"' => {
            let scan = scan_quoted(rest);
            let kind = if scan.doc {
                TokenKind::DocString
            } else {
                TokenKind::String
            };
            let span = ByteSpan::sized(at, scan.len);
            if !scan.terminated {
                diagnostics.push(Diagnostic::new(
                    DiagnosticCode::SyntaxUnmatchedDelimiter,
                    span,
                    "this string reaches the end of the file without its closing quote",
                ));
            } else if !scan.doc
                && rest.get(..scan.len).and_then(decode_string).is_none()
            {
                diagnostics.push(Diagnostic::new(
                    DiagnosticCode::SyntaxInvalidStringLiteral,
                    span,
                    "this string has a malformed or unsupported escape",
                ));
            }
            (kind, scan.len)
        }
        '\'' => {
            let (len, terminated) = scan_character(rest);
            let valid =
                terminated && rest.get(..len).and_then(decode_character).is_some();
            if !valid {
                diagnostics.push(Diagnostic::new(
                    DiagnosticCode::SyntaxInvalidCharacterLiteral,
                    ByteSpan::sized(at, len),
                    "a character literal holds exactly one Unicode scalar",
                ));
            }
            (TokenKind::Character, len)
        }
        '-' if next.is_some_and(|c| c.is_ascii_digit()) => {
            number(rest, at, diagnostics)
        }
        '0'..='9' => number(rest, at, diagnostics),
        '@' if next.is_some_and(starts_atom) => {
            (TokenKind::Atom, scan_atom(text, at, |_| {}).len)
        }
        c if starts_identifier(c, next) => {
            let len = run_length(rest, continues_identifier);
            let token = rest.get(..len).unwrap_or_default();
            if !is_identifier(token) {
                diagnostics.push(Diagnostic::new(
                    DiagnosticCode::SyntaxInvalidName,
                    ByteSpan::sized(at, len),
                    "an identifier starts with an ASCII letter and continues with \
                         ASCII letters and digits",
                ));
                (TokenKind::Identifier, len)
            } else if is_reserved_word(token) {
                (TokenKind::ReservedWord, len)
            } else {
                (TokenKind::Identifier, len)
            }
        }
        '_' => (TokenKind::Discard, 1),
        '(' => (TokenKind::OpenParen, 1),
        ')' => (TokenKind::CloseParen, 1),
        '{' => (TokenKind::OpenBrace, 1),
        '}' => (TokenKind::CloseBrace, 1),
        '[' => (TokenKind::OpenBracket, 1),
        ']' => (TokenKind::CloseBracket, 1),
        ':' => (TokenKind::Colon, 1),
        '=' => (TokenKind::Equals, 1),
        '.' => (TokenKind::Dot, 1),
        '\0' => (TokenKind::Undecodable, 1),
        '\u{FEFF}' if at == 0 => (TokenKind::Undecodable, character.len_utf8()),
        other => (TokenKind::Stray, other.len_utf8()),
    }
}

fn number(
    rest: &str,
    at: usize,
    diagnostics: &mut Vec<Diagnostic>,
) -> (TokenKind, usize) {
    let scan = scan_number(rest);
    if !scan.valid {
        diagnostics.push(Diagnostic::new(
            DiagnosticCode::SyntaxInvalidNumericLiteral,
            ByteSpan::sized(at, scan.len),
            "an unknown numeric suffix, an integer suffix on a float, or trailing text",
        ));
    }
    let kind = match scan.kind {
        NumberKind::Integer => TokenKind::Integer,
        NumberKind::Float => TokenKind::Float,
    };
    (kind, scan.len)
}
