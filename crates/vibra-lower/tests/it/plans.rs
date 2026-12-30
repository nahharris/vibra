//! Plans: what is emitted where one is built and awaited, and the invocations
//! of each position at each scheduler quota.

use vibra_exec::{Callee, Function, Inst, Program, Terminator};
use vibra_nexus::UNBOUNDED;

use crate::support::{
    COMMON, DEEP, POSITIONS, Position, Visit, checked, deep, invocations, lowered,
    stepped,
};

fn lower_source(source: &str) -> Program {
    lowered(&checked(source).1)
}

#[track_caller]
fn position(name: &str) -> &'static Position {
    POSITIONS.iter().find(|p| p.name == name).unwrap()
}

#[track_caller]
fn named<'a>(program: &'a Program, name: &str) -> &'a Function {
    program
        .functions
        .iter()
        .find(|f| f.name.strip_prefix("app.core.") == Some(name))
        .unwrap()
}

/// The transfers of `function` in block order: `C` and `T` for a Call and a
/// TailCall of a function, `A` and `R` for those of a plan.
fn transfers(function: &Function) -> String {
    function
        .blocks
        .iter()
        .filter_map(|block| match block.term {
            Terminator::Call { callee, .. } => {
                Some(if matches!(callee, Callee::Plan { .. }) {
                    'A'
                } else {
                    'C'
                })
            }
            Terminator::TailCall { callee, .. } => {
                Some(if matches!(callee, Callee::Plan { .. }) {
                    'R'
                } else {
                    'T'
                })
            }
            _ => None,
        })
        .collect()
}

/// The value, the ordinals, and the parents of every position, at both quotas.
#[test]
fn each_position_steps_to_its_value_and_invocations() {
    for position in &POSITIONS {
        let program = lower_source(&position.source());
        for quota in [1, UNBOUNDED] {
            let run = stepped(&program, quota);
            assert_eq!(run.bytes, position.result, "{}", position.name);
            let expected = std::iter::once((1, None))
                .chain(position.invocations.iter().map(|&(n, by)| (n, Some(by))))
                .collect::<Vec<_>>();
            assert_eq!(invocations(&run), expected, "{}", position.name);
        }
    }
}

/// `docs/spec/06-runtime.md`, "Cold plans and invocation identity": "Each
/// `await` is a new invocation."
#[test]
fn built_once_awaited_twice() {
    let source = "
        proc echo takes {n: U8} returns r: U8 do return n endproc
        proc sample returns r: (List U8) do
          let plan be (echo 3u8) endlet
          let first be await plan endlet
          let second be await plan endlet
          return [first second]
        endproc";
    let program = lower_source(source);
    let sample = named(&program, "sample");
    assert_eq!(transfers(sample), "AA");
    for block in &sample.blocks {
        if matches!(
            block.term,
            Terminator::Call {
                callee: Callee::Plan { .. },
                ..
            }
        ) {
            assert!(
                block.insts.ends_with(&[Inst::Reduce, Inst::Reduce]),
                "await and the borrowed variable each enter one node"
            );
        }
    }
    // One plan, and both awaits borrow the slot that owns it.
    let plans = sample
        .blocks
        .iter()
        .flat_map(|block| &block.insts)
        .filter(|inst| matches!(inst, Inst::Plan { .. }))
        .count();
    assert_eq!(plans, 1);
    let awaited = sample
        .blocks
        .iter()
        .filter_map(|block| match block.term {
            Terminator::Call {
                callee: Callee::Plan { plan, origin },
                ..
            } => Some((plan, origin)),
            _ => None,
        })
        .collect::<Vec<_>>();
    let [(first, at_first), (second, at_second)] = awaited.as_slice() else {
        panic!("{program}")
    };
    assert_eq!(first, second);
    // Each await names its own place in the source.
    assert_ne!(at_first, at_second);
    let places = source
        .match_indices("await plan")
        .map(|(start, _)| start)
        .collect::<Vec<_>>();
    for (origin, start) in [at_first, at_second].into_iter().zip(places) {
        let span = program.origin(*origin).unwrap().span();
        assert_eq!(
            (span.start(), span.text(source)),
            (start, Some("await plan"))
        );
    }

    let visit = |name: &str, ordinal, parent| Visit {
        name: name.to_owned(),
        ordinal,
        parent,
    };
    for quota in [1, UNBOUNDED] {
        let run = stepped(&program, quota);
        assert_eq!(run.bytes, [3, 3]);
        assert_eq!(
            run.visits,
            [
                visit("sample", 1, None),
                visit("echo", 2, Some(1)),
                visit("echo", 3, Some(1)),
            ]
        );
    }
}

