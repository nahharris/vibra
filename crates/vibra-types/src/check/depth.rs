//! The depth of the closed types instantiation makes.
//!
//! `docs/spec/02-type-system.md`, "Structural types": once its type
//! parameters are replaced by closed types, an instantiated callable's own
//! type, the type of each expression in its body, and each type argument it
//! gives nest at most [`Type::MAX_DEPTH`] levels. A closed type argument
//! under which a type of the callable it instantiates, or of a callable
//! reached from it, nests deeper is `@type.depthExceeded` at the call, the
//! reference, or the widening that gives it.
//!
//! The depth of a type after its type parameters are replaced is the
//! largest of its depth with each parameter counted as one level, and, for
//! each parameter it mentions, the level that parameter sits at plus the
//! depth of its type less one. So the limit binds each type parameter
//! apart: a type parameter `i` of `f` admits a closed type of at most
//! `room(f, i)` levels, where every type of `f` that mentions `i` at level
//! `l` gives `room(f, i) <= 65 - l`, and every instantiation in `f` whose
//! type argument for `j` of `g` mentions `i` at level `l` gives
//! `room(f, i) <= room(g, j) - (l - 1)`. The rooms are the greatest
//! solution, found by lowering them from 64 until nothing changes: each
//! step lowers a room that stays at least zero, so there are finitely many.
//! A closed type argument deeper than the room of its parameter is the
//! fault.

use std::collections::{BTreeMap, BTreeSet};

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_ir::Type;

use super::declare::Program;
use super::generics::{Noted, Param};

/// One record of an instantiation the depth bound reads: written in the
/// body of `caller`, or in a module value or a test when it is `None`, in
/// `module`.
pub(crate) struct Site {
    pub(crate) caller: Option<usize>,
    pub(crate) module: usize,
    /// A [`Noted::Instantiation`] or a [`Noted::Widening`].
    pub(crate) noted: Noted,
    pub(crate) arguments: Vec<Type>,
    pub(crate) span: ByteSpan,
}

/// The deepest level at which each type parameter occurs in `ty`, the
/// outermost type being level one.
fn levels(ty: &Type) -> BTreeMap<usize, usize> {
    let mut found = BTreeMap::new();
    let mut pending = vec![(ty, 1_usize)];
    while let Some((ty, level)) = pending.pop() {
        if let Type::Binder(binder) = ty {
            let deepest = found.entry(*binder).or_insert(level);
            *deepest = (*deepest).max(level);
        }
        let below = level.saturating_add(1);
        pending.extend(ty.components().into_iter().map(|inner| (inner, below)));
    }
    found
}

/// The room of each type parameter of every generic function.
fn rooms(
    program: &Program<'_>,
    sites: &[Site],
    held: &[(usize, Type)],
    expanding: &BTreeSet<Param>,
) -> BTreeMap<Param, usize> {
    let mut rooms = BTreeMap::new();
    for (function, data) in program.functions.iter().enumerate() {
        for binder in 0..data.binders.len() {
            rooms.insert((function, binder), Type::MAX_DEPTH);
        }
    }
    let limit = Type::MAX_DEPTH.saturating_add(1);
    let own = program
        .functions
        .iter()
        .enumerate()
        .filter_map(|(at, data)| {
            let signature = data.signature.clone()?;
            Some((at, Type::function(signature)))
        });
    let held = held.iter().cloned().chain(own);
    for (function, ty) in held {
        for (binder, level) in levels(&ty) {
            if let Some(room) = rooms.get_mut(&(function, binder)) {
                *room = (*room).min(limit.saturating_sub(level));
            }
        }
    }
    // The edges: the room of `from` is at most the room of `to` less
    // `offset`. An edge between two parameters of a cycle that expands one
    // of them is left out, since `@type.expandingInstantiation` reports
    // that cycle.
    let mut edges: Vec<(Param, Param, usize)> = Vec::new();
    for site in sites {
        let (Some(caller), Some(callee)) = (site.caller, callee(site.noted)) else {
            continue;
        };
        for (at, argument) in site.arguments.iter().enumerate() {
            for (binder, level) in levels(argument) {
                let from = (caller, binder);
                let to = (callee, at);
                if expanding.contains(&from) && expanding.contains(&to) {
                    continue;
                }
                edges.push((from, to, level.saturating_sub(1)));
            }
        }
    }
    loop {
        let mut lowered = false;
        for (from, to, offset) in &edges {
            let Some(bound) = rooms.get(to).map(|room| room.saturating_sub(*offset))
            else {
                continue;
            };
            if let Some(room) = rooms.get_mut(from)
                && bound < *room
            {
                *room = bound;
                lowered = true;
            }
        }
        if !lowered {
            return rooms;
        }
    }
}

/// The function a site instantiates.
const fn callee(noted: Noted) -> Option<usize> {
    match noted {
        Noted::Instantiation(function) | Noted::Widening(function) => Some(function),
        Noted::Held => None,
    }
}

/// The diagnostics of every closed type argument deeper than its
/// parameter's room, one for each site, except at a span `reported`
/// already holds a `@type.depthExceeded` for.
pub(crate) fn deep_instantiations(
    program: &Program<'_>,
    sites: &[Site],
    held: &[(usize, Type)],
    expanding: &BTreeSet<Param>,
    reported: &[Diagnostic],
) -> Vec<Diagnostic> {
    let rooms = rooms(program, sites, held, expanding);
    let mut seen: BTreeSet<(usize, usize, usize)> = reported
        .iter()
        .filter(|diagnostic| diagnostic.code() == DiagnosticCode::TypeDepthExceeded)
        .filter_map(|diagnostic| {
            let module = program.modules.iter().position(|module| {
                Some(module.source_id.as_ref()) == diagnostic.source_id()
            })?;
            let span = diagnostic.primary_span();
            Some((module, span.start(), span.end()))
        })
        .collect();
    let mut diagnostics = Vec::new();
    for site in sites {
        let Some(module) = program.modules.get(site.module) else {
            continue;
        };
        if module.embedded || !module.in_scope {
            continue;
        }
        let Some(callee) = callee(site.noted) else {
            continue;
        };
        let deep = site
            .arguments
            .iter()
            .enumerate()
            .find_map(|(at, argument)| {
                if argument.is_open() {
                    return None;
                }
                let room = *rooms.get(&(callee, at))?;
                let depth = argument.depth();
                (depth > room).then_some((at, depth, room))
            });
        let Some((at, depth, room)) = deep else {
            continue;
        };
        if !seen.insert((site.module, site.span.start(), site.span.end())) {
            continue;
        }
        let data = program.functions.get(callee);
        let name = data.map(|data| data.name.clone()).unwrap_or_default();
        let parameter = data
            .and_then(|data| data.binders.get(at).cloned())
            .unwrap_or_default();
        let what = match site.noted {
            Noted::Widening(_) => format!("this widening instantiates `{name}`"),
            _ => format!("this instantiation of `{name}`"),
        };
        diagnostics.push(
            Diagnostic::new(
                DiagnosticCode::TypeDepthExceeded,
                site.span,
                format!(
                    "{what} gives `{parameter}` a type {depth} levels deep, but a type `{name}` makes from it nests more than {} levels unless `{parameter}` is at most {room} levels deep",
                    Type::MAX_DEPTH
                ),
            )
            .with_source_id(module.source_id.as_ref()),
        );
    }
    diagnostics
}
