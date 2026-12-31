//! The canonical layout of a module's top-level forms.
//!
//! `docs/spec/01-source-language.md`, "Canonical format":
//!
//! - one blank line between top-level forms, which keep their written order,
//!   so the formatter never repairs a late `use`;
//! - a comment on a form's line stays at the end of that line, and any other
//!   comment stays on its own line before the form that follows it; an
//!   own-line comment after a form starts the next block, after one blank
//!   line, and a blank line written between two comments of one block, or
//!   between a comment and its form, is kept as one blank line;
//! - a construct on one line when it holds no comment, no nested `let`, and
//!   fits within 88 columns; otherwise its opener line, each section on its
//!   own line one step in, and its closer on its own line at the opener's
//!   indentation;
//! - a `type`, `interface`, `impl`, `fn`, `proc`, or `test` construct always
//!   on several lines when it has a member or any section other than `of`,
//!   whatever its length; in a multi-line declaration `of` stays on the
//!   opener's line when that line fits;
//! - sections in the canonical order of [`vibra_syntax::source::keyword::SECTIONS`],
//!   with the `case` list in the place of `of`, then the associated types of
//!   an interface or the choices of an `impl`, then named `fn` and `proc`
//!   members, then `impl` blocks, then `do`; within each group the written
//!   order is kept, so cases, fields, and type arguments are never
//!   reordered, and an empty `takes {}`, `labelled {}`, `given {}`, or
//!   `performs {}` is removed, its comments moving to the line before what
//!   follows it;
//! - a module value laid out as a `let` ([`crate::expr`]); with a
//!   `visibility` or `doc` section, as a declaration whose last section is
//!   `be` and its value.
//!
//! A `fn`, `proc`, or `test`, named or anonymous, is laid out with the
//! expressions ([`crate::expr`]): its signature split into its sections, a
//! guard's `else` on the next line one step in when both do not fit, and the
//! body statements one step in from `do`. Comments inside a form go with
//! their tokens ([`crate::comments`]), so a comment moves with its section.

use vibra_diagnostics::ByteSpan;
use vibra_syntax::source::Construct;
use vibra_syntax::source::keyword::{SECTIONS, section_rank};
use vibra_syntax::{CstNode, SyntaxKind};

use crate::comments::Comments;
use crate::expr::{Work, close, emit, run, significant, token, value_group, word};
use crate::layout::{Item, render, trailing_comment};

/// The rank of the groups after the sections.
const TYPE_MEMBERS: usize = SECTIONS.len();
const BODY: usize = SECTIONS.len() + 1;

/// The number of line breaks in a whitespace text; CRLF counts once.
fn breaks(text: &str) -> usize {
    text.replace("\r\n", "\n").matches(['\n', '\r']).count()
}

fn comment(node: &CstNode, text: &str) -> String {
    node.text(text).trim_end().to_owned()
}

/// What was written last at the top level.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
    Nothing,
    /// A form, with the comment that ends its last line if one does.
    Form,
    /// A comment on its own line.
    Comment,
}

/// The canonical text of a module with no diagnostic. `None` only when the
/// tree is not of a shape the reader accepts.
pub(crate) fn format(root: &CstNode, text: &str) -> Option<String> {
    format_with_origins(root, text).map(|(formatted, _)| formatted)
}

/// [`format`], with the span of the source token of each token the text
/// holds, in the order of the text.
pub(crate) fn format_with_origins(
    root: &CstNode,
    text: &str,
) -> Option<(String, Vec<ByteSpan>)> {
    let mut comments = Comments::of(root, text);
    let mut items = Vec::new();
    let mut origins = Vec::new();
    let mut last = Last::Nothing;
    let mut newlines = 0;
    for child in root.children() {
        match child.kind() {
            SyntaxKind::Whitespace => newlines += breaks(child.text(text)),
            // A comment at the end of a form's last line belongs to that
            // line: what follows is separated as after the form.
            SyntaxKind::Comment if last == Last::Form && newlines == 0 => {
                items.push(trailing_comment(text, child.span().start()));
            }
            SyntaxKind::Comment => {
                separate(&mut items, last, newlines);
                items.push(Item::Comment(comment(child, text)));
                last = Last::Comment;
                newlines = 0;
            }
            _ => {
                separate(&mut items, last, newlines);
                run(
                    Work::Declaration(child),
                    text,
                    &mut comments,
                    &mut items,
                    &mut origins,
                )?;
                last = Last::Form;
                newlines = 0;
            }
        }
    }
    if last != Last::Nothing {
        items.push(Item::Hard);
    }
    Some((render(&items), origins))
}

