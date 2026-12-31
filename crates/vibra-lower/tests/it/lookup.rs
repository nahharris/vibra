//! Lookups by application (`docs/spec/02-type-system.md`, "Application";
//! `docs/spec/06-runtime.md`, "Evaluation"): each on the reference
//! interpreter and on the stepper at both quotas.

use vibra_exec::{Inst, Program, Terminator};
use vibra_ir::Value;
use vibra_ir::external::CompilerIntrinsic;

use crate::source::agrees;

fn some(value: Value) -> Value {
    Value::Variant {
        case: "some".into(),
        fields: vec![("value".into(), value)],
    }
}

fn none() -> Value {
    Value::Variant {
        case: "none".into(),
        fields: Vec::new(),
    }
}

/// `expression`, of type `ty`, after `declarations`.
#[track_caller]
fn gives(declarations: &str, ty: &str, expression: &str, expected: Value) -> Program {
    agrees(
        &format!("{declarations}\nfn sample {{}} r: {ty} do return {expression} endfn"),
        expected,
    )
}

/// The first and the last position hold an item, the length and every index
/// above it hold none, up to the largest `U64`: no index wraps, and none is
/// read as a negative one.
#[test]
fn an_index_is_a_position_below_the_length_or_absent() {
    let absent = [
        "3u64",
        "4294967296u64",
        "9223372036854775807u64",
        "9223372036854775808u64",
        "18446744073709551615u64",
    ];
    // The scalars of the text take one, two and four bytes.
    for (item, collection, first, last) in [
        ("U8", "[7u8 8u8 9u8]", Value::U8(7), Value::U8(9)),
        ("Char", "\"aé😀\"", Value::Char('a'), Value::Char('😀')),
        (
            "U8",
            "(Bytes [195u8 169u8 255u8])",
            Value::U8(195),
            Value::U8(255),
        ),
    ] {
        let ty = format!("(Option {item})");
        for (index, expected) in [("0u64", some(first)), ("2u64", some(last))]
            .into_iter()
            .chain(absent.map(|index| (index, none())))
        {
            gives("", &ty, &format!("({collection} {index})"), expected);
        }
    }
    for (declaration, ty) in [
        ("fn empty {} r: (List U8) do return [] endfn", "U8"),
        ("fn empty {} r: Str do return \"\" endfn", "Char"),
        ("fn empty {} r: Bytes do return (Bytes []) endfn", "U8"),
    ] {
        for index in ["0u64", "18446744073709551615u64"] {
            let ty = format!("(Option {ty})");
            gives(declaration, &ty, &format!("((empty) {index})"), none());
        }
    }
}

/// A present `none` is `some` of it, in a list and in a dict.
#[test]
fn a_present_none_is_not_an_absence() {
    let ty = "(Option (Option U8))";
    let list = "fn held {} r: (List (Option U8)) do return [(Option.none) (Option.some value = 1u8)] endfn";
    gives(list, ty, "((held) 0u64)", some(none()));
    gives(list, ty, "((held) 1u64)", some(some(Value::U8(1))));
    gives(list, ty, "((held) 2u64)", none());
    let dict = "fn held {} r: (Dict U8 (Option U8)) do return [1u8 = (Option.none) 2u8 = (Option.some value = 3u8)] endfn";
    gives(dict, ty, "((held) 1u8)", some(none()));
    gives(dict, ty, "((held) 2u8)", some(some(Value::U8(3))));
    gives(dict, ty, "((held) 3u8)", none());
}

/// Every key of dicts of zero to five entries is found, and each gap before,
/// between and after them is absent, with the keys written out of order.
#[test]
fn every_key_of_a_dict_is_found_and_every_gap_is_absent() {
    for keys in [
        &[][..],
        &[2],
        &[4, 2],
        &[6, 2, 4],
        &[8, 2, 6, 4],
        &[4, 10, 2, 8, 6],
    ] {
        let pairs = keys
            .iter()
            .map(|key| format!("{key}i32 = {}u8", key * 10))
            .collect::<Vec<_>>()
            .join(" ");
        let pairs = if pairs.is_empty() {
            "=".to_owned()
        } else {
            pairs
        };
        let held = format!("fn held {{}} r: (Dict I32 U8) do return [{pairs}] endfn");
        for key in 1..=11 {
            let expected = if keys.contains(&key) {
                some(Value::U8(u8::try_from(key * 10).unwrap()))
            } else {
                none()
            };
            gives(
                &held,
                "(Option U8)",
                &format!("((held) {key}i32)"),
                expected,
            );
        }
    }
}

