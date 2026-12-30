//! `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Selection and dynamic
//! dispatch": a call through an interface value reads the held value and the
//! held descriptor, selects the member with that descriptor, and reboxes each
//! `Self` position of the result with a copy of the same descriptor.

use vibra_exec::{Callee, Function, Inst, ObjectKind, Program, Terminator};
use vibra_ir::Value;

use crate::source::agrees;

/// `Step`, implemented by `U8` and by `U16`. `next` returns `Self`; `size`
/// gives the held value where it is a `U16` and `8` where it is a `U8`.
const STEP: &str = "
interface Step
  fn next takes {value: Self} returns r: Self endfn
  fn size takes {value: Self} returns r: U16 endfn
  impl U8
    fn next takes {value: Self} returns r: Self do return (U8.add value 1u8) endfn
    fn size takes {value: Self} returns r: U16 do return 8u16 endfn
  endimpl
  impl U16
    fn next takes {value: Self} returns r: Self do return (U16.add value 100u16) endfn
    fn size takes {value: Self} returns r: U16 do return value endfn
  endimpl
endinterface
fn twice takes {value: Step} returns r: Step do return (Step.next (Step.next value)) endfn
fn measure takes {value: Step} returns r: U16 do return (Step.size value) endfn
";

fn named<'a>(program: &'a Program, name: &str) -> &'a Function {
    program
        .functions
        .iter()
        .find(|function| function.name.ends_with(name))
        .unwrap_or_else(|| panic!("no {name} in\n{program}"))
}

fn insts(function: &Function) -> impl Iterator<Item = &Inst> {
    function.blocks.iter().flat_map(|block| &block.insts)
}

fn boxes(function: &Function) -> usize {
    insts(function)
        .filter(|inst| {
            matches!(
                inst,
                Inst::Build {
                    kind: ObjectKind::Interface,
                    ..
                }
            )
        })
        .count()
}

/// Two held types behind one interface value type each run their own member,
/// and a reboxed result holds the type it started from: the second call
/// selects by the descriptor the first call's result was boxed with.
#[test]
fn each_held_type_runs_its_own_member_and_a_reboxed_result_keeps_it() {
    let source = format!(
        "{STEP}
fn sample returns r: U16 do
  let a: Step be 1u8 endlet
  let b: Step be 1u16 endlet
  return (U16.add (measure (twice a)) (measure (twice b)))
endfn"
    );
    // `8` for the `U8`, and `1 + 100 + 100` for the `U16`.
    let program = agrees(&source, Value::U16(209));
    assert_eq!(program.implementations.len(), 2, "{program}");
    // No member of `Step` is bound for a grant, so no call tests its receiver.
    let tests = program
        .functions
        .iter()
        .flat_map(insts)
        .any(|inst| matches!(inst, Inst::Sealed { .. }));
    assert!(!tests, "{program}");
}

/// A result with no `Self` position is the member's own result, so the call
/// in tail position is a tail transfer through the selected value.
#[test]
fn a_result_without_self_stays_a_tail_transfer() {
    let source = format!(
        "{STEP}
fn sample returns r: U16 do let a: Step be 1u8 endlet return (measure a) endfn"
    );
    let program = agrees(&source, Value::U16(8));
    let measure = named(&program, "measure");
    assert_eq!(boxes(measure), 0, "{program}");
    assert!(
        measure.blocks.iter().any(|block| matches!(
            block.term,
            Terminator::TailCall {
                callee: Callee::Indirect(_, _),
                ..
            }
        )),
        "{program}"
    );
    assert!(
        !measure
            .blocks
            .iter()
            .any(|block| matches!(block.term, Terminator::Call { .. })),
        "{program}"
    );
}

/// Reboxing is work after the member returns, so a call whose result has a
/// `Self` position is no tail call even where it is written in tail position:
/// each of the two calls of `twice` returns to a block that boxes.
#[test]
fn a_reboxed_call_in_tail_position_is_no_tail_call() {
    let source = format!(
        "{STEP}
fn sample returns r: U16 do let a: Step be 1u16 endlet return (measure (twice a)) endfn"
    );
    let program = agrees(&source, Value::U16(201));
    let twice = named(&program, "twice");
    let calls = twice
        .blocks
        .iter()
        .filter(|block| {
            matches!(
                block.term,
                Terminator::Call {
                    callee: Callee::Indirect(_, _),
                    ..
                }
            )
        })
        .count();
    assert_eq!(calls, 2, "{program}");
    assert_eq!(boxes(twice), 2, "{program}");
    assert!(
        !twice
            .blocks
            .iter()
            .any(|block| matches!(block.term, Terminator::TailCall { .. })),
        "{program}"
    );
}

