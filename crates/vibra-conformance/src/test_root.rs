//! The test root: the tests of a `workspaceTest` case, run by an executor
//! other than the interpreter and observed as `@testRun.v2`.
//!
//! `docs/roadmap/v0.0.3/m1/README.md`, "Harness roots and private
//! observation". Discovery, selection, the check and the document are the
//! runner's ([`vibra_workspace::run_tests_with`]); an executor here runs the
//! checked tests of the selection as one table of roots, each in a fresh
//! fresh broker context over its own copy of the case world, and says what
//! each test did in one frame ([`vibra_host::root_data::TestTable`]). The
//! stepper makes the frame in process, and the linked harness writes it.
//! [`executed`] is the one reading of such a frame, whoever made it.
//!
//! A case is run whole or not at all: a test the check made unavailable and a
//! test whose closure reaches a form the lowering refuses make the whole case
//! unavailable, by name, and nothing of it runs. No operand type of
//! `assert.equal` is refused.
//!
//! An assertion that does not hold reports its row and the origin of its
//! call, and for `assert.equal` the structural trees of both operands. They
//! are rendered here at the type the call compares at, which the lowering
//! reads off the checked call ([`vibra_lower::equality_types`]), or at a type
//! open in the activation or an indirect call at the type the descriptor each operand
//! was packed with names, with the type nodes the context of the test interned,
//! and written with the encoder the interpreter uses for the failure record.

use std::sync::Arc;

use vibra_diagnostics::DiagnosticCode;
use vibra_exec::verified;
use vibra_host::root_data::{Frame, RootCounters, RootKind, TestEnding, TestReport};
use vibra_interp::MemoryBudget;
use vibra_ir::arena::kind;
use vibra_ir::arena::tree::TypeRow;
use vibra_ir::external::CompilerIntrinsic;
use vibra_ir::{
    CheckedModuleSet, CheckedProgram, SourceOrigin, Trap, Type, Value, encode_value,
};
use vibra_lower::{LowerError, equality_types, lower_tests};
use vibra_nexus::tree::{Node, Tree};
use vibra_nexus_eval::Evaluator;
use vibra_workspace::{
    Executed, FailureKind, Limit, Planned, Suite, TestAssertionFailure, TestOutcome,
};

use crate::differential::Turns;
use crate::root::{Rendering, RootError, stepper_tests_in};

/// The tests of a suite as one table of roots, lowered: what every executor
/// other than the interpreter runs.
#[derive(Debug)]
pub struct TestTablePlan {
    set: Arc<CheckedModuleSet>,
    program: CheckedProgram,
    lowered: vibra_exec::Program,
    equality: Vec<(SourceOrigin, Option<Type>)>,
}

impl TestTablePlan {
    /// The checked program whose roots are the tests, in discovery order.
    #[must_use]
    pub const fn program(&self) -> &CheckedProgram {
        &self.program
    }

    /// The lowered table, which every executor other than the interpreter
    /// runs.
    #[must_use]
    pub const fn lowered(&self) -> &vibra_exec::Program {
        &self.lowered
    }

    /// The table of the record: the function of the `n`-th test is `n`.
    #[must_use]
    pub fn table(&self) -> Vec<u32> {
        (0..self.program.roots().len())
            .map(|test| u32::try_from(test).unwrap_or(u32::MAX))
            .collect()
    }
}

/// The plan of the tests of `suite`, decided before anything runs and in this
/// order: a test the check made unavailable, then the first refusal of the
/// lowering. `None` for a suite with no test, which runs nothing.
///
/// # Errors
///
/// [`RootError::Unavailable`] and [`RootError::Refused`], each naming why the
/// case is unavailable whole, and [`RootError::Defect`] for a suite the check
/// made no program of.
pub fn plan(suite: &Suite<'_>) -> Result<Option<TestTablePlan>, RootError> {
    let mut functions = Vec::with_capacity(suite.tests.len());
    for test in suite.tests {
        match &test.planned {
            Planned::Run(function) => functions.push(*function),
            Planned::Unavailable(diagnostic) => {
                return Err(RootError::Unavailable(format!(
                    "the test `{}` is unavailable: {}",
                    test.selector,
                    diagnostic.message()
                )));
            }
        }
    }
    if functions.is_empty() {
        return Ok(None);
    }
    let set = suite.set.ok_or_else(|| {
        RootError::Defect("the check made no set of the tests".into())
    })?;
    let program =
        CheckedProgram::for_roots(Arc::clone(set), &functions).map_err(|error| {
            RootError::Defect(format!("the tests are no roots: {error}"))
        })?;
    let lowered = lower_tests(&program).map_err(|error| match error {
        LowerError::Refused(refusal, _) => RootError::Refused(refusal),
        LowerError::FrameTooLarge | LowerError::IndexTooLarge => {
            RootError::BuildLimit(error.to_string())
        }
        LowerError::LeafCount { .. }
        | LowerError::LeafName { .. }
        | LowerError::Malformed(_) => {
            RootError::Defect(format!("the lowering failed: {error}"))
        }
    })?;
    let equality = equality_types(&program);
    Ok(Some(TestTablePlan {
        set: Arc::clone(set),
        program,
        lowered,
        equality,
    }))
}

