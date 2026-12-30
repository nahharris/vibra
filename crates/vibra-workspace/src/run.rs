//! The run of a binary target: admit, start, enter, map the ending, and
//! release.
//!
//! `docs/spec/06-runtime.md`, "Entry outcome", "Traps", and "Host world"
//! ("Recipes under a world"), and `docs/spec/05-tooling.md`, the result
//! table and "Exit code of a program", are the authority; the observation is
//! the `@targetRun.v2` document of `docs/spec/07-diagnostics-and-conformance.md`,
//! "Persistent observations".
//!
//! [`run_target`] selects the target (the one binary target when none is
//! named), checks the snapshot for it, and ends with `@command.diagnostics`
//! and no startup when the check has an error. It then builds the driver of
//! the [`Launch`], admits the target's validated binding plan against the
//! checked entry and the target's `effects`, starts it, runs the entry with
//! the bound grants as the invocation after the startup reads, maps the
//! ending to a [`CommandResult`], and releases. Every ending after startup
//! begins passes the one release, in reverse acquisition order.
//!
//! | Ending | Result | Record |
//! | --- | --- | --- |
//! | `ExitCode` zero | `@command.ok` | `applicationCode` 0, `programResult` the canonical text |
//! | `ExitCode` non-zero | `@command.programFailed` | `applicationCode` the code, no trap |
//! | a refused required leaf, a failed acquisition | `@command.operationalFailure` | the startup diagnostic, no `programResult` |
//! | a defect trap | `@command.trap` | the trap record with its source origin, when known |
//! | memory exhaustion | `@command.operationalFailure` | `@runtime.memoryExhausted`, the limit `memory` reached |
//! | a module nested past the source nesting limit | `@command.diagnostics` | `@tool.limitExceeded` alone, the limit `sourceNesting` reached, no startup |
//! | no driver for a provider | `@command.unavailable` | `@tool.unavailable` |
//!
//! Under [`Launch::World`] the program's streams are the world's, and the
//! outcome's `stdout` and `stderr` are what the entry wrote. Under
//! [`Launch::System`] the program's input is the process's own; its output
//! goes to the process's own streams, and the outcome holds no copy of it,
//! unless the launch captures it, as `vibra run` does in JSON format: then
//! the outcome's `stdout` and `stderr` are what the entry wrote, and nothing
//! reaches the process's streams.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::ffi::OsString;
use std::rc::Rc;
use std::sync::Arc;

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_host::driver::Driver;
use vibra_host::launch::{self, Ending, Launched, Observation};
pub use vibra_host::launch::{CommandResult, TrapRecord};
use vibra_host::recipe::{BindingPlan, LeafName};
use vibra_host::startup::{EntryLeaf, EntryShape, StartupRecord};
use vibra_host::system::{
    Output, OutputSink, SystemDriver, SystemInputs, WriteFailure,
};
use vibra_host::trace::{AuditTrace, NO_REDACTION, StdlibIdentity, TraceHeader};
use vibra_host::world::{HostWorld, WorldDriver};
use vibra_interp::{EntryArgument, Execution, MemoryBudget, RuntimeError, run_entry};
use vibra_ir::authority::{Entered, Entry, GrantToken, HostContext, HostFault};
use vibra_ir::external::host::HostInterface;
use vibra_ir::{CheckedProgram, ObservedValue, Row, SourceOrigin, Trap, Type, Value};
use vibra_types::{GrantShape, load_stdlib};

use crate::approval::{ApprovalState, Expectations};
use crate::entry::EntryFacts;
use crate::identity::build::{BuildIdentity, PreparedBuild, build_identity};
use crate::identity::evidence::{PreparedEvidence, evidence};
use crate::project::TargetKind;
use crate::revision::workspace_revision;
use crate::semantic::{WorkspaceCheck, check_snapshot};
use crate::snapshot::SourceSnapshot;

/// Where the grants of a run come from.
#[derive(Clone, Debug)]
pub enum Launch<'a> {
    /// A fake world: a fresh copy of the document's world, for conformance
    /// and the tool's tests.
    World(&'a HostWorld),
    /// The process: `vibra run`, with the program's arguments.
    System {
        /// The program's arguments, in order.
        arguments: Vec<OsString>,
        /// Whether the program's standard output and standard error are
        /// kept in the outcome instead of written to the process's own.
        capture: bool,
    },
}

/// A standard output or error kept in memory, shared with the run that
/// reads it once every grant is released.
#[derive(Clone, Debug, Default)]
struct Captured(Rc<RefCell<Vec<u8>>>);

impl Captured {
    fn bytes(&self) -> Vec<u8> {
        self.0.borrow().clone()
    }
}

impl OutputSink for Captured {
    fn write(&mut self, bytes: &[u8]) -> Result<(), WriteFailure> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(())
    }
}

/// How one run of a target ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunOutcome {
    /// The selected binary target's atom; `None` when none was selected.
    pub target: Option<String>,
    /// The `@command.*` result.
    pub result: CommandResult,
    /// The code the entry returned; `None` when it did not return.
    pub application_code: Option<u8>,
    /// The canonical text of the entry's result; `None` when it did not
    /// return.
    pub program_result: Option<String>,
    /// The startup record, every acquired binding `released`.
    pub startup: StartupRecord,
    /// The run's whole trace, its startup events first.
    pub trace: AuditTrace,
    /// The defect trap that ended the run, when one did.
    pub trap: Option<TrapRecord>,
    /// Every diagnostic: the check's, then that of the ending, if any.
    pub diagnostics: Vec<Diagnostic>,
    /// The limits the run reached, in order: `memory` after exhaustion.
    pub limits_reached: Vec<String>,
    /// Every byte the program wrote to its standard output.
    pub stdout: Vec<u8>,
    /// Every byte the program wrote to its standard error.
    pub stderr: Vec<u8>,
    /// The lines of the tool's log: each release the driver reported as
    /// failed, which changes neither the result nor the observation.
    pub log: Vec<String>,
    /// The state of every approval document of the snapshot the run started
    /// from ([crate::approval::state]); what the program then wrote under
    /// its grants is the program's authority.
    pub approvals: Vec<ApprovalState>,
}

impl RunOutcome {
    /// The canonical text of the `@targetRun.v2` observation.
    #[must_use]
    pub fn document(&self) -> String {
        launch::document(&Observation {
            result: self.result,
            application_code: self.application_code,
            stdout: &self.stdout,
            stderr: &self.stderr,
            startup: &self.startup,
            trap: self.trap.as_ref(),
            trace: &self.trace,
        })
    }
}

