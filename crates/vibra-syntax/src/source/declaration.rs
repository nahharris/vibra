//! The seven top-level forms and the checks of this step.
//!
//! `docs/spec/01-source-language.md`, "Declarations": Vibra has exactly seven
//! top-level forms. `use` is complete here (`use atom [as identifier
//! enduse]`); `type`, `interface`, `fn`, `proc`, `test`, and the module value
//! `let` have their own modules. The generic section rules of "Grammar" apply
//! to every construct: a repeated section is
//! `@syntax.duplicateSection` at the repeated keyword; in a `fn`, `proc`, or
//! `test`, `do` comes last; a declaration's name comes before its sections;
//! `as` outside a `use` is `@syntax.invalidForm` at the `as`; and an `impl`
//! that is not a direct child of a `type` or an `interface` is
//! `@syntax.invalidForm` over the `impl`.

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};

use super::callable::Callable;
use super::construct::is_trivia;
use super::interface_decl::InterfaceDecl;
use super::keyword::BODY_CONSTRUCTS;
use super::section::{Construct, Section};
use super::statement::ModuleLet;
use super::test_decl::Test;
use super::type_decl::TypeDecl;
use crate::cst::{CstNode, SyntaxKind};
use crate::data::{DataValue, ReadPart, read_atom};
use crate::lexer::{AtomEvent, TokenKind, is_identifier, scan_atom};

