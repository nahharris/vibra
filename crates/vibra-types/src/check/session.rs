//! A checking session: what one check of a thread hands the next.
//!
//! A check is a function of its input, and a session changes no check: with
//! one open, a check answers from the session's last check what that check
//! already decided, and checks the rest as it always does. What it reuses is
//! decided by declaration.
//!
//! # Units
//!
//! Each pass over the bodies ([`super::lower`]) is a sequence of units: the
//! contracts no function holds, then each function, each module value, and
//! each test. A unit reads the declarations as their headers give them
//! ([`Program`]), the layout of its pass ([`Layout`]), and the text of its
//! own declaration. It reads no other body and nothing an earlier unit
//! left, and it only adds to its pass. So two checks that agree on the
//! headers, the layout, and a unit's text agree on the unit.
//!
//! A unit also hands the program the bound goals, row repeats, and row
//! warnings it finds, each kept once whoever finds it first, and hands the
//! recording its checked edges. The session notes every one a unit hands
//! over, kept or not, and hands them over again in the same order when it
//! answers the unit, so what is kept, and in which order, is what checking
//! the unit keeps.
//!
//! # What a check must share with the last one
//!
//! The session holds one check, the last one it kept. The next check reuses
//! its units when all of this holds:
//!
//! - the graph is the same, the bytes of the local modules apart: the
//!   package, the units, their kinds, packages, dependencies and modules,
//!   and the whole embedded library;
//! - every local module that differs has the same length, parses without a
//!   diagnostic before and after, differs only inside the bodies of its
//!   functions and tests, and has the same syntax tree, kind by kind and
//!   span by span, outside the bodies that differ;
//! - what the headers are read against is the same: the units checked, the
//!   choices resolution paired, the prelude, the roles, and the library;
//! - the declarations read are the same: as many of each kind, each body
//!   where it was, and the same provisional layout.
//!
//! The headers are a function of the text outside the bodies and of what
//! they are read against, so they are then the same, and each unit whose
//! body holds no differing byte has the text it had. Those units are
//! answered from the last check, in the provisional pass; in the settled
//! pass too when the settled layout, which holds the constants and the
//! standard-library declarations skipped, is the same. The units of the
//! bodies that differ are checked. Everything after the two passes runs as
//! in any check, over the passes as checked.
//!
//! When moreover each differing byte lies in an integer, float, string, or
//! character literal, the last check's resolution is the resolution of the
//! new input, since resolution reads no literal of a body, and the check
//! does not resolve again.
//!
//! Any other difference is checked whole. A whole check replaces what the
//! session holds, unless one of the modules it found changed does not parse:
//! the session then keeps the check before the edit, so that the repair of
//! the edit is compared with the text the edit started from.
//!
//! A session answers only the checks that record no facts
//! ([`super::without_facts`]): a recording takes the facts of every node of
//! every body, which no unit of an earlier check hands over.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;

use vibra_diagnostics::{ByteSpan, Diagnostic};
use vibra_ir::Library;
use vibra_resolve::{Resolution, ResolveInput, SourceUnit, resolve};
use vibra_syntax::{CstNode, Document, SyntaxKind};

use super::declare::{
    BoundGoal, BuildInputs, PackageName, Program, Source, parse_all, parse_one,
};
use super::expr::Layout;
use super::facts::{self, CheckedEdge};
use super::lower::{self, Pass};

/// One part of a pass that is checked on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Unit {
    /// The guards and labelled defaults of the abstract members of the local
    /// interfaces, and the invariants of the types.
    Contracts,
    /// A function, by program index.
    Function(usize),
    /// A module value, by program index.
    Value(usize),
    /// A test, by program index.
    Test(usize),
}

/// The two passes over the bodies whose units a session answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    /// The pass under the provisional layout.
    Provisional,
    /// The pass under the settled layout.
    Settled,
}

/// One pass of a check a session may answer units of.
pub(crate) type Stage<'r> = (&'r Reuse, Phase);

