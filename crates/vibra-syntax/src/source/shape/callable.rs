//! Shaping named and anonymous callable signatures and test parameter vectors.

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};

use super::{
    Item, Level, Role, Slot, as_error, construct_keyword, error_node, flatten,
    region_span, run,
};
use crate::cst::{CstNode, SyntaxKind};
use crate::source::callable::CallableKind;
use crate::source::construct::is_trivia;
use crate::source::keyword::{
    IMPLEMENTATION_MEMBER_EXCLUDED, INTERFACE_MEMBER_EXCLUDED,
    STANDARD_LIBRARY_SECTIONS, admissible_sections,
};
use crate::source::type_decl::{parameter_clause, report_declared_name};
use crate::source::types::{Role as TypeRole, shape_group};

/// Where a `fn` or `proc` is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// A top-level form.
    TopLevel,
    /// A member of a `type`.
    TypeMember,
    /// A member of an `interface`, abstract when it has no `do`, which
    /// declares no `visibility`.
    InterfaceMember,
    /// A member of an `impl`, which declares neither a guard nor
    /// `visibility`.
    ImplMember,
    /// An anonymous `fn` or `proc` in expression position.
    Anonymous,
}

/// The grammar a `fn` or `proc` is read in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CallableRole {
    /// `fn` or `proc`.
    pub(crate) kind: CallableKind,
    /// Where it is written.
    pub(crate) place: Place,
    /// Whether the module is an embedded standard-library module.
    pub(crate) standard_library: bool,
}

impl CallableRole {
    /// An anonymous `fn` or `proc`.
    pub(crate) const fn anonymous(kind: CallableKind) -> Self {
        Self {
            kind,
            place: Place::Anonymous,
            standard_library: false,
        }
    }

    /// The row of the admissibility table.
    const fn row(self) -> &'static str {
        match (self.kind, self.place) {
            (CallableKind::Fn, Place::Anonymous) => "anonFn",
            (CallableKind::Proc, Place::Anonymous) => "anonProc",
            (CallableKind::Fn, _) => "fn",
            (CallableKind::Proc, _) => "proc",
        }
    }

    const fn node_kind(self) -> SyntaxKind {
        match (self.kind, self.place) {
            (CallableKind::Fn, Place::Anonymous) => SyntaxKind::AnonFn,
            (CallableKind::Proc, Place::Anonymous) => SyntaxKind::AnonProc,
            (CallableKind::Fn, _) => SyntaxKind::FnDecl,
            (CallableKind::Proc, _) => SyntaxKind::ProcDecl,
        }
    }
}

/// The form being read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    /// A `fn` or `proc`.
    Callable(CallableRole),
    /// A `test`.
    Test,
}

impl Form {
    const fn node_kind(self) -> SyntaxKind {
        match self {
            Self::Callable(role) => role.node_kind(),
            Self::Test => SyntaxKind::Test,
        }
    }

    const fn row(self) -> &'static str {
        match self {
            Self::Callable(role) => role.row(),
            Self::Test => "test",
        }
    }

    const fn standard_library(self) -> bool {
        match self {
            Self::Callable(role) => role.standard_library,
            Self::Test => false,
        }
    }

    const fn place(self) -> Place {
        match self {
            Self::Callable(role) => role.place,
            Self::Test => Place::TopLevel,
        }
    }

    const fn message(self) -> &'static str {
        match self {
            Self::Callable(CallableRole {
                place: Place::Anonymous,
                ..
            }) => {
                "an anonymous callable is `lambda` or `procLambda`, optional type parameters, a signature `{parameters} result: Type`, its guards, and `do` and a body"
            }
            Self::Callable(CallableRole {
                kind: CallableKind::Fn,
                ..
            }) => {
                "a `fn` is `fn name`, optional type parameters, a signature `{parameters} result: Type`, its sections, and `do` and a body"
            }
            Self::Callable(_) => {
                "a `proc` is `proc name`, optional type parameters, a signature `{parameters} result: Type`, its sections, and `do` and a body"
            }
            Self::Test => {
                "a test is `test \"name\"`, a vector with zero or one parameter, an optional `performs`, and `do` and a body"
            }
        }
    }
}

