//! `type … endtype`, and the declaration shaping it shares with `interface`,
//! `impl`, and associated types.
//!
//! `docs/spec/01-source-language.md`, "Grammar" and "Declarations":
//!
//! ```text
//! type-decl   = "type", identifier, [ type-params ],
//!               ( "of", type-body | case, { case } ),
//!               { type-item }, "endtype" ;
//! type-body   = "Intrinsic", "(", atom, ")" | type-expr ;
//! case        = "case", identifier, [ record-type ] ;
//! type-item   = given | where | role | visibility | representation | doc
//!             | fn-decl | proc-decl | impl ;
//! ```
//!
//! The construct matcher gives a declaration its generic sections and
//! nested constructs. Shaping reads them again in the declaration's own
//! grammar and builds the nodes of its productions:
//!
//! - the name, then the optional type parameters, come first; a reserved
//!   word or a reserved type head as the name or a parameter is the name,
//!   with `@name.reservedDeclaration` at it;
//! - a section the declaration kind does not admit
//!   ([`super::keyword::ADMISSIBLE_SECTIONS`]) is `@syntax.invalidSection` at
//!   the section, and so are `role` and `Intrinsic` outside the embedded
//!   standard library;
//! - a tag outside its section's closed set is `@syntax.invalidForm` over
//!   the section;
//! - a missing name, a `type` with neither `of` nor `case` or with both, and
//!   tokens that belong to no part are `@syntax.invalidForm` over the
//!   declaration, once; a declaration closed as missing is not checked for
//!   completeness, because its end was never written;
//! - the operand of `where` runs to the next section, case, or member, and
//!   holds the expression constructs written in it (an anonymous `fn`, an
//!   `if`); it is read as a predicate expression and an optional `else`
//!   expression, and anything else in it is `@syntax.invalidForm` over the
//!   section;
//! - a named `fn` or `proc` member is shaped in the callable grammar, as a
//!   member of its declaration kind (an abstract `interface` member with no
//!   `visibility`, an `impl` member with neither a guard nor `visibility`);
//!   an `impl` is shaped in place; any other
//!   nested construct is `@syntax.invalidForm` over it.
//!
//! Cases keep their written order, which is the order of the variants.

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};

use super::callable::{Callable, CallableKind};
use super::construct::is_trivia;
use super::declaration::{Atom, Ident, name_of};
use super::keyword::{STANDARD_LIBRARY_SECTIONS, admissible_sections, tag_set};
use super::section::{Construct, Doc, Given, TagSection, Where};
use super::shape::{CallableRole, Place, shape_callable, shape_where_operand};
use super::types::{
    Head, Role, TypeExpr, entry_count, shape_group, shape_type_list, type_entries,
};
use crate::cst::{CstNode, SyntaxKind};

/// What the reader knows about the module it parses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SourceOptions {
    /// Whether the module is one of the embedded standard-library modules,
    /// where `role`, `Intrinsic`, and external declarations are admitted.
    pub standard_library: bool,
}

/// The kinds of declaration this module shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeclKind {
    Type,
    Interface,
    Impl,
    AssocType,
    AssocChoice,
}

impl DeclKind {
    const fn node_kind(self) -> SyntaxKind {
        match self {
            Self::Type => SyntaxKind::TypeDecl,
            Self::Interface => SyntaxKind::InterfaceDecl,
            Self::Impl => SyntaxKind::Impl,
            Self::AssocType => SyntaxKind::AssocType,
            Self::AssocChoice => SyntaxKind::AssocChoice,
        }
    }

    /// The sections the kind admits; an associated type or choice admits
    /// none.
    fn admits(self, keyword: &str) -> bool {
        let row = match self {
            Self::Type => "type",
            Self::Interface => "interface",
            Self::Impl => "impl",
            Self::AssocType | Self::AssocChoice => return false,
        };
        admissible_sections(row).is_some_and(|sections| sections.contains(&keyword))
    }

    const fn has_name(self) -> bool {
        !matches!(self, Self::Impl)
    }
}

/// One item of a declaration's contents with its sections opened: a section
/// keyword is marked, so that a reserved word recovered as the name is not
/// taken for one.
struct Item {
    node: CstNode,
    section_keyword: bool,
}

/// The part of a declaration being read.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    /// Tokens that belong to no part.
    Stray,
    /// The target of an `impl`.
    Target,
    /// A section, by keyword.
    Section(String),
    /// A `case`.
    Case,
}