/// Why a check in a session was checked whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckFallback {
    /// The check records facts, which no earlier check hands over.
    Facts,
    /// The session held no check.
    First,
    /// The graph is not the one last checked: the package, a unit, a
    /// module's path or identity, or the embedded library differs.
    Graph,
    /// A module differs outside the bodies of its functions and tests, in
    /// its length, or in the syntax around a body, or does not parse.
    Edit,
    /// What the headers are read against differs: the units checked, a
    /// choice resolution paired, the prelude, a role, or the library.
    Context,
    /// The declarations read differ.
    Declarations,
}

/// What the last check of a [`CheckSession`] reused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckReuse {
    fallback: Option<CheckFallback>,
    resolution: bool,
    settled: bool,
    reused: usize,
    checked: usize,
    kept: bool,
}

impl CheckReuse {
    /// Why the check was checked whole; `None` when it answered the units of
    /// the bodies that do not differ from the session's last check.
    #[must_use]
    pub const fn fallback(&self) -> Option<CheckFallback> {
        self.fallback
    }

    /// Whether the check took the last check's resolution and did not
    /// resolve.
    #[must_use]
    pub const fn resolution_reused(&self) -> bool {
        self.resolution
    }

    /// Whether the settled layout is the last check's, so that the settled
    /// pass answered units too.
    #[must_use]
    pub const fn settled_reused(&self) -> bool {
        self.settled
    }

    /// The number of units of the settled pass answered from the last check.
    #[must_use]
    pub const fn units_reused(&self) -> usize {
        self.reused
    }

    /// The number of units of the settled pass checked.
    #[must_use]
    pub const fn units_checked(&self) -> usize {
        self.checked
    }

    /// Whether the session holds this check for the next one. It does not
    /// when the check records facts, and when a module the check found
    /// changed does not parse: the session then still holds the check
    /// before it.
    #[must_use]
    pub const fn kept(&self) -> bool {
        self.kept
    }
}

/// What a unit hands the program and the recording besides its part of the
/// pass, in the order handed.
#[derive(Default)]
struct Effects {
    goals: Vec<BoundGoal>,
    repeats: Vec<(usize, Diagnostic)>,
    warnings: Vec<(usize, ByteSpan, Diagnostic)>,
    edges: Vec<CheckedEdge>,
}

impl Effects {
    /// Hands `program` and the recording what the unit handed them.
    fn replay(&self, program: &Program<'_>) {
        for goal in &self.goals {
            program.keep_goal(goal.clone());
        }
        for (module, repeat) in &self.repeats {
            program.repeats.keep(*module, repeat.clone());
        }
        for (module, span, warning) in &self.warnings {
            program
                .callable_warnings
                .keep(*module, *span, warning.clone());
        }
        facts::replay_edges(&self.edges);
    }
}

/// One checked unit: its part of the pass and what it handed over.
struct Fragment {
    pass: Pass,
    effects: Effects,
}

/// The body of one function or test: where it is in its module, and its
/// unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Region {
    start: usize,
    end: usize,
    unit: Unit,
}

/// The declarations a check read, as far as two checks must agree on them
/// beyond their text.
#[derive(PartialEq)]
struct Shape {
    /// The number of modules, types, functions, module values, tests,
    /// interfaces, and implementations.
    counts: [usize; 7],
    /// The bodies of each module, in written order.
    regions: Vec<Vec<Region>>,
    /// Whether no two bodies of a module overlap.
    disjoint: bool,
    /// The provisional layout.
    provisional: Layout,
}

impl Shape {
    fn of(program: &Program<'_>) -> Self {
        let mut regions = vec![Vec::new(); program.modules.len()];
        let mut place = |module: usize, node: &CstNode, unit: Unit| {
            if let Some(list) = regions.get_mut(module) {
                list.push(Region {
                    start: node.span().start(),
                    end: node.span().end(),
                    unit,
                });
            }
        };
        for (index, data) in program.functions.iter().enumerate() {
            if let Some(body) = data.view.body() {
                place(data.module, body.node(), Unit::Function(index));
            }
        }
        for (index, data) in program.tests.iter().enumerate() {
            if let Some(body) = data.view.body() {
                place(data.module, body.node(), Unit::Test(index));
            }
        }
        let mut disjoint = true;
        for list in &mut regions {
            list.sort_by_key(|region| (region.start, region.end));
            disjoint &= list
                .iter()
                .zip(list.iter().skip(1))
                .all(|(before, after)| before.end <= after.start);
        }
        Self {
            counts: [
                program.modules.len(),
                program.types.len(),
                program.functions.len(),
                program.values.len(),
                program.tests.len(),
                program.interfaces.len(),
                program.impls.len(),
            ],
            regions,
            disjoint,
            provisional: lower::layout(program),
        }
    }
}

