//! Differential execution harness over the conformance corpus.
//!
//! `docs/spec/07-diagnostics-and-conformance.md`, "Differential execution":
//! executable cases are compared across [`Executor::ALL`] using the runner's
//! single observation comparison ([`crate::runner::same_observation`]). A
//! mismatch names the executor, the quota, and the path of the first field
//! that differs. Expected results are never produced from executor output.

use std::collections::BTreeMap;
use std::fmt;

use vibra_diagnostics::{Diagnostic, DiagnosticCode};
use vibra_host::launch::decode_target_run;
use vibra_syntax::{DataNode, DataValue};

use crate::corpus::{Case, Corpus};
use crate::interpret::InterpretHandler;
use crate::manifest::Verdict;
use crate::observation;
use crate::parity::{Cell, ExecutableIndex, Inventory};
use crate::profile::{
    CaseObservation, ConformanceOperation, HandlerError, ProfileHandler,
};
use crate::runner::{CaseStatus, RunReport, same_document, same_observation};
use crate::workspace_run::WorkspaceRunHandler;
use crate::workspace_test::WorkspaceTestHandler;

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

    /// The spelling used in mismatch diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unbounded => "unbounded",
            Self::One => "one",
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
    /// Every diagnostic emitted during the run.
    pub diagnostics: Vec<Diagnostic>,
    /// The observation document (`targetRun`, `result`, or `testRun`), when
    /// the run produced one.
    pub document: Option<String>,
}

impl Observation {
    fn from_case_observation(
        observation: CaseObservation,
        document: Option<String>,
    ) -> Self {
        Self {
            verdict: observation.verdict,
            host_event: observation.host_event,
            diagnostics: observation.diagnostics,
            document,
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

/// The counts of one available executor over the executable cases.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExecutorCounts {
    /// Executable cases that matched their expectation.
    pub matched: usize,
    /// Executable cases still marked pending for this executor.
    pub pending: usize,
    /// Executable cases that failed to match.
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
    fn from_mismatch(case_id: String, mismatch: Mismatch) -> Self {
        let reason = format!("first difference at {}", mismatch.difference);
        Self {
            case_id,
            executor: mismatch.executor,
            quota: mismatch.quota,
            difference: Some(mismatch.difference),
            reason,
        }
    }

    fn from_error(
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
}

impl ExecutorReport {
    /// Whether this executor reported any failed match.
    #[must_use]
    pub fn has_failures(&self) -> bool {
        !self.failures.is_empty()
            || matches!(
                self.status,
                ExecutorStatus::Available(ExecutorCounts { failed, .. }) if failed > 0
            )
    }
}

impl fmt::Display for ExecutorReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.status {
            ExecutorStatus::Available(counts) => write!(
                formatter,
                "{}: {} matched, {} pending, {} failed",
                self.executor, counts.matched, counts.pending, counts.failed
            ),
            ExecutorStatus::Missing { reason } => {
                write!(formatter, "{}: missing ({reason})", self.executor)
            }
        }
    }
}

/// Why an executor is missing in this build, if it is.
const fn missing_reason(executor: Executor) -> Option<&'static str> {
    match executor {
        Executor::Interpreter => None,
        Executor::Stepper => Some("the execution-IR stepper is not available"),
        Executor::Native => Some("the native executable driver is not available"),
    }
}

