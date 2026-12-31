//! Differential execution harness over the conformance corpus.
//!
//! `docs/spec/07-diagnostics-and-conformance.md`, "Differential execution":
//! executable cases are compared across [`Executor::ALL`] using the runner's
//! single observation comparison ([`crate::runner::same_observation`]). A
//! mismatch names the executor, the quota, and the path of the first field
//! that differs. Expected results are never produced from executor output.
//!
//! The stepper's arm prepares the case's target as `vibra run` does, lowers
//! it, verifies the result, and steps it through the one launch sequence
//! ([`run_stepper`]). A program the lowering refuses is unavailable, whole and
//! by the name of the refused form. A program that lowers is compared, whatever
//! its inventory cell says.
//!
//! For an `interpret` case the stepper runs the expression root instead
//! ([`crate::root`]): the checked program the interpreter runs, lowered and
//! verified, whose result it renders as `@value.v2` at the checked type. A
//! root of a type it does not render yet is unavailable, by that name.
//!
//! The native arm builds the same target against the `harness` archive, once
//! per case ([`Executables`]), and runs the executable once per quota
//! ([`run_native`]) with the case's world on its standard input. What it
//! compares is the one document the process writes; the status of the process
//! must be the one of that document's ending, and its yields those of the quota
//! it was asked for. Each process runs under the deadline of its
//! [`Executables`], through [`crate::process::run`]: one that does not end in
//! time is killed and reaped and fails its comparison, whatever it wrote, and
//! the next process starts afresh.
//!
//! For an `interpret` case the native arm builds the root the stepper runs,
//! with no prepared target ([`vibra_build::build_root`]), and runs it with the
//! quota and the budget of the case as its arguments and with no input
//! ([`run_native_root`]). What it reads is the one frame the process writes,
//! under the closed schema of [`vibra_host::root_data`]: the status of the
//! process must be the one of the frame's ending, and its yields those of the
//! quota. The frame is read as the stepper's own is, by one conversion at the
//! checked type, so a value has one reading whichever executor made it. The
//! standard error of such a process is kept for a person and never parsed.

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use vibra_build::{
    ArchiveProfile, BuildError, BuildOptions, LinkTools, archive, build_root,
    build_target, native_target,
};
use vibra_diagnostics::{Diagnostic, DiagnosticCode};
use vibra_exec::{HOST_ROWS, verified};
use vibra_host::driver::Driver;
use vibra_host::exit::{RuntimeEnding, StatusTarget};
use vibra_host::launch::{
    CommandResult, DecodedTargetRun, Dispatch, Watched, decode_target_run,
};
use vibra_host::root_data::{Frame, RootCounters, RootKind, decode_frame};
use vibra_host::world::WorldDriver;
use vibra_interp::MemoryBudget;
use vibra_ir::CheckedProgram;
use vibra_ir::authority::{Entered, Entry, GrantToken, HostContext};
use vibra_lower::{LowerError, Refusal, lower_with_leaves};
use vibra_nexus::entry::Run;
use vibra_nexus::{Context, Stats, UNBOUNDED};
use vibra_nexus_eval::Evaluator;
use vibra_syntax::{DataNode, DataValue};
use vibra_workspace::run::{PreparedTarget, RunOutcome, prepare_target};
use vibra_workspace::{Executed, Suite, run_tests_with};

use crate::corpus::{Case, Corpus};
use crate::interpret::{INTERPRET_BUDGET, InterpretHandler, case_entry};
use crate::manifest::{ExpectedDiagnostic, Verdict};
use crate::observation;
use crate::parity::{Cell, Column, CompletenessGap, ExecutableIndex, Inventory, Row};
use crate::process::{self, Ended, Limits, RunError, SHOWN_TAIL};
use crate::profile::{
    CaseObservation, ConformanceOperation, ConformanceProfile, HandlerError,
    ProfileHandler,
};
use crate::root::{
    Rendering, RootError, frame_observation, lowered_root, run_stepper_root,
};
use crate::runner::{
    CaseReport, CaseStatus, RunReport, same_document, same_observation,
};
use crate::test_root::{self, run_stepper_tests_in};
use crate::workspace_run::{WorkspaceRunHandler, verdict};
use crate::workspace_test::{WorkspaceTestHandler, test_run_observation};

/// One executor of the differential harness.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Executor {
    /// The reference interpreter over the checked IR.
    Interpreter,
    /// The execution-IR stepper over a verified program.
    Stepper,
    /// A linked native executable.
    Native,
}

impl Executor {
    /// Every executor, in comparison order.
    pub const ALL: &'static [Self] = &[Self::Interpreter, Self::Stepper, Self::Native];

    /// The two required execution profiles. The stepper localizes defects
    /// independently and cannot provide evidence for either profile.
    #[must_use]
    pub const fn profile(self) -> Option<ConformanceProfile> {
        match self {
            Self::Interpreter => Some(ConformanceProfile::InterpreterV2),
            Self::Native => Some(ConformanceProfile::NativeV1),
            Self::Stepper => None,
        }
    }

    /// The quotas this executor is run at: one entry for the interpreter,
    /// which has no scheduler, and [`Quota::ALL`] for the other two.
    #[must_use]
    pub const fn quotas(self) -> &'static [Quota] {
        match self {
            Self::Interpreter => &[Quota::Unbounded],
            Self::Stepper | Self::Native => Quota::ALL,
        }
    }

    /// The spelling used in runner reports and mismatch diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Interpreter => "interpreter",
            Self::Stepper => "stepper",
            Self::Native => "native",
        }
    }
}

impl fmt::Display for Executor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// The scheduler quota under which an executor runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Quota {
    /// No per-step scheduling interruption.
    Unbounded,
    /// One checkpoint step per scheduler turn.
    One,
}

impl Quota {
    /// Every quota, in comparison order.
    pub const ALL: &'static [Self] = &[Self::Unbounded, Self::One];

    /// The spelling used in mismatch diagnostics, which is also the argument
    /// that gives a harness executable its quota.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unbounded => "unbounded",
            Self::One => "one",
        }
    }

    /// The checkpoint transfers of one call of the dispatcher.
    const fn checkpoints(self) -> u64 {
        match self {
            Self::Unbounded => UNBOUNDED,
            Self::One => 1,
        }
    }
}

impl fmt::Display for Quota {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// What an executor observed when running one executable case: its verdict,
/// optional host event, diagnostics, and optional observation document
/// (`targetRun`, `result`, or `testRun`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    /// The observed verdict.
    pub verdict: Verdict,
    /// A host event that ended the run, when one occurred.
    pub host_event: Option<DiagnosticCode>,
    /// Every diagnostic emitted during the run. `None` for an executable,
    /// which reports its ending as text for a person: what that ending is, with
    /// the code of a failure and the origin of a trap, is in its document.
    pub diagnostics: Option<Vec<Diagnostic>>,
    /// The observation document (`targetRun`, `result`, or `testRun`), when
    /// the run produced one.
    pub document: Option<String>,
    /// Every host dispatch of the entry, in order, refused ones included and
    /// the reads of startup not. `None` for an executor that records none, and
    /// for a table of tests, whose reports are held to their dispatches each.
    /// What an executor measures of itself is no part of the comparison with an
    /// expectation.
    pub dispatches: Option<Vec<Dispatch>>,
    /// What the scheduler did. `None` for an executor without one, and for a
    /// run whose entry was not entered.
    pub turns: Option<Turns>,
    /// How the process of an executable ended. `None` for an executor that runs
    /// in this process.
    pub process: Option<Process>,
}

/// How a process ended, beside the document it wrote. Neither part is compared
/// with an expectation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Process {
    /// Its exit status, which is the one of its document's ending.
    pub status: i32,
    /// How often its entry yielded to the scheduler, which is in keeping with
    /// the quota of the run. `None` when the entry did not run.
    pub yields: Option<u64>,
    /// Its standard error: the diagnostic of the ending, if it has one, and the
    /// line of the counters and the dispatches.
    pub stderr: String,
}

/// What the scheduler did in a run: how often it took its turn back, and
/// whether there was a checkpoint to take it at. It holds a run to the quota it
/// was asked for, and is no part of an expectation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Turns {
    /// How often the run yielded.
    pub yields: u64,
    /// Whether it is known to have passed a checkpoint: it held a second frame,
    /// made a tail transfer, or dispatched a host operation, each of which is
    /// one. A run that did none may have passed a checkpoint all the same.
    pub checkpoint: bool,
}

impl Turns {
    /// The turns of a run that yielded `yields` times, held at most
    /// `peak_frames` frames, and made `tail_transfers` tail transfers and
    /// `dispatches` host dispatches.
    pub(crate) const fn of(
        yields: u64,
        peak_frames: u64,
        tail_transfers: u64,
        dispatches: usize,
    ) -> Self {
        Self {
            yields,
            checkpoint: peak_frames > 1 || tail_transfers > 0 || dispatches > 0,
        }
    }

    /// The turns of the root whose context counted `counters` and that made
    /// `dispatches` host dispatches.
    pub(crate) const fn of_root(counters: &RootCounters, dispatches: usize) -> Self {
        let RootCounters {
            yields,
            peak_frames,
            tail_transfers,
            ..
        } = *counters;
        Self::of(yields, peak_frames, tail_transfers, dispatches)
    }

    /// Whether they are those of a run of `checkpoints` checkpoints for one
    /// call of the dispatcher: an unbounded run never yields, and a run at one
    /// yields at each checkpoint it passes.
    pub(crate) const fn held_at(self, checkpoints: u64) -> bool {
        match checkpoints {
            UNBOUNDED => self.yields == 0,
            1 => self.yields > 0 || !self.checkpoint,
            _ => true,
        }
    }

    /// `held_at` the checkpoints of `quota`.
    #[must_use]
    pub const fn held_to(self, quota: Quota) -> bool {
        self.held_at(quota.checkpoints())
    }
}

impl Observation {
    fn from_case_observation(
        observation: CaseObservation,
        document: Option<String>,
    ) -> Self {
        Self {
            verdict: observation.verdict,
            host_event: observation.host_event,
            diagnostics: Some(observation.diagnostics),
            document,
            dispatches: None,
            turns: None,
            process: None,
        }
    }

    /// What a run of a target observed, read as the `workspaceRun` handler
    /// reads the interpreter's.
    fn from_outcome(
        outcome: RunOutcome,
        dispatches: Vec<Dispatch>,
        turns: Option<Turns>,
    ) -> Self {
        let exhausted = outcome.limits_reached.iter().any(|limit| limit == "memory");
        Self {
            verdict: verdict(outcome.result),
            host_event: exhausted.then_some(DiagnosticCode::RuntimeMemoryExhausted),
            document: Some(outcome.document()),
            diagnostics: Some(outcome.diagnostics),
            dispatches: Some(dispatches),
            turns,
            process: None,
        }
    }
}

/// What an executor answered for one case at one quota.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Observed {
    /// The executor ran the case and produced an observation.
    Observation(Box<Observation>),
    /// The executor refused the program (for example, an operation or form it
    /// does not support).
    Unavailable(String),
    /// The executor does not exist in this build or on this platform.
    Missing(String),
}

impl Observed {
    /// The observation document when the executor ran and produced one.
    #[must_use]
    pub fn document(&self) -> Option<&str> {
        match self {
            Self::Observation(observation) => observation.document.as_deref(),
            Self::Unavailable(_) | Self::Missing(_) => None,
        }
    }
}

/// The first field where an observed document differs from its expectation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    /// The path to the first differing field or element (for example,
    /// `auditTrace.events[0].op`).
    pub path: String,
    /// The expected value at `path`, or `None` when the observed document has
    /// an extra field or element.
    pub expected: Option<String>,
    /// The observed value at `path`, or `None` when the observed document is
    /// missing the field or element.
    pub observed: Option<String>,
}

impl fmt::Display for Difference {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let expected = self.expected.as_deref().unwrap_or("<missing>");
        let observed = self.observed.as_deref().unwrap_or("<missing>");
        write!(
            formatter,
            "{}: expected {expected}, observed {observed}",
            self.path
        )
    }
}

/// A mismatch reported by differential comparison, naming the executor, the
/// quota, and the first differing field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mismatch {
    /// The executor whose observation differed.
    pub executor: Executor,
    /// The quota at which the executor ran.
    pub quota: Quota,
    /// The first differing field and both values.
    pub difference: Difference,
}