/// Keys that compare equal are one key, whatever else differs between them,
/// and a key type that reverses the order is searched in its own order.
#[test]
fn a_dict_is_searched_by_the_comparison_of_its_key() {
    let bucket = "type Bucket = {rank: U8 tag: Str}
        do impl Ordered
          do fn compare {left: Self right: Self} order: Ordering do
            return (Ordered.compare right.rank left.rank)
          endfn
        endimpl
      endtype
      fn held {} r: (Dict Bucket Str) do
        return [(Bucket rank = 1u8 tag = \"a\") = \"one\" (Bucket rank = 3u8 tag = \"b\") = \"three\"
                (Bucket rank = 2u8 tag = \"c\") = \"two\"]
      endfn";
    for (rank, expected) in [
        (0, none()),
        (1, some(Value::Str("one".into()))),
        (2, some(Value::Str("two".into()))),
        (3, some(Value::Str("three".into()))),
        (4, none()),
    ] {
        let lookup = format!("((held) (Bucket rank = {rank}u8 tag = \"other\"))");
        gives(bucket, "(Option Str)", &lookup, expected);
    }
}

/// A key with no static comparison: an atom, a tuple, and one open in a type
/// parameter, whose comparison is selected where the lookup runs.
#[test]
fn a_dict_of_structural_and_open_keys_is_searched() {
    let atoms =
        "fn held {} r: (Dict Atom U8) do return [@c = 3u8 @a = 1u8 @b = 2u8] endfn";
    gives(atoms, "(Option U8)", "((held) @b)", some(Value::U8(2)));
    gives(atoms, "(Option U8)", "((held) @d)", none());
    let tuples = "fn held {} r: (Dict {U8 I16} U8) do return [{2u8 1i16} = 3u8 {1u8 9i16} = 1u8 {2u8 -1i16} = 2u8] endfn";
    gives(
        tuples,
        "(Option U8)",
        "((held) {2u8 -1i16})",
        some(Value::U8(2)),
    );
    gives(tuples, "(Option U8)", "((held) {1u8 1i16})", none());
    let open = "fn find {d: (Dict K V) key: K} r: (Option V) generic {K V} where K: Ordered do return (d key) endfn
        fn named {} r: (List (Option U8)) do
          let x: Atom = @x
          let y: Atom = @y
          let z: Atom = @z
          return (each x y z)
        endfn
        fn each {a: K b: K c: K} r: (List (Option U8)) generic {K} where K: Ordered do
          let d: (Dict K U8) = [b = 2u8 a = 1u8]
          return [(find d a) (find d b) (find d c)]
        endfn";
    let expected = || Value::List(vec![some(Value::U8(1)), some(Value::U8(2)), none()]);
    let ty = "(List (Option U8))";
    gives(open, ty, "(each 1i64 2i64 3i64)", expected());
    gives(open, ty, "(named)", expected());
}

/// The collection is evaluated before the index or the key, each once, and
/// both before any comparison.
#[test]
fn the_collection_then_the_key_are_evaluated_once() {
    let trace = |program: &Program| {
        let entry = program.functions.first().unwrap();
        let mut calls = Vec::new();
        for block in &entry.blocks {
            if let Terminator::Call {
                callee: vibra_exec::Callee::Direct(id),
                ..
            } = &block.term
            {
                calls.push(program.functions[id.index()].name.clone());
            }
        }
        calls
    };
    let list = "fn items {} r: (List U8) do return [4u8 5u8] endfn
        fn at {} r: U64 do return 1u64 endfn";
    let program = gives(list, "(Option U8)", "((items) (at))", some(Value::U8(5)));
    let calls = trace(&program);
    assert_eq!(calls.len(), 2, "{program}");
    assert!(
        calls[0].contains("items") && calls[1].contains("at"),
        "{calls:?}"
    );

    let dict = "fn items {} r: (Dict U8 U8) do return [1u8 = 4u8 2u8 = 5u8] endfn
        fn at {} r: U8 do return 2u8 endfn";
    let program = gives(dict, "(Option U8)", "((items) (at))", some(Value::U8(5)));
    let calls = trace(&program);
    assert_eq!(calls.len(), 3, "{program}");
    assert!(
        calls[0].contains("items") && calls[1].contains("at"),
        "{calls:?}"
    );
    assert_eq!(calls[2], "look a key up in a dict");
}

/// The search is one function however many dicts a program looks up in, and a
/// missing index reads nothing: its edge has neither a slice nor a cell read.
#[test]
fn one_search_serves_the_program_and_a_miss_reads_nothing() {
    let dicts = "fn held {} r: (Dict U8 U8) do return [1u8 = 4u8 2u8 = 5u8] endfn
        fn other {} r: (Dict I64 (Option U8)) do return [1i64 = ((held) 1u8)] endfn";
    let program = gives(
        dicts,
        "(List (Option U8))",
        "[((held) 2u8) match ((other) 1i64) case (Option.some value = v) do v endcase case _ do (Option.none) endcase endmatch]",
        Value::List(vec![some(Value::U8(5)), some(Value::U8(4))]),
    );
    let searches = program
        .functions
        .iter()
        .filter(|function| function.name == "look a key up in a dict")
        .count();
    assert_eq!(searches, 1, "{program}");

    let program = gives(
        "fn items {} r: (List U8) do return [4u8] endfn",
        "(Option U8)",
        "((items) 1u64)",
        none(),
    );
    let entry = program.functions.first().unwrap();
    let absent = entry
        .blocks
        .iter()
        .find_map(|block| match &block.term {
            Terminator::Branch { else_block, .. } => {
                Some(&entry.blocks[else_block.index()])
            }
            _ => None,
        })
        .expect("the test of the index");
    assert!(
        !absent
            .insts
            .iter()
            .any(|inst| matches!(inst, Inst::Cell { .. } | Inst::Intrinsic { .. })),
        "{program}"
    );
    let slices = entry
        .blocks
        .iter()
        .flat_map(|block| &block.insts)
        .filter(|inst| {
            matches!(
                inst,
                Inst::Intrinsic {
                    intrinsic: CompilerIntrinsic::ListSlice,
                    ..
                }
            )
        })
        .count();
    assert_eq!(slices, 1, "{program}");
}

/// The item found outlives the collection, which nothing else holds.
#[test]
fn a_found_item_outlives_its_collection() {
    let source = "fn found {} r: Str do
          match ([\"a\" (Str.concat \"b\" \"c\")] 1u64)
            case (Option.some value = text) do return text endcase
            case (Option.none) do return \"absent\" endcase
          endmatch
        endfn
        fn keyed {} r: Str do
          match ([1u8 = \"a\" 2u8 = (Str.concat \"d\" \"e\")] 2u8)
            case (Option.some value = text) do return text endcase
            case (Option.none) do return \"absent\" endcase
          endmatch
        endfn";
    gives(
        source,
        "Str",
        "(Str.concat (found) (keyed))",
        Value::Str("bcde".into()),
    );
}
