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

/// Architecture, row I1: the stepper and generated code perform each
/// instruction through one context method, on the same arguments. The frame of
/// a module value's initializer is of the size its function declares, on both,
/// whatever that is: the bytes a run holds at most are the same.
#[test]
fn an_initializer_has_the_frame_its_function_declares() {
    for slots in [2, 3, 64, 4096] {
        let mut fixture = fixture::module_value();
        fixture.functions[1].slots = slots;
        let mut program = stepper::module_value();
        program.functions[1].slots = slots;
        for quota in [UNBOUNDED, 1] {
            let ran = run_bridge(&fixture, LIMIT, quota);
            let expected = stepper::execute(&program, LIMIT, quota);
            assert_eq!(ran, expected, "{slots} slots, quota {quota}");
        }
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

// -- the host transfer ---------------------------------------------------------
//
// The launches here are those of the stepper's suite: the broker over a world,
// with every dispatch recorded by `vibra_host::launch::Watched`.

#[path = "../../../vibra-nexus-eval/tests/support/host.rs"]
mod host;

use std::cell::RefCell;

use host::{Observed, Scenario, wrong_type};
use vibra_host::driver::Completion;
use vibra_host::trace::Event;
use vibra_ir::arena::kind;
use vibra_ir::authority::Entered;
use vibra_ir::external::host::HostOp;
use vibra_ir::{SourceOrigin, Value};
use vibra_nexus::entry::Run;
use vibra_nexus::{Code, Context, Stats, Step};
use vibra_nexus_bridge::{Generated, admit};
use vibra_nexus_eval::Evaluator;

/// A code that decodes the result the step of a read leaves in slot 2 of the
/// function `reader`, before the next step.
struct Reading<'c> {
    code: &'c dyn Code,
    reader: u32,
    value: RefCell<Option<Value>>,
}

impl Code for Reading<'_> {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        let read = ctx.function() == Ok(self.reader) && ctx.resume() == Ok(0);
        let step = self.code.step(ctx);
        if read && step == Step::Continue {
            assert_eq!(ctx.resume(), Ok(1), "the routine saved the resume block");
            let before = self.value.replace(Some(decoded(ctx)));
            assert_eq!(before, None, "the read is performed once");
        } else if read {
            assert_eq!(ctx.slot(2), Ok(Cell::EMPTY), "a failed read leaves nothing");
        }
        step
    }
}

/// The `Result(Str FsError)` in slot 2, whose indices are those of
/// `fixture::FILE_SHAPE`.
fn decoded(ctx: &mut Context<'_>) -> Value {
    let variant = |case: &str, fields: Vec<(String, Value)>| Value::Variant {
        case: case.into(),
        fields,
    };
    let slot = ctx.slot(2).unwrap();
    let result = slot.as_ref().unwrap();
    let store = ctx.store();
    assert_eq!(
        (store.kind(result), store.len(result)),
        (Ok(kind::VARIANT), Ok(1))
    );
    let field = store.cell(result, 0).unwrap();
    let payload = field.as_ref().unwrap();
    match store.variant(result).unwrap() {
        1 => {
            assert_eq!(store.kind(payload), Ok(kind::STR));
            let text = Value::Str(store.text(payload).unwrap());
            variant("ok", vec![("value".into(), text)])
        }
        0 => {
            assert_eq!(
                (store.kind(payload), store.len(payload)),
                (Ok(kind::VARIANT), Ok(0))
            );
            let index = usize::try_from(store.variant(payload).unwrap()).unwrap();
            let cases = HostOp::FsReadText.row().error.cases();
            let case = variant(cases[cases.len() - 1 - index], Vec::new());
            variant("err", vec![("error".into(), case)])
        }
        other => panic!("{other} is no index of the result"),
    }
}

/// What one launch of a program observed, and the counters and the live bytes
/// of its context.
struct Seen {
    observed: Observed,
    value: Option<Value>,
    stats: Stats,
    live: u64,
}

/// Launches `run`, whose function `reader` performs the read.
fn launched(case: &Scenario, run: &Run<'_>, globals: usize, reader: u32) -> Seen {
    let reading = Reading {
        code: run.code,
        reader,
        value: RefCell::new(None),
    };
    let run = Run {
        code: &reading,
        ..*run
    };
    let mut left = None;
    let observed = case.launch(|token, first, host| {
        let mut ctx = Context::new(run.limit, globals, host);
        let bindings = [("@notes".to_owned(), Some(token))];
        let ending = run.enter_in_at(&mut ctx, &bindings, first);
        left = Some((ctx.stats(), ctx.live_size()));
        ending
    });
    let (stats, live) = left.expect("the launch entered the program");
    Seen {
        observed,
        value: reading.value.into_inner(),
        stats,
        live,
    }
}