/// Runs the tests of `suite` on the stepper, with `quota` checkpoints for one
/// call of the dispatcher and each in a context that admits the bytes of
/// `budget`, and answers one [`Executed`] for each, in order.
///
/// # Errors
///
/// As [`plan`] and [`executed`], and [`RootError::Defect`] for a lowered
/// program that cannot be stepped.
pub fn run_stepper_tests(
    suite: &Suite<'_>,
    quota: u64,
    budget: MemoryBudget,
) -> Result<Vec<Executed>, RootError> {
    run_stepper_tests_in(
        suite,
        quota,
        budget,
        vibra_host::world::HostWorld::default(),
    )
    .map(|(executed, _)| executed)
}

/// The turns of the tests of `frame` together: every yield, and whether any test
/// passed a checkpoint. Each test alone is held to its quota by [`executed`].
pub(crate) fn turns(frame: &Frame) -> Turns {
    let reports = frame.tests.iter().flat_map(|tests| &tests.reports);
    reports.fold(Turns::default(), |all, report| {
        let own = Turns::of_root(&report.counters, report.dispatches.len());
        Turns {
            yields: all.yields.saturating_add(own.yields),
            checkpoint: all.checkpoint || own.checkpoint,
        }
    })
}

pub(crate) fn run_stepper_tests_in(
    suite: &Suite<'_>,
    quota: u64,
    budget: MemoryBudget,
    world: vibra_host::world::HostWorld,
) -> Result<(Vec<Executed>, Option<Turns>), RootError> {
    let Some(plan) = plan(suite)? else {
        return Ok((Vec::new(), None));
    };
    let lowered = verified(&plan.lowered).map_err(|error| {
        RootError::Defect(format!("the lowered program does not verify: {error:?}"))
    })?;
    let code = Evaluator::from_verified(lowered).map_err(|error| {
        RootError::Defect(format!("the stepper rejects the program: {error:?}"))
    })?;
    let input = vibra_host::root_data::TestInput {
        world,
        header: Some(suite.header.clone()),
    };
    let frame = stepper_tests_in(&code, &plan.table(), quota, budget, &input)?;
    executed(&frame, &plan, suite, quota)
        .map(|executed| (executed, Some(turns(&frame))))
}

/// Reads the frame of the test table of `plan` as the runner reads the
/// interpreter's runs of the same tests, for every executor that has a frame:
/// a test that passed, an assertion that did not hold with its failure, a
/// trap with its trap and origin, and memory exhaustion, each with the trace
/// of its completed host operations.
///
/// # Errors
///
/// [`RootError::Frame`] for a frame of another root or of another table, one
/// with a report too few or too many, a report with inconsistent dispatches, whose
/// run left more live than its module values and interned types keep, or
/// that yielded in a run without a quota or passed a checkpoint at a quota of
/// one without yielding, and a failure with no origin or whose call compares at no
/// type the plan knows; [`RootError::Misfit`] for a tree that is no value of
/// that type.
pub fn executed(
    frame: &Frame,
    plan: &TestTablePlan,
    suite: &Suite<'_>,
    quota: u64,
) -> Result<Vec<Executed>, RootError> {
    let fault = |reason: String| Err(RootError::Frame(reason));
    if frame.root != RootKind::Test {
        return fault(format!(
            "it is the frame of the root `{}`, and the case has a test table",
            frame.root.as_atom()
        ));
    }
    let Some(tests) = &frame.tests else {
        return fault("it has no report".to_owned());
    };
    let table = plan.table();
    if tests.table != table {
        return fault(format!(
            "it reports the table {:?}, and the case's is {table:?}",
            tests.table
        ));
    }
    if tests.reports.len() != table.len() {
        return fault(format!(
            "it has {} reports for {} tests",
            tests.reports.len(),
            table.len()
        ));
    }
    tests
        .reports
        .iter()
        .map(|report| {
            Ok(Executed {
                outcome: outcome(report, plan, quota)?,
                instrumentation: None,
                trace: report.trace.clone().unwrap_or_else(|| suite.empty_trace()),
            })
        })
        .collect()
}