/// Runs the binary target `target` of `snapshot`, or its one binary target
/// when `target` is `None`, under `launch` and `budget`, its check under
/// the `expectations` of the command line.
#[must_use]
pub fn run_target(
    snapshot: &SourceSnapshot,
    target: Option<&str>,
    launch: Launch<'_>,
    budget: MemoryBudget,
    expectations: &Expectations,
) -> RunOutcome {
    match prepare_target(snapshot, target, expectations) {
        Err(ended) => *ended,
        Ok(prepared) => match launch {
            Launch::World(world) => prepared.run_with(
                &mut WorldDriver::new(world),
                &mut prepared.interpreter(budget),
                |driver| {
                    let output = driver.output();
                    (output.stdout.to_vec(), output.stderr.to_vec())
                },
            ),
            Launch::System { arguments, capture } => {
                let mut inputs = SystemInputs::process(arguments);
                let captured = capture.then(|| {
                    let streams = (Captured::default(), Captured::default());
                    inputs.stdout = Output::Replaced(Box::new(streams.0.clone()));
                    inputs.stderr = Output::Replaced(Box::new(streams.1.clone()));
                    streams
                });
                prepared.run_with(
                    &mut SystemDriver::new(inputs),
                    &mut prepared.interpreter(budget),
                    |_| {
                        captured.map_or_else(
                            || (Vec::new(), Vec::new()),
                            |(stdout, stderr)| (stdout.bytes(), stderr.bytes()),
                        )
                    },
                )
            }
        },
    }
}

/// [`run_target`] on a driver the caller gives: the program's standard
/// output and standard error are what `output` reads of the driver once
/// every grant is released. A test that observes or paces the program's
/// host calls runs it through this.
#[must_use]
pub fn run_target_on<D: Driver>(
    snapshot: &SourceSnapshot,
    target: Option<&str>,
    driver: &mut D,
    budget: MemoryBudget,
    expectations: &Expectations,
    output: impl FnOnce(&D) -> (Vec<u8>, Vec<u8>),
) -> RunOutcome {
    match prepare_target(snapshot, target, expectations) {
        Err(ended) => *ended,
        Ok(prepared) => {
            prepared.run_with(driver, &mut prepared.interpreter(budget), output)
        }
    }
}

/// The trace of a run that recorded nothing.
fn empty_trace(revision: &str, target: Option<&str>) -> AuditTrace {
    AuditTrace {
        revision: revision.to_owned(),
        target: target.map(str::to_owned),
        drivers: Vec::new(),
        policies: BTreeMap::new(),
        redaction: NO_REDACTION.to_owned(),
        events: Vec::new(),
    }
}

/// An outcome that ended before startup began.
fn before_startup(
    revision: &str,
    target: Option<&str>,
    result: CommandResult,
    diagnostics: Vec<Diagnostic>,
    trap: Option<TrapRecord>,
) -> Box<RunOutcome> {
    Box::new(RunOutcome {
        target: target.map(str::to_owned),
        result,
        application_code: None,
        program_result: None,
        startup: StartupRecord::not_started(),
        trace: empty_trace(revision, target),
        trap,
        diagnostics,
        limits_reached: Vec::new(),
        stdout: Vec::new(),
        stderr: Vec::new(),
        log: Vec::new(),
        approvals: Vec::new(),
    })
}

/// A defect of the toolchain found before startup: the trap
/// `@runtime.invalidCheckedProgram`, with no origin.
fn defect(
    revision: &str,
    target: &str,
    mut diagnostics: Vec<Diagnostic>,
    message: String,
) -> Box<RunOutcome> {
    diagnostics.push(Diagnostic::new(
        DiagnosticCode::RuntimeInvalidCheckedProgram,
        ByteSpan::empty_at(0),
        message,
    ));
    before_startup(
        revision,
        Some(target),
        CommandResult::Trap,
        diagnostics,
        Some(TrapRecord {
            trap: Trap::InvalidCheckedProgram,
            origin: None,
        }),
    )
}