impl fmt::Display for Mismatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "executor `{}` (quota `{}`): first difference at {}",
            self.executor, self.quota, self.difference
        )
    }
}

/// The counts of one available executor over the executable cases. Each case
/// is in exactly one of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExecutorCounts {
    /// Executable cases that matched their expectation.
    pub matched: usize,
    /// Executable cases marked pending that the executor did not refuse and
    /// that did not fail: a case that matches while its cell is not updated,
    /// or one with no cell for this platform.
    pub pending: usize,
    /// Executable cases that the executor refused.
    pub unavailable: usize,
    /// Runs that returned an unexpected unknown verdict.
    pub unknown: usize,
    /// Other mismatches, observation errors and non-executable rows.
    pub failed: usize,
}

/// Whether an executor ran or is missing in this environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecutorStatus {
    /// The executor is available and produced these counts.
    Available(ExecutorCounts),
    /// The executor is not available here.
    Missing {
        /// Why the executor is missing.
        reason: String,
    },
}

/// One failed differential match or observation error for a case on an
/// executor, naming the case, executor, quota, and either the first differing
/// field or the error that prevented comparison.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutorFailure {
    /// The case identity.
    pub case_id: String,
    /// The executor that failed.
    pub executor: Executor,
    /// The quota at which the executor ran.
    pub quota: Quota,
    /// The first differing field when both observations decoded, or `None` for
    /// an observation, schema, or availability error.
    pub difference: Option<Difference>,
    /// Human-readable description of the mismatch or error.
    pub reason: String,
}

impl ExecutorFailure {
    /// The failure of the case `case_id` that `mismatch` names.
    #[must_use]
    pub fn from_mismatch(case_id: String, mismatch: Mismatch) -> Self {
        let reason = format!("first difference at {}", mismatch.difference);
        Self {
            case_id,
            executor: mismatch.executor,
            quota: mismatch.quota,
            difference: Some(mismatch.difference),
            reason,
        }
    }

    /// The failure of the case `case_id` whose run at `quota` could not be
    /// compared, for `reason`.
    #[must_use]
    pub fn from_error(
        case_id: String,
        executor: Executor,
        quota: Quota,
        reason: String,
    ) -> Self {
        Self {
            case_id,
            executor,
            quota,
            difference: None,
            reason,
        }
    }
}

impl fmt::Display for ExecutorFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}: executor `{}` (quota `{}`): {}",
            self.case_id, self.executor, self.quota, self.reason
        )
    }
}

/// One executor's line in the conformance runner's summary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutorReport {
    /// The executor.
    pub executor: Executor,
    /// Its counts, or why it is missing.
    pub status: ExecutorStatus,
    /// Every failed match or observation error for this executor, in case
    /// order.
    pub failures: Vec<ExecutorFailure>,
    /// How many of the matched cases yielded at a quota of one, or `None` when
    /// the quotas were not compared: only [`executor_reports`] does.
    pub yielded: Option<usize>,
}

impl ExecutorReport {
    /// Whether this executor reported any failed match.
    #[must_use]
    pub fn has_failures(&self) -> bool {
        !self.failures.is_empty()
            || matches!(
                self.status,
                ExecutorStatus::Available(counts) if counts.failed > 0 || counts.unknown > 0
            )
    }
}

impl fmt::Display for ExecutorReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.status {
            ExecutorStatus::Available(counts) => write!(
                formatter,
                "{}: {} matched, {} pending, {} unavailable, {} failed, {} unknown",
                self.executor,
                counts.matched,
                counts.pending,
                counts.unavailable,
                counts.failed,
                counts.unknown
            ),
            ExecutorStatus::Missing { reason } => {
                write!(formatter, "{}: missing ({reason})", self.executor)
            }
        }
    }
}

/// Why an executor is missing on this platform, if it is.
fn missing_reason(executor: Executor) -> Option<&'static str> {
    match executor {
        Executor::Interpreter | Executor::Stepper => None,
        Executor::Native => native_target().err(),
    }
}

/// The target a host of `system` and `architecture` must run native code of, as
/// [`std::env::consts`] spells the two, or `None` for a host that is none of the
/// three supported ones.
///
/// It is stated here and is not asked of the build, which is what would be
/// wrong if such a host answered that it has no target.
#[must_use]
pub fn required_target(system: &str, architecture: &str) -> Option<&'static str> {
    match (system, architecture) {
        ("windows", "x86_64") => Some("x86_64-pc-windows-msvc"),
        ("linux", "x86_64") => Some("x86_64-unknown-linux-gnu"),
        ("macos", "aarch64") => Some("aarch64-apple-darwin"),
        _ => None,
    }
}

/// The line of what did not run for `reason` on a host that `required` says
/// must run native code: the failure, which names the target. On another host
/// native code may be missing, and there is none.
#[must_use]
pub fn missing_target(required: Option<&str>, reason: &str) -> Option<String> {
    required.map(|triple| {
        format!("target `{triple}`: native code did not run on its own host: {reason}")
    })
}

/// Whether the host whose target is `host` can qualify the target `triple`.
///
/// # Errors
///
/// What names the target, when it is no supported one or the host links for
/// another or for none.
pub fn hosted_target(
    triple: &str,
    host: Result<&str, &'static str>,
) -> Result<Column, String> {
    let column = Column::of_target(triple)
        .ok_or_else(|| format!("target `{triple}`: not a supported target"))?;
    match host {
        Ok(host) if host == triple => Ok(column),
        Ok(host) => Err(format!("target `{triple}`: this host links for `{host}`")),
        Err(reason) => Err(format!("target `{triple}`: {reason}")),
    }
}

/// Why the run of the corpus that `reports` say does not qualify the target
/// `triple`, whose column is `column`, each reason by the target and, where it
/// is one case's, by the case. None qualifies it: every executor ran and
/// matched every row of `inventory`, no cell of the stepper or of the target is
/// pending, and the two quotas of each case were compared.
#[must_use]
pub fn unqualified(
    triple: &str,
    column: Column,
    inventory: &Inventory,
    reports: &[ExecutorReport],
) -> Vec<String> {
    let mut faults = Vec::new();
    if inventory.is_empty() {
        faults.push("the parity inventory has no row".to_owned());
    }
    for held in [Column::Stepper, column] {
        for row in inventory.rows() {
            let cell = row.cell(held);
            if !cell.is_matched() {
                faults.push(format!("{}: the cell `{held}` is `{cell}`", row.case));
            }
        }
    }
    for &executor in Executor::ALL {
        let Some(report) = reports.iter().find(|report| report.executor == executor)
        else {
            faults.push(format!("executor `{executor}` has no report"));
            continue;
        };
        faults.extend(report.failures.iter().map(ToString::to_string));
        match &report.status {
            ExecutorStatus::Missing { reason } => {
                faults.push(format!("executor `{executor}` is missing: {reason}"));
                continue;
            }
            ExecutorStatus::Available(counts) if counts.matched != inventory.len() => {
                faults.push(format!(
                    "executor `{executor}` matched {} of {} rows",
                    counts.matched,
                    inventory.len()
                ));
            }
            ExecutorStatus::Available(counts)
                if counts.unknown != 0
                    || counts.unavailable != 0
                    || counts.failed != 0
                    || counts.pending != 0 =>
            {
                faults.push(format!(
                    "executor `{executor}` has nonmatching results: {report}"
                ));
            }
            ExecutorStatus::Available(_) => {}
        }
        if executor != Executor::Interpreter && report.yielded.unwrap_or(0) == 0 {
            faults.push(format!("executor `{executor}` yielded in no case"));
        }
    }
    faults
        .into_iter()
        .map(|fault| format!("target `{triple}`: {fault}"))
        .collect()
}

/// Runs `case` on `executor` at `quota` and returns its observation (verdict,
/// host event, diagnostics, and optional document), unavailability reason, or
/// missing-executor reason.
///
/// The interpreter runs the case under its world once and ignores `quota`,
/// because it has no scheduler. The stepper and native code run a
/// `workspaceRun` case and the root of an `interpret` case, and each answers
/// [`Observed::Unavailable`] for the other operations. Each call reads the
/// world from the case's files again, so no two runs share one. Native code alone uses `executables`, which holds what it
/// built of the case at an earlier call. This function never modifies any file
/// under the corpus root. It reads and stores the observation cache when the
/// cache is enabled, unless `executables` are [`Executables::without_cache`].
///
/// # Errors
///
/// Returns [`HandlerError`] when loading the case's inputs or running its
/// interpreter handler fails unexpectedly, when the check ends the run before
/// the stepper or native code has a part in it, when a program the lowering
/// accepted cannot be stepped or built, a missing linker or archive included,
/// and when [`run_native`] does.
pub fn observe(
    case: &Case,
    executor: Executor,
    quota: Quota,
    executables: &Executables,
) -> Result<Observed, HandlerError> {
    if !executables.cached {
        return observe_uncached(case, executor, quota, executables);
    }
    crate::cache::observe_cached(case, executor.as_str(), quota, || {
        observe_uncached(case, executor, quota, executables)
    })
}

/// [`observe`] without the cache: the observation itself.
fn observe_uncached(
    case: &Case,
    executor: Executor,
    quota: Quota,
    executables: &Executables,
) -> Result<Observed, HandlerError> {
    if let Some(reason) = missing_reason(executor) {
        return Ok(Observed::Missing(reason.to_owned()));
    }
    match executor {
        Executor::Interpreter => {}
        Executor::Stepper => return observe_stepper(case, quota),
        Executor::Native => {
            let _slot = NativeSlot::take();
            return observe_native(case, quota, executables);
        }
    }
    match case.manifest().operation {
        ConformanceOperation::WorkspaceRun => {
            let mut observation = WorkspaceRunHandler.run(case)?;
            let document = observation.target_run.take();
            Ok(Observed::Observation(Box::new(
                Observation::from_case_observation(observation, document),
            )))
        }
        ConformanceOperation::Interpret => {
            let mut observation = InterpretHandler.run(case)?;
            let document = observation.result.take();
            Ok(Observed::Observation(Box::new(
                Observation::from_case_observation(observation, document),
            )))
        }
        ConformanceOperation::WorkspaceTest => {
            let mut observation = WorkspaceTestHandler.run(case)?;
            let document = observation.test_run.take();
            Ok(Observed::Observation(Box::new(
                Observation::from_case_observation(observation, document),
            )))
        }
        operation => Ok(Observed::Unavailable(format!(
            "operation `{operation}` is not executable"
        ))),
    }
}

/// The target of `case` checked and prepared as `vibra run` does.
///
/// # Errors
///
/// Returns [`HandlerError`] when the case's inputs do not load, and when the
/// check ended the run: no executor has a part in such a run, so it is an
/// observation of none.
fn prepare(case: &Case) -> Result<PreparedTarget, HandlerError> {
    let ended = check_ended;
    let snapshot = case
        .snapshot()?
        .map_err(|diagnostics| ended(&diagnostics))?;
    let expectations = vibra_workspace::Expectations::default();
    prepare_target(&snapshot, None, &expectations)
        .map_err(|outcome| ended(&outcome.diagnostics))
}

/// What is wrong with a case whose check, with `diagnostics`, ended the run.
fn check_ended(diagnostics: &[Diagnostic]) -> HandlerError {
    let codes: Vec<&str> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code().as_atom())
        .collect();
    HandlerError::new(format!(
        "the check ended the run before any executor had a part: {}",
        codes.join(", ")
    ))
}

/// The answer of the stepper and of native code for an operation they do not
/// run, if `case` has one. Each asks it after the `interpret` case, whose root
/// it does run.
fn unavailable_operation(case: &Case, executor: &str) -> Option<Observed> {
    let operation = case.manifest().operation;
    (operation != ConformanceOperation::WorkspaceRun).then(|| {
        Observed::Unavailable(format!(
            "the {executor} does not run operation `{operation}`"
        ))
    })
}