/// The `Self` map: `Self` alone and under a tuple, a record, `Option`,
/// `Result` and `List` is boxed where it stands, and every other position is
/// the member's own value.
#[test]
fn every_self_position_of_the_result_is_reboxed() {
    let source = "
interface Split
  fn size takes {value: Self} returns r: U16 endfn
  fn parts
    takes {value: Self}
    returns r: {Self (Option Self) (Result U16 Self) (List Self) {left: Self right: U16}}
  endfn
  impl U16
    fn size takes {value: Self} returns r: U16 do return value endfn
    fn parts
      takes {value: Self}
      returns r: {Self (Option Self) (Result U16 Self) (List Self) {left: Self right: U16}}
      do
        return {value (Option.some value = 10u16) (Result.err error = 200u16) [3000u16 4000u16] {left = 50000u16 right = 6u16}}
    endfn
  endimpl
endinterface
fn sample returns r: U16 do
  let s: Split be 1u16 endlet
  let {a b c d e} be (Split.parts s) endlet
  let (Option.some value = bb) be b else return 0u16 endlet
  let (Result.err error = cc) be c else return 0u16 endlet
  let [d1 d2] be d else return 0u16 endlet
  let {left = l right = r} be e endlet
  let sum be (U16.add (Split.size a) (U16.add (Split.size bb) (U16.add (Split.size cc) (Split.size d1)))) endlet
  return (U16.add sum (U16.add (Split.size d2) (U16.add (Split.size l) r)))
endfn";
    // 1 + 10 + 200 + 3000 + 4000 + 50000 + 6.
    agrees(source, Value::U16(57217));
}

/// A default member through an interface value: the entry of the held
/// type's row enters the inherited body under that row, and a `Self` result
/// of the body is reboxed like any other.
#[test]
fn a_default_member_runs_under_the_held_row() {
    let source = "
interface Step
  fn next takes {value: Self} returns r: Self endfn
  fn size takes {value: Self} returns r: U16 endfn
  fn doubled takes {value: Self} returns r: U16 do return (U16.add (Step.size value) (Step.size value)) endfn
  fn twice takes {value: Self} returns r: Self do return (Step.next (Step.next value)) endfn
  impl U8
    fn next takes {value: Self} returns r: Self do return (U8.add value 1u8) endfn
    fn size takes {value: Self} returns r: U16 do return 8u16 endfn
  endimpl
  impl U16
    fn next takes {value: Self} returns r: Self do return (U16.add value 100u16) endfn
    fn size takes {value: Self} returns r: U16 do return value endfn
  endimpl
endinterface
fn both takes {value: Step} returns r: U16 do return (Step.doubled (Step.twice value)) endfn
fn sample returns r: U16 do
  let a: Step be 1u8 endlet
  let b: Step be 5u16 endlet
  return (U16.add (both a) (both b))
endfn";
    // `8 + 8` for the `U8`, and twice `5 + 100 + 100` for the `U16`.
    agrees(source, Value::U16(426));
}

/// A call through an interface value that leaves a labelled argument to its
/// default takes the default the held value's row gives it: the descriptor
/// the value holds selects the entry of the label as it selects the member.
#[test]
fn an_omitted_label_takes_the_default_of_the_held_row() {
    let source = "
interface Weigh
  type Unit endtype
  fn weigh takes {value: Self} labelled {extra: (List Unit) be []} returns r: U64 endfn
  impl U8
    type Unit of U8 endtype
    fn weigh takes {value: Self} labelled {extra: (List U8) be []} returns r: U64 do return (U64.add (List.length extra) 10u64) endfn
  endimpl
endinterface
fn measure takes {value: (Weigh Unit = U8)} returns r: U64 do return (U64.add (Weigh.weigh value) (Weigh.weigh value extra = [1u8 2u8])) endfn
fn sample returns r: U64 do
  let a: (Weigh Unit = U8) be 5u8 endlet
  return (measure a)
endfn";
    // `10 + 0` with the default, and `10 + 2` with the written list.
    let program = agrees(source, Value::U64(22));
    let selected = program
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.insts)
        .filter(|inst| matches!(inst, Inst::Select { .. }))
        .count();
    assert!(selected >= 3, "{program}");
}
