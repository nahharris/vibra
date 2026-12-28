//! The checker: a resolved graph in, diagnostics and checked IR out.
//!
//! `docs/spec/02-type-system.md` is the authority for what is well typed,
//! `docs/spec/06-runtime.md` "Module-value initialization" for the
//! initializer-cycle analysis, `docs/spec/05-tooling.md` "One source alone"
//! for [`check_source`], and `docs/spec/07-diagnostics-and-conformance.md`
//! for every diagnostic and for the `@types.v2` document.
//!
//! The checker resolves the graph first; a graph with resolution errors is
//! reported as resolution reports it, and is type-checked only by a check
//! that records its facts, for the facts of what resolved. It then reads
//! every declaration's header ([`declare`]), checks and lowers the bodies of
//! the modules in scope ([`expr`]), deciding the coverage of their patterns
//! ([`pattern`]), runs the initializer-cycle analysis ([`cycle`]), reviews
//! the guards and invariants against the certified fragment, evaluating
//! constants through the interpreter ([`contract`], [`ctfe`]), and builds the
//! [`CheckedModuleSet`] ([`lower`]). Every decision about a procedure, a
//! row, an `await`, a grant type, or an entry is taken in [`effects`], which
//! the other files call.

mod callables;
mod contract;
mod ctfe;
mod cycle;
mod declare;
mod depth;
mod effects;
mod expr;
mod facts;
mod generics;
mod interfaces;
mod literal;
mod lower;
mod nominal;
mod obligation;
mod pattern;
mod session;
mod testing;

use std::rc::Rc;
use std::sync::Arc;

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, Level};
use vibra_interp::{Execution, MemoryBudget, RuntimeError};
use vibra_ir::{CheckedModuleSet, CheckedProgram};
use vibra_resolve::{
    PackageId, ResolveInput, SourceModule, SourceUnit, UnitKind, resolve,
};

use crate::stdlib::{PRELUDE, Stdlib, load_stdlib};
use declare::{BuildInputs, PackageName, Program, Source, parse_all};
pub use effects::entry::{
    DataReference, EntryLeaf, EntrySignature, GrantShape, LeafType, RowEntry,
    TargetCheck, TargetEntry,
};
pub use facts::{
    ApplicationFact, ApplicationKind, BodyVerdict, CheckedEdge, Dispatch, EdgeKind,
    Fact, FactStatus, Facts, Identity, NodeContext, NodeFact, NodeKey, NodeRole,
    PatternFact, PatternKind, Selection, WrittenImplementation, without_facts,
};
pub use facts::{
    AwaitFact, BodyEffects, BodyKind, CalleeKind, EffectWitness, HostOperation,
    WitnessHop,
};
pub use obligation::{Obligation, ObligationKind, ObligationStatus};
pub use session::{CheckFallback, CheckReuse, CheckSession};

/// The package of a source checked alone.
const SOURCE_PACKAGE: &str = "source";
/// Its version.
const SOURCE_VERSION: &str = "0.0.0";
/// The one unit of a source checked alone.
const SOURCE_UNIT: &str = "@app";
/// The one module of a source checked alone.
const SOURCE_MODULE: &str = "@app.main";

/// The name `limits.reached` gives the reduction limit of one compile-time
/// evaluation (`docs/spec/05-tooling.md`, "Limits").
pub const COMPILE_TIME_REDUCTIONS: &str = "compileTimeReductions";

/// The name `limits.reached` gives the derivation limit of the discharge of
/// one obligation.
pub const PROOF_DERIVATIONS: &str = "proofDerivations";