/// Whether a nested construct is an expression: `if`, `match`, a `do`
/// block, or an anonymous `fn` or `proc`. An expression construct belongs
/// to the operand it is written in.
fn is_expression_construct(node: &CstNode, text: &str) -> bool {
    let Some(construct) = Construct::new(node, text) else {
        return false;
    };
    match construct.keyword() {
        "if" | "match" | "block" => true,
        "lambda" | "procLambda" => true,
        _ => false,
    }
}

/// Whether a nested `fn` or `proc` is named: its first word is a name.
fn is_named(construct: Construct<'_>) -> bool {
    construct.head().first().is_some_and(|first| {
        matches!(
            first.kind(),
            SyntaxKind::Identifier | SyntaxKind::ReservedWord
        )
    })
}

fn split_trailing_trivia(items: &mut Vec<CstNode>) -> Vec<CstNode> {
    let keep = items
        .iter()
        .rposition(|item| !is_trivia(item))
        .map_or(0, |last| last + 1);
    items.split_off(keep)
}

/// The span from the first to the last node that is not trivia.
fn content_span(items: &[CstNode]) -> Option<ByteSpan> {
    let first = items.iter().find(|item| !is_trivia(item))?;
    let last = items.iter().rev().find(|item| !is_trivia(item))?;
    Some(ByteSpan::new(first.span().start(), last.span().end()))
}

/// The items that are neither trivia nor an earlier recovery.
fn significant(items: &[CstNode]) -> Vec<&CstNode> {
    items
        .iter()
        .filter(|item| !is_trivia(item) && item.kind() != SyntaxKind::Error)
        .collect()
}

/// Reports a reserved word or a reserved type head written as a declared
/// name.
pub(crate) fn report_declared_name(
    node: &CstNode,
    text: &str,
    sink: &mut Vec<Diagnostic>,
) {
    let reserved = node.kind() == SyntaxKind::ReservedWord;
    let head =
        node.kind() == SyntaxKind::Identifier && Head::of(node.text(text)).is_some();
    if reserved || head {
        sink.push(Diagnostic::new(
            DiagnosticCode::NameReservedDeclaration,
            node.span(),
            if reserved {
                "a reserved word cannot be declared"
            } else {
                "a reserved type head cannot be declared"
            },
        ));
    }
}

/// Shapes `(…)` after a declared name as the type parameters: one or more
/// names. Any other content is `@syntax.invalidForm` over the group, kept in
/// an `@error` node; a group closed as missing is kept as written.
pub(crate) fn parameter_clause(
    mut items: Vec<CstNode>,
    text: &str,
    sink: &mut Vec<Diagnostic>,
) -> CstNode {
    let span = content_span(&items).unwrap_or_else(|| ByteSpan::empty_at(0));
    let generic = items.first().is_some_and(|n| n.text(text) == "generic");
    if generic {
        let operands = significant(items.get(1..).unwrap_or_default());
        if let [brace] = operands.as_slice()
            && brace.kind() == SyntaxKind::Brace
        {
            let names = significant(brace.children());
            if names.len() > 2
                && names[1..names.len() - 1].iter().all(|n| {
                    matches!(
                        n.kind(),
                        SyntaxKind::Identifier | SyntaxKind::ReservedWord
                    )
                })
            {
                for name in &names[1..names.len() - 1] {
                    report_declared_name(name, text, sink);
                }
                return CstNode::interior(SyntaxKind::TypeParams, items, span.start());
            }
        }
        sink.push(Diagnostic::new(
            DiagnosticCode::SyntaxInvalidForm,
            span,
            "generic requires a nonempty vector of parameter names",
        ));
        return CstNode::interior(SyntaxKind::Error, items, span.start());
    }
    let tail = items.split_off(1.min(items.len()));
    let list = shape_type_list(tail, false, text, sink);
    if list.entries != 1 || !list.labelled {
        sink.push(Diagnostic::new(
            DiagnosticCode::SyntaxInvalidForm,
            span,
            "a bound is written where T: Interface",
        ));
    }
    items.extend(list.nodes);
    CstNode::interior(SyntaxKind::Given, items, span.start())
}

