//! `match`: `docs/spec/01-source-language.md`, "Patterns";
//! `docs/spec/02-type-system.md`, "Control flow and failure" (joins and
//! coverage); `docs/spec/06-runtime.md`, "Evaluation".
//!
//! The subject is evaluated once and the first arm whose pattern matches runs;
//! no other body runs. The expected values and the functions each run enters
//! are written from those rules, never taken from a run.

use vibra_exec::{Inst, Program, Terminator};
use vibra_ir::external::CompilerIntrinsic;
use vibra_ir::{Trap, Value};
use vibra_lower::lower;
use vibra_nexus::UNBOUNDED;

use crate::source::agrees;
use crate::support::{checked, refused_by_checker, stepped};

/// Functions an arm body calls, so that a run names the arm it took.
const MARKS: &str = "
fn first {n: U8} r: U8 do return n endfn
fn second {n: U8} r: U8 do return n endfn
fn third {n: U8} r: U8 do return n endfn";

/// Lowers `source`, whose entry `sample` returns a `U8`, and runs it on the
/// stepper at both quotas, after the interpreter evaluates it to the same
/// value. Answers the functions of the module the run entered, in order, the
/// same at both quotas, each run leaving nothing live.
#[track_caller]
fn selects(source: &str, expected: u8) -> Vec<String> {
    let source = format!("{MARKS}\n{source}");
    agrees(&source, Value::U8(expected));
    let program = lower(&checked(&source).1).unwrap();
    let runs = [1, UNBOUNDED].map(|quota| {
        let run = stepped(&program, quota);
        assert_eq!(run.bytes, [expected], "{source}");
        run.visits
            .into_iter()
            .map(|visit| visit.name)
            .collect::<Vec<_>>()
    });
    let [one, unbounded] = runs;
    assert_eq!(one, unbounded, "the quota changes nothing");
    one
}

const SHAPE: &str = "
type Shape = enum {circle: {radius: U8} pair: {inner: (Option U8) other: U8}}
fn pick {s: Shape} r: U8 do
  return match s
    case (Shape.pair inner = (Option.some value = v)) do (first v) endcase
    case (Shape.pair other = o) do (second o) endcase
    case (Shape.circle radius = d) do (third d) endcase
  endmatch
endfn";

/// A later arm reads the original payload after an earlier arm's nested test
/// failed on it, and only the selected body runs. Where two arms match, the
/// first does.
#[test]
fn a_later_arm_reads_the_payload_an_earlier_nested_test_rejected() {
    let sample = |shape: &str| {
        format!("{SHAPE}\nfn sample {{}} r: U8 do return (pick {shape}) endfn")
    };
    assert_eq!(
        selects(&sample("(Shape.pair inner = (Option.none) other = 7u8)"), 7),
        ["sample", "pick", "second"]
    );
    // Both of the first two arms match: the first runs.
    assert_eq!(
        selects(
            &sample("(Shape.pair inner = (Option.some value = 4u8) other = 7u8)"),
            4
        ),
        ["sample", "pick", "first"]
    );
    assert_eq!(
        selects(&sample("(Shape.circle radius = 9u8)"), 9),
        ["sample", "pick", "third"]
    );
}

/// An arm that read and staged a binding and then failed a nested test
/// releases what it read; the binding is not published, and the next arm
/// runs on the subject as it was. Every run here ends with nothing live.
#[test]
fn a_failed_arm_releases_what_it_read() {
    let entry = |entry: &str| {
        format!(
            "type Entry = enum {{item: {{name: Str tag: (Option U8)}} blank: {{}}}}
            fn label {{e: Entry}} r: Str do
              return match e
                case (Entry.item name = n tag = (Option.some value = _)) do n endcase
                case (Entry.item tag = (Option.none)) do \"untagged\" endcase
                case _ do \"blank\" endcase
              endmatch
            endfn
            fn sample {{}} r: Str do return (label {entry}) endfn"
        )
    };
    agrees(
        &entry("(Entry.item name = \"ann\" tag = (Option.none))"),
        Value::Str("untagged".into()),
    );
    agrees(
        &entry("(Entry.item name = \"ann\" tag = (Option.some value = 1u8))"),
        Value::Str("ann".into()),
    );
    agrees(&entry("(Entry.blank)"), Value::Str("blank".into()));
}

/// The subject is evaluated once, before any arm, however many arms test it.
#[test]
fn the_subject_is_evaluated_once() {
    let source = "
        fn make {} r: (Option U8) do return (Option.some value = 5u8) endfn
        fn sample {} r: U8 do
          return match (make)
            case (Option.none) do (first 0u8) endcase
            case (Option.some value = v) do (second v) endcase
          endmatch
        endfn";
    assert_eq!(selects(source, 5), ["sample", "make", "second"]);
}