/// What one check found: its diagnostics, the notes recording the
/// standard-library declarations it skipped, the `@types.v2` document, and,
/// when nothing was rejected, the checked module set.
#[derive(Clone, Debug)]
pub struct CheckResult {
    interpret_invalid_input: bool,
    diagnostics: Vec<Diagnostic>,
    notes: Vec<String>,
    module_set: Option<Arc<CheckedModuleSet>>,
    types: Option<String>,
    /// The records of the `@types.v2` document, until the facts are final.
    types_entries: Option<lower::TypesEntries>,
    functions: Vec<(String, usize)>,
    /// The predicate of each lowered function's bare `requires`, by
    /// module-set index.
    bare_requires: std::collections::BTreeMap<usize, vibra_ir::Node>,
    tests: Vec<CheckedTest>,
    test_set: Option<Arc<CheckedModuleSet>>,
    obligations: Vec<Obligation>,
    /// The faults the contract review found in the embedded library's own
    /// declarations, which [library_faults] hands the loader.
    library_faults: Vec<Diagnostic>,
    /// What [`check_targets`] found of each target it was given.
    targets: Vec<TargetCheck>,
    /// The limits a local declaration reached, by name, in the order first
    /// reached.
    limits_reached: Vec<&'static str>,
    /// The facts the check recorded ([`facts`]).
    facts: Arc<Facts>,
    /// The errors among `diagnostics` that reject nothing they lie in
    /// ([`CheckResult::decided`]).
    decided: Vec<Diagnostic>,
    /// The errors among `diagnostics` at whose site the checker recorded
    /// every fact as written, `decided` among them ([`recovers`]).
    exact: Vec<Diagnostic>,
    /// The records of the local declarations the check could build, which
    /// its facts keep ([`Facts::signature`]).
    declared: facts::Declared,
    /// Whether resolution found no error.
    resolved: bool,
    /// The sources of the local modules the check covered.
    sources: std::collections::BTreeSet<String>,
}

/// One test of a covered module of `@tests`: the function its body was
/// lowered to, or the `@tool.unavailable` its declaration closure reaches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedTest {
    module: String,
    name: String,
    function: Option<usize>,
    unavailable: Option<Diagnostic>,
    world: Option<vibra_ir::Type>,
    row: vibra_ir::Row,
}

impl CheckedTest {
    /// The module path atom, `@` included.
    #[must_use]
    pub fn module(&self) -> &str {
        &self.module
    }

    /// The decoded name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The index of the test's function in [`CheckResult::test_set`], a
    /// `Fn({} Void)`, when the test can run.
    #[must_use]
    pub const fn function(&self) -> Option<usize> {
        self.function
    }

    /// The `@tool.unavailable` at the form the test's declaration closure
    /// holds, when the test cannot run.
    #[must_use]
    pub const fn unavailable(&self) -> Option<&Diagnostic> {
        self.unavailable.as_ref()
    }

    /// The type of the test's parameter, the resolved `@std.test.TestWorld`,
    /// when `takes` is written; `None` for a test with no `takes`.
    #[must_use]
    pub const fn world(&self) -> Option<&vibra_ir::Type> {
        self.world.as_ref()
    }

    /// The test's resolved row: the written `performs`, the empty row when
    /// it is omitted.
    #[must_use]
    pub const fn row(&self) -> &vibra_ir::Row {
        &self.row
    }
}