/// Whether a generic associated type or choice has its one shape:
/// `type Name endtype`, or `type Name of T endtype` with one type.
fn assoc_fits(kind: DeclKind, children: &[CstNode], text: &str) -> bool {
    let contents = children.get(1..).unwrap_or_default();
    let items = significant(contents);
    let is_name = |node: &&CstNode| {
        matches!(
            node.kind(),
            SyntaxKind::Identifier | SyntaxKind::ReservedWord
        )
    };
    match (kind, items.as_slice()) {
        (DeclKind::AssocType, [name]) => is_name(name),
        (DeclKind::AssocChoice, [name, section]) => {
            let operand = section.children().get(1..).unwrap_or_default();
            let (count, labelled) = entry_count(operand, text);
            is_name(name)
                && section.kind() == SyntaxKind::Section
                && section
                    .children()
                    .first()
                    .is_some_and(|keyword| keyword.text(text) == "=")
                && count == 1
                && !labelled
        }
        _ => false,
    }
}

/// Shapes a generic declaration construct as a declaration of `kind`.
pub(crate) fn shape_declaration(
    mut node: CstNode,
    kind: DeclKind,
    options: SourceOptions,
    text: &str,
    sink: &mut Vec<Diagnostic>,
) -> CstNode {
    let span = node.span();
    let mut children = node.take_children();
    if matches!(kind, DeclKind::AssocType | DeclKind::AssocChoice)
        && !assoc_fits(kind, &children, text)
    {
        sink.push(Diagnostic::new(
            DiagnosticCode::SyntaxInvalidForm,
            span,
            if kind == DeclKind::AssocType {
                "an associated type is `type Name endtype`, with no body and no items"
            } else {
                "an associated type is chosen with `type Name of Type endtype`"
            },
        ));
        return CstNode::interior(SyntaxKind::Error, children, span.start());
    }
    let closed = children.last().is_some_and(|child| {
        child.kind() == SyntaxKind::Missing
            || matches!(child.text(text), "endtype" | "endinterface" | "endimpl")
    });
    let closer = if closed { children.pop() } else { None };
    let recovered = closer
        .as_ref()
        .is_some_and(|closer| closer.kind() == SyntaxKind::Missing);
    let mut rest = children.into_iter();
    let opener = rest.next();
    let mut stream = Vec::new();
    for mut child in rest {
        if child.kind() == SyntaxKind::Section {
            let mut parts = child.take_children().into_iter();
            if let Some(keyword) = parts.next() {
                stream.push(Item {
                    node: keyword,
                    section_keyword: true,
                });
            }
            stream.extend(parts.map(|node| Item {
                node,
                section_keyword: false,
            }));
        } else {
            stream.push(Item {
                node: child,
                section_keyword: false,
            });
        }
    }
    let mut shaper = Shaper {
        kind,
        options,
        text,
        sink,
        out: Vec::new(),
        malformed: false,
        has_of: false,
        has_case: false,
    };
    shaper.read(stream);
    if kind == DeclKind::Type && shaper.has_of == shaper.has_case {
        shaper.malformed = true;
    }
    if shaper.malformed && !recovered {
        shaper.sink.push(Diagnostic::new(
            DiagnosticCode::SyntaxInvalidForm,
            span,
            match kind {
                DeclKind::Type => {
                    "a type is `type Name [params]`, then `of` and one type or one or more cases, then its items"
                }
                DeclKind::Interface => {
                    "an interface is `interface Name [params]` and its items"
                }
                DeclKind::Impl => "an `impl` names one type and holds its choices and members",
                DeclKind::AssocType | DeclKind::AssocChoice => {
                    "an associated type has one shape"
                }
            },
        ));
    }
    let mut out: Vec<CstNode> = opener.into_iter().collect();
    out.append(&mut shaper.out);
    out.extend(closer);
    CstNode::interior(kind.node_kind(), out, span.start())
}

struct Shaper<'s, 't> {
    kind: DeclKind,
    options: SourceOptions,
    text: &'t str,
    sink: &'s mut Vec<Diagnostic>,
    out: Vec<CstNode>,
    malformed: bool,
    has_of: bool,
    has_case: bool,
}

impl Shaper<'_, '_> {
    /// Whether `item` starts a new part. An expression construct belongs to
    /// the operand of a `where`; anywhere else it is a nested construct.
    fn is_starter(&self, item: &Item, part: &Part) -> bool {
        let node = &item.node;
        if item.section_keyword {
            return true;
        }
        node.kind() == SyntaxKind::Construct
            && (!matches!(part, Part::Section(keyword) if keyword == "invariant")
                || !is_expression_construct(node, self.text))
    }

