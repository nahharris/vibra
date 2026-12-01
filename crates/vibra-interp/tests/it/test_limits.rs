//! The work limit of a test body (`docs/spec/05-tooling.md`, "Limits";
//! `docs/spec/06-runtime.md`, "Activations and memory").
//!
//! A test body runs within [`Limits`]: a reached reduction limit ends it as
//! it ends an evaluation, an incomplete outcome reported as
//! [`RuntimeError::ReductionsExhausted`], `@tool.limitExceeded` with no
//! source location, never a trap or a value of the program. A
//! [`MemoryBudget`] alone bounds no work, so every other suite of this crate
//! runs unchanged.

use vibra_diagnostics::{ByteSpan, DiagnosticCode};
use vibra_interp::{
    Limits, MemoryBudget, RuntimeError, TestExecution, run_test, run_test_probing,
};
use vibra_ir::external::CompilerIntrinsic;
use vibra_ir::{CheckedFunction, CheckedProgram, Expr, Type};

use crate::{
    BASE, call, direct, function, generic_row, if_else, node, program, set_with,
    signature, tail, u64_equal, u64_lit, u64_sub, var,
};

/// `spin(n)`: counts down to zero by tail calls, eight reductions a step
/// and five for the last.
fn spin() -> CheckedFunction {
    let n = || var(0, Type::U64);
    function(
        "spin",
        signature(vec![Type::U64], Type::U64),
        if_else(
            u64_equal(n(), u64_lit(0)),
            u64_lit(0),
            tail(direct(BASE), vec![u64_sub(n(), u64_lit(1))]),
        ),
        1,
    )
}

/// The test body `assert.equal(0u64 spin(steps))`, function `BASE + 1`.
fn spinning(steps: u64) -> CheckedProgram {
    let body = node(Expr::Sequence(vec![generic_row(
        CompilerIntrinsic::AssertEqual,
        vec![Type::U64],
        vec![u64_lit(0), call(BASE, vec![u64_lit(steps)])],
    )]));
    let test = function("test", signature(Vec::new(), Type::Void), body, 0);
    program(
        set_with(vec![spin(), test], Vec::new(), Vec::new()),
        BASE + 1,
    )
}

fn within(reductions: u64) -> Limits {
    Limits {
        reductions,
        memory: MemoryBudget::DEFAULT,
    }
}

fn passed(outcome: &Result<TestExecution, RuntimeError>) -> bool {
    matches!(outcome, Ok(execution) if execution.failure.is_none())
}

/// Position "a long pure loop": a body that spins 1,000,000 steps, about
/// 8,000,000 reductions, reaches a limit of 1,000,000 and ends
/// `ReductionsExhausted` naming that limit, whose diagnostic is
/// `@tool.limitExceeded` at `0..0` with no source identity, no trap, and
/// no host event. The same body passes within the limit of a test item,
/// 100,000,000.
#[test]
fn a_long_pure_loop_reaches_the_work_limit() {
    let program = spinning(1_000_000);
    let outcome = run_test(&program, None, None, within(1_000_000));
    assert_eq!(
        outcome,
        Err(RuntimeError::ReductionsExhausted {
            reductions: 1_000_000
        })
    );
    let Err(error) = outcome else {
        unreachable!("matched above")
    };
    assert_eq!(error.code(), DiagnosticCode::ToolLimitExceeded);
    assert_eq!(error.trap(), None);
    assert!(!error.is_host_event());
    let diagnostic = error.diagnostic();
    assert_eq!(diagnostic.code(), DiagnosticCode::ToolLimitExceeded);
    assert_eq!(diagnostic.primary_span(), ByteSpan::empty_at(0));
    assert_eq!(diagnostic.source_id(), None);
    assert!(passed(&run_test(&program, None, None, within(100_000_000))));
}

/// The limit is checked at each reduction, not after the work: a body
/// whose run counts `R` reductions passes within `R` and is exhausted
/// within `R - 1`. `R` is the count of `spin(1250)` and its call, 10,007
/// (`the_reduction_count_is_the_evaluation_limit`), and the three nodes of
/// the body around it: the sequence, the assertion, and its `0u64`.
#[test]
fn the_reduction_limit_is_exact() {
    let program = spinning(1_250);
    let Ok(execution) = run_test(&program, None, None, within(u64::MAX)) else {
        panic!("an unbounded run passes")
    };
    let count = execution.instrumentation.reduction_count;
    assert_eq!(count, 10_010);
    assert!(passed(&run_test(&program, None, None, within(count))));
    assert_eq!(
        run_test(&program, None, None, within(count - 1)),
        Err(RuntimeError::ReductionsExhausted {
            reductions: count - 1
        })
    );
}

/// Row "interpreter unchanged otherwise": a memory budget alone is the
/// limits of an execution that only its memory bounds, `reductions:
/// u64::MAX`, so a body run under it is the body run under those limits.
#[test]
fn a_memory_budget_alone_bounds_no_work() {
    assert_eq!(
        Limits::from(MemoryBudget::DEFAULT),
        Limits {
            reductions: u64::MAX,
            memory: MemoryBudget::DEFAULT,
        }
    );
    let program = spinning(1_250);
    assert_eq!(
        run_test(&program, None, None, MemoryBudget::DEFAULT),
        run_test(&program, None, None, within(u64::MAX))
    );
}

/// `run_test_probing` runs under the same limits: the probed body reaches
/// a small limit as `run_test` does.
#[test]
fn a_probed_body_runs_within_its_limits() {
    let program = spinning(1_250);
    assert_eq!(
        run_test_probing(&program, within(100), BASE),
        Err(RuntimeError::ReductionsExhausted { reductions: 100 })
    );
    let Ok((execution, probed)) = run_test_probing(&program, within(u64::MAX), BASE)
    else {
        panic!("an unbounded probed run passes")
    };
    assert_eq!(execution.failure, None);
    assert_eq!(probed.len(), 1_251);
}