/// One top-level form of a module.
#[derive(Clone, Copy, Debug)]
pub enum Declaration<'a> {
    /// `use @path` or `use @path as name enduse`.
    Use(Use<'a>),
    /// `type … endtype`.
    Type(TypeDecl<'a>),
    /// `interface … endinterface`.
    Interface(InterfaceDecl<'a>),
    /// `fn … endfn`.
    Fn(Callable<'a>),
    /// `proc … endproc`.
    Proc(Callable<'a>),
    /// `let … endlet`, a module value.
    Let(ModuleLet<'a>),
    /// `test … endtest`.
    Test(Test<'a>),
}

impl<'a> Declaration<'a> {
    /// The view of a top-level node of the document `text`, when it is one
    /// of the seven forms.
    #[must_use]
    pub fn new(node: &'a CstNode, text: &'a str) -> Option<Self> {
        let construct = Construct::new(node, text)?;
        Some(match node.kind() {
            SyntaxKind::Use => Self::Use(Use::new(construct, text)),
            SyntaxKind::TypeDecl => Self::Type(TypeDecl::new(node, text)?),
            SyntaxKind::InterfaceDecl => {
                Self::Interface(InterfaceDecl::new(node, text)?)
            }
            SyntaxKind::FnDecl => Self::Fn(Callable::new(node, text)?),
            SyntaxKind::ProcDecl => Self::Proc(Callable::new(node, text)?),
            SyntaxKind::ModuleLet => Self::Let(ModuleLet::new(node, text)?),
            SyntaxKind::Test => Self::Test(Test::new(node, text)?),
            _ => return None,
        })
    }

    /// The generic view of the form.
    #[must_use]
    pub fn construct(&self) -> Construct<'a> {
        match self {
            Self::Use(view) => view.construct,
            Self::Type(view) => view.construct(),
            Self::Interface(view) => view.construct(),
            Self::Let(view) => view.construct(),
            Self::Fn(view) | Self::Proc(view) => view.construct(),
            Self::Test(view) => view.construct(),
        }
    }
}

/// An atom as written: `@` and dot-separated parts, each a word, a string
/// literal, or one value of the data grammar in parentheses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Atom<'a> {
    text: &'a str,
    span: ByteSpan,
}

/// One part of an atom. The three kinds are distinct: `@a.b` and `@a."b"`
/// are two atoms.
#[derive(Debug)]
pub enum AtomPart<'a> {
    /// A word, with its exact case.
    Word(&'a str),
    /// A string, decoded.
    Text(String),
    /// A value of the data grammar, read as a VIBON document reads it.
    Value(DataValue),
}

impl<'a> Atom<'a> {
    /// The view of an atom leaf of the document `text`.
    #[must_use]
    pub fn of(node: &CstNode, text: &'a str) -> Option<Self> {
        (node.kind() == SyntaxKind::Atom).then(|| Self {
            text: node.text(text),
            span: node.span(),
        })
    }

    /// The atom's text as written, `@` included: for spans and trivia, never
    /// for its value, which is [`Self::canonical`].
    #[must_use]
    pub const fn text(&self) -> &'a str {
        self.text
    }

    /// The atom's bytes.
    #[must_use]
    pub const fn span(&self) -> ByteSpan {
        self.span
    }

    /// The parts, in order; empty when the token is no atom.
    #[must_use]
    pub fn parts(&self) -> Vec<AtomPart<'a>> {
        let text = self.text;
        read_atom(text)
            .map(|atom| {
                atom.parts
                    .into_iter()
                    .map(|part| match part {
                        ReadPart::Word(span) => {
                            AtomPart::Word(span.text(text).unwrap_or_default())
                        }
                        ReadPart::Text(value) => AtomPart::Text(value),
                        ReadPart::Value(node) => AtomPart::Value(node.into_value()),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The atom's one canonical text, `@` included, which decides its
    /// equality: each word as itself, each string as its canonical string
    /// literal, each value as `(`, its canonical VIBON text, and `)`, joined
    /// by `.` with no space. `None` when the token is no atom. This is the
    /// one reading of an atom's value: every consumer of the value reads it
    /// here.
    #[must_use]
    pub fn canonical(&self) -> Option<String> {
        read_atom(self.text).map(|atom| atom.canonical)
    }

    /// The parts when every part is a word, as an entity path, a unit name,
    /// and a target name are; `None` when a part is a string or a value, or
    /// the token is no atom.
    #[must_use]
    pub fn words(&self) -> Option<Vec<&'a str>> {
        let parts = self.text.strip_prefix('@')?.split('.').collect::<Vec<_>>();
        parts
            .iter()
            .all(|part| is_identifier(part))
            .then_some(parts)
    }

    /// The comments written inside the atom's value parts, in order, each
    /// without its trailing whitespace. The formatter writes them before the
    /// atom, which it prints as its canonical text.
    #[must_use]
    pub fn comments(&self) -> Vec<&'a str> {
        let text = self.text;
        let mut comments = Vec::new();
        scan_atom(text, 0, |event| {
            if let AtomEvent::Token(token, _) = event
                && token.kind == TokenKind::Comment
            {
                comments.push(token.span.text(text).unwrap_or_default().trim_end());
            }
        });
        comments
    }
}

/// A name as written. A reserved word recovered in a name position is a
/// name too, so that the error does not cascade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ident<'a> {
    text: &'a str,
    span: ByteSpan,
    reserved: bool,
}

impl<'a> Ident<'a> {
    /// The name.
    #[must_use]
    pub const fn text(&self) -> &'a str {
        self.text
    }

    /// The name's bytes.
    #[must_use]
    pub const fn span(&self) -> ByteSpan {
        self.span
    }

    /// Whether the name is a reserved word, recovered.
    #[must_use]
    pub const fn is_reserved(&self) -> bool {
        self.reserved
    }
}

/// `use atom [as identifier enduse]`.
#[derive(Clone, Copy, Debug)]
pub struct Use<'a> {
    construct: Construct<'a>,
    locator: Option<Atom<'a>>,
    alias: Option<Ident<'a>>,
}

impl<'a> Use<'a> {
    fn new(construct: Construct<'a>, text: &'a str) -> Self {
        let locator = construct
            .head()
            .first()
            .and_then(|node| Atom::of(node, text));
        let alias = construct
            .sections()
            .into_iter()
            .find(|section| section.keyword() == "as")
            .and_then(|section| match section.operand().as_slice() {
                [name] => name_of(name, text),
                _ => None,
            });
        Self {
            construct,
            locator,
            alias,
        }
    }

    /// The generic view.
    #[must_use]
    pub const fn construct(&self) -> Construct<'a> {
        self.construct
    }

    /// The locator, when the first token after `use` is an atom.
    #[must_use]
    pub const fn locator(&self) -> Option<Atom<'a>> {
        self.locator
    }

    /// The name after `as`, when one is written.
    #[must_use]
    pub const fn alias(&self) -> Option<Ident<'a>> {
        self.alias
    }

    /// The local name: the alias, or the locator's last part when every part
    /// is a word. A locator with a string or a value part names no entity,
    /// so it derives no name.
    #[must_use]
    pub fn name(&self) -> Option<&'a str> {
        self.alias.map(|alias| alias.text()).or_else(|| {
            self.locator
                .and_then(|locator| locator.words())
                .and_then(|mut words| words.pop())
        })
    }
}