    fn read(&mut self, stream: Vec<Item>) {
        let mut items = stream.into_iter().peekable();
        while let Some(item) = items.next_if(|item| is_trivia(&item.node)) {
            self.out.push(item.node);
        }
        if self.kind.has_name() {
            let named = items.peek().is_some_and(|item| {
                !item.section_keyword
                    && matches!(
                        item.node.kind(),
                        SyntaxKind::Identifier | SyntaxKind::ReservedWord
                    )
            });
            if let Some(item) = items.next_if(|_| named) {
                if self.kind != DeclKind::AssocChoice {
                    report_declared_name(&item.node, self.text, self.sink);
                }
                self.out.push(item.node);
                while let Some(item) = items.next_if(|item| is_trivia(&item.node)) {
                    self.out.push(item.node);
                }
            } else {
                self.malformed = true;
            }
        }
        let mut part = if self.kind == DeclKind::Impl {
            Part::Target
        } else {
            Part::Stray
        };
        let mut current: Vec<CstNode> = Vec::new();
        let mut body = false;
        for item in items {
            if item.node.kind() == SyntaxKind::ReservedWord
                && item.node.text(self.text) == "do"
            {
                self.finish(&part, std::mem::take(&mut current));
                if body {
                    self.malformed = true;
                }
                body = true;
                self.out.push(item.node);
                part = Part::Stray;
                continue;
            }
            if !self.is_starter(&item, &part) {
                current.push(item.node);
                continue;
            }
            self.finish(&part, std::mem::take(&mut current));
            let node = item.node;
            if item.section_keyword {
                part = Part::Section(node.text(self.text).to_owned());
                current.push(node);
            } else if node.kind() == SyntaxKind::Construct {
                if !body {
                    self.malformed = true;
                }
                self.nested(node);
                part = Part::Stray;
            } else {
                part = Part::Case;
                current.push(node);
            }
        }
        self.finish(&part, current);
    }

    /// Ends the part being read with its items; its trailing trivia stays in
    /// the declaration, after the part's node.
    fn finish(&mut self, part: &Part, mut items: Vec<CstNode>) {
        let trivia = split_trailing_trivia(&mut items);
        match part {
            Part::Stray => self.stray(items),
            Part::Target => {
                let list = shape_type_list(items, false, self.text, self.sink);
                if list.entries != 1 || list.labelled {
                    self.malformed = true;
                }
                self.out.extend(list.nodes);
            }
            Part::Section(keyword) => self.section(keyword, items),
            Part::Case => {
                self.malformed = true;
                self.error(items);
            }
        }
        self.out.extend(trivia);
    }

    /// Tokens that belong to no part: one `@error` node, and the declaration
    /// is malformed unless they are all earlier recoveries.
    fn stray(&mut self, items: Vec<CstNode>) {
        let Some(span) = content_span(&items) else {
            self.out.extend(items);
            return;
        };
        if significant(&items).is_empty() {
            self.out.extend(items);
            return;
        }
        self.malformed = true;
        let mut items = items;
        let leading: Vec<CstNode> = {
            let keep = items.iter().position(|item| !is_trivia(item)).unwrap_or(0);
            let rest = items.split_off(keep);
            std::mem::replace(&mut items, rest)
        };
        self.out.extend(leading);
        self.out
            .push(CstNode::interior(SyntaxKind::Error, items, span.start()));
    }

    fn error(&mut self, items: Vec<CstNode>) {
        let at = items.first().map_or(0, |item| item.span().start());
        self.out
            .push(CstNode::interior(SyntaxKind::Error, items, at));
    }

