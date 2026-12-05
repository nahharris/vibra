//! Rows as written: the entries of a `performs` section, resolved to the
//! operation interfaces they name.
//!
//! `docs/spec/03-effects.md`, "Operation interfaces" and "Effect ceilings":
//! an interface that declares at least one `proc` member, abstract or
//! default, is an operation interface, and its identity is its
//! declaration's, never an import name. A row entry is a path that MUST
//! resolve to one (`@effect.invalidReference` at the entry otherwise, a path
//! that resolves to nothing included); a row that names one interface
//! twice, under any spelling, is `@effect.duplicateRoot` at the later
//! entry, related to the first; and the owner of a member written in the
//! member's own `performs` is `@effect.duplicateRoot` at that entry. A
//! resolved row is a [`Row`], sorted by the UTF-8 bytes of the paths.
//!
//! A row is a set, so a repeat is a spelling: the row it writes is the set
//! of its entries, which the repeat leaves exact. A row whose only faults are
//! repeats resolves to that set, and its first repeat is kept as a decided
//! diagnostic ([`Repeats`]): it is reported, and no fact rests on it
//! ([`crate::check::recovers`]). A row with any other fault keeps its first
//! fault, a repeat included, as before.
//!
//! The row of a written `Proc` or `Intent` type resolves the same way, an
//! omitted row being the empty row ([`super::values`]).

use std::cell::RefCell;
use std::collections::BTreeMap;

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_ir::Row;
use vibra_syntax::SyntaxKind;
use vibra_syntax::source::{CallableKind, Row as Written};

use crate::check::declare::{Entity, NoType, Program};

/// Whether the interface `index` of `program` is an operation interface: it
/// declares at least one `proc` member, abstract or with a body.
pub(crate) fn is_operation_interface(program: &Program<'_>, index: usize) -> bool {
    program.interfaces.get(index).is_some_and(|data| {
        data.view
            .members()
            .iter()
            .any(|member| member.kind() == CallableKind::Proc)
    })
}

/// The row `written` of a declaration of `module`, resolved, with `owner`
/// joined to it: the interface whose member the declaration is, if any.
/// No row written is the empty row. A row whose only faults are repeats is
/// the set of its entries, and its first repeat is kept in
/// [`Program::repeats`]; otherwise the first entry that names no operation
/// interface, or one already named, is the fault.
pub(crate) fn resolve(
    program: &Program<'_>,
    module: usize,
    written: Option<Written<'_>>,
    owner: Option<usize>,
) -> Result<Row, NoType> {
    let mut seen: Vec<(usize, Option<ByteSpan>)> = Vec::new();
    if let Some(owner) = owner {
        seen.push((owner, None));
    }
    // The first repeat, which is the row's fault when another one follows.
    let mut repeat: Option<Diagnostic> = None;
    let first = |repeat: &mut Option<Diagnostic>, other: Diagnostic| {
        Err(fault(repeat.take().unwrap_or(other)))
    };
    for path in written.iter().flat_map(Written::paths) {
        let span = path.node().span();
        let found = match program.path_entity(module, &path) {
            Some(Entity::Interface(index))
                if is_operation_interface(program, index) =>
            {
                index
            }
            Some(Entity::Interface(_)) => {
                return first(
                    &mut repeat,
                    Diagnostic::new(
                        DiagnosticCode::EffectInvalidReference,
                        span,
                        format!(
                            "`{}` declares no `proc` member, so it is no operation interface and no row names it",
                            path.dotted()
                        ),
                    ),
                );
            }
            Some(_) => {
                return first(
                    &mut repeat,
                    Diagnostic::new(
                        DiagnosticCode::EffectInvalidReference,
                        span,
                        format!(
                            "`{}` is not an interface; a row names operation interfaces",
                            path.dotted()
                        ),
                    ),
                );
            }
            None => {
                return first(
                    &mut repeat,
                    Diagnostic::new(
                        DiagnosticCode::EffectInvalidReference,
                        span,
                        format!(
                            "`{}` names nothing here; a row names operation interfaces",
                            path.dotted()
                        ),
                    ),
                );
            }
        };
        if let Some((_, earlier)) = seen.iter().find(|(index, _)| *index == found) {
            if repeat.is_none() {
                let diagnostic = Diagnostic::new(
                    DiagnosticCode::EffectDuplicateRoot,
                    span,
                    format!("`{}` is named twice in this row", path.dotted()),
                );
                repeat = Some(match earlier {
                    Some(earlier) => {
                        program.related(diagnostic, module, *earlier, "the first")
                    }
                    None => owner_related(program, found, diagnostic),
                });
            }
            continue;
        }
        seen.push((found, Some(span)));
    }
    let mut roots = Vec::new();
    for (index, _) in seen {
        let Some(id) = program
            .interfaces
            .get(index)
            .and_then(|data| data.id.clone())
        else {
            return repeat
                .map_or(Err(NoType::Unsupported), |repeat| Err(fault(repeat)));
        };
        roots.push(id.entity().clone());
    }
    let Ok(row) = Row::new(roots) else {
        return repeat.map_or(Err(NoType::Unresolved), |repeat| Err(fault(repeat)));
    };
    if let Some(repeat) = repeat {
        program.repeats.keep(module, repeat);
    }
    Ok(row)
}