/// What the headers of a check were read against, beside the text
/// ([`BuildInputs`]).
#[derive(PartialEq)]
struct Context {
    local: PackageName,
    embedded: PackageName,
    units: Vec<String>,
    chosen: BTreeMap<String, String>,
    prelude: Vec<(String, String, String)>,
    str_role: Option<(String, String)>,
    bool_role: Option<(String, String)>,
    library: Vec<(Library, String, String)>,
}

impl Context {
    fn of(inputs: &BuildInputs<'_>) -> Self {
        Self {
            local: inputs.local.clone(),
            embedded: inputs.embedded.clone(),
            units: inputs.units.to_vec(),
            chosen: inputs.chosen.clone(),
            prelude: inputs.prelude.clone(),
            str_role: inputs.str_role.clone(),
            bool_role: inputs.bool_role.clone(),
            library: inputs.library.clone(),
        }
    }
}

/// One check a session holds.
struct State {
    assembly: Option<Arc<vibra_ir::CheckedModuleSet>>,
    input: ResolveInput,
    sources: Vec<Source>,
    /// The document of each source; one is `None` only while a check has it.
    documents: Vec<Option<Document>>,
    resolution: Rc<Resolution>,
    context: Context,
    shape: Shape,
    /// The settled layout.
    settled: Layout,
    /// The units of the provisional pass, each reduced to what the check
    /// reads of that pass.
    provisional_units: BTreeMap<Unit, Rc<Fragment>>,
    /// The units of the settled pass.
    settled_units: BTreeMap<Unit, Rc<Fragment>>,
}

/// The session of a thread: the check it holds, and what its last check
/// reused.
#[derive(Default)]
struct Slot {
    state: Option<State>,
    last: Option<CheckReuse>,
}

thread_local! {
    /// The innermost open session of this thread.
    static SESSION: RefCell<Option<Slot>> = const { RefCell::new(None) };
    /// What the unit being checked for a session hands over.
    static CAPTURE: RefCell<Option<Effects>> = const { RefCell::new(None) };
}

/// A checking session of the current thread.
///
/// While one is open, each check the thread runs without recording facts
/// ([`super::without_facts`]) answers from the session's last check every
/// declaration that check already decided, and checks the rest; its result
/// is the result of the same check with no session. [`Self::last`] says what
/// the last check reused. The session holds one check, so its size is
/// bounded by one workspace; it ends when it is dropped.
///
/// A session belongs to the thread that opened it. Sessions nest: one
/// opened while another is open answers the checks until it is dropped, and
/// the outer one then goes on with the check it held. Drop them in the
/// reverse of the order they were opened in.
pub struct CheckSession {
    outer: Option<Slot>,
    /// A session is the state of one thread.
    thread: PhantomData<*const ()>,
}

impl CheckSession {
    /// Opens a session that holds no check.
    #[must_use]
    pub fn open() -> Self {
        let outer =
            SESSION.with(|session| session.borrow_mut().replace(Slot::default()));
        Self {
            outer,
            thread: PhantomData,
        }
    }

    /// What the last check run in this session reused; `None` before the
    /// first one.
    #[must_use]
    pub fn last(&self) -> Option<CheckReuse> {
        SESSION.with(|session| {
            session.borrow().as_ref().and_then(|slot| slot.last.clone())
        })
    }

    /// Drops the check the session holds: the next one is checked whole.
    pub fn forget(&self) {
        SESSION.with(|session| {
            if let Some(slot) = session.borrow_mut().as_mut() {
                slot.state = None;
            }
        });
    }
}

impl Drop for CheckSession {
    fn drop(&mut self) {
        let outer = self.outer.take();
        // The thread's storage is gone when the thread ends first.
        let _ = SESSION.try_with(|session| {
            if let Ok(mut session) = session.try_borrow_mut() {
                *session = outer;
            }
        });
    }
}