/// What admission needs of the checked entry of `facts`.
fn entry_shape(facts: &EntryFacts) -> Option<EntryShape> {
    let leaves = facts
        .leaves()
        .iter()
        .map(|leaf| {
            Some(EntryLeaf {
                name: LeafName::new(leaf.name()),
                interface: HostInterface::by_owner_path(&format!(
                    "@{}",
                    leaf.leaf().interface().path()
                ))?,
                optional: leaf.leaf().optional(),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(EntryShape {
        row: facts.row(),
        leaves,
    })
}

/// A serial development session with a fixed selector. The current
/// snapshot includes the project, paths, units, exact source and dependency
/// bytes, approvals, unavailable inputs and nesting failures. The compiler,
/// library and budget are fixed for this process.
#[derive(Debug)]
pub struct TargetSession {
    selector: Option<String>,
    last: Option<(SourceSnapshot, Expectations, PreparedTarget)>,
}

impl TargetSession {
    /// Start without a prepared target.
    #[must_use]
    pub fn new(selector: Option<&str>) -> Self {
        Self {
            selector: selector.map(str::to_owned),
            last: None,
        }
    }

    /// Reuse only a complete preparation of precisely these inputs.
    /// The boolean indicates an exact hit. No launch state is cached.
    ///
    /// # Errors
    ///
    /// Same as [prepare_target]. A failed edit cannot run the previous target.
    pub fn prepare(
        &mut self,
        snapshot: &SourceSnapshot,
        expectations: &Expectations,
    ) -> Result<(&PreparedTarget, bool), Box<RunOutcome>> {
        let hit = self.last.as_ref().is_some_and(|(previous, pins, _)| {
            pins == expectations && previous == snapshot
        });
        if !hit {
            self.last = None;
            let prepared =
                prepare_target(snapshot, self.selector.as_deref(), expectations)?;
            self.last = Some((snapshot.clone(), expectations.clone(), prepared));
        }
        let Some((_, _, prepared)) = self.last.as_ref() else {
            return Err(defect(
                "",
                "",
                Vec::new(),
                "missing session target".to_owned(),
            ));
        };
        Ok((prepared, hit))
    }
}

impl PreparedTarget {
    /// Run a grant-free development entry with fresh startup state.
    /// A target with leaves is refused before any driver is constructed.
    #[must_use]
    pub fn interpret_local(&self) -> RunOutcome {
        if !self.shape.leaves.is_empty() {
            return *before_startup(
                &self.header.revision,
                self.header.target.as_deref(),
                CommandResult::InvalidInput,
                Vec::new(),
                None,
            );
        }
        self.run_with(
            &mut SystemDriver::new(SystemInputs::process(Vec::new())),
            &mut self.interpreter(MemoryBudget::DEFAULT),
            |_| (Vec::new(), Vec::new()),
        )
    }
}

/// Everything a run needs before it builds its driver.
#[derive(Debug)]
pub struct PreparedTarget {
    /// The project's source id and the span of the target's name value.
    pub target_origin: SourceOrigin,
    /// The identities carried by the audit trace.
    pub header: TraceHeader,
    facts: EntryFacts,
    /// The checked entry's row and leaves.
    pub shape: EntryShape,
    /// The checked program rooted at this target.
    pub program: CheckedProgram,
    /// The source ids of the modules the check of this target covered.
    pub sources: BTreeSet<String>,
    diagnostics: Vec<Diagnostic>,
    approvals: Vec<ApprovalState>,
    /// The check the target was prepared from, kept so that
    /// [`Self::build_evidence`] states what this check decided. No run reads
    /// it.
    check: WorkspaceCheck,
    /// The exact diagnostic of the ending of the run in progress, when its
    /// executor knows more than the shared ending holds. [Self::run_with]
    /// empties it before a launch and takes it after, so every run of the
    /// interpreter reports it, watched or not.
    detail: RefCell<Option<Diagnostic>>,
}

/// Selects and checks the binary target and prepares its entry for launch.
///
/// # Errors
///
/// The command's outcome when selection, checking, or preparation failed.
pub fn prepare_target(
    snapshot: &SourceSnapshot,
    target: Option<&str>,
    expectations: &Expectations,
) -> Result<PreparedTarget, Box<RunOutcome>> {
    prepare_observing(snapshot, target, expectations, |_| {})
}

/// Prepare as in [`prepare_target`], exposing the same check to commands
/// that report its obligations, warnings and approval decisions.
///
/// # Errors
///
/// As for [`prepare_target`]. Invalid selection never calls `observe`.
pub fn prepare_observing(
    snapshot: &SourceSnapshot,
    target: Option<&str>,
    expectations: &Expectations,
    observe: impl FnOnce(&WorkspaceCheck),
) -> Result<PreparedTarget, Box<RunOutcome>> {
    let revision: &str =
        &workspace_revision(&snapshot.revision_records()).unwrap_or_default();
    let project = snapshot.project().project();
    let invalid = || {
        before_startup(
            revision,
            None,
            CommandResult::InvalidInput,
            Vec::new(),
            None,
        )
    };
    let selected = match target {
        Some(name) => project
            .targets()
            .iter()
            .find(|declared| declared.name() == name)
            .filter(|declared| declared.kind() == TargetKind::Bin),
        None => {
            let mut binaries = project
                .targets()
                .iter()
                .filter(|declared| declared.kind() == TargetKind::Bin);
            binaries.next().filter(|_| binaries.next().is_none())
        }
    };
    let selected = selected.ok_or_else(invalid)?;
    let name = selected.name();
    let check = check_snapshot(snapshot, Some(name), expectations);
    observe(&check);
    let diagnostics = check.diagnostics().to_vec();
    let approvals = check.approvals().to_vec();
    // Every ending after the check states the approvals it saw.
    let stated = |mut outcome: Box<RunOutcome>| {
        outcome.approvals.clone_from(&approvals);
        outcome
    };
    if check.has_errors() {
        let result = if check.only_unavailable() {
            CommandResult::Unavailable
        } else {
            CommandResult::Diagnostics
        };
        let mut outcome =
            before_startup(revision, Some(name), result, diagnostics, None);
        // A reached limit, a module nested past the source nesting limit
        // among them, is an unknown, incomplete observation.
        outcome
            .limits_reached
            .extend(check.limits_reached().iter().cloned());
        return Err(stated(outcome));
    }
    let library = match load_stdlib() {
        Ok(stdlib) => StdlibIdentity {
            package: stdlib.package_name().to_owned(),
            version: stdlib.package_version().to_owned(),
        },
        Err(error) => {
            let mut diagnostics = diagnostics;
            diagnostics.push(error.diagnostic().clone());
            return Err(stated(before_startup(
                revision,
                Some(name),
                CommandResult::Diagnostics,
                diagnostics,
                None,
            )));
        }
    };
    let Some(facts) = check.entries().iter().find(|facts| facts.target() == name)
    else {
        return Err(stated(defect(
            revision,
            name,
            diagnostics,
            format!("the checked target `{name}` has no entry facts"),
        )));
    };
    let entry = check.check().and_then(|checked| {
        let set = checked.module_set()?;
        let index = checked
            .functions()
            .iter()
            .find(|(function, _)| function == facts.signature().function())
            .map(|(_, index)| *index)?;
        Some(CheckedProgram::for_entry(Arc::clone(set), index))
    });
    let program = match entry {
        Some(Ok(program)) => program,
        Some(Err(error)) => {
            return Err(stated(defect(
                revision,
                name,
                diagnostics,
                format!("the entry of `{name}` is not a valid entry: {error}"),
            )));
        }
        None => {
            return Err(stated(defect(
                revision,
                name,
                diagnostics,
                format!("the entry of `{name}` was not lowered"),
            )));
        }
    };
    let Some(shape) = entry_shape(facts) else {
        return Err(stated(defect(
            revision,
            name,
            diagnostics,
            format!("a grant leaf of `{name}` has no host interface"),
        )));
    };
    Ok(PreparedTarget {
        target_origin: SourceOrigin::new(project.source_id(), selected.name_span()),
        header: TraceHeader {
            revision: revision.to_owned(),
            target: Some(name.to_owned()),
            library,
        },
        facts: facts.clone(),
        shape,
        program,
        sources: check
            .check()
            .map(|checked| checked.sources().clone())
            .unwrap_or_default(),
        diagnostics,
        approvals,
        check,
        detail: RefCell::new(None),
    })
}

/// An ending that is an executor's own and none of the program's: the two
/// things a tool can say of it, each with the executor's diagnostic. Every
/// executor [`PreparedTarget::run_with`] runs states its own ending as one
/// of them; an executor with none has `Infallible`.
#[derive(Debug)]
pub enum ToolEnding {
    /// The executor cannot run the program: `@command.unavailable`.
    Unavailable(Box<Diagnostic>),
    /// A limit of the tool stopped the run, or the run made a value the
    /// tool cannot carry: `@command.operationalFailure`.
    Operational(Box<Diagnostic>),
}

impl From<Infallible> for ToolEnding {
    fn from(never: Infallible) -> Self {
        match never {}
    }
}

/// The checked target on the reference interpreter.
#[derive(Debug)]
pub struct Interpreter<'a> {
    target: &'a PreparedTarget,
    budget: MemoryBudget,
    instrumentation: Option<vibra_interp::Instrumentation>,
}

impl Entry for Interpreter<'_> {
    type Other = ToolEnding;

    fn enter(
        &mut self,
        bindings: &[(String, Option<GrantToken>)],
        first_invocation: u64,
        host: &mut dyn HostContext,
    ) -> Result<Entered, Self::Other> {
        self.instrumentation = None;
        let bound = bindings
            .iter()
            .map(|(leaf, token)| (leaf.as_str(), *token))
            .collect();
        let parameters = self.target.facts.signature().parameters();
        let grants = match arguments(parameters, &bound) {
            Ok(grants) => grants,
            Err(message) => {
                return Ok(Entered::Trap {
                    trap: Trap::InvalidHostValue,
                    origin: None,
                    message,
                });
            }
        };
        let result = run_entry(
            &self.target.program,
            grants,
            first_invocation,
            host,
            self.budget,
        );
        self.instrumentation = result.as_ref().ok().map(|run| run.instrumentation);
        self.finish(result)
    }
}

impl Interpreter<'_> {
    /// Measurements of the last successful entry, if it returned.
    #[must_use]
    pub fn instrumentation(&self) -> Option<vibra_interp::Instrumentation> {
        self.instrumentation
    }

    /// The ending of a run of the entry. The interpreter knows the exact
    /// budget and the fixture that conflicts, which the shared ending does
    /// not hold: it leaves that diagnostic with the target as the detail of
    /// the run.
    fn finish(
        &self,
        result: Result<Execution, RuntimeError>,
    ) -> Result<Entered, ToolEnding> {
        match result {
            Ok(execution) => match exit_code(&execution) {
                Some(code) => Ok(Entered::Returned(code)),
                None => Ok(Entered::Trap {
                    trap: Trap::InvalidCheckedProgram,
                    origin: None,
                    message: "the entry returned a value that is no `ExitCode`"
                        .to_owned(),
                }),
            },
            Err(error) => match error {
                RuntimeError::Trap {
                    trap,
                    origin,
                    message,
                } => Ok(Entered::Trap {
                    trap,
                    origin,
                    message,
                }),
                RuntimeError::MemoryExhausted { .. } => {
                    self.target.detail.replace(Some(error.diagnostic()));
                    Ok(Entered::MemoryExhausted)
                }
                RuntimeError::ConflictingFixture { ref origin, .. } => {
                    let diagnostic = error.diagnostic();
                    let message = diagnostic.message().to_owned();
                    self.target.detail.replace(Some(diagnostic));
                    let origin = origin.clone();
                    Ok(Entered::Trap {
                        trap: Trap::InvalidHostValue,
                        origin,
                        message,
                    })
                }
                RuntimeError::Unavailable { .. } => {
                    Err(ToolEnding::Unavailable(Box::new(error.diagnostic())))
                }
                RuntimeError::ReductionsExhausted { .. }
                | RuntimeError::UnsupportedValue { .. } => {
                    Err(ToolEnding::Operational(Box::new(error.diagnostic())))
                }
            },
        }
    }
}

impl PreparedTarget {
    /// The validated binding recipes.
    #[must_use]
    pub fn plan(&self) -> &BindingPlan {
        self.facts.plan()
    }

    /// The written effects of the selected target.
    #[must_use]
    pub fn ceiling(&self) -> Row {
        self.facts.ceiling()
    }

    /// The semantic identity of a build of this target, and the canonical
    /// text of the `evidence` record of its manifest
    /// (`docs/spec/04-programs-and-packages.md`, "Target evidence"): the
    /// entry's closure through its dependencies and the standard library, its
    /// grant bindings, and the approval of the target. The identity is the
    /// one [`build_identity`] gives the same inputs; the evidence is no part
    /// of it.
    ///
    /// `snapshot` is the snapshot this target was prepared from. Its revision
    /// is compared before anything else of it is read. Only a build calls
    /// this: a run computes no evidence.
    ///
    /// # Errors
    ///
    /// `snapshot` is another snapshot, an input of the identity is missing,
    /// or an identity the evidence states is not decided. An entry of the
    /// evidence never omits an identity that could not be computed.
    pub fn build_evidence(
        &self,
        snapshot: &SourceSnapshot,
    ) -> Result<(BuildIdentity, String), &'static str> {
        self.evidence_job(snapshot)()
    }

    /// Borrow just the immutable inputs for computing build evidence.
    /// Execution-only diagnostic state stays on the owner thread.
    pub fn evidence_job<'a>(
        &'a self,
        snapshot: &'a SourceSnapshot,
    ) -> impl FnOnce() -> Result<(BuildIdentity, String), &'static str> + Send + 'a
    {
        let build = PreparedBuild {
            snapshot,
            header: &self.header,
            plan: self.plan(),
            ceiling: self.ceiling(),
            program: &self.program,
            sources: &self.sources,
        };
        let facts = PreparedEvidence {
            snapshot,
            sources: &self.sources,
            check: self.check.check(),
            entries: self.check.entries(),
            covered: self.check.covered(),
            facts: &self.facts,
            approvals: &self.approvals,
        };
        move || {
            let identity = build_identity(&build)?;
            let record = evidence(&facts).map_err(|error| error.reason())?;
            Ok((identity, record))
        }
    }

    /// An entry that can be run directly or watched at the broker boundary.
    #[must_use]
    pub fn interpreter(&self, budget: MemoryBudget) -> Interpreter<'_> {
        Interpreter {
            target: self,
            budget,
            instrumentation: None,
        }
    }

    /// Runs the checked target. Read both streams only after release.
    #[must_use]
    pub fn run_with<D: Driver, E: Entry>(
        &self,
        driver: &mut D,
        entry: &mut E,
        output: impl FnOnce(&D) -> (Vec<u8>, Vec<u8>),
    ) -> RunOutcome
    where
        E::Other: Into<ToolEnding>,
    {
        let inputs = launch::LaunchInputs {
            plan: self.plan(),
            shape: &self.shape,
            ceiling: &self.ceiling(),
            header: self.header.clone(),
        };
        self.detail.replace(None);
        let launched = launch::launch(&inputs, driver, entry);
        let detail = self.detail.take();
        self.outcome(launched, detail, output(driver))
    }

    /// The outcome of a finished launch. detail is the executor's exact
    /// diagnostic of a shared ending, which stands in the place of the one
    /// the seam makes for it.
    fn outcome<O: Into<ToolEnding>>(
        &self,
        launched: Launched<O>,
        detail: Option<Diagnostic>,
        (stdout, stderr): (Vec<u8>, Vec<u8>),
    ) -> RunOutcome {
        let Launched {
            ending,
            record: startup,
            trace,
            log,
        } = launched;
        let mut diagnostics = self.diagnostics.clone();
        let mut limits_reached = Vec::new();
        let shared = match ending {
            Ending::Refused(refusal) => Ok(Ending::Refused(refusal)),
            Ending::StartupFault(fault) => Ok(Ending::StartupFault(fault)),
            Ending::StartupFailed => Ok(Ending::StartupFailed),
            Ending::Entered(entered) => Ok(Ending::Entered(entered)),
            Ending::Other(other) => Err(other.into()),
        };
        let (result, application_code, trap) = match shared {
            Ok(ending) => {
                if matches!(
                    ending,
                    Ending::StartupFault(HostFault::MemoryExhausted)
                        | Ending::Entered(Entered::MemoryExhausted)
                ) {
                    limits_reached.push("memory".to_owned());
                }
                diagnostics.extend(detail.or_else(|| {
                    launch::diagnostic(&ending, &startup, &self.target_origin)
                }));
                launch::observed(&ending)
            }
            Err(other) => {
                let (result, diagnostic) = match other {
                    ToolEnding::Unavailable(diagnostic) => {
                        (CommandResult::Unavailable, diagnostic)
                    }
                    ToolEnding::Operational(diagnostic) => {
                        (CommandResult::OperationalFailure, diagnostic)
                    }
                };
                diagnostics.push(*diagnostic);
                (result, None, None)
            }
        };
        RunOutcome {
            target: Some(self.facts.target().to_owned()),
            result,
            application_code,
            program_result: application_code.and_then(|code| self.program_result(code)),
            startup,
            trace,
            trap,
            diagnostics,
            limits_reached,
            stdout,
            stderr,
            log,
            approvals: self.approvals.clone(),
        }
    }

    /// The canonical result at the checked type of the entry.
    fn program_result(&self, code: u8) -> Option<String> {
        let set = self.program.module_set();
        let function = set.functions().get(self.program.entry())?;
        let Type::Proc(signature) = function.signature.type_info() else {
            return None;
        };
        ObservedValue::new(
            signature.result.clone(),
            Value::Wrapper(Box::new(Value::U8(code))),
        )
        .encode(set.types())
        .ok()
    }
}