/// Questions, "One plan awaited twice": a plan is built by an instruction.
#[test]
fn construction_emits_no_transfer() {
    let program = lower_source(&format!(
        "{COMMON}
        proc sample returns r: U8 do
          let first be (leaf 1u8) endlet
          let second be (leaf 2u8) endlet
          let third be (leaf 3u8) endlet
          let _ be await third endlet
          return await first
        endproc"
    ));
    let sample = named(&program, "sample");
    let plans = |insts: &[Inst]| {
        insts
            .iter()
            .filter(|inst| matches!(inst, Inst::Plan { .. }))
            .count()
    };
    // The three stand in the first block, which the first await ends.
    assert_eq!(plans(&sample.blocks[0].insts), 3, "{program}");
    assert!(matches!(
        sample.blocks[0].term,
        Terminator::Call {
            callee: Callee::Plan { .. },
            ..
        }
    ));
    assert!(sample.blocks[1..].iter().all(|b| plans(&b.insts) == 0));
    assert_eq!(transfers(sample), "AR");

    // A plan that is returned is built as well, not entered.
    let program = lower_source(&position("built in a function").source());
    let make = named(&program, "make");
    assert_eq!(transfers(make), "");
    assert_eq!(plans(&make.blocks[0].insts), 1);
    assert!(matches!(make.blocks[0].term, Terminator::Return { .. }));
}

/// `docs/spec/06-runtime.md`, "Callable contract execution" and "Cold plans
/// and invocation identity": "A `requires … else` runs on each one."
#[test]
fn a_guard_runs_at_each_await() {
    let declarations = "proc guarded takes {n: U8} returns r: U8
        requires (isOne n) else 7u8
        do let _ be (probe) endlet return n endproc";
    for (body, result, entered) in [
        (
            "let first be await refused endlet let second be await allowed endlet",
            [7, 1],
            "guarded:2 isOne:2 guarded:3 isOne:3 probe:3",
        ),
        // The order is that of the awaits, not that of the constructions.
        (
            "let first be await allowed endlet let second be await refused endlet",
            [1, 7],
            "guarded:2 isOne:2 probe:2 guarded:3 isOne:3",
        ),
        // One plan answers its guard at each await.
        (
            "let first be await allowed endlet let second be await allowed endlet",
            [1, 1],
            "guarded:2 isOne:2 probe:2 guarded:3 isOne:3 probe:3",
        ),
        // Building two plans evaluates nothing.
        (
            "let first be 1u8 endlet let second be 1u8 endlet",
            [1, 1],
            "",
        ),
    ] {
        let program = lower_source(&format!(
            "{COMMON}\n{declarations}
            proc sample returns r: (List U8) do
              let refused be (guarded 0u8) endlet
              let allowed be (guarded 1u8) endlet
              {body}
              return [first second]
            endproc"
        ));
        for quota in [1, UNBOUNDED] {
            let run = stepped(&program, quota);
            assert_eq!(run.bytes, result, "{body}");
            let visits = run
                .visits
                .iter()
                .map(|visit| format!("{}:{}", visit.name, visit.ordinal))
                .collect::<Vec<_>>()
                .join(" ");
            assert_eq!(visits, format!("sample:1 {entered}").trim_end(), "{body}");
        }
    }
}

/// `docs/spec/06-runtime.md`, "Tail calls": every `await` in tail position
/// replaces its activation.
#[test]
fn a_tail_await_is_a_tail_call() {
    for (name, expected) in [
        ("awaited in tail position", "CR"),
        ("awaited at the end of a returned block", "CR"),
        ("awaited in the tail of a fallback", "CCR"),
        // The value of the second is used after it.
        ("awaited before a use of the value", "CA"),
        ("awaited in another procedure", "CA"),
    ] {
        let program = lower_source(&position(name).source());
        assert_eq!(transfers(named(&program, "outer")), expected, "{name}");
    }
    let program = lower_source(&deep());
    assert_eq!(transfers(named(&program, "sample")), "CR");
    let spin = transfers(named(&program, "spin"));
    assert_eq!(spin, format!("C{}", "R".repeat(17)));
}