    fn section(&mut self, keyword: &str, mut items: Vec<CstNode>) {
        let span = content_span(&items).unwrap_or_else(|| ByteSpan::empty_at(0));
        if keyword == "as" {
            // `as` outside a `use` is already `@syntax.invalidForm` at the `as`.
            self.error(items);
            return;
        }
        if keyword == "=" && matches!(self.kind, DeclKind::Type | DeclKind::AssocChoice)
        {
            self.body(items);
            return;
        }
        if !self.kind.admits(keyword)
            || (STANDARD_LIBRARY_SECTIONS.contains(&keyword)
                && !self.options.standard_library)
        {
            self.sink.push(Diagnostic::new(
                DiagnosticCode::SyntaxInvalidSection,
                span,
                if self.kind.admits(keyword) {
                    "this section is admitted only in the embedded standard library"
                } else {
                    "this declaration kind does not admit this section"
                },
            ));
            self.error(items);
            return;
        }
        let text = self.text;
        let operand: Vec<(SyntaxKind, &str)> =
            significant(items.get(1..).unwrap_or_default())
                .into_iter()
                .map(|node| (node.kind(), node.text(text)))
                .collect();
        let invalid = |message: &str| {
            Diagnostic::new(DiagnosticCode::SyntaxInvalidForm, span, message)
        };
        let kind = match keyword {
            "generic" | "where" => {
                self.out.push(parameter_clause(items, text, self.sink));
                return;
            }
            "invariant" => {
                if operand.is_empty() {
                    self.sink
                        .push(invalid("an `invariant` section has a predicate"));
                } else {
                    let rest = items.split_off(1);
                    let (shaped, malformed) =
                        shape_where_operand(rest, text, self.sink);
                    items.extend(shaped);
                    if malformed {
                        self.sink.push(invalid(
                            "an `invariant` section is one predicate expression and an optional `else` expression",
                        ));
                    }
                }
                SyntaxKind::Where
            }
            "doc" => {
                if !matches!(operand.as_slice(), [(SyntaxKind::DocString, _)]) {
                    self.sink.push(invalid("a `doc` section is one doc string"));
                }
                SyntaxKind::Doc
            }
            _ => {
                let tags = tag_set(keyword).unwrap_or_default();
                let fits = matches!(operand.as_slice(),
                    [(SyntaxKind::Atom, tag)] if tags.contains(tag));
                if !fits {
                    self.sink.push(invalid(
                        "the operand is one atom of this section's closed tag set",
                    ));
                }
                match keyword {
                    "visibility" => SyntaxKind::Visibility,
                    "representation" => SyntaxKind::Representation,
                    _ => SyntaxKind::Role,
                }
            }
        };
        self.out.push(CstNode::interior(kind, items, span.start()));
    }

    /// The operand of `of`: one type body, written inline in the
    /// declaration.
    fn body(&mut self, mut items: Vec<CstNode>) {
        if significant(&items)
            .get(1)
            .is_some_and(|n| n.text(self.text) == "enum")
        {
            self.enum_body(items);
            return;
        }
        let repeated = std::mem::replace(&mut self.has_of, true);
        let operand = items.split_off(1.min(items.len()));
        self.out.append(&mut items);
        let body = self.kind == DeclKind::Type;
        let list = shape_type_list(operand, body, self.text, self.sink);
        if !repeated && (list.entries != 1 || list.labelled) {
            self.malformed = true;
        }
        if let Some(intrinsic) = list.intrinsic
            && !self.options.standard_library
        {
            self.sink.push(Diagnostic::new(
                DiagnosticCode::SyntaxInvalidSection,
                intrinsic,
                "`Intrinsic` is admitted only in the embedded standard library",
            ));
        }
        self.out.extend(list.nodes);
    }

    /// The operand of enum is a single record of alternative types.
    fn enum_body(&mut self, items: Vec<CstNode>) {
        if self.has_case || self.has_of {
            self.malformed = true;
        }
        self.has_case = true;
        let mut found = false;
        for mut item in items {
            if item.kind() != SyntaxKind::Brace || found {
                if !is_trivia(&item) && !matches!(item.text(self.text), "=" | "enum") {
                    self.malformed = true;
                }
                self.out.push(item);
                continue;
            }
            found = true;
            let mut children = item.take_children();
            let close = children.pop();
            let mut entries = children.into_iter().peekable();
            self.out.extend(entries.next());
            let mut count = 0;
            while let Some(name) = entries.next() {
                if is_trivia(&name) {
                    self.out.push(name);
                    continue;
                }
                if !matches!(
                    name.kind(),
                    SyntaxKind::Identifier | SyntaxKind::ReservedWord
                ) {
                    self.malformed = true;
                }
                report_declared_name(&name, self.text, self.sink);
                let at = name.span().start();
                let mut case = vec![name];
                while let Some(n) = entries.next_if(is_trivia) {
                    case.push(n);
                }
                if let Some(colon) = entries.next_if(|n| n.text(self.text) == ":") {
                    case.push(colon);
                } else {
                    self.malformed = true;
                }
                while let Some(n) = entries.next_if(is_trivia) {
                    case.push(n);
                }
                if let Some(payload) = entries.next() {
                    let sum = payload.text(self.text) == "enum";
                    let mut nodes = vec![payload];
                    if sum {
                        while let Some(n) = entries.next_if(is_trivia) {
                            nodes.push(n);
                        }
                        nodes.extend(entries.next());
                    }
                    while entries.peek().is_some_and(|n| n.text(self.text) == ".") {
                        nodes.extend(entries.next());
                        nodes.extend(entries.next());
                    }
                    if nodes.len() == 1
                        && nodes.first().is_some_and(|n| {
                            n.kind() == SyntaxKind::Brace
                                && n.children().iter().any(|c| c.text(self.text) == ":")
                        })
                    {
                        if let Some(record) = nodes.pop() {
                            case.extend(shape_group(
                                record,
                                Role::Record,
                                self.text,
                                self.sink,
                            ));
                        }
                    } else {
                        let list = shape_type_list(nodes, false, self.text, self.sink);
                        if list.entries != 1 || list.labelled {
                            self.malformed = true;
                        }
                        case.extend(list.nodes);
                    }
                } else {
                    self.malformed = true;
                }
                self.out.push(CstNode::interior(SyntaxKind::Case, case, at));
                count += 1;
            }
            if count == 0 {
                self.malformed = true;
            }
            self.out.extend(close);
        }
        if !found {
            self.malformed = true;
        }
    }