/// What the sections of one form said.
#[derive(Default)]
struct Parts<'t> {
    seen: Vec<&'t str>,
    returns: bool,
    body: bool,
    /// Whether an `external` section was written.
    writes_external: bool,
    /// Whether an `external` section was accepted: written in the standard
    /// library.
    external: bool,
    /// Whether a `symbol` section was accepted.
    symbol: bool,
    /// A test's `takes` section: its span, from the keyword to the end of
    /// its parameters, and whether it is exactly one bare-name parameter.
    test_takes: Option<(ByteSpan, bool)>,
    /// Whether the form was already reported `@syntax.invalidForm` over its
    /// span by the generic section rules.
    reported: bool,
    after_do: bool,
    runtime_requires: bool,
}

/// Whether a node is a group or a construct closed as missing.
fn closed_as_missing(node: &CstNode) -> bool {
    !node.kind().is_leaf()
        && node
            .children()
            .last()
            .is_some_and(|last| last.kind() == SyntaxKind::Missing)
}

/// Whether a parameter brace before shaping is exactly one bare-name
/// parameter: a name, `:`, and a type, with no other `:` at its top level.
fn one_bare_param(brace: &CstNode, text: &str) -> bool {
    let entries = crate::source::expr::group_entries(brace);
    let mark = |child: &CstNode| {
        child.kind() == SyntaxKind::Punctuation && child.text(text) == ":"
    };
    matches!(entries.as_slice(), [name, colon, _, ..]
        if name.kind() == SyntaxKind::Identifier && mark(colon))
        && entries.iter().filter(|child| mark(child)).count() == 1
}

/// Reads one `fn`, `proc`, or `test` construct in `form`: the kind it takes,
/// its slots, and where it is.
pub(super) fn visit_form(
    mut children: Vec<CstNode>,
    span: ByteSpan,
    form: Form,
    recovered: bool,
    text: &str,
    sink: &mut Vec<Diagnostic>,
) -> (SyntaxKind, Vec<Slot>, usize) {
    let short = children.last().is_some_and(|n| {
        n.kind() != SyntaxKind::Missing
            && !matches!(
                n.text(text),
                "endfn" | "endproc" | "endtest" | "endlambda" | "endprocLambda"
            )
    });
    let closer = if short { None } else { children.pop() };
    let mut rest = children.into_iter();
    let opener = rest.next();
    let start = opener
        .as_ref()
        .map_or(span.start(), |node| node.span().end());
    let items = flatten(rest.collect());
    let inner_recovered = items.iter().any(|item| closed_as_missing(&item.node));
    let writes_external = items
        .iter()
        .any(|item| item.keyword && item.node.text(text) == "external");
    let mut level = Level::new(items, text, start);
    let mut slots: Vec<Slot> = opener.into_iter().map(Slot::Ready).collect();
    let mut parts = Parts {
        writes_external,
        ..Parts::default()
    };
    level.form_head(&mut slots, form, &mut parts);
    level.form_sections(&mut slots, form, &mut parts);
    level.rest(&mut slots);
    let closer_span = closer
        .as_ref()
        .filter(|closer| closer.kind() != SyntaxKind::Missing)
        .map(CstNode::span);
    slots.extend(closer.map(Slot::Ready));
    sink.append(&mut level.diagnostics);
    if recovered || inner_recovered {
        return (form.node_kind(), slots, span.start());
    }
    let mut incomplete =
        level.malformed || (short && form.place() != Place::InterfaceMember);
    match form {
        Form::Callable(_) => {
            incomplete |= !parts.returns;
            if parts.external {
                incomplete |= !parts.symbol || parts.body;
            } else {
                incomplete |= parts.symbol;
            }
        }
        Form::Test => {
            incomplete |= !parts.body;
            if let Some((section, false)) = parts.test_takes {
                sink.push(Diagnostic::new(
                    DiagnosticCode::SyntaxInvalidForm,
                    section,
                    "a test vector admits at most one bare-name parameter, such as \
                     `{world: TestWorld}`",
                ));
            }
        }
    }
    if incomplete && !parts.reported {
        sink.push(Diagnostic::new(
            DiagnosticCode::SyntaxInvalidForm,
            span,
            form.message(),
        ));
    }
    let abstract_member = form.place() == Place::InterfaceMember;
    if matches!(form, Form::Callable(_))
        && !parts.body
        && !abstract_member
        && !parts.writes_external
        && let Some(closer) = closer_span
    {
        sink.push(Diagnostic::new(
            DiagnosticCode::SyntaxInvalidForm,
            closer,
            "a `fn` or `proc` has `do` and a body unless it is an abstract interface member or an external definition",
        ));
    }
    (form.node_kind(), slots, span.start())
}

