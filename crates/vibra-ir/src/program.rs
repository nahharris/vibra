//! An executable program: a module set and its entry, with no
//! initializer cycle (`docs/spec/06-runtime.md`, "Module-value
//! initialization").

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use crate::module_set::may_match;
use crate::{
    Callable, CheckedModuleSet, ContractCall, Facts, IrError, Library, LibraryTypes,
    Type, TypeId,
};

/// A module set and the function a run starts in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedProgram {
    module_set: Arc<CheckedModuleSet>,
    entry: usize,
    roots: Vec<usize>,
    reached: Vec<Body>,
    widened: BTreeSet<TypeId>,
    /// The narrowed targets of open destination calls, by body.
    destinations: BTreeMap<Body, BTreeSet<usize>>,
}

/// A body of a module set, whose facts its flow holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Body {
    /// The initializer of the module value at this index.
    Global(usize),
    /// The function at this index: its body and its guards.
    Function(usize),
    /// The closure of this number in the module set's flow.
    Closure(usize),
}

impl From<Callable> for Body {
    fn from(callable: Callable) -> Self {
        match callable {
            Callable::Function(index) => Self::Function(index),
            Callable::Closure(index) => Self::Closure(index),
        }
    }
}

fn facts_of(module_set: &CheckedModuleSet, body: Body) -> Option<&Facts> {
    let flow = module_set.flow();
    match body {
        Body::Global(index) => flow.globals.get(index),
        Body::Function(index) => flow.functions.get(index),
        Body::Closure(index) => flow.closures.get(index).map(|(_, facts)| facts),
    }
}

/// Whether initializing `root` may read `root` again: the bodies its
/// initializer reaches, through reads of other module values, direct and
/// contract calls, and calls of callable values that those bodies created,
/// include a read of it.
fn reaches_itself(module_set: &CheckedModuleSet, root: usize) -> bool {
    let mut visited = BTreeSet::new();
    let mut pending = vec![Body::Global(root)];
    let mut escaped: Vec<(Callable, Type)> = Vec::new();
    let mut indirect: Vec<Type> = Vec::new();
    loop {
        while let Some(owner) = pending.pop() {
            if !visited.insert(owner) {
                continue;
            }
            let Some(facts) = facts_of(module_set, owner) else {
                continue;
            };
            if facts.reads.contains(&root) {
                return true;
            }
            pending.extend(facts.reads.iter().map(|read| Body::Global(*read)));
            pending.extend(facts.calls.iter().map(|call| Body::Function(*call)));
            escaped.extend(facts.values.iter().cloned());
            indirect.extend(facts.indirect.iter().cloned());
        }
        for (callable, created) in &escaped {
            let owner = Body::from(*callable);
            if !visited.contains(&owner)
                && indirect.iter().any(|callee| may_match(created, callee))
            {
                pending.push(owner);
            }
        }
        if pending.is_empty() {
            return false;
        }
    }
}

/// Whether `ty` is a type an entry's caller can hand in: an operation
/// interface value, an `Option` of one, or a record whose fields are such
/// types (`docs/spec/03-effects.md`, "Capability values").
fn is_grant_shape(library: &LibraryTypes, ty: &Type) -> bool {
    let mut pending = vec![ty];
    while let Some(ty) = pending.pop() {
        match ty {
            Type::Interface(..) => {}
            Type::Record(fields) => {
                pending.extend(fields.entries().iter().map(|(_, ty)| ty))
            }
            _ => match library.arguments_of(Library::Option, ty) {
                Some([Type::Interface(..)]) => {}
                _ => return false,
            },
        }
    }
    true
}

impl CheckedProgram {
    /// The program of `module_set` that starts in the function `entry`.
    ///
    /// # Errors
    ///
    /// The entry is not a function of the set, is generic or a contract
    /// member, or takes a labelled input or one that is not a grant its
    /// caller issues: an operation interface value, an `Option` of one, or a
    /// record of such; or the set has an initializer cycle, which names the
    /// first module value on one.
    pub fn for_entry(
        module_set: Arc<CheckedModuleSet>,
        entry: usize,
    ) -> Result<Self, IrError> {
        Self::for_roots(module_set, &[entry])
    }