/// The stepper's arm of [`observe`].
fn observe_stepper(case: &Case, quota: Quota) -> Result<Observed, HandlerError> {
    match case.manifest().operation {
        ConformanceOperation::Interpret => return observe_stepper_root(case, quota),
        ConformanceOperation::WorkspaceTest => {
            let world = case.host_world()?;
            return observe_tests(case, |suite| {
                run_stepper_tests_in(
                    suite,
                    quota.checkpoints(),
                    MemoryBudget::DEFAULT,
                    world,
                )
                .map(|(executed, turns)| (executed, turns, None))
            });
        }
        _ => {}
    }
    if let Some(unavailable) = unavailable_operation(case, "stepper") {
        return Ok(unavailable);
    }
    let target = prepare(case)?;
    let ran = run_stepper_counted(
        &target,
        &mut WorldDriver::new(&case.host_world()?),
        quota,
        MemoryBudget::DEFAULT,
        |driver| {
            let output = driver.output();
            (output.stdout.to_vec(), output.stderr.to_vec())
        },
    );
    match ran {
        Ok((outcome, dispatches, turns)) => Ok(Observed::Observation(Box::new(
            Observation::from_outcome(outcome, dispatches, turns),
        ))),
        Err(StepperError::Refused(refusal)) => {
            Ok(Observed::Unavailable(refusal.to_string()))
        }
        Err(StepperError::BuildLimit(reason) | StepperError::Defect(reason)) => {
            Err(HandlerError::new(reason))
        }
    }
}

/// The stepper's answer for an `interpret` case: the source is checked as the
/// `interpret` handler checks it, and the program that handler runs is the
/// root. A lowering that refuses it and a result type that is not rendered are
/// unavailable, each by its name.
///
/// # Errors
///
/// Returns [`HandlerError`] when the case's source does not load, when the
/// check ended the run, and for every answer of the root that is neither an
/// observation nor unavailable: a trap, a result that does not fit its checked
/// type, a defect of the toolchain.
fn observe_stepper_root(case: &Case, quota: Quota) -> Result<Observed, HandlerError> {
    let (diagnostics, program) = expression_root(case)?;
    let ran =
        run_stepper_root(&program, quota.checkpoints(), INTERPRET_BUDGET, diagnostics);
    match ran {
        Ok(observation) => Ok(Observed::Observation(Box::new(observation))),
        Err(error) if error.is_unavailable() => {
            Ok(Observed::Unavailable(error.to_string()))
        }
        Err(error) => Err(HandlerError::new(error.to_string())),
    }
}

/// The answer of an executor other than the interpreter for a `workspaceTest`
/// case: the runner discovers, selects and checks the tests as for the
/// interpreter and writes the `@testRun.v2` document, and `execute` runs the
/// checked tests, answering how each ended, the turns of them all, and the
/// process that ran them, if one did. A case the executor refuses whole is unavailable, by its reason.
///
/// # Errors
///
/// Returns [`HandlerError`] when the case's tree does not load, when the
/// selection is invalid, and for every answer of `execute` that is neither
/// an observation nor unavailable.
fn observe_tests(
    case: &Case,
    execute: impl FnOnce(
        &Suite<'_>,
    ) -> Result<
        (Vec<Executed>, Option<Turns>, Option<Process>),
        RootError,
    >,
) -> Result<Observed, HandlerError> {
    let snapshot = match case.snapshot()? {
        Ok(snapshot) => snapshot,
        Err(diagnostics) => {
            return Ok(Observed::Observation(Box::new(
                Observation::from_case_observation(
                    CaseObservation::refuted(diagnostics),
                    None,
                ),
            )));
        }
    };
    let mut process = None;
    let mut turns = None;
    let ran = run_tests_with(
        &snapshot,
        None,
        &vibra_workspace::Expectations::default(),
        |suite| {
            execute(suite).map(|(executed, taken, ran)| {
                turns = taken;
                process = ran;
                executed
            })
        },
    )?;
    match ran {
        Ok(run) => {
            let mut observation = test_run_observation(&run);
            let document = observation.test_run.take();
            let mut observation =
                Observation::from_case_observation(observation, document);
            observation.turns = turns;
            observation.process = process;
            Ok(Observed::Observation(Box::new(observation)))
        }
        Err(error) if error.is_unavailable() => {
            Ok(Observed::Unavailable(error.to_string()))
        }
        Err(error) => Err(HandlerError::new(error.to_string())),
    }
}

/// The native answer for a `workspaceTest` case: the tests the stepper runs,
/// as one test table built against the `harness` archive once and run once
/// per quota, each test under the memory budget of one item in a fresh
/// copy of the case world. What is unavailable is decided before anything is built, as the
/// stepper decides it and in its order.
fn observe_native_tests(
    case: &Case,
    quota: Quota,
    executables: &Executables,
) -> Result<Observed, HandlerError> {
    observe_tests(case, |suite| {
        let Some(plan) = test_root::plan(suite)? else {
            return Ok((Vec::new(), None, None));
        };
        let failed = |error: HandlerError| RootError::Defect(error.to_string());
        let executable = executables
            .root_of(case, plan.program(), RootKind::Test)
            .map_err(failed)?;
        executables.ran();
        let mut input = format!(
            "@testInput.v1\n{}\n{}\n{}\n",
            suite.header.revision,
            suite.header.library.package,
            suite.header.library.version
        )
        .into_bytes();
        match case.manifest().inputs.host_world.as_deref() {
            Some(path) => {
                input.extend(case.read_bytes(path).map_err(|e| failed(e.into()))?)
            }
            None => input.extend(DEFAULT_WORLD),
        }
        let (frame, process) = native_frame_in(
            &input,
            &executable,
            quota,
            MemoryBudget::DEFAULT,
            executables.deadline,
        )
        .map_err(failed)?;
        let executed = test_root::executed(&frame, &plan, suite, quota.checkpoints())
            .map_err(|error| {
            RootError::Defect(format!(
                "{error}; the process ended with the status {}, and its standard \
                     error is: {}",
                process.status, process.stderr
            ))
        })?;
        let turns = test_root::turns(&frame);
        Ok((
            executed,
            Some(turns),
            Some(Process {
                yields: Some(turns.yields),
                ..process
            }),
        ))
    })
}

/// The expression root of an `interpret` case: the diagnostics of the check of
/// its source, as the `interpret` handler checks it, and the program that
/// handler runs.
///
/// # Errors
///
/// Returns [`HandlerError`] when the case's source does not load, and when the
/// check ended the run.
fn expression_root(
    case: &Case,
) -> Result<(Vec<Diagnostic>, CheckedProgram), HandlerError> {
    let source_id =
        case.manifest().inputs.source.as_deref().ok_or_else(|| {
            HandlerError::new("an interpret case declares one source")
        })?;
    let source = case.read_file(source_id)?;
    let (check, program) =
        vibra_types::interpret_program(source_id, &source, case_entry(case)?)
            .map_err(|error| HandlerError::new(error.to_string()))?;
    let program = program.ok_or_else(|| check_ended(check.diagnostics()))?;
    Ok((check.diagnostics().to_vec(), program))
}

/// Why the stepper did not run a target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepperError {
    /// A representation limit prevented lowering the checked program.
    BuildLimit(String),
    /// The lowering refused the program; the refusal names the form.
    Refused(Refusal),
    /// The lowering accepted the program and what it produced cannot be
    /// stepped: a defect of the toolchain, which the text describes.
    Defect(String),
}

impl fmt::Display for StepperError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(refusal) => refusal.fmt(formatter),
            Self::BuildLimit(reason) | Self::Defect(reason) => {
                formatter.write_str(reason)
            }
        }
    }
}

impl std::error::Error for StepperError {}

/// Lowers and verifies `target`, and runs it on the stepper at `quota` through
/// the one launch sequence, on a driver the caller gives and under `budget`.
/// Answers the outcome and every host dispatch of the entry, in order.
/// `output` reads the program's two streams of the driver once every grant is
/// released, as for [`PreparedTarget::run_with`].
///
/// # Errors
///
/// [`StepperError`] when nothing ran: the driver was not called.
pub fn run_stepper<D: Driver>(
    target: &PreparedTarget,
    driver: &mut D,
    quota: Quota,
    budget: MemoryBudget,
    output: impl FnOnce(&D) -> (Vec<u8>, Vec<u8>),
) -> Result<(RunOutcome, Vec<Dispatch>), StepperError> {
    run_stepper_counted(target, driver, quota, budget, output)
        .map(|(outcome, dispatches, _)| (outcome, dispatches))
}

/// The run of an entry on the stepper that keeps what its context counted, as
/// the harness archive's does.
struct Counting<'p> {
    run: Run<'p>,
    stats: Option<Stats>,
}

impl Entry for Counting<'_> {
    type Other = Infallible;

    fn enter(
        &mut self,
        bindings: &[(String, Option<GrantToken>)],
        first_invocation: u64,
        host: &mut dyn HostContext,
    ) -> Result<Entered, Self::Other> {
        let globals = usize::try_from(self.run.globals).unwrap_or(usize::MAX);
        let mut ctx = Context::new(self.run.limit, globals, host);
        let entered = self.run.enter_in_at(&mut ctx, bindings, first_invocation);
        self.stats = Some(ctx.stats());
        Ok(entered)
    }
}

/// [`run_stepper`], with the turns of the entry, if it was entered.
fn run_stepper_counted<D: Driver>(
    target: &PreparedTarget,
    driver: &mut D,
    quota: Quota,
    budget: MemoryBudget,
    output: impl FnOnce(&D) -> (Vec<u8>, Vec<u8>),
) -> Result<(RunOutcome, Vec<Dispatch>, Option<Turns>), StepperError> {
    let leaves: Vec<&str> = target
        .shape
        .leaves
        .iter()
        .map(|leaf| leaf.name.as_str())
        .collect();
    let program =
        lower_with_leaves(&target.program, &leaves).map_err(|error| match error {
            LowerError::Refused(refusal, _) => StepperError::Refused(refusal),
            LowerError::FrameTooLarge | LowerError::IndexTooLarge => {
                StepperError::BuildLimit(error.to_string())
            }
            LowerError::LeafCount { .. }
            | LowerError::LeafName { .. }
            | LowerError::Malformed(_) => {
                StepperError::Defect(format!("the lowering failed: {error}"))
            }
        })?;
    let program = verified(&program).map_err(|error| {
        StepperError::Defect(format!("the lowered program does not verify: {error:?}"))
    })?;
    let code = Evaluator::from_verified(program).map_err(|error| {
        StepperError::Defect(format!("the stepper rejects the program: {error:?}"))
    })?;
    let params = code.entry_params();
    let mut entry = Counting {
        run: code.entry(&params, quota.checkpoints(), budget.bytes),
        stats: None,
    };
    let mut watched = Watched {
        entry: &mut entry,
        dispatches: Vec::new(),
    };
    let outcome = target.run_with(driver, &mut watched, output);
    let dispatches = watched.dispatches;
    let turns = entry.stats.map(|stats| {
        let peak_frames = u64::try_from(stats.max_depth).unwrap_or(u64::MAX);
        Turns::of(
            stats.yields,
            peak_frames,
            stats.tail_transfers,
            dispatches.len(),
        )
    });
    Ok((outcome, dispatches, turns))
}

/// The native arm of [`observe`].
fn observe_native(
    case: &Case,
    quota: Quota,
    executables: &Executables,
) -> Result<Observed, HandlerError> {
    match case.manifest().operation {
        ConformanceOperation::Interpret => {
            return observe_native_root(case, quota, executables);
        }
        ConformanceOperation::WorkspaceTest => {
            return observe_native_tests(case, quota, executables);
        }
        _ => {}
    }
    if let Some(unavailable) = unavailable_operation(case, "native executor") {
        return Ok(unavailable);
    }
    let executable = match executables.of(case)? {
        Built::Executable(executable) => executable,
        Built::Refused(refusal) => {
            return Ok(Observed::Unavailable(refusal.to_string()));
        }
    };
    let world = match case.manifest().inputs.host_world.as_deref() {
        Some(path) => case.read_bytes(path)?,
        None => DEFAULT_WORLD.to_vec(),
    };
    executables.ran();
    run_native(&executable, &world, quota, executables.deadline)
        .map(|observation| Observed::Observation(Box::new(observation)))
}

