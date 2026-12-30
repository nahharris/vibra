//! `docs/spec/03-effects.md`, "Cold plans and performed rows", and
//! `docs/spec/06-runtime.md`, "Cold plans and invocation identity" and
//! "Tail calls": a plan built through an interface value keeps the receiver
//! the interface value held, its row and, for a package receiver, the held
//! descriptor. Each `await` is a new invocation of the selected member, and
//! reboxing its `Self` positions is work after it.

use vibra_exec::{Callee, Function, Inst, ObjectKind, Program, Terminator};
use vibra_nexus::UNBOUNDED;

use crate::support::{checked, lowered, stepped};

fn lower_source(source: &str) -> Program {
    lowered(&checked(source).1)
}

fn insts(function: &Function) -> impl Iterator<Item = &Inst> {
    function.blocks.iter().flat_map(|block| &block.insts)
}

#[track_caller]
fn named<'a>(program: &'a Program, name: &str) -> &'a Function {
    program
        .functions
        .iter()
        .find(|function| function.name == name)
        .unwrap_or_else(|| panic!("no {name} in\n{program}"))
}

/// The transfers of `function` in block order: `C` and `T` for a call and a
/// tail call of a function, `A` and `R` for those of a plan.
fn transfers(function: &Function) -> String {
    function
        .blocks
        .iter()
        .filter_map(|block| match block.term {
            Terminator::Call { callee, .. } => Some(match callee {
                Callee::Plan { .. } => 'A',
                _ => 'C',
            }),
            Terminator::TailCall { callee, .. } => Some(match callee {
                Callee::Plan { .. } => 'R',
                _ => 'T',
            }),
            _ => None,
        })
        .collect()
}

/// A package interface with one procedure member, and two package types
/// that implement it: `Counter` gives its ticks and `Late` its value plus
/// 100.
const CLOCK: &str = "
interface Clock
  proc now takes {clock: Self} returns at: U8 endproc
endinterface
type Counter of {ticks: U8}
  impl Clock
    proc now takes {clock: Self} returns at: U8 do return clock.ticks endproc
  endimpl
endtype
type Late of U8
  impl Clock
    proc now takes {clock: Self} returns at: U8 do
      let (Late n) be clock endlet
      return (U8.add n 100u8)
    endproc
  endimpl
endtype
type Stored of {plan: (Intent U8 {Clock})} endtype
fn prepare takes {clock: Clock} returns r: Stored do return (Stored plan = (Clock.now clock)) endfn
";

/// Two plans are built through interface values by a function and stored in
/// a record, after which neither interface value is in scope. Each await of
/// a plan enters the member of the receiver it was built over, as a new
/// invocation whose parent is the awaiting body; the host is never asked.
#[test]
fn repeated_awaits_retain_the_held_receiver() {
    let program = lower_source(&format!(
        "{CLOCK}
        proc sample returns r: (List U8) performs {{Clock}} do
          let pa be (prepare (Counter ticks = 3u8)).plan endlet
          let pb be (prepare (Late 4u8)).plan endlet
          let x be await pa endlet
          let y be await pb endlet
          let z be await pa endlet
          return [x y z]
        endproc"
    ));
    // Building the plan enters nothing: `prepare` selects the member and
    // stores the plan, with no transfer.
    let prepare = named(&program, "app.core.prepare");
    assert_eq!(transfers(prepare), "", "{program}");
    assert_eq!(
        insts(prepare)
            .filter(|inst| matches!(inst, Inst::Select { .. }))
            .count(),
        1,
        "{program}"
    );
    assert_eq!(
        insts(prepare)
            .filter(|inst| matches!(inst, Inst::Plan { .. }))
            .count(),
        1,
        "{program}"
    );
    // No member of `Clock` is bound for a grant, so nothing tests the
    // receiver.
    assert!(
        !program
            .functions
            .iter()
            .flat_map(insts)
            .any(|inst| matches!(inst, Inst::Sealed { .. })),
        "{program}"
    );
    assert_eq!(transfers(named(&program, "app.core.sample")), "CCAAA");
    for quota in [1, UNBOUNDED] {
        let run = stepped(&program, quota);
        assert_eq!(run.bytes, [3, 104, 3], "quota {quota}");
        let members = run
            .visits
            .iter()
            .filter(|visit| visit.name.ends_with(".now"))
            .map(|visit| (visit.name.as_str(), visit.ordinal, visit.parent))
            .collect::<Vec<_>>();
        assert_eq!(
            members,
            [
                ("Counter.Clock.now", 2, Some(1)),
                ("Late.Clock.now", 3, Some(1)),
                ("Counter.Clock.now", 4, Some(1)),
            ],
            "quota {quota}"
        );
    }
}

