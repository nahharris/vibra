//! Lowering: the checked bodies and the supported declarations become one
//! [`CheckedModuleSet`].
//!
//! The checked IR is a trust boundary: everything lowered here passes the
//! module set's validation, and a `match` lowered here covers its subject.
//! A standard-library declaration whose body this checker cannot check is
//! skipped with a note, and so is every standard-library declaration that
//! refers to it.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_ir::{
    Arguments, Binder, BodyContext, Bound, CallTarget, Case, CheckedFunction,
    CheckedGlobal, CheckedModuleSet, Constant, ExitGuard, Expr, FnType, FunctionBody,
    Guard, Implementation, ImplementationRecord, InterfaceDefinition, InterfaceKey,
    InterfaceMember, Invariant, Library, LibraryTypes, ModuleSetParts, NamedTypes,
    Node, ProcType, Row, SignatureRecord, SourceOrigin, Type, TypeBody, TypeDefinition,
    Value, Visibility, encode_binders, encode_open_type, encode_type,
};
use vibra_syntax::Document;
use vibra_syntax::source::CallableKind;

use super::callables::{NotConstant, callable_form, fold};
use super::contract::{
    self, CheckedGuard, CheckedInvariant, ContractGuard, Fold, Inputs, Owner,
    Predicate, Site, anonymous_entries,
};
use super::cycle::initializer_cycles;
use super::declare::{
    BoundData, Entity, FnData, InterfaceData, Program, TestData, TypeKind, ValueData,
};
use super::depth;
use super::effects;
use super::expr::{
    BodyChecker, CallableScope, Checked, GuardViews, Layout, Reference, Target,
    fallible_construction,
};
use super::generics::{
    Body, Instantiation, Noted, expanding_instantiations, expanding_params,
};
use super::obligation::Obligation;
use super::session::{self, Phase, Reuse, Stage, Unit};
use super::testing::{self, TestFaults};
use super::{CheckResult, CheckedTest};

/// The bodies of one pass.
#[derive(Clone)]
pub(crate) struct Pass {
    /// The checked body of each function, by program index.
    pub(crate) functions: BTreeMap<usize, Checked>,
    /// The checked initializer of each module value, by program index.
    pub(crate) values: BTreeMap<usize, Checked>,
    /// The checked body of each test, by program index.
    pub(crate) tests: BTreeMap<usize, Checked>,
    /// The diagnostics of each declaration.
    pub(crate) faults: BTreeMap<Target, Vec<Diagnostic>>,
    /// The references of each declaration.
    pub(crate) references: BTreeMap<Target, Vec<Reference>>,
    /// Every instantiation of a generic function inside a function body.
    instantiations: Vec<Instantiation>,
    /// Every instantiation and widening of every body, for the depth bound.
    depth_sites: Vec<depth::Site>,
    /// Each open type a body holds.
    held: Vec<(Body, Type)>,
    /// The number of type parameters of each function, by program index:
    /// read from the headers, and shared by the parts of one pass.
    binder_counts: Rc<Vec<usize>>,
    /// The diagnostics of the labelled defaults of abstract contract
    /// members, which no function holds, and of the invariants of local
    /// types.
    contract: Vec<Diagnostic>,
    /// The checked invariant of each type, by program index.
    invariants: BTreeMap<usize, CheckedInvariant>,
    /// The guards of each abstract contract member, by interface and name.
    contracts: BTreeMap<(usize, String), ContractGuard>,
    /// The error type of each type's `where … else`, by program index.
    errors: BTreeMap<usize, Type>,
    /// Every site of a bare-guard obligation or of a pattern a constant
    /// construction decides, with its module.
    sites: Vec<(usize, Owner, Site)>,
    /// Each implementation member whose contract guards did not check under
    /// its substitution: the fault, reported unless the contract member's
    /// own declaration, in the interface's module and at the span given,
    /// has an error.
    unchecked: Vec<(Diagnostic, usize, ByteSpan)>,
    /// The labelled defaults of each interface member bound with
    /// `external @host`, which has no body to hold them, by program index.
    host_defaults: BTreeMap<usize, Vec<(String, Node)>>,
}

pub(super) fn layout(program: &Program<'_>) -> Layout {
    let mut layout = Layout::default();
    let mut next = 0;
    for index in 0..program.functions.len() {
        if program.supported_fn(index) {
            layout.functions.push(Some(next));
            next += 1;
        } else {
            layout.functions.push(None);
        }
    }
    let mut next = 0;
    for index in 0..program.values.len() {
        if program.supported_value(index) {
            layout.globals.push(Some(next));
            next += 1;
        } else {
            layout.globals.push(None);
        }
    }
    layout
}

impl Pass {
    /// A pass that holds no body yet.
    fn empty(binder_counts: Rc<Vec<usize>>) -> Self {
        Self {
            functions: BTreeMap::new(),
            values: BTreeMap::new(),
            tests: BTreeMap::new(),
            faults: BTreeMap::new(),
            references: BTreeMap::new(),
            instantiations: Vec::new(),
            depth_sites: Vec::new(),
            held: Vec::new(),
            binder_counts,
            contract: Vec::new(),
            invariants: BTreeMap::new(),
            contracts: BTreeMap::new(),
            errors: BTreeMap::new(),
            sites: Vec::new(),
            unchecked: Vec::new(),
            host_defaults: BTreeMap::new(),
        }
    }

    /// A pass of the same program that holds no body yet: where one unit is
    /// checked apart from the pass it belongs to ([`session`]).
    pub(crate) fn scratch(&self) -> Self {
        Self::empty(Rc::clone(&self.binder_counts))
    }

    /// Adds what `part` holds after what this pass holds. A unit only adds
    /// to a pass, each map under keys of its own and each list at its end,
    /// so the units of a pass absorbed in order give the pass they give
    /// when each is checked into it.
    pub(crate) fn absorb(&mut self, part: Self) {
        self.functions.extend(part.functions);
        self.values.extend(part.values);
        self.tests.extend(part.tests);
        self.faults.extend(part.faults);
        self.references.extend(part.references);
        self.instantiations.extend(part.instantiations);
        self.depth_sites.extend(part.depth_sites);
        self.held.extend(part.held);
        self.contract.extend(part.contract);
        self.invariants.extend(part.invariants);
        self.contracts.extend(part.contracts);
        self.errors.extend(part.errors);
        self.sites.extend(part.sites);
        self.unchecked.extend(part.unchecked);
        self.host_defaults.extend(part.host_defaults);
    }

    /// Drops what [`Provisional`] does not keep of a pass.
    pub(crate) fn reduce(&mut self) {
        self.functions.clear();
        self.tests.clear();
        self.instantiations.clear();
        self.depth_sites.clear();
        self.held.clear();
        self.contract.clear();
        self.invariants.clear();
        self.contracts.clear();
        self.sites.clear();
        self.unchecked.clear();
        self.host_defaults.clear();
    }
}

/// What the check reads of its first pass, under the provisional layout: the
/// faults and references that decide which standard-library declarations are
/// skipped, the initializers that decide the constants, and the error type
/// of each `where … else`.
struct Provisional {
    values: BTreeMap<usize, Checked>,
    faults: BTreeMap<Target, Vec<Diagnostic>>,
    references: BTreeMap<Target, Vec<Reference>>,
    errors: BTreeMap<usize, Type>,
}

impl From<Pass> for Provisional {
    fn from(pass: Pass) -> Self {
        Self {
            values: pass.values,
            faults: pass.faults,
            references: pass.references,
            errors: pass.errors,
        }
    }
}

/// Checks every supported body of the modules in scope: the contracts no
/// function holds, then each function, each module value, and each test.
/// Each of them is one unit of the pass. With a `stage`, a unit whose text
/// and context the session's last check also checked is answered from that
/// check ([`session`]); every other unit is checked here.
fn check_bodies(
    program: &Program<'_>,
    documents: &[Document],
    layout: &Layout,
    stage: Option<Stage<'_>>,
) -> Pass {
    let mut pass = Pass::empty(Rc::new(
        program
            .functions
            .iter()
            .map(|data| data.binders.len())
            .collect(),
    ));
    session::unit(stage, program, &mut pass, Unit::Contracts, |pass| {
        let (guard_faults, contracts) =
            abstract_guards(program, documents, layout, pass);
        let default_faults = abstract_defaults(program, documents, layout, pass);
        pass.contract = [default_faults, guard_faults].concat();
        pass.contracts = contracts;
        invariants(program, documents, layout, pass);
    });
    for (index, data) in program.functions.iter().enumerate() {
        if !program.supported_fn(index) || data.external.is_some() {
            continue;
        }
        session::unit(stage, program, &mut pass, Unit::Function(index), |pass| {
            function_unit(program, documents, layout, index, data, pass);
        });
    }
    for (index, data) in program.values.iter().enumerate() {
        if !program.supported_value(index) {
            continue;
        }
        session::unit(stage, program, &mut pass, Unit::Value(index), |pass| {
            value_unit(program, documents, layout, index, data, pass);
        });
    }
    for (index, data) in program.tests.iter().enumerate() {
        if !testing::checked_test(program, index) {
            continue;
        }
        session::unit(stage, program, &mut pass, Unit::Test(index), |pass| {
            test_unit(program, documents, layout, index, data, pass);
        });
    }
    pass
}