/// The line breaks before the next top-level line: one blank line after a
/// form, the comment that ends its last line included, and after an
/// own-line comment a blank line only where one was written.
fn separate(items: &mut Vec<Item>, last: Last, newlines: usize) {
    match last {
        Last::Nothing => {}
        Last::Form => items.extend([Item::Hard, Item::Hard]),
        Last::Comment => {
            items.push(Item::Hard);
            if newlines >= 2 {
                items.push(Item::Hard);
            }
        }
    }
}

/// One reorderable part of a declaration: a section with what belongs to
/// it, a case, a member, or the body.
struct Unit<'a> {
    rank: usize,
    nodes: Vec<&'a CstNode>,
}

/// A declaration split into its head and its units.
struct Parts<'a> {
    head: Vec<&'a CstNode>,
    units: Vec<Unit<'a>>,
}

/// The rank of a child of a typed declaration that starts a unit, and
/// whether more nodes may follow it in the same unit (`of` and its type).
fn typed_rank(node: &CstNode, text: &str) -> Option<(usize, bool)> {
    let keyword = || {
        node.children()
            .first()
            .map_or("", |keyword| keyword.text(text))
    };
    match node.kind() {
        SyntaxKind::ReservedWord if node.text(text) == "do" => {
            Some((TYPE_MEMBERS, false))
        }
        SyntaxKind::TypeParams
        | SyntaxKind::Given
        | SyntaxKind::Where
        | SyntaxKind::Visibility
        | SyntaxKind::Representation
        | SyntaxKind::Role
        | SyntaxKind::Doc => Some((section_rank(keyword())?, false)),
        SyntaxKind::AssocType | SyntaxKind::AssocChoice | SyntaxKind::AssocConst => {
            Some((TYPE_MEMBERS, false))
        }
        SyntaxKind::FnDecl | SyntaxKind::ProcDecl => Some((TYPE_MEMBERS, false)),
        SyntaxKind::Impl => Some((TYPE_MEMBERS, false)),
        _ => None,
    }
}

/// Whether a `let` construct is nested anywhere in `node`.
fn has_nested_let(node: &CstNode, text: &str) -> bool {
    let mut stack: Vec<&CstNode> = node.children().iter().collect();
    while let Some(current) = stack.pop() {
        if Construct::new(current, text).is_some_and(|nested| nested.keyword() == "let")
        {
            return true;
        }
        stack.extend(current.children());
    }
    false
}

/// Splits the contents of a declaration into its head and its units.
/// `start` says whether a child starts a unit, with its rank and whether
/// the nodes after it, up to the next unit, belong to it.
fn split<'a>(
    contents: impl IntoIterator<Item = &'a CstNode>,
    start: impl Fn(&CstNode) -> Option<(usize, bool)>,
) -> Option<Parts<'a>> {
    let mut parts = Parts {
        head: Vec::new(),
        units: Vec::new(),
    };
    // Whether the last unit takes the nodes that follow it.
    let mut open = false;
    for child in contents {
        if matches!(child.kind(), SyntaxKind::Whitespace | SyntaxKind::Comment) {
            continue;
        }
        if let Some((rank, takes_more)) = start(child) {
            parts.units.push(Unit {
                rank,
                nodes: vec![child],
            });
            open = takes_more;
        } else {
            match parts.units.last_mut() {
                Some(unit) if open => unit.nodes.push(child),
                None => parts.head.push(child),
                Some(_) => return None,
            }
        }
    }
    parts.units.sort_by_key(|unit| unit.rank);
    Some(parts)
}

/// The opener, the contents, and the closer of a construct.
fn frame(node: &CstNode) -> Option<(&CstNode, Vec<&CstNode>, &CstNode)> {
    let mut items = significant(node);
    let closer = items
        .pop()
        .filter(|last| last.kind() != SyntaxKind::Missing)?;
    if items.is_empty() {
        return None;
    }
    let opener = items.remove(0);
    Some((opener, items, closer))
}