impl<'t> Level<'t> {
    /// The next significant item, when it is an operand item of `section`.
    fn peek_in(&self, section: Option<usize>) -> Option<&Item> {
        self.peek_sig()
            .filter(|item| !item.keyword && item.section == section)
    }

    /// The name of a named form, or the string of a `test`, then the type
    /// parameters of a `fn` or `proc`.
    fn form_head(&mut self, out: &mut Vec<Slot>, form: Form, parts: &mut Parts<'t>) {
        let first_is_section = self.peek_sig().is_some_and(|item| item.keyword);
        let named = match form {
            Form::Callable(role) if role.place == Place::Anonymous => true,
            Form::Callable(_) => self.peek_in(None).is_some_and(|item| {
                matches!(
                    item.node.kind(),
                    SyntaxKind::Identifier | SyntaxKind::ReservedWord
                )
            }),
            Form::Test => self
                .peek_in(None)
                .is_some_and(|item| item.node.kind() == SyntaxKind::String),
        };
        let anonymous = form.place() == Place::Anonymous;
        if named && !anonymous {
            self.trivia(out);
            if let Some(name) = self.bump() {
                if form != Form::Test {
                    report_declared_name(&name, self.text, &mut self.diagnostics);
                }
                out.push(Slot::Ready(name));
            }
        } else if !named {
            // A section before the name is reported by the generic section
            // rules, over the whole form.
            if first_is_section && form.place() == Place::TopLevel {
                parts.reported = true;
            } else {
                self.malformed = true;
            }
        }
        self.trivia(out);
        let Some(brace) = self
            .peek_in(None)
            .filter(|i| i.node.kind() == SyntaxKind::Brace)
        else {
            self.malformed = true;
            return;
        };
        let span = brace.node.span();
        if form == Form::Test {
            let entries = crate::source::expr::group_entries(&brace.node);
            let valid = entries.is_empty()
                || (one_bare_param(&brace.node, self.text)
                    && !entries.iter().any(|n| n.text(self.text) == "="));
            parts.test_takes = Some((span, valid));
            if let Some(node) = self.bump() {
                out.push(Slot::Visit(node, Role::Params));
            }
            return;
        }
        let mut signature = Vec::new();
        if let Some(node) = self.bump() {
            signature.push(Slot::Visit(node, Role::Params));
        }
        if self.peek_in(None).is_some_and(|i| {
            matches!(
                i.node.kind(),
                SyntaxKind::Identifier | SyntaxKind::ReservedWord
            )
        }) {
            self.trivia(&mut signature);
            if let Some(name) = self.bump() {
                report_declared_name(&name, self.text, &mut self.diagnostics);
                signature.push(Slot::Ready(name));
            }
            if self.next_is_mark(":") {
                self.push_next(&mut signature);
                self.written_type(&mut signature);
                parts.returns = true;
            }
        }
        out.push(Slot::Wrap(SyntaxKind::Signature, signature, span.start()));
    }

    /// The sections, in written order.
    fn form_sections(
        &mut self,
        out: &mut Vec<Slot>,
        form: Form,
        parts: &mut Parts<'t>,
    ) {
        while let Some(item) = self.peek_sig() {
            if !item.keyword {
                if construct_keyword(&item.node, self.text) == Some("impl") {
                    // An `impl` outside a `type` or an `interface` is reported
                    // by the generic section rules.
                    self.trivia(out);
                    if let Some(node) = self.bump() {
                        out.push(Slot::Ready(as_error(node)));
                    }
                    continue;
                }
                if item.node.kind() == SyntaxKind::Construct {
                    // A construct between the sections is a form the
                    // declaration does not admit, reported over itself as in
                    // a `type`.
                    self.trivia(out);
                    if let Some(node) = self.bump() {
                        self.push_diagnostic(
                            DiagnosticCode::SyntaxInvalidForm,
                            node.span(),
                            "this form does not admit this construct",
                        );
                        out.push(Slot::Ready(as_error(node)));
                    }
                    continue;
                }
                self.strays(out, &|_, item| {
                    item.keyword || item.node.kind() == SyntaxKind::Construct
                });
                continue;
            }
            let word = item.node.text(self.text);
            let repeated =
                !matches!(word, "where" | "requires") && parts.seen.contains(&word);
            if !repeated {
                parts.seen.push(word);
                if parts.after_do {
                    // `do` comes last: reported by the generic section rules.
                    parts.reported = true;
                }
            }
            self.trivia(out);
            if repeated || word == "as" {
                let region = self.region();
                out.push(Slot::Ready(error_node(region)));
                continue;
            }
            match word {
                "do" => {
                    parts.body = true;
                    parts.after_do = true;
                    let section = self.peek_sig().and_then(|item| item.section);
                    self.push_next(out);
                    let outside =
                        move |_: &Level<'_>, item: &Item| item.section != section;
                    self.body(out, &outside);
                    self.strays(out, &outside);
                }
                _ => self.admitted_section(out, form, word, parts),
            }
        }
    }