/// The native answer for an `interpret` case: the root the stepper runs, built
/// against the `harness` archive once and run once per quota, under the budget
/// of every `interpret` case and with no input. What is unavailable is decided
/// before anything is built, as the stepper decides it and in its order, but
/// for a held type that is not rendered, which only the frame names.
///
/// # Errors
///
/// Returns [`HandlerError`] when the case's source does not load, when the
/// check ended the run, when the root cannot be built, and when
/// [`run_native_root`] does for any other reason.
fn observe_native_root(
    case: &Case,
    quota: Quota,
    executables: &Executables,
) -> Result<Observed, HandlerError> {
    let (diagnostics, program) = expression_root(case)?;
    let rendering = match lowered_root(&program) {
        Ok((_, rendering)) => rendering,
        Err(error) if error.is_unavailable() => {
            return Ok(Observed::Unavailable(error.to_string()));
        }
        Err(error) => return Err(HandlerError::new(error.to_string())),
    };
    let executable = executables.root_of(case, &program, RootKind::Expression)?;
    executables.ran();
    let ran = native_root_observation(
        &executable,
        &rendering,
        diagnostics,
        quota,
        executables.deadline,
    )?;
    match ran {
        Ok(observation) => Ok(Observed::Observation(Box::new(observation))),
        // A held type is known only where the value is, so a result that
        // holds a value of a type that is not rendered is unavailable after
        // the run, as the stepper's is.
        Err((error, _)) if error.is_unavailable() => {
            Ok(Observed::Unavailable(error.to_string()))
        }
        Err((error, process)) => Err(HandlerError::new(format!(
            "{error}; the process ended with the status {}, and its standard \
             error is: {}",
            process.status, process.stderr
        ))),
    }
}

/// The document of the default world, in which a case that declares none runs.
const DEFAULT_WORLD: &[u8] = b"{format = @hostWorld.v2}";

/// What the build of one case gave.
#[derive(Clone, Debug)]
enum Built {
    /// The executable, linked against the `harness` archive.
    Executable(PathBuf),
    /// The lowering refused the program; the refusal names the form.
    Refused(Refusal),
}

/// The build of one case: empty until a build succeeds or is refused. Its lock
/// is held while the case builds, so two runs of one case build it once.
type Slot = Arc<Mutex<Option<Built>>>;

/// The executables of one run of the harness, each built at the first run of
/// its case and kept for the others.
///
/// Several threads may observe through one value at a time: each case is built
/// once, in a directory of its own, whichever thread asks first.
///
/// The directory is the caller's, who removes it: every file of a build lies
/// below it, and no other run may use it at the same time.
#[derive(Debug)]
pub struct Executables {
    directory: PathBuf,
    toolchain: fn() -> Result<LinkTools, BuildError>,
    archive: fn() -> Result<PathBuf, String>,
    /// What the two functions found.
    tools: Mutex<Option<(LinkTools, PathBuf)>>,
    /// By the directory of the case.
    built: Mutex<BTreeMap<PathBuf, Slot>>,
    /// The number of the next build directory.
    next: AtomicUsize,
    builds: AtomicUsize,
    runs: AtomicUsize,
    /// How long one process of them may run before it is killed.
    deadline: Duration,
    /// Whether [`observe`] reads and stores the observation cache.
    cached: bool,
}

impl Executables {
    /// No executable yet. Each is built in `directory`, with the linker of this
    /// machine and the archive of this workspace, which are looked for at the
    /// first build.
    #[must_use]
    pub fn new(directory: PathBuf) -> Self {
        Self::with_tools(directory, LinkTools::from_machine, || {
            archive(ArchiveProfile::Harness)
        })
    }

    /// [`Executables::new`], with the linker `toolchain` finds and the archive
    /// `archive` does, which answers the command that builds an absent one.
    #[must_use]
    pub fn with_tools(
        directory: PathBuf,
        toolchain: fn() -> Result<LinkTools, BuildError>,
        archive: fn() -> Result<PathBuf, String>,
    ) -> Self {
        Self {
            directory,
            toolchain,
            archive,
            tools: Mutex::new(None),
            built: Mutex::new(BTreeMap::new()),
            next: AtomicUsize::new(0),
            builds: AtomicUsize::new(0),
            runs: AtomicUsize::new(0),
            deadline: process::DEFAULT_DEADLINE,
            cached: true,
        }
    }

    /// These executables, which [`observe`] always runs: it neither reads nor
    /// stores the observation cache through them, whether or not the cache is
    /// enabled. A caller that counts builds or runs, reads a build, or gives
    /// its own tools observes through these.
    #[must_use]
    pub const fn without_cache(mut self) -> Self {
        self.cached = false;
        self
    }

    /// These executables, each process of which is killed when it runs longer
    /// than `deadline`, and fails its comparison. The default is
    /// [`process::DEFAULT_DEADLINE`].
    #[must_use]
    pub const fn with_deadline(mut self, deadline: Duration) -> Self {
        self.deadline = deadline;
        self
    }

    /// How long one process may run before it is killed.
    #[must_use]
    pub const fn deadline(&self) -> Duration {
        self.deadline
    }

    /// How many executables were built.
    #[must_use]
    pub fn builds(&self) -> usize {
        self.builds.load(Ordering::Relaxed)
    }

    /// How many processes of them were started.
    #[must_use]
    pub fn runs(&self) -> usize {
        self.runs.load(Ordering::Relaxed)
    }

    /// Counts one process started.
    fn ran(&self) {
        self.runs.fetch_add(1, Ordering::Relaxed);
    }

    /// The slot of `case`, made empty at its first use.
    fn slot(&self, case: &Case) -> Slot {
        let mut built = lock(&self.built);
        Arc::clone(built.entry(case.directory().to_path_buf()).or_default())
    }

    /// What the build of `case` gave, which is built if it was not yet. A build
    /// that fails is an error and is not kept.
    fn of(&self, case: &Case) -> Result<Built, HandlerError> {
        let slot = self.slot(case);
        let mut kept = lock(&slot);
        if let Some(built) = kept.as_ref() {
            return Ok(built.clone());
        }
        let built = self.build(case)?;
        Ok(kept.insert(built).clone())
    }

    /// The linker and the archive, looked for until both were found once.
    fn tools(&self) -> Result<(LinkTools, PathBuf), HandlerError> {
        let mut tools = lock(&self.tools);
        if let Some(tools) = tools.as_ref() {
            return Ok(tools.clone());
        }
        let toolchain = (self.toolchain)()
            .map_err(|error| HandlerError::new(build_failure(&error)))?;
        let archive = (self.archive)().map_err(|command| {
            HandlerError::new(format!(
                "the harness archive is absent; build it with `{command}`"
            ))
        })?;
        Ok(tools.insert((toolchain, archive)).clone())
    }

    /// The executable of the root `program` of `case`, an expression root or a
    /// test table, which is built if it was not yet. A build that fails is an
    /// error and is not kept.
    fn root_of(
        &self,
        case: &Case,
        program: &CheckedProgram,
        root: RootKind,
    ) -> Result<PathBuf, HandlerError> {
        let slot = self.slot(case);
        let mut kept = lock(&slot);
        if let Some(Built::Executable(executable)) = kept.as_ref() {
            return Ok(executable.clone());
        }
        let options = self.options(case)?;
        let name = &case.manifest().id;
        let built = build_root(program, root, name, &options)
            .map_err(|error| HandlerError::new(build_failure(&error)))?;
        self.builds.fetch_add(1, Ordering::Relaxed);
        *kept = Some(Built::Executable(built.executable.clone()));
        Ok(built.executable)
    }

    /// The options of the next build, which is that of `case`, in a directory
    /// no other build of these executables uses.
    fn options(&self, case: &Case) -> Result<BuildOptions, HandlerError> {
        let target = native_target().map_err(HandlerError::new)?;
        let (toolchain, archive) = self.tools()?;
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        let directory = self
            .directory
            .join(format!("{number}-{}", case.manifest().id));
        Ok(BuildOptions {
            triple: target.triple().to_owned(),
            toolchain,
            archive,
            profile: ArchiveProfile::Harness,
            work_dir: directory.join("work"),
            output: directory.join("program.exe"),
        })
    }

    fn build(&self, case: &Case) -> Result<Built, HandlerError> {
        let prepared = prepare(case)?;
        let options = self.options(case)?;
        match build_target(&prepared, &options) {
            Ok(built) => {
                self.builds.fetch_add(1, Ordering::Relaxed);
                Ok(Built::Executable(built.executable))
            }
            Err(BuildError::Lower(LowerError::Refused(refusal, _))) => {
                Ok(Built::Refused(refusal))
            }
            Err(error) => Err(HandlerError::new(build_failure(&error))),
        }
    }
}

/// One of the native observations that may run at once in this process: the
/// build of a case and the processes of its runs. The machine starts processes
/// at a rate that more threads do not raise, so more of them at once only make
/// every process, these and any other, wait longer to start.
#[derive(Debug)]
struct NativeSlot;

impl NativeSlot {
    /// Half the threads of the machine, and at least two.
    fn limit() -> usize {
        std::thread::available_parallelism()
            .map_or(1, std::num::NonZero::get)
            .div_ceil(2)
            .max(2)
    }

    /// The taken slots, and the signal that one was given back.
    fn slots() -> &'static (Mutex<usize>, Condvar) {
        static SLOTS: OnceLock<(Mutex<usize>, Condvar)> = OnceLock::new();
        SLOTS.get_or_init(|| (Mutex::new(0), Condvar::new()))
    }

    /// Waits for a free slot and takes it until the value is dropped.
    fn take() -> Self {
        let (taken, freed) = Self::slots();
        let limit = Self::limit();
        let mut taken = freed
            .wait_while(lock(taken), |taken| *taken >= limit)
            .unwrap_or_else(PoisonError::into_inner);
        *taken += 1;
        Self
    }
}

impl Drop for NativeSlot {
    fn drop(&mut self) {
        let (taken, freed) = Self::slots();
        let mut taken = lock(taken);
        *taken = taken.saturating_sub(1);
        freed.notify_one();
    }
}

/// The value `mutex` guards. A thread that panicked while holding it left the
/// value whole, because no update of it is left half done.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The text of a build that failed, which starts with the failure's code.
fn build_failure(error: &BuildError) -> String {
    let code = error.diagnostic("", "").code();
    format!("the build failed: {} {error}", code.as_atom())
}

/// Runs a harness executable once, in the world whose document `world` holds
/// and at `quota`, and reads what it observed from the document it writes.
///
/// # Errors
///
/// Returns [`HandlerError`] when the process does not start, when it does not
/// end within `deadline` (it is then killed and reaped, and nothing it wrote is
/// observed), when either of its streams is longer than a run keeps, when its
/// standard output is anything but one `@targetRun.v2` document on one line,
/// when its status is not the one of that document's ending, when the line of
/// [`counters`] in its standard error is absent, malformed or cut, and when the
/// yields on that line are not those of a run at `quota`.
pub fn run_native(
    executable: &Path,
    world: &[u8],
    quota: Quota,
    deadline: Duration,
) -> Result<Observation, HandlerError> {
    let ran = bounded(
        executable,
        &[quota.as_str()],
        world,
        Limits::within(deadline),
    )?;
    process_observation(&ran, quota).map_err(|reason| left(&ran, &reason))
}

/// One bounded run of `executable` with `arguments` and `input`: the one
/// place a process of the harness is started.
fn bounded(
    executable: &Path,
    arguments: &[&str],
    input: &[u8],
    limits: Limits,
) -> Result<Ended, HandlerError> {
    let mut command = Command::new(executable);
    let command = command.args(arguments);
    process::run(command, input, limits).map_err(|error| {
        HandlerError::new(match error {
            RunError::Start(error) => format!(
                "the executable `{}` did not run: {error}",
                executable.display()
            ),
            error => format!("the executable `{}`: {error}", executable.display()),
        })
    })
}

/// The failure of a process whose leavings are wrong for `reason`, with how it
/// ended and the end of its standard error, for a person.
fn left(ran: &Ended, reason: &str) -> HandlerError {
    HandlerError::new(format!(
        "{reason}; the process ended with {}, and its standard error is: {}",
        ran.status,
        ran.stderr.shown(SHOWN_TAIL)
    ))
}

/// Runs the harness executable of an expression root once, at `quota`, under
/// the budget of every `interpret` case and with an empty standard input, and
/// reads what it observed from the one frame it writes. The frame is read as
/// the stepper's is ([`frame_observation`]): the tree of a result is rendered
/// by `rendering`, and the diagnostics of the frame follow `diagnostics`, those
/// of the check. The standard error is never parsed: it is kept for a person.
///
/// # Errors
///
/// Returns [`HandlerError`] when the process does not start, when it does not
/// end within `deadline` (it is then killed and reaped, and nothing it wrote is
/// observed), when either of its streams is longer than a run keeps, when its
/// standard output is anything but one frame on one line that a line feed
/// ends, when the frame is not valid under its closed schema, when it is not
/// the frame of an expression root or holds a dispatch, when its status is not
/// the one of the frame's ending, when its yields are not those of a run at
/// `quota`, and when the tree of its result is no value of the checked type.
pub fn run_native_root(
    executable: &Path,
    rendering: &Rendering<'_>,
    diagnostics: Vec<Diagnostic>,
    quota: Quota,
    deadline: Duration,
) -> Result<Observation, HandlerError> {
    native_root_observation(executable, rendering, diagnostics, quota, deadline)?
        .map_err(|(error, process)| {
            HandlerError::new(format!(
                "{error}; the process ended with the status {}, and its standard \
                 error is: {}",
                process.status, process.stderr
            ))
        })
}

