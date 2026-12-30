//! `docs/spec/06-runtime.md`, "Tail calls", row by row, on the stepper at a
//! quota of one and unbounded. In a tail position a program keeps one peak of
//! activations and of live storage at 10,000 and at 100,000 hops; in any other
//! place its activations grow with its depth.

use vibra_nexus::{Cell, UNBOUNDED};

use crate::tail_values::{Measured, at_depth, lowered, measured};
use crate::tails::{
    CALLEES, ENDINGS, OTHER_POSITIONS, TAIL_POSITIONS, after, dispatched, positioned,
    tried,
};

/// The runs of `source`, whose result is its depth, at each of `depths`.
fn runs(name: &str, source: &str, depths: [u32; 2]) -> [Measured; 2] {
    depths.map(|depth| {
        let program = lowered(&at_depth(&[("core", source)], depth));
        let [one, unbounded] = [1, UNBOUNDED].map(|quota| measured(&program, quota));
        assert_eq!(one, unbounded, "{name} at {depth}: the quota");
        assert_eq!(one.result, Cell::i32(depth), "{name} at {depth}");
        one
    })
}

/// Nothing if `source` has the same peaks at both depths.
fn bounded(name: &str, source: &str) -> Option<String> {
    bounded_by(4, name, source)
}

/// [`bounded`], with at most `most` activations.
fn bounded_by(most: usize, name: &str, source: &str) -> Option<String> {
    let [few, many] = runs(name, source, [10_000, 100_000]);
    let same = (few.peak_frames, few.peak_live) == (many.peak_frames, many.peak_live)
        && few.peak_frames <= most
        && many.tail_transfers >= 100_000;
    (!same).then(|| format!("{name}: {few:?} {many:?}"))
}

fn all_bounded(awaits: bool) {
    let grown = TAIL_POSITIONS
        .iter()
        .filter_map(|(name, body)| bounded(name, &positioned(body, "", awaits)))
        .collect::<Vec<_>>();
    assert!(grown.is_empty(), "{}", grown.join("\n"));
}

#[test]
fn a_call_in_every_tail_position_replaces_the_activation() {
    all_bounded(false);
}

#[test]
fn an_await_in_every_tail_position_replaces_the_activation() {
    all_bounded(true);
}

fn all_callees(awaits: bool) {
    let grown = CALLEES
        .iter()
        .filter_map(|(name, body)| {
            // The order of `Str` is library source: under the activation that
            // looks its key up stand `compareLexicographic`, `Iter.next` of the
            // text and `Iter.next` of its scalars.
            let most = if body.contains("Dict(Str") { 5 } else { 4 };
            bounded_by(most, name, &dispatched(body, awaits))
        })
        .collect::<Vec<_>>();
    assert!(grown.is_empty(), "{}", grown.join("\n"));
}

#[test]
fn a_tail_call_replaces_the_activation_whatever_its_callee() {
    all_callees(false);
}

#[test]
fn a_tail_await_replaces_the_activation_whatever_its_callee() {
    all_callees(true);
}

/// A `fn` whose result is a plan is a call like any other: `later` recurses
/// in tail position and the last activation builds the plan.
#[test]
fn a_tail_call_whose_result_is_a_plan_replaces_the_activation() {
    let source = "proc done takes {acc: I32} returns r: I32 do return acc endproc
        fn later takes {n: I32 acc: I32} returns r: (Intent I32) do
          return if (Equatable.equal n 0i32) then (done acc)
            else (later (I32.sub n 1i32) (I32.add acc 1i32)) endif endfn
        proc sample returns r: I32 do return await (later DEPTH 0i32) endproc";
    assert_eq!(bounded("a plan", source), None);
}