/// The `U8` of the `ExitCode` an entry returned.
fn exit_code(execution: &Execution) -> Option<u8> {
    match execution.value.value() {
        Value::Wrapper(inner) => match **inner {
            Value::U8(code) => Some(code),
            _ => None,
        },
        _ => None,
    }
}

/// One record parameter being built: the leaf name prefix of its fields,
/// the fields still to build, the fields built, and its own field name in
/// its parent.
struct Frame<'s> {
    prefix: String,
    pending: std::slice::Iter<'s, (String, GrantShape)>,
    built: Vec<(String, EntryArgument)>,
    label: String,
}

/// The entry's arguments, parameter by parameter, from what each leaf is
/// bound to: a grant, or an absent optional one. A record parameter is
/// built with an explicit stack, never by recursion.
///
/// # Errors
///
/// A leaf of a parameter that startup did not bind.
fn arguments(
    parameters: &[(String, GrantShape)],
    bound: &BTreeMap<&str, Option<GrantToken>>,
) -> Result<Vec<EntryArgument>, String> {
    let leaf = |name: &str| match bound.get(name) {
        Some(Some(token)) => Ok(EntryArgument::Grant(*token)),
        Some(None) => Ok(EntryArgument::Absent),
        None => Err(format!("startup bound no grant for the leaf `{name}`")),
    };
    let mut arguments = Vec::with_capacity(parameters.len());
    for (name, shape) in parameters {
        let name = format!("@{name}");
        let fields = match shape {
            GrantShape::Leaf(_) => {
                arguments.push(leaf(&name)?);
                continue;
            }
            GrantShape::Record(fields) => fields,
        };
        let mut stack = vec![Frame {
            prefix: name,
            pending: fields.iter(),
            built: Vec::new(),
            label: String::new(),
        }];
        while let Some(top) = stack.last_mut() {
            if let Some((field, shape)) = top.pending.next() {
                let full = format!("{}.{field}", top.prefix);
                match shape {
                    GrantShape::Leaf(_) => {
                        top.built.push((field.clone(), leaf(&full)?))
                    }
                    GrantShape::Record(inner) => stack.push(Frame {
                        prefix: full,
                        pending: inner.iter(),
                        built: Vec::new(),
                        label: field.clone(),
                    }),
                }
                continue;
            }
            let Some(done) = stack.pop() else { break };
            let value = EntryArgument::Record(done.built);
            match stack.last_mut() {
                Some(parent) => parent.built.push((done.label, value)),
                None => arguments.push(value),
            }
        }
    }
    Ok(arguments)
}