/// [`launched`] of a fixture, through admission.
fn generated(
    case: &Scenario,
    fixture: &Fixture,
    limit: u64,
    quota: u64,
    reader: u32,
) -> Seen {
    let descriptor = fixture.descriptor();
    // SAFETY: the fixture owns every table the descriptor addresses, and it
    // outlives the call and is not mutated.
    let admitted = unsafe { admit(&descriptor) }.expect("an admissible program");
    let code = Generated::new(admitted);
    launched(case, &code.entry(quota, limit), code.globals(), reader)
}

fn at(start: usize) -> SourceOrigin {
    fixture::origin("app/main.vib", start, start + 1)
}

/// The read of `case` on step functions written by hand and on the stepper,
/// under one world, at both quotas: one trace, one decoded result, one ending,
/// and one dispatch with the same room. Answers what generated code observed
/// unbounded.
fn read_both_ways(case: &Scenario, limit: u64, trap: bool) -> Seen {
    let [_, whole] = [1, UNBOUNDED].map(|quota| {
        let (stepped, value) = case.step(quota, limit, trap);
        let fixture = fixture::reads(case.name, trap, &case.origin);
        let ran = generated(case, &fixture, limit, quota, 1);
        let name = format!("{}, quota {quota}", case.name);
        assert_eq!(ran.observed.ending, stepped.ending, "{name}");
        assert_eq!(ran.observed.trace, stepped.trace, "{name}");
        assert_eq!(ran.observed.dispatch, stepped.dispatch, "{name}");
        assert_eq!(ran.value, value, "{name}");
        ran
    });
    whole
}

/// 06 Native execution: "The stepper and generated code share these
/// transfers." A read that succeeds and two that fail with a typed error, one
/// the file system answers and one the policy refuses before the request
/// reaches it. The entry returns the index the reply shape gives the outcome:
/// 0 for a success, and the reversed index of the case for an error.
#[test]
fn a_host_transfer_answers_the_same_on_generated_code_and_on_the_stepper() {
    let of = |case: &str, field: &str, value: Value| Value::Variant {
        case: case.into(),
        fields: vec![(field.into(), value)],
    };
    let error = |case: &str| {
        let case = Value::Variant {
            case: case.into(),
            fields: Vec::new(),
        };
        of("err", "error", case)
    };
    let text = of("ok", "value", Value::Str("hello".into()));
    for (name, code, reads, value) in [
        ("a.txt", 0, 1, text),
        ("missing.txt", 10, 1, error("notFound")),
        ("a.bin", 3, 0, error("denied")),
    ] {
        let ran = read_both_ways(&Scenario::new(name, at(42)), host::LIMIT, false);
        assert_eq!(ran.observed.ending, Entered::Returned(code), "{name}");
        assert_eq!(ran.observed.reads(), reads, "{name}");
        assert_eq!(ran.value, Some(value), "{name}");
        assert_eq!(ran.live, 0, "{name}: a finished run holds nothing");
    }
}

/// The endings of a host transfer that are no reply, on both: the next
/// instruction's trap, which keeps the event of the completed read; a driver
/// that answers another type or refuses, and a grant of a launch that is over,
/// which trap at the `await`; and a reply larger than the room, which is
/// memory exhaustion with no event.
#[test]
fn a_host_transfer_fails_the_same_on_generated_code_and_on_the_stepper() {
    let mut case = Scenario::new("a.txt", at(42));
    let trapped = |ending: &Entered, expected: vibra_ir::Trap| match ending {
        Entered::Trap { trap, origin, .. } => {
            assert_eq!((*trap, origin.as_ref()), (expected, Some(&at(42))));
        }
        other => panic!("expected a trap, got {other:?}"),
    };

    let next = read_both_ways(&case, host::LIMIT, true);
    trapped(&next.observed.ending, vibra_ir::Trap::InvalidCheckedProgram);
    assert!(next.value.is_some());
    assert_eq!(next.observed.reads(), 1);

    let refused: fn(Completion) -> Completion = |_| Completion::Refused;
    for answer in [wrong_type, refused] {
        case.answer = answer;
        let ran = read_both_ways(&case, host::LIMIT, false);
        trapped(&ran.observed.ending, vibra_ir::Trap::InvalidHostValue);
        assert_eq!((ran.value, ran.observed.reads()), (None, 0));
    }
    case.answer = std::convert::identity;

    case.stale = Some(next.observed.token);
    let ran = read_both_ways(&case, host::LIMIT, false);
    trapped(&ran.observed.ending, vibra_ir::Trap::InvalidHostValue);
    assert_eq!((ran.value, ran.observed.reads()), (None, 0));
    case.stale = None;

    case.contents = "x".repeat(1024 * 1024);
    let ran = read_both_ways(&case, 64 * 1024, false);
    assert_eq!(ran.observed.ending, Entered::MemoryExhausted);
    assert_eq!((ran.value, ran.observed.reads()), (None, 0));
}