/// Checks the function `index` into `pass`: its body with its guards and
/// labelled defaults, the contract guards it implements, and what they
/// state; the labelled defaults alone of a member bound with `external
/// @host`.
fn function_unit(
    program: &Program<'_>,
    documents: &[Document],
    layout: &Layout,
    index: usize,
    data: &FnData<'_>,
    pass: &mut Pass,
) {
    if let Some((defaults, records)) = host_defaults(program, documents, layout, data) {
        pass.note(Some(Body::Function(index)), true, records);
        pass.host_defaults.insert(index, defaults);
        return;
    }
    let (Some(signature), Some(body), Some(text)) = (
        data.signature.as_ref(),
        data.view.body(),
        documents.get(data.module).and_then(Document::text),
    ) else {
        return;
    };
    let scope = CallableScope {
        binders: data.binders.clone(),
        bounds: data.bounds.clone(),
        self_type: data.self_type.clone(),
        associated: data.associated.clone(),
        self_interface: data.contract,
        result_span: data.view.result().map(|(_, written)| written.span()),
    };
    let mut checker = BodyChecker::new(program, layout, data.module, text);
    checker.context = effects::procs::lower(program, data);
    let patterns = data
        .view
        .takes()
        .into_iter()
        .map(|(pattern, _)| pattern)
        .collect::<Vec<_>>();
    let labelled = data.view.labelled();
    let views = GuardViews::of(&data.view);
    let mut checked = if data.view.is_constant() {
        let statements = body.statements();
        let [vibra_syntax::source::Statement::Expr(value)] = statements.as_slice()
        else {
            return;
        };
        checker.initializer(
            &signature.result,
            value.clone(),
            scope.result_span,
            Some(scope),
        )
    } else {
        checker.callable(signature, &patterns, &labelled, scope, &views, body)
    };
    // The sites a contract guard copied into an implementation states
    // span the interface's module.
    let contract_module = data
        .implements
        .and_then(|interface| program.interfaces.get(interface))
        .map_or(data.module, |interface| interface.module);
    let mut contract_sites = Vec::new();
    let mut contract_records = 0..0;
    let mut differing_records = Vec::new();
    if let Some(interface) = data.implements {
        let mark = checker.sites.len();
        let records = checker.instantiations.len();
        if let Some((guards, slot_count)) = contract_guards(
            program,
            documents,
            data,
            interface,
            &mut checker,
            &mut pass.unchecked,
        ) {
            checked.guards = guards;
            checked.slot_count = slot_count;
        }
        contract_sites = checker.sites.split_off(mark);
        contract_records = records..checker.instantiations.len();
        let differing = differing_defaults(
            program,
            documents,
            layout,
            data,
            interface,
            &checked.defaults,
        );
        checker.diagnostics.extend(differing.0);
        differing_records = differing.1;
    }
    pass.functions.insert(index, checked);
    pass.sites.extend(
        checker
            .sites
            .drain(..)
            .map(|site| (data.module, Owner::Function(index), site)),
    );
    pass.sites.extend(
        contract_sites
            .into_iter()
            .map(|site| (contract_module, Owner::Function(index), site)),
    );
    let records = std::mem::take(&mut checker.instantiations);
    let records = records
        .into_iter()
        .enumerate()
        .map(|(at, (noted, arguments, span))| {
            // The records of the contract guards and defaults span the
            // interface's module.
            let module = if contract_records.contains(&at) {
                contract_module
            } else {
                data.module
            };
            (module, noted, arguments, span)
        })
        .collect::<Vec<_>>();
    pass.note(Some(Body::Function(index)), true, records);
    pass.note(
        Some(Body::Function(index)),
        false,
        differing_records
            .into_iter()
            .map(|(noted, arguments, span)| (contract_module, noted, arguments, span))
            .collect(),
    );
    pass.faults.insert(
        Target::Function(index),
        std::mem::take(&mut checker.diagnostics),
    );
    pass.references.insert(
        Target::Function(index),
        std::mem::take(&mut checker.references),
    );
}

/// Checks the initializer of the module value `index` into `pass`.
fn value_unit(
    program: &Program<'_>,
    documents: &[Document],
    layout: &Layout,
    index: usize,
    data: &ValueData<'_>,
    pass: &mut Pass,
) {
    let (Some(ty), Some(value), Some(text)) = (
        data.ty.as_ref(),
        data.view.value(),
        documents.get(data.module).and_then(Document::text),
    ) else {
        return;
    };
    let mut checker = BodyChecker::new(program, layout, data.module, text);
    let written = data.view.written_type().map(|written| written.span());
    let checked = checker.initializer(ty, value, written, None);
    pass.values.insert(index, checked);
    closed_sites(pass, data.module, &mut checker);
    pass.sites.extend(
        checker
            .sites
            .drain(..)
            .map(|site| (data.module, Owner::Value(index), site)),
    );
    pass.faults.insert(
        Target::Value(index),
        std::mem::take(&mut checker.diagnostics),
    );
    pass.references.insert(
        Target::Value(index),
        std::mem::take(&mut checker.references),
    );
}

/// Checks the body of the test `index` into `pass`.
fn test_unit(
    program: &Program<'_>,
    documents: &[Document],
    layout: &Layout,
    index: usize,
    data: &TestData<'_>,
    pass: &mut Pass,
) {
    let (Some(body), Some(text)) = (
        data.view.body(),
        documents.get(data.module).and_then(Document::text),
    ) else {
        return;
    };
    let mut checker = BodyChecker::new(program, layout, data.module, text);
    let checked = checker.test_body(body, effects::procs::test_world(program, data));
    pass.tests.insert(index, checked);
    closed_sites(pass, data.module, &mut checker);
    pass.sites.extend(
        checker
            .sites
            .drain(..)
            .map(|site| (data.module, Owner::Test(index), site)),
    );
    pass.faults.insert(
        Target::Test(index),
        std::mem::take(&mut checker.diagnostics),
    );
    pass.references
        .insert(Target::Test(index), std::mem::take(&mut checker.references));
}

/// One record of a body's instantiation list.
type Noting = (Noted, Vec<Type>, ByteSpan);

/// One record of a body's instantiation list, with the module its span is
/// in.
type Record = (usize, Noted, Vec<Type>, ByteSpan);

/// One checked labelled default, by its label.
type Labelled = (String, Node);

/// The records of a checker that all span `module`.
fn records_in(module: usize, checker: &mut BodyChecker<'_, '_>) -> Vec<Record> {
    checker
        .instantiations
        .drain(..)
        .map(|(noted, arguments, span)| (module, noted, arguments, span))
        .collect()
}

/// Takes the records of a module value's initializer or a test's body, in
/// `module`, for the depth bound: no type parameter is in scope there, so
/// every type argument they give is closed.
fn closed_sites(pass: &mut Pass, module: usize, checker: &mut BodyChecker<'_, '_>) {
    let records = records_in(module, checker);
    pass.note(None, false, records);
}

impl Pass {
    /// Hands the records of a body checked as `caller`, or of a module
    /// value, a test, or a written bound at module level when it is `None`,
    /// to the depth bound; with `generics`, the instantiations of a function
    /// body to the expanding-instantiation check too.
    fn note(&mut self, caller: Option<Body>, generics: bool, records: Vec<Record>) {
        for (module, noted, arguments, span) in records {
            match noted {
                Noted::Held => {
                    if let Some(caller) = caller {
                        self.held
                            .extend(arguments.into_iter().map(|ty| (caller, ty)));
                    }
                    continue;
                }
                Noted::Instantiation(callee) if generics => {
                    if let Some(Body::Function(caller)) = caller {
                        // `Self` and the associated types past a default
                        // member's own parameters are the depth bound's.
                        let count =
                            self.binder_counts.get(callee).copied().unwrap_or(0);
                        self.instantiations.push(Instantiation {
                            caller,
                            callee,
                            arguments: arguments.iter().take(count).cloned().collect(),
                            span,
                        });
                    }
                }
                _ => {}
            }
            self.depth_sites.push(depth::Site {
                caller,
                module,
                noted,
                arguments,
                span,
            });
        }
    }
}

/// The representation of a type with a body this checker reads: the type a
/// `where` predicate takes.
fn representation(kind: &TypeKind) -> Option<Type> {
    match kind {
        TypeKind::Wrapper(representation) => Some(representation.clone()),
        TypeKind::Tuple(components) => Some(Type::Tuple(components.clone())),
        TypeKind::Record(fields) => Type::record(fields.clone()).ok(),
        _ => None,
    }
}

/// Checks the `where` of every type that states one, with the type's
/// parameters and their bounds in scope.
fn invariants(
    program: &Program<'_>,
    documents: &[Document],
    layout: &Layout,
    pass: &mut Pass,
) {
    for (index, data) in program.types.iter().enumerate() {
        if !data.invariant {
            continue;
        }
        let (Some(representation), Some(section), Some(text)) = (
            representation(&data.kind),
            data.view.and_then(|v| v.invariant()),
            documents.get(data.module).and_then(Document::text),
        ) else {
            continue;
        };
        let mut checker = BodyChecker::new(program, layout, data.module, text);
        let found = checker.invariant(section, &representation, data);
        let records = records_in(data.module, &mut checker);
        pass.note(Some(Body::Type(index)), false, records);
        if let Some(error) = found.error {
            pass.errors.insert(index, error);
        }
        pass.sites.extend(
            checker
                .sites
                .drain(..)
                .map(|site| (data.module, Owner::Type(index), site)),
        );
        if let Some(checked) = found.checked {
            pass.invariants.insert(index, checked);
        }
        if program
            .modules
            .get(data.module)
            .is_some_and(|module| !module.embedded)
        {
            pass.contract.append(&mut checker.diagnostics);
        }
    }
}

/// The body of the member `name` of `interface`, the interface at `index`.
fn member_body(
    interface: &InterfaceData<'_>,
    index: usize,
    name: &str,
) -> Option<Body> {
    interface
        .members
        .iter()
        .position(|member| member.name == name)
        .map(|member| Body::Member(index, member))
}

/// The `@type.unsatisfiedBound` of every written application of a bounded
/// interface whose argument does not satisfy its parameter's bound: an
/// interface type, an interface value type, a bound, and an `impl` target,
/// the standard library's included. Each is decided where it is written,
/// with the type parameters and bounds in scope there. The implementations
/// it selects go to the depth bound as records of the body around it.
fn written_bounds(
    program: &Program<'_>,
    documents: &[Document],
    layout: &Layout,
    pass: &mut Pass,
) -> Vec<Diagnostic> {
    let goals = program.goals.borrow().clone();
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    for goal in &goals {
        let Some(text) = documents.get(goal.module).and_then(Document::text) else {
            continue;
        };
        let (scope, body) = scope_at(program, goal.module, goal.application);
        let mut checker = BodyChecker::new(program, layout, goal.module, text);
        checker.written_bounds(goal, scope);
        let records = records_in(goal.module, &mut checker);
        pass.note(body, false, records);
        for diagnostic in checker.diagnostics {
            if !diagnostics.contains(&diagnostic) {
                diagnostics.push(diagnostic);
            }
        }
    }
    diagnostics
}