/// A plan held by the outgoing activation alone, in a record or an operand,
/// survives the transfer that awaits it.
#[test]
fn a_tail_await_of_a_held_plan_replaces_the_activation() {
    for (name, step) in [
        ("a field", "return await Held(plan: next).plan"),
        ("a parameter", "return await run(next)"),
        ("a variable", "return await next"),
    ] {
        let source = format!(
            "type Held of {{plan: (Intent I32)}} endtype
            proc run takes {{plan: (Intent I32)}} returns r: I32 do return await plan endproc
            proc hop takes {{n: I32 acc: I32}} returns r: I32 do
              if (Equatable.equal n 0i32) then return acc endif
              let next be (hop (I32.sub n 1i32) (I32.add acc 1i32)) endlet
              {step} endproc
            proc sample returns r: I32 do return await (hop DEPTH 0i32) endproc"
        );
        assert_eq!(bounded(name, &source), None);
    }
}

/// Every place that is no tail position keeps one activation per hop.
#[test]
fn a_call_or_an_await_with_work_after_it_keeps_its_activation() {
    for awaits in [false, true] {
        let mut programs = OTHER_POSITIONS
            .map(|(name, guard, body)| (name, positioned(body, guard, awaits)))
            .to_vec();
        programs.push(("the operand of try", tried(awaits)));
        for (name, source) in programs {
            let [few, many] = runs(name, &source, [500, 5_000]);
            assert!(few.peak_frames > 500, "{name}, {awaits}: {few:?}");
            assert!(many.peak_frames > 5_000, "{name}, {awaits}: {many:?}");
            assert!(many.peak_live > few.peak_live, "{name}, {awaits}");
        }
    }
}

/// C2: reboxing and widening are work after the return, so the activation
/// that does either stays while the member runs, and none stays when the
/// result is passed on. The member itself recurses in tail position, so the
/// depth costs nothing in any of them.
#[test]
fn reboxing_and_widening_keep_one_activation_and_no_other_ending_does() {
    for awaits in [false, true] {
        let peaks = ENDINGS.map(|(name, _, last)| {
            let [few, many] = runs(name, &after(last, awaits), [10_000, 100_000]);
            assert_eq!(few.peak_frames, many.peak_frames, "{name}, {awaits}");
            assert_eq!(few.peak_live, many.peak_live, "{name}, {awaits}");
            few.peak_frames
        });
        let [passed, reboxed, plain, widened] = peaks;
        assert_eq!(reboxed, passed + 1, "{awaits}: {peaks:?}");
        assert_eq!(widened, plain + 1, "{awaits}: {peaks:?}");
    }
}

/// Where the two transfers per hop of a call through a value with an addition
/// after it come from: `I32.add` is a call in tail position itself, and the
/// wrapper of a function value transfers to its function. The call that has
/// work after it is neither: with a `let` in place of the addition, a direct
/// call leaves only the transfer of `sample`.
#[test]
fn the_transfers_of_pending_work_are_the_operation_and_the_wrapper() {
    let table = "type Table of {step: (Fn {Table I32 I32} I32)} endtype
        fn sample returns r: I32 do return (go (Table step = go) DEPTH 0i32) endfn
        fn go takes {t: Table n: I32 acc: I32} returns r: I32 do
          if (Equatable.equal n 0i32) then return acc endif
          BODY endfn";
    let step = "t.step(t I32.sub(n 1i32) I32.add(acc 1i32))";
    let let_ = format!("let x be {step} endlet return x");
    let add = format!("return I32.add({step} 0i32)");
    let direct = |body| positioned(body, "", false);
    for (name, source, per_hop) in [
        ("direct, let", direct(OTHER_POSITIONS[0].2), 0),
        ("direct, operation", direct(OTHER_POSITIONS[1].2), 1),
        ("value, let", table.replace("BODY", &let_), 1),
        ("value, operation", table.replace("BODY", &add), 2),
    ] {
        for (depth, run) in
            [100, 1_000]
                .into_iter()
                .zip(runs(name, &source, [100, 1_000]))
        {
            assert_eq!(run.tail_transfers, per_hop * depth + 1, "{name}");
        }
    }
}
