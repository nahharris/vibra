//! Differential execution harness over the conformance corpus.
//!
//! `docs/spec/07-diagnostics-and-conformance.md`, "Differential execution":
//! executable cases are compared across [`Executor::ALL`] using the runner's
//! single observation comparison ([`crate::runner::same_observation`]). A
//! mismatch names the executor, the quota, and the path of the first field
//! that differs. Expected results are never produced from executor output.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use vibra_syntax::{DataNode, DataValue};

use crate::corpus::{Case, Corpus};
use crate::interpret::InterpretHandler;
use crate::parity::{Cell, Inventory, is_executable_case};
use crate::profile::{ConformanceOperation, HandlerError, ProfileHandler};
use crate::runner::{
    CaseStatus, RunReport, same_observation, without_failure_messages,
};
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

/// What an executor answered for one case at one quota.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Observed {
    /// The executor produced an observation document.
    Document(String),
    /// The executor refused the program (for example, an operation or form it
    /// does not support).
    Unavailable(String),
    /// The executor does not exist in this build or on this platform.
    Missing(String),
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

/// One executor's line in the conformance runner's summary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecutorReport {
    /// The executor.
    pub executor: Executor,
    /// Its counts, or why it is missing.
    pub status: ExecutorStatus,
}

impl ExecutorReport {
    /// Whether this executor reported any failed match.
    #[must_use]
    pub const fn has_failures(&self) -> bool {
        matches!(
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

/// Runs `case` on `executor` at `quota` and returns its observation document,
/// unavailability reason, or missing-executor reason.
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
            let observation = WorkspaceRunHandler.run(case)?;
            match observation.target_run {
                Some(document) => Ok(Observed::Document(document)),
                None => Err(HandlerError::new(format!(
                    "workspaceRun case `{}` produced no targetRun document",
                    case.manifest().id
                ))),
            }
        }
        ConformanceOperation::Interpret => {
            let observation = InterpretHandler.run(case)?;
            match observation.result {
                Some(document) => Ok(Observed::Document(document)),
                None => Err(HandlerError::new(format!(
                    "interpret case `{}` produced no result document",
                    case.manifest().id
                ))),
            }
        }
        ConformanceOperation::WorkspaceTest => {
            let observation = WorkspaceTestHandler.run(case)?;
            match observation.test_run {
                Some(document) => Ok(Observed::Document(document)),
                None => Err(HandlerError::new(format!(
                    "workspaceTest case `{}` produced no testRun document",
                    case.manifest().id
                ))),
            }
        }
        operation => Ok(Observed::Unavailable(format!(
            "operation `{operation}` is not executable"
        ))),
    }
}

/// Compares `expected` and `observed` through [`same_observation`].
///
/// Returns `Ok(None)` when the two documents agree as decoded values once
/// each `failure.message` is projected away, and `Ok(Some(difference))` with
/// the path of the first differing field and both values when they do not.
///
/// # Errors
///
/// Returns an error message when either document is not valid VIBON.
pub fn compare(expected: &str, observed: &str) -> Result<Option<Difference>, String> {
    if same_observation(None, expected.as_bytes(), observed)? {
        return Ok(None);
    }
    Ok(Some(first_difference(expected, observed)))
}

/// Compares `expected` and `observed` for `executor` at `quota`, naming the
/// executor, quota, and first difference on a mismatch.
///
/// # Errors
///
/// Returns an error message when either document is not valid VIBON.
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

/// Produces one [`ExecutorReport`] per element of [`Executor::ALL`], in order.
#[must_use]
pub fn executor_reports(
    corpus: &Corpus,
    report: &RunReport,
    inventory: &Inventory,
) -> Vec<ExecutorReport> {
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
    let probe = corpus.cases().iter().find(|case| is_executable_case(case));

    Executor::ALL
        .iter()
        .copied()
        .map(|executor| {
            let status = summarize_executor(
                executor,
                corpus,
                &status_by_id,
                &case_by_id,
                probe,
                inventory,
            );
            ExecutorReport { executor, status }
        })
        .collect()
}

