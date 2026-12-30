//! Steps of `Iter` over the library's collections
//! (`docs/spec/02-type-system.md`, "Iteration"; `docs/spec/06-runtime.md`,
//! "Character, sequence and dictionary operations"): each on the reference
//! interpreter and on the stepper at both quotas.

use vibra_ir::Value;
use vibra_ir::external::CompilerIntrinsic;

use crate::source::agrees;
use crate::support::checked;

fn case(name: &str, fields: Vec<(String, Value)>) -> Value {
    Value::Variant {
        case: name.into(),
        fields,
    }
}

fn none() -> Value {
    case("none", Vec::new())
}

/// `Option.some(value: {item rest})`.
fn step(item: Value, rest: Value) -> Value {
    case(
        "some",
        vec![("value".into(), Value::Tuple(vec![item, rest]))],
    )
}

fn bytes(items: &[u8]) -> Value {
    Value::List(items.iter().copied().map(Value::U8).collect())
}

/// `expression`, of type `ty`, after `declarations`.
#[track_caller]
fn gives(declarations: &str, ty: &str, expression: &str, expected: Value) {
    agrees(
        &format!(
            "{declarations}\nfn sample returns r: {ty} do return {expression} endfn"
        ),
        expected,
    );
}

#[test]
fn a_list_steps_to_its_first_element_and_the_rest() {
    let ty = "Option({U8 List(U8)})";
    gives(
        "",
        ty,
        "Iter.next([1u8 2u8 3u8])",
        step(Value::U8(1), bytes(&[2, 3])),
    );
    gives("", ty, "Iter.next([1u8])", step(Value::U8(1), bytes(&[])));
    let empty = "fn empty returns r: (List U8) do return [] endfn";
    gives(empty, ty, "Iter.next(empty())", none());
}

/// The item of a dict is an entry, `{K V}` inside the pair of the step, in
/// key order whatever order the pairs were written in.
#[test]
fn a_dict_steps_through_its_entries_in_key_order() {
    let ty = "Option({{I32 Str} Dict(I32 Str)})";
    let entry = |key, value: &str| {
        Value::Tuple(vec![Value::I32(key), Value::Str(value.into())])
    };
    gives(
        "",
        ty,
        "Iter.next([3i32: \"c\" 1i32: \"a\" 2i32: \"b\"])",
        step(
            entry(1, "a"),
            Value::Dict(vec![
                (Value::I32(2), Value::Str("b".into())),
                (Value::I32(3), Value::Str("c".into())),
            ]),
        ),
    );
    gives(
        "",
        ty,
        "Iter.next([1i32: \"a\"])",
        step(entry(1, "a"), Value::Dict(Vec::new())),
    );
    let empty = "fn empty returns r: (Dict I32 Str) do return [=] endfn";
    gives(empty, ty, "Iter.next(empty())", none());
}

/// `Str`, `Bytes` and `Option` step through their library bodies: scalars,
/// bytes, and at most one item.
#[test]
fn the_library_iterators_step_to_a_remainder_of_their_own_type() {
    let text = "Option({Char Str})";
    gives(
        "",
        text,
        "Iter.next(\"é😀\")",
        step(Value::Char('é'), Value::Str("😀".into())),
    );
    gives(
        "",
        text,
        "Iter.next(\"a\")",
        step(Value::Char('a'), Value::Str("".into())),
    );
    gives("", text, "Iter.next(\"\")", none());

    let held = "fn opened takes {b: Bytes} returns r: {U8 (List U8)} do
        let (Option.some value = {first rest}) be (Iter.next b) else return {0u8 []} endlet
        let (Bytes items) be rest endlet
        return {first items}
      endfn";
    let pair = |first, rest: &[u8]| Value::Tuple(vec![Value::U8(first), bytes(rest)]);
    gives(
        held,
        "{U8 List(U8)}",
        "opened(Bytes([255u8 0u8]))",
        pair(255, &[0]),
    );
    gives(held, "{U8 List(U8)}", "opened(Bytes([]))", pair(0, &[]));

    let option = "Option({U8 Option(U8)})";
    gives(
        "",
        option,
        "Iter.next(Option.some(value: 7u8))",
        step(Value::U8(7), none()),
    );
    let absent = "fn absent returns r: (Option U8) do return (Option.none) endfn";
    gives(absent, option, "Iter.next(absent())", none());
}