/// Schedules one declaration, named member, or anonymous callable.
pub(crate) fn declaration<'a>(
    node: &'a CstNode,
    text: &str,
    comments: &mut Comments,
    next: &mut Vec<Work<'a>>,
) -> Option<()> {
    if matches!(
        node.kind(),
        SyntaxKind::TypeDecl
            | SyntaxKind::InterfaceDecl
            | SyntaxKind::Impl
            | SyntaxKind::AssocType
            | SyntaxKind::AssocChoice
            | SyntaxKind::FnDecl
            | SyntaxKind::ProcDecl
    ) && vibra_syntax::source::Construct::new(node, text)
        .is_some_and(|c| c.closer().is_none())
    {
        let items = significant(node);
        if let [head, name, equals, operand] = items.as_slice()
            && equals.text(text) == "="
        {
            next.extend([
                Work::Tokens(vec![head, name, equals]),
                emit(Item::Text(" ".to_owned())),
                Work::Type(vec![operand]),
            ]);
        } else if items.iter().any(|n| n.kind() == SyntaxKind::Case) {
            enum_head(&items, text, next)?;
        } else {
            next.push(Work::Tokens(vec![node]));
        }
        return Some(());
    }
    match node.kind() {
        SyntaxKind::TypeDecl
        | SyntaxKind::InterfaceDecl
        | SyntaxKind::Impl
        | SyntaxKind::AssocType
        | SyntaxKind::AssocChoice => typed(node, text, comments, next),
        SyntaxKind::AssocConst => {
            let items = significant(node);
            let (head, rest) = items.split_at_checked(3)?;
            next.push(Work::Tokens(head.to_vec()));
            next.push(emit(Item::Text(" ".to_owned())));
            if let Some(eq) = rest.iter().position(|n| n.text(text) == "=") {
                next.push(Work::Type(rest.get(..eq)?.to_vec()));
                next.push(emit(Item::Text(" ".to_owned())));
                next.extend(token(rest.get(eq)?, text));
                next.push(emit(Item::Text(" ".to_owned())));
                next.push(Work::Expr(significant(rest.get(eq + 1)?)));
            } else {
                next.push(Work::Type(rest.to_vec()));
            }
            Some(())
        }
        SyntaxKind::ModuleLet => module_let(node, text, next),
        SyntaxKind::FnDecl
        | SyntaxKind::ProcDecl
        | SyntaxKind::Test
        | SyntaxKind::AnonFn
        | SyntaxKind::AnonProc => callable(node, text, comments, next),
        _ => generic(node, text, next),
    }
}

/// An enum has the same bracket layout as a record. A case is a
/// declaration child, so preserve the original brace and field tokens.
fn enum_head<'a>(
    items: &[&'a CstNode],
    text: &str,
    next: &mut Vec<Work<'a>>,
) -> Option<()> {
    let open = items.iter().position(|n| n.text(text) == "{")?;
    let (head, body) = items.split_at(open);
    let (brace, tail) = body.split_first()?;
    let (closer, cases) = tail.split_last()?;
    next.extend([
        Work::Tokens(head.to_vec()),
        emit(Item::Text(" ".to_owned())),
        emit(Item::Begin),
    ]);
    next.extend(token(brace, text));
    next.extend([emit(Item::Indent), emit(Item::Soft)]);
    for (index, case) in cases.iter().enumerate() {
        if index > 0 {
            next.push(emit(Item::Space));
        }
        let contents = significant(case);
        let (name, ty) = contents.split_at_checked(2)?;
        next.extend([
            Work::Tokens(name.to_vec()),
            emit(Item::Text(" ".to_owned())),
            Work::Type(ty.to_vec()),
        ]);
    }
    next.extend(close(closer, text, true, Item::Soft));
    Some(())
}