    /// The program of `module_set` whose roots are the functions `roots`, in
    /// order, each of which a run starts in: the entry of a binary, or the
    /// table of the tests of a workspace. Its entry is the first root, and
    /// each root is held to what [`CheckedProgram::for_entry`] holds an entry
    /// to.
    ///
    /// # Errors
    ///
    /// As [`CheckedProgram::for_entry`] for each root, and
    /// [`IrError::InvalidEntry`] for no root or one named twice.
    pub fn for_roots(
        module_set: Arc<CheckedModuleSet>,
        roots: &[usize],
    ) -> Result<Self, IrError> {
        let Some(&entry) = roots.first() else {
            return Err(IrError::InvalidEntry("a program has no root".to_owned()));
        };
        if roots.iter().collect::<BTreeSet<_>>().len() != roots.len() {
            return Err(IrError::InvalidEntry(
                "a function is a root of a program twice".to_owned(),
            ));
        }
        for root in roots {
            Self::check_root(&module_set, *root)?;
        }
        for (index, global) in module_set.globals().iter().enumerate() {
            if reaches_itself(&module_set, index) {
                return Err(IrError::InitializerCycle {
                    global: index,
                    name: global.name.clone(),
                });
            }
        }
        let mut resolved =
            Self::resolve(&module_set, roots, &BTreeMap::new(), &|_: usize| true);
        let destinations = destination_targets(&module_set, &resolved.0);
        if !destinations.is_empty() {
            resolved =
                Self::resolve(&module_set, roots, &destinations, &|_: usize| true);
        }
        let (reached, widened) = resolved;
        Ok(Self {
            module_set,
            entry,
            roots: roots.to_vec(),
            reached,
            widened,
            destinations,
        })
    }

    /// Holds the function `entry` of `module_set` to what a root is.
    fn check_root(module_set: &CheckedModuleSet, entry: usize) -> Result<(), IrError> {
        let function = module_set
            .functions()
            .get(entry)
            .ok_or(IrError::UnknownFunction(entry))?;
        let signature = &function.signature;
        if !signature.binders().is_empty() || signature.associated().is_some() {
            return Err(IrError::InvalidEntry(format!(
                "`{}` is generic or an interface member",
                function.name
            )));
        }
        let takes_only_grants = match signature.type_info() {
            Type::Fn(callable) => {
                callable.labels.is_empty()
                    && callable
                        .parameters
                        .iter()
                        .all(|ty| is_grant_shape(module_set.library(), ty))
            }
            Type::Proc(callable) => {
                callable.labels.is_empty()
                    && callable
                        .parameters
                        .iter()
                        .all(|ty| is_grant_shape(module_set.library(), ty))
            }
            _ => false,
        };
        if !takes_only_grants {
            return Err(IrError::InvalidEntry(format!(
                "`{}` takes inputs that are not grants",
                function.name
            )));
        }
        Ok(())
    }

    /// The module set.
    #[must_use]
    pub const fn module_set(&self) -> &Arc<CheckedModuleSet> {
        &self.module_set
    }

    /// The entry function's index: the first root.
    #[must_use]
    pub const fn entry(&self) -> usize {
        self.entry
    }

    /// The root functions, in order: the entry alone for the program of a
    /// binary or an expression.
    #[must_use]
    pub fn roots(&self) -> &[usize] {
        &self.roots
    }

    /// Whether the function `function` is a root of the program.
    #[must_use]
    pub fn is_root(&self, function: usize) -> bool {
        self.roots.contains(&function)
    }

    /// The bodies the roots reach, each once: the root functions first, in
    /// their order;
    /// then, body by body in the order of this list, the module values a
    /// body reads, the functions it enters, and the callables it creates as
    /// values, functions before closures, each by ascending index.
    ///
    /// A package implementation of a host member is considered for an
    /// interface receiver only if a reached body widens to its interface. A
    /// callable created as a value is reached whether or not anything calls
    /// it, so the list holds every body a run can enter. A body that nothing
    /// listed reaches is not listed. A later widening releases previously
    /// deferred targets in ascending order at the widening's body.
    #[must_use]
    pub fn reachable(&self) -> Vec<Body> {
        self.reached.clone()
    }

    /// [`CheckedProgram::reachable`], where a body enters a function that a
    /// call of `Equatable` or `Ordered` selecting no implementation
    /// statically may select, or that a comparison of dict keys open in a
    /// type parameter may enter, only if `admitted` holds for it. Every other
    /// edge is the same, so with an `admitted` that always holds the list is
    /// [`CheckedProgram::reachable`]'s.
    ///
    /// A caller that knows which closed types a run can select at uses this
    /// to leave out the implementations of other types.
    #[must_use]
    pub fn reachable_admitting(&self, admitted: &dyn Fn(usize) -> bool) -> Vec<Body> {
        Self::resolve(&self.module_set, &self.roots, &self.destinations, admitted).0
    }

