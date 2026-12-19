//! `match`: `docs/spec/01-source-language.md`, "Patterns";
//! `docs/spec/02-type-system.md`, "Control flow and failure" (joins and
//! coverage); `docs/spec/06-runtime.md`, "Evaluation".
//!
//! The subject is evaluated once and the first arm whose pattern matches runs;
//! no other body runs. The expected values and the functions each run enters
//! are written from those rules, never taken from a run.

use vibra_exec::{Program, Terminator};
use vibra_ir::{Trap, Value};
use vibra_lower::{form, lower};
use vibra_nexus::UNBOUNDED;

use crate::source::agrees;
use crate::support::{checked, refused_by_checker, stepped};

/// Functions an arm body calls, so that a run names the arm it took.
const MARKS: &str = "
fn first takes {n: U8} returns r: U8 do return n endfn
fn second takes {n: U8} returns r: U8 do return n endfn
fn third takes {n: U8} returns r: U8 do return n endfn";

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

/// The name `source` is refused by.
#[track_caller]
fn refused(source: &str) -> &'static str {
    super::refusal(&checked(&format!("{MARKS}\n{source}")).1)
}

const SHAPE: &str = "
type Shape case circle {radius: U8} case pair {inner: Option(U8) other: U8} endtype
fn pick takes {s: Shape} returns r: U8 do
  return match s
    case Shape.pair(inner: Option.some(value: v)) first(v)
    case Shape.pair(other: o) second(o)
    case Shape.circle(radius: d) third(d)
  endmatch
endfn";

/// A later arm reads the original payload after an earlier arm's nested test
/// failed on it, and only the selected body runs. Where two arms match, the
/// first does.
#[test]
fn a_later_arm_reads_the_payload_an_earlier_nested_test_rejected() {
    let sample = |shape: &str| {
        format!("{SHAPE}\nfn sample returns r: U8 do return pick({shape}) endfn")
    };
    assert_eq!(
        selects(&sample("Shape.pair(inner: Option.none() other: 7u8)"), 7),
        ["sample", "pick", "second"]
    );
    // Both of the first two arms match: the first runs.
    assert_eq!(
        selects(
            &sample("Shape.pair(inner: Option.some(value: 4u8) other: 7u8)"),
            4
        ),
        ["sample", "pick", "first"]
    );
    assert_eq!(
        selects(&sample("Shape.circle(radius: 9u8)"), 9),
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
            "type Entry case item {{name: Str tag: Option(U8)}} case blank endtype
            fn label takes {{e: Entry}} returns r: Str do
              return match e
                case Entry.item(name: n tag: Option.some(value: _)) n
                case Entry.item(tag: Option.none()) \"untagged\"
                case _ \"blank\"
              endmatch
            endfn
            fn sample returns r: Str do return label({entry}) endfn"
        )
    };
    agrees(
        &entry("Entry.item(name: \"ann\" tag: Option.none())"),
        Value::Str("untagged".into()),
    );
    agrees(
        &entry("Entry.item(name: \"ann\" tag: Option.some(value: 1u8))"),
        Value::Str("ann".into()),
    );
    agrees(&entry("Entry.blank()"), Value::Str("blank".into()));
}

/// The subject is evaluated once, before any arm, however many arms test it.
#[test]
fn the_subject_is_evaluated_once() {
    let source = "
        fn make returns r: Option(U8) do return Option.some(value: 5u8) endfn
        fn sample returns r: U8 do
          return match make()
            case Option.none() first(0u8)
            case Option.some(value: v) second(v)
          endmatch
        endfn";
    assert_eq!(selects(source, 5), ["sample", "make", "second"]);
}

/// Tuple, record, declared tuple and declared record patterns project their
/// cells by position and by name, a record field left out included, and a
/// `Bool` case is tested as the scalar it is.
#[test]
fn products_and_bool_cases_are_tested() {
    let tuple = "fn sample returns r: U8 do
        return match {1u8 Option.some(value: 2u8)}
          case {a Option.none()} first(a)
          case {_ Option.some(value: b)} second(b)
        endmatch endfn";
    assert_eq!(selects(tuple, 2), ["sample", "second"]);
    let record = "fn absent returns r: Option(U8) do return Option.none() endfn
        fn sample returns r: U8 do
        return match {x: 1u8 y: absent()}
          case {y: Option.some(value: b)} first(b)
          case {x: a} second(a)
        endmatch endfn";
    assert_eq!(selects(record, 1), ["sample", "absent", "second"]);
    let declared = "type Range of {low: U8 high: U8} endtype
        type Duo of {U8 Option(U8)} endtype
        fn sample returns r: U8 do
          let high be match Range(low: 1u8 high: 9u8) case Range(high: h) h endmatch endlet
          return match Duo(high Option.none())
            case Duo(_ Option.some(value: b)) first(b)
            case Duo(a _) second(a)
          endmatch endfn";
    assert_eq!(selects(declared, 9), ["sample", "second"]);
    let flag = "fn flag returns r: Bool do return Bool.false() endfn
        fn sample returns r: U8 do
          return match flag() case Bool.true() first(1u8) case Bool.false() second(2u8) endmatch
        endfn";
    assert_eq!(selects(flag, 2), ["sample", "flag", "second"]);
}