/// A walk written over `Iter` reads every item once, in order, and stops at
/// the end; the exhausted remainder stays exhausted.
#[test]
fn a_recursive_walk_drains_its_input_in_order() {
    let walk = "fn walk(T I) takes {source: I seen: (List T)} returns r: (List T)
        given {I: (Iter Item = T)} do
        let (Option.some value = {item rest}) be (Iter.next source) else return seen endlet
        return (walk rest (List.append seen item))
      endfn
      fn begin takes {xs: (List U8)} returns r: (List U8) do return (walk xs []) endfn
      fn scalars takes {s: Str} returns r: (List Char) do return (walk s []) endfn";
    gives(walk, "List(U8)", "begin([3u8 1u8 2u8])", bytes(&[3, 1, 2]));
    gives(walk, "List(U8)", "begin([])", bytes(&[]));
    gives(
        walk,
        "List(Char)",
        "scalars(\"aé😀\")",
        Value::List(['a', 'é', '😀'].map(Value::Char).to_vec()),
    );
}

/// Two consumers of one input, one of them drained first, take the same
/// steps, and the input is unchanged after both.
#[test]
fn consumers_of_one_input_are_independent() {
    agrees(
        "fn last takes {xs: (List U8) seen: U8} returns r: U8 do
           let (Option.some value = {item rest}) be (Iter.next xs) else return seen endlet
           return (last rest item)
         endfn
         fn sample returns r: {U8 (Option {U8 (List U8)}) (Option {U8 (List U8)}) (List U8)} do
           let xs be [4u8 5u8 6u8] endlet
           let one be (Iter.next xs) endlet
           return {(last xs 0u8) one (Iter.next xs) xs}
         endfn",
        Value::Tuple(vec![
            Value::U8(6),
            step(Value::U8(4), bytes(&[5, 6])),
            step(Value::U8(4), bytes(&[5, 6])),
            bytes(&[4, 5, 6]),
        ]),
    );
}

/// `Str` keys compare through `compareLexicographic`, which steps both texts:
/// a proper prefix is less, and order is by scalar.
#[test]
fn texts_compare_by_their_steps() {
    for (left, right, order) in [
        ("", "", "equal"),
        ("", "a", "less"),
        ("ab", "a", "greater"),
        ("ab", "b", "less"),
        ("\u{ffff}", "😀", "less"),
    ] {
        gives(
            "",
            "Ordering",
            &format!("Ordered.compare(\"{left}\" \"{right}\")"),
            case(order, Vec::new()),
        );
    }
    gives(
        "",
        "Option(U8)",
        "[\"b\": 2u8 \"a\": 1u8](\"b\")",
        case("some", vec![("value".into(), Value::U8(2))]),
    );
}

/// Each member keeps its own row, which the checker's reachability names.
#[test]
fn a_step_reaches_the_row_of_its_collection_alone() {
    for (source, row) in [
        ("Iter.next([1u8])", CompilerIntrinsic::ListNext),
        ("Iter.next([1u8: 2u8])", CompilerIntrinsic::DictNext),
    ] {
        let (_, program) = checked(&format!(
            "fn sample returns r: U8 do let _ be {source} endlet return 1u8 endfn"
        ));
        let uses = vibra_lower::uses(&program);
        for next in [CompilerIntrinsic::ListNext, CompilerIntrinsic::DictNext] {
            assert_eq!(uses.intrinsics.contains(&next), next == row, "{source}");
        }
    }
}

#[path = "../support/fold.rs"]
mod fixture;

#[test]
fn registry_fold_runs_and_unwinds_at_both_quotas() {
    use crate::support::{LIMIT, Refusing};
    use vibra_nexus::{
        Context, UNBOUNDED,
        entry::{Root, Rooted},
    };
    use vibra_nexus_eval::Evaluator;
    for (items, expected) in fixture::vectors() {
        let checked = fixture::fold(&items, false, expected.is_none());
        let program = vibra_lower::lower(&checked).unwrap();
        let code =
            Evaluator::from_verified(vibra_exec::verified(&program).unwrap()).unwrap();
        for quota in [1, UNBOUNDED] {
            let mut host = Refusing;
            let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
            let root = Root {
                code: &code,
                function: 0,
                slots: program.functions[0].slots,
                quota,
                globals: 0,
                origins: &program.origins,
                types: vibra_nexus::TypeTable::empty(),
                implementations: vibra_nexus::Implementations::empty(),
            };
            match (root.enter_in(&mut ctx), expected) {
                (Rooted::Returned(cell), Some(n)) => {
                    assert_eq!(cell, vibra_nexus::Cell::i32(n.cast_unsigned()))
                }
                (
                    Rooted::Trap {
                        trap: vibra_ir::Trap::InvalidCheckedProgram,
                        ..
                    },
                    None,
                ) => {}
                other => panic!("{other:?}"),
            }
            assert_eq!(ctx.live_size(), 0);
        }
    }
}