impl std::fmt::Debug for CheckSession {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CheckSession")
            .field("last", &self.last())
            .finish_non_exhaustive()
    }
}

/// Runs `body` with no session open on this thread: a check that is no step
/// of the workspace's, such as the review of the embedded library.
pub(crate) fn suspended<R>(body: impl FnOnce() -> R) -> R {
    let outer = SESSION.with(|session| session.borrow_mut().take());
    let value = body();
    SESSION.with(|session| *session.borrow_mut() = outer);
    value
}

/// Notes `goal` as handed over by the unit being checked for a session.
pub(crate) fn note_goal(goal: &BoundGoal) {
    CAPTURE.with(|capture| {
        if let Some(effects) = capture.borrow_mut().as_mut() {
            effects.goals.push(goal.clone());
        }
    });
}

/// Notes the row repeat `repeat`, found in `module`, as handed over by the
/// unit being checked for a session.
pub(crate) fn note_repeat(module: usize, repeat: &Diagnostic) {
    CAPTURE.with(|capture| {
        if let Some(effects) = capture.borrow_mut().as_mut() {
            effects.repeats.push((module, repeat.clone()));
        }
    });
}

/// Notes the row warning `warning`, found in `module` at `span`, as handed
/// over by the unit being checked for a session.
pub(crate) fn note_warning(module: usize, span: ByteSpan, warning: &Diagnostic) {
    CAPTURE.with(|capture| {
        if let Some(effects) = capture.borrow_mut().as_mut() {
            effects.warnings.push((module, span, warning.clone()));
        }
    });
}

/// Runs `check` and answers what it handed the program and the recording.
fn capture(check: impl FnOnce()) -> Effects {
    let outer = CAPTURE.with(|capture| capture.replace(Some(Effects::default())));
    let mark = facts::edge_mark();
    check();
    let mut effects = CAPTURE
        .with(|capture| capture.replace(outer))
        .unwrap_or_default();
    effects.edges = facts::edges_since(mark);
    effects
}

/// Checks `unit` of a pass into `pass` with `check`, or, with a `stage`,
/// answers it from the session's last check when that check decides it.
pub(crate) fn unit(
    stage: Option<Stage<'_>>,
    program: &Program<'_>,
    pass: &mut Pass,
    unit: Unit,
    check: impl FnOnce(&mut Pass),
) {
    match stage {
        Some((reuse, phase)) => reuse.unit(phase, program, pass, unit, check),
        None => check(pass),
    }
}

/// How the units of a check are decided.
enum Plan {
    /// Every unit is checked.
    Whole(CheckFallback),
    /// The units of these bodies are checked, and every other unit is
    /// answered from the last check.
    Units(BTreeSet<Unit>),
}

/// What the modules that differ from the last check's differ in.
struct Difference {
    /// The units whose body holds a differing byte.
    changed: BTreeSet<Unit>,
    /// Whether every differing byte lies in a literal of a body whose syntax
    /// tree is the one it was.
    literal: bool,
}

/// The units a check has decided so far, for the next one.
#[derive(Default)]
struct Decided {
    provisional_units: BTreeMap<Unit, Rc<Fragment>>,
    settled_units: BTreeMap<Unit, Rc<Fragment>>,
    reused: usize,
    checked: usize,
}

/// The reuse of one check: the session's last check, what the check shares
/// with it, and the units it decides for the next.
pub(crate) struct Reuse {
    assembly: RefCell<Option<Arc<vibra_ir::CheckedModuleSet>>>,
    last: Option<State>,
    /// Whether the graph is the last check's, the bytes of the local
    /// modules apart, so that the sources are its sources one for one.
    aligned: bool,
    /// Which documents are the last check's own.
    moved: Vec<bool>,
    /// The sources whose bytes differ.
    changed: Vec<usize>,
    /// What the modules that differ differ in; `None` when one of them
    /// differs in more than the bodies of its functions and tests.
    difference: Option<Difference>,
    plan: Plan,
    /// Whether the check took the last check's resolution.
    resolved: bool,
    /// Whether the settled layout is the last check's.
    settled: Cell<bool>,
    shape: Option<Shape>,
    context: Option<Context>,
    layout: RefCell<Option<Layout>>,
    decided: RefCell<Decided>,
}