/// `Source.take` returns `{U8 Self}`. Its plan is built by a function and
/// awaited later, so the reboxing is deferred to each await: the plan's body
/// calls the member, which is no tail call, and boxes the remainder with the
/// held descriptor after it returns. The remainder holds the type it started
/// from, so a second plan over it runs the same member again.
#[test]
fn a_deferred_rebox_keeps_its_continuation_live() {
    let program = lower_source(
        "
        interface Source
          proc take takes {source: Self} returns r: {U8 Self} endproc
        endinterface
        type Count of U8
          impl Source
            proc take takes {source: Self} returns r: {U8 Self} do
              let (Count n) be source endlet
              return {n (Count (U8.add n 1u8))}
            endproc
          endimpl
        endtype
        type Stored of {plan: (Intent {U8 Source} {Source})} endtype
        fn prepare takes {source: Source} returns r: Stored do
          return (Stored plan = (Source.take source))
        endfn
        proc again takes {source: Source} returns r: {U8 Source} performs {Source} do
          return await (Source.take source)
        endproc
        proc sample returns r: (List U8) performs {Source} do
          let plan be (prepare (Count 1u8)).plan endlet
          let {a second} be await plan endlet
          let {b third} be await (again second) endlet
          let {c _} be await plan endlet
          let {d _} be await (prepare third).plan endlet
          return [a b c d]
        endproc",
    );
    // The plan's body: the member is called, and the box is built in the
    // block the call resumes at.
    let reboxed = program
        .functions
        .iter()
        .filter(|function| function.name.starts_with("rebox the result"))
        .collect::<Vec<_>>();
    assert!(!reboxed.is_empty(), "{program}");
    for body in reboxed {
        assert_eq!(transfers(body), "C", "{program}");
        let resume = body
            .blocks
            .iter()
            .find_map(|block| match block.term {
                Terminator::Call {
                    callee: Callee::Indirect(_, _),
                    resume,
                    ..
                } => Some(resume),
                _ => None,
            })
            .unwrap();
        let boxes = body.blocks[resume.index()..]
            .iter()
            .flat_map(|block| &block.insts)
            .filter(|inst| {
                matches!(
                    inst,
                    Inst::Build {
                        kind: ObjectKind::Interface,
                        ..
                    }
                )
            })
            .count();
        assert_eq!(boxes, 1, "{program}");
    }
    // `again` awaits in tail position: the invocation replaces it, and the
    // reboxing stays with the plan's own body.
    assert_eq!(
        transfers(named(&program, "app.core.again")),
        "R",
        "{program}"
    );
    for quota in [1, UNBOUNDED] {
        let run = stepped(&program, quota);
        assert_eq!(run.bytes, [1, 2, 1, 3], "quota {quota}");
        let takes = run
            .visits
            .iter()
            .filter(|visit| visit.name == "Count.Source.take")
            .count();
        assert_eq!(takes, 4, "quota {quota}");
    }
}

/// A plan whose result has no `Self` position is awaited in tail position:
/// the plan's body passes its operands to the selected member in tail
/// position, so a recursion through the interface value runs in constant
/// activation space.
#[test]
fn an_eligible_tail_await_is_not_reboxed() {
    let source = |count: u8| {
        format!(
            "
            interface Spin
              proc spin takes {{value: Self count: U8}} returns r: U8 endproc
            endinterface
            type Loop of U8
              impl Spin
                proc spin takes {{value: Self count: U8}} returns r: U8 do
                  if (Equatable.equal count 0u8) then
                    let (Loop n) be value endlet
                    return n
                  else
                    let held: Spin be value endlet
                    return await (Spin.spin held (U8.sub count 1u8))
                  endif
                endproc
              endimpl
            endtype
            proc sample returns r: U8 performs {{Spin}} do
              let held: Spin be (Loop 5u8) endlet
              return await (Spin.spin held {count}u8)
            endproc"
        )
    };
    let program = lower_source(&source(200));
    assert!(
        !program
            .functions
            .iter()
            .any(|function| function.name.starts_with("rebox the result")),
        "{program}"
    );
    assert_eq!(
        transfers(named(&program, "app.core.sample")),
        "R",
        "{program}"
    );
    let applied = program
        .functions
        .iter()
        .filter(|function| function.name.starts_with("apply a procedure value"))
        .collect::<Vec<_>>();
    assert!(!applied.is_empty(), "{program}");
    for body in applied {
        assert_eq!(transfers(body), "T", "{program}");
    }
    let short = lower_source(&source(2));
    for quota in [1, UNBOUNDED] {
        let run = stepped(&program, quota);
        assert_eq!(run.bytes, [5], "quota {quota}");
        assert!(run.tail_transfers >= 200, "quota {quota}");
        let few = stepped(&short, quota);
        assert_eq!(few.bytes, [5], "quota {quota}");
        assert_eq!(run.max_depth, few.max_depth, "quota {quota}");
    }
}