    /// A construct nested directly in the declaration.
    fn nested(&mut self, node: CstNode) {
        let (keyword, named) = Construct::new(&node, self.text)
            .map_or(("", false), |construct| {
                (construct.keyword(), is_named(construct))
            });
        let kind = match (self.kind, keyword) {
            (_, "fn" | "proc") if named => {
                let place = match self.kind {
                    DeclKind::Interface => Place::InterfaceMember,
                    DeclKind::Impl => Place::ImplMember,
                    _ => Place::TypeMember,
                };
                let role = CallableRole {
                    kind: if keyword == "fn" {
                        CallableKind::Fn
                    } else {
                        CallableKind::Proc
                    },
                    place,
                    standard_library: self.options.standard_library,
                };
                let shaped = shape_callable(node, role, self.text, self.sink);
                self.out.push(shaped);
                return;
            }
            (DeclKind::Interface | DeclKind::Impl, "let") => {
                self.out.extend(super::shape::associated(
                    node,
                    self.kind == DeclKind::Impl,
                    self.text,
                    self.sink,
                ));
                return;
            }
            (DeclKind::Type | DeclKind::Interface, "impl") => DeclKind::Impl,
            (DeclKind::Interface, "type") => DeclKind::AssocType,
            (DeclKind::Impl, "type") => DeclKind::AssocChoice,
            (DeclKind::Impl, "impl") => {
                // An `impl` outside a `type` or `interface` is reported by the
                // generic section rules.
                let mut node = node;
                let at = node.span().start();
                let children = node.take_children();
                self.out
                    .push(CstNode::interior(SyntaxKind::Error, children, at));
                return;
            }
            _ => {
                self.sink.push(Diagnostic::new(
                    DiagnosticCode::SyntaxInvalidForm,
                    node.span(),
                    "this declaration kind does not admit this construct",
                ));
                let mut node = node;
                let at = node.span().start();
                let children = node.take_children();
                self.out
                    .push(CstNode::interior(SyntaxKind::Error, children, at));
                return;
            }
        };
        let shaped = shape_declaration(node, kind, self.options, self.text, self.sink);
        self.out.push(shaped);
    }
}

/// The children of a declaration node between its opener and its closer.
fn contents(node: &CstNode) -> &[CstNode] {
    let children = node.children();
    if matches!(
        node.kind(),
        SyntaxKind::TypeDecl
            | SyntaxKind::InterfaceDecl
            | SyntaxKind::Impl
            | SyntaxKind::AssocChoice
            | SyntaxKind::AssocType
    ) && children.last().is_some_and(|n| {
        !matches!(n.kind(), SyntaxKind::ReservedWord | SyntaxKind::Missing)
    }) {
        return children.get(1..).unwrap_or_default();
    }
    children
        .get(1..children.len().saturating_sub(1))
        .unwrap_or_default()
}

/// The declared name: the first child after the opener, when it is a name.
pub(crate) fn declared_name<'a>(node: &'a CstNode, text: &'a str) -> Option<Ident<'a>> {
    contents(node)
        .iter()
        .find(|child| !is_trivia(child))
        .and_then(|first| name_of(first, text))
}