/// [`run_native_root`], with the reading of the frame apart: the error of
/// [`frame_observation`] and the process whose frame it refused.
fn native_root_observation(
    executable: &Path,
    rendering: &Rendering<'_>,
    diagnostics: Vec<Diagnostic>,
    quota: Quota,
    deadline: Duration,
) -> Result<Result<Observation, (RootError, Process)>, HandlerError> {
    let (frame, process) =
        native_root_frame(executable, quota, INTERPRET_BUDGET, deadline)?;
    Ok(match frame_observation(&frame, rendering, diagnostics) {
        Ok(mut observation) => {
            observation.process = Some(process);
            Ok(observation)
        }
        Err(error) => Err((error, process)),
    })
}

/// Runs the harness executable of a root once, at `quota`, in a context that
/// admits the bytes of `budget` and with an empty standard input, and answers
/// the one frame it wrote and how its process ended.
///
/// # Errors
///
/// As [`run_native_root`], but for what the reading of the frame as an
/// observation refuses: every failure of the process and of its frame.
pub fn native_root_frame(
    executable: &Path,
    quota: Quota,
    budget: MemoryBudget,
    deadline: Duration,
) -> Result<(Frame, Process), HandlerError> {
    native_frame_in(b"", executable, quota, budget, deadline)
}

fn native_frame_in(
    input: &[u8],
    executable: &Path,
    quota: Quota,
    budget: MemoryBudget,
    deadline: Duration,
) -> Result<(Frame, Process), HandlerError> {
    let limit = budget.bytes.to_string();
    let mut limits = Limits::within(deadline);
    if input.starts_with(b"@testInput.v1\n") {
        // A test can deliver almost 100 MB before exhausting its budget.
        // Its private frame includes all completed writes, even when the
        // case compares only the diagnostic. Keep capture bounded.
        limits.capture = 128 << 20;
    }
    let ran = bounded(executable, &[quota.as_str(), &limit], input, limits)?;
    let (frame, status) =
        root_frame(&ran, quota).map_err(|reason| left(&ran, &reason))?;
    let process = Process {
        status,
        yields: Some(frame.counters.yields),
        stderr: String::from_utf8_lossy(&ran.stderr.bytes).into_owned(),
    };
    Ok((frame, process))
}
/// The frame a harness process asked to run a root at `quota` wrote, and its
/// status, or what is wrong with what it left.
fn root_frame(ran: &Ended, quota: Quota) -> Result<(Frame, i32), String> {
    whole(ran)?;
    if ran.stdout.bytes.is_empty() {
        return Err("the executable wrote no frame".to_owned());
    }
    let line = ran
        .stdout
        .bytes
        .strip_suffix(b"\n")
        .ok_or("the frame on the standard output has no line end")?;
    if line.contains(&b'\n') {
        return Err("the standard output is not one frame on one line".to_owned());
    }
    let frame = decode_frame(line).map_err(|error| {
        format!(
            "the standard output is no frame: its {} is rejected",
            error.0
        )
    })?;
    let status = ran.exit_status()?;
    if status != frame.ending.status() {
        return Err(format!(
            "the status is {status}, and that of the frame's ending, `{}`, is {}",
            frame.ending.as_atom(),
            frame.ending.status()
        ));
    }
    held_to(
        quota,
        Turns::of_root(&frame.counters, frame.dispatches.len()),
    )?;
    Ok((frame, status))
}

/// Holds both streams of a process to what a run keeps.
fn whole(ran: &Ended) -> Result<(), String> {
    for (name, stream) in [("output", &ran.stdout), ("error", &ran.stderr)] {
        if !stream.is_whole() {
            return Err(format!(
                "the standard {name} is longer than the {} bytes a run keeps",
                stream.bytes.len()
            ));
        }
    }
    Ok(())
}

/// What a harness process asked to run at `quota` observed, or what is wrong
/// with what it left.
fn process_observation(ran: &Ended, quota: Quota) -> Result<Observation, String> {
    whole(ran)?;
    if ran.stdout.bytes.is_empty() {
        return Err("the executable wrote no document".to_owned());
    }
    let document = std::str::from_utf8(&ran.stdout.bytes)
        .ok()
        .and_then(|text| text.strip_suffix('\n'))
        .filter(|text| !text.contains('\n') && text.ends_with('}'))
        .ok_or("the standard output is not one document on one line")?;
    let run = decode_target_run(Some("<standard output>"), document.as_bytes())?;
    let status = ran.exit_status()?;
    let (result, host_event) = ending(StatusTarget::HOST, &run, status)?;
    let stderr = String::from_utf8_lossy(&ran.stderr.bytes).into_owned();
    let Counted { entry, dispatches } = counters(&stderr)?;
    let turns = entry.map(|entry| {
        let EntryCounters {
            yields,
            peak_frames,
            tail_transfers,
            ..
        } = entry;
        Turns::of(yields, peak_frames, tail_transfers, dispatches.len())
    });
    let held = turns.unwrap_or(Turns {
        yields: 0,
        checkpoint: !dispatches.is_empty(),
    });
    held_to(quota, held)?;
    Ok(Observation {
        verdict: verdict(result),
        host_event,
        diagnostics: None,
        document: Some(document.to_owned()),
        dispatches: Some(dispatches),
        turns,
        process: Some(Process {
            status,
            yields: turns.map(|turns| turns.yields),
            stderr,
        }),
    })
}

/// Holds the `turns` of an entry to a run at `quota` ([`Turns::held_to`]).
fn held_to(quota: Quota, turns: Turns) -> Result<(), String> {
    turns.held_to(quota).then_some(()).ok_or_else(|| {
        let Turns { yields, checkpoint } = turns;
        let passed = if checkpoint { "a" } else { "no known" };
        format!(
            "it did not run at the quota `{quota}` the process was given: yields \
             {yields}, and it passed {passed} checkpoint"
        )
    })
}

/// What the harness counted of one entry, as its line of counters says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryCounters {
    /// How often the entry yielded to the scheduler.
    pub yields: u64,
    /// The units charged for proportional work, without the unit each
    /// checkpoint costs.
    pub charged: u64,
    /// The most frames the context held.
    pub peak_frames: u64,
    /// The tail transfers.
    pub tail_transfers: u64,
    /// The most bytes of values and frames the context held.
    pub peak_live: u64,
    /// The bytes it held when the entry ended.
    pub live: u64,
    /// The calls of each bridge routine that was called, by its symbol.
    pub routines: BTreeMap<String, u64>,
}

/// What one line of counters says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counted {
    /// The counters of the entry, absent when it did not run.
    pub entry: Option<EntryCounters>,
    /// The host dispatches of the entry, in order.
    pub dispatches: Vec<Dispatch>,
}

/// The counters, absent when the entry did not run, and the dispatches that the
/// one line of counters in the standard error of a harness process holds.
///
/// # Errors
///
/// Returns an error message when there is no such line or more than one, when
/// the line is malformed, and when it is cut: a line the process did not end
/// with its line feed is an incomplete frame, whatever it holds.
pub fn counters(stderr: &str) -> Result<Counted, String> {
    let lines: Vec<&str> = stderr
        .split_inclusive('\n')
        .filter_map(|line| line.strip_prefix("counters: "))
        .collect();
    let [line] = lines.as_slice() else {
        return Err(format!("{} lines of counters", lines.len()));
    };
    let Some(line) = line
        .strip_suffix('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
    else {
        return Err(format!("the line of counters is cut: {line}"));
    };
    parsed_counters(line)
        .ok_or_else(|| format!("the line of counters is malformed: {line}"))
}

/// The counters of `line`, without its prefix and its end, when it is whole.
fn parsed_counters(line: &str) -> Option<Counted> {
    let (counted, lists) = line.split_once("; routines: [")?;
    let (called, dispatched) = lists.split_once("]; dispatches: [")?;
    let dispatched = dispatched.strip_suffix(']')?;
    let items = |list: &'_ str| -> Vec<String> {
        list.split(", ")
            .filter(|item| !item.is_empty())
            .map(str::to_owned)
            .collect()
    };

    let mut routines = BTreeMap::new();
    for item in items(called) {
        let (name, calls) = item.split_once(' ')?;
        let calls = calls.parse::<u64>().ok().filter(|calls| *calls > 0)?;
        let known = name.starts_with("nexus_");
        if !known || routines.insert(name.to_owned(), calls).is_some() {
            return None;
        }
    }

    let entry = if counted == "the entry did not run" {
        if !routines.is_empty() {
            return None;
        }
        None
    } else {
        let counted = items(counted);
        let mut counted = counted.iter();
        // Each counter once, in the order the harness writes them.
        let mut next = |name: &str| {
            let value = counted.next()?.strip_prefix(name)?.strip_prefix(' ')?;
            value.parse::<u64>().ok()
        };
        let entry = EntryCounters {
            yields: next("yields")?,
            charged: next("charged")?,
            peak_frames: next("peak frames")?,
            tail_transfers: next("tail transfers")?,
            peak_live: next("peak live")?,
            live: next("live")?,
            routines,
        };
        if counted.next().is_some() {
            return None;
        }
        Some(entry)
    };

    let mut dispatches = Vec::new();
    for item in items(dispatched) {
        let mut parts = item.split(' ');
        let (symbol, invocation, room) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() {
            return None;
        }
        dispatches.push(Dispatch {
            // A verified program dispatches no other operation.
            op: HOST_ROWS.iter().copied().find(|op| op.symbol() == symbol)?,
            invocation: invocation.parse().ok()?,
            room: room.parse().ok()?,
        });
    }
    Some(Counted { entry, dispatches })
}
/// The result and the host event of the ending `run` records, whose process
/// ended with `status` on `target` (`docs/spec/06-runtime.md`, "Entry
/// outcome"): the code of an entry that returned, and [`StatusTarget::status`]
/// of any other ending.
///
/// The document says whether the entry returned a code, so an application code
/// with the status of a runtime ending is not taken for it. The document of
/// memory exhaustion and that of a refused plan have the same `result` and no
/// field that tells them apart, so between those two the status decides.
///
/// # Errors
///
/// Returns an error message when `run` records no ending of an executable, and
/// when `status` is not the one of the ending it records.
pub fn ending(
    target: StatusTarget,
    run: &DecodedTargetRun,
    status: i32,
) -> Result<(CommandResult, Option<DiagnosticCode>), String> {
    let result = [
        CommandResult::Ok,
        CommandResult::ProgramFailed,
        CommandResult::Trap,
        CommandResult::OperationalFailure,
        CommandResult::Unavailable,
    ]
    .into_iter()
    .find(|result| result.as_atom() == run.result)
    .ok_or_else(|| format!("no executable ends with the result `{}`", run.result))?;
    let stopped = run.startup.iter().any(|leaf| leaf.failure.is_some());
    let exhaustion = target.status(RuntimeEnding::MemoryExhausted);
    let statuses = match (result, run.application_code) {
        (CommandResult::Ok | CommandResult::ProgramFailed, Some(code)) => {
            vec![i32::from(code)]
        }
        (CommandResult::Trap, None) => vec![target.status(RuntimeEnding::DefectTrap)],
        (CommandResult::OperationalFailure, None) if stopped => {
            vec![target.status(RuntimeEnding::FailedStartup)]
        }
        (CommandResult::OperationalFailure, None) => {
            vec![exhaustion, target.status(RuntimeEnding::RefusedAdmission)]
        }
        (CommandResult::Unavailable, None) => {
            vec![target.status(RuntimeEnding::RefusedAdmission)]
        }
        (_, code) => {
            return Err(format!(
                "the document has the result `{}` and the code {code:?}",
                run.result
            ));
        }
    };
    if !statuses.contains(&status) {
        return Err(format!(
            "the status is {status}, and that of the document's ending is {statuses:?}"
        ));
    }
    let exhausted = status == exhaustion && result == CommandResult::OperationalFailure;
    Ok((
        result,
        exhausted.then_some(DiagnosticCode::RuntimeMemoryExhausted),
    ))
}