/// Whether `diagnostic` is an error the checker recovered from, so that the
/// facts at its site are not exact: every error but one of `exact`. What
/// decides is what the checker did where it reported the error, never its
/// code. The checker lists an error as exact when, reporting it, it
/// recorded every fact at its site as written, dropping, replacing,
/// retyping, and leaving uncomputed nothing: a decided error
/// ([`CheckResult::decided`]), each finding of the review of checked
/// guards and constant constructions (a proof that fails or reaches a
/// limit, a guard outside the certified fragment, a pattern a construction
/// may not match, a lost obligation). Every other error, `@tool.unavailable` at a form this checker
/// does not support among them, leaves what rests on it not exact.
pub(crate) fn recovers(diagnostic: &Diagnostic, exact: &[Diagnostic]) -> bool {
    diagnostic.level() == Level::Error && !exact.contains(diagnostic)
}
impl CheckResult {
    /// The command result of a refused observation request. This is separate
    /// from source diagnostics because the module itself remains valid.
    #[must_use]
    pub fn interpret_refusal(&self) -> Option<&'static str> {
        self.interpret_invalid_input
            .then_some("@command.invalidInput")
    }

    fn rejected(diagnostics: Vec<Diagnostic>) -> Self {
        Self {
            interpret_invalid_input: false,
            diagnostics,
            notes: Vec::new(),
            module_set: None,
            types: None,
            types_entries: None,
            functions: Vec::new(),
            bare_requires: std::collections::BTreeMap::new(),
            tests: Vec::new(),
            test_set: None,
            obligations: Vec::new(),
            library_faults: Vec::new(),
            targets: Vec::new(),
            limits_reached: Vec::new(),
            facts: Arc::default(),
            decided: Vec::new(),
            exact: Vec::new(),
            declared: facts::Declared::default(),
            resolved: false,
            sources: std::collections::BTreeSet::new(),
        }
    }

    /// The errors among the [`diagnostics`](Self::diagnostics) the checker
    /// reported without assuming anything about what they report, so that
    /// no fact rests on them and no body they lie in is rejected. An error
    /// is decided when the checker, reporting it, checks the text as
    /// written, dropping, replacing, and retyping nothing and marking
    /// nothing faulty, so that every body stands as it does in the repaired
    /// text: the first repeat of a row whose entries otherwise resolve,
    /// since a row is a set, and the missing import of `@std.assert` in a
    /// test module whose every name resolves. A decided error leaves every
    /// fact at its site exact; so does each finding of the review of
    /// checked guards, which rejects its body all the same. Every other
    /// error the checker recovered from leaves undecided what rests on it.
    #[must_use]
    pub fn decided(&self) -> &[Diagnostic] {
        &self.decided
    }

    /// Whether resolution found no error. A workspace that does not resolve
    /// is reported as resolution reports it: its diagnostics are
    /// resolution's, and what the check found past it is kept only as its
    /// facts and its [`targets`](Self::targets), whose faults are not
    /// reported.
    #[must_use]
    pub const fn resolved(&self) -> bool {
        self.resolved
    }

    /// The limits the check of a local declaration reached, by the name
    /// `limits.reached` gives them ([`COMPILE_TIME_REDUCTIONS`],
    /// [`PROOF_DERIVATIONS`]), in the order first reached. Each is reported
    /// by a `@tool.limitExceeded`.
    #[must_use]
    pub fn limits_reached(&self) -> &[&'static str] {
        &self.limits_reached
    }

    /// What [`check_targets`] found of each binary target it was given, in
    /// order; empty when no target was given. When resolution failed
    /// ([`resolved`](Self::resolved)), their faults are not reported.
    #[must_use]
    pub fn targets(&self) -> &[TargetCheck] {
        &self.targets
    }

    /// The tests of the covered modules of `@tests`, in the order of their
    /// modules and then of their declarations, when no error other than
    /// `@tool.unavailable` was found; empty otherwise.
    #[must_use]
    pub fn tests(&self) -> &[CheckedTest] {
        &self.tests
    }

    /// The module set the runnable [`tests`](Self::tests) were lowered
    /// into: the [`module_set`](Self::module_set) when no error was found,
    /// and otherwise the declarations that reach no unsupported form.
    #[must_use]
    pub const fn test_set(&self) -> Option<&Arc<CheckedModuleSet>> {
        self.test_set.as_ref()
    }

    /// Every diagnostic, resolution's first, then the checker's in source
    /// order of their modules.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// One note for each standard-library declaration this checker does not
    /// support yet and skipped.
    #[must_use]
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Whether any diagnostic is an error.
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.level() == Level::Error)
    }

    /// Whether every error is `@tool.unavailable`: the input uses something
    /// this checker does not support yet, and nothing it does support is
    /// wrong.
    #[must_use]
    pub fn only_unavailable(&self) -> bool {
        vibra_diagnostics::only_unavailable(&self.diagnostics)
    }

    /// Whether every type is known: no error the checker recovered from,
    /// only errors at whose site it recorded every fact as written, the
    /// [`decided`](Self::decided) errors and the findings of the review of
    /// checked guards among them.
    #[must_use]
    pub fn types_known(&self) -> bool {
        !self
            .diagnostics
            .iter()
            .any(|diagnostic| recovers(diagnostic, &self.exact))
    }

    /// The source ids of the local modules the check covered: those of the
    /// units it was given and every module they import, transitively. These
    /// are the sources a target and its dependencies contribute
    /// (`docs/spec/04-programs-and-packages.md`, "Build products"). Empty
    /// when the workspace did not resolve.
    #[must_use]
    pub const fn sources(&self) -> &std::collections::BTreeSet<String> {
        &self.sources
    }

    /// The obligation of every bare-guard site of the sound local
    /// declarations ([`Facts::sound`]), sorted by declaration and then span:
    /// an obligation in a declaration an error the checker recovered from
    /// lies in, or that reads one, rests on that error.
    #[must_use]
    pub fn obligations(&self) -> &[Obligation] {
        &self.obligations
    }

    /// The checked module set, when no error was found.
    #[must_use]
    pub const fn module_set(&self) -> Option<&Arc<CheckedModuleSet>> {
        self.module_set.as_ref()
    }

    /// The `@types.v2` document of the local declarations checked, when the
    /// workspace resolved: the records of the declarations whose header is
    /// decided ([`Facts::decided`]), of each implementation written in one,
    /// and the [`obligations`](Self::obligations).
    #[must_use]
    pub fn types_document(&self) -> Option<&str> {
        self.types.as_deref()
    }

    /// The qualified name and module-set index of every function lowered.
    #[must_use]
    pub fn functions(&self) -> &[(String, usize)] {
        &self.functions
    }

    /// The predicate of the bare `requires` of the function at module-set
    /// index `function`, over its parameter slots, when it has one: the
    /// guard the module set holds no code for, which a call boundary outside
    /// any checked caller discharges (`docs/spec/02-type-system.md`, "Bare
    /// guards"). `None` when no module set was built.
    #[must_use]
    pub fn bare_requires(&self, function: usize) -> Option<&vibra_ir::Node> {
        self.bare_requires.get(&function)
    }

    /// The module-set index of the function the reference `entry` names,
    /// written as an atom (`@app.main.main`): a module-level function of a
    /// checked module with no parameters, positional or labelled. `None`
    /// when no module set was built, when `entry` names no lowered
    /// module-level function, and when the function has a parameter.
    #[must_use]
    pub fn root(&self, entry: &str) -> Option<usize> {
        let set = self.module_set.as_ref()?;
        let qualified = entry.strip_prefix('@')?;
        let (_, index) = self.functions.iter().find(|(name, _)| name == qualified)?;
        let function = set.functions().get(*index)?;
        let parameterless = match function.signature.type_info() {
            vibra_ir::Type::Fn(signature) => {
                signature.parameters.is_empty() && signature.labels.entries().is_empty()
            }
            vibra_ir::Type::Proc(signature) => {
                signature.parameters.is_empty() && signature.labels.entries().is_empty()
            }
            _ => false,
        };
        parameterless.then_some(*index)
    }
}