/// A module binding begins with its complete assignment.
fn module_let<'a>(
    node: &'a CstNode,
    text: &str,
    next: &mut Vec<Work<'a>>,
) -> Option<()> {
    let (opener, contents, closer) = frame(node)?;
    let is_section = |child: &&CstNode| {
        matches!(child.kind(), SyntaxKind::Visibility | SyntaxKind::Doc)
    };
    let mut sections: Vec<&CstNode> =
        contents.iter().copied().filter(is_section).collect();
    if sections.is_empty() {
        next.push(Work::Form(node));
        return Some(());
    }
    let be = contents.iter().position(|child| child.text(text) == "=")?;
    let end = contents.iter().position(is_section)?;
    let head: Vec<&CstNode> = contents
        .get(..be)?
        .iter()
        .copied()
        .filter(|child| !is_section(child))
        .collect();
    let (name, written) = head.split_at(head.len().min(2));
    let mut opener_steps = Vec::from(word(opener, format!("{} ", opener.text(text))));
    opener_steps.extend([
        Work::Tokens(name.to_vec()),
        emit(Item::Text(" ".to_owned())),
        Work::Type(written.to_vec()),
    ]);
    sections.sort_by_key(|section| {
        section_rank(
            section
                .children()
                .first()
                .map_or("", |keyword| keyword.text(text)),
        )
    });
    opener_steps.extend(word(contents.get(be)?, " ="));
    opener_steps.extend(value_group(contents.get(be + 1..end)?));
    let units = sections
        .into_iter()
        .map(|section| vec![Work::Tokens(vec![section])])
        .collect();
    lay_out(opener_steps, units, closer, text, false, next);
    Some(())
}

/// A `use`: its sections by keyword, each operand written flat.
fn generic<'a>(node: &'a CstNode, text: &str, next: &mut Vec<Work<'a>>) -> Option<()> {
    if node.kind() == SyntaxKind::Use
        && node.children().last()?.kind() == SyntaxKind::Atom
    {
        next.push(Work::Tokens(significant(node)));
        return Some(());
    }
    let (opener, contents, closer) = frame(node)?;
    let parts = split(contents, |child| {
        if child.kind() != SyntaxKind::Section {
            return None;
        }
        let keyword = child
            .children()
            .first()
            .map_or("", |keyword| keyword.text(text));
        Some((section_rank(keyword)?, true))
    })?;
    let opener_steps = head_steps(opener, &parts.head, text);
    let units = parts
        .units
        .into_iter()
        .map(|unit| vec![Work::Tokens(unit.nodes)])
        .collect();
    lay_out(
        opener_steps,
        units,
        closer,
        text,
        has_nested_let(node, text),
        next,
    );
    Some(())
}

/// The opener of a declaration and its head on one line.
fn head_steps<'a>(
    opener: &'a CstNode,
    head: &[&'a CstNode],
    text: &str,
) -> Vec<Work<'a>> {
    let mut steps = Vec::from(token(opener, text));
    if !head.is_empty() {
        steps.extend([
            emit(Item::Text(" ".to_owned())),
            Work::Tokens(head.to_vec()),
        ]);
    }
    steps
}

/// The rank of a child of a callable that starts a unit, and whether the
/// nodes after it belong to it: a signature keyword takes its operand and
/// `do` its body; every other section is one node.
fn callable_rank(node: &CstNode, text: &str) -> Option<(usize, bool)> {
    match node.kind() {
        SyntaxKind::ReservedWord => match node.text(text) {
            "do" => Some((BODY, true)),
            _ => None,
        },
        SyntaxKind::TypeParams
        | SyntaxKind::Given
        | SyntaxKind::Requires
        | SyntaxKind::Ensures
        | SyntaxKind::Performs
        | SyntaxKind::Visibility
        | SyntaxKind::External
        | SyntaxKind::Symbol
        | SyntaxKind::Native
        | SyntaxKind::Doc => {
            let keyword = node.children().first()?.text(text);
            Some((section_rank(keyword)?, false))
        }
        _ => None,
    }
}