/// Tuple, record, declared tuple and declared record patterns project their
/// cells by position and by name, a record field left out included, and a
/// `Bool` case is tested as the scalar it is.
#[test]
fn products_and_bool_cases_are_tested() {
    let tuple = "fn sample {} r: U8 do
        return match {1u8 (Option.some value = 2u8)}
          case {a (Option.none)} do (first a) endcase
          case {_ (Option.some value = b)} do (second b) endcase
        endmatch endfn";
    assert_eq!(selects(tuple, 2), ["sample", "second"]);
    let record = "fn absent {} r: (Option U8) do return (Option.none) endfn
        fn sample {} r: U8 do
        return match {x = 1u8 y = (absent)}
          case {y = (Option.some value = b)} do (first b) endcase
          case {x = a} do (second a) endcase
        endmatch endfn";
    assert_eq!(selects(record, 1), ["sample", "absent", "second"]);
    let declared = "type Range = {low: U8 high: U8}
        type Duo = {U8 (Option U8)}
        fn sample {} r: U8 do
          let high = match (Range low = 1u8 high = 9u8) case (Range high = h) do h endcase endmatch
          return match (Duo high (Option.none))
            case (Duo _ (Option.some value = b)) do (first b) endcase
            case (Duo a _) do (second a) endcase
          endmatch endfn";
    assert_eq!(selects(declared, 9), ["sample", "second"]);
    let flag = "fn flag {} r: Bool do return (Bool.false) endfn
        fn sample {} r: U8 do
          return match (flag) case (Bool.true) do (first 1u8) endcase case (Bool.false) do (second 2u8) endcase endmatch
        endfn";
    assert_eq!(selects(flag, 2), ["sample", "flag", "second"]);
}

/// Bodies that leave the activation have no edge to the join, a `match` all
/// of whose bodies leave has none, and a `match` in a body keeps its own join.
#[test]
fn bodies_join_where_they_complete() {
    let all_leave = "fn pick {o: (Option U8)} r: U8 do
          match o case (Option.none) do return (first 0u8) endcase case (Option.some value = v) do return (second v) endcase endmatch
        endfn
        fn sample {} r: U8 do return (pick (Option.some value = 3u8)) endfn";
    assert_eq!(selects(all_leave, 3), ["sample", "pick", "second"]);
    let some_leave = "fn pick {o: (Option U8)} r: U8 do
          let x = match o case (Option.none) do return (first 0u8) endcase case (Option.some value = v) do v endcase endmatch
          return (second x)
        endfn
        fn sample {} r: U8 do return (pick (Option.some value = 6u8)) endfn";
    assert_eq!(selects(some_leave, 6), ["sample", "pick", "second"]);
    let nested = "fn pick {a: (Option U8) b: (Option U8)} r: U8 do
          return match a
            case (Option.some value = v) do
              match b case (Option.some value = w) do (first w) endcase case (Option.none) do (second v) endcase endmatch endcase
            case (Option.none) do (third 0u8) endcase
          endmatch
        endfn
        fn sample {} r: U8 do return (pick (Option.some value = 8u8) (Option.none)) endfn";
    assert_eq!(selects(nested, 8), ["sample", "pick", "second"]);
    let statement = "fn sample {} r: U8 do
          match (Option.some value = 1u8) case (Option.some value = _) do void endcase case (Option.none) do void endcase endmatch
          return (first 3u8)
        endfn";
    assert_eq!(selects(statement, 3), ["sample", "first"]);
}