    /// The static target of a call in a body reachable from this entry.
    #[must_use]
    pub fn static_contract_target(&self, call: &ContractCall) -> Option<usize> {
        self.module_set.entry_target(call, &self.widened)
    }

    // An operation interface cannot enter in a constant, and an interface
    // value cannot widen again. Keep a deferred edge until both the call
    // and a widening are reached, in either order. Released targets can
    // themselves expose more calls and widenings.
    fn resolve(
        set: &CheckedModuleSet,
        roots: &[usize],
        selected: &BTreeMap<Body, BTreeSet<usize>>,
        admitted: &dyn Fn(usize) -> bool,
    ) -> (Vec<Body>, BTreeSet<TypeId>) {
        let mut widened = BTreeSet::new();
        let mut deferred: BTreeMap<TypeId, BTreeSet<usize>> = BTreeMap::new();
        let mut reached = Vec::new();
        let mut listed = BTreeSet::new();
        let mut pending = roots
            .iter()
            .map(|root| Body::Function(*root))
            .collect::<VecDeque<_>>();
        while let Some(body) = pending.pop_front() {
            if !listed.insert(body) {
                continue;
            }
            reached.push(body);
            let Some(facts) = facts_of(set, body) else {
                continue;
            };
            // Every field is named: a fact added to the flow is decided here.
            let Facts {
                reads,
                calls: _,
                unconditional,
                structural,
                direct,
                destinations: _,
                candidates,
                models,
                widenings,
                values,
                indirect: _,
                awaited: _,
            } = facts;
            pending.extend(reads.iter().map(|index| Body::Global(*index)));
            let mut calls = unconditional.clone();
            calls.extend(
                structural
                    .iter()
                    .copied()
                    .filter(|target| admitted(*target)),
            );
            calls.extend(direct.iter().map(|(id, _)| *id));
            calls.extend(selected.get(&body).unwrap_or(candidates));
            for interface in widenings {
                if widened.insert(interface.clone())
                    && let Some(waiting) = deferred.remove(interface)
                {
                    calls.extend(waiting);
                }
            }
            for (interface, members) in models {
                if widened.contains(interface) {
                    calls.extend(members);
                } else {
                    deferred
                        .entry(interface.clone())
                        .or_default()
                        .extend(members);
                }
            }
            pending.extend(calls.into_iter().map(Body::Function));
            let created: BTreeSet<Callable> =
                values.iter().map(|(callable, _)| *callable).collect();
            pending.extend(created.into_iter().map(Body::from));
        }
        (reached, widened)
    }
}

/// Narrow only functions whose every possible entry supplies direct type
/// arguments. The first walk overapproximates reachability, so a later
/// caller, a value escape or a contract edge cannot invalidate this union.
/// A closure or a still-open key keeps the conservative member set.
fn destination_targets(
    set: &CheckedModuleSet,
    reached: &[Body],
) -> BTreeMap<Body, BTreeSet<usize>> {
    let mut selected = BTreeMap::<Body, BTreeSet<usize>>::new();
    let mut unknown = BTreeSet::new();
    for facts in reached.iter().filter_map(|body| facts_of(set, *body)) {
        unknown.extend(facts.unconditional.iter().copied());
        unknown.extend(facts.structural.iter().copied());
        unknown.extend(&facts.candidates);
        unknown.extend(facts.models.values().flatten());
        for (callable, _) in &facts.values {
            if let Callable::Function(id) = callable {
                unknown.insert(*id);
            }
        }
        for (id, arguments) in &facts.direct {
            let body = Body::Function(*id);
            let Some(callee) = facts_of(set, body) else {
                continue;
            };
            for call in &callee.destinations {
                let mut key = call.clone();
                key.receiver = call.receiver.instantiate(arguments);
                key.arguments = call
                    .arguments
                    .iter()
                    .map(|ty| ty.instantiate(arguments))
                    .collect();
                if let Some(target) = set.static_contract_target(&key) {
                    selected.entry(body).or_default().insert(target);
                } else {
                    unknown.insert(*id);
                }
            }
        }
    }
    for id in unknown {
        selected.remove(&Body::Function(id));
    }
    selected
}