/// Opens the reuse of one check: `None` when the thread has no session
/// open, and when the check records facts.
pub(crate) fn begin() -> Option<Reuse> {
    SESSION.with(|session| {
        let mut session = session.borrow_mut();
        let slot = session.as_mut()?;
        if !facts::off() {
            slot.last = Some(CheckReuse {
                fallback: Some(CheckFallback::Facts),
                resolution: false,
                settled: false,
                reused: 0,
                checked: 0,
                kept: false,
            });
            return None;
        }
        Some(Reuse {
            assembly: RefCell::default(),
            last: slot.state.take(),
            aligned: false,
            moved: Vec::new(),
            changed: Vec::new(),
            difference: None,
            plan: Plan::Whole(CheckFallback::First),
            resolved: false,
            settled: Cell::new(false),
            shape: None,
            context: None,
            layout: RefCell::new(None),
            decided: RefCell::new(Decided::default()),
        })
    })
}

impl Reuse {
    /// The document of each of `sources`, the sources of `input`: the last
    /// check's own where the bytes are the same, parsed otherwise.
    pub(crate) fn parse(
        &mut self,
        input: &ResolveInput,
        sources: &[Source],
    ) -> Vec<Document> {
        let Some(last) = self.last.as_mut().filter(|last| {
            same_graph(&last.input, input) && last.sources.len() == sources.len()
        }) else {
            return parse_all(sources);
        };
        self.aligned = true;
        let mut difference = Some(Difference {
            changed: BTreeSet::new(),
            literal: true,
        });
        let mut documents = Vec::with_capacity(sources.len());
        for (index, source) in sources.iter().enumerate() {
            let same = last
                .sources
                .get(index)
                .is_some_and(|before| before.bytes == source.bytes);
            let kept = if same {
                last.documents.get_mut(index).and_then(Option::take)
            } else {
                None
            };
            self.moved.push(kept.is_some());
            let document = kept.unwrap_or_else(|| parse_one(source));
            if !same {
                self.changed.push(index);
                difference = difference.and_then(|difference| {
                    module_difference(last, index, source, &document, difference)
                });
            }
            documents.push(document);
        }
        self.difference = difference;
        documents
    }

    /// The resolution of `input`: the last check's when the input differs
    /// from its input only in literals of bodies, resolved otherwise.
    pub(crate) fn resolution(&mut self, input: &ResolveInput) -> Rc<Resolution> {
        let literal = self.aligned
            && self
                .difference
                .as_ref()
                .is_some_and(|difference| difference.literal);
        let kept = self
            .last
            .as_ref()
            .filter(|_| literal)
            .map(|last| Rc::clone(&last.resolution));
        match kept {
            Some(resolution) => {
                #[cfg(all(test, debug_assertions))]
                assert!(
                    *resolution == resolve(input),
                    "a session kept a resolution that is not the input's"
                );
                self.resolved = true;
                resolution
            }
            None => Rc::new(resolve(input)),
        }
    }

    /// Decides the units of the check from the `program` its headers gave,
    /// read against `inputs`.
    pub(crate) fn admit(&mut self, program: &Program<'_>, inputs: &BuildInputs<'_>) {
        let shape = Shape::of(program);
        let context = Context::of(inputs);
        self.plan = self.decide(&shape, &context);
        self.shape = Some(shape);
        self.context = Some(context);
    }

    fn decide(&self, shape: &Shape, context: &Context) -> Plan {
        let Some(last) = self.last.as_ref() else {
            return Plan::Whole(CheckFallback::First);
        };
        if !self.aligned {
            return Plan::Whole(CheckFallback::Graph);
        }
        let Some(difference) = self.difference.as_ref() else {
            return Plan::Whole(CheckFallback::Edit);
        };
        if last.context != *context {
            return Plan::Whole(CheckFallback::Context);
        }
        if !shape.disjoint || last.shape != *shape {
            return Plan::Whole(CheckFallback::Declarations);
        }
        Plan::Units(difference.changed.clone())
    }

    /// Takes the settled `layout` of the check: the settled pass answers
    /// units only when it is the last check's.
    pub(crate) fn settle(&self, layout: &Layout) {
        let same = matches!(self.plan, Plan::Units(_))
            && self
                .last
                .as_ref()
                .is_some_and(|last| last.settled == *layout);
        self.settled.set(same);
        *self.layout.borrow_mut() = Some(layout.clone());
    }