/// The name a leaf spells: an identifier, or a reserved word recovered as a
/// name.
pub(crate) fn name_of<'a>(node: &CstNode, text: &'a str) -> Option<Ident<'a>> {
    let reserved = match node.kind() {
        SyntaxKind::Identifier => false,
        SyntaxKind::ReservedWord => true,
        _ => return None,
    };
    Some(Ident {
        text: node.text(text),
        span: node.span(),
        reserved,
    })
}

/// Checks a top-level `use`: its locator, its one section `as` with its one
/// name, and nothing else. Recovered tokens (`@error` nodes, a missing
/// closer) already have their own diagnostic and are not reported again.
pub(crate) fn check_use(node: &CstNode, text: &str, diagnostics: &mut Vec<Diagnostic>) {
    let Some(construct) = Construct::new(node, text) else {
        return;
    };
    let contents: Vec<&CstNode> = construct
        .contents()
        .iter()
        .filter(|child| !is_trivia(child) && child.kind() != SyntaxKind::Error)
        .collect();
    let mut invalid = false;
    let mut rest = contents.as_slice();
    match rest.split_first() {
        Some((locator, after)) if locator.kind() == SyntaxKind::Atom => rest = after,
        _ => invalid = true,
    }
    let mut seen_as = false;
    for item in rest {
        let Some(section) = Section::new(item, text) else {
            invalid = true;
            continue;
        };
        if section.keyword() != "as" {
            diagnostics.push(Diagnostic::new(
                DiagnosticCode::SyntaxInvalidSection,
                section.span(),
                "a `use` has no section but `as`",
            ));
            continue;
        }
        if std::mem::replace(&mut seen_as, true) {
            // The repeat is `@syntax.duplicateSection`, reported once.
            continue;
        }
        let operand: Vec<&CstNode> = section
            .operand()
            .into_iter()
            .filter(|node| node.kind() != SyntaxKind::Error)
            .collect();
        match operand.as_slice() {
            [name] if name.kind() == SyntaxKind::Identifier => {}
            [name] if name.kind() == SyntaxKind::ReservedWord => {
                diagnostics.push(Diagnostic::new(
                    DiagnosticCode::NameReservedDeclaration,
                    name.span(),
                    "a reserved word cannot be an import name",
                ));
            }
            _ => invalid = true,
        }
    }
    if invalid {
        diagnostics.push(Diagnostic::new(
            DiagnosticCode::SyntaxInvalidForm,
            node.span(),
            "write `use @path` or `use @path as name enduse`",
        ));
    }
}