fn summarize_executor(
    executor: Executor,
    corpus: &Corpus,
    status_by_id: &BTreeMap<&str, &CaseStatus>,
    case_by_id: &BTreeMap<&str, &Case>,
    probe: Option<&Case>,
    inventory: &Inventory,
) -> ExecutorStatus {
    if executor == Executor::Interpreter {
        let mut counts = ExecutorCounts::default();
        for case in corpus
            .cases()
            .iter()
            .filter(|case| is_executable_case(case))
        {
            match status_by_id.get(case.manifest().id.as_str()) {
                Some(CaseStatus::Passed) => counts.matched += 1,
                _ => counts.failed += 1,
            }
        }
        return ExecutorStatus::Available(counts);
    }

    if let Some(case) = probe {
        let quota = executor
            .quotas()
            .first()
            .copied()
            .unwrap_or(Quota::Unbounded);
        if let Ok(Observed::Missing(reason)) = observe(case, executor, quota) {
            return ExecutorStatus::Missing { reason };
        }
    } else if let Some(reason) = missing_reason(executor) {
        return ExecutorStatus::Missing {
            reason: reason.to_owned(),
        };
    }

    let mut counts = ExecutorCounts::default();
    for row in inventory.rows() {
        let cell = match executor {
            Executor::Stepper => Some(&row.stepper),
            Executor::Native => row.host_native_cell(),
            Executor::Interpreter => None,
        };
        match cell {
            Some(Cell::Pending { .. }) => counts.pending += 1,
            Some(Cell::Matched) => {
                let Some(case) = case_by_id.get(row.case.as_str()) else {
                    counts.failed += 1;
                    continue;
                };
                if matches_at_all_quotas(case, executor) {
                    counts.matched += 1;
                } else {
                    counts.failed += 1;
                }
            }
            None => counts.pending += 1,
        }
    }
    ExecutorStatus::Available(counts)
}

fn matches_at_all_quotas(case: &Case, executor: Executor) -> bool {
    let Some(expected_path) = expected_document_path(case) else {
        return false;
    };
    let Ok(expected) = case.read_file(expected_path) else {
        return false;
    };
    for &quota in executor.quotas() {
        match observe(case, executor, quota) {
            Ok(Observed::Document(document)) => {
                if !matches!(compare(&expected, &document), Ok(None)) {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

fn expected_document_path(case: &Case) -> Option<&str> {
    let expect = &case.manifest().expectations;
    match case.manifest().operation {
        ConformanceOperation::WorkspaceRun => expect.target_run.as_deref(),
        ConformanceOperation::Interpret => expect.result.as_deref(),
        ConformanceOperation::WorkspaceTest => expect.test_run.as_deref(),
        _ => None,
    }
}

/// Iteratively walks two decoded VIBON documents (already known to differ
/// after `failure.message` projection) and returns the first differing field
/// or element and both values.
fn first_difference(expected: &str, observed: &str) -> Difference {
    let expected_bytes = without_failure_messages(expected.as_bytes());
    let observed_bytes = without_failure_messages(observed.as_bytes());
    let expected_text = String::from_utf8_lossy(&expected_bytes);
    let observed_text = String::from_utf8_lossy(&observed_bytes);
    let expected_doc = vibra_syntax::parse_data(None, expected_text.as_bytes());
    let observed_doc = vibra_syntax::parse_data(None, observed_text.as_bytes());

    let (Some(mut left), Some(mut right)) =
        (expected_doc.value(), observed_doc.value())
    else {
        return Difference {
            path: "$".to_owned(),
            expected: Some(expected.to_owned()),
            observed: Some(observed.to_owned()),
        };
    };

    let mut path = String::new();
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
                let mut names = BTreeSet::new();
                names.extend(left_map.keys().copied());
                names.extend(right_map.keys().copied());

                let mut descended = false;
                for name in names {
                    let next_path = join_field(&path, name);
                    match (left_map.get(name), right_map.get(name)) {
                        (Some(left_val), None) => {
                            return Difference {
                                path: next_path,
                                expected: Some(slice_node(&expected_text, left_val)),
                                observed: None,
                            };
                        }
                        (None, Some(right_val)) => {
                            return Difference {
                                path: next_path,
                                expected: None,
                                observed: Some(slice_node(&observed_text, right_val)),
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
                        &expected_text,
                        left,
                        &observed_text,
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
                        expected: Some(slice_node(&expected_text, left_item)),
                        observed: None,
                    };
                }
                if let Some(right_item) = right_items.get(common) {
                    return Difference {
                        path: join_index(&path, common),
                        expected: None,
                        observed: Some(slice_node(&observed_text, right_item)),
                    };
                }
                return leaf_difference(
                    &path,
                    &expected_text,
                    left,
                    &observed_text,
                    right,
                );
            }
            (DataValue::Dict(left_entries), DataValue::Dict(right_entries)) => {
                let mut left_sorted: Vec<(String, &DataNode, &DataNode)> = left_entries
                    .iter()
                    .map(|entry| {
                        (
                            slice_node(&expected_text, entry.key()),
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
                                slice_node(&observed_text, entry.key()),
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
                                expected: Some(slice_node(&expected_text, left_val)),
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
                            observed: Some(slice_node(&observed_text, right_val)),
                        };
                    }
                }
                return leaf_difference(
                    &path,
                    &expected_text,
                    left,
                    &observed_text,
                    right,
                );
            }
            _ => {
                return leaf_difference(
                    &path,
                    &expected_text,
                    left,
                    &observed_text,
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