/// A `fn`, `proc`, or `test`, named or anonymous: its signature split into
/// its sections, every section in the canonical order and on its own line,
/// and the body statements one step in from `do`. With no section it is one
/// line.
fn callable<'a>(
    node: &'a CstNode,
    text: &str,
    comments: &mut Comments,
    next: &mut Vec<Work<'a>>,
) -> Option<()> {
    let (opener, contents, closer) = frame(node)?;
    let flattened = contents.into_iter().flat_map(|child| {
        if child.kind() == SyntaxKind::Signature {
            child.children().iter().collect()
        } else {
            vec![child]
        }
    });
    let mut parts = split(flattened, |child| callable_rank(child, text))?;
    drop_empty(&mut parts, text, comments, closer);
    let mut opener_steps = Vec::from(token(opener, text));
    opener_steps.push(emit(Item::Indent));
    for part in &parts.head {
        if part.text(text) != ":" {
            opener_steps.push(emit(Item::Text(" ".to_owned())));
        }
        opener_steps.push(
            if part.kind() == SyntaxKind::Params
                && !part.children().iter().any(|n| n.text(text) == "=")
            {
                Work::Type(vec![part])
            } else {
                Work::Tokens(vec![part])
            },
        );
    }
    opener_steps.push(emit(Item::Dedent));
    let broken = !parts.units.is_empty();
    let units = parts
        .units
        .iter()
        .map(|unit| callable_unit(unit, text))
        .collect::<Option<Vec<_>>>()?;
    lay_out(opener_steps, units, closer, text, broken, next);
    Some(())
}

/// A callable unit's steps.
fn callable_unit<'a>(unit: &Unit<'a>, text: &str) -> Option<Vec<Work<'a>>> {
    let first = *unit.nodes.first()?;
    let rest = unit.nodes.get(1..)?;
    let mut steps = Vec::new();
    match first.kind() {
        SyntaxKind::ReservedWord => match (first.text(text), rest) {
            ("do", []) => steps.extend(word(first, "do")),
            ("do", [body]) => {
                steps.extend(word(first, "do"));
                steps.extend([
                    emit(Item::Indent),
                    Work::Body(body),
                    emit(Item::Dedent),
                ]);
            }
            _ => return None,
        },
        SyntaxKind::Requires | SyntaxKind::Ensures => steps.push(Work::Guard(first)),
        SyntaxKind::Given | SyntaxKind::Performs => {
            let items = significant(first);
            let (keyword, operand) = items.split_first()?;
            steps.extend(word(keyword, format!("{} ", keyword.text(text))));
            steps.push(Work::Type(operand.to_vec()));
        }
        _ => steps.push(Work::Tokens(unit.nodes.clone())),
    }
    Some(steps)
}

/// An explicit empty effect row is redundant. The parameter vector is mandatory.
fn is_empty_section(unit: &Unit<'_>, text: &str) -> bool {
    let Some(first) = unit.nodes.first() else {
        return false;
    };
    let keyword = if first.kind() == SyntaxKind::ReservedWord {
        first.text(text)
    } else {
        first
            .children()
            .first()
            .map_or("", |keyword| keyword.text(text))
    };
    keyword == "performs"
        && unit
            .nodes
            .iter()
            .copied()
            .chain(first.children())
            .any(is_empty_bracket)
}

/// Whether a node is a brace form with nothing between its brackets.
fn is_empty_bracket(node: &CstNode) -> bool {
    matches!(
        node.kind(),
        SyntaxKind::Brace | SyntaxKind::Row | SyntaxKind::Params | SyntaxKind::Labelled
    ) && node.children().iter().all(|child| {
        matches!(
            child.kind(),
            SyntaxKind::Whitespace | SyntaxKind::Punctuation
        )
    })
}

/// Removes every empty section; its comments move to the line before the
/// unit after it, or before the closer.
fn drop_empty<'a>(
    parts: &mut Parts<'a>,
    text: &str,
    comments: &mut Comments,
    closer: &'a CstNode,
) {
    let mut carried: Vec<&CstNode> = Vec::new();
    let mut kept = Vec::with_capacity(parts.units.len());
    for unit in std::mem::take(&mut parts.units) {
        if is_empty_section(&unit, text) {
            carried.extend(&unit.nodes);
            continue;
        }
        if let Some(first) = unit.nodes.first() {
            comments.carry(&carried, first);
            carried.clear();
        }
        kept.push(unit);
    }
    comments.carry(&carried, closer);
    parts.units = kept;
}