#[cfg(test)]
#[expect(
    clippy::expect_used,
    clippy::panic,
    reason = "tests assert by panicking on the fixtures they build"
)]
mod tests {
    //! The rows that need a driver seam: a wrapper of the world driver
    //! counts and orders releases, and can make one host call report a
    //! refusal its gate did not make, a driver fault that traps.

    use vibra_diagnostics::DiagnosticCode;
    use vibra_host::driver::{
        Acquire, Action, Completion, DriverIdentity, Gate, Progress, Resolved,
        ResourceId,
    };
    use vibra_host::recipe::Provider;
    use vibra_host::startup::AdmissionRefusal;
    use vibra_host::trace::Event;
    use vibra_host::world::{HostWorld, WorldDriver};
    use vibra_interp::MemoryBudget;
    use vibra_ir::Trap;

    use super::{CommandResult, Driver, RunOutcome, prepare_target};
    use crate::test_tree::Tree;

    /// The world driver, recording acquisitions and releases, refusing
    /// without a gate refusal on its `fault`-th call, counted from 1, and
    /// failing its first release for the reason `fail_release`.
    struct Counting {
        inner: WorldDriver,
        acquired: Vec<ResourceId>,
        released: Vec<ResourceId>,
        calls: usize,
        fault: Option<usize>,
        fail_release: Option<&'static str>,
        /// The call, counted from 1, at which the driver reports memory
        /// exhaustion.
        exhausted: Option<usize>,
        /// The provider whose resource the driver refuses to acquire.
        refused: Option<Provider>,
    }

    impl Driver for Counting {
        fn identity(&self, provider: Provider) -> Option<DriverIdentity> {
            self.inner.identity(provider)
        }

        fn acquire(&mut self, provider: Provider, resource: &Resolved) -> Acquire {
            if self.refused == Some(provider) {
                return Acquire::Refused;
            }
            let acquired = self.inner.acquire(provider, resource);
            if let Acquire::Acquired(id) = &acquired {
                self.acquired.push(*id);
            }
            acquired
        }

        fn release(&mut self, resource: ResourceId) -> Result<(), String> {
            self.released.push(resource);
            self.inner.release(resource)?;
            self.fail_release
                .take()
                .map_or(Ok(()), |why| Err(why.to_owned()))
        }

        fn call(
            &mut self,
            resource: ResourceId,
            action: &Action<'_>,
            gate: &mut dyn Gate,
        ) -> Completion {
            self.calls += 1;
            if self.fault == Some(self.calls) {
                return Completion::Refused;
            }
            if self.exhausted == Some(self.calls) {
                return Completion::MemoryExhausted(Progress::NONE);
            }
            self.inner.call(resource, action, gate)
        }
    }

    const PROJECT: &str = "{format = @project.v2 package = {name = \"hello\" version = \"0.1.0\"} \
        targets = [{name = @hello kind = @bin root = \"src/hello\" entry = @hello.main.main \
        effects = [@std.io.StderrText @std.io.StdoutText] grants = [\
        @err = {provider = @host.io.stderr resource = {kind = @processStream} after = []} \
        @out = {provider = @host.io.stdout resource = {kind = @processStream} after = []}]}] \
        dependencies = [=]}";

    /// Writes once to each stream, then `tail`.
    fn source(tail: &str) -> String {
        format!(
            "use @std.io.StderrText enduse\n\nuse @std.io.StdoutText enduse\n\n\
             use @std.process.ExitCode enduse\n\n\
             fn loop\n  takes {{n: I32}}\n  returns r: I32\n  do\n    \
             return I32.add(1i32 loop(n))\nendfn\n\n\
             proc main\n  takes {{err: StderrText out: StdoutText}}\n  \
             returns code: ExitCode\n  performs {{StderrText StdoutText}}\n  do\n    \
             let _ be await StdoutText.write(out \"hello\\n\") endlet\n    \
             let _ be await StderrText.write(err \"x\") endlet\n{tail}    \
             return ExitCode(0u8)\nendproc\n"
        )
    }