/// The type parameters, bounds, `Self`, and associated names in scope at
/// `span` of `module`: those of the innermost function, interface member,
/// interface, or type written around it, with that body; none at module
/// level.
fn scope_at(
    program: &Program<'_>,
    module: usize,
    span: ByteSpan,
) -> (CallableScope, Option<Body>) {
    let inside =
        |outer: ByteSpan| outer.start() <= span.start() && span.end() <= outer.end();
    let function = program
        .functions
        .iter()
        .enumerate()
        .filter(|(_, data)| data.module == module && inside(data.view.node().span()))
        .min_by_key(|(_, data)| data.view.node().span().len());
    if let Some((index, data)) = function {
        let scope = CallableScope {
            binders: data.binders.clone(),
            bounds: data.bounds.clone(),
            self_type: data.self_type.clone(),
            associated: data.associated.clone(),
            self_interface: data.contract,
            result_span: None,
        };
        return (scope, Some(Body::Function(index)));
    }
    let interface = program
        .interfaces
        .iter()
        .enumerate()
        .find(|(_, data)| data.module == module && inside(data.view.node().span()));
    if let Some((index, data)) = interface {
        let member = data
            .view
            .members()
            .into_iter()
            .find(|view| inside(view.node().span()))
            .and_then(|view| view.name())
            .and_then(|name| data.member(name.text()));
        let (binders, bounds, body) = match member {
            Some(member) => (
                member.binders.clone(),
                member.bounds.clone(),
                member_body(data, index, &member.name),
            ),
            None => (
                data.params.clone(),
                data.bounds.clone(),
                Some(Body::Interface(index)),
            ),
        };
        let scope = CallableScope {
            binders,
            bounds,
            self_type: Some(Type::SelfType),
            associated: data.own_associated(),
            self_interface: Some(index),
            result_span: None,
        };
        return (scope, body);
    }
    let owner = program.types.iter().enumerate().find(|(_, data)| {
        data.module == module && data.view.is_some() && inside(data.origin)
    });
    match owner {
        Some((index, data)) => {
            let scope = CallableScope {
                binders: data.params.clone(),
                bounds: data.bounds.clone(),
                self_type: data.self_type(),
                ..CallableScope::default()
            };
            (scope, Some(Body::Type(index)))
        }
        None => (CallableScope::default(), None),
    }
}

/// The labelled defaults of the function `data` when it is an interface
/// member bound with `external @host` that has labelled parameters, checked
/// as a contract member's are with `Self` open. `None` for any other
/// function. With them, the records they hand the depth bound.
fn host_defaults(
    program: &Program<'_>,
    documents: &[Document],
    layout: &Layout,
    data: &FnData<'_>,
) -> Option<(Vec<Labelled>, Vec<Record>)> {
    let labelled = data.view.labelled();
    if labelled.is_empty() || data.view.external()?.tag()?.text() != "@host" {
        return None;
    }
    let signature = data.signature.as_ref()?;
    let text = documents.get(data.module).and_then(Document::text)?;
    let mut checker = BodyChecker::new(program, layout, data.module, text);
    let patterns = data
        .view
        .takes()
        .into_iter()
        .map(|(pattern, _)| pattern)
        .collect::<Vec<_>>();
    let scope = CallableScope {
        binders: data.binders.clone(),
        bounds: data.bounds.clone(),
        self_type: Some(Type::SelfType),
        associated: data.associated.clone(),
        self_interface: data.contract,
        result_span: None,
    };
    let defaults = checker.contract_defaults(signature, &patterns, &labelled, scope);
    Some((defaults, records_in(data.module, &mut checker)))
}

/// The diagnostics of the labelled defaults of every abstract member of an
/// interface outside the embedded library, each checked once as a constant
/// of its label's type with the interface's parameters and `Self` open.
/// Their records go to the depth bound as the member's.
fn abstract_defaults(
    program: &Program<'_>,
    documents: &[Document],
    layout: &Layout,
    pass: &mut Pass,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for (index, interface) in program.interfaces.iter().enumerate() {
        let module = program.modules.get(interface.module);
        if module.is_none_or(|module| module.embedded) {
            continue;
        }
        let Some(text) = documents.get(interface.module).and_then(Document::text)
        else {
            continue;
        };
        for view in interface.view.members() {
            let labelled = view.labelled();
            let member = view
                .name()
                .and_then(|name| interface.member(name.text()))
                .filter(|member| member.default.is_none());
            let Some(member) = member.filter(|_| !labelled.is_empty()) else {
                continue;
            };
            let mut checker = BodyChecker::new(program, layout, interface.module, text);
            let patterns = view
                .takes()
                .into_iter()
                .map(|(pattern, _)| pattern)
                .collect::<Vec<_>>();
            let scope = CallableScope {
                binders: member.binders.clone(),
                bounds: member.bounds.clone(),
                self_type: Some(Type::SelfType),
                associated: interface.own_associated(),
                self_interface: Some(index),
                result_span: None,
            };
            checker.contract_defaults(&member.signature, &patterns, &labelled, scope);
            diagnostics.append(&mut checker.diagnostics);
            let records = records_in(interface.module, &mut checker);
            let body = member_body(interface, index, &member.name);
            pass.note(body, false, records);
        }
    }
    diagnostics
}

/// The diagnostics of the parameter patterns and the guards of every
/// abstract member of an interface outside the embedded library, each
/// checked once with the interface's parameters and `Self` open, and the
/// checked guards of each member that has any. Their records go to the
/// depth bound as the member's.
fn abstract_guards(
    program: &Program<'_>,
    documents: &[Document],
    layout: &Layout,
    pass: &mut Pass,
) -> (Vec<Diagnostic>, BTreeMap<(usize, String), ContractGuard>) {
    let mut diagnostics = Vec::new();
    let mut contracts = BTreeMap::new();
    for (index, interface) in program.interfaces.iter().enumerate() {
        let module = program.modules.get(interface.module);
        if module.is_none_or(|module| module.embedded) {
            continue;
        }
        let Some(text) = documents.get(interface.module).and_then(Document::text)
        else {
            continue;
        };
        for view in interface.view.members() {
            let views = GuardViews::of(&view);
            let member = view
                .name()
                .and_then(|name| interface.member(name.text()))
                .filter(|member| member.default.is_none());
            let Some(member) = member else {
                continue;
            };
            let mut checker = BodyChecker::new(program, layout, interface.module, text);
            let patterns = view
                .takes()
                .into_iter()
                .map(|(pattern, _)| pattern)
                .collect::<Vec<_>>();
            let labelled = view
                .labelled()
                .into_iter()
                .map(|(name, _, _)| name)
                .collect::<Vec<_>>();
            let scope = CallableScope {
                binders: member.binders.clone(),
                bounds: member.bounds.clone(),
                self_type: Some(Type::SelfType),
                associated: interface.own_associated(),
                self_interface: Some(index),
                result_span: None,
            };
            let guards = checker.abstract_guards(
                &member.signature,
                &patterns,
                &labelled,
                scope.clone(),
                &views,
            );
            diagnostics.append(&mut checker.diagnostics);
            let records = records_in(interface.module, &mut checker);
            let body = member_body(interface, index, &member.name);
            pass.note(body, false, records);
            // The defaults' own faults, and their records, are taken where
            // they are checked for their diagnostics.
            let defaults = checker.contract_defaults(
                &member.signature,
                &patterns,
                &view.labelled(),
                scope,
            );
            checker.diagnostics.clear();
            checker.instantiations.clear();
            let Some(guards) = guards.filter(|guards| guards.entry.is_some()) else {
                continue;
            };
            let Some(source) = program.modules.get(interface.module) else {
                continue;
            };
            let mut names = view
                .takes()
                .into_iter()
                .map(|(pattern, _)| {
                    let span = pattern.node().span();
                    text.get(span.start()..span.end())
                        .unwrap_or_default()
                        .to_owned()
                })
                .collect::<Vec<_>>();
            names.extend(member.signature.labels.names().map(str::to_owned));
            contracts.insert(
                (index, member.name.clone()),
                ContractGuard {
                    module: interface.module,
                    identity: program.identity_of(
                        &source.path,
                        source.embedded,
                        &interface.name,
                        effects::procs::identity_kind(&view),
                        &member.name,
                    ),
                    qualified: format!("{}.{}", interface.name, member.name),
                    name: member.span,
                    signature: member.signature.clone(),
                    names,
                    result_name: view
                        .result()
                        .map(|(name, _)| name.text().to_owned())
                        .unwrap_or_default(),
                    defaults,
                    guards,
                },
            );
        }
    }
    (diagnostics, contracts)
}

/// The guards of the contract member that `data`, a member of an
/// implementation of the interface `interface` whose body `checker` just
/// checked, implements: the contract's guards checked under the
/// implementation's substitution, and the slot count with them. `None`
/// when the contract member has no guard. A contract guard that does not
/// check under the substitution is the contract's own fault, reported where
/// the contract is declared; `unchecked` keeps `@tool.unavailable` at the
/// member for the case where the contract has none.
fn contract_guards<'a>(
    program: &Program<'a>,
    documents: &'a [Document],
    data: &FnData<'a>,
    interface: usize,
    checker: &mut BodyChecker<'_, 'a>,
    unchecked: &mut Vec<(Diagnostic, usize, ByteSpan)>,
) -> Option<(super::contract::Guards, usize)> {
    let interface_data = program.interfaces.get(interface)?;
    let contract =
        interface_data.view.members().into_iter().find(|member| {
            member.name().is_some_and(|name| name.text() == data.name)
        })?;
    let views = GuardViews::of(&contract);
    if views.requires.is_empty() && views.ensures.is_none() {
        return None;
    }
    let signature = data.signature.as_ref()?;
    let text = documents
        .get(interface_data.module)
        .and_then(Document::text)?;
    let source_id = program
        .modules
        .get(interface_data.module)?
        .source_id
        .clone();
    let patterns = contract
        .takes()
        .into_iter()
        .map(|(pattern, _)| pattern)
        .collect::<Vec<_>>();
    let labelled = contract
        .labelled()
        .into_iter()
        .map(|(name, _, _)| name)
        .collect::<Vec<_>>();
    let found = checker.implementation_guards(
        signature,
        &patterns,
        &labelled,
        (interface_data.module, source_id, text),
        &views,
    );
    if found.is_none() {
        let span = data
            .view
            .name()
            .map_or_else(|| data.view.construct().span(), |name| name.span());
        let diagnostic = Diagnostic::new(
            DiagnosticCode::ToolUnavailable,
            span,
            "the contract member's guards under this implementation's substitution are \
             not supported by this checker yet",
        )
        .with_source_id(
            program
                .modules
                .get(data.module)
                .map_or("", |module| module.source_id.as_ref()),
        );
        let local = program
            .modules
            .get(data.module)
            .is_some_and(|module| !module.embedded);
        unchecked.extend(local.then_some((
            diagnostic,
            interface_data.module,
            contract.construct().span(),
        )));
    }
    found
}