/// Checks the units named in `units` (`@app`, `@tests`) of a resolved
/// workspace, every module they import, and every module of the embedded
/// standard library. A name in `units` may also be one module's path
/// (`@tests.math`), which covers that module and its imports.
#[must_use]
pub fn check_workspace(input: &ResolveInput, units: &[String]) -> CheckResult {
    check_targets(input, units, &[])
}

/// [`check_workspace`], which also resolves the `entry` and the `effects`
/// list of each binary target of `targets` against the checked program
/// ([`CheckResult::targets`]): `docs/spec/04-programs-and-packages.md`,
/// "Targets".
#[must_use]
pub fn check_targets(
    input: &ResolveInput,
    units: &[String],
    targets: &[TargetEntry],
) -> CheckResult {
    check_targets_with(input, units, targets, false)
}

/// Check for editor feedback with a zero budget for optional local guard
/// folding. Any actual deferral is an error and prevents executable output.
#[must_use]
pub fn check_feedback(
    input: &ResolveInput,
    units: &[String],
    targets: &[TargetEntry],
) -> CheckResult {
    check_targets_with(input, units, targets, true)
}

fn check_targets_with(
    input: &ResolveInput,
    units: &[String],
    targets: &[TargetEntry],
    feedback: bool,
) -> CheckResult {
    match load_stdlib() {
        Ok(stdlib) => check_with(input, units, &stdlib, targets, feedback),
        Err(error) => CheckResult::rejected(vec![error.diagnostic().clone()]),
    }
}

/// The faults of the embedded library `stdlib` that only checking it finds:
/// every diagnostic the contract review reports for one of its declarations,
/// such as `@contract.unsupportedPredicate` for a predicate outside the
/// certified fragment. The loader refuses a library with one, as it refuses
/// a fault of `check_externals`.
pub(crate) fn library_faults(stdlib: &Stdlib) -> Vec<Diagnostic> {
    let input = ResolveInput::new(
        PackageId::new(SOURCE_PACKAGE, SOURCE_VERSION),
        Vec::new(),
        stdlib.overlay().embedded_unit(),
    );
    // The library's own check is no check of a workspace's session.
    session::suspended(|| check_with(&input, &[], stdlib, &[], false).library_faults)
}