/// Bodies that leave the activation have no edge to the join, a `match` all
/// of whose bodies leave has none, and a `match` in a body keeps its own join.
#[test]
fn bodies_join_where_they_complete() {
    let all_leave = "fn pick takes {o: Option(U8)} returns r: U8 do
          match o case Option.none() return first(0u8) case Option.some(value: v) return second(v) endmatch
        endfn
        fn sample returns r: U8 do return pick(Option.some(value: 3u8)) endfn";
    assert_eq!(selects(all_leave, 3), ["sample", "pick", "second"]);
    let some_leave = "fn pick takes {o: Option(U8)} returns r: U8 do
          let x be match o case Option.none() return first(0u8) case Option.some(value: v) v endmatch endlet
          return second(x)
        endfn
        fn sample returns r: U8 do return pick(Option.some(value: 6u8)) endfn";
    assert_eq!(selects(some_leave, 6), ["sample", "pick", "second"]);
    let nested = "fn pick takes {a: Option(U8) b: Option(U8)} returns r: U8 do
          return match a
            case Option.some(value: v)
              match b case Option.some(value: w) first(w) case Option.none() second(v) endmatch
            case Option.none() third(0u8)
          endmatch
        endfn
        fn sample returns r: U8 do return pick(Option.some(value: 8u8) Option.none()) endfn";
    assert_eq!(selects(nested, 8), ["sample", "pick", "second"]);
    let statement = "fn sample returns r: U8 do
          match Option.some(value: 1u8) case Option.some(value: _) void case Option.none() void endmatch
          return first(3u8)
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
        "{MARKS}\n{SHAPE}\nfn sample returns r: U8 do return pick(Shape.circle(radius: 1u8)) endfn"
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
        "{MARKS}\nfn sample returns r: U8 do
          return match Option.some(value: 2u8) case Option.none() first(0u8) case _ second(2u8) endmatch
        endfn"
    );
    assert_eq!(traps(&lower(&checked(&last_cannot_fail).1).unwrap()), []);
}

/// A `match` that does not cover its subject never reaches the lowering: the
/// checker refuses it.
#[test]
fn a_non_exhaustive_match_is_refused_by_the_checker() {
    let diagnostics = refused_by_checker(
        "fn sample returns r: U8 do
          return match Option.some(value: 1u8) case Option.some(value: v) v endmatch
        endfn",
    );
    assert!(
        diagnostics.contains("PatternNonExhaustive"),
        "{diagnostics}"
    );
}

/// A literal, a constant and a list pattern are each refused by name, in any
/// arm: the first, a later one, or one whose body no value reaches.
#[test]
fn literal_constant_and_list_patterns_are_refused_by_name() {
    for source in [
        // A literal.
        "fn sample returns r: U8 do
          return match first(1u8) case 1u8 second(1u8) case _ third(0u8) endmatch endfn",
        // A constant.
        "fn flag returns r: Bool do return Bool.false() endfn
         fn sample returns r: U8 do
          return match flag() case true first(1u8) case false second(2u8) endmatch endfn",
        // A list.
        "fn sample returns r: U8 do
          return match [1u8] case [x] first(x) case _ third(0u8) endmatch endfn",
        // A literal in a later arm.
        "fn sample returns r: U8 do
          return match Option.some(value: 1u8)
            case Option.none() first(0u8)
            case Option.some(value: 1u8) second(1u8)
            case Option.some(value: v) third(v)
          endmatch endfn",
        // A literal in a `match` no value reaches.
        "fn sample returns r: U8 do
          if Bool.false() then
            return match first(1u8) case 1u8 second(1u8) case _ third(0u8) endmatch
          endif
          return first(2u8) endfn",
    ] {
        assert_eq!(refused(source), form::OTHER_PATTERN, "{source}");
    }
}
