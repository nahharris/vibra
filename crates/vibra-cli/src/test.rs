//! `vibra test [TEST]`.
//!
//! `docs/spec/05-tooling.md`, "Tests and selection", "Versioned envelope and
//! results", and "Command payloads", are the authority; the work is the
//! workspace engine's [`run_tests`].
//!
//! 1. A selector is read before anything else: one that is not well formed
//!    is invalid input, with no snapshot and no diagnostics.
//! 2. Project, source-graph, and required parse errors come first, with zero
//!    counts and no items.
//! 3. A well-formed selector that names no module or no test is invalid
//!    input.
//! 4. Every selected test is checked, then each runs under the published
//!    memory budget, [`MEMORY_BUDGET`], and the published reduction budget
//!    of one item, [`WORK_BUDGET`]. The suite result is the engine's:
//!    static errors make every item `@test.invalid`, and otherwise the
//!    precedence is trap, operational exhaustion, unavailable, test failed,
//!    ok.
//! 5. A diagnostic appears once in the envelope, sorted by source, start,
//!    end, and registry order, and its code is attributed to every item it
//!    affects: every error to every item of an invalid selection, and to an
//!    item the diagnostic of its own ending (its `@tool.unavailable`, its
//!    `@test.conflictingFixture`, its trap, its exhaustion, or its
//!    observation error).
//! 6. Memory exhaustion is the host event `@runtime.memoryExhausted` on its
//!    item, and a reached work limit the tool limit `@tool.limitExceeded`
//!    with no location: the item is `@test.exhausted`, the limit `memory` or
//!    `testReductions` is reached, in the order the items reached them,
//!    after the limits checking reached, and the observation is incomplete.
//!    Neither is a trap.
//! 7. The payload's `approvals` states every approval the envelope states,
//!    with how the run's selection relates to the approved one.

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_schema::{
    ApprovalState as StateAtom, AuditEvent, CommandOutcome, ObservationError,
    ObservationErrorCode, Payload, Status, TestApprovalRecord, TestFailure,
    TestFailureKind, TestItem as ItemRecord, TestPayload, TestResult, TestSelection,
    TrapRecord,
};
use vibra_workspace::approval::{ApprovalStatus, SelectionRelation, TestApproval};
use vibra_workspace::{
    AuditTrace, FailureKind, Limit, SourceOrigin, SuiteResult, TestAssertionFailure,
    TestOutcome, TestSelector, WORK_BUDGET, observation_type, run_tests,
};

use crate::args::Invocation;
use crate::refusal;
use crate::render::{
    Response, approval_records, origin_json, reach, span_document, status_for,
};
use crate::run::MEMORY_BUDGET;

/// The name `limits.reached` gives the memory limit.
pub const MEMORY_LIMIT: &str = "memory";

/// The name `limits.reached` gives the reduction limit of one test item.
pub const TEST_REDUCTIONS_LIMIT: &str = "testReductions";

/// Whether this tool supports the command: the inventory reads it.
pub const SUPPORTED: bool = true;

/// The response to a well-formed `test` line.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    let selector = match invocation.operands.first() {
        None => None,
        Some(operand) => match operand.to_str().map(TestSelector::parse) {
            Some(Ok(selector)) => Some(selector),
            Some(Err(invalid)) => return refusal(format, name, &invalid),
            None => {
                return refusal(
                    format,
                    name,
                    &format!("`{}` is not a test selector", operand.to_string_lossy()),
                );
            }
        },
    };
    let capture = crate::check::capture(invocation);
    let mut response = Response::captured(format, name.clone(), &capture);
    let Some(snapshot) = capture.snapshot() else {
        finish(
            &mut response,
            SuiteResult::Diagnostics,
            Vec::new(),
            Vec::new(),
            &crate::check::capture_faults(invocation, &capture),
            Vec::new(),
        );
        reach(&mut response, capture.limits_reached());
        return response;
    };
    let run = match run_tests(
        snapshot,
        selector.as_ref(),
        MEMORY_BUDGET,
        &invocation.expectations(),
    ) {
        Ok(run) => run,
        Err(invalid) => return refusal(format, name, &invalid),
    };
    let items = run
        .items()
        .iter()
        .map(|item| (item.selector().to_string(), item.outcome().clone()))
        .collect::<Vec<_>>();
    let traces = run
        .items()
        .iter()
        .map(|item| audit_events(item.trace(), &response))
        .collect::<Vec<_>>();
    let exhausted = item_limits(&items);
    finish(
        &mut response,
        run.result(),
        items,
        traces,
        run.diagnostics(),
        run.approvals().iter().map(approval_entry).collect(),
    );
    reach(&mut response, run.limits_reached().to_vec());
    reach(&mut response, exhausted);
    let states = run
        .approvals()
        .iter()
        .map(|tested| tested.approval.clone())
        .collect::<Vec<_>>();
    response.approvals = approval_records(&states);
    response
}

