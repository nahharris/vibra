//! Invocation guards: each await of a saved plan is an invocation that
//! evaluates the callee's precondition and postcondition afresh, and building,
//! copying or storing the plan evaluates neither.
//!
//! `docs/spec/06-runtime.md`, "Callable contract execution" and "Cold plans
//! and invocation identity"; `docs/spec/03-effects.md`, "Cold plans and
//! performed rows"; `docs/spec/02-type-system.md`, "Guards with `else`".

use vibra_exec::{Inst, Program};
use vibra_nexus::UNBOUNDED;

use super::guards::{between, consequences_at};
use crate::support::{Visit, checked, lowered, stepped};

/// The guarded procedure and what it calls. Its body awaits `step`, so the
/// body resumes inside its own invocation before it returns, and the guards
/// must not run again there. Every result is a list, so a consequence and a
/// replaced candidate are storage the run must release.
const GUARDED: &str = "
    fn probe returns r: Void do return void endfn
    fn allowed takes {n: U8} returns b: Bool do return (Equatable.equal n 1u8) endfn
    fn denied returns r: (List U8) do return [7u8] endfn
    fn never takes {r: (List U8)} returns b: Bool do return (Bool.false) endfn
    fn replace returns r: (List U8) do return [9u8] endfn
    fn body takes {n: U8} returns r: (List U8) do return [n 2u8] endfn
    fn head takes {xs: (List U8)} returns r: U8 do
      return match xs case [x] x case [x _] x case _ 0u8 endmatch
    endfn
    proc step takes {n: U8} returns r: U8 do return n endproc
    proc guarded takes {n: U8} returns r: (List U8)
      requires (allowed n) else (denied)
      ensures (never r) else (replace)
      do
        let _ be (probe) endlet
        let got be await (step n) endlet
        return (body got)
    endproc";

/// The functions of `app.core` entered, in order, each with its invocation.
fn visits(run: &[Visit]) -> String {
    run.iter()
        .map(|visit| match visit.parent {
            Some(parent) => format!("{}:{}<{parent}", visit.name, visit.ordinal),
            None => format!("{}:{}", visit.name, visit.ordinal),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn source(statements: &str) -> String {
    format!(
        "{GUARDED}
        proc sample returns r: (List U8) do
          {statements}
        endproc"
    )
}

/// The `Plan` instructions of `program`.
fn plans(program: &Program) -> usize {
    program
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.insts)
        .filter(|inst| matches!(inst, Inst::Plan { .. }))
        .count()
}

/// Two awaits of one saved plan whose `requires … else` fails: two
/// invocations, each answering the guard once with its own consequence. The
/// body (its `probe` and its awaited `step`) and the `ensures`, which would
/// replace the consequence, never run. A passing plan awaited afterwards takes
/// the next ordinal, so the two refused invocations are taken and not missing,
/// though nothing of them can be seen in a trace.
#[test]
fn a_saved_plan_refused_twice_is_two_invocations_and_no_body() {
    let source = source(
        "let refused be guarded(0u8) endlet
         let copy be refused endlet
         let first be await refused endlet
         let second be await copy endlet
         let third be await guarded(1u8) endlet
         return [head(first) head(second) head(third)]",
    );
    let program = lowered(&checked(&source).1);
    consequences_at(
        &program,
        &source,
        between(&source, "proc guarded", "endproc"),
    );
    for quota in [1, UNBOUNDED] {
        // `stepped` holds the run to no live storage at its end.
        let run = stepped(&program, quota);
        assert_eq!(run.bytes, [7, 7, 9], "quota {quota}");
        assert_eq!(
            visits(&run.visits),
            "sample:1 \
             guarded:2<1 allowed:2<1 denied:2<1 \
             guarded:3<1 allowed:3<1 denied:3<1 \
             guarded:4<1 allowed:4<1 probe:4<1 step:5<4 body:4<1 never:4<1 \
             replace:4<1 head:1 head:1 head:1",
            "quota {quota}"
        );
    }
}

/// Two awaits of one saved plan whose `requires` holds and whose `ensures …
/// else` replaces the candidate: each reaches the body once, resumes after its
/// own nested await without asking the entry guard again, and replaces its own
/// candidate once. The nested invocation's parent is the one it ran in.
#[test]
fn a_saved_plan_that_passes_twice_runs_its_body_and_exit_guard_once_each() {
    let source = source(
        "let passing be guarded(1u8) endlet
         let first be await passing endlet
         let second be await passing endlet
         return [head(first) head(second)]",
    );
    let program = lowered(&checked(&source).1);
    for quota in [1, UNBOUNDED] {
        let run = stepped(&program, quota);
        assert_eq!(run.bytes, [9, 9], "quota {quota}");
        assert_eq!(
            visits(&run.visits),
            "sample:1 \
             guarded:2<1 allowed:2<1 probe:2<1 step:3<2 body:2<1 never:2<1 replace:2<1 \
             guarded:4<1 allowed:4<1 probe:4<1 step:5<4 body:4<1 never:4<1 replace:4<1 \
             head:1 head:1",
            "quota {quota}"
        );
    }
}

/// Building, copying and storing guarded plans evaluates no guard and takes no
/// ordinal: a run that awaits none of them enters only `sample`, and one that
/// awaits only the last gives it ordinal 2.
#[test]
fn building_and_copying_a_guarded_plan_runs_no_precondition() {
    let held = "type Held of {plan: (Intent (List U8))} endtype";
    for (statements, result, expected) in [
        (
            "let refused be guarded(0u8) endlet
             let passing be guarded(1u8) endlet
             let both be [refused passing] endlet
             let copy be passing endlet
             let kept be Held(plan: copy) endlet
             return [5u8]",
            vec![5],
            "sample:1",
        ),
        (
            "let refused be guarded(0u8) endlet
             let kept be Held(plan: guarded(1u8)) endlet
             let copy be refused endlet
             let got be await kept.plan endlet
             return [head(got)]",
            vec![9],
            "sample:1 guarded:2<1 allowed:2<1 probe:2<1 step:3<2 body:2<1 \
             never:2<1 replace:2<1 head:1",
        ),
    ] {
        let source = format!("{held}\n{}", source(statements));
        let program = lowered(&checked(&source).1);
        assert!(plans(&program) >= 2, "{program}");
        for quota in [1, UNBOUNDED] {
            let run = stepped(&program, quota);
            assert_eq!(run.bytes, result, "quota {quota}");
            assert_eq!(visits(&run.visits), expected, "quota {quota}");
        }
    }
}