/// The first repeat of each row that resolves despite it, by the module and
/// the span of the repeated entry: a decided diagnostic, kept once however
/// often the row is read.
#[derive(Debug, Default)]
pub(crate) struct Repeats(RefCell<BTreeMap<(usize, usize, usize), Diagnostic>>);

impl Repeats {
    /// Keeps `repeat`, found in a row written in `module`.
    fn keep(&self, module: usize, repeat: Diagnostic) {
        let span = repeat.primary_span();
        self.0
            .borrow_mut()
            .entry((module, span.start(), span.end()))
            .or_insert(repeat);
    }

    /// Whether a repeat is kept at `span` of `module`: the row written there
    /// has an error, so a review of the declaration that writes it, as of
    /// one with any other error, reports nothing more.
    pub(crate) fn holds(&self, module: usize, span: ByteSpan) -> bool {
        self.0
            .borrow()
            .contains_key(&(module, span.start(), span.end()))
    }
}

/// The repeats kept of the rows of the local modules in scope, each with its
/// source: reported as decided diagnostics, on which no fact rests.
pub(crate) fn repeats(program: &Program<'_>) -> Vec<Diagnostic> {
    program
        .repeats
        .0
        .borrow()
        .iter()
        .filter_map(|((module, _, _), diagnostic)| {
            let data = program.modules.get(*module)?;
            (data.in_scope && !data.embedded)
                .then(|| diagnostic.clone().with_source_id(data.source_id.as_ref()))
        })
        .collect()
}

/// The `performs` section whose row is `written`: from its keyword through
/// the end of the row, among the children of `node`.
pub(crate) fn section(node: &vibra_syntax::CstNode, written: Written<'_>) -> ByteSpan {
    node.children()
        .iter()
        .find(|child| child.kind() == SyntaxKind::Performs)
        .map_or(written.node().span(), |section| {
            let start = section
                .children()
                .first()
                .map_or(section.span().start(), |keyword| keyword.span().start());
            ByteSpan::new(start, written.node().span().end())
        })
}

/// `diagnostic` of an owner written in its own member's row, related to the
/// owner's name.
fn owner_related(
    program: &Program<'_>,
    owner: usize,
    diagnostic: Diagnostic,
) -> Diagnostic {
    let Some(data) = program.interfaces.get(owner) else {
        return diagnostic.with_note(
            "the owner of a member is in its row already; a member writes only what it adds",
        );
    };
    let diagnostic = diagnostic.with_note(format!(
        "`{}` owns this member, so it is in the member's row already; a member writes only what it adds",
        data.name
    ));
    match data.view.name() {
        Some(name) => {
            program.related(diagnostic, data.module, name.span(), "the owner")
        }
        None => diagnostic,
    }
}

/// A fault of a written row, still to be reported.
fn fault(diagnostic: Diagnostic) -> NoType {
    NoType::Fault(Box::new(diagnostic))
}