    const MAIN: &str = "src/hello/main.vib";

    fn run(
        tail: &str,
        fault: Option<usize>,
        budget: MemoryBudget,
    ) -> (RunOutcome, Counting) {
        run_failing_release(tail, fault, budget, None)
    }

    /// [`run`], with the driver's first release failing for `fail_release`.
    fn run_failing_release(
        tail: &str,
        fault: Option<usize>,
        budget: MemoryBudget,
        fail_release: Option<&'static str>,
    ) -> (RunOutcome, Counting) {
        run_with(tail, fault, budget, fail_release, None)
    }

    /// [`run`], with each of the driver's faults.
    fn run_with(
        tail: &str,
        fault: Option<usize>,
        budget: MemoryBudget,
        fail_release: Option<&'static str>,
        exhausted: Option<usize>,
    ) -> (RunOutcome, Counting) {
        let text = source(tail);
        let tree =
            Tree::new(&[("project.vibon", PROJECT), (MAIN, &text)]).expect("the tree");
        let snapshot = tree.snapshot().expect("the tree captures");
        let Ok(prepared) =
            prepare_target(&snapshot, None, &crate::Expectations::default())
        else {
            panic!("the target prepares");
        };
        let world = HostWorld::default();
        let mut driver = Counting {
            inner: WorldDriver::new(&world),
            acquired: Vec::new(),
            released: Vec::new(),
            calls: 0,
            fault,
            fail_release,
            exhausted,
            refused: None,
        };
        let outcome = prepared.run_with(
            &mut driver,
            &mut prepared.interpreter(budget),
            |driver| {
                let output = driver.inner.output();
                (output.stdout.to_vec(), output.stderr.to_vec())
            },
        );
        (outcome, driver)
    }

    /// Every acquired leaf released once, in reverse acquisition order, and
    /// the record says so.
    fn assert_released(outcome: &RunOutcome, driver: &Counting) {
        assert_eq!(driver.acquired.len(), 2, "both leaves are acquired");
        let reverse = driver.acquired.iter().rev().copied().collect::<Vec<_>>();
        assert_eq!(driver.released, reverse, "released once each, in reverse");
        let statuses = outcome
            .startup
            .bindings
            .iter()
            .map(|binding| (binding.name.to_string(), binding.status.spelling()))
            .collect::<Vec<_>>();
        assert_eq!(
            statuses,
            [
                ("@err".to_owned(), "released"),
                ("@out".to_owned(), "released")
            ]
        );
    }

    fn host_events(outcome: &RunOutcome) -> usize {
        outcome
            .trace
            .events
            .iter()
            .filter(|event| matches!(event, Event::Host(_)))
            .count()
    }

    /// A driver that reports memory exhaustion,
    /// for an allocation the system refused, ends the run as memory
    /// exhausted: the memory limit reached, no event for the call, and every
    /// leaf released.
    #[test]
    fn a_driver_out_of_memory_ends_the_run_as_memory_exhausted() {
        let (outcome, driver) =
            run_with("", None, MemoryBudget::DEFAULT, None, Some(2));
        assert_eq!(outcome.result, CommandResult::OperationalFailure);
        assert_eq!(outcome.limits_reached, ["memory"]);
        assert_eq!(outcome.application_code, None);
        assert_eq!(host_events(&outcome), 1, "only the completed write");
        assert_eq!(
            outcome
                .diagnostics
                .iter()
                .map(|diagnostic| diagnostic.code())
                .collect::<Vec<_>>(),
            [DiagnosticCode::RuntimeMemoryExhausted]
        );
        assert_released(&outcome, &driver);
    }

    /// A release the driver reports as failed
    /// leaves the result and the record as they were, and one line for the
    /// tool's log.
    #[test]
    fn a_failed_release_leaves_the_result_and_one_log_line() {
        let (outcome, driver) = run_failing_release(
            "",
            None,
            MemoryBudget::DEFAULT,
            Some("the handle could not be closed"),
        );
        assert_eq!(outcome.result, CommandResult::Ok);
        assert_eq!(outcome.application_code, Some(0));
        assert_released(&outcome, &driver);
        assert_eq!(outcome.log.len(), 1, "{:?}", outcome.log);
        assert!(
            outcome
                .log
                .iter()
                .all(|line| line.starts_with("releasing @")
                    && line.ends_with(" failed: the handle could not be closed")),
            "{:?}",
            outcome.log
        );
        let (clean, _) = run("", None, MemoryBudget::DEFAULT);
        assert!(clean.log.is_empty());
        assert_eq!(
            clean.document(),
            outcome.document(),
            "the observation is the same"
        );
    }

    /// `V2-RUNTIME-run-trap`: the second host call faults after one
    /// completed write. 06 "Traps": no trap follows from user data, so the
    /// fault is the driver's.
    #[test]
    fn v2_runtime_run_trap() {
        let (outcome, _) = run("", Some(2), MemoryBudget::DEFAULT);
        assert_eq!(outcome.result, CommandResult::Trap);
        assert_eq!(outcome.application_code, None);
        assert_eq!(outcome.program_result, None);
        assert_eq!(outcome.stdout, b"hello\n");
        assert_eq!(host_events(&outcome), 1, "only the completed write");
        let Some(trap) = &outcome.trap else {
            panic!("a trap record");
        };
        assert_eq!(trap.trap, Trap::InvalidHostValue);
        assert_eq!(trap.trap.code(), DiagnosticCode::RuntimeInvalidHostValue);
        // The span record of the trapping `await`, by hand from the source.
        let text = source("");
        let needle = "await StderrText.write(err \"x\")";
        let start = text.find(needle).expect("the await");
        let origin = trap.origin.as_ref().expect("a source origin");
        assert_eq!(origin.source_id(), MAIN);
        assert_eq!(
            format!("{}..{}", origin.span().start(), origin.span().end()),
            format!("{start}..{}", start + needle.len())
        );
        assert!(
            outcome
                .document()
                .contains("trap = {trapCode = @runtime.invalidHostValue origin = {sourceId = \"src/hello/main.vib\""),
            "{}",
            outcome.document()
        );
    }

    #[test]
    fn atk_release_on_trap() {
        let (outcome, driver) = run("", Some(2), MemoryBudget::DEFAULT);
        assert_eq!(outcome.result, CommandResult::Trap);
        assert_released(&outcome, &driver);
    }

    #[test]
    fn atk_release_on_exhaustion() {
        let (outcome, driver) = run(
            "    let _ be loop(0i32) endlet\n",
            None,
            MemoryBudget::new(1 << 20),
        );
        assert_eq!(outcome.result, CommandResult::OperationalFailure);
        assert_eq!(outcome.limits_reached, ["memory"]);
        assert_released(&outcome, &driver);
    }