/// How the test of `report` ended, as the runner states it.
fn outcome(
    report: &TestReport,
    plan: &TestTablePlan,
    quota: u64,
) -> Result<TestOutcome, RootError> {
    let fault = |reason: String| Err(RootError::Frame(reason));
    let events = report
        .trace
        .as_ref()
        .map_or(&[][..], |trace| trace.events.as_slice());
    // The producer checks receipts against the trace. A pre-delivery
    // refusal still counts as a submission, but has no completed event.
    let mut calls = report.dispatches.iter();
    let unique = report
        .dispatches
        .iter()
        .map(|dispatch| dispatch.invocation)
        .is_sorted_by(|left, right| left < right);
    let agree = events.iter().all(|event| {
        calls.any(|dispatch| {
            matches!(event, vibra_host::trace::Event::Host(e)
            if e.op.symbol() == dispatch.symbol && e.invocation == dispatch.invocation)
        })
    });
    if !unique || !agree {
        return fault("test dispatches and completed events differ".into());
    }
    let RootCounters {
        live,
        retained,
        yields,
        ..
    } = report.counters;
    // A test that did not complete abandons the frames it held, so only one
    // that passed is held to releasing all but its module values.
    if report.ending == TestEnding::Passed && live != retained {
        return fault(format!(
            "a test left {live} bytes live, and its module values and interned types keep {retained}"
        ));
    }
    if !Turns::of_root(&report.counters, report.dispatches.len()).held_at(quota) {
        return fault(if quota == vibra_nexus::UNBOUNDED {
            format!("a test yielded {yields} times in a run without a quota")
        } else {
            "a test passed a checkpoint at a quota of one and did not yield".to_owned()
        });
    }
    Ok(
        match (
            report.ending,
            &report.failure,
            report.diagnostics.as_slice(),
        ) {
            (TestEnding::Invalid, None, [d])
                if d.code == DiagnosticCode::TestConflictingFixture
                    && d.origin.is_some() =>
            {
                TestOutcome::Invalid(Some(crate::root::frame_diagnostic(d)))
            }
            (TestEnding::Passed, None, []) => TestOutcome::Passed,
            (TestEnding::Failed, Some(failure), []) => {
                let Some(origin) = failure.origin.clone() else {
                    return fault(format!(
                        "the failure of `{}` has no origin",
                        failure.row.symbol()
                    ));
                };
                // An operand that holds a function, a plan or a grant is not
                // observed: the failure is the observation's, at the type
                // the call compares at, and shows neither operand.
                let sealed = |tree: &Tree| {
                    tree.nodes()
                        .iter()
                        .any(|node| matches!(node, Node::Opaque { .. }))
                };
                let rows = failure.types.as_slice();
                if let Some((expected, actual)) = &failure.operands
                    && (sealed(expected) || sealed(actual))
                {
                    return Ok(TestOutcome::AssertionFailed(TestAssertionFailure {
                        kind: FailureKind::Observation {
                            code: DiagnosticCode::ToolUnsupportedValue,
                            type_info: unshown(
                                plan,
                                &origin,
                                (expected, actual),
                                rows,
                            )?,
                        },
                        assertion: failure.row.symbol(),
                        expected: None,
                        actual: None,
                        origin,
                    }));
                }
                let (expected, actual) = match &failure.operands {
                    Some((expected, actual)) => {
                        let (expected, actual) =
                            rendered(plan, &origin, (expected, actual), rows)?;
                        (Some(expected), Some(actual))
                    }
                    None => (None, None),
                };
                TestOutcome::AssertionFailed(TestAssertionFailure {
                    kind: FailureKind::Assertion,
                    assertion: failure.row.symbol(),
                    expected,
                    actual,
                    origin,
                })
            }
            (TestEnding::Trap, None, [diagnostic]) => {
                let trap = Trap::ALL
                    .iter()
                    .copied()
                    .find(|trap| trap.code() == diagnostic.code)
                    .ok_or_else(|| {
                        RootError::Frame(format!(
                            "a test trapped with `{}`, which is no trap",
                            diagnostic.code.as_atom()
                        ))
                    })?;
                TestOutcome::Trap {
                    trap,
                    origin: diagnostic.origin.clone(),
                }
            }
            (TestEnding::Reductions, None, [d])
                if *d == vibra_host::root_data::FrameDiagnostic::reductions() =>
            {
                TestOutcome::Exhausted(Limit::Reductions)
            }
            (TestEnding::MemoryExhausted, None, [_]) => {
                TestOutcome::Exhausted(Limit::Memory)
            }
            (ending, ..) => {
                return fault(format!(
                    "the report of a test that ended `{}` does not agree with it",
                    ending.as_atom()
                ));
            }
        },
    )
}