/// The chain holds one frame, beside that of the `probe` each body enters.
/// The parent of each invocation is the one it replaced.
#[test]
fn tail_awaits_run_in_constant_space() {
    let program = lower_source(&deep());
    let bare = lower_source(&deep().replace("let _ be probe() endlet\n", "\n"));
    let expected = std::iter::once((1, None))
        .chain((1..=DEEP).map(|parent| (parent + 1, Some(parent))))
        .collect::<Vec<_>>();
    for quota in [1, UNBOUNDED] {
        let run = stepped(&program, quota);
        assert_eq!(run.bytes, [5]);
        assert_eq!(run.tail_transfers, DEEP);
        assert!(invocations(&run) == expected, "quota {quota}");
        let run = stepped(&bare, quota);
        assert_eq!(run.bytes, [5]);
        assert_eq!(run.max_depth, 1);
        let visits = run.visits.iter().map(|v| (v.ordinal, v.parent));
        assert!(visits.eq(expected.iter().copied()), "quota {quota}");
    }
}

/// `docs/spec/07-diagnostics-and-conformance.md`: "A pending `ensures …
/// else` or widening prevents a tail transfer."
#[test]
fn a_pending_exit_guard_prevents_the_tail_transfer() {
    let source = position("awaited under a pending exit guard").source();
    let program = lower_source(&source);
    let outer = named(&program, "outer");
    // The probe, the predicate of the exit guard, and the await.
    let mut kinds = transfers(outer).chars().collect::<Vec<_>>();
    kinds.sort_unstable();
    assert_eq!(kinds, ['A', 'C', 'C']);
    let (awaited, resume) = outer
        .blocks
        .iter()
        .find_map(|block| match block.term {
            Terminator::Call {
                callee: Callee::Plan { .. },
                dst,
                resume,
                ..
            } => Some((dst, resume)),
            _ => None,
        })
        .unwrap();
    let Terminator::Jump(exit) = outer.blocks[resume.index()].term else {
        panic!("{program}")
    };
    let Terminator::Call {
        callee: Callee::Direct(predicate),
        resume,
        ..
    } = outer.blocks[exit.index()].term
    else {
        panic!("{program}")
    };
    assert_eq!(program.functions[predicate.index()].name, "app.core.isOne");
    let Terminator::Branch { then_block, .. } = outer.blocks[resume.index()].term
    else {
        panic!("{program}")
    };
    // The candidate the true edge returns is what the await wrote.
    assert!(matches!(
        outer.blocks[then_block.index()].term,
        Terminator::Return { value } if value == awaited
    ));

    // Without the guard the same body ends in the transfer.
    let program = lower_source(&source.replace("ensures isOne(r) else 9u8", ""));
    assert_eq!(transfers(named(&program, "outer")), "CR");
}

/// The creator and record are gone before either await. Only evaluation of
/// the callee and argument belongs to invocation 1.
#[test]
fn a_stored_plan_keeps_its_callee_and_operand() {
    let program = lower_source(
        "
        proc echo takes {x: U8} returns r: U8 do return x endproc
        fn choose returns f: (Proc {U8} U8) do return echo endfn
        fn operand returns r: U8 do return 7u8 endfn
        type Held of {plan: (Intent U8)} endtype
        fn prepare returns r: Held do
          return (Held plan = ((choose) (operand)))
        endfn
        proc sample returns r: (List U8) do
          let plan be (prepare).plan endlet
          let first be await plan endlet
          let second be await plan endlet
          return [first second]
        endproc",
    );
    for quota in [1, UNBOUNDED] {
        let run = stepped(&program, quota);
        assert_eq!(run.bytes, [7, 7]);
        let visits = run
            .visits
            .iter()
            .map(|v| (v.name.as_str(), v.ordinal, v.parent))
            .collect::<Vec<_>>();
        assert_eq!(
            visits,
            [
                ("sample", 1, None),
                ("prepare", 1, None),
                ("choose", 1, None),
                ("operand", 1, None),
                ("echo as a value", 2, Some(1)),
                ("echo", 2, Some(1)),
                ("echo as a value", 3, Some(1)),
                ("echo", 3, Some(1)),
            ]
        );
    }
}