    /// Isolate the mapping from the interpreter. A checked target cannot
    /// produce a malformed result or a conflicting test fixture itself.
    #[test]
    fn each_present_ending_keeps_its_document() {
        use super::*;
        use vibra_host::trace::{self, FailureCode, StartupFailure, StartupStatus};

        let text = source("");
        let tree =
            Tree::new(&[("project.vibon", PROJECT), (MAIN, &text)]).expect("tree");
        let snapshot = tree.snapshot().expect("snapshot");
        let revision =
            workspace_revision(&snapshot.revision_records()).expect("revision");
        let prepared =
            prepare_target(&snapshot, None, &Expectations::default()).expect("target");
        let empty = || empty_trace(&revision, Some("@hello"));
        let map = |ending: Ending<ToolEnding>| {
            prepared.outcome(
                Launched {
                    ending,
                    record: StartupRecord::not_started(),
                    trace: empty(),
                    log: vec![],
                },
                prepared.detail.take(),
                (vec![], vec![]),
            )
        };
        let execute = |result| {
            let interpreter = prepared.interpreter(MemoryBudget::DEFAULT);
            map(match interpreter.finish(result) {
                Ok(entered) => Ending::Entered(entered),
                Err(other) => Ending::Other(other),
            })
        };
        // The result of the entry, by hand from 06 "Canonical value encoding":
        // the complete observation of a wrapper, at the entry's checked
        // result type, whose identity is the checked program's.
        let set = prepared.program.module_set();
        let Some(function) = set.functions().get(prepared.program.entry()) else {
            panic!("the entry is a function of the set");
        };
        let Type::Proc(signature) = function.signature.type_info() else {
            panic!("the entry is a procedure");
        };
        let Type::Declared(exit_code, _) = &signature.result else {
            panic!("the entry returns a declared type");
        };
        assert_eq!(exit_code.path(), "std.process.ExitCode");
        let exit_type = format!(
            "{{kind = @declared path = @std.process.ExitCode seed = \"{}\" arguments = []}}",
            exit_code.seed()
        );
        let returned = |code: u8| {
            format!(
                "{{format = @value.v2 typeInfo = {exit_type} value = {{kind = @wrapper typeInfo = {exit_type} value = {code}u8}}}}"
            )
        };
        let assert_row = |outcome: RunOutcome,
                          result: &str,
                          code: &str,
                          trap: &str,
                          diagnostics: Vec<Diagnostic>,
                          limits: &[&str]| {
            assert_eq!(outcome.diagnostics, diagnostics);
            assert_eq!(outcome.limits_reached, limits);
            // The document below pins the code; the result is that code's.
            assert_eq!(
                outcome.program_result,
                outcome.application_code.map(returned),
                "{result}"
            );
            assert_eq!(outcome.trace, empty());
            assert_eq!(
                outcome.document(),
                format!(
                    "{{format = {} result = @command.{result}{code} stdout = {{kind = @bytes values = []}} stderr = {{kind = @bytes values = []}} startup = []{trap} auditTrace = {}}}",
                    "@targetRun.v2",
                    trace::encode(&empty())
                )
            );
        };
        let start = ByteSpan::empty_at(0);
        let invalid = " trap = {trapCode = @runtime.invalidCheckedProgram}";
        let host = " trap = {trapCode = @runtime.invalidHostValue}";
        let located = " trap = {trapCode = @runtime.invalidHostValue origin = {sourceId = \"src/hello/main.vib\" start = 2u64 end = 5u64}}";
        let origin = Some(SourceOrigin::new(MAIN, ByteSpan::new(2, 5)));
        let value = |value| {
            Ok(Execution {
                value: ObservedValue::new(Type::U8, value),
                canonical: String::new(),
                instrumentation: Default::default(),
            })
        };
        for (byte, result) in [(0, "ok"), (255, "programFailed")] {
            assert_row(
                execute(value(Value::Wrapper(Box::new(Value::U8(byte))))),
                result,
                &format!(" applicationCode = {byte}u8"),
                "",
                vec![],
                &[],
            );
        }
        let mut driver = WorldDriver::new(&HostWorld::default());
        let mut context =
            vibra_host::broker::Context::new(&mut driver, prepared.header.clone());
        let missing = prepared
            .interpreter(MemoryBudget::DEFAULT)
            .enter(&[], 1, &mut context)
            .expect("argument trap");
        assert_row(
            map(Ending::Entered(missing)),
            "trap",
            "",
            host,
            vec![Diagnostic::new(
                DiagnosticCode::RuntimeInvalidHostValue,
                start,
                "startup bound no grant for the leaf `@err`",
            )],
            &[],
        );
        let at_target = |code, message: String| {
            Diagnostic::new(code, prepared.target_origin.span(), message)
                .with_source_id("project.vibon")
        };
        assert_row(
            map(Ending::Refused(AdmissionRefusal::Unavailable(vec![
                Provider::IoStdout,
            ]))),
            "unavailable",
            "",
            "",
            vec![at_target(
                DiagnosticCode::ToolUnavailable,
                "no driver is available for @host.io.stdout".into(),
            )],
            &[],
        );
        let refusal = AdmissionRefusal::OutsideCeiling(vec![]);
        let message = format!("admission refused the checked target: {refusal:?}");
        assert_row(
            map(Ending::Refused(refusal)),
            "operationalFailure",
            "",
            "",
            vec![at_target(DiagnosticCode::EffectOutsideCeiling, message)],
            &[],
        );
        assert_row(
            execute(value(Value::U8(1))),
            "trap",
            "",
            invalid,
            vec![Diagnostic::new(
                DiagnosticCode::RuntimeInvalidCheckedProgram,
                start,
                "the entry returned a value that is no `ExitCode`",
            )],
            &[],
        );
        for (error, result, trap, limits) in [
            (
                RuntimeError::Trap {
                    trap: Trap::InvalidHostValue,
                    origin: origin.clone(),
                    message: "bad reply".into(),
                },
                "trap",
                located,
                &[][..],
            ),
            (
                RuntimeError::ConflictingFixture {
                    names: vec![],
                    origin,
                },
                "trap",
                located,
                &[],
            ),
            (
                RuntimeError::MemoryExhausted {
                    budget: MemoryBudget::new(77),
                },
                "operationalFailure",
                "",
                &["memory"],
            ),
            (
                RuntimeError::Unavailable {
                    message: "unavailable".into(),
                },
                "unavailable",
                "",
                &[],
            ),
            (
                RuntimeError::ReductionsExhausted { reductions: 7 },
                "operationalFailure",
                "",
                &[],
            ),
            (
                RuntimeError::UnsupportedValue {
                    value_type: Type::U8,
                },
                "operationalFailure",
                "",
                &[],
            ),
        ] {
            let diagnostic = error.diagnostic();
            assert_row(
                execute(Err(error)),
                result,
                "",
                trap,
                vec![diagnostic],
                limits,
            );
        }
        assert_row(
            map(Ending::StartupFault(HostFault::MemoryExhausted)),
            "operationalFailure",
            "",
            "",
            vec![Diagnostic::new(
                DiagnosticCode::RuntimeMemoryExhausted,
                start,
                "startup exhausted the memory of the broker",
            )],
            &["memory"],
        );
        let fault = HostFault::InvalidHostValue("driver".into());
        assert_row(
            map(Ending::StartupFault(fault.clone())),
            "trap",
            "",
            host,
            vec![Diagnostic::new(
                DiagnosticCode::RuntimeInvalidHostValue,
                start,
                format!("a fault ended startup: {fault:?}"),
            )],
            &[],
        );
        assert_row(
            *defect(&revision, "@hello", vec![], "bad entry".into()),
            "trap",
            "",
            invalid,
            vec![Diagnostic::new(
                DiagnosticCode::RuntimeInvalidCheckedProgram,
                start,
                "bad entry",
            )],
            &[],
        );
        // A check or library error keeps the diagnostic supplied by the loader.
        let error = Diagnostic::new(
            DiagnosticCode::ToolUnavailable,
            start,
            "library unavailable",
        );
        assert_row(
            *before_startup(
                &revision,
                Some("@hello"),
                CommandResult::Diagnostics,
                vec![error.clone()],
                None,
            ),
            "diagnostics",
            "",
            "",
            vec![error],
            &[],
        );
        // A leaf stopped startup: the driver refuses the required `@out`
        // after `@err` is acquired. 04 "Startup order": a refused required
        // leaf stops startup with `@grant.requiredUnavailable`, and the
        // entry is not run; 06 "Entry outcome": what was acquired is
        // released. The diagnostic is at the leaf's recipe.
        let mut refusing = Counting {
            inner: WorldDriver::new(&HostWorld::default()),
            acquired: Vec::new(),
            released: Vec::new(),
            calls: 0,
            fault: None,
            fail_release: None,
            exhausted: None,
            refused: Some(Provider::IoStdout),
        };
        let stopped = prepared.run_with(
            &mut refusing,
            &mut prepared.interpreter(MemoryBudget::DEFAULT),
            |driver| {
                let output = driver.inner.output();
                (output.stdout.to_vec(), output.stderr.to_vec())
            },
        );
        let recipe = "{provider = @host.io.stdout resource = {kind = @processStream} after = []}";
        let at = PROJECT.find(recipe).expect("the recipe of `@out`");
        assert_eq!(
            stopped.diagnostics,
            [Diagnostic::new(
                DiagnosticCode::GrantRequiredUnavailable,
                ByteSpan::new(at, at + recipe.len()),
                "the leaf `@out` stopped startup: the issuer refused the resource",
            )
            .with_source_id("project.vibon")]
        );
        assert_eq!(stopped.result, CommandResult::OperationalFailure);
        assert_eq!(
            (
                stopped.application_code,
                &stopped.program_result,
                &stopped.trap
            ),
            (None, &None, &None)
        );
        assert!(stopped.limits_reached.is_empty());
        assert_eq!((refusing.calls, refusing.acquired.len()), (0, 1));
        assert_eq!(refusing.released, refusing.acquired);
        let events = stopped
            .trace
            .events
            .iter()
            .map(|event| match event {
                Event::Startup(event) => (
                    event.binding.to_string(),
                    event.status,
                    event.grant.is_some(),
                    event.failure.clone(),
                ),
                other => panic!("an event that is no startup event: {other:?}"),
            })
            .collect::<Vec<_>>();
        assert_eq!(
            events,
            [
                ("@err".to_owned(), StartupStatus::Acquired, true, None),
                (
                    "@out".to_owned(),
                    StartupStatus::Refused,
                    false,
                    Some(StartupFailure {
                        code: FailureCode::RequiredUnavailable,
                        message: "the issuer refused the resource".to_owned(),
                    })
                ),
            ]
        );
        assert_eq!(stopped.startup.events, stopped.trace.events);
        assert_eq!(
            stopped.document(),
            format!(
                "{{format = {} result = @command.operationalFailure stdout = {{kind = @bytes values = []}} stderr = {{kind = @bytes values = []}} startup = [{{binding = @err status = @released}} {{binding = @out status = @refused failure = @grant.requiredUnavailable}}] auditTrace = {}}}",
                "@targetRun.v2",
                trace::encode(&stopped.trace)
            )
        );
    }