/// Compares two `@targetRun.v2` documents through [`same_observation`].
///
/// Both documents are decoded and validated under the `@targetRun.v2` and
/// `@auditTrace.v2` schemas. Returns `Ok(None)` when they agree as decoded
/// values once only the `message` of each valid `@startup` event's `failure`
/// record is set aside, and `Ok(Some(difference))` with the path of the first
/// differing field and both decoded canonical values when they do not.
///
/// # Errors
///
/// Returns an error message when either document is not a valid `@targetRun.v2`
/// document under its schema.
pub fn compare(expected: &str, observed: &str) -> Result<Option<Difference>, String> {
    compare_with_path(None, expected.as_bytes(), observed)
}

pub(crate) fn compare_with_path(
    path: Option<&str>,
    expected: &[u8],
    observed: &str,
) -> Result<Option<Difference>, String> {
    if same_observation(path, expected, observed)? {
        return Ok(None);
    }
    let mut left = decode_target_run(path.or(Some("<expected>")), expected)?;
    let mut right = decode_target_run(Some("<observed>"), observed.as_bytes())?;
    observation::clear_startup_failure_messages(&mut left);
    observation::clear_startup_failure_messages(&mut right);
    Ok(observation::first_difference(&left, &right))
}

/// Compares `expected` and `observed` for `executor` at `quota`, naming the
/// executor, quota, and first difference on a mismatch.
///
/// # Errors
///
/// Returns an error message when either document is not valid `@targetRun.v2`.
pub fn compare_for(
    executor: Executor,
    quota: Quota,
    expected: &str,
    observed: &str,
) -> Result<Option<Mismatch>, String> {
    Ok(compare(expected, observed)?.map(|difference| Mismatch {
        executor,
        quota,
        difference,
    }))
}

/// Compares every expectation declared by `case` (verdict, host event,
/// diagnostics, and any declared observation snapshot) against `observation`.
/// The diagnostics are compared when the executor reports them.
///
/// Returns `Ok(None)` when every declared expectation matches, and
/// `Ok(Some(mismatch))` naming `executor`, `quota`, and the first differing
/// field when any declared expectation disagrees. For the stepper and native
/// code a workspace test can declare just its verdict and diagnostics.
/// In that case the executor must supply diagnostics for comparison.
///
/// # Errors
///
/// Returns an error when a diagnostic-only workspace test lacks diagnostics,
/// or another non-interpreter run lacks a snapshot contract except for a
/// trap, host event or observation failure. Also returns an error when reading
/// a declared snapshot file fails, and when a compared document is invalid
/// under its schema or VIBON grammar. The error comes before any field is
/// compared, except that a trap whose verdict differs from the case's is
/// reported at the verdict; otherwise an observation without the document
/// its case declares differs at the document.
pub fn compare_observation(
    case: &Case,
    executor: Executor,
    quota: Quota,
    observation: &Observation,
) -> Result<Option<Mismatch>, String> {
    let expected = &case.manifest().expectations;
    let mismatch = |difference: Difference| {
        Ok(Some(Mismatch {
            executor,
            quota,
            difference,
        }))
    };

    // A trap establishes no result. A case that expects another verdict
    // differs there, before the missing document of a result it declared.
    if ended_in_trap(observation) && expected.verdict != observation.verdict {
        return mismatch(Difference {
            path: "verdict".to_owned(),
            expected: Some(expected.verdict.to_string()),
            observed: Some(observation.verdict.to_string()),
        });
    }

    // What there is to compare is settled before any field is: a run that
    // cannot be compared is an error whatever else it differs in, and a run
    // without the document its case declares differs at the document.
    let declared = match expected_document_spec(case) {
        Some((key, Some(path))) => Some((key, path)),
        // The diagnostic is itself the observation. Require its comparison
        // even on executors that can otherwise omit diagnostics.
        Some((key, None))
            if case.manifest().operation == ConformanceOperation::Interpret
                && expected
                    .diagnostics
                    .iter()
                    .any(|d| d.code == DiagnosticCode::ToolUnsupportedValue) =>
        {
            if observation.document.is_some() {
                return mismatch(Difference {
                    path: key.to_owned(),
                    expected: None,
                    observed: Some(format!("<{key} document>")),
                });
            }
            if observation.diagnostics.is_none() {
                return Err("missing diagnostics for an observation failure".to_owned());
            }
            None
        }
        // A workspace test may declare its diagnostic and verdict alone.
        // The executor still runs the table and validates the full private frame.
        Some((_, None))
            if case.manifest().operation == ConformanceOperation::WorkspaceTest
                && !expected.diagnostics.is_empty() =>
        {
            if observation.diagnostics.is_none() {
                return Err(
                    "missing diagnostics for a test without a snapshot".to_owned()
                );
            }
            None
        }
        _ if executor == Executor::Interpreter => None,
        // The ending is explicit: the host event the case expects, or a
        // trap, compared below, and neither establishes a value.
        Some((_, None))
            if observation.document.is_none()
                && (expected.host_event.is_some() || ended_in_trap(observation)) =>
        {
            None
        }
        Some((key, None)) => {
            return Err(format!(
                "the case declares no `expect.{key}`, so there is no document to \
                 compare the run with"
            ));
        }
        None => {
            return Err(format!(
                "operation `{}` has no document to compare",
                case.manifest().operation
            ));
        }
    };
    if let (Some((key, path)), None) = (declared, &observation.document) {
        return mismatch(Difference {
            path: key.to_owned(),
            expected: Some(format!("<{key} document `{path}`>")),
            observed: None,
        });
    }

    if expected.verdict != observation.verdict {
        return mismatch(Difference {
            path: "verdict".to_owned(),
            expected: Some(expected.verdict.to_string()),
            observed: Some(observation.verdict.to_string()),
        });
    }
    if expected.host_event != observation.host_event {
        return mismatch(Difference {
            path: "hostEvent".to_owned(),
            expected: expected.host_event.map(|code| code.as_atom().to_owned()),
            observed: observation.host_event.map(|code| code.as_atom().to_owned()),
        });
    }
    if expected.host_event == Some(DiagnosticCode::RuntimeMemoryExhausted) {
        let operation = case.manifest().operation;
        if operation == ConformanceOperation::Interpret
            && observation.document.is_some()
        {
            return Err("memory exhaustion produced a result".to_owned());
        }
        if operation != ConformanceOperation::Interpret && declared.is_none() {
            return Err("memory exhaustion requires a complete run document".to_owned());
        }
        if operation == ConformanceOperation::WorkspaceRun
            && executor == Executor::Native
        {
            let process = observation
                .process
                .as_ref()
                .ok_or("missing process ending")?;
            let document = observation
                .document
                .as_deref()
                .ok_or("missing target run")?;
            let run = decode_target_run(Some("<observed>"), document.as_bytes())?;
            let (_, event) = ending(StatusTarget::HOST, &run, process.status)?;
            if event != expected.host_event {
                return Err(
                    "process ending does not establish memory exhaustion".to_owned()
                );
            }
        } else if observation.diagnostics.is_none() {
            return Err("missing memory exhaustion diagnostic".to_owned());
        }
    }
    if let Some(difference) = observation.diagnostics.as_deref().and_then(|observed| {
        first_diagnostic_difference(&expected.diagnostics, observed)
    }) {
        return mismatch(difference);
    }

    let (Some((key, path)), Some(actual)) = (declared, observation.document.as_deref())
    else {
        return Ok(None);
    };
    let snapshot = case
        .read_bytes(path)
        .map_err(|error| format!("{key} snapshot `{path}` cannot be read: {error}"))?;
    let difference = if key == "targetRun" {
        compare_with_path(Some(path), &snapshot, actual)?
    } else if same_document(path, &snapshot, actual)? {
        None
    } else {
        let expected_text = String::from_utf8_lossy(&snapshot);
        Some(first_difference(&expected_text, actual))
    };
    difference.map_or(Ok(None), mismatch)
}

/// Compares the two runs of one case on `executor`, the one at an unbounded
/// quota and the one at a quota of one, which must agree: the verdict, the host
/// event, the diagnostics with a trap's origin, the document with its events,
/// the dispatches with the room of each, and the status of a process. No
/// expectation takes part. Each run is first held to its quota
/// ([`Turns::held_to`]) and to one dispatch for each invocation, so that two
/// runs that ignored their quota or both submitted twice do not agree.
#[must_use]
pub fn compare_quotas(
    executor: Executor,
    unbounded: &Observation,
    one: &Observation,
) -> Option<Mismatch> {
    let at = |quota, path: String, expected, observed| {
        Some(Mismatch {
            executor,
            quota,
            difference: Difference {
                path,
                expected,
                observed,
            },
        })
    };
    for (quota, run) in [(Quota::Unbounded, unbounded), (Quota::One, one)] {
        if let Some(turns) = run.turns.filter(|turns| !turns.held_to(quota)) {
            let expected = match quota {
                Quota::Unbounded => "0",
                Quota::One => "one for each checkpoint",
            };
            return at(
                quota,
                "yields".to_owned(),
                Some(expected.to_owned()),
                Some(turns.yields.to_string()),
            );
        }
        let mut seen = BTreeSet::new();
        for (index, dispatch) in run.dispatches.iter().flatten().enumerate() {
            if !seen.insert(dispatch.invocation) {
                return at(
                    quota,
                    format!("dispatches[{index}]"),
                    None,
                    Some(shown_dispatch(dispatch)),
                );
            }
        }
    }

    let differs =
        |path: String, expected, observed| at(Quota::One, path, expected, observed);
    if unbounded.verdict != one.verdict {
        return differs(
            "verdict".to_owned(),
            Some(unbounded.verdict.to_string()),
            Some(one.verdict.to_string()),
        );
    }
    if unbounded.host_event != one.host_event {
        let shown = |run: &Observation| run.host_event.map(|c| c.as_atom().to_owned());
        return differs("hostEvent".to_owned(), shown(unbounded), shown(one));
    }
    if unbounded.diagnostics != one.diagnostics {
        let shown = |run: &Observation| {
            run.diagnostics
                .as_ref()
                .map(|diagnostics| format!("{diagnostics:?}"))
        };
        return differs("diagnostics".to_owned(), shown(unbounded), shown(one));
    }
    match (&unbounded.document, &one.document) {
        (left, right) if left == right => {}
        (Some(left), Some(right)) => {
            let Difference {
                path,
                expected,
                observed,
            } = first_difference(left, right);
            return differs(path, expected, observed);
        }
        (left, right) => {
            let shown = |document: &Option<String>| {
                document.as_ref().map(|_| "<a document>".to_owned())
            };
            return differs("document".to_owned(), shown(left), shown(right));
        }
    }
    if unbounded.dispatches != one.dispatches {
        let (left, right) = (listed(unbounded), listed(one));
        let index = (0..left.len().max(right.len()))
            .find(|&index| left.get(index) != right.get(index))
            .unwrap_or(0);
        return differs(
            format!("dispatches[{index}]"),
            left.get(index).cloned(),
            right.get(index).cloned(),
        );
    }
    let status = |run: &Observation| run.process.as_ref().map(|ran| ran.status);
    if status(unbounded) != status(one) {
        let shown = |run: &Observation| status(run).map(|status| status.to_string());
        return differs("status".to_owned(), shown(unbounded), shown(one));
    }
    if unbounded.turns.is_some() != one.turns.is_some() {
        let shown = |run: &Observation| run.turns.map(|turns| turns.yields.to_string());
        return differs("yields".to_owned(), shown(unbounded), shown(one));
    }
    None
}

/// The dispatches of `run`, each as [`shown_dispatch`] writes it.
fn listed(run: &Observation) -> Vec<String> {
    run.dispatches
        .iter()
        .flatten()
        .map(shown_dispatch)
        .collect()
}

/// `dispatch` as the line of counters writes it.
fn shown_dispatch(dispatch: &Dispatch) -> String {
    let Dispatch {
        op,
        invocation,
        room,
    } = dispatch;
    format!("{} {invocation} {room}", op.symbol())
}