/// Applies the generic section rules to every construct in `node`, a
/// top-level form: repeated sections, `do` last, the name first, `as`
/// outside a `use`, and an `impl` outside a `type` or `interface`. The walk
/// is iterative.
pub(crate) fn check_sections(
    node: &CstNode,
    text: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(construct) = Construct::new(node, text)
        && construct.keyword() != "use"
    {
        for span in sections_before_name(construct, text) {
            diagnostics.push(Diagnostic::new(
                DiagnosticCode::SyntaxInvalidForm,
                span,
                "a declaration's name comes before its sections",
            ));
        }
    }
    // Each entry: a node, and the keyword of the construct it is directly in.
    let mut stack: Vec<(&CstNode, &str)> = vec![(node, "")];
    while let Some((current, parent)) = stack.pop() {
        if current.kind() == SyntaxKind::Section {
            let mut children = current.children().iter();
            if let Some(keyword) = children.next()
                && parent != "use"
            {
                report_as(keyword, text, diagnostics);
            }
            stack.extend(children.map(|child| (child, "")));
            continue;
        }
        if let Some(construct) = Construct::new(current, text) {
            check_construct(construct, diagnostics);
            let keyword = construct.keyword();
            if keyword == "impl" && !matches!(parent, "type" | "interface") {
                diagnostics.push(Diagnostic::new(
                    DiagnosticCode::SyntaxInvalidForm,
                    construct.span(),
                    "an `impl` is written only directly in a `type` or an `interface`",
                ));
            }
            stack.extend(
                current
                    .children()
                    .iter()
                    .skip(1)
                    .map(|child| (child, keyword)),
            );
            continue;
        }
        if current.kind().is_leaf() {
            report_as(current, text, diagnostics);
        } else {
            stack.extend(current.children().iter().map(|child| (child, "")));
        }
    }
}

/// The spans of the sections of a top-level form written before its name:
/// the sections its contents start with, up to the first item that is not
/// a section. A name written after a section is read into that section's
/// operand, so when the contents hold only sections the name stands before
/// `do`, which comes last, and the sections before `do` are reported. A
/// form whose first section is `do` has no name, a form the grammar does
/// not admit, reported over the construct.
fn sections_before_name(construct: Construct<'_>, text: &str) -> Vec<ByteSpan> {
    let mut leading = Vec::new();
    let mut only_sections = true;
    for child in construct
        .contents()
        .iter()
        .filter(|child| !is_trivia(child))
    {
        match Section::new(child, text) {
            Some(section) => leading.push(section),
            None => {
                only_sections = false;
                break;
            }
        }
    }
    if !only_sections {
        return leading.iter().map(Section::span).collect();
    }
    let before_do: Vec<ByteSpan> = leading
        .iter()
        .take_while(|section| section.keyword() != "do")
        .map(Section::span)
        .collect();
    if before_do.is_empty() && !leading.is_empty() {
        vec![construct.span()]
    } else {
        before_do
    }
}

fn report_as(leaf: &CstNode, text: &str, diagnostics: &mut Vec<Diagnostic>) {
    if leaf.kind() == SyntaxKind::ReservedWord && leaf.text(text) == "as" {
        diagnostics.push(Diagnostic::new(
            DiagnosticCode::SyntaxInvalidForm,
            leaf.span(),
            "`as` is written only in a `use`",
        ));
    }
}

/// Repeated sections, and `do` last in a `fn`, `proc`, or `test`.
pub(crate) fn check_construct(
    construct: Construct<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut seen: Vec<&str> = Vec::new();
    let mut after_do = false;
    let has_body = BODY_CONSTRUCTS.contains(&construct.keyword());
    for section in construct.sections() {
        let keyword = section.keyword();
        if !matches!(keyword,"where"|"requires") && seen.contains(&keyword) {
            diagnostics.push(Diagnostic::new(
                DiagnosticCode::SyntaxDuplicateSection,
                section.keyword_span(),
                "every section occurs at most once",
            ));
            continue;
        }
        seen.push(keyword);
        if has_body && after_do {
            diagnostics.push(Diagnostic::new(
                DiagnosticCode::SyntaxInvalidForm,
                section.span(),
                "`do` and its body come last",
            ));
        }
        after_do |= keyword == "do";
    }
}