/// The arms cover the subject, so the block every arm's tests fail to is no
/// value: it stops with the defect trap at the `match`. A last arm that
/// cannot fail leaves no such block.
#[test]
fn an_exhausted_subject_is_a_defect_never_a_value() {
    let traps = |program: &Program| {
        program
            .functions
            .iter()
            .flat_map(|function| &function.blocks)
            .filter_map(|block| match &block.term {
                Terminator::Trap { trap, origin } => Some((*trap, *origin)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let source = format!(
        "{MARKS}\n{SHAPE}\nfn sample {{}} r: U8 do return (pick (Shape.circle radius = 1u8)) endfn"
    );
    let program = lower(&checked(&source).1).unwrap();
    let [(trap, origin)] = traps(&program)[..] else {
        panic!("{program}")
    };
    assert_eq!(trap, Trap::InvalidCheckedProgram);
    let span = program.origin(origin).unwrap().span();
    assert!(
        span.text(&source).unwrap().starts_with("match s"),
        "{program}"
    );

    let last_cannot_fail = format!(
        "{MARKS}
fn sample {{}} r: U8 do
          return match (Option.some value = 2u8) case (Option.none) do (first 0u8) endcase case _ do (second 2u8) endcase endmatch
        endfn"
    );
    assert_eq!(traps(&lower(&checked(&last_cannot_fail).1).unwrap()), []);
}

/// A `match` that does not cover its subject never reaches the lowering: the
/// checker refuses it.
#[test]
fn a_non_exhaustive_match_is_refused_by_the_checker() {
    let diagnostics = refused_by_checker(
        "fn sample {} r: U8 do
          return match (Option.some value = 1u8) case (Option.some value = v) do v endcase endmatch
        endfn",
    );
    assert!(
        diagnostics.contains("PatternNonExhaustive"),
        "{diagnostics}"
    );
}

/// Integer literals compare at their type, a `Bool` constant as its scalar,
/// in any arm: the first, a later one, nested in a case, or in a `match` no
/// value reaches.
#[test]
fn integer_and_bool_literals_select_their_arm() {
    let pick = |subject: &str| {
        format!(
            "fn pick {{n: U8}} r: U8 do
              return match n case 1u8 do (first 1u8) endcase case 200u8 do (second 200u8) endcase case v do (third v) endcase endmatch
            endfn
            fn sample {{}} r: U8 do return (pick {subject}) endfn"
        )
    };
    assert_eq!(selects(&pick("1u8"), 1), ["sample", "pick", "first"]);
    assert_eq!(selects(&pick("200u8"), 200), ["sample", "pick", "second"]);
    assert_eq!(selects(&pick("7u8"), 7), ["sample", "pick", "third"]);
    // A 64-bit literal, at its extremes.
    let wide = |subject: &str| {
        format!(
            "fn pick {{n: I64}} r: U8 do
              return match n case -9223372036854775808i64 do (first 1u8) endcase case 9223372036854775807i64 do (second 2u8) endcase case _ do (third 3u8) endcase endmatch
            endfn
            fn sample {{}} r: U8 do return (pick {subject}) endfn"
        )
    };
    assert_eq!(
        selects(&wide("-9223372036854775808i64"), 1),
        ["sample", "pick", "first"]
    );
    assert_eq!(
        selects(&wide("9223372036854775807i64"), 2),
        ["sample", "pick", "second"]
    );
    assert_eq!(selects(&wide("0i64"), 3), ["sample", "pick", "third"]);
    let flag = "fn flag {} r: Bool do return (Bool.false) endfn
        fn sample {} r: U8 do
          return match (flag) case true do (first 1u8) endcase case false do (second 2u8) endcase endmatch endfn";
    assert_eq!(selects(flag, 2), ["sample", "flag", "second"]);
    let nested = "fn sample {} r: U8 do
          return match (Option.some value = 1u8)
            case (Option.none) do (first 0u8) endcase
            case (Option.some value = 1u8) do (second 1u8) endcase
            case (Option.some value = v) do (third v) endcase
          endmatch endfn";
    assert_eq!(selects(nested, 1), ["sample", "second"]);
    let cold = "fn sample {} r: U8 do
          if (Bool.false) do
            return match (first 1u8) case 1u8 do (second 1u8) endcase case _ do (third 0u8) endcase endmatch
          endif
          return (first 2u8) endfn";
    assert_eq!(selects(cold, 2), ["sample", "first"]);
}

/// A `Str` literal compares the text, and an atom literal its one canonical
/// text: a part written two ways is one atom, and a different part another.
#[test]
fn str_and_atom_literals_compare_their_text() {
    let text = |subject: &str| {
        format!(
            "fn pick {{s: Str}} r: U8 do
              return match s case \"a\" do (first 1u8) endcase case \"ab\" do (second 2u8) endcase case _ do (third 3u8) endcase endmatch
            endfn
            fn sample {{}} r: U8 do return (pick {subject}) endfn"
        )
    };
    assert_eq!(selects(&text("\"a\""), 1), ["sample", "pick", "first"]);
    assert_eq!(selects(&text("\"ab\""), 2), ["sample", "pick", "second"]);
    assert_eq!(selects(&text("\"b\""), 3), ["sample", "pick", "third"]);
    assert_eq!(selects(&text("\"\""), 3), ["sample", "pick", "third"]);
    let atom = |subject: &str| {
        format!(
            "fn pick {{x: Atom}} r: U8 do
              return match x case @k.(1) do (first 1u8) endcase case @k.\"A\" do (second 2u8) endcase case _ do (third 3u8) endcase endmatch
            endfn
            fn sample {{}} r: U8 do return (pick {subject}) endfn"
        )
    };
    assert_eq!(selects(&atom("@k.(1)"), 1), ["sample", "pick", "first"]);
    assert_eq!(
        selects(&atom("@k.\"\\u{41}\""), 2),
        ["sample", "pick", "second"]
    );
    assert_eq!(selects(&atom("@k.(2)"), 3), ["sample", "pick", "third"]);
    assert_eq!(selects(&atom("@k"), 3), ["sample", "pick", "third"]);
    // The one atom of a singleton type is tested, and covers it.
    let singleton = "fn pick {x: @ok} r: U8 do
          return match x case @ok do (first 4u8) endcase endmatch endfn
        fn sample {} r: U8 do return (pick @ok) endfn";
    assert_eq!(selects(singleton, 4), ["sample", "pick", "first"]);
}

const CONSTANTS: &str = "
type Shape = enum {circle: {r: U8} dot: {}}
let zero: U8 = 0u8
let origin: {U8 U8} = {0u8 0u8}
let corner: {x: U8 y: Bool} = {x = 1u8 y = (Bool.true)}
let unit: Shape = (Shape.circle r = 1u8)
let pair: (List U8) = [1u8 2u8]
fn empty {} r: (List U8) do return [] endfn";

/// A constant pattern is the pattern of its value: its leaves compare, its
/// cases are tested, its products and lists are read after their tests. It
/// binds nothing, and a binding of another name beside it does.
#[test]
fn a_constant_pattern_is_the_pattern_of_its_value() {
    let sample =
        |body: &str| format!("{CONSTANTS}\nfn sample {{}} r: U8 do {body} endfn");
    let beside = |subject: &str| {
        sample(&format!(
            "return match {subject} case {{zero n}} do (first n) endcase case {{n _}} do (second n) endcase endmatch"
        ))
    };
    assert_eq!(selects(&beside("{0u8 5u8}"), 5), ["sample", "first"]);
    assert_eq!(selects(&beside("{4u8 5u8}"), 4), ["sample", "second"]);
    let tuple = |subject: &str| {
        sample(&format!(
            "return match {subject} case origin do (first 1u8) endcase case _ do (second 2u8) endcase endmatch"
        ))
    };
    assert_eq!(selects(&tuple("{0u8 0u8}"), 1), ["sample", "first"]);
    assert_eq!(selects(&tuple("{0u8 1u8}"), 2), ["sample", "second"]);
    let record = |subject: &str| {
        sample(&format!(
            "return match {subject} case corner do (first 1u8) endcase case _ do (second 2u8) endcase endmatch"
        ))
    };
    assert_eq!(
        selects(&record("{x = 1u8 y = (Bool.true)}"), 1),
        ["sample", "first"]
    );
    assert_eq!(
        selects(&record("{x = 1u8 y = (Bool.false)}"), 2),
        ["sample", "second"]
    );
    let case = |subject: &str| {
        sample(&format!(
            "return match {subject} case unit do (first 1u8) endcase case _ do (second 2u8) endcase endmatch"
        ))
    };
    assert_eq!(
        selects(&case("(Shape.circle r = 1u8)"), 1),
        ["sample", "first"]
    );
    assert_eq!(
        selects(&case("(Shape.circle r = 2u8)"), 2),
        ["sample", "second"]
    );
    assert_eq!(selects(&case("(Shape.dot)"), 2), ["sample", "second"]);
    let list = |subject: &str| {
        sample(&format!(
            "return match {subject} case pair do (first 1u8) endcase case _ do (second 2u8) endcase endmatch"
        ))
    };
    assert_eq!(selects(&list("[1u8 2u8]"), 1), ["sample", "first"]);
    for other in ["[1u8]", "[1u8 2u8 3u8]", "[1u8 3u8]", "(empty)"] {
        let visits = selects(&list(other), 2);
        assert_eq!(visits.last().map(String::as_str), Some("second"), "{other}");
    }
}

/// A list pattern matches a list of exactly its length. A short and a long
/// list fail on the length, before any element is read; an equal length with
/// a late mismatch releases what the arm bound before it; a nested list
/// pattern that fails after a binding releases it too.
#[test]
fn a_list_pattern_matches_exactly_its_length() {
    let pick = |subject: &str| {
        format!(
            "fn pick {{items: (List U8)}} r: U8 do
              return match items
                case [a 9u8] do (first a) endcase
                case [a b] do (second b) endcase
                case [] do (third 0u8) endcase
                case _ do (third 1u8) endcase
              endmatch
            endfn
            fn sample {{}} r: U8 do return (pick {subject}) endfn"
        )
    };
    assert_eq!(selects(&pick("[4u8 9u8]"), 4), ["sample", "pick", "first"]);
    assert_eq!(selects(&pick("[4u8 8u8]"), 8), ["sample", "pick", "second"]);
    assert_eq!(selects(&pick("[]"), 0), ["sample", "pick", "third"]);
    assert_eq!(selects(&pick("[4u8]"), 1), ["sample", "pick", "third"]);
    assert_eq!(
        selects(&pick("[4u8 9u8 9u8]"), 1),
        ["sample", "pick", "third"]
    );
    // Elements that are objects: the bound `Str` of a failed arm is released.
    let nested = |subject: &str| {
        format!(
            "fn pick {{items: (List (List Str))}} r: Str do
              return match items
                case [[name \"x\"] _] do name endcase
                case [[_ name] [other]] do other endcase
                case _ do \"none\" endcase
              endmatch
            endfn
            fn sample {{}} r: Str do return (pick {subject}) endfn"
        )
    };
    agrees(&nested("[[\"a\" \"x\"] []]"), Value::Str("a".into()));
    agrees(&nested("[[\"a\" \"y\"] [\"b\"]]"), Value::Str("b".into()));
    agrees(
        &nested("[[\"a\" \"y\"] [\"b\" \"c\"]]"),
        Value::Str("none".into()),
    );
    agrees(&nested("[[\"a\"] [\"b\"]]"), Value::Str("none".into()));
}

/// The length of a list is tested in the block that ends on that test, and
/// no cell of the list is read before it.
#[test]
fn no_element_is_read_before_the_length() {
    let source = format!(
        "{MARKS}
fn pick {{items: (List U8)}} r: U8 do
          return match items case [a b c] do (first c) endcase case _ do (second 0u8) endcase endmatch
        endfn
        fn sample {{}} r: U8 do return (pick [1u8 2u8]) endfn"
    );
    let program = lower(&checked(&source).1).unwrap();
    let pick = program
        .functions
        .iter()
        .find(|function| function.name.ends_with("pick"))
        .unwrap();
    let mut tested = false;
    for block in &pick.blocks {
        for inst in &block.insts {
            match inst {
                Inst::Intrinsic {
                    intrinsic: CompilerIntrinsic::ListLength,
                    ..
                } => tested = true,
                Inst::Cell { .. } => assert!(tested, "{program}"),
                _ => {}
            }
        }
    }
    assert!(tested, "{program}");
}

/// A `Char` literal pattern compares the scalar of its subject, in any arm
/// and nested in a product; a packed `Str` pattern stays refused by name.
#[test]
fn a_char_literal_pattern_compares_its_scalar() {
    for (source, expected, path) in [
        (
            "fn sample {} r: U8 do
          return match 'a' case 'a' do (first 1u8) endcase case _ do (third 0u8) endcase endmatch endfn",
            1,
            "first",
        ),
        (
            "fn sample {} r: U8 do
          return match 'b' case 'a' do (first 1u8) endcase case _ do (third 0u8) endcase endmatch endfn",
            0,
            "third",
        ),
        (
            "fn sample {} r: U8 do
          return match {'b' 1u8} case {_ 2u8} do (first 1u8) endcase case {'b' _} do (second 2u8) endcase case _ do (third 0u8) endcase endmatch endfn",
            2,
            "second",
        ),
        // A packed `Str` pattern unpacks the text's scalars, then compares
        // each against its literal.
        (
            "fn sample {} r: U8 do
          return match \"\u{e9}b\" case (Str ['\u{e9}' 'a']) do (first 1u8) endcase case (Str [_ 'b']) do (second 2u8) endcase case _ do (third 0u8) endcase endmatch endfn",
            2,
            "second",
        ),
    ] {
        let visits = selects(source, expected);
        assert!(visits.iter().any(|name| name.ends_with(path)), "{visits:?}");
    }
}

/// A float has no pattern form: the checker refuses it, and nothing reaches
/// the lowering.
#[test]
fn a_float_literal_pattern_is_refused_by_the_checker() {
    let diagnostics = refused_by_checker(
        "fn sample {} r: U8 do
          return match 1.0f64 case 1.0f64 do 1u8 endcase case _ do 0u8 endcase endmatch
        endfn",
    );
    assert!(!diagnostics.is_empty());
}
