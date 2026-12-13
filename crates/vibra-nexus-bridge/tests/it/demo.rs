//! The foundation's stepper scenarios, through the bridge: each test runs the
//! stepper and the bridge on the same program and requires the same
//! observation, unbounded and with small quotas.

use vibra_nexus::{Cell, Outcome, Trap, UNBOUNDED};

use crate::fixture::{self, Fixture, LIMIT, MIB, run_bridge};
use crate::stepper;

#[test]
fn the_bridge_drives_the_demo() {
    for trap in [true, false] {
        for quota in [UNBOUNDED, 1, 2, 7] {
            // The stepper's demo ends in the trap its program names; the
            // hand-written one passes the number the bridge gives that trap.
            let expected = stepper::execute(&stepper::demo(1000, trap), LIMIT, quota);
            let ran = run_bridge(&fixture::demo(1000, trap), LIMIT, quota);
            assert_eq!(ran, expected, "trap {trap}, quota {quota}");
            assert_eq!(ran.stats.tail_transfers, 1000);
            if trap {
                assert_eq!(
                    ran.outcome,
                    Outcome::Trapped(Trap {
                        trap: vibra_ir::Trap::InvalidHostValue,
                        origin: 2
                    })
                );
            } else {
                assert_eq!(ran.outcome, Outcome::Completed);
            }
            assert_eq!(ran.requests, 0, "the demo performs no host operation");
            if quota == 1 {
                assert!(ran.stats.yields >= 1000);
            }
        }
    }
}

#[test]
fn bounded_tail_transfers_keep_the_frame_count_and_the_live_size_bounded() {
    for rounds in [10_000, 100_000] {
        for quota in [UNBOUNDED, 1] {
            let ran = run_bridge(&fixture::demo(rounds, false), LIMIT, quota);
            assert_eq!(
                ran,
                stepper::execute(&stepper::demo(rounds, false), LIMIT, quota)
            );
            assert_eq!(ran.outcome, Outcome::Completed);
            assert_eq!(ran.result, Cell::i64(0));
            assert_eq!(ran.stats.max_depth, 2, "the entry and one activation");
            assert_eq!(ran.stats.tail_transfers, rounds);
            assert_eq!(ran.live, 0, "a finished run holds nothing");
        }
    }
    let small = run_bridge(&fixture::demo(100_000, false), MIB, UNBOUNDED);
    assert_eq!(small.outcome, Outcome::Completed);
}

#[test]
fn non_tail_recursion_is_bounded_by_memory_and_uses_no_native_stack() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let ran = run_bridge(&fixture::deep(100_000), LIMIT, UNBOUNDED);
            assert_eq!(
                ran,
                stepper::execute(&stepper::deep(100_000), LIMIT, UNBOUNDED)
            );
            assert_eq!(ran.outcome, Outcome::Completed);
            assert_eq!(ran.result, Cell::i64(100_000));
            assert_eq!(ran.stats.max_depth, 100_002);
            assert_eq!(ran.live, 0);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn exhausting_the_limit_is_the_host_event_and_a_larger_limit_recovers() {
    for quota in [UNBOUNDED, 3] {
        let small = run_bridge(&fixture::deep(100_000), 64 * 1024, quota);
        assert_eq!(small.outcome, Outcome::MemoryExhausted);
        assert_eq!(small.requests, 0);
        assert_eq!(
            small,
            stepper::execute(&stepper::deep(100_000), 64 * 1024, quota)
        );
    }
    assert_eq!(
        run_bridge(&fixture::deep(100_000), LIMIT, UNBOUNDED).outcome,
        Outcome::Completed
    );
}

#[test]
fn a_module_value_is_initialized_once_however_often_it_is_read() {
    for quota in [UNBOUNDED, 1] {
        let ran = run_bridge(&fixture::module_value(), LIMIT, quota);
        assert_eq!(
            ran,
            stepper::execute(&stepper::module_value(), LIMIT, quota)
        );
        assert_eq!(ran.outcome, Outcome::Completed);
        assert_eq!(ran.result, Cell::i64(7));
        assert_eq!(ran.requests, 0, "quota {quota}");
        assert_eq!(ran.live, 64, "only the module state's `str` is held");
    }
}

#[test]
fn a_function_value_called_with_another_arity_is_a_toolchain_defect() {
    let ran = run_bridge(&fixture::demo_with_arity_defect(), LIMIT, UNBOUNDED);
    assert_eq!(
        ran.outcome,
        Outcome::Trapped(Trap {
            trap: vibra_ir::Trap::InvalidCheckedProgram,
            origin: 0
        })
    );
    assert_eq!(ran.requests, 0);
    assert_eq!(
        ran,
        stepper::execute(&stepper::demo_with_arity_defect(), LIMIT, UNBOUNDED)
    );
}

/// Every hand-built program of the stepper's suite and of this one, none of
/// which has a host operation, gives one result on the stepper and through the
/// bridge, whether it runs whole or yields at every checkpoint, and asks its
/// host for nothing.
#[test]
fn the_proof_cases_give_the_same_results_at_a_quota_of_one_and_unbounded() {
    /// The two forms of one program, its ending, and the result and the live
    /// size of a completed run.
    struct Case {
        name: &'static str,
        stepped: vibra_exec::Program,
        generated: fn() -> Fixture,
        outcome: Outcome,
        completed: Option<(u64, u64)>,
    }
    let trapped = |trap, origin| Outcome::Trapped(Trap { trap, origin });
    let cases = [
        Case {
            name: "the demo",
            stepped: stepper::demo(1000, false),
            generated: || fixture::demo(1000, false),
            outcome: Outcome::Completed,
            completed: Some((0, 0)),
        },
        Case {
            name: "the trapping demo",
            stepped: stepper::demo(1000, true),
            generated: || fixture::demo(1000, true),
            outcome: trapped(vibra_ir::Trap::InvalidHostValue, 2),
            completed: None,
        },
        Case {
            name: "the arity defect",
            stepped: stepper::demo_with_arity_defect(),
            generated: fixture::demo_with_arity_defect,
            outcome: trapped(vibra_ir::Trap::InvalidCheckedProgram, 0),
            completed: None,
        },
        Case {
            name: "the recursion",
            stepped: stepper::deep(1000),
            generated: || fixture::deep(1000),
            outcome: Outcome::Completed,
            completed: Some((1000, 0)),
        },
        Case {
            name: "the module value",
            stepped: stepper::module_value(),
            generated: fixture::module_value,
            outcome: Outcome::Completed,
            completed: Some((7, 64)),
        },
    ];
    for case in cases {
        let name = case.name;
        for quota in [UNBOUNDED, 1] {
            let expected = stepper::execute(&case.stepped, LIMIT, quota);
            // The fixture sets the thread's inputs of its step functions, so
            // it is built just before its run.
            let ran = run_bridge(&(case.generated)(), LIMIT, quota);
            assert_eq!(ran, expected, "{name}, quota {quota}");
            assert_eq!(ran.outcome, case.outcome, "{name}, quota {quota}");
            if let Some((result, live)) = case.completed {
                assert_eq!(ran.result, Cell::i64(result), "{name}, quota {quota}");
                assert_eq!(ran.live, live, "{name}, quota {quota}");
            }
            assert_eq!(ran.requests, 0, "{name}, quota {quota}");
            if quota == UNBOUNDED {
                assert_eq!(ran.stats.yields, 0, "{name}");
            }
        }
    }
}