/// [`check_targets`] with the loaded library `stdlib`.
fn check_with(
    input: &ResolveInput,
    units: &[String],
    stdlib: &Stdlib,
    targets: &[TargetEntry],
    feedback: bool,
) -> CheckResult {
    let mut sources = Vec::new();
    for unit in input.units() {
        for module in unit.modules() {
            sources.push(Source {
                path: module.path().to_owned(),
                source_id: module.source_id().to_owned(),
                bytes: module.bytes().to_vec(),
                embedded: false,
                tests: unit.kind() == UnitKind::Tests,
                package: unit.package().map(|package| PackageName {
                    name: package.name().to_owned(),
                    version: package.version().to_owned(),
                }),
            });
        }
    }
    for module in input.embedded().modules() {
        sources.push(Source {
            path: module.path().to_owned(),
            source_id: module.source_id().to_owned(),
            bytes: module.bytes().to_vec(),
            embedded: true,
            tests: false,
            package: None,
        });
    }
    // In a session, the check takes from the session's last check what that
    // check already decided of this input (`session`).
    let mut reuse = session::begin();
    let documents = match reuse.as_mut() {
        Some(reuse) => reuse.parse(input, &sources),
        None => parse_all(&sources),
    };
    let resolution = match reuse.as_mut() {
        Some(reuse) => reuse.resolution(input),
        None => Rc::new(resolve(input)),
    };
    let mut diagnostics = resolution.diagnostics().to_vec();
    // A workspace that does not resolve is reported as resolution reports
    // it. The check goes on past it for the facts of what resolved, and of
    // each declaration they decide; its own findings are not reported.
    let unresolved = resolution.has_errors();
    let inputs = build_inputs(input, stdlib, units, &resolution);
    let recording = facts::begin();
    let program = Program::build(&sources, &documents, &inputs);
    if let Some(reuse) = reuse.as_mut() {
        reuse.admit(&program, &inputs);
    }
    recording.index(&program);
    let targets = effects::entry::check_targets(&program, targets);
    let mut result =
        lower::check_program(program, &documents, feedback, reuse.as_ref());
    if let Some(reuse) = reuse {
        reuse.finish(input, sources, documents, Rc::clone(&resolution));
    }
    result.targets = targets;
    diagnostics.append(&mut result.diagnostics);
    let mut facts =
        recording.finish(&diagnostics, &result.decided, &result.exact, &resolution);
    facts.keep_obligations(result.obligations.clone());
    facts.keep_declared(std::mem::take(&mut result.declared));
    if unresolved {
        // The required import is a fact of one module, reported beside the
        // errors resolution found (`testing::settled`).
        let mut reported = resolution.diagnostics().to_vec();
        reported.extend(testing::settled(&result.decided, &resolution));
        let mut rejected = CheckResult::rejected(reported);
        rejected.facts = Arc::new(facts);
        rejected.targets = result.targets;
        return rejected;
    }
    result.resolved = true;
    result.diagnostics = diagnostics;
    // What rests on an error the checker recovered from stays with it: the
    // check keeps the obligations of the sound declarations, and the
    // document the records of the declarations whose header is decided.
    result
        .obligations
        .retain(|obligation| facts.sound(obligation.source_id(), obligation.span()));
    result.types = result.types_entries.take().map(|entries| {
        entries.document(&result.obligations, |source_id, span| {
            facts.decided_at(source_id, span)
        })
    });
    result.facts = Arc::new(facts);
    if result.has_errors() {
        result.module_set = None;
        if !result.only_unavailable() {
            result.tests.clear();
            result.test_set = None;
        }
        result.functions.clear();
        result.bare_requires.clear();
    }
    result
}

/// Checks one `.vib` source as the only module of a one-module library
/// workspace with the embedded standard library.
///
/// The source keeps `source_id` as its identity, so its diagnostics and
/// spans are those the workspace check reports for the same module, whose
/// path is `@app.main`.
#[must_use]
pub fn check_source(source_id: &str, source: &str) -> CheckResult {
    let stdlib = match load_stdlib() {
        Ok(stdlib) => stdlib,
        Err(error) => return CheckResult::rejected(vec![error.diagnostic().clone()]),
    };
    let input = ResolveInput::new(
        PackageId::new(SOURCE_PACKAGE, SOURCE_VERSION),
        vec![SourceUnit::new(
            SOURCE_UNIT,
            UnitKind::Lib,
            vec![SourceModule::new(
                SOURCE_MODULE,
                source_id,
                source.as_bytes().to_vec(),
            )],
        )],
        stdlib.overlay().embedded_unit(),
    );
    check_workspace(&input, &[SOURCE_UNIT.to_owned()])
}

/// The outcome of [`interpret`].
#[derive(Clone, Debug)]
pub struct Interpretation {
    /// The check of the source.
    pub check: CheckResult,
    /// The module-set index of the root, when the source was accepted.
    pub root: Option<usize>,
    /// The run, when the source was accepted.
    pub run: Option<Result<Execution, RuntimeError>>,
}

/// A root that names no function an accepted source can be entered at: the
/// reference written, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootError {
    entry: String,
}

