//! Destructuring: `docs/spec/01-source-language.md`, "Patterns" and
//! "`fn` and `proc`"; `docs/spec/02-type-system.md`, "Coverage";
//! `docs/spec/06-runtime.md`, "Evaluation" (`let` evaluates its initializer
//! once; tuple components are obtained by pattern) and "Reclamation"
//! (dropping a parent does not invalidate a live child).
//!
//! A parameter pattern and a local `let` pattern take a product apart through
//! the same one-arm irrefutable `match`. Bindings are published only after
//! every projection. Expected values are written from those rules, never
//! taken from a run.

use vibra_exec::{Inst, Program};
use vibra_ir::Value;
use vibra_lower::{form, lower};

use crate::source::agrees;
use crate::support::{checked, refused_by_checker};

/// The cell indices of the projections of `program`, in instruction order.
fn indices(program: &Program) -> Vec<u32> {
    program
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.insts)
        .filter_map(|inst| match inst {
            Inst::Cell { index, .. } => Some(*index),
            _ => None,
        })
        .collect()
}

/// Lowers `source` after the interpreter and the stepper agree on `expected`.
#[track_caller]
fn binds(source: &str, expected: Value) -> Program {
    agrees(source, expected)
}

/// A reverse-written record parameter and the same local pattern agree, and
/// each reads the declaration cell of the selected field.
#[test]
fn a_reverse_written_record_parameter_and_local_pattern_agree() {
    let parameter = "
        fn fromParam takes {{b = y a = x}: {a: U8 b: U8}} returns r: U8 do
          return x
        endfn
        fn sample returns r: U8 do
          return (fromParam {b = 9u8 a = 3u8})
        endfn";
    let local = "
        fn fromLocal takes {p: {a: U8 b: U8}} returns r: U8 do
          let {b = y a = x} be p endlet
          return x
        endfn
        fn sample returns r: U8 do
          return (fromLocal {b = 9u8 a = 3u8})
        endfn";
    let from_param = binds(parameter, Value::U8(3));
    let from_local = binds(local, Value::U8(3));
    // Canonical storage: `a` is cell 0, `b` is cell 1. Each pattern writes
    // `b` first, then `a`.
    assert_eq!(indices(&from_param), [1, 0]);
    assert_eq!(indices(&from_local), [1, 0]);

    let declared = "
        type Pair of {a: U8 b: U8} endtype
        fn fromParam takes {(Pair b = y a = x): Pair} returns r: U8 do
          return x
        endfn
        fn sample returns r: U8 do
          return (fromParam (Pair a = 3u8 b = 9u8))
        endfn";
    let from_declared = binds(declared, Value::U8(3));
    // Declaration order: `a` is cell 0, `b` is cell 1.
    assert_eq!(indices(&from_declared), [1, 0]);
}

/// Dropping the parent after a destructuring `let` leaves the selected child
/// live: the run returns that child and ends with nothing live.
#[test]
fn dropping_the_parent_leaves_the_selected_child_live() {
    let source = "
        type User of {name: Str id: U8} endtype
        fn sample returns r: Str do
          let (User name = n id = _) be (User name = \"Ada\" id = 1u8) endlet
          return n
        endfn";
    binds(source, Value::Str("Ada".to_owned()));
}

/// A nested product projects through each parent, a discarded child is not
/// bound, and a tuple parameter uses the same path as a local `let`.
#[test]
fn a_nested_product_and_a_discarded_child_bind_only_the_named_cells() {
    let nested = "
        fn sample returns r: U8 do
          let {{a b} {c = x}} be {{1u8 2u8} {c = 7u8}} endlet
          return x
        endfn";
    binds(nested, Value::U8(7));

    let discarded = "
        fn sample returns r: U8 do
          let {_ b} be {1u8 4u8} endlet
          return b
        endfn";
    binds(discarded, Value::U8(4));

    let parameter = "
        fn pick takes {{{a b} c}: {{U8 U8} U8}} returns r: U8 do return b endfn
        fn sample returns r: U8 do return (pick {{1u8 5u8} 9u8}) endfn";
    binds(parameter, Value::U8(5));
}

/// A refutable parameter pattern never reaches the lowering: the checker
/// refuses it. A packed `Str` wrapper pattern unpacks the scalars of the text.
#[test]
fn a_refutable_parameter_is_refused_and_a_packed_wrapper_unpacks() {
    let diagnostics = refused_by_checker(
        "fn sample takes {(Option.some value = x): (Option U8)} returns r: U8 do
          return x
        endfn",
    );
    assert!(
        diagnostics.contains("PatternRefutableBinding")
            || diagnostics.contains("refutableBinding"),
        "{diagnostics}"
    );

    assert!(form::SLICE.contains(&form::LET));
    assert!(form::SLICE.contains(&form::MATCH_ONE_ARM));
    assert!(form::REFUSED.contains(&form::OTHER_PATTERN));

    let packed = "
        fn sample returns r: Char do
          let (Str [_ second _]) be \"h\u{e9}\u{1f600}\" else return 'x' endlet
          return second
        endfn";
    binds(packed, Value::Char('\u{e9}'));
}

/// The initializer of a destructuring `let` is evaluated once.
#[test]
fn the_initializer_of_a_destructuring_let_is_evaluated_once() {
    let source = "
        fn make returns r: {U8 U8} do return {2u8 8u8} endfn
        fn sample returns r: U8 do
          let {a b} be (make) endlet
          return b
        endfn";
    let program = binds(source, Value::U8(8));
    let calls = program
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .filter(|block| {
            matches!(
                block.term,
                vibra_exec::Terminator::Call { .. }
                    | vibra_exec::Terminator::TailCall { .. }
            )
        })
        .count();
    assert_eq!(calls, 1, "{program}");
    let _ = lower(&checked(source).1).unwrap();
}