/// The `@type.mismatch` of each labelled default of `data`, a member of an
/// implementation of the interface `interface` whose checked defaults are
/// `defaults`, that differs from the default its contract member writes,
/// both checked under the implementation's substitution. Two defaults are
/// the same when they denote the same value: equal constants, or the same
/// checked form for defaults that hold a function value
/// (`docs/spec/02-type-system.md`, "Constant expressions and constant
/// patterns"). With them, the records of the contract's defaults, in the
/// interface's module.
fn differing_defaults(
    program: &Program<'_>,
    documents: &[Document],
    layout: &Layout,
    data: &FnData<'_>,
    interface: usize,
    defaults: &[(String, Node)],
) -> (Vec<Diagnostic>, Vec<Noting>) {
    let Some(interface_data) = program.interfaces.get(interface) else {
        return (Vec::new(), Vec::new());
    };
    let contract = interface_data
        .view
        .members()
        .into_iter()
        .find(|member| member.name().is_some_and(|name| name.text() == data.name));
    let (Some(contract), Some(signature), Some(text)) = (
        contract,
        data.signature.as_ref(),
        documents
            .get(interface_data.module)
            .and_then(Document::text),
    ) else {
        return (Vec::new(), Vec::new());
    };
    let declared = contract.labelled();
    let patterns = contract
        .takes()
        .into_iter()
        .map(|(pattern, _)| pattern)
        .collect::<Vec<_>>();
    let scope = CallableScope {
        binders: data.binders.clone(),
        bounds: data.bounds.clone(),
        self_type: data.self_type.clone(),
        associated: data.associated.clone(),
        self_interface: None,
        result_span: None,
    };
    // The contract's own faults are reported where it is declared.
    let mut checker = BodyChecker::new(program, layout, interface_data.module, text);
    let expected = checker.contract_defaults(signature, &patterns, &declared, scope);
    let records = std::mem::take(&mut checker.instantiations);
    let mut faults = Vec::new();
    for (name, _, written) in data.view.labelled() {
        let label = name.text();
        let actual = defaults.iter().find(|(found, _)| found == label);
        let wanted = expected.iter().find(|(found, _)| found == label);
        let declared = declared.iter().find(|(found, _, _)| found.text() == label);
        if let (Some((_, actual)), Some((_, wanted)), Some((_, _, declared))) =
            (actual, wanted, declared)
            && !actual.same_form(wanted)
        {
            let diagnostic = Diagnostic::new(
                DiagnosticCode::TypeMismatch,
                super::expr::expr_span(&written),
                format!(
                    "the default of `{label}` differs from the contract member's under the implementation's substitution"
                ),
            );
            let diagnostic = match program.modules.get(data.module) {
                Some(module) => diagnostic.with_source_id(module.source_id.as_ref()),
                None => diagnostic,
            };
            faults.push(program.related(
                diagnostic,
                interface_data.module,
                super::expr::expr_span(declared),
                "the contract member's default",
            ));
        }
    }
    (faults, records)
}

fn module_of(program: &Program<'_>, target: Target) -> Option<usize> {
    match target {
        Target::Function(index) => program.functions.get(index).map(|data| data.module),
        Target::Value(index) => program.values.get(index).map(|data| data.module),
        Target::Test(index) => program.tests.get(index).map(|data| data.module),
    }
}

fn embedded(program: &Program<'_>, target: Target) -> bool {
    module_of(program, target)
        .and_then(|module| program.modules.get(module))
        .is_some_and(|module| module.embedded)
}

fn name_of(program: &Program<'_>, target: Target) -> String {
    match target {
        Target::Function(index) => program
            .functions
            .get(index)
            .map(|data| data.qualified.clone())
            .unwrap_or_default(),
        Target::Value(index) => program
            .values
            .get(index)
            .map(|data| data.qualified.clone())
            .unwrap_or_default(),
        Target::Test(index) => program
            .tests
            .get(index)
            .map(|data| data.qualified.clone())
            .unwrap_or_default(),
    }
}