impl RootError {
    /// The reference the root was named by.
    #[must_use]
    pub fn entry(&self) -> &str {
        &self.entry
    }
}

impl std::fmt::Display for RootError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "`{}` names no module-level function of the source without parameters",
            self.entry
        )
    }
}

impl std::error::Error for RootError {}

/// Checks one source as [`check_source`] does and, when it is accepted, runs
/// the function `entry` names, as [`interpret_program`] finds it, in the
/// reference interpreter under `budget`.
///
/// # Errors
///
/// As [`interpret_program`].
pub fn interpret(
    source_id: &str,
    source: &str,
    entry: &str,
    budget: MemoryBudget,
) -> Result<Interpretation, RootError> {
    let (check, program) = interpret_program(source_id, source, entry)?;
    Ok(Interpretation {
        check,
        root: program.as_ref().map(CheckedProgram::entry),
        run: program.map(|program| vibra_interp::run(&program, budget)),
    })
}

/// Checks one source as [`check_source`] does and answers, with the check, the
/// program [`interpret`] runs: the one that starts in the function `entry`
/// names, a reference written as an atom (`@app.main.main`) to a module-level
/// function of the source, whose module is `@app.main`, with no parameters
/// (`docs/spec/07-diagnostics-and-conformance.md`, "Case operations and
/// inputs"). `None` when the source is not accepted, or has no valid program,
/// which the check's diagnostics then say, as they do for [`interpret`]: a
/// check that refutes the source reports the check alone. A valid source
/// with an unencodable result gives [`CheckResult::interpret_refusal`] and
/// no program. Nothing is run in either case.
///
/// # Errors
///
/// [`RootError`] when the source is accepted and `entry` names no such
/// function ([`CheckResult::root`]).
pub fn interpret_program(
    source_id: &str,
    source: &str,
    entry: &str,
) -> Result<(CheckResult, Option<CheckedProgram>), RootError> {
    let mut check = check_source(source_id, source);
    let Some(set) = check.module_set.clone() else {
        return Ok((check, None));
    };
    let root = check.root(entry).ok_or_else(|| RootError {
        entry: entry.to_owned(),
    })?;
    if let Some(function) = set.functions().get(root)
        && let vibra_ir::Type::Fn(signature) = function.signature.type_info()
        && !set.is_encodable(&signature.result)
    {
        check.interpret_invalid_input = true;
        return Ok((check, None));
    }
    match CheckedProgram::for_entry(set, root) {
        Ok(program) => Ok((check, Some(program))),
        Err(error) => {
            check.diagnostics.push(
                Diagnostic::new(
                    DiagnosticCode::RuntimeInvalidCheckedProgram,
                    ByteSpan::empty_at(0),
                    format!("the checked program is not valid: {error}"),
                )
                .with_source_id(source_id),
            );
            Ok((check, None))
        }
    }
}

fn build_inputs<'s>(
    input: &ResolveInput,
    stdlib: &Stdlib,
    units: &'s [String],
    resolution: &vibra_resolve::Resolution,
) -> BuildInputs<'s> {
    let builtin = stdlib
        .modules()
        .iter()
        .find(|module| module.path().ends_with(".builtin"))
        .map(|module| module.path().to_owned());
    let prelude = PRELUDE
        .iter()
        .filter_map(|name| match stdlib.prelude().get(*name) {
            Some(declaration) => Some((
                (*name).to_owned(),
                declaration.module().to_owned(),
                declaration.name().to_owned(),
            )),
            None => builtin
                .as_ref()
                .map(|module| ((*name).to_owned(), module.clone(), (*name).to_owned())),
        })
        .collect();
    let role = |role: crate::Role| {
        stdlib.role(role).map(|declaration| {
            (
                declaration.module().to_owned(),
                declaration.name().to_owned(),
            )
        })
    };
    BuildInputs {
        local: PackageName {
            name: input.package().name().to_owned(),
            version: input.package().version().to_owned(),
        },
        embedded: PackageName {
            name: stdlib.package_name().to_owned(),
            version: stdlib.package_version().to_owned(),
        },
        units,
        chosen: resolution
            .chosen()
            .iter()
            .map(|(choice, associated)| {
                (choice.clone(), associated.as_str().to_owned())
            })
            .collect(),
        prelude,
        str_role: role(crate::Role::Str),
        bool_role: role(crate::Role::Bool),
        library: stdlib
            .library()
            .iter()
            .map(|(library, declaration)| {
                (
                    *library,
                    declaration.module().to_owned(),
                    declaration.name().to_owned(),
                )
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests;