    /// The unit the last check decided for this one, when it did.
    pub(super) fn previous_set(&self) -> Option<&vibra_ir::CheckedModuleSet> {
        self.last.as_ref()?.assembly.as_deref()
    }

    pub(super) fn remember_set(&self, set: &Arc<vibra_ir::CheckedModuleSet>) {
        self.assembly.replace(Some(Arc::clone(set)));
    }

    fn kept(&self, phase: Phase, unit: Unit) -> Option<Rc<Fragment>> {
        let Plan::Units(changed) = &self.plan else {
            return None;
        };
        if changed.contains(&unit) {
            return None;
        }
        let last = self.last.as_ref()?;
        match phase {
            Phase::Provisional => last.provisional_units.get(&unit).cloned(),
            Phase::Settled if self.settled.get() => {
                last.settled_units.get(&unit).cloned()
            }
            Phase::Settled => None,
        }
    }

    fn unit(
        &self,
        phase: Phase,
        program: &Program<'_>,
        pass: &mut Pass,
        unit: Unit,
        check: impl FnOnce(&mut Pass),
    ) {
        let kept = self.kept(phase, unit);
        let reused = kept.is_some();
        let fragment = kept.unwrap_or_else(|| {
            let mut part = pass.scratch();
            let effects = capture(|| check(&mut part));
            if phase == Phase::Provisional {
                part.reduce();
            }
            Rc::new(Fragment {
                pass: part,
                effects,
            })
        });
        if reused {
            fragment.effects.replay(program);
        }
        pass.absorb(fragment.pass.clone());
        let mut decided = self.decided.borrow_mut();
        match phase {
            Phase::Provisional => {
                decided.provisional_units.insert(unit, fragment);
            }
            Phase::Settled => {
                decided.settled_units.insert(unit, fragment);
                if reused {
                    decided.reused += 1;
                } else {
                    decided.checked += 1;
                }
            }
        }
    }

    /// Ends the check of `input`, whose sources are `sources`, parsed as
    /// `documents` and resolved as `resolution`: the session holds it for
    /// the next check, unless a module it found changed does not parse.
    pub(crate) fn finish(
        self,
        input: &ResolveInput,
        sources: Vec<Source>,
        documents: Vec<Document>,
        resolution: Rc<Resolution>,
    ) {
        let decided = self.decided.into_inner();
        let broken = self.aligned
            && self.changed.iter().any(|index| {
                documents
                    .get(*index)
                    .is_none_or(|document| !document.diagnostics().is_empty())
            });
        let report = CheckReuse {
            fallback: match self.plan {
                Plan::Whole(fallback) => Some(fallback),
                Plan::Units(_) => None,
            },
            resolution: self.resolved,
            settled: self.settled.get(),
            reused: decided.reused,
            checked: decided.checked,
            kept: !broken,
        };
        let state = if broken {
            // The session keeps the check before the edit, with the
            // documents this check took from it.
            self.last.map(|mut last| {
                for (index, document) in documents.into_iter().enumerate() {
                    if self.moved.get(index).copied().unwrap_or(false)
                        && let Some(slot) = last.documents.get_mut(index)
                    {
                        *slot = Some(document);
                    }
                }
                last
            })
        } else {
            match (self.shape, self.context, self.layout.into_inner()) {
                (Some(shape), Some(context), Some(settled)) => Some(State {
                    assembly: self.assembly.into_inner(),
                    input: input.clone(),
                    sources,
                    documents: documents.into_iter().map(Some).collect(),
                    resolution,
                    context,
                    shape,
                    settled,
                    provisional_units: decided.provisional_units,
                    settled_units: decided.settled_units,
                }),
                _ => None,
            }
        };
        SESSION.with(|session| {
            if let Some(slot) = session.borrow_mut().as_mut() {
                slot.state = state;
                slot.last = Some(report);
            }
        });
    }
}