/// The demo performs its host transfer: a thousand tail transfers between two
/// functions, then one read through the leaf the launch binds, then a trap or
/// a return. Generated code and the stepper give one observation, whole or cut
/// at every checkpoint, every second, or every seventh. However often the run
/// yielded, its launch recorded one dispatch; and the event of the read stays
/// in the trace of the run that traps after it.
#[test]
fn the_demo_performs_its_host_transfer_once_at_every_quota() {
    let case = Scenario::new("a.txt", at(10));
    for trap in [true, false] {
        let mut first: Option<Seen> = None;
        for quota in [UNBOUNDED, 1, 2, 7] {
            let name = format!("trap {trap}, quota {quota}");
            let program = stepper::reading_demo(1000, trap);
            let code = Evaluator::new(&program).expect("valid execution IR");
            let params = code.entry_params();
            let run = code.entry(&params, quota, host::LIMIT);
            let expected = launched(&case, &run, code.globals(), 3);
            let fixture = fixture::reading_demo(1000, trap);
            let ran = generated(&case, &fixture, host::LIMIT, quota, 3);
            assert_eq!(ran.observed.ending, expected.observed.ending, "{name}");
            assert_eq!(ran.observed.trace, expected.observed.trace, "{name}");
            assert_eq!(ran.observed.dispatch, expected.observed.dispatch, "{name}");
            assert_eq!(ran.value, expected.value, "{name}");
            assert_eq!(ran.stats, expected.stats, "{name}");
            assert_eq!(ran.live, expected.live, "{name}");

            assert_eq!(ran.stats.tail_transfers, 1000, "{name}");
            let yields = ran.stats.yields;
            match quota {
                UNBOUNDED => assert_eq!(yields, 0, "{name}"),
                1 => assert!(yields >= 1000, "{name}: {yields}"),
                quota => assert!(yields >= 1000 / quota, "{name}: {yields}"),
            }
            match &ran.observed.ending {
                Entered::Trap {
                    trap: code, origin, ..
                } if trap => {
                    assert_eq!(*code, vibra_ir::Trap::InvalidHostValue, "{name}");
                    assert_eq!(origin.as_ref(), Some(&at(20)), "{name}");
                }
                // The index of `Result.ok` in the program's reply shape.
                Entered::Returned(1) if !trap => {
                    assert_eq!(ran.live, 0, "{name}: a finished run holds nothing");
                }
                other => panic!("{name}: {other:?}"),
            }
            assert_eq!(ran.observed.reads(), 1, "{name}");
            let Some(Event::Host(read)) = ran.observed.trace.events.last() else {
                panic!("{name}: the read is the last event");
            };
            assert_eq!(read.op, HostOp::FsReadText, "{name}");
            assert_eq!((read.invocation, read.parent), (3, Some(2)), "{name}");
            assert_eq!(read.origin.as_ref(), Some(&at(10)), "{name}");

            // The quota changes the count of the yields and nothing else.
            if let Some(whole) = &first {
                assert_eq!(ran.observed.ending, whole.observed.ending, "{name}");
                assert_eq!(ran.observed.trace, whole.observed.trace, "{name}");
                assert_eq!(ran.observed.dispatch, whole.observed.dispatch, "{name}");
                assert_eq!(ran.value, whole.value, "{name}");
                assert_eq!(ran.live, whole.live, "{name}");
                let stats = Stats {
                    yields: 0,
                    ..ran.stats
                };
                assert_eq!(stats, whole.stats, "{name}");
            } else {
                first = Some(ran);
            }
        }
    }
}
