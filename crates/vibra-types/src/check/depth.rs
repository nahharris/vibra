//! The depth of the closed types instantiation makes.
//!
//! `docs/spec/02-type-system.md`, "Structural types": once its type
//! parameters, and `Self` and the associated types of an interface member,
//! are replaced by closed types, an instantiated callable's own type, the
//! type of each expression in its body, and each type argument it gives nest
//! at most [`Type::MAX_DEPTH`] levels. The body of a type invariant, of an
//! abstract member's guards and labelled defaults, and of a written bound
//! counts as a callable's. A closed type argument under which a type of the
//! body it instantiates, or of a body reached from it, nests deeper is
//! `@type.depthExceeded` at the call, the reference, the widening, or the
//! construction that gives it.
//!
//! The depth of a type after its open slots are replaced is the largest of
//! its depth with each slot counted as one level, and, for each slot it
//! mentions, the level that slot sits at plus the depth of its type less
//! one. So the limit binds each slot apart: a slot `i` of a body `f` admits a
//! closed type of at most `room(f, i)` levels, where every type of `f` that
//! mentions `i` at level `l` gives `room(f, i) <= 65 - l`, and every
//! instantiation in `f` whose type argument for slot `j` of `g` mentions `i`
//! at level `l` gives `room(f, i) <= room(g, j) - (l - 1)`. The rooms are the
//! greatest solution, found by lowering them from 64 until nothing changes:
//! each step lowers a room that stays at least zero, so there are finitely
//! many. A closed type argument deeper than the room of its slot is the
//! fault.

use std::collections::{BTreeMap, BTreeSet};

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_ir::Type;

use super::declare::Program;
use super::generics::{Body, Noted, Param};

/// One record of an instantiation the depth bound reads: written in
/// `caller`, or in a module value, a test, or at module level when it is
/// `None`, in `module`.
#[derive(Clone)]
pub(crate) struct Site {
    pub(crate) caller: Option<Body>,
    pub(crate) module: usize,
    /// Any [`Noted`] but [`Noted::Held`].
    pub(crate) noted: Noted,
    pub(crate) arguments: Vec<Type>,
    pub(crate) span: ByteSpan,
}

/// One slot of one body.
type Slot = (Body, usize);

/// The slots of a body: its type parameters, and, where `Self` is open,
/// `Self` and the associated types of its interface.
struct Slots {
    binders: Vec<String>,
    associated: Option<Vec<String>>,
}

impl Slots {
    fn of(program: &Program<'_>, body: Body) -> Option<Self> {
        let interface_slots = |interface: usize| {
            program.interfaces.get(interface).map(|data| {
                data.associated
                    .iter()
                    .map(|(name, _)| name.clone())
                    .collect::<Vec<_>>()
            })
        };
        match body {
            Body::Function(function) => {
                let data = program.functions.get(function)?;
                Some(Self {
                    binders: data.binders.clone(),
                    associated: data.contract.and_then(interface_slots),
                })
            }
            Body::Type(ty) => Some(Self {
                binders: program.types.get(ty)?.params.clone(),
                associated: None,
            }),
            Body::Interface(interface) => Some(Self {
                binders: program.interfaces.get(interface)?.params.clone(),
                associated: interface_slots(interface),
            }),
            Body::Member(interface, member) => Some(Self {
                binders: program
                    .interfaces
                    .get(interface)?
                    .members
                    .get(member)?
                    .binders
                    .clone(),
                associated: interface_slots(interface),
            }),
        }
    }

    fn count(&self) -> usize {
        self.binders.len()
            + self
                .associated
                .as_ref()
                .map_or(0, |associated| associated.len() + 1)
    }

    /// The slot an open leaf of a type of this body stands for.
    fn slot(&self, ty: &Type) -> Option<usize> {
        match ty {
            Type::Binder(binder) => Some(*binder),
            Type::SelfType if self.associated.is_some() => Some(self.binders.len()),
            Type::Associated(name) => self
                .associated
                .as_ref()?
                .iter()
                .position(|found| found == name)
                .map(|at| self.binders.len() + 1 + at),
            _ => None,
        }
    }

    fn name(&self, slot: usize) -> String {
        if let Some(name) = self.binders.get(slot) {
            return name.clone();
        }
        match slot.checked_sub(self.binders.len() + 1) {
            None => "Self".to_owned(),
            Some(at) => self
                .associated
                .as_ref()
                .and_then(|associated| associated.get(at).cloned())
                .unwrap_or_default(),
        }
    }
}

/// The deepest level at which each slot of `slots` occurs in `ty`, the
/// outermost type being level one.
fn levels(ty: &Type, slots: &Slots) -> BTreeMap<usize, usize> {
    let mut found = BTreeMap::new();
    let mut pending = vec![(ty, 1_usize)];
    while let Some((ty, level)) = pending.pop() {
        if let Some(slot) = slots.slot(ty) {
            let deepest = found.entry(slot).or_insert(level);
            *deepest = (*deepest).max(level);
        }
        let below = level.saturating_add(1);
        pending.extend(ty.components().into_iter().map(|inner| (inner, below)));
    }
    found
}