/// Whether `left` and `right` are one graph, the bytes of the modules of
/// their units apart: every other part of a [`ResolveInput`], the embedded
/// library whole.
fn same_graph(left: &ResolveInput, right: &ResolveInput) -> bool {
    left.package() == right.package()
        && left.embedded() == right.embedded()
        && left.units().len() == right.units().len()
        && left
            .units()
            .iter()
            .zip(right.units())
            .all(|(left, right)| same_unit(left, right))
}

/// Whether `left` and `right` are one unit, the bytes of their modules
/// apart: every other part of a [`SourceUnit`].
fn same_unit(left: &SourceUnit, right: &SourceUnit) -> bool {
    left.name() == right.name()
        && left.kind() == right.kind()
        && left.package() == right.package()
        && left.dependencies() == right.dependencies()
        && left.modules().len() == right.modules().len()
        && left
            .modules()
            .iter()
            .zip(right.modules())
            .all(|(left, right)| {
                left.path() == right.path() && left.source_id() == right.source_id()
            })
}

/// Adds to `difference` what the source `index`, now `source` parsed as
/// `document`, differs in from what `last` checked. `None` when it differs
/// in more than the bodies of its functions and tests.
fn module_difference(
    last: &State,
    index: usize,
    source: &Source,
    document: &Document,
    mut difference: Difference,
) -> Option<Difference> {
    let before = last.sources.get(index)?;
    let before_document = last.documents.get(index)?.as_ref()?;
    let regions = last.shape.regions.get(index)?;
    if !last.shape.disjoint
        || !before_document.diagnostics().is_empty()
        || !document.diagnostics().is_empty()
    {
        return None;
    }
    let (old, new) = (before.bytes.as_slice(), source.bytes.as_slice());
    if old.len() != new.len() {
        return None;
    }
    // The text outside the bodies is the same, and so is each body but
    // these.
    let mut changed = Vec::new();
    let mut differing = 0;
    let mut cursor = 0;
    for region in regions {
        if region.start < cursor
            || old.get(cursor..region.start)? != new.get(cursor..region.start)?
        {
            return None;
        }
        let count = differing_bytes(
            old.get(region.start..region.end)?,
            new.get(region.start..region.end)?,
        );
        if count > 0 {
            changed.push(*region);
            differing += count;
        }
        cursor = region.end;
    }
    if old.get(cursor..)? != new.get(cursor..)? {
        return None;
    }
    // The source cache shares a root across distinct texts only when
    // every edit was a successful same-kind body number replacement.
    if std::ptr::eq(before_document.root()?, document.root()?) {
        difference
            .changed
            .extend(changed.iter().map(|region| region.unit));
        return Some(difference);
    }
    // The tree outside those bodies is the same, and so is the place of
    // each of them in it. Inside one, a tree that is the same and differs
    // only in the text of its literals is a body resolution reads alike.
    let mut alike = true;
    let mut literal = 0;
    let mut pairs = vec![(before_document.root()?, document.root()?, false)];
    while let Some((left, right, inside)) = pairs.pop() {
        let span = left.span();
        if left.kind() != right.kind() || span != right.span() {
            if !inside {
                return None;
            }
            alike = false;
            continue;
        }
        let inside = inside
            || (left.kind() == SyntaxKind::Body
                && changed.iter().any(|region| {
                    region.start == span.start() && region.end == span.end()
                }));
        if left.children().len() != right.children().len() {
            if !inside {
                return None;
            }
            alike = false;
            continue;
        }
        if inside && left.children().is_empty() {
            let count = differing_bytes(
                old.get(span.start()..span.end())?,
                new.get(span.start()..span.end())?,
            );
            if matches!(
                left.kind(),
                SyntaxKind::Integer
                    | SyntaxKind::Float
                    | SyntaxKind::String
                    | SyntaxKind::Character
            ) {
                literal += count;
            } else if count > 0 {
                alike = false;
            }
        }
        pairs.extend(
            left.children()
                .iter()
                .zip(right.children())
                .map(|(left, right)| (left, right, inside)),
        );
    }
    difference
        .changed
        .extend(changed.iter().map(|region| region.unit));
    difference.literal &= alike && literal == differing;
    Some(difference)
}

/// The number of places at which `left` and `right`, of one length, differ.
fn differing_bytes(left: &[u8], right: &[u8]) -> usize {
    left.iter()
        .zip(right)
        .filter(|(left, right)| left != right)
        .count()
}