/// The declared type parameters.
pub(crate) fn declared_params<'a>(node: &'a CstNode, text: &'a str) -> Vec<Ident<'a>> {
    contents(node)
        .iter()
        .find(|child| child.kind() == SyntaxKind::TypeParams)
        .map(|params| {
            params
                .children()
                .iter()
                .find(|n| n.kind() == SyntaxKind::Brace)
                .map(CstNode::children)
                .unwrap_or_default()
                .iter()
                .filter_map(|child| name_of(child, text))
                .collect()
        })
        .unwrap_or_default()
}

/// The first child of `kind`.
pub(crate) fn child_of_kind(node: &CstNode, kind: SyntaxKind) -> Option<&CstNode> {
    contents(node).iter().find(|child| child.kind() == kind)
}

/// Every child of `kind`, in written order.
pub(crate) fn children_of_kind(node: &CstNode, kind: SyntaxKind) -> Vec<&CstNode> {
    contents(node)
        .iter()
        .filter(|child| child.kind() == kind)
        .collect()
}

/// The named `fn` and `proc` members, in written order.
pub(crate) fn members<'a>(node: &'a CstNode, text: &'a str) -> Vec<Callable<'a>> {
    contents(node)
        .iter()
        .filter_map(|child| Callable::new(child, text))
        .collect()
}

/// The type written after `of`, inline in a declaration.
pub(crate) fn of_operand<'a>(node: &'a CstNode, text: &'a str) -> Option<TypeExpr<'a>> {
    let items = contents(node);
    let at = items.iter().position(|child| {
        child.kind() == SyntaxKind::Punctuation && child.text(text) == "="
    })?;
    let rest = items.get(at + 1..).unwrap_or_default();
    let end = rest
        .iter()
        .position(|child| {
            !is_trivia(child)
                && !matches!(
                    child.kind(),
                    SyntaxKind::Path
                        | SyntaxKind::Paren
                        | SyntaxKind::Brace
                        | SyntaxKind::RecordType
                        | SyntaxKind::Identifier
                        | SyntaxKind::Atom
                )
        })
        .unwrap_or(rest.len());
    type_entries(rest.get(..end).unwrap_or_default(), text)
        .into_iter()
        .next()
        .map(|(_, entry)| entry)
}

/// `type … endtype`.
#[derive(Clone, Copy, Debug)]
pub struct TypeDecl<'a> {
    node: &'a CstNode,
    text: &'a str,
}