/// Every body of the program with its slots.
fn bodies(program: &Program<'_>) -> BTreeMap<Body, Slots> {
    let functions = (0..program.functions.len()).map(Body::Function);
    let types = (0..program.types.len()).map(Body::Type);
    let interfaces =
        program
            .interfaces
            .iter()
            .enumerate()
            .flat_map(|(interface, data)| {
                std::iter::once(Body::Interface(interface)).chain(
                    (0..data.members.len())
                        .map(move |member| Body::Member(interface, member)),
                )
            });
    functions
        .chain(types)
        .chain(interfaces)
        .filter_map(|body| Some((body, Slots::of(program, body)?)))
        .collect()
}

/// The own type of a body that is a callable.
fn own_type(program: &Program<'_>, body: Body) -> Option<Type> {
    match body {
        Body::Function(function) => program
            .functions
            .get(function)?
            .signature
            .clone()
            .map(Type::function),
        Body::Member(interface, member) => {
            let data = program.interfaces.get(interface)?.members.get(member)?;
            Some(Type::function(data.signature.clone()))
        }
        Body::Type(_) | Body::Interface(_) => None,
    }
}

/// The room of each slot of every body.
fn rooms(
    program: &Program<'_>,
    bodies: &BTreeMap<Body, Slots>,
    sites: &[Site],
    held: &[(Body, Type)],
    expanding: &BTreeSet<Param>,
) -> BTreeMap<Slot, usize> {
    let mut rooms = BTreeMap::new();
    for (body, slots) in bodies {
        for slot in 0..slots.count() {
            rooms.insert((*body, slot), Type::MAX_DEPTH);
        }
    }
    let limit = Type::MAX_DEPTH.saturating_add(1);
    let own = bodies
        .keys()
        .filter_map(|body| Some((*body, own_type(program, *body)?)));
    let held = held.iter().cloned().chain(own);
    for (body, ty) in held {
        let Some(slots) = bodies.get(&body) else {
            continue;
        };
        for (slot, level) in levels(&ty, slots) {
            if let Some(room) = rooms.get_mut(&(body, slot)) {
                *room = (*room).min(limit.saturating_sub(level));
            }
        }
    }
    // The edges: the room of `from` is at most the room of `to` less
    // `offset`. An edge between two parameters of a cycle that expands one
    // of them is left out, since `@type.expandingInstantiation` reports
    // that cycle.
    let expanding = |slot: &Slot| match slot {
        (Body::Function(function), binder) => expanding.contains(&(*function, *binder)),
        _ => false,
    };
    let mut edges: Vec<(Slot, Slot, usize)> = Vec::new();
    for site in sites {
        let (Some(caller), Some(callee)) = (site.caller, callee(site.noted)) else {
            continue;
        };
        let Some(slots) = bodies.get(&caller) else {
            continue;
        };
        for (at, argument) in site.arguments.iter().enumerate() {
            for (slot, level) in levels(argument, slots) {
                let from = (caller, slot);
                let to = (callee, at);
                if expanding(&from) && expanding(&to) {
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

/// The body a site instantiates.
const fn callee(noted: Noted) -> Option<Body> {
    match noted {
        Noted::Instantiation(function) => Some(Body::Function(function)),
        Noted::Widening(body) | Noted::Selection(body) => Some(body),
        Noted::Construction(ty) => Some(Body::Type(ty)),
        Noted::Held => None,
    }
}

/// The name of a body in a diagnostic.
fn body_name(program: &Program<'_>, body: Body) -> String {
    let name = match body {
        Body::Function(function) => program
            .functions
            .get(function)
            .map(|data| data.name.clone()),
        Body::Type(ty) => program.types.get(ty).map(|data| data.name.clone()),
        Body::Interface(interface) => program
            .interfaces
            .get(interface)
            .map(|data| data.name.clone()),
        Body::Member(interface, member) => {
            program.interfaces.get(interface).and_then(|data| {
                let member = data.members.get(member)?;
                Some(format!("{}.{}", data.name, member.name))
            })
        }
    };
    name.unwrap_or_default()
}

/// The diagnostics of every closed type argument deeper than its slot's
/// room, one for each site, except at a span `reported` already holds a
/// `@type.depthExceeded` for.
pub(crate) fn deep_instantiations(
    program: &Program<'_>,
    sites: &[Site],
    held: &[(Body, Type)],
    expanding: &BTreeSet<Param>,
    reported: &[Diagnostic],
) -> Vec<Diagnostic> {
    let bodies = bodies(program);
    let rooms = rooms(program, &bodies, sites, held, expanding);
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
        let name = body_name(program, callee);
        let parameter = bodies
            .get(&callee)
            .map(|slots| slots.name(at))
            .unwrap_or_default();
        let what = match site.noted {
            Noted::Widening(_) => format!("this widening instantiates `{name}`, and"),
            Noted::Selection(_) => {
                format!(
                    "this call selects an implementation, instantiates `{name}`, and"
                )
            }
            Noted::Construction(_) => {
                format!("this construction instantiates the invariant of `{name}`, and")
            }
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