/// Closed direct comparisons render at their checked type. Open direct
/// comparisons and equality wrappers carry the descriptor on each operand.
fn compared<'a>(
    plan: &'a TestTablePlan,
    origin: &SourceOrigin,
) -> Result<Option<&'a Type>, RootError> {
    if let Some((_, ty)) = plan.equality.iter().find(|(at, _)| at == origin) {
        return Ok(ty.as_ref().filter(|ty| ty.is_closed()));
    }
    Err(RootError::Frame(format!(
        "no call of `{}` is at {}:{:?}",
        CompilerIntrinsic::AssertEqual.symbol(),
        origin.source_id(),
        origin.span()
    )))
}

/// The canonical value encodings of the two operands of the `assert.equal`
/// called at `origin`, rendered at the type the call compares at, with the
/// type nodes `rows` the context of the test interned. At a type open in the
/// activation of the call each operand is an interface value, packed with the
/// descriptor of the type it has at run time, and is rendered at that type.
fn rendered(
    plan: &TestTablePlan,
    origin: &SourceOrigin,
    (expected, actual): (&Tree, &Tree),
    rows: &[TypeRow],
) -> Result<(String, String), RootError> {
    let encoded = |tree: &Tree| {
        let (value, ty) = operand(plan, origin, tree, rows)?;
        encode_value(&value, &ty, plan.set.types()).map_err(|error| RootError::Misfit {
            expected: ty.clone(),
            found: error.to_string(),
        })
    };
    Ok((encoded(expected)?, encoded(actual)?))
}

/// The value of one operand of the `assert.equal` called at `origin`, and
/// the type it is rendered at: the type the call compares at, or at a type
/// open in its activation the held type of the interface value the operand
/// was packed as.
fn operand(
    plan: &TestTablePlan,
    origin: &SourceOrigin,
    tree: &Tree,
    rows: &[TypeRow],
) -> Result<(Value, Type), RootError> {
    if let Some(ty) = compared(plan, origin)? {
        let rendering = Rendering::at(&plan.set, ty)?.over(&plan.lowered);
        return Ok((rendering.value(tree, rows)?, ty.clone()));
    }
    let rendering = Rendering::at(&plan.set, &Type::Any)?.over(&plan.lowered);
    match &rendering.value(tree, rows)? {
        Value::Interface { held_type, held } => {
            Ok((held.as_ref().clone(), held_type.clone()))
        }
        other => Err(RootError::Misfit {
            expected: Type::Any,
            found: format!("{other:?}"),
        }),
    }
}

/// The type an operand of the `assert.equal` called at `origin` is observed
/// at when it cannot be shown: the type the call compares at, or at a type
/// open in its activation the type the descriptor the operand was packed
/// with names.
fn unshown(
    plan: &TestTablePlan,
    origin: &SourceOrigin,
    (expected, actual): (&Tree, &Tree),
    rows: &[TypeRow],
) -> Result<Type, RootError> {
    if let Some(ty) = compared(plan, origin)? {
        return Ok(ty.clone());
    }
    let rendering = Rendering::at(&plan.set, &Type::Any)?.over(&plan.lowered);
    // The two operands were packed with one descriptor.
    let held = |tree: &Tree| -> Result<Option<Type>, RootError> {
        let Some(Node::Object {
            kind: kind::INTERFACE,
            cells,
            ..
        }) = tree.node(Tree::ROOT)
        else {
            return Ok(None);
        };
        let Some(Node::Type { index }) = tree.node(cells.start.saturating_add(1))
        else {
            return Ok(None);
        };
        Ok(rendering
            .leaves(tree, rows)?
            .into_iter()
            .find(|(leaf, _)| leaf == index)
            .map(|(_, ty)| ty))
    };
    let (left, right) = (held(expected)?, held(actual)?);
    match (left, right) {
        (Some(left), Some(right)) if left == right => Ok(left),
        _ => Err(RootError::Frame(format!(
            "the operands of `{}` at {}:{:?} are not packed with one descriptor",
            CompilerIntrinsic::AssertEqual.symbol(),
            origin.source_id(),
            origin.span()
        ))),
    }
}