/// A typed declaration: `type`, `interface`, `impl`, an associated type,
/// or an associated choice.
fn typed<'a>(
    node: &'a CstNode,
    text: &str,
    comments: &mut Comments,
    next: &mut Vec<Work<'a>>,
) -> Option<()> {
    let (opener, contents, closer) = frame(node)?;
    let mut parts = split(contents, |child| typed_rank(child, text))?;
    drop_empty(&mut parts, text, comments, closer);
    let mut opener_steps = Vec::from(token(opener, text));
    if !parts.head.is_empty() {
        opener_steps.push(emit(Item::Text(" ".to_owned())));
        if parts.head.iter().any(|n| n.kind() == SyntaxKind::Case) {
            enum_head(&parts.head, text, &mut opener_steps)?;
        } else if let [name, equals, operand] = parts.head.as_slice()
            && equals.text(text) == "="
        {
            opener_steps.extend([
                Work::Tokens(vec![name, equals]),
                emit(Item::Text(" ".to_owned())),
                Work::Type(vec![operand]),
            ]);
        } else if node.kind() == SyntaxKind::Impl {
            opener_steps.push(Work::Type(parts.head.clone()));
        } else {
            opener_steps.push(Work::Tokens(parts.head.clone()));
        }
    }
    // Stable member order is observable through canonical source and claims.
    let mut units = Vec::new();
    let mut body = None;
    for unit in &parts.units {
        let first = unit.nodes.first()?;
        if first.text(text) == "do" {
            let mut steps = Vec::from(token(first, text));
            steps.push(emit(Item::Indent));
            body = Some(steps);
        } else if let Some(steps) = &mut body {
            steps.push(emit(Item::Space));
            steps.extend(typed_unit(unit, text)?);
        } else {
            units.push(typed_unit(unit, text)?);
        }
    }
    if let Some(mut steps) = body {
        steps.push(emit(Item::Dedent));
        units.push(steps);
    }
    lay_out(opener_steps, units, closer, text, true, next);
    Some(())
}

/// A typed unit's steps.
fn typed_unit<'a>(unit: &Unit<'a>, text: &str) -> Option<Vec<Work<'a>>> {
    let first = *unit.nodes.first()?;
    let mut steps = Vec::new();
    match first.kind() {
        SyntaxKind::ReservedWord => steps.extend(token(first, text)),
        SyntaxKind::Given | SyntaxKind::TypeParams => {
            steps.push(Work::Tokens(vec![first]))
        }
        SyntaxKind::Where => {
            let items = significant(first);
            let (keyword, operand) = items.split_first()?;
            let split = operand.iter().position(|node| {
                node.kind() == SyntaxKind::ReservedWord && node.text(text) == "else"
            });
            let (predicate, consequence) = match split {
                Some(at) => (operand.get(..at)?, operand.get(at..)),
                None => (operand, None),
            };
            steps.extend(word(keyword, "invariant "));
            steps.push(Work::Expr(predicate.to_vec()));
            if let Some((else_word, consequence)) =
                consequence.and_then(<[_]>::split_first)
            {
                steps.extend(word(else_word, " else "));
                let (closer, value) = consequence.split_last()?;
                steps.push(Work::Expr(value.to_vec()));
                steps.extend(word(closer, " endinvariant"));
            }
        }
        SyntaxKind::AssocType
        | SyntaxKind::AssocChoice
        | SyntaxKind::AssocConst
        | SyntaxKind::Impl
        | SyntaxKind::FnDecl
        | SyntaxKind::ProcDecl => steps.push(Work::Declaration(first)),
        _ => steps.push(Work::Tokens(unit.nodes.clone())),
    }
    Some(steps)
}