    /// A section that is not part of the structure of the form: checked
    /// against the admissibility table, then shaped.
    fn admitted_section(
        &mut self,
        out: &mut Vec<Slot>,
        form: Form,
        word: &'t str,
        parts: &mut Parts<'t>,
    ) {
        let admitted = admissible_sections(form.row()).unwrap_or_default();
        let guard = matches!(word, "requires" | "ensures");
        if !admitted.contains(&word) {
            let region = if guard {
                self.guard_region()
            } else {
                self.region()
            };
            self.reject(out, region, "this form does not admit this section");
            return;
        }
        if STANDARD_LIBRARY_SECTIONS.contains(&word) && !form.standard_library() {
            let region = self.region();
            // An external declaration is reported once, at `external`.
            if word == "symbol" && parts.writes_external {
                out.push(Slot::Ready(error_node(region)));
            } else {
                self.reject(
                    out,
                    region,
                    "this section is admitted only in the embedded standard library",
                );
            }
            return;
        }
        let excluded = match form.place() {
            Place::ImplMember => IMPLEMENTATION_MEMBER_EXCLUDED,
            Place::InterfaceMember => INTERFACE_MEMBER_EXCLUDED,
            _ => &[],
        };
        if excluded.contains(&word) {
            let (region, message) = if guard {
                (
                    self.guard_region(),
                    "a member of an `impl` declares no guard",
                )
            } else {
                (
                    self.region(),
                    "a member of an `interface` or an `impl` has the interface's access and declares no `visibility`",
                )
            };
            self.reject(out, region, message);
            return;
        }
        match word {
            "requires" | "ensures" => self.guard(out, word, parts),
            "generic" | "where" => {
                let region = self.region();
                out.push(Slot::Ready(parameter_clause(
                    region,
                    self.text,
                    &mut self.diagnostics,
                )));
            }
            "performs" => {
                let region = self.region();
                let node = self.group_section(word, region);
                out.push(Slot::Ready(node));
            }
            _ => {
                if word == "external" {
                    parts.external = true;
                }
                if word == "symbol" {
                    parts.symbol = true;
                }
                let region = self.region();
                let node = self.tag_section(word, region);
                out.push(Slot::Ready(node));
            }
        }
    }

    /// Reports `region` `@syntax.invalidSection` and keeps it in an `@error`
    /// node.
    fn reject(&mut self, out: &mut Vec<Slot>, region: Vec<CstNode>, message: &str) {
        let span = region_span(&region);
        self.push_diagnostic(DiagnosticCode::SyntaxInvalidSection, span, message);
        out.push(Slot::Ready(error_node(region)));
    }

    /// Takes a guard section and the items after it up to the next section,
    /// without the trivia before that section.
    fn guard_region(&mut self) -> Vec<CstNode> {
        let mut nodes = self.region();
        let end = (self.pos..self.items.len())
            .take_while(|&index| self.item(index).is_none_or(|item| !item.keyword))
            .filter(|&index| {
                self.item(index).is_some_and(|item| !is_trivia(&item.node))
            })
            .last();
        if let Some(end) = end {
            while self.pos <= end {
                if let Some(node) = self.bump() {
                    nodes.push(node);
                }
            }
        }
        nodes
    }