/// The first place where the diagnostics of a run differ from those its case
/// expects.
fn first_diagnostic_difference(
    expected: &[ExpectedDiagnostic],
    observed: &[Diagnostic],
) -> Option<Difference> {
    if expected.len() != observed.len() {
        return Some(Difference {
            path: "diagnostics.len".to_owned(),
            expected: Some(expected.len().to_string()),
            observed: Some(observed.len().to_string()),
        });
    }
    for (index, (exp, act)) in expected.iter().zip(observed).enumerate() {
        if exp.code != act.code() {
            return Some(Difference {
                path: format!("diagnostics[{index}].code"),
                expected: Some(exp.code.to_string()),
                observed: Some(act.code().to_string()),
            });
        }
        if exp.level != act.level() {
            return Some(Difference {
                path: format!("diagnostics[{index}].level"),
                expected: Some(exp.level.to_string()),
                observed: Some(act.level().to_string()),
            });
        }
        if (exp.source_id.is_some()
            || exp.code == DiagnosticCode::RuntimeMemoryExhausted)
            && exp.source_id.as_deref() != act.source_id()
        {
            return Some(Difference {
                path: format!("diagnostics[{index}].source"),
                expected: exp.source_id.clone(),
                observed: act.source_id().map(str::to_owned),
            });
        }
        if exp.primary_span != act.primary_span() {
            return Some(Difference {
                path: format!("diagnostics[{index}].span"),
                expected: Some(format!("{:?}", exp.primary_span)),
                observed: Some(format!("{:?}", act.primary_span())),
            });
        }
        if exp.related.len() != act.related().len() {
            return Some(Difference {
                path: format!("diagnostics[{index}].related.len"),
                expected: Some(exp.related.len().to_string()),
                observed: Some(act.related().len().to_string()),
            });
        }
        for (rel_index, (exp_rel, act_rel)) in
            exp.related.iter().zip(act.related()).enumerate()
        {
            if exp_rel.span != act_rel.span {
                return Some(Difference {
                    path: format!("diagnostics[{index}].related[{rel_index}].span"),
                    expected: Some(format!("{:?}", exp_rel.span)),
                    observed: Some(format!("{:?}", act_rel.span)),
                });
            }
            if exp_rel.source_id.is_some() && exp_rel.source_id != act_rel.source_id {
                return Some(Difference {
                    path: format!("diagnostics[{index}].related[{rel_index}].source"),
                    expected: exp_rel.source_id.clone(),
                    observed: act_rel.source_id.clone(),
                });
            }
        }
        if !exp.notes.is_empty() && exp.notes != act.notes() {
            return Some(Difference {
                path: format!("diagnostics[{index}].notes"),
                expected: Some(format!("{:?}", exp.notes)),
                observed: Some(format!("{:?}", act.notes())),
            });
        }
        if let Some(fixes) = &exp.fixes {
            if fixes.len() != act.fixes().len() {
                return Some(Difference {
                    path: format!("diagnostics[{index}].fixes.len"),
                    expected: Some(fixes.len().to_string()),
                    observed: Some(act.fixes().len().to_string()),
                });
            }
            for (fix_index, (exp_fix, act_fix)) in
                fixes.iter().zip(act.fixes()).enumerate()
            {
                let fix_matches = exp_fix.safe == act_fix.is_safe()
                    && exp_fix
                        .description
                        .as_deref()
                        .is_none_or(|d| d == act_fix.description())
                    && exp_fix
                        .expected_revision
                        .as_deref()
                        .is_none_or(|r| r == act_fix.expected_revision().as_str());
                if !fix_matches {
                    return Some(Difference {
                        path: format!("diagnostics[{index}].fixes[{fix_index}]"),
                        expected: Some(format!("{exp_fix:?}")),
                        observed: Some(format!("{act_fix:?}")),
                    });
                }
            }
        }
    }
    None
}

/// Produces one [`ExecutorReport`] per element of [`Executor::ALL`], in order.
/// What native code runs is built in `executables`.
///
/// The cases are judged on every thread of the machine, each case on one
/// executor at all its quotas by one thread, and the reports are made from the
/// answers in the order of the inventory: they are those of
/// [`executor_reports_with`] given [`observe`], but that a case whose two quotas
/// disagree fails too ([`judge_quotas`]).
/// The second result names discrepancies between the checked programs
/// and inventory rows, even when the counts happen to agree.
#[must_use]
pub fn executor_reports(
    corpus: &Corpus,
    report: &RunReport,
    inventory: &Inventory,
    executables: &Executables,
) -> (Vec<ExecutorReport>, Vec<CompletenessGap>) {
    let case_by_id = cases_by_id(corpus);
    let executable = ExecutableIndex::from_corpus(corpus);
    let mut runs = Vec::new();
    for &executor in Executor::ALL {
        if executor == Executor::Interpreter || missing_reason(executor).is_some() {
            continue;
        }
        for row in inventory.rows() {
            if let Some(case) = judged_case(executor, row, &executable, &case_by_id) {
                runs.push((executor, case));
            }
        }
    }
    let answers = crate::parallel::in_order(&runs, |&(executor, case)| {
        judge_quotas(case, executor, |case, executor, quota| {
            observe(case, executor, quota, executables)
        })
    });
    let mut yielded: BTreeMap<Executor, usize> = BTreeMap::new();
    let mut answers: BTreeMap<(Executor, String), Judged> = runs
        .iter()
        .zip(answers)
        .map(|(&(executor, case), (judged, yields))| {
            *yielded.entry(executor).or_default() += usize::from(yields);
            ((executor, case.manifest().id.clone()), judged)
        })
        .collect();
    let mut reports = executor_reports_judged(
        report,
        inventory,
        &executable,
        &case_by_id,
        missing_reason,
        |case, executor| {
            answers
                .remove(&(executor, case.manifest().id.clone()))
                .unwrap_or_else(|| {
                    Judged::Failed(ExecutorFailure::from_error(
                        case.manifest().id.clone(),
                        executor,
                        executor
                            .quotas()
                            .first()
                            .copied()
                            .unwrap_or(Quota::Unbounded),
                        "the case was not judged".to_owned(),
                    ))
                })
        },
    );
    for report in &mut reports {
        report.yielded = yielded.get(&report.executor).copied();
    }
    (reports, inventory.completeness_gaps_with(&executable))
}

/// The cases of `corpus` by their identity.
fn cases_by_id(corpus: &Corpus) -> BTreeMap<&str, &Case> {
    corpus
        .cases()
        .iter()
        .map(|case| (case.manifest().id.as_str(), case))
        .collect()
}

/// The case of `row` that `executor` is judged on, if it is: a case of the
/// corpus that is executable, whose cell for `executor` is on this host.
fn judged_case<'c>(
    executor: Executor,
    row: &Row,
    executable: &ExecutableIndex<'_>,
    case_by_id: &BTreeMap<&str, &'c Case>,
) -> Option<&'c Case> {
    let case = case_by_id.get(row.case.as_str()).copied()?;
    if !executable.is_executable(&row.case) {
        return None;
    }
    row_cell(executor, row).map(|_| case)
}

/// The cell of `row` that holds `executor` on this host, if one does.
fn row_cell(executor: Executor, row: &Row) -> Option<&Cell> {
    match executor {
        Executor::Stepper => Some(&row.stepper),
        Executor::Native => row.host_native_cell(),
        Executor::Interpreter => None,
    }
}

/// Produces one [`ExecutorReport`] per element of [`Executor::ALL`], using
/// `observer` to drive non-interpreter executors. `missing` says why an executor
/// is missing, if it is, and a missing one is not observed. Every other is
/// observed at most once for each case and quota, and each answer is judged.
#[must_use]
pub fn executor_reports_with<M, F>(
    corpus: &Corpus,
    report: &RunReport,
    inventory: &Inventory,
    missing: M,
    mut observer: F,
) -> Vec<ExecutorReport>
where
    M: Fn(Executor) -> Option<&'static str>,
    F: FnMut(&Case, Executor, Quota) -> Result<Observed, HandlerError>,
{
    let executable = ExecutableIndex::from_corpus(corpus);
    executor_reports_judged(
        report,
        inventory,
        &executable,
        &cases_by_id(corpus),
        missing,
        |case, executor| judge(case, executor, &mut observer),
    )
}

/// [`executor_reports_with`], where `judged` answers how one case went on one
/// executor at all its quotas. It is asked for each case in the order of the
/// inventory, one executor after the other.
fn executor_reports_judged<M, J>(
    report: &RunReport,
    inventory: &Inventory,
    executable: &ExecutableIndex<'_>,
    case_by_id: &BTreeMap<&str, &Case>,
    missing: M,
    mut judged: J,
) -> Vec<ExecutorReport>
where
    M: Fn(Executor) -> Option<&'static str>,
    J: FnMut(&Case, Executor) -> Judged,
{
    let status_by_id: BTreeMap<&str, &CaseReport> = report
        .cases()
        .iter()
        .map(|case| (case.case_id.as_str(), case))
        .collect();

    Executor::ALL
        .iter()
        .copied()
        .map(|executor| match missing(executor) {
            Some(reason) => ExecutorReport {
                executor,
                status: ExecutorStatus::Missing {
                    reason: reason.to_owned(),
                },
                failures: Vec::new(),
                yielded: None,
            },
            None => summarize_executor(
                executor,
                executable,
                &status_by_id,
                case_by_id,
                inventory,
                &mut judged,
            ),
        })
        .collect()
}

fn summarize_executor<J>(
    executor: Executor,
    executable: &ExecutableIndex<'_>,
    status_by_id: &BTreeMap<&str, &CaseReport>,
    case_by_id: &BTreeMap<&str, &Case>,
    inventory: &Inventory,
    judged: &mut J,
) -> ExecutorReport
where
    J: FnMut(&Case, Executor) -> Judged,
{
    if executor == Executor::Interpreter {
        let mut counts = ExecutorCounts::default();
        let mut failures = Vec::new();
        for case in executable.executable_cases() {
            let id = case.manifest().id.as_str();
            let result = status_by_id.get(id);
            match result.map(|line| &line.status) {
                Some(CaseStatus::Passed)
                    if result.and_then(|line| line.provided_profile)
                        != executor.profile() =>
                {
                    counts.unavailable += 1;
                    failures.push(ExecutorFailure::from_error(
                        id.to_owned(),
                        executor,
                        Quota::Unbounded,
                        "no interpreterV2 execution for this case".to_owned(),
                    ));
                }
                Some(CaseStatus::Passed) => counts.matched += 1,
                Some(
                    CaseStatus::Failed { reason }
                    | CaseStatus::Unknown { reason }
                    | CaseStatus::Unavailable { reason },
                ) => {
                    match result.map(|line| &line.status) {
                        Some(CaseStatus::Unknown { .. }) => counts.unknown += 1,
                        Some(CaseStatus::Unavailable { .. }) => counts.unavailable += 1,
                        _ => counts.failed += 1,
                    }
                    failures.push(ExecutorFailure::from_error(
                        id.to_owned(),
                        Executor::Interpreter,
                        Quota::Unbounded,
                        reason.clone(),
                    ));
                }
                None => {
                    counts.failed += 1;
                    failures.push(ExecutorFailure::from_error(
                        id.to_owned(),
                        Executor::Interpreter,
                        Quota::Unbounded,
                        "case was not present in the run report".to_owned(),
                    ));
                }
            }
        }
        return ExecutorReport {
            executor,
            status: ExecutorStatus::Available(counts),
            failures,
            yielded: None,
        };
    }

    let mut counts = ExecutorCounts::default();
    let mut failures = Vec::new();
    let first_quota = executor
        .quotas()
        .first()
        .copied()
        .unwrap_or(Quota::Unbounded);
    for row in inventory.rows() {
        let id = row.case.as_str();
        let case = match case_by_id.get(id) {
            Some(case) if executable.is_executable(id) => case,
            found => {
                counts.failed += 1;
                failures.push(ExecutorFailure::from_error(
                    row.case.clone(),
                    executor,
                    first_quota,
                    match found {
                        Some(_) => "inventory row names a case that is not executable",
                        None => "inventory row names a case not in the corpus",
                    }
                    .to_owned(),
                ));
                continue;
            }
        };
        let Some(cell) = row_cell(executor, row) else {
            counts.pending += 1;
            continue;
        };
        match (cell, judged(case, executor)) {
            (Cell::Matched, Judged::Matched) => counts.matched += 1,
            (Cell::Pending { .. }, Judged::Matched) => counts.pending += 1,
            (Cell::Pending { .. }, Judged::Unavailable(_)) => counts.unavailable += 1,
            (Cell::Matched, Judged::Unavailable(reason)) => {
                counts.unavailable += 1;
                failures.push(ExecutorFailure::from_error(
                    row.case.clone(),
                    executor,
                    first_quota,
                    format!(
                        "marked matched, but the executor is unavailable: {reason}"
                    ),
                ));
            }
            (_, Judged::Unknown(failure)) => {
                counts.unknown += 1;
                failures.push(failure);
            }
            (cell, Judged::Failed(mut failure)) => {
                if !cell.is_matched() {
                    let stage = match executor {
                        Executor::Interpreter | Executor::Stepper => "lowering",
                        Executor::Native => "the build or of the run",
                    };
                    failure.reason = format!(
                        "marked pending, but not refused: a failure of {stage}: {}",
                        failure.reason
                    );
                }
                counts.failed += 1;
                failures.push(failure);
            }
        }
    }
    ExecutorReport {
        executor,
        status: ExecutorStatus::Available(counts),
        failures,
        yielded: None,
    }
}