/// Lays out a declaration: on one line when it fits, holds no comment, and
/// is not `broken`; otherwise its opener line, each unit on its own line one
/// step in, and the closer on its own line.
fn lay_out<'a>(
    opener: Vec<Work<'a>>,
    units: Vec<Vec<Work<'a>>>,
    closer: &'a CstNode,
    text: &str,
    broken: bool,
    next: &mut Vec<Work<'a>>,
) {
    next.push(emit(Item::Begin));
    if broken {
        next.push(emit(Item::Force));
    }
    next.extend(opener);
    next.push(emit(Item::Indent));
    for steps in units {
        next.push(emit(Item::Space));
        next.extend(steps);
    }
    next.extend(close(closer, text, true, Item::Space));
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use vibra_syntax::parse_source;

    use super::format;

    /// The layout of a document, whatever its diagnostics, so the layout of a
    /// form the reader rejects is reachable here.
    fn layout(source: &str) -> String {
        let document = parse_source(None, source.as_bytes());
        format(document.root().unwrap(), document.text().unwrap()).unwrap()
    }

    #[test]
    fn sections_are_written_in_the_canonical_order() {
        assert_eq!(
            layout(
                "fn f {x: Bool} r: Bool visibility @public requires x do return x endfn"
            ),
            "fn f {x: Bool} r: Bool\n  requires x\n  visibility @public\n  do\n    return x\nendfn\n"
        );
        assert_eq!(
            layout("type A = U8 visibility @public generic {T} endtype"),
            "type A = U8\n  generic {T}\n  visibility @public\nendtype\n"
        );
    }

    #[test]
    fn a_declaration_that_does_not_fit_has_one_section_per_line() {
        let long = "x".repeat(65);
        assert_eq!(
            layout(&format!(
                "fn {long} {{}} r: I32 visibility @public do return 1i32 endfn"
            )),
            format!(
                "fn {long} {{}} r: I32\n  visibility @public\n  do\n    return 1i32\nendfn\n"
            )
        );
    }

    #[test]
    fn a_comment_moves_with_its_section() {
        assert_eq!(
            layout(
                "fn f {x: Bool} r: Bool visibility @public // access\n requires x do return x endfn"
            ),
            "fn f {x: Bool} r: Bool\n  requires x\n  visibility @public // access\n  do\n    return x\nendfn\n"
        );
    }

    #[test]
    fn a_nested_let_breaks_the_declaration() {
        assert_eq!(
            layout("fn f {} r: I32 do let x: I32 = 1i32 return x endfn"),
            "fn f {} r: I32\n  do\n    let x: I32 = 1i32\n    return x\nendfn\n"
        );
    }

    #[test]
    fn members_follow_the_sections_in_written_order() {
        assert_eq!(
            layout(
                "interface A visibility @public do impl B fn g {} r: I32 type C endinterface"
            ),
            "interface A\n  visibility @public\n  do\n    impl B\n    fn g {} r: I32\n    type C\nendinterface\n"
        );
        assert_eq!(
            layout(
                "type A = U8 visibility @public do fn g {a: Self} r: I32 do return 1i32 endfn endtype"
            ),
            "type A = U8\n  visibility @public\n  do\n    fn g {a: Self} r: I32\n      do\n        return 1i32\n    endfn\nendtype\n"
        );
    }

    #[test]
    fn an_operand_keeps_its_token_order_and_its_anonymous_constructs() {
        assert_eq!(
            layout(
                "let f: (Fn {} I32) = lambda {} r: I32 do return 1i32 endlambda visibility @public endlet"
            ),
            "let f: (Fn {} I32) =\n  lambda {} r: I32\n    do\n      return 1i32\n  endlambda\n  visibility @public\nendlet\n"
        );
    }

    #[test]
    fn positional_forms_have_no_closer() {
        assert_eq!(layout("type Celsius = F64"), "type Celsius = F64\n");
        assert_eq!(layout("interface I"), "interface I\n");
        assert_eq!(
            layout("type A = U8 do impl B endtype"),
            "type A = U8\n  do\n    impl B\nendtype\n"
        );
    }

    #[test]
    fn anonymous_enum_keeps_its_case_head() {
        let source =
            "fn pick {} item: enum {hit: I32 miss: {}} do return (.hit 1i32) endfn";
        let printed = layout(source);
        assert!(printed.contains("enum {hit: I32 miss: {}}"), "{printed}");
        assert!(printed.contains("(.hit 1i32)"), "{printed}");
        assert_eq!(layout(&printed), printed);
    }

    #[test]
    fn constants_keep_the_interface_key() {
        let source = "interface Encoding generic {T} do let width: U64 endinterface\ntype Wire = U8 do impl (Encoding U8) do let width: U64 = 8u64 endimpl endtype\nfn main {} n: U64 do return Wire.(Encoding U8).width endfn";
        let printed = layout(source);
        assert!(printed.contains("let width: U64 = 8u64"), "{printed}");
        assert!(printed.contains("Wire.(Encoding U8).width"), "{printed}");
        let nested = layout(&source.replace("Encoding U8", "Encoding (List U8)"));
        assert!(
            nested.contains("Wire.(Encoding (List U8)).width"),
            "{nested}"
        );
        assert_eq!(layout(&nested), nested);
        assert_eq!(layout(&printed), printed);
    }

    #[test]
    fn an_enum_fits_on_one_line() {
        assert_eq!(
            layout("type Color = enum {red:{} green:{}}"),
            "type Color = enum {red: {} green: {}}\n"
        );
    }

    #[test]
    fn a_callable_body_is_two_steps_in_and_empty_rows_are_removed() {
        assert_eq!(
            layout(
                "proc p {} r: Void performs {} do let x: I32 = 1i32 return void endproc"
            ),
            "proc p {} r: Void\n  do\n    let x: I32 = 1i32\n    return void\nendproc\n"
        );
        assert_eq!(
            layout("test \"t\" {w: World} do return void endtest"),
            "test \"t\" {w: World}\n  do\n    return void\nendtest\n"
        );
    }

    #[test]
    fn a_guard_else_breaks_only_when_the_guard_does_not_fit() {
        assert_eq!(
            layout(
                "fn f {} r: I32 requires ready else 0i32 endrequires do return 1i32 endfn"
            ),
            "fn f {} r: I32\n  requires ready else 0i32 endrequires\n  do\n    return 1i32\nendfn\n"
        );
        let long = "x".repeat(60);
        assert_eq!(
            layout(&format!(
                "fn f {{}} r: I32 requires {long} else (Result.err error = (E.bad)) endrequires do return 1i32 endfn"
            )),
            format!(
                "fn f {{}} r: I32\n  requires {long}\n    else (Result.err error = (E.bad))\n  endrequires\n  do\n    return 1i32\nendfn\n"
            )
        );
    }

    #[test]
    fn a_short_type_with_visibility_breaks() {
        assert_eq!(
            layout("type A = U8 visibility @public endtype"),
            "type A = U8\n  visibility @public\nendtype\n"
        );
        assert_eq!(
            layout("type A = U8 doc \"\"\"An A.\"\"\" endtype"),
            "type A = U8\n  doc \"\"\"An A.\"\"\"\nendtype\n"
        );
    }

    #[test]
    fn a_wide_record_breaks_at_its_fields() {
        let fields = "first: Str second: Str third: U64 fourth: Bool fifth: Bool";
        assert_eq!(
            layout(&format!(
                "type Wide = {{{fields}}} visibility @public endtype"
            )),
            format!("type Wide = {{{fields}}}\n  visibility @public\nendtype\n")
        );
        let fields = format!("{fields} sixth: Bool seven: U8");
        assert_eq!(
            layout(&format!(
                "type Wide = {{{fields}}} visibility @public endtype"
            )),
            "type Wide = {\n  first: Str\n  second: Str\n  third: U64\n  fourth: Bool\n  fifth: Bool\n  sixth: Bool\n  seven: U8\n}\n  visibility @public\nendtype\n"
        );
    }

    #[test]
    fn an_interface_member_keeps_its_signature() {
        assert_eq!(
            layout(
                "interface Printable do fn render {value: Self} text: Str endinterface"
            ),
            "interface Printable\n  do\n    fn render {value: Self} text: Str\nendinterface\n"
        );
        assert_eq!(
            layout("interface Iter do type Item endinterface"),
            "interface Iter\n  do\n    type Item\nendinterface\n"
        );
    }

    #[test]
    fn an_anonymous_callable_breaks_like_a_declaration() {
        assert_eq!(
            layout("let f: (Fn {} I32) = lambda {} r: I32 do return 1i32 endlambda"),
            "let f: (Fn {} I32) =\n  lambda {} r: I32\n    do\n      return 1i32\n  endlambda\n"
        );
    }

    #[test]
    fn a_comment_inside_a_section_stays_with_its_token() {
        assert_eq!(
            layout(
                "fn f {} r: I32 requires ready // why\n else 0i32 endrequires do return 1i32 endfn"
            ),
            "fn f {} r: I32\n  requires ready // why\n    else 0i32\n  endrequires\n  do\n    return 1i32\nendfn\n"
        );
        assert_eq!(
            layout("use @std.io // io\n as io enduse"),
            "use @std.io // io\n  as io\nenduse\n"
        );
    }

    #[test]
    fn the_comments_of_a_removed_empty_section_move_to_what_follows_it() {
        assert_eq!(
            layout("proc p {} r: Void performs {} // none\n do return void endproc"),
            "proc p {} r: Void\n  // none\n  do\n    return void\nendproc\n"
        );
    }
}