/// The name `limits.reached` gives the budget an item exhausted.
const fn limit_name(limit: Limit) -> &'static str {
    match limit {
        Limit::Memory => MEMORY_LIMIT,
        Limit::Reductions => TEST_REDUCTIONS_LIMIT,
    }
}

/// The limits the items reached, each once, in the order of reaching: the
/// items run one after another in discovery order.
fn item_limits(items: &[(String, TestOutcome)]) -> Vec<String> {
    let mut reached: Vec<String> = Vec::new();
    for (_, outcome) in items {
        if let TestOutcome::Exhausted(limit) = outcome {
            let name = limit_name(*limit);
            if !reached.iter().any(|known| known == name) {
                reached.push(name.to_owned());
            }
        }
    }
    reached
}

/// The payload entry of one approval as the run states it.
fn approval_entry(tested: &TestApproval) -> TestApprovalRecord {
    TestApprovalRecord {
        target: tested.approval.target.clone(),
        identity: tested.approval.identity.clone(),
        state: match tested.approval.state {
            ApprovalStatus::Current => StateAtom::Current,
            ApprovalStatus::Stale => StateAtom::Stale,
            ApprovalStatus::Unchecked => StateAtom::Unchecked,
        },
        selection: match tested.selection {
            SelectionRelation::Equal => TestSelection::Equal,
            SelectionRelation::Covers => TestSelection::Covers,
            SelectionRelation::Part => TestSelection::Part,
            SelectionRelation::Other => TestSelection::Other,
        },
    }
}

/// The command result of a suite result.
const fn command_outcome(result: SuiteResult) -> CommandOutcome {
    match result {
        SuiteResult::Ok => CommandOutcome::Ok,
        SuiteResult::Diagnostics => CommandOutcome::Diagnostics,
        SuiteResult::TestFailed => CommandOutcome::TestFailed,
        SuiteResult::OperationalFailure => CommandOutcome::OperationalFailure,
        SuiteResult::Unavailable => CommandOutcome::Unavailable,
        SuiteResult::Trap => CommandOutcome::Trap,
    }
}

/// The `@test.*` result of an outcome.
const fn test_result(outcome: &TestOutcome) -> TestResult {
    match outcome {
        TestOutcome::Passed => TestResult::Passed,
        TestOutcome::AssertionFailed(_) => TestResult::AssertionFailed,
        TestOutcome::Trap { .. } => TestResult::Trap,
        TestOutcome::Invalid(_) => TestResult::Invalid,
        TestOutcome::Unavailable(_) => TestResult::Unavailable,
        TestOutcome::Exhausted(_) => TestResult::Exhausted,
    }
}

/// The status an item reports: the status of the command result its ending
/// corresponds to.
const fn item_status(outcome: &TestOutcome) -> Status {
    status_for(match outcome {
        TestOutcome::Passed => CommandOutcome::Ok,
        TestOutcome::AssertionFailed(_) => CommandOutcome::TestFailed,
        TestOutcome::Trap { .. } => CommandOutcome::Trap,
        TestOutcome::Invalid(_) => CommandOutcome::Diagnostics,
        TestOutcome::Unavailable(_) => CommandOutcome::Unavailable,
        TestOutcome::Exhausted(_) => CommandOutcome::OperationalFailure,
    })
}

/// The diagnostic of how one test ended, when its ending has one.
fn ending_diagnostic(outcome: &TestOutcome) -> Option<Diagnostic> {
    match outcome {
        TestOutcome::Trap { trap, origin } => {
            let message = "a defect trap ended the test";
            Some(match origin {
                Some(origin) => Diagnostic::new(trap.code(), origin.span(), message)
                    .with_source_id(origin.source_id()),
                None => Diagnostic::new(trap.code(), ByteSpan::empty_at(0), message),
            })
        }
        TestOutcome::Exhausted(Limit::Memory) => Some(Diagnostic::new(
            DiagnosticCode::RuntimeMemoryExhausted,
            ByteSpan::empty_at(0),
            format!(
                "the memory budget of {} bytes is exhausted",
                MEMORY_BUDGET.bytes
            ),
        )),
        TestOutcome::Exhausted(Limit::Reductions) => Some(Diagnostic::new(
            DiagnosticCode::ToolLimitExceeded,
            ByteSpan::empty_at(0),
            format!("the limit of {WORK_BUDGET} reductions of a test item is reached"),
        )),
        TestOutcome::Unavailable(diagnostic)
        | TestOutcome::Invalid(Some(diagnostic)) => Some(diagnostic.clone()),
        TestOutcome::AssertionFailed(failure) => match &failure.kind {
            FailureKind::Observation { code, .. } => Some(
                Diagnostic::new(
                    *code,
                    failure.origin.span(),
                    format!("an operand of `{}` cannot be observed", failure.assertion),
                )
                .with_source_id(failure.origin.source_id()),
            ),
            FailureKind::Assertion => None,
        },
        TestOutcome::Passed | TestOutcome::Invalid(None) => None,
    }
}