/// Runs `case` on `executor` at `quota` and returns its observation (verdict,
/// host event, diagnostics, and optional document), unavailability reason, or
/// missing-executor reason.
///
/// The interpreter runs the case under its world once and ignores `quota`,
/// because it has no scheduler. This function never modifies any file under
/// the corpus root.
///
/// # Errors
///
/// Returns [`HandlerError`] when loading the case's inputs or running its
/// interpreter handler fails unexpectedly.
pub fn observe(
    case: &Case,
    executor: Executor,
    _quota: Quota,
) -> Result<Observed, HandlerError> {
    if let Some(reason) = missing_reason(executor) {
        return Ok(Observed::Missing(reason.to_owned()));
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
///
/// Returns `Ok(None)` when every declared expectation matches, and
/// `Ok(Some(mismatch))` naming `executor`, `quota`, and the first differing
/// field when any declared expectation disagrees.
///
/// # Errors
///
/// Returns an error message when reading a declared snapshot file fails or
/// when a compared document is invalid under its schema or VIBON grammar.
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
    if expected.diagnostics.len() != observation.diagnostics.len() {
        return mismatch(Difference {
            path: "diagnostics.len".to_owned(),
            expected: Some(expected.diagnostics.len().to_string()),
            observed: Some(observation.diagnostics.len().to_string()),
        });
    }
    for (index, (exp, act)) in expected
        .diagnostics
        .iter()
        .zip(&observation.diagnostics)
        .enumerate()
    {
        if exp.code != act.code() {
            return mismatch(Difference {
                path: format!("diagnostics[{index}].code"),
                expected: Some(exp.code.to_string()),
                observed: Some(act.code().to_string()),
            });
        }
        if exp.level != act.level() {
            return mismatch(Difference {
                path: format!("diagnostics[{index}].level"),
                expected: Some(exp.level.to_string()),
                observed: Some(act.level().to_string()),
            });
        }
        if exp.source_id.is_some() && exp.source_id.as_deref() != act.source_id() {
            return mismatch(Difference {
                path: format!("diagnostics[{index}].source"),
                expected: exp.source_id.clone(),
                observed: act.source_id().map(str::to_owned),
            });
        }
        if exp.primary_span != act.primary_span() {
            return mismatch(Difference {
                path: format!("diagnostics[{index}].span"),
                expected: Some(format!("{:?}", exp.primary_span)),
                observed: Some(format!("{:?}", act.primary_span())),
            });
        }
        if exp.related.len() != act.related().len() {
            return mismatch(Difference {
                path: format!("diagnostics[{index}].related.len"),
                expected: Some(exp.related.len().to_string()),
                observed: Some(act.related().len().to_string()),
            });
        }
        for (rel_index, (exp_rel, act_rel)) in
            exp.related.iter().zip(act.related()).enumerate()
        {
            if exp_rel.span != act_rel.span {
                return mismatch(Difference {
                    path: format!("diagnostics[{index}].related[{rel_index}].span"),
                    expected: Some(format!("{:?}", exp_rel.span)),
                    observed: Some(format!("{:?}", act_rel.span)),
                });
            }
            if exp_rel.source_id.is_some() && exp_rel.source_id != act_rel.source_id {
                return mismatch(Difference {
                    path: format!("diagnostics[{index}].related[{rel_index}].source"),
                    expected: exp_rel.source_id.clone(),
                    observed: act_rel.source_id.clone(),
                });
            }
        }
        if !exp.notes.is_empty() && exp.notes != act.notes() {
            return mismatch(Difference {
                path: format!("diagnostics[{index}].notes"),
                expected: Some(format!("{:?}", exp.notes)),
                observed: Some(format!("{:?}", act.notes())),
            });
        }
        if let Some(fixes) = &exp.fixes {
            if fixes.len() != act.fixes().len() {
                return mismatch(Difference {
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
                    return mismatch(Difference {
                        path: format!("diagnostics[{index}].fixes[{fix_index}]"),
                        expected: Some(format!("{exp_fix:?}")),
                        observed: Some(format!("{act_fix:?}")),
                    });
                }
            }
        }
    }

    if let Some((key, path)) = expected_document_spec(case) {
        let snapshot = case.read_bytes(path).map_err(|error| {
            format!("{key} snapshot `{path}` cannot be read: {error}")
        })?;
        let Some(actual) = observation.document.as_deref() else {
            return mismatch(Difference {
                path: key.to_owned(),
                expected: Some(format!("<{key} document `{path}`>")),
                observed: None,
            });
        };
        let difference = match key {
            "targetRun" => compare_with_path(Some(path), &snapshot, actual)?,
            _ => {
                if same_document(path, &snapshot, actual)? {
                    None
                } else {
                    let expected_text = String::from_utf8_lossy(&snapshot);
                    Some(first_difference(&expected_text, actual))
                }
            }
        };
        if let Some(difference) = difference {
            return mismatch(difference);
        }
    }

    Ok(None)
}

/// Produces one [`ExecutorReport`] per element of [`Executor::ALL`], in order.
#[must_use]
pub fn executor_reports(
    corpus: &Corpus,
    report: &RunReport,
    inventory: &Inventory,
) -> Vec<ExecutorReport> {
    executor_reports_with(corpus, report, inventory, observe)
}

/// Produces one [`ExecutorReport`] per element of [`Executor::ALL`], using
/// `observer` to drive non-interpreter executors.
#[must_use]
pub fn executor_reports_with<F>(
    corpus: &Corpus,
    report: &RunReport,
    inventory: &Inventory,
    mut observer: F,
) -> Vec<ExecutorReport>
where
    F: FnMut(&Case, Executor, Quota) -> Result<Observed, HandlerError>,
{
    let status_by_id: BTreeMap<&str, &CaseStatus> = report
        .cases()
        .iter()
        .map(|case| (case.case_id.as_str(), &case.status))
        .collect();
    let case_by_id: BTreeMap<&str, &Case> = corpus
        .cases()
        .iter()
        .map(|case| (case.manifest().id.as_str(), case))
        .collect();
    let executable = ExecutableIndex::from_corpus(corpus);
    let probe = executable.executable_cases().next();

    Executor::ALL
        .iter()
        .copied()
        .map(|executor| {
            summarize_executor(
                executor,
                &executable,
                &status_by_id,
                &case_by_id,
                probe,
                inventory,
                &mut observer,
            )
        })
        .collect()
}

fn summarize_executor<F>(
    executor: Executor,
    executable: &ExecutableIndex<'_>,
    status_by_id: &BTreeMap<&str, &CaseStatus>,
    case_by_id: &BTreeMap<&str, &Case>,
    probe: Option<&Case>,
    inventory: &Inventory,
    observer: &mut F,
) -> ExecutorReport
where
    F: FnMut(&Case, Executor, Quota) -> Result<Observed, HandlerError>,
{
    if executor == Executor::Interpreter {
        let mut counts = ExecutorCounts::default();
        let mut failures = Vec::new();
        for case in executable.executable_cases() {
            let id = case.manifest().id.as_str();
            match status_by_id.get(id) {
                Some(CaseStatus::Passed) => counts.matched += 1,
                Some(
                    CaseStatus::Failed { reason }
                    | CaseStatus::Unknown { reason }
                    | CaseStatus::Unavailable { reason },
                ) => {
                    counts.failed += 1;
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
        };
    }

    if let Some(case) = probe {
        let quota = executor
            .quotas()
            .first()
            .copied()
            .unwrap_or(Quota::Unbounded);
        if let Ok(Observed::Missing(reason)) = observer(case, executor, quota) {
            return ExecutorReport {
                executor,
                status: ExecutorStatus::Missing { reason },
                failures: Vec::new(),
            };
        }
    } else if let Some(reason) = missing_reason(executor) {
        return ExecutorReport {
            executor,
            status: ExecutorStatus::Missing {
                reason: reason.to_owned(),
            },
            failures: Vec::new(),
        };
    }

    let mut counts = ExecutorCounts::default();
    let mut failures = Vec::new();
    for row in inventory.rows() {
        let cell = match executor {
            Executor::Stepper => Some(&row.stepper),
            Executor::Native => row.host_native_cell(),
            Executor::Interpreter => None,
        };
        match cell {
            Some(Cell::Pending { .. }) | None => counts.pending += 1,
            Some(Cell::Matched) => {
                let Some(case) = case_by_id.get(row.case.as_str()) else {
                    counts.failed += 1;
                    failures.push(ExecutorFailure::from_error(
                        row.case.clone(),
                        executor,
                        executor
                            .quotas()
                            .first()
                            .copied()
                            .unwrap_or(Quota::Unbounded),
                        "inventory row names a case not in the corpus".to_owned(),
                    ));
                    continue;
                };
                match check_case_at_all_quotas(case, executor, observer) {
                    None => counts.matched += 1,
                    Some(failure) => {
                        counts.failed += 1;
                        failures.push(failure);
                    }
                }
            }
        }
    }
    ExecutorReport {
        executor,
        status: ExecutorStatus::Available(counts),
        failures,
    }
}

fn check_case_at_all_quotas<F>(
    case: &Case,
    executor: Executor,
    observer: &mut F,
) -> Option<ExecutorFailure>
where
    F: FnMut(&Case, Executor, Quota) -> Result<Observed, HandlerError>,
{
    let case_id = case.manifest().id.clone();
    for &quota in executor.quotas() {
        match observer(case, executor, quota) {
            Ok(Observed::Observation(observation)) => {
                match compare_observation(case, executor, quota, &observation) {
                    Ok(None) => {}
                    Ok(Some(mismatch)) => {
                        return Some(ExecutorFailure::from_mismatch(case_id, mismatch));
                    }
                    Err(error) => {
                        return Some(ExecutorFailure::from_error(
                            case_id, executor, quota, error,
                        ));
                    }
                }
            }
            Ok(Observed::Unavailable(reason)) => {
                return Some(ExecutorFailure::from_error(
                    case_id,
                    executor,
                    quota,
                    format!("executor unavailable: {reason}"),
                ));
            }
            Ok(Observed::Missing(reason)) => {
                return Some(ExecutorFailure::from_error(
                    case_id,
                    executor,
                    quota,
                    format!("executor missing: {reason}"),
                ));
            }
            Err(error) => {
                return Some(ExecutorFailure::from_error(
                    case_id,
                    executor,
                    quota,
                    format!("observation error: {error}"),
                ));
            }
        }
    }
    None
}

fn expected_document_spec(case: &Case) -> Option<(&'static str, &str)> {
    let expect = &case.manifest().expectations;
    match case.manifest().operation {
        ConformanceOperation::WorkspaceRun => {
            expect.target_run.as_deref().map(|path| ("targetRun", path))
        }
        ConformanceOperation::Interpret => {
            expect.result.as_deref().map(|path| ("result", path))
        }
        ConformanceOperation::WorkspaceTest => {
            expect.test_run.as_deref().map(|path| ("testRun", path))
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