    /// `requires expr [else expr]` or `ensures expr [else expr]`: the
    /// operand runs to the next section.
    fn guard(&mut self, out: &mut Vec<Slot>, word: &str, parts: &mut Parts<'_>) {
        let at = self
            .item(self.pos)
            .map_or(0, |item| item.node.span().start());
        let kind = if word == "requires" {
            SyntaxKind::Requires
        } else {
            SyntaxKind::Ensures
        };
        let outer = std::mem::replace(&mut self.malformed, false);
        let mut slots: Vec<Slot> = Vec::new();
        self.push_next(&mut slots);
        if !self.expr(&mut slots) {
            self.malformed = true;
        }
        let runtime = self.next_is_word("else");
        if word == "requires" {
            if parts.runtime_requires && !runtime {
                self.push_diagnostic(DiagnosticCode::SyntaxInvalidForm,ByteSpan::new(at,self.last_end),"bare preconditions must precede all entry checks with consequences");
            }
            parts.runtime_requires |= runtime;
        }
        if runtime {
            self.push_next(&mut slots);
            if !self.expr(&mut slots) {
                self.malformed = true;
            }
            let closer = if word == "requires" {
                "endrequires"
            } else {
                "endensures"
            };
            if self.next_is_word(closer) {
                self.push_next(&mut slots);
            } else {
                self.malformed = true;
            }
        }
        self.strays(&mut slots, &|_, item| item.keyword);
        let invalid = std::mem::replace(&mut self.malformed, outer);
        if invalid {
            let span = ByteSpan::new(at, self.last_end);
            self.push_diagnostic(
                DiagnosticCode::SyntaxInvalidForm,
                span,
                "a guard is one predicate expression and an optional `else` expression",
            );
        }
        out.push(Slot::Wrap(kind, slots, at));
    }

    /// `given {…}` or `performs {…}`: one brace, shaped as type parameter
    /// bounds or as a row. Any other operand is `@syntax.invalidForm` over
    /// the section.
    fn group_section(&mut self, word: &str, mut region: Vec<CstNode>) -> CstNode {
        let span = region_span(&region);
        let operand: Vec<SyntaxKind> = region
            .iter()
            .skip(1)
            .filter(|node| !is_trivia(node))
            .map(CstNode::kind)
            .collect();
        let (kind, role, message) = if word == "given" {
            (
                SyntaxKind::Given,
                TypeRole::Given,
                "a `given` section is one brace of `Parameter: Bound` entries",
            )
        } else {
            (
                SyntaxKind::Performs,
                TypeRole::Row,
                "a `performs` section is one row, a brace of paths",
            )
        };
        let position = region
            .iter()
            .position(|node| node.kind() == SyntaxKind::Brace);
        match (operand.as_slice(), position) {
            ([SyntaxKind::Brace], Some(position)) => {
                let brace = region.remove(position);
                let tail = region.split_off(position);
                let shaped = shape_group(brace, role, self.text, &mut self.diagnostics);
                region.extend(shaped);
                region.extend(tail);
            }
            _ => self.push_diagnostic(DiagnosticCode::SyntaxInvalidForm, span, message),
        }
        CstNode::interior(kind, region, span.start())
    }

    pub(super) fn param_entries(&mut self, out: &mut Vec<Slot>) {
        let mut defaults = false;
        while self.next_sig().is_some() {
            let bare = self.next_is_label(":");
            let before = self.diagnostics.len();
            let name = self.peek_sig().map(|item| item.node.span());
            if !self.pattern(out) || !self.next_is_mark(":") {
                self.malformed = true;
                return;
            }
            self.push_next(out);
            self.written_type(out);
            if self.malformed {
                return;
            }
            if self.next_is_mark("=") && bare {
                if let Some(span) = name
                    && self.diagnostics.get(before).is_some_and(|d| {
                        d.code() == DiagnosticCode::NameReservedDeclaration
                    })
                {
                    self.diagnostics[before] = Diagnostic::new(
                        DiagnosticCode::NameReservedLabel,
                        span,
                        "a reserved word cannot name a defaulted parameter",
                    );
                }
                defaults = true;
                self.push_next(out);
                if !self.expr(out) {
                    self.malformed = true;
                    return;
                }
            } else if defaults || self.next_is_mark("=") {
                self.malformed = true;
                return;
            }
        }
    }
}

/// Shapes a named `fn` or `proc` construct, at the top level or a member.
pub(crate) fn shape_callable(
    node: CstNode,
    role: CallableRole,
    text: &str,
    sink: &mut Vec<Diagnostic>,
) -> CstNode {
    shape_one(node, Role::Callable(role), text, sink)
}

/// Shapes a top-level `test` construct.
pub(crate) fn shape_test(
    node: CstNode,
    text: &str,
    sink: &mut Vec<Diagnostic>,
) -> CstNode {
    shape_one(node, Role::Test, text, sink)
}

fn shape_one(
    node: CstNode,
    role: Role,
    text: &str,
    sink: &mut Vec<Diagnostic>,
) -> CstNode {
    let span = node.span();
    run(vec![Slot::Visit(node, role)], text, sink)
        .pop()
        .unwrap_or_else(|| {
            CstNode::interior(SyntaxKind::Error, Vec::new(), span.start())
        })
}