/// Skips every standard-library declaration whose body has a fault, and
/// every standard-library declaration that refers to a skipped one.
fn skip_faulty_stdlib(program: &mut Program<'_>, pass: &Provisional) {
    let mut skipped: BTreeSet<Target> = BTreeSet::new();
    for (target, faults) in &pass.faults {
        if !faults.is_empty() && embedded(program, *target) {
            skipped.insert(*target);
            let reason = faults
                .first()
                .map(|fault| fault.message().to_owned())
                .unwrap_or_default();
            program.notes.push(format!(
                "{} is skipped: {reason}",
                name_of(program, *target)
            ));
        }
    }
    loop {
        let mut grew = false;
        for (target, references) in &pass.references {
            if skipped.contains(target) || !embedded(program, *target) {
                continue;
            }
            if let Some(reference) = references
                .iter()
                .find(|reference| skipped.contains(&reference.target))
            {
                skipped.insert(*target);
                program.notes.push(format!(
                    "{} is skipped: it refers to {}, which is skipped",
                    name_of(program, *target),
                    name_of(program, reference.target)
                ));
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    for target in skipped {
        match target {
            Target::Function(index) => {
                if let Some(data) = program.functions.get_mut(index) {
                    data.signature = None;
                }
            }
            Target::Value(index) => {
                if let Some(data) = program.values.get_mut(index) {
                    data.ty = None;
                }
            }
            Target::Test(_) => {}
        }
    }
}

/// The value of each module value whose initializer, checked in `first`
/// under the layout `provisional`, is a constant expression, by its global
/// index in `layout`. An initializer that names another module value is
/// constant when that one is, so the values are folded in rounds until no
/// more are found. A construction of a type whose `where` has an `else` is
/// no constant expression.
fn constants(
    program: &Program<'_>,
    provisional: &Layout,
    first: &Provisional,
    layout: &Layout,
) -> (BTreeMap<usize, Value>, BTreeSet<usize>) {
    let mut known: BTreeMap<usize, Value> = BTreeMap::new();
    let mut callables: BTreeSet<usize> = BTreeSet::new();
    let is_fn = |function: usize| {
        let index = provisional
            .functions
            .iter()
            .position(|lowered| *lowered == Some(function))?;
        let data = program.functions.get(index)?;
        Some(data.view.kind() == CallableKind::Fn)
    };
    // A direct alias depends on just one global. Wake unresolved aliases
    // when that global becomes constant, instead of rescanning the chain
    // once for each backwards edge. Composite expressions still converge
    // through the same fixed point. An unseeded cycle stays unresolved.
    let mut waiting = BTreeMap::<usize, Vec<usize>>::new();
    let mut first_round = true;
    loop {
        let mut grew = false;
        for (index, checked) in &first.values {
            let Some(global) = provisional.globals.get(*index).copied().flatten()
            else {
                continue;
            };
            if known.contains_key(&global) || callables.contains(&global) {
                continue;
            }
            let Some(node) = checked
                .node
                .as_ref()
                .filter(|node| !fallible_construction(program, node))
            else {
                continue;
            };
            if let Expr::Global(source) = &node.expr {
                if !first_round {
                    continue;
                }
                if !known.contains_key(source) && !callables.contains(source) {
                    waiting.entry(*source).or_default().push(global);
                    continue;
                }
            }
            match fold(node, &known, &|id| program.library_of(id)) {
                Ok(value) => {
                    known.insert(global, value);
                    grew = true;
                }
                // A constant that holds a function value has no folded
                // value; its form alone decides it.
                Err(NotConstant::Pending | NotConstant::Expression)
                    if callable_form(node, &known, &callables, &is_fn).is_ok() =>
                {
                    callables.insert(global);
                    grew = true;
                }
                Err(_) => {}
            }
        }
        first_round = false;
        if !grew {
            break;
        }
        let mut ready = waiting
            .keys()
            .copied()
            .filter(|source| known.contains_key(source) || callables.contains(source))
            .collect::<Vec<_>>();
        while let Some(source) = ready.pop() {
            for alias in waiting.remove(&source).unwrap_or_default() {
                if let Some(value) = known.get(&source).cloned() {
                    known.insert(alias, value);
                } else {
                    callables.insert(alias);
                }
                ready.push(alias);
            }
        }
    }
    let remap = |index: &usize| {
        let before = provisional.globals.get(*index).copied().flatten()?;
        let after = layout.globals.get(*index).copied().flatten()?;
        Some((before, after))
    };
    let values = first
        .values
        .keys()
        .filter_map(|index| {
            let (before, after) = remap(index)?;
            Some((after, known.get(&before)?.clone()))
        })
        .collect();
    let forms = first
        .values
        .keys()
        .filter_map(|index| {
            let (before, after) = remap(index)?;
            callables.contains(&before).then_some(after)
        })
        .collect();
    (values, forms)
}

/// Checks `program`, whose modules are parsed as `documents`, and lowers it.
/// With `reuse`, the units of the two passes that the session's last check
/// decides are answered from it ([`session`]).
pub(crate) fn check_program(
    mut program: Program<'_>,
    documents: &[Document],
    feedback: bool,
    reuse: Option<&Reuse>,
) -> CheckResult {
    let provisional = layout(&program);
    let first = Provisional::from(check_bodies(
        &program,
        documents,
        &provisional,
        reuse.map(|reuse| (reuse, Phase::Provisional)),
    ));
    skip_faulty_stdlib(&mut program, &first);
    let mut layout = layout(&program);
    (layout.constants, layout.callable_constants) =
        constants(&program, &provisional, &first, &layout);
    layout.constants_known = true;
    layout.errors = first.errors.clone();
    drop(first);
    if let Some(reuse) = reuse {
        reuse.settle(&layout);
    }
    let mut pass = check_bodies(
        &program,
        documents,
        &layout,
        reuse.map(|reuse| (reuse, Phase::Settled)),
    );
    let warnings = effects::analysis::check_bodies(&program, &mut pass);
    let inputs = Inputs {
        program: &program,
        layout: &layout,
        functions: &pass.functions,
        values: &pass.values,
        tests: &pass.tests,
        invariants: &pass.invariants,
        contracts: &pass.contracts,
        sites: &pass.sites,
    };
    let reviewed = contract::review(&inputs, feedback, || {
        assemble(&program, &layout, &pass, &[], &BTreeMap::new(), true, None)
            .ok()
            .map(|assembled| assembled.set)
    });
    let test_faults = testing::declaration_faults(&program);
    let mut reported = std::mem::take(&mut program.diagnostics);
    // The decided diagnostics (`CheckResult::decided`): a repeat in a row,
    // reported where the row's other faults are, and a missing required
    // import, reported where the tests' faults are. Each leaves the checked
    // program the program as written.
    let repeats = effects::rows::repeats(&program);
    reported.extend(repeats.iter().cloned());
    let missing = testing::missing_imports(&program);
    let mut diagnostics = reported.clone();
    diagnostics.extend(missing.iter().cloned());
    diagnostics.extend(test_faults.diagnostics.iter().cloned());
    let mut decided = repeats;
    decided.extend(missing);
    for (target, faults) in &pass.faults {
        if !embedded(&program, *target) {
            diagnostics.extend(faults.iter().cloned());
        }
    }
    diagnostics.extend(warnings);
    diagnostics.extend(pass.contract.iter().cloned());
    // The exact diagnostics (`recovers`): the decided ones, and every
    // finding of the review, which reads the checked guards, invariants,
    // and constant constructions and changes none of their facts: a proof
    // that fails or reaches a limit, a node outside the certified
    // fragment, a pattern a construction may not match, a lost obligation.
    let mut exact = decided.clone();
    exact.extend(reviewed.diagnostics.iter().cloned());
    diagnostics.extend(reviewed.diagnostics);
    for (diagnostic, module, contract) in &pass.unchecked {
        let source = program
            .modules
            .get(*module)
            .map(|data| data.source_id.as_ref());
        let faulty = diagnostics.iter().any(|reported| {
            reported.is_error()
                && reported.source_id() == source
                && reported.primary_span().start() >= contract.start()
                && reported.primary_span().end() <= contract.end()
        });
        if !faulty {
            diagnostics.push(diagnostic.clone());
        }
    }
    let mut obligations = reviewed.obligations;
    obligations.sort_by(|left, right| {
        let key = |obligation: &Obligation| {
            (
                obligation.declaration.clone(),
                obligation.source_id.clone(),
                obligation.span.start(),
                obligation.span.end(),
            )
        };
        key(left).cmp(&key(right))
    });
    diagnostics.extend(written_bounds(&program, documents, &layout, &mut pass));
    diagnostics.extend(initializer_cycles(&program, &pass.references));
    let expanding = expanding_instantiations(&program, &pass.instantiations);
    let cycles = if expanding.is_empty() {
        BTreeSet::new()
    } else {
        expanding_params(&program, &pass.instantiations)
    };
    diagnostics.extend(expanding);
    let deep = depth::deep_instantiations(
        &program,
        &pass.depth_sites,
        &pass.held,
        &cycles,
        &diagnostics,
    );
    diagnostics.extend(deep);
    diagnostics.sort_by(|left, right| {
        let order = |diagnostic: &Diagnostic| {
            let module = program
                .modules
                .iter()
                .position(|module| {
                    Some(module.source_id.as_ref()) == diagnostic.source_id()
                })
                .unwrap_or(usize::MAX);
            (
                module,
                diagnostic.primary_span().start(),
                diagnostic.primary_span().end(),
            )
        };
        order(left).cmp(&order(right))
    });
    let mut result = CheckResult {
        interpret_invalid_input: false,
        diagnostics,
        notes: std::mem::take(&mut program.notes),
        module_set: None,
        types: None,
        types_entries: None,
        functions: Vec::new(),
        bare_requires: BTreeMap::new(),
        tests: Vec::new(),
        test_set: None,
        obligations: Vec::new(),
        library_faults: reviewed.library,
        targets: Vec::new(),
        limits_reached: reviewed.limits,
        facts: std::sync::Arc::default(),
        decided,
        exact,
        declared: super::facts::Declared {
            signatures: signature_records(&program),
            definitions: type_definitions(&program),
            implementations: implementation_records(&program),
            implemented: program.implemented.clone(),
        },
        resolved: false,
        sources: program
            .modules
            .iter()
            .filter(|module| module.in_scope && !module.embedded)
            .map(|module| module.source_id.to_string())
            .collect(),
    };
    // The document and the obligations wait for the facts: the check keeps
    // what rests on a decided header or a sound declaration, and its facts
    // keep every obligation.
    result.types_entries = types_entries(&program);
    result.obligations = obligations;
    if result.has_errors() {
        if result.only_unavailable() {
            let (set, tests) = runnable_tests(
                &mut program,
                documents,
                &layout,
                &pass,
                &reported,
                &test_faults,
            );
            result.test_set = set;
            result.tests = tests;
        }
        return result;
    }
    let lowered = pass.tests.keys().copied().collect::<Vec<_>>();
    match assemble(
        &program,
        &layout,
        &pass,
        &lowered,
        &reviewed.folds,
        false,
        reuse,
    ) {
        Ok(assembled) => {
            if let Some(reuse) = reuse {
                reuse.remember_set(&assembled.set);
            }
            result.functions = assembled.functions;
            result.bare_requires = assembled.bare_requires;
            result.tests = checked_tests(&program, &assembled.tests, &BTreeMap::new());
            result.test_set = Some(Arc::clone(&assembled.set));
            result.module_set = Some(assembled.set);
        }
        Err(message) => result.diagnostics.push(Diagnostic::new(
            DiagnosticCode::RuntimeInvalidCheckedProgram,
            ByteSpan::empty_at(0),
            format!("the checker built an invalid module set: {message}"),
        )),
    }
    result
}

/// Every test of the modules of `@tests` in scope, in program order, with
/// the function `lowered` gives it or the fault `unavailable` gives it.
fn checked_tests(
    program: &Program<'_>,
    lowered: &BTreeMap<usize, usize>,
    unavailable: &BTreeMap<Target, Diagnostic>,
) -> Vec<CheckedTest> {
    program
        .tests
        .iter()
        .enumerate()
        .filter(|(_, test)| {
            program
                .modules
                .get(test.module)
                .is_some_and(|module| module.in_scope && module.tests)
        })
        .map(|(index, test)| CheckedTest {
            module: program
                .modules
                .get(test.module)
                .map(|module| module.path.clone())
                .unwrap_or_default(),
            name: test.name.clone(),
            function: lowered.get(&index).copied(),
            unavailable: unavailable.get(&Target::Test(index)).cloned(),
            world: effects::procs::test_world(program, test).map(|(_, world)| world),
            row: match effects::procs::test_context(program, test) {
                BodyContext::Procedure(row) => row,
                BodyContext::Pure => Row::empty(),
            },
        })
        .collect()
}

/// The tests of a program whose every error is `@tool.unavailable`: every
/// declaration that has, or reaches, a fault is dropped, the rest is checked
/// again and lowered, and a test is unavailable with the fault its closure
/// reaches. When the rest cannot be lowered either, every test is
/// unavailable.
fn runnable_tests(
    program: &mut Program<'_>,
    documents: &[Document],
    layout: &Layout,
    pass: &Pass,
    reported: &[Diagnostic],
    test_faults: &TestFaults,
) -> (Option<Arc<CheckedModuleSet>>, Vec<CheckedTest>) {
    let lowered = |target: Target| match target {
        Target::Function(index) => {
            layout.functions.get(index).copied().flatten().is_some()
                && program.functions.get(index).is_some_and(|data| {
                    data.external.is_some()
                        || pass
                            .functions
                            .get(&index)
                            .is_some_and(|checked| checked.node.is_some())
                })
        }
        Target::Value(index) => {
            layout.globals.get(index).copied().flatten().is_some()
                && pass
                    .values
                    .get(&index)
                    .is_some_and(|checked| checked.node.is_some())
        }
        Target::Test(index) => pass
            .tests
            .get(&index)
            .is_some_and(|checked| checked.node.is_some()),
    };
    let mut bad = testing::unavailable_closure(
        program,
        reported,
        &pass.faults,
        &pass.references,
        &lowered,
        &test_faults.unavailable,
    );
    let runnable = pass
        .tests
        .keys()
        .copied()
        .filter(|index| !bad.contains_key(&Target::Test(*index)))
        .collect::<Vec<_>>();
    let none = BTreeMap::new();
    if runnable.is_empty() {
        return (None, checked_tests(program, &none, &bad));
    }
    for target in bad.keys() {
        match *target {
            Target::Function(index) => {
                if let Some(data) = program.functions.get_mut(index) {
                    data.signature = None;
                }
            }
            Target::Value(index) => {
                if let Some(data) = program.values.get_mut(index) {
                    data.ty = None;
                }
            }
            Target::Test(_) => {}
        }
    }
    let layout = self::layout(program);
    // The declarations dropped change what the rest is checked against, so
    // no unit of this pass is one a session's last check decided.
    let mut reduced = check_bodies(program, documents, &layout, None);
    reduced.tests.retain(|index, _| runnable.contains(index));
    let refaulted = reduced.faults.iter().find(|(target, faults)| {
        !faults.is_empty()
            && !embedded(program, **target)
            && match target {
                Target::Test(index) => runnable.contains(index),
                _ => true,
            }
    });
    let failure = match refaulted {
        Some((_, faults)) => faults.first().cloned(),
        None => match assemble(
            program,
            &layout,
            &reduced,
            &runnable,
            &BTreeMap::new(),
            false,
            None,
        ) {
            Ok(assembled) => {
                return (
                    Some(assembled.set),
                    checked_tests(program, &assembled.tests, &bad),
                );
            }
            Err(message) => Some(Diagnostic::new(
                DiagnosticCode::ToolUnavailable,
                ByteSpan::empty_at(0),
                format!("the tests that remain cannot be lowered: {message}"),
            )),
        },
    };
    if let Some(failure) = failure {
        for index in runnable {
            bad.insert(Target::Test(index), failure.clone());
        }
    }
    (None, checked_tests(program, &none, &bad))
}

fn origin(program: &Program<'_>, module: usize, span: ByteSpan) -> SourceOrigin {
    let source = program
        .modules
        .get(module)
        .map_or_else(|| Arc::from(""), |data| Arc::clone(&data.source_id));
    SourceOrigin::new(source, span)
}

/// A lowered module set.
struct Assembled {
    set: Arc<CheckedModuleSet>,
    /// The qualified name and index of every function of a declaration.
    functions: Vec<(String, usize)>,
    /// The predicate of each bare `requires`, by function index.
    bare_requires: BTreeMap<usize, Vec<Node>>,
    /// The function index of each lowered test, by test index.
    tests: BTreeMap<usize, usize>,
}

/// Lowers the declarations `layout` places and the tests `tests`, whose
/// functions follow every other function, and then the anonymous invariant
/// predicates, in the order of their types. Each guard with `else` is lowered
/// as `folds` decides it; a bare guard leaves no code.
///
/// With `stubs`, the module set is one compile-time evaluations run over: a
/// function or a module value the bodies pass did not lower is given a body
/// that calls or reads itself, which no certified evaluation reaches.
fn assemble(
    program: &Program<'_>,
    layout: &Layout,
    pass: &Pass,
    tests: &[usize],
    folds: &BTreeMap<usize, Fold>,
    stubs: bool,
    reuse: Option<&Reuse>,
) -> Result<Assembled, String> {
    let count = layout.functions.iter().flatten().count();
    let anonymous = anonymous_entries(&pass.invariants, count + tests.len());
    let in_scope = |module: usize| {
        program
            .modules
            .get(module)
            .is_some_and(|data| data.in_scope)
    };
    let mut types = Vec::new();
    for (index, data) in program.types.iter().enumerate() {
        if !in_scope(data.module) {
            continue;
        }
        let Some(id) = data.id.clone() else { continue };
        let Some(body) = type_body(&data.kind) else {
            continue;
        };
        let visibility = if data.representation_public {
            Visibility::Public
        } else {
            Visibility::Private
        };
        let invariant = match pass.invariants.get(&index) {
            Some(checked) => {
                let predicate = match &checked.predicate {
                    Predicate::Anonymous(_) => anonymous.get(&index).copied(),
                    Predicate::Named(function) => {
                        layout.functions.get(*function).copied().flatten()
                    }
                };
                predicate.map(|predicate| Invariant {
                    predicate,
                    consequence: checked.consequence.clone(),
                })
            }
            None => None,
        };
        let binders = binders_of(program, &data.params, &data.bounds)?;
        let definition = TypeDefinition::new(id, binders, body, invariant, visibility)
            .map_err(|error| error.to_string())?;
        types.push(definition);
    }
    let mut interfaces = Vec::new();
    for data in &program.interfaces {
        if !in_scope(data.module) {
            continue;
        }
        let Some(id) = data.id.clone() else { continue };
        let associated = data
            .associated
            .iter()
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>();
        let mut members = Vec::new();
        for member in &data.members {
            let signature = member_record(
                program,
                &member.binders,
                &member.bounds,
                member.receiver,
                effects::members::member_type(member),
                &associated,
            )?;
            // A default body the checker skipped leaves its member out of
            // the checked interface: nothing can call it.
            let default = match member.default {
                Some(function) => {
                    match layout.functions.get(function).copied().flatten() {
                        Some(at) => Some(at),
                        None => continue,
                    }
                }
                None => None,
            };
            members.push(InterfaceMember {
                name: member.name.clone(),
                signature,
                default,
            });
        }
        interfaces.push(
            InterfaceDefinition::new(id, data.params.clone(), associated, members)
                .map_err(|error| error.to_string())?,
        );
    }
    let mut globals = Vec::new();
    for (index, data) in program.values.iter().enumerate() {
        if layout.globals.get(index).copied().flatten().is_none() {
            continue;
        }
        let origin = origin(program, data.module, data.view.construct().span());
        let Some(ty) = data.ty.clone() else {
            return Err(format!("the module value `{}` has no type", data.qualified));
        };
        let lowered = pass
            .values
            .get(&index)
            .and_then(|checked| Some((checked.node.clone()?, checked.slot_count)));
        let (initializer, slot_count) = match lowered {
            Some(lowered) => lowered,
            None if stubs => {
                let at = layout
                    .globals
                    .get(index)
                    .copied()
                    .flatten()
                    .unwrap_or_default();
                (Node::new(Expr::Global(at), origin.clone()), 0)
            }
            None => {
                return Err(format!(
                    "the module value `{}` was not lowered",
                    data.qualified
                ));
            }
        };
        globals.push(CheckedGlobal {
            name: data.qualified.clone(),
            value_type: ty,
            initializer,
            slot_count,
            origin,
        });
    }
    let mut functions = Vec::new();
    let mut names = Vec::new();
    let mut bare_requires = BTreeMap::new();
    for (index, data) in program.functions.iter().enumerate() {
        let Some(at) = layout.functions.get(index).copied().flatten() else {
            continue;
        };
        let Some(signature) = data.signature.clone() else {
            return Err(format!(
                "the function `{}` has no signature",
                data.qualified
            ));
        };
        let record = function_record(program, data, signature.clone())?;
        let origin = origin(program, data.module, data.view.construct().span());
        let function = match data.external {
            Some(intrinsic) => CheckedFunction::external(
                data.qualified.clone(),
                record,
                intrinsic,
                effects::members::type_arguments(data, intrinsic),
                origin,
            ),
            None if let Some(host) = effects::members::host_function(
                data,
                record.clone(),
                pass.host_defaults.get(&index).cloned().unwrap_or_default(),
                origin.clone(),
            ) =>
            {
                host
            }
            None => match pass
                .functions
                .get(&index)
                .filter(|checked| checked.node.is_some())
            {
                Some(checked) => {
                    let fold = folds.get(&index).copied().unwrap_or_default();
                    let predicates: Vec<_> = checked
                        .guards
                        .preconditions()
                        .filter(|guard| guard.consequence.is_none())
                        .map(|guard| guard.predicate.clone())
                        .collect();
                    if !predicates.is_empty() {
                        bare_requires.insert(at, predicates);
                    }
                    let mut entry_guard = Vec::new();
                    for (index, guard) in checked.guards.preconditions().enumerate() {
                        let fold = if index == 0 { fold.entry } else { None };
                        if let Some(g) = lower_guard(program, guard, fold)? {
                            entry_guard.push(g);
                        }
                    }
                    let exit_guard = match &checked.guards.exit {
                        Some((candidate, guard)) => {
                            lower_guard(program, guard, fold.exit)?.map(|guard| {
                                ExitGuard {
                                    candidate: *candidate,
                                    guard,
                                }
                            })
                        }
                        None => None,
                    };
                    CheckedFunction {
                        name: data.qualified.clone(),
                        signature: record,
                        defaults: checked.defaults.clone(),
                        body: FunctionBody::Expr(Box::new(
                            checked.node.clone().ok_or("a lowered body")?,
                        )),
                        entry_guard,
                        exit_guard,
                        slot_count: checked.slot_count,
                        origin,
                        context: effects::procs::lower(program, data),
                    }
                }
                None if stubs => stub(
                    program,
                    at,
                    &signature,
                    data.binders.len(),
                    record,
                    origin,
                    data,
                ),
                None => {
                    return Err(format!(
                        "the function `{}` was not lowered",
                        data.qualified
                    ));
                }
            },
        };
        names.push((data.qualified.clone(), at));
        functions.push(function);
    }
    let mut lowered_tests = BTreeMap::new();
    for index in tests {
        let Some(data) = program.tests.get(*index) else {
            return Err(format!("no test {index}"));
        };
        let Some(body) = pass
            .tests
            .get(index)
            .and_then(|checked| Some((checked.node.clone()?, checked.slot_count)))
        else {
            return Err(format!("the test `{}` was not lowered", data.qualified));
        };
        let (body, slot_count) = body;
        lowered_tests.insert(*index, functions.len());
        functions.push(CheckedFunction {
            name: data.qualified.clone(),
            signature: signature_record(
                program,
                &[],
                &[],
                FnType::new(
                    effects::procs::test_world(program, data)
                        .map(|(_, world)| world)
                        .into_iter()
                        .collect(),
                    Type::Void,
                ),
            )?,
            defaults: Vec::new(),
            body: FunctionBody::Expr(Box::new(body)),
            entry_guard: Vec::new(),
            exit_guard: None,
            slot_count,
            origin: origin(program, data.module, data.view.construct().span()),
            context: effects::procs::test_context(program, data),
        });
    }
    for (ty, at) in &anonymous {
        let (Some(data), Some(Predicate::Anonymous(closure))) = (
            program.types.get(*ty),
            pass.invariants.get(ty).map(|checked| &checked.predicate),
        ) else {
            continue;
        };
        if functions.len() != *at {
            return Err(format!("the predicate of `{}` is out of place", data.name));
        }
        let Type::Fn(signature) = &closure.value_type else {
            return Err(format!("the predicate of `{}` is no `Fn`", data.name));
        };
        let span = pass
            .invariants
            .get(ty)
            .map_or(data.origin, |checked| checked.span);
        functions.push(CheckedFunction {
            name: format!("{}.where", data.name),
            signature: signature_record(
                program,
                &data.params,
                &data.bounds,
                (**signature).clone(),
            )?,
            defaults: closure.defaults.clone(),
            body: FunctionBody::Expr(Box::new(closure.body.clone())),
            entry_guard: closure.entry_guard.clone(),
            exit_guard: closure.exit_guard.clone(),
            slot_count: closure.slot_count,
            origin: origin(program, data.module, span),
            context: BodyContext::Pure,
        });
    }
    let mut implementations = Vec::new();
    for data in &program.impls {
        if !in_scope(data.module) || !data.usable {
            continue;
        }
        let Some(record) = implementation_record(program, data)? else {
            continue;
        };
        let mut members = Vec::new();
        for (name, function) in &data.members {
            let Some(at) = layout.functions.get(*function).copied().flatten() else {
                return Err(format!(
                    "an implementation member `{name}` was not lowered"
                ));
            };
            members.push((name.clone(), at));
        }
        implementations.push(
            Implementation::new(record, members).map_err(|error| error.to_string())?,
        );
    }
    let mut library = LibraryTypes::new();
    for (binding, entity) in &program.library {
        let id = match entity {
            Entity::Type(index) => program
                .types
                .get(*index)
                .filter(|data| in_scope(data.module))
                .and_then(|data| data.id.clone()),
            Entity::Interface(index) => program
                .interfaces
                .get(*index)
                .filter(|data| in_scope(data.module))
                .and_then(|data| data.id.clone()),
            _ => None,
        };
        if let Some(id) = id {
            library = library.with(*binding, id);
        }
    }
    let library = effects::members::bind_narrowing(program, library, &in_scope);
    let set = CheckedModuleSet::reassemble(
        ModuleSetParts {
            library,
            types,
            interfaces,
            globals,
            functions,
            implementations,
        },
        reuse.and_then(Reuse::previous_set),
    )
    .map_err(|error| error.to_string())?;
    Ok(Assembled {
        set,
        functions: names,
        bare_requires,
        tests: lowered_tests,
    })
}

/// The checked IR guard of `guard`, folded as `fold` decides: removed when
/// its predicate always holds, with the predicate `false` when it never
/// does. A bare guard leaves no code.
fn lower_guard(
    program: &Program<'_>,
    guard: &CheckedGuard,
    fold: Option<bool>,
) -> Result<Option<Guard>, String> {
    let Some(consequence) = guard.consequence.clone() else {
        return Ok(None);
    };
    let predicate = match fold {
        Some(true) => return Ok(None),
        Some(false) => {
            let truth = program
                .library_type(Library::Bool, Vec::new())
                .ok_or("a folded guard without `Bool`")?;
            let never = Value::Variant {
                case: "false".to_owned(),
                fields: Vec::new(),
            };
            let constant =
                Constant::new(truth, never).map_err(|error| error.to_string())?;
            Node::new(Expr::Literal(constant), guard.predicate.origin.clone())
        }
        None => guard.predicate.clone(),
    };
    Ok(Some(Guard {
        predicate,
        consequence,
    }))
}

/// The function `data`, at index `at` with the type `signature` and the
/// signature record `record`, whose body calls itself with its own
/// arguments: the stand-in for a body that was not lowered, in a module set
/// that compile-time evaluations run over and that never runs it.
fn stub(
    program: &Program<'_>,
    at: usize,
    signature: &FnType,
    binders: usize,
    record: SignatureRecord,
    origin: SourceOrigin,
    data: &FnData<'_>,
) -> CheckedFunction {
    let read = |slot: usize, value_type: &Type| {
        Node::new(
            Expr::Variable {
                slot,
                value_type: value_type.clone(),
            },
            origin.clone(),
        )
    };
    let positional = signature
        .parameters
        .iter()
        .enumerate()
        .map(|(slot, ty)| read(slot, ty))
        .collect();
    let labelled = signature
        .labels
        .entries()
        .iter()
        .enumerate()
        .map(|(at, (name, ty))| {
            (name.clone(), read(signature.parameters.len() + at, ty))
        })
        .collect();
    let body = effects::procs::stub(
        data,
        Node::new(
            Expr::TailCall {
                target: CallTarget::Direct {
                    function: at,
                    type_arguments: (0..binders).map(Type::Binder).collect(),
                },
                arguments: Arguments {
                    positional,
                    labelled,
                },
            },
            origin.clone(),
        ),
    );
    CheckedFunction {
        name: data.qualified.clone(),
        signature: record,
        defaults: Vec::new(),
        body: FunctionBody::Expr(Box::new(body)),
        entry_guard: Vec::new(),
        exit_guard: None,
        slot_count: signature.slot_count(),
        origin,
        context: effects::procs::lower(program, data),
    }
}

/// The checked IR bound of `bound`.
fn bound_of(program: &Program<'_>, bound: &BoundData) -> Result<Bound, String> {
    let interface = program
        .interfaces
        .get(bound.interface)
        .and_then(|data| data.id.clone())
        .ok_or_else(|| "a bound names an unsupported interface".to_owned())?;
    Ok(Bound {
        contract: InterfaceKey::new(interface, bound.arguments.clone()),
        choices: NamedTypes::new(bound.choices.clone())
            .map_err(|error| error.to_string())?,
    })
}

/// The binders `names`, each with its bound in `bounds`.
fn binders_of(
    program: &Program<'_>,
    names: &[String],
    bounds: &[Option<BoundData>],
) -> Result<Vec<Binder>, String> {
    names
        .iter()
        .enumerate()
        .map(|(at, name)| {
            let bound = match bounds.get(at).and_then(Option::as_ref) {
                Some(bound) => Some(bound_of(program, bound)?),
                None => None,
            };
            Binder::new(name.clone(), bound).map_err(|error| error.to_string())
        })
        .collect()
}

/// The signature record of a function with the type parameters `binders`
/// and their bounds.
fn signature_record(
    program: &Program<'_>,
    binders: &[String],
    bounds: &[Option<BoundData>],
    signature: FnType,
) -> Result<SignatureRecord, String> {
    let binders = binders_of(program, binders, bounds)?;
    SignatureRecord::new(binders, Type::function(signature))
        .map_err(|error| error.to_string())
}

/// The signature record of a member of an interface of the callable type
/// `ty`, with the associated types `associated`.
fn member_record(
    program: &Program<'_>,
    binders: &[String],
    bounds: &[Option<BoundData>],
    receiver: Option<usize>,
    ty: Type,
    associated: &[String],
) -> Result<SignatureRecord, String> {
    let binders = binders_of(program, binders, bounds)?;
    SignatureRecord::interface_member(
        binders,
        receiver.and_then(|slot| u64::try_from(slot).ok()),
        ty,
        associated.to_vec(),
    )
    .map_err(|error| error.to_string())
}

/// The signature record of the function `data`: the member's record for a
/// default body, an ordinary one otherwise.
pub(super) fn function_record(
    program: &Program<'_>,
    data: &FnData<'_>,
    signature: FnType,
) -> Result<SignatureRecord, String> {
    let Some(interface) = data
        .contract
        .and_then(|index| program.interfaces.get(index))
    else {
        let binders = binders_of(program, &data.binders, &data.bounds)?;
        return SignatureRecord::new(
            binders,
            effects::procs::callable_type(program, data, signature),
        )
        .map_err(|error| error.to_string());
    };
    let associated = interface
        .associated
        .iter()
        .map(|(name, _)| name.clone())
        .collect::<Vec<_>>();
    let receiver = interface
        .member(&data.name)
        .and_then(|member| member.receiver);
    member_record(
        program,
        &data.binders,
        &data.bounds,
        receiver,
        effects::procs::callable_type(program, data, signature),
        &associated,
    )
}

/// The body of a declared type of the kind `kind`, as its definition holds
/// it; `None` for a kind that has no definition of its own.
fn type_body(kind: &TypeKind) -> Option<TypeBody> {
    Some(match kind {
        TypeKind::Variant(cases) => TypeBody::Variant(
            cases
                .iter()
                .map(|case| {
                    Case::new(
                        case.name.clone(),
                        case.fields.clone().unwrap_or_default(),
                    )
                })
                .collect(),
        ),
        TypeKind::Wrapper(representation) => TypeBody::Wrapper(representation.clone()),
        TypeKind::Tuple(components) => TypeBody::Tuple(components.clone()),
        TypeKind::Record(fields) => TypeBody::Record(fields.clone()),
        TypeKind::Scalar(_)
        | TypeKind::List
        | TypeKind::Pending
        | TypeKind::Faulty
        | TypeKind::Unsupported => return None,
    })
}

/// The canonical signature record of every local declaration in scope of
/// `program` that has one, by identity, as the claim states it
/// (`docs/spec/06-runtime.md`, "Open signatures"): a function, a member of
/// an interface, and a module value with the record `@types.v2` writes; a
/// type with its binders and the representation type of an `of` body; a
/// case with its owner's binders and the record of its fields, the empty
/// tuple when it has none; an interface with its binders; a test as the
/// procedure the runner calls. An associated type has no record. A
/// declaration whose record the check could not build has none here.
pub(super) fn signature_records(program: &Program<'_>) -> BTreeMap<String, String> {
    let local = |module: usize| {
        program
            .modules
            .get(module)
            .is_some_and(|data| data.in_scope && !data.embedded)
    };
    let encode = |record: Result<SignatureRecord, String>| {
        record.and_then(|record| record.encode().map_err(|error| error.to_string()))
    };
    let binders_only = |binders: &[Binder]| {
        encode_binders(binders)
            .ok()
            .map(|binders| format!("{{binders = {binders}}}"))
    };
    let mut records = BTreeMap::new();
    for (index, data) in program.functions.iter().enumerate() {
        if !local(data.module) || !program.supported_fn(index) {
            continue;
        }
        let Some(signature) = data.signature.clone() else {
            continue;
        };
        if let Ok(text) = encode(function_record(program, data, signature)) {
            records.insert(data.identity.clone(), text);
        }
    }
    for (index, data) in program.values.iter().enumerate() {
        if !local(data.module) || !program.supported_value(index) {
            continue;
        }
        if let Some(Ok(info)) = data.ty.as_ref().map(encode_type) {
            records.insert(
                data.identity.clone(),
                format!("{{binders = [] typeInfo = {info}}}"),
            );
        }
    }
    for data in &program.types {
        let Some(module) = program.modules.get(data.module) else {
            continue;
        };
        if !local(data.module) {
            continue;
        }
        let Some(definition) = type_definition(program, data) else {
            continue;
        };
        let record = match definition.representation_type() {
            Some(representation) => encode(
                SignatureRecord::new(definition.parameters().to_vec(), representation)
                    .map_err(|error| error.to_string()),
            )
            .ok(),
            None => binders_only(definition.parameters()),
        };
        if let Some(record) = record {
            records.insert(data.identity.clone(), record);
        }
        if let TypeKind::Variant(cases) = &data.kind {
            for case in cases {
                let fields = case.fields.clone().unwrap_or_default();
                let info = if let [(key, ty)] = fields.as_slice()
                    && key == Case::POSITIONAL
                {
                    Ok(Type::Tuple(vec![ty.clone()]))
                } else if fields.is_empty() {
                    Ok(Type::Tuple(Vec::new()))
                } else {
                    NamedTypes::new(fields)
                        .map(Type::Record)
                        .map_err(|error| error.to_string())
                };
                let record = info.and_then(|info| {
                    SignatureRecord::new(definition.parameters().to_vec(), info)
                        .map_err(|error| error.to_string())
                });
                if let Ok(text) = encode(record) {
                    records.insert(
                        program.identity_of(
                            &module.path,
                            module.embedded,
                            &data.name,
                            "@case",
                            &case.name,
                        ),
                        text,
                    );
                }
            }
        }
    }
    for data in &program.interfaces {
        let Some(module) = program.modules.get(data.module) else {
            continue;
        };
        if !local(data.module) {
            continue;
        }
        let Some(id) = data.id.as_ref() else {
            continue;
        };
        if let Some(record) = binders_of(program, &data.params, &data.bounds)
            .ok()
            .and_then(|binders| binders_only(&binders))
        {
            records.insert(id.seed().to_owned(), record);
        }
        let associated = data
            .associated
            .iter()
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>();
        for member in data
            .members
            .iter()
            .filter(|member| member.default.is_none())
        {
            let record = member_record(
                program,
                &member.binders,
                &member.bounds,
                member.receiver,
                effects::members::member_type(member),
                &associated,
            );
            if let Ok(text) = encode(record) {
                records.insert(
                    program.identity_of(
                        &module.path,
                        module.embedded,
                        &data.name,
                        effects::members::identity_kind(member),
                        &member.name,
                    ),
                    text,
                );
            }
        }
    }
    for test in &program.tests {
        let Some(module) = program.modules.get(test.module) else {
            continue;
        };
        if !module.in_scope || module.embedded {
            continue;
        }
        let procedure = NamedTypes::new(Vec::new()).map(|labels| {
            Type::Proc(Box::new(ProcType {
                parameters: effects::procs::test_world(program, test)
                    .map(|(_, world)| world)
                    .into_iter()
                    .collect(),
                labels,
                result: Type::Void,
                effects: match effects::procs::test_context(program, test) {
                    BodyContext::Procedure(row) => row,
                    BodyContext::Pure => Row::empty(),
                },
            }))
        });
        let record =
            procedure
                .map_err(|error| error.to_string())
                .and_then(|procedure| {
                    SignatureRecord::new(Vec::new(), procedure)
                        .map_err(|error| error.to_string())
                });
        if let Ok(text) = encode(record) {
            records.insert(
                program.identity_of(
                    &module.path,
                    module.embedded,
                    "",
                    "@test",
                    &test.name,
                ),
                text,
            );
        }
    }
    records
}

/// The definition of the declared type `data` as its header gives it: its
/// binders with their bounds, its body, and the visibility of its
/// representation; `None` for a kind with no definition of its own, or one
/// the check could not build. The invariant is a body's, so it is absent.
fn type_definition(
    program: &Program<'_>,
    data: &super::declare::TypeData<'_>,
) -> Option<TypeDefinition> {
    let (Some(id), Some(body)) = (data.id.clone(), type_body(&data.kind)) else {
        return None;
    };
    let binders = binders_of(program, &data.params, &data.bounds).ok()?;
    let visibility = if data.representation_public {
        Visibility::Public
    } else {
        Visibility::Private
    };
    TypeDefinition::new(id, binders, body, None, visibility).ok()
}

/// The definition of every local declared type in scope of `program` that
/// has one, by identity ([`type_definition`]).
fn type_definitions(program: &Program<'_>) -> BTreeMap<String, TypeDefinition> {
    program
        .types
        .iter()
        .filter(|data| {
            program
                .modules
                .get(data.module)
                .is_some_and(|module| module.in_scope && !module.embedded)
        })
        .filter_map(|data| {
            Some((data.identity.clone(), type_definition(program, data)?))
        })
        .collect()
}

/// The encoded implementation record of every usable `impl` block of the
/// local modules in scope of `program` whose record the check could build,
/// as the `@types.v2` document lists them.
fn implementation_records(
    program: &Program<'_>,
) -> Vec<super::facts::WrittenImplementation> {
    program
        .impls
        .iter()
        .filter_map(|data| {
            let module = program
                .modules
                .get(data.module)
                .filter(|module| data.usable && module.in_scope && !module.embedded)?;
            let record = implementation_record(program, data).ok()??.encode().ok()?;
            Some(super::facts::WrittenImplementation {
                source_id: Arc::clone(&module.source_id),
                head: data.head,
                record,
            })
        })
        .collect()
}

/// The implementation record of `data`, when its interface is supported.
fn implementation_record(
    program: &Program<'_>,
    data: &super::declare::ImplData,
) -> Result<Option<ImplementationRecord>, String> {
    let Some(interface) = program
        .interfaces
        .get(data.interface)
        .and_then(|interface| interface.id.clone())
    else {
        return Ok(None);
    };
    let binders = binders_of(program, &data.binders, &data.bounds)?;
    let choices =
        NamedTypes::new(data.choices.clone()).map_err(|error| error.to_string())?;
    ImplementationRecord::new(
        binders,
        InterfaceKey::new(interface, data.arguments.clone()),
        data.receiver.clone(),
        choices,
    )
    .map(Some)
    .map_err(|error| error.to_string())
}

/// One record of the `@types.v2` document: its sort key, the source and
/// span it is written at, and its text.
#[derive(Clone, Debug)]
struct TypesEntry {
    key: String,
    source_id: Arc<str>,
    span: ByteSpan,
    text: String,
}

/// The records of the `@types.v2` document of the local declarations in
/// scope, kept until the facts are final: the document holds those of the
/// declarations whose header is decided and the obligations of the sound
/// ones ([`TypesEntries::document`]).
#[derive(Clone, Debug, Default)]
pub(crate) struct TypesEntries {
    values: Vec<TypesEntry>,
    callables: Vec<TypesEntry>,
    implementations: Vec<TypesEntry>,
}

impl TypesEntries {
    /// The document of the records at which `keeps` holds, by source and
    /// span, with `obligations`.
    pub(crate) fn document(
        &self,
        obligations: &[Obligation],
        keeps: impl Fn(&str, ByteSpan) -> bool,
    ) -> String {
        let join = |entries: &[TypesEntry]| {
            entries
                .iter()
                .filter(|entry| keeps(&entry.source_id, entry.span))
                .map(|entry| entry.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        format!(
            "{{format = @types.v2 moduleValues = [{}] callables = [{}] implementations = [{}] obligations = [{}]}}\n",
            join(&self.values),
            join(&self.callables),
            join(&self.implementations),
            obligations
                .iter()
                .map(Obligation::record)
                .collect::<Vec<_>>()
                .join(" ")
        )
    }
}

/// The records of the `@types.v2` document of the local declarations in
/// scope; `None` when one does not encode.
fn types_entries(program: &Program<'_>) -> Option<TypesEntries> {
    let at = |module: usize, span: ByteSpan| {
        program
            .modules
            .get(module)
            .map(|data| (Arc::clone(&data.source_id), span))
    };
    let local = |module: usize| {
        program
            .modules
            .get(module)
            .is_some_and(|data| data.in_scope && !data.embedded)
    };
    let mut values = Vec::new();
    for (index, data) in program.values.iter().enumerate() {
        if !local(data.module) || !program.supported_value(index) {
            continue;
        }
        let ty = data.ty.as_ref()?;
        let (source_id, span) = at(data.module, data.view.construct().span())?;
        values.push(TypesEntry {
            key: data.identity.clone(),
            source_id,
            span,
            text: format!(
                "{{declaration = \"{}\" typeInfo = {}}}",
                data.identity,
                encode_type(ty).ok()?
            ),
        });
    }
    let mut callables = Vec::new();
    for (index, data) in program.functions.iter().enumerate() {
        if !local(data.module) || !program.supported_fn(index) {
            continue;
        }
        let signature = data.signature.clone()?;
        let record = function_record(program, data, signature).ok()?;
        let (source_id, span) = at(data.module, data.view.construct().span())?;
        callables.push(TypesEntry {
            key: data.identity.clone(),
            source_id,
            span,
            text: format!(
                "{{declaration = \"{}\" signature = {}}}",
                data.identity,
                record.encode().ok()?
            ),
        });
    }
    // An abstract member has no function; a default member is one above.
    for data in &program.interfaces {
        let Some(source) = program.modules.get(data.module) else {
            continue;
        };
        if !local(data.module) || data.id.is_none() {
            continue;
        }
        let associated = data
            .associated
            .iter()
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>();
        for member in data
            .members
            .iter()
            .filter(|member| member.default.is_none())
        {
            let identity = program.identity_of(
                &source.path,
                source.embedded,
                &data.name,
                effects::members::identity_kind(member),
                &member.name,
            );
            let record = member_record(
                program,
                &member.binders,
                &member.bounds,
                member.receiver,
                effects::members::member_type(member),
                &associated,
            )
            .ok()?;
            let (source_id, span) = at(data.module, member.span)?;
            callables.push(TypesEntry {
                text: format!(
                    "{{declaration = \"{identity}\" signature = {}}}",
                    record.encode().ok()?
                ),
                key: identity,
                source_id,
                span,
            });
        }
    }
    let mut implementations = Vec::new();
    for data in &program.impls {
        if !local(data.module) || !data.usable {
            continue;
        }
        let record = implementation_record(program, data).ok()??;
        let contract = record.contract().encode().ok()?;
        let receiver = encode_open_type(record.receiver()).ok()?;
        let (source_id, span) = at(data.module, data.head)?;
        implementations.push(TypesEntry {
            key: format!("{contract}\u{0}{receiver}"),
            source_id,
            span,
            text: record.encode().ok()?,
        });
    }
    for entries in [&mut values, &mut callables, &mut implementations] {
        entries.sort_by(|left, right| left.key.cmp(&right.key));
    }
    Some(TypesEntries {
        values,
        callables,
        implementations,
    })
}