/// The entry is entered by the launch, so its own guards and body are those of
/// any procedure, and no plan of it exists.
#[test]
fn an_entry_that_is_a_procedure() {
    for (guards, result) in [
        ("", 3),
        ("requires isOne(0u8) else 7u8", 7),
        ("ensures isOne(r) else 9u8", 9),
    ] {
        let program = lower_source(&format!(
            "{COMMON} proc sample returns r: U8 {guards} do return 3u8 endproc"
        ));
        assert!(
            program
                .functions
                .iter()
                .flat_map(|f| &f.blocks)
                .flat_map(|b| &b.insts)
                .all(|inst| !matches!(inst, Inst::Plan { .. }))
        );
        for quota in [1, UNBOUNDED] {
            let run = stepped(&program, quota);
            assert_eq!(run.bytes, [result], "{guards}");
            assert!(
                run.visits
                    .iter()
                    .all(|v| (v.ordinal, v.parent) == (1, None))
            );
        }
    }
}

#[test]
fn propagation_inspects_an_await_before_running_the_next_plan() {
    let code = lower_source(
        "
        proc first takes {pass: Bool} returns r: (Option U8) do
          if pass then return (Option.some value = 3u8) else return (Option.none) endif
        endproc
        proc later returns r: U8 do return 5u8 endproc
        proc attempt takes {pass: Bool} returns r: (Option (List U8)) do
          return (Option.some value = [1u8 try await (first pass) await (later)])
        endproc
        proc sample returns r: (List U8) do
          let (Option.none) be await (attempt false) else return [] endlet
          let (Option.some value = xs) be await (attempt true) else return [] endlet
          return xs
        endproc",
    );
    for quota in [1, UNBOUNDED] {
        let run = stepped(&code, quota);
        assert_eq!(run.bytes, [1, 3, 5]);
        assert_eq!(
            run.visits
                .iter()
                .map(|v| v.name.as_str())
                .collect::<Vec<_>>(),
            ["sample", "attempt", "first", "attempt", "first", "later"]
        );
    }
}

#[test]
fn divergence_selects_only_the_live_procedure() {
    let code = lower_source(
        "fn loopForever returns r: Never do return (loopForever) endfn
         proc spin returns r: Never do return (loopForever) endproc
         proc selected returns r: U8 do return 7u8 endproc
         proc sample returns r: (List U8) do
           let x be if false then await (spin) else await (selected) endif endlet
           return [x]
         endproc",
    );
    for quota in [1, UNBOUNDED] {
        let run = stepped(&code, quota);
        assert_eq!(run.bytes, [7]);
        assert_eq!(
            run.visits
                .iter()
                .map(|v| v.name.as_str())
                .collect::<Vec<_>>(),
            ["sample", "selected"]
        );
    }
    let sample = named(&code, "sample");
    assert_eq!(
        sample
            .blocks
            .iter()
            .filter(|b| matches!(b.term, Terminator::Trap { .. }))
            .count(),
        1
    );
}

#[test]
fn fallback_awaits_one_subject_and_only_the_selected_procedure() {
    for (pass, selected, expected) in [("true", "success", 7), ("false", "failure", 3)]
    {
        let program = lower_source(&format!(
            "proc subject takes {{pass: Bool}} returns r: (Option U8) do
               if pass then return (Option.some value = 7u8) else return (Option.none) endif
             endproc
             proc success takes {{n: U8}} returns r: U8 do return n endproc
             proc failure returns r: U8 do return 3u8 endproc
             proc sample returns r: (List U8) do
               let (Option.some value = n) be await (subject {pass}) else
                 return [await (failure)]
               endlet
               return [await (success n)]
             endproc"
        ));
        for quota in [1, UNBOUNDED] {
            let run = stepped(&program, quota);
            assert_eq!(run.bytes, [expected]);
            assert_eq!(
                run.visits
                    .iter()
                    .map(|v| v.name.as_str())
                    .collect::<Vec<_>>(),
                ["sample", "subject", selected]
            );
        }
    }
}