/// What a `type` declares.
#[derive(Clone, Debug)]
pub enum TypeBody<'a> {
    /// `of T`: a wrapper, a declared tuple, or a declared record.
    Of(TypeExpr<'a>),
    /// `of Intrinsic(@tag)`, in the embedded standard library.
    Intrinsic(Atom<'a>),
    /// One or more cases: a variant type, the cases in written order.
    Cases(Vec<Case<'a>>),
}

impl<'a> TypeDecl<'a> {
    /// The view of a `@typeDecl` node of the document `text`.
    #[must_use]
    pub fn new(node: &'a CstNode, text: &'a str) -> Option<Self> {
        (node.kind() == SyntaxKind::TypeDecl).then_some(Self { node, text })
    }

    /// The node.
    #[must_use]
    pub const fn node(&self) -> &'a CstNode {
        self.node
    }

    /// The generic construct view.
    #[must_use]
    pub fn construct(&self) -> Construct<'a> {
        Construct::of_declaration(self.node, self.text)
    }

    /// The name.
    #[must_use]
    pub fn name(&self) -> Option<Ident<'a>> {
        declared_name(self.node, self.text)
    }

    /// The type parameters, in written order.
    #[must_use]
    pub fn params(&self) -> Vec<Ident<'a>> {
        declared_params(self.node, self.text)
    }

    /// The body: the type after `of`, the intrinsic tag, or the cases.
    #[must_use]
    pub fn body(&self) -> Option<TypeBody<'a>> {
        let cases = self.cases();
        if !cases.is_empty() {
            return Some(TypeBody::Cases(cases));
        }
        let items = contents(self.node);
        let at = items.iter().position(|child| {
            child.kind() == SyntaxKind::Punctuation && child.text(self.text) == "="
        })?;
        let rest = items.get(at + 1..).unwrap_or_default();
        let mut significant = rest.iter().filter(|child| !is_trivia(child));
        if let Some(paren) = significant.next()
            && paren.kind() == SyntaxKind::Paren
            && contents(paren)
                .iter()
                .find(|n| !is_trivia(n))
                .is_some_and(|n| n.text(self.text) == "Intrinsic")
        {
            return contents(paren)
                .iter()
                .find_map(|child| Atom::of(child, self.text))
                .map(TypeBody::Intrinsic);
        }
        of_operand(self.node, self.text).map(TypeBody::Of)
    }

    /// The cases, in written order.
    #[must_use]
    pub fn cases(&self) -> Vec<Case<'a>> {
        children_of_kind(self.node, SyntaxKind::Case)
            .into_iter()
            .map(|node| Case {
                node,
                text: self.text,
            })
            .collect()
    }

    /// The `given` section.
    #[must_use]
    pub fn given(&self) -> Option<Given<'a>> {
        Given::new(self.node, self.text)
    }

    /// The `where` section.
    #[must_use]
    pub fn invariant(&self) -> Option<Where<'a>> {
        child_of_kind(self.node, SyntaxKind::Where)
            .and_then(|node| Where::new(node, self.text))
    }

    /// The `visibility` section.
    #[must_use]
    pub fn visibility(&self) -> Option<TagSection<'a>> {
        child_of_kind(self.node, SyntaxKind::Visibility)
            .and_then(|node| TagSection::new(node, self.text))
    }

    /// The `representation` section.
    #[must_use]
    pub fn representation(&self) -> Option<TagSection<'a>> {
        child_of_kind(self.node, SyntaxKind::Representation)
            .and_then(|node| TagSection::new(node, self.text))
    }

    /// The `role` section.
    #[must_use]
    pub fn role(&self) -> Option<TagSection<'a>> {
        child_of_kind(self.node, SyntaxKind::Role)
            .and_then(|node| TagSection::new(node, self.text))
    }

    /// The `doc` section.
    #[must_use]
    pub fn doc(&self) -> Option<Doc<'a>> {
        child_of_kind(self.node, SyntaxKind::Doc)
            .and_then(|node| Doc::new(node, self.text))
    }

    /// The named `fn` and `proc` members, in written order.
    #[must_use]
    pub fn members(&self) -> Vec<Callable<'a>> {
        members(self.node, self.text)
    }

    /// The `impl` blocks, in written order.
    #[must_use]
    pub fn impls(&self) -> Vec<super::impl_block::Impl<'a>> {
        children_of_kind(self.node, SyntaxKind::Impl)
            .into_iter()
            .filter_map(|node| super::impl_block::Impl::new(node, self.text))
            .collect()
    }
}

/// `case name [record-type]`: one alternative of a variant type.
#[derive(Clone, Copy, Debug)]
pub struct Case<'a> {
    node: &'a CstNode,
    text: &'a str,
}

impl<'a> Case<'a> {
    /// The `@case` node.
    #[must_use]
    pub const fn node(&self) -> &'a CstNode {
        self.node
    }

    /// The case's name.
    #[must_use]
    pub fn name(&self) -> Option<Ident<'a>> {
        self.node
            .children()
            .iter()
            .find(|child| !is_trivia(child))
            .and_then(|name| name_of(name, self.text))
    }

    /// The written payload controls arity even after generic substitution.
    /// A bare empty brace has no slot and a record has named slots.
    #[must_use]
    pub fn positional(&self) -> Option<TypeExpr<'a>> {
        let children = self.node.children();
        let colon = children
            .iter()
            .position(|node| node.text(self.text) == ":")?;
        let nodes = children.get(colon + 1..)?;
        let head = nodes.iter().find(|n| !is_trivia(n))?;
        if head.kind() == SyntaxKind::RecordType
            || (head.kind() == SyntaxKind::Brace
                && contents(head).iter().all(is_trivia))
        {
            return None;
        }
        type_entries(nodes, self.text)
            .into_iter()
            .next()
            .map(|(_, ty)| ty)
    }

    /// The named fields, in written order, or `None` for a case without
    /// fields.
    #[must_use]
    pub fn fields(&self) -> Option<Vec<(Ident<'a>, TypeExpr<'a>)>> {
        let record = self
            .node
            .children()
            .iter()
            .find(|child| child.kind() == SyntaxKind::RecordType)?;
        Some(
            type_entries(contents(record), self.text)
                .into_iter()
                .filter_map(|(label, entry)| Some((label?, entry)))
                .collect(),
        )
    }
}