/// What an executor's runs of one case, at every quota it has, amount to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Judged {
    /// Every run agrees with the case's one expectation.
    Matched,
    /// The executor refused the case at every quota, for this reason.
    Unavailable(String),
    /// The executor produced an unknown verdict where another was required.
    Unknown(ExecutorFailure),
    /// A run differs or could not be compared: the first that did.
    Failed(ExecutorFailure),
}

/// Runs `case` on `executor` at each of its quotas through `observer`, and
/// compares each observation with the case's expectation. The inventory has no
/// part in the answer.
pub fn judge<F>(case: &Case, executor: Executor, mut observer: F) -> Judged
where
    F: FnMut(&Case, Executor, Quota) -> Result<Observed, HandlerError>,
{
    let mut ran = false;
    let mut refused: Option<String> = None;
    for &quota in executor.quotas() {
        let failed = |reason| {
            Judged::Failed(ExecutorFailure::from_error(
                case.manifest().id.clone(),
                executor,
                quota,
                reason,
            ))
        };
        match observer(case, executor, quota) {
            Ok(Observed::Observation(observation)) => {
                match compare_observation(case, executor, quota, &observation) {
                    Ok(None) => ran = true,
                    Ok(Some(mismatch)) => {
                        // Classify the verdict without discarding an earlier
                        // difference such as a missing result document.
                        let failure = ExecutorFailure::from_mismatch(
                            case.manifest().id.clone(),
                            mismatch,
                        );
                        return if observation.verdict == Verdict::Unknown
                            && case.manifest().expectations.verdict != Verdict::Unknown
                        {
                            Judged::Unknown(failure)
                        } else {
                            Judged::Failed(failure)
                        };
                    }
                    Err(error) => return failed(error),
                }
            }
            Ok(Observed::Unavailable(reason)) => refused = Some(reason),
            Ok(Observed::Missing(reason)) => {
                return failed(format!("executor missing: {reason}"));
            }
            Err(error) => return failed(format!("observation error: {error}")),
        }
        if let (true, Some(reason)) = (ran, &refused) {
            return failed(format!(
                "the executor ran the case at one quota and refused it at another: \
                 {reason}"
            ));
        }
    }
    match refused {
        Some(reason) => Judged::Unavailable(reason),
        None => Judged::Matched,
    }
}

/// [`judge`], and then the comparison of the two runs of a case that matched
/// with each other ([`compare_quotas`]): 07 "Differential execution", "The
/// observations MUST agree", which holds what no expectation states, such as the
/// dispatches. Answers beside it whether the run at a quota of one yielded.
pub fn judge_quotas<F>(
    case: &Case,
    executor: Executor,
    mut observer: F,
) -> (Judged, bool)
where
    F: FnMut(&Case, Executor, Quota) -> Result<Observed, HandlerError>,
{
    let mut runs = BTreeMap::new();
    let judged = judge(case, executor, |case, executor, quota| {
        let answer = observer(case, executor, quota);
        if let Ok(Observed::Observation(run)) = &answer {
            runs.insert(quota, (**run).clone());
        }
        answer
    });
    let (Judged::Matched, Some(unbounded), Some(one)) =
        (&judged, runs.get(&Quota::Unbounded), runs.get(&Quota::One))
    else {
        return (judged, false);
    };
    if let Some(mismatch) = compare_quotas(executor, unbounded, one) {
        let id = case.manifest().id.clone();
        let failure = ExecutorFailure::from_mismatch(id, mismatch);
        return (Judged::Failed(failure), false);
    }
    (judged, one.turns.is_some_and(|turns| turns.yields > 0))
}

/// The key under which a case of this operation declares the document of its
/// run, and the path it declares, if it does. `None` for an operation whose
/// cases run nothing.
/// Whether `observation` is a trap: verdict `unknown`, no host event, no
/// document, and a trap diagnostic.
fn ended_in_trap(observation: &Observation) -> bool {
    observation.document.is_none()
        && observation.host_event.is_none()
        && observation.verdict == Verdict::Unknown
        && observation.diagnostics.as_ref().is_some_and(|diagnostics| {
            diagnostics.iter().any(|diagnostic| {
                matches!(
                    diagnostic.code(),
                    DiagnosticCode::RuntimeInvalidCheckedProgram
                        | DiagnosticCode::RuntimeInvalidHostValue
                )
            })
        })
}

fn expected_document_spec(case: &Case) -> Option<(&'static str, Option<&str>)> {
    let expect = &case.manifest().expectations;
    match case.manifest().operation {
        ConformanceOperation::WorkspaceRun => {
            Some(("targetRun", expect.target_run.as_deref()))
        }
        ConformanceOperation::Interpret => Some(("result", expect.result.as_deref())),
        ConformanceOperation::WorkspaceTest => {
            Some(("testRun", expect.test_run.as_deref()))
        }
        _ => None,
    }
}

/// Iteratively walks two canonical decoded VIBON documents (already validated
/// and normalized) and returns the first differing field or element and both
/// values.
pub(crate) fn first_difference(expected_text: &str, observed_text: &str) -> Difference {
    first_difference_at("", expected_text, observed_text)
}

/// Iteratively walks two canonical decoded VIBON documents starting at path
/// prefix `root_path` and returns the first differing field or element.
pub(crate) fn first_difference_at(
    root_path: &str,
    expected_text: &str,
    observed_text: &str,
) -> Difference {
    let expected_doc = vibra_syntax::parse_data(None, expected_text.as_bytes());
    let observed_doc = vibra_syntax::parse_data(None, observed_text.as_bytes());

    let (Some(mut left), Some(mut right)) =
        (expected_doc.value(), observed_doc.value())
    else {
        return Difference {
            path: if root_path.is_empty() {
                "$".to_owned()
            } else {
                root_path.to_owned()
            },
            expected: Some(expected_text.to_owned()),
            observed: Some(observed_text.to_owned()),
        };
    };

    let mut path = root_path.to_owned();
    loop {
        match (left.value(), right.value()) {
            (DataValue::Record(left_fields), DataValue::Record(right_fields)) => {
                let left_map: BTreeMap<&str, &DataNode> = left_fields
                    .iter()
                    .map(|field| (field.name(), field.value()))
                    .collect();
                let right_map: BTreeMap<&str, &DataNode> = right_fields
                    .iter()
                    .map(|field| (field.name(), field.value()))
                    .collect();
                // Walk in the canonical field order of `left_fields`, then any
                // extra fields present only in `right_fields`.
                let mut names: Vec<&str> =
                    Vec::with_capacity(left_fields.len() + right_fields.len());
                for field in left_fields {
                    names.push(field.name());
                }
                for field in right_fields {
                    if !left_map.contains_key(field.name()) {
                        names.push(field.name());
                    }
                }

                let mut descended = false;
                for name in names {
                    let next_path = join_field(&path, name);
                    match (left_map.get(name), right_map.get(name)) {
                        (Some(left_val), None) => {
                            return Difference {
                                path: next_path,
                                expected: Some(slice_node(expected_text, left_val)),
                                observed: None,
                            };
                        }
                        (None, Some(right_val)) => {
                            return Difference {
                                path: next_path,
                                expected: None,
                                observed: Some(slice_node(observed_text, right_val)),
                            };
                        }
                        (Some(left_val), Some(right_val))
                            if !left_val.decoded_eq(right_val) =>
                        {
                            path = next_path;
                            left = left_val;
                            right = right_val;
                            descended = true;
                            break;
                        }
                        _ => {}
                    }
                }
                if !descended {
                    return leaf_difference(
                        &path,
                        expected_text,
                        left,
                        observed_text,
                        right,
                    );
                }
            }
            (DataValue::List(left_items), DataValue::List(right_items))
            | (DataValue::Tuple(left_items), DataValue::Tuple(right_items)) => {
                let common = left_items.len().min(right_items.len());
                let mut descended = false;
                for index in 0..common {
                    if let (Some(left_item), Some(right_item)) =
                        (left_items.get(index), right_items.get(index))
                        && !left_item.decoded_eq(right_item)
                    {
                        path = join_index(&path, index);
                        left = left_item;
                        right = right_item;
                        descended = true;
                        break;
                    }
                }
                if descended {
                    continue;
                }
                if let Some(left_item) = left_items.get(common) {
                    return Difference {
                        path: join_index(&path, common),
                        expected: Some(slice_node(expected_text, left_item)),
                        observed: None,
                    };
                }
                if let Some(right_item) = right_items.get(common) {
                    return Difference {
                        path: join_index(&path, common),
                        expected: None,
                        observed: Some(slice_node(observed_text, right_item)),
                    };
                }
                return leaf_difference(
                    &path,
                    expected_text,
                    left,
                    observed_text,
                    right,
                );
            }
            (DataValue::Dict(left_entries), DataValue::Dict(right_entries)) => {
                let mut left_sorted: Vec<(String, &DataNode, &DataNode)> = left_entries
                    .iter()
                    .map(|entry| {
                        (
                            slice_node(expected_text, entry.key()),
                            entry.key(),
                            entry.value(),
                        )
                    })
                    .collect();
                left_sorted.sort_by(|a, b| a.0.cmp(&b.0));

                let mut right_sorted: Vec<(String, &DataNode, &DataNode)> =
                    right_entries
                        .iter()
                        .map(|entry| {
                            (
                                slice_node(observed_text, entry.key()),
                                entry.key(),
                                entry.value(),
                            )
                        })
                        .collect();
                right_sorted.sort_by(|a, b| a.0.cmp(&b.0));

                let mut descended = false;
                for (key_text, left_key, left_val) in &left_sorted {
                    let matched = right_sorted
                        .iter()
                        .find(|(_, right_key, _)| left_key.decoded_eq(right_key));
                    let next_path = join_key(&path, key_text);
                    match matched {
                        None => {
                            return Difference {
                                path: next_path,
                                expected: Some(slice_node(expected_text, left_val)),
                                observed: None,
                            };
                        }
                        Some((_, _, right_val)) if !left_val.decoded_eq(right_val) => {
                            path = next_path;
                            left = left_val;
                            right = right_val;
                            descended = true;
                            break;
                        }
                        Some(_) => {}
                    }
                }
                if descended {
                    continue;
                }
                for (key_text, right_key, right_val) in &right_sorted {
                    let matched = left_sorted
                        .iter()
                        .any(|(_, left_key, _)| left_key.decoded_eq(right_key));
                    if !matched {
                        return Difference {
                            path: join_key(&path, key_text),
                            expected: None,
                            observed: Some(slice_node(observed_text, right_val)),
                        };
                    }
                }
                return leaf_difference(
                    &path,
                    expected_text,
                    left,
                    observed_text,
                    right,
                );
            }
            _ => {
                return leaf_difference(
                    &path,
                    expected_text,
                    left,
                    observed_text,
                    right,
                );
            }
        }
    }
}

fn leaf_difference(
    path: &str,
    expected_text: &str,
    left: &DataNode,
    observed_text: &str,
    right: &DataNode,
) -> Difference {
    Difference {
        path: if path.is_empty() {
            "$".to_owned()
        } else {
            path.to_owned()
        },
        expected: Some(slice_node(expected_text, left)),
        observed: Some(slice_node(observed_text, right)),
    }
}

fn slice_node(text: &str, node: &DataNode) -> String {
    let span = node.span();
    text.get(span.start()..span.end())
        .unwrap_or(text)
        .to_owned()
}

fn join_field(base: &str, field: &str) -> String {
    if base.is_empty() {
        field.to_owned()
    } else {
        format!("{base}.{field}")
    }
}

fn join_index(base: &str, index: usize) -> String {
    format!("{base}[{index}]")
}

fn join_key(base: &str, key: &str) -> String {
    format!("{base}[{key}]")
}