/// The order of the envelope: source, primary start and end, registry order.
fn sort_key(diagnostic: &Diagnostic) -> (Option<&str>, usize, usize, DiagnosticCode) {
    let span = diagnostic.primary_span();
    (
        diagnostic.source_id(),
        span.start(),
        span.end(),
        diagnostic.code(),
    )
}

fn count(items: usize) -> u64 {
    u64::try_from(items).unwrap_or(u64::MAX)
}

/// Fills `response` with the suite result `result`, the payload of `items`
/// and `approvals`, and every diagnostic once.
fn finish(
    response: &mut Response,
    result: SuiteResult,
    items: Vec<(String, TestOutcome)>,
    traces: Vec<Vec<AuditEvent>>,
    diagnostics: &[Diagnostic],
    approvals: Vec<TestApprovalRecord>,
) {
    let mut envelope = diagnostics.to_vec();
    let mut attributed = Vec::with_capacity(items.len());
    for (_, outcome) in &items {
        let ending = ending_diagnostic(outcome);
        if let Some(diagnostic) = &ending
            && !envelope.contains(diagnostic)
        {
            envelope.push(diagnostic.clone());
        }
        attributed.push(match outcome {
            TestOutcome::Invalid(None) => diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.is_error())
                .cloned()
                .collect(),
            _ => ending.into_iter().collect::<Vec<_>>(),
        });
    }
    envelope.sort_by(|left, right| sort_key(left).cmp(&sort_key(right)));
    let tests = items
        .into_iter()
        .zip(attributed)
        .zip(traces)
        .map(|(((name, outcome), attributed), audit_trace)| ItemRecord {
            name,
            result: test_result(&outcome),
            failure: match &outcome {
                TestOutcome::AssertionFailed(failure) => {
                    Some(failure_record(failure, response))
                }
                _ => None,
            },
            trap: match &outcome {
                TestOutcome::Trap { trap, origin } => Some(TrapRecord {
                    trap_code: trap.code().as_atom().to_owned(),
                    origin: origin.as_ref().map(|origin| {
                        span_document(response, origin.source_id(), origin.span())
                    }),
                }),
                _ => None,
            },
            audit_trace,
            diagnostics: envelope
                .iter()
                .filter(|diagnostic| attributed.contains(diagnostic))
                .map(|diagnostic| diagnostic.code().as_atom().to_owned())
                .collect(),
            status: item_status(&outcome),
        })
        .collect::<Vec<_>>();
    let selected = tests.len();
    let passed = tests
        .iter()
        .filter(|item| item.result == TestResult::Passed)
        .count();
    response.result = command_outcome(result);
    response.status = status_for(response.result);
    response.diagnostics = envelope;
    response.payload = Payload::Test(TestPayload {
        selected: count(selected),
        passed: count(passed),
        failed: count(selected - passed),
        tests,
        approvals,
    });
}

/// The JSON projection of the events of `trace`, a known origin as its
/// `SpanDocument`. A test's trace holds only `@host` events, which every
/// projection covers.
fn audit_events(trace: &AuditTrace, response: &Response) -> Vec<AuditEvent> {
    let span = |origin: &SourceOrigin| origin_json(response, origin);
    trace
        .events
        .iter()
        .filter_map(|event| event.json(&span))
        .map(AuditEvent)
        .collect()
}
/// The `TestItem.failure` of a failed assertion.
fn failure_record(failure: &TestAssertionFailure, response: &Response) -> TestFailure {
    let observation = matches!(failure.kind, FailureKind::Observation { .. });
    TestFailure {
        kind: if observation {
            TestFailureKind::Observation
        } else {
            TestFailureKind::Assertion
        },
        assertion: Some(failure.assertion.clone()),
        expected: failure.expected.clone(),
        actual: failure.actual.clone(),
        primary_span: span_document(
            response,
            failure.origin.source_id(),
            failure.origin.span(),
        ),
        observation_error: observation.then(|| ObservationError {
            code: ObservationErrorCode::UnsupportedValue,
            value_type: observation_type(failure),
            origin: None,
        }),
    }
}

#[cfg(test)]
mod tests;