    /// The diagnostic `vibra run` reports for a shared ending is the one of
    /// the seam, at the target's origin.
    #[test]
    fn the_diagnostic_of_a_shared_ending_is_the_seams() {
        use super::*;

        let text = source("");
        let tree =
            Tree::new(&[("project.vibon", PROJECT), (MAIN, &text)]).expect("tree");
        let snapshot = tree.snapshot().expect("snapshot");
        let revision =
            workspace_revision(&snapshot.revision_records()).expect("revision");
        let prepared =
            prepare_target(&snapshot, None, &Expectations::default()).expect("target");
        let endings: Vec<Ending<Infallible>> = vec![
            Ending::Refused(AdmissionRefusal::Unavailable(vec![Provider::IoStdout])),
            Ending::Refused(AdmissionRefusal::OutsideCeiling(vec![])),
            Ending::StartupFault(HostFault::MemoryExhausted),
            Ending::StartupFault(HostFault::InvalidHostValue("driver".into())),
            Ending::StartupFailed,
            Ending::Entered(Entered::Returned(3)),
            Ending::Entered(Entered::Trap {
                trap: Trap::InvalidHostValue,
                origin: Some(SourceOrigin::new(MAIN, ByteSpan::new(2, 5))),
                message: "bad reply".into(),
            }),
            Ending::Entered(Entered::MemoryExhausted),
        ];
        for ending in endings {
            let record = StartupRecord::not_started();
            let expected =
                launch::diagnostic(&ending, &record, &prepared.target_origin);
            let lifted: Ending<ToolEnding> = match ending {
                Ending::Refused(refusal) => Ending::Refused(refusal),
                Ending::StartupFault(fault) => Ending::StartupFault(fault),
                Ending::StartupFailed => Ending::StartupFailed,
                Ending::Entered(entered) => Ending::Entered(entered),
                Ending::Other(never) => match never {},
            };
            let outcome = prepared.outcome(
                Launched {
                    ending: lifted,
                    record,
                    trace: empty_trace(&revision, Some("@hello")),
                    log: vec![],
                },
                None,
                (vec![], vec![]),
            );
            assert_eq!(
                outcome.diagnostics,
                expected.into_iter().collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn a_finished_run_releases_too() {
        let (outcome, driver) = run("", None, MemoryBudget::DEFAULT);
        assert_eq!(outcome.result, CommandResult::Ok);
        assert_eq!(outcome.stderr, b"x");
        assert_released(&outcome, &driver);
    }
}
