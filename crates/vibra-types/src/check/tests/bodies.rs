//! Unit tests of bodies: patterns, coverage, `let`, `try`, fallible values,
//! and `await`. Expectations come from the type and source chapters.

use vibra_diagnostics::DiagnosticCode;

use super::{SOURCE, at, faults, run, value};
use crate::check::check_source;
use crate::check::pattern::COVERAGE_LIMIT;

const SHAPE: &str =
    "type Shape = enum {circle: {radius: I32} square: {side: I32} empty: {}}\n";

/// The notes of every `@pattern.nonExhaustive` of `source`.
fn uncovered(source: &str) -> Vec<String> {
    check_source(SOURCE, source)
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.code() == DiagnosticCode::PatternNonExhaustive)
        .flat_map(|diagnostic| diagnostic.notes().to_vec())
        .collect()
}

/// A function matching a `Shape` with `arms`.
fn shape_match(arms: &str) -> String {
    format!(
        "{SHAPE}fn f {{s: Shape}} r: I32 do \
         return match s {arms} endmatch endfn\n"
    )
}

/// `docs/spec/02-type-system.md`, "Coverage": the note names the first
/// uncovered shape in declaration order, in pattern spelling with `_` for a
/// position only a binder covers.
#[test]
fn first_uncovered_shape_in_declaration_order() {
    assert_eq!(
        uncovered(&shape_match("case (Shape.square side = _) do 1i32 endcase")),
        ["(Shape.circle radius = _)"]
    );
    assert_eq!(
        uncovered(&shape_match(
            "case (Shape.circle radius = r) do r endcase case (Shape.empty) do 0i32 endcase"
        )),
        ["(Shape.square side = _)"]
    );
    assert_eq!(
        uncovered(&shape_match(
            "case (Shape.circle radius = r) do r endcase case (Shape.square side = x) do x endcase"
        )),
        ["(Shape.empty)"]
    );
    assert_eq!(
        uncovered(&shape_match(
            "case (Shape.circle radius = 0i32) do 0i32 endcase case (Shape.square side = x) do x endcase \
             case (Shape.empty) do 0i32 endcase"
        )),
        ["(Shape.circle radius = _)"]
    );
}

/// A nested position is spelled under its constructors, and a product
/// splits its first component first.
#[test]
fn nested_and_product_shapes_are_spelled() {
    let source = format!(
        "{SHAPE}fn f {{o: (Option Shape)}} r: I32 do return match o \
         case (Option.some value = (Shape.circle radius = r)) do r endcase \
         case (Option.some value = (Shape.square side = s)) do s endcase \
         case (Option.none) do 0i32 endcase endmatch endfn\n"
    );
    assert_eq!(uncovered(&source), ["(Option.some value = (Shape.empty))"]);
    let source = "fn f {t: {Bool Bool}} r: I32 do return match t \
                  case {true _} do 1i32 endcase case {false true} do 2i32 endcase endmatch endfn\n";
    assert_eq!(uncovered(source), ["{(Bool.false) (Bool.false)}"]);
    let source = "fn f {t: {a: I32 b: Bool}} r: I32 do return match t \
                  case {b = true} do 1i32 endcase endmatch endfn\n";
    assert_eq!(uncovered(source), ["{a = _ b = (Bool.false)}"]);
    let source = "fn f {l: (List I32)} r: I32 do return match l \
                  case [] do 0i32 endcase case [a] do a endcase endmatch endfn\n";
    assert_eq!(uncovered(source), ["[_ _]"]);
}

/// A fixed-length list pattern never covers its list type, so the note names
/// the shortest length no arm covers in list spelling, never a `_` that
/// would include a covered length; a length an arm covers only in part comes
/// first, and a list of an uninhabited element has only the empty length.
#[test]
fn a_list_witness_names_an_uncovered_length() {
    let list = |arms: &str| {
        format!(
            "fn f {{xs: (List U8)}} r: U8 do return match xs {arms} endmatch endfn\n"
        )
    };
    assert_eq!(uncovered(&list("case [] do 0u8 endcase")), ["[_]"]);
    assert_eq!(
        uncovered(&list("case [] do 0u8 endcase case [x] do x endcase")),
        ["[_ _]"]
    );
    assert_eq!(uncovered(&list("case [x] do x endcase")), ["[]"]);
    assert_eq!(
        uncovered(&list("case [] do 0u8 endcase case [1u8] do 1u8 endcase")),
        ["[_]"]
    );
    assert_eq!(
        uncovered(&list("case [] do 0u8 endcase case [x _ _] do x endcase")),
        ["[_]"]
    );
    let source = "fn f {xs: (List (List U8))} r: U8 do return match xs case [] do 0u8 endcase case [[]] do 1u8 endcase endmatch endfn\n";
    assert_eq!(uncovered(source), ["[[_]]"]);
    let source = "fn f {xs: (List Never)} r: U8 do return match xs case [] do 0u8 endcase endmatch endfn\n";
    assert_eq!(uncovered(source), Vec::<String>::new());
}

/// An arm is related to the earliest arm by which the arms before it cover
/// it; an arm of an uninhabited case has no value at all and no relation.
#[test]
fn unreachable_arms_relate_the_earliest_covering_arm() {
    let source = shape_match(
        "case (Shape.circle radius = _) do 1i32 endcase case (Shape.square side = _) do 2i32 endcase \
         case (Shape.empty) do 3i32 endcase case (Shape.square side = 4i32) do 4i32 endcase",
    );
    let result = check_source(SOURCE, &source);
    let found = result
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            let related = diagnostic
                .related()
                .iter()
                .map(|related| related.span)
                .collect::<Vec<_>>();
            (diagnostic.code(), diagnostic.primary_span(), related)
        })
        .collect::<Vec<_>>();
    assert_eq!(
        found,
        [(
            DiagnosticCode::PatternUnreachableArm,
            at(&source, "(Shape.square side = 4i32)", 0),
            vec![at(&source, "(Shape.square side = _)", 0)]
        )]
    );
    let source = "fn f {x: (Result I32 Never)} r: I32 do return match x case (Result.ok value = v) do v endcase case (Result.err error = _) do 0i32 endcase endmatch endfn\n";
    let result = check_source(SOURCE, source);
    let found = result
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.code(),
                diagnostic.primary_span(),
                diagnostic.related().len(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        found,
        [(
            DiagnosticCode::PatternUnreachableArm,
            at(source, "(Result.err error = _)", 0),
            0
        )]
    );
}

/// A tuple of `width` `Bool` components and a `match` on it whose arms are
/// every combination but the last, in counting order.
fn bool_product(width: usize) -> String {
    let combinations = 1usize << width;
    let ty = vec!["Bool"; width].join(" ");
    let mut arms = String::new();
    for combination in 0..combinations.saturating_sub(1) {
        let components = (0..width)
            .map(|bit| {
                if combination >> (width - 1 - bit) & 1 == 1 {
                    "true"
                } else {
                    "false"
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        arms.push_str(&format!(" case {{{components}}} do 1i32 endcase"));
    }
    format!(
        "fn f {{t: {{{ty}}}}} r: I32 do return match t{arms} case _ do 0i32 endcase endmatch endfn\n"
    )
}

/// The checker gives one coverage question [`COVERAGE_LIMIT`] units of
/// work: a `match` over eight `Bool` components with 256 arms is decided,
/// and one over twelve with 4,096 is `@pattern.unsupportedCoverage` at the
/// `match` and never accepted.
#[test]
fn coverage_has_a_fixed_limit() {
    assert_eq!(COVERAGE_LIMIT, 1 << 22);
    assert_eq!(faults(&bool_product(8)), []);
    let source = bool_product(12);
    let start = source.find("match").unwrap_or(usize::MAX);
    let end = source
        .find("endmatch")
        .map_or(usize::MAX, |end| end + "endmatch".len());
    assert_eq!(
        faults(&source),
        [(
            DiagnosticCode::PatternUnsupportedCoverage,
            vibra_diagnostics::ByteSpan::new(start, end)
        )]
    );
}

/// Patterns of every kind take their value apart at run time.
#[test]
fn patterns_bind_at_run_time() {
    let source =
        "fn main {} r: I32 do let {a b} = {1i32 2i32} return (I32.add a b) endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "3i32").as_str()));
    let source = "fn main {} r: I32 do return (f {3i32 4i32}) endfn\nfn f {{a b}: {I32 I32}} r: I32 do return (I32.add a b) endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "7i32").as_str()));
    let source = "fn main {} r: I32 do return (I32.add (f [5i32]) (f [])) endfn\nfn f {l: (List I32)} r: I32 do let [head] = l otherwise return 10i32 endlet return head endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "15i32").as_str()));
    let source = "let zero: I32 = 0i32\nfn main {} r: I32 do return (I32.add (f 0i32) (f 5i32)) endfn\nfn f {n: I32} r: I32 do return match n case zero do 100i32 endcase case 5i32 do 1i32 endcase case _ do 2i32 endcase endmatch endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "101i32").as_str()));
    let source = "type Celsius = F64\ntype User = {name: Str id: I32}\nfn main {} r: I32 do let (Celsius c) = (Celsius 1.5f64) let {x = x} = {x = 2i32 y = 3i32} return match (User name = \"Ada\" id = 4i32) case (User id = i) do (I32.add i x) endcase endmatch endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "6i32").as_str()));
}

/// `try` leaves the callable with the absence and otherwise yields the
/// payload.
#[test]
fn try_propagates() {
    let source = "fn main {} r: I32 do return (I32.add (g (Option.some value = 1i32)) (g (Option.none))) endfn\nfn g {o: (Option I32)} r: I32 do return match (f o) case (Option.some value = v) do v endcase case (Option.none) do 10i32 endcase endmatch endfn\nfn f {o: (Option I32)} r: (Option I32) do let v = try o return (Option.some value = (I32.add v 1i32)) endfn\n";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "12i32").as_str()));
}

/// Outside a callable there is no result to leave with, so `try` is
/// invalid; the same rule makes it invalid directly in a `test` body.
#[test]
fn try_without_an_enclosing_result_is_invalid() {
    let source = "let o: (Option I32) = (Option.none)\nlet x: I32 = try o\n";
    assert_eq!(
        faults(source),
        [(DiagnosticCode::TypeInvalidTry, at(source, "try o", 0))]
    );
}

/// A bare `where` is read and its predicate checked; each construction of
/// the type states an obligation: one of a constant is decided by
/// evaluation, and one of a parameter that nothing establishes is unproved.
#[test]
fn bare_where_types_are_read() {
    let source = "type Small = I32 invariant lambda {v: I32} r: Bool do return (Ordered.greater v 0i32) endlambda endtype\nfn f {s: Small} r: I32 do return match s case (Small n) do n endcase endmatch endfn\n";
    assert_eq!(faults(source), []);
    let head = source
        .lines()
        .next()
        .map_or(String::new(), |line| format!("{line}\n"));
    let source = format!("{head}fn g {{}} r: Small do return (Small 1i32) endfn\n");
    assert_eq!(faults(&source), []);
    let source = format!("{head}fn g {{x: I32}} r: Small do return (Small x) endfn\n");
    assert_eq!(
        faults(&source),
        [(
            DiagnosticCode::ContractUnproved,
            at(&source, "(Small x)", 0)
        )]
    );
}

/// Patterns nest without bound: one nested far deeper than any type is
/// typed without recursion on the host stack, and the outermost level that
/// does not fit is the one fault.
#[test]
fn deeply_nested_patterns_are_checked_iteratively() {
    let depth = 20_000;
    let pattern = format!("{}x{}", "[".repeat(depth), "]".repeat(depth));
    let source =
        format!("fn f {{}} r: I32 do let {pattern} = 1i32 return 0i32 endfn\n");
    assert_eq!(
        faults(&source),
        [(DiagnosticCode::TypeMismatch, at(&source, &pattern, 0))]
    );
}

#[test]
fn guarded_cases_bind_before_testing_and_continue_on_false() {
    let src = "fn pick {flag: Bool} r: I32 do return match flag
        case b when b do 7i32 endcase
        case _ do 3i32 endcase
        endmatch endfn
        fn main {} r: I32 do return (I32.add (pick false) (pick true)) endfn\n";
    assert_eq!(run(src).as_deref(), Ok(value("i32", "10i32").as_str()));
    let recursive = format!(
        "fn again {{b: Bool}} r: Bool do return (again b) endfn\n{}",
        src.replace("when b", "when (again b)")
    );
    assert!(
        faults(&recursive)
            .iter()
            .any(|(code, _)| *code == DiagnosticCode::ContractUnsupportedPredicate)
    );
    let partial = src.replace("case _ do 3i32 endcase", "");
    assert!(!uncovered(&partial).is_empty());
    let mismatch = src.replace("when b", "when 1i32");
    assert!(
        faults(&mismatch)
            .iter()
            .any(|(code, _)| *code == DiagnosticCode::TypeMismatch)
    );
    let dead = src.replace("case b", "case _ do 1i32 endcase case b");
    assert!(
        faults(&dead)
            .iter()
            .any(|(code, _)| *code == DiagnosticCode::PatternUnreachableArm)
    );
}

#[test]
fn ordered_preconditions_stop_at_first_failure() {
    for (args, expected) in [
        ("false false", "1i32"),
        ("true false", "2i32"),
        ("true true", "3i32"),
    ] {
        for (head, tail) in [
            ("fn pick", "endfn"),
            ("let pick: (Fn {Bool Bool} I32) = lambda", "endlambda"),
        ] {
            let source = format!(
                "{head} {{a: Bool b: Bool}} r: I32
                requires a else 1i32 endrequires
                requires b else 2i32 endrequires
                ensures false else 3i32 endensures
                do return 0i32 {tail}
                fn main {{}} r: I32 do return (pick {args}) endfn\n"
            );
            assert_eq!(
                run(&source).as_deref(),
                Ok(value("i32", expected).as_str()),
                "{source}"
            );
        }
    }
}

#[test]
fn ordered_preconditions_prove_each_bare_clause() {
    let src =
        "fn pick {a: Bool b: Bool} r: Bool requires a requires b do return b endfn
fn main {} r: Bool do return (pick true false) endfn\n";
    assert!(
        faults(src)
            .iter()
            .any(|(code, _)| *code == DiagnosticCode::ContractRefuted),
        "{:?}",
        faults(src)
    );
    assert!(faults(&src.replace("true false", "true true")).is_empty());
    assert!(
        faults(&src.replace("requires a", "requires a else false endrequires"))
            .iter()
            .any(|(code, _)| *code == DiagnosticCode::SyntaxInvalidForm)
    );
}

#[test]
fn positional_enum_payloads_keep_their_shape() {
    let encoded = run(
        "type Mark = enum {point: I32}\nfn main {} r: Mark do return (Mark.point 3i32) endfn\n",
    );
    assert!(
        encoded
            .as_ref()
            .is_ok_and(|text| text.ends_with("variant = @point argument = 3i32}}")),
        "{encoded:?}"
    );
    let tuple = "type Mark = enum {point: {I32 I32} done: Void}
fn main {} r: I32 do
  match (Mark.point {8i32 1i32})
    case (Mark.point {a b}) do return a endcase
    case (Mark.done _) do return 0i32 endcase
  endmatch
endfn\n";
    assert_eq!(
        run(tuple).as_deref(),
        Ok(value("i32", "8i32").as_str()),
        "{:?}",
        faults(tuple)
    );

    let src = "type Shape = enum {circle: I32 rectangle: {w: I32} empty: {}}
fn main {} r: I32 do
  match (Shape.circle 4i32)
    case (Shape.circle r) do return r endcase
    case (Shape.rectangle w = w) do return w endcase
    case (Shape.empty) do return 0i32 endcase
  endmatch
endfn\n";
    assert_eq!(
        run(src).as_deref(),
        Ok(value("i32", "4i32").as_str()),
        "{:?}",
        faults(src)
    );
    for bad in [
        src.replace("circle 4i32", "circle"),
        src.replace("circle 4i32", "circle value = 4i32"),
        src.replace("circle r", "circle value = r"),
    ] {
        assert!(
            faults(&bad)
                .iter()
                .any(|(code, _)| *code == DiagnosticCode::TypeArgumentMismatch),
            "{bad} {:?}",
            faults(&bad)
        );
    }
    let generic = "type Box = enum {some: T} generic {T} endtype
fn main {} r: I32 do
  let b: (Box {x: I32}) = (Box.some {x = 5i32})
  match b case (Box.some value) do return value.x endcase endmatch
endfn\n";
    assert_eq!(
        run(generic).as_deref(),
        Ok(value("i32", "5i32").as_str()),
        "{:?}",
        faults(generic)
    );
}

#[test]
fn anonymous_enum_roundtrip() {
    let source = "fn read {item: enum {miss: {} hit: I32}} n: I32 do
        return match item
            case (.hit x) do x endcase
            case (.miss) do 0i32 endcase
        endmatch
    endfn
    fn main {} n: I32 do
        let item: enum {hit: I32 miss: {}} = (.hit 6i32)
        return (read item)
    endfn";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "6i32").as_str()));
}

#[test]
fn anonymous_enum_requires_owner() {
    for (src, expected) in [
        (
            "fn main {} n: I32 do let a = (.hit 2i32) return 1i32 endfn",
            DiagnosticCode::TypeAmbiguousInference,
        ),
        (
            "type A = enum {hit: I32} fn main {} n: A do return (.hit 2i32) endfn",
            DiagnosticCode::TypeMismatch,
        ),
    ] {
        assert!(
            faults(src).iter().any(|(code, _)| *code == expected),
            "{:?}",
            faults(src)
        );
    }
}

#[test]
fn anonymous_enum_named_slots_and_context() {
    let source = "fn pick {} item: enum {hit: {y: I32 x: I32} miss: {}} do
        return (.hit y = 2i32 x = 5i32)
    endfn
    fn read {item: enum {miss: {} hit: {x: I32 y: I32}}} n: I32 do
        return match item
            case (.hit x = a) do a endcase
            case (.miss) do 0i32 endcase
        endmatch
    endfn
    fn main {} n: I32 do return (I32.add (read (pick)) (read (.miss))) endfn";
    assert_eq!(run(source).as_deref(), Ok(value("i32", "5i32").as_str()));
}

#[test]
fn anonymous_enum_rejections() {
    for (src, code) in [
        (
            "fn f {} x: enum {a: {} a: I32} do return (.a) endfn",
            DiagnosticCode::NameRedeclaration,
        ),
        (
            "fn f {} x: enum {a: {}} do return (.b) endfn",
            DiagnosticCode::TypeMismatch,
        ),
        (
            "fn f {} x: enum {a: {}} do return (.a 2i32) endfn",
            DiagnosticCode::TypeArgumentMismatch,
        ),
    ] {
        assert!(
            faults(src).iter().any(|(found, _)| *found == code),
            "{src}: {:?}",
            faults(src)
        );
    }
}

#[test]
fn anonymous_enum_missing_case() {
    let notes = uncovered(
        "fn f {x: enum {z: {} b: {} a: {}}} y: I32 do return match x case (.z) do 1i32 endcase endmatch endfn",
    );
    assert!(notes.iter().any(|s| s.contains("(.a)")), "{notes:?}");
}

#[test]
fn associated_constants_select_explicit_implementation() {
    let source="interface Encoding generic {Unit} do
        let width: U64
        let zero: Unit
    endinterface
    type Wire = U32 do
        impl (Encoding U8) do
            let width: U64 = 8u64
            let zero: U8 = 0u8
        endimpl
        impl (Encoding U16) do
            let width: U64 = 16u64
            let zero: U16 = 0u16
        endimpl
    endtype
    fn main {} bits: U64 do return (U64.add Wire.(Encoding U8).width Wire.(Encoding U16).width) endfn";
    assert_eq!(run(source).as_deref(), Ok(value("u64", "24u64").as_str()));
}

#[test]
fn associated_constants_plain() {
    let source = "interface Packet do let width: U64 endinterface
    type Octet = U8 do impl Packet do let width: U64 = 8u64 endimpl endtype
    fn main {} bits: U64 do return Octet.Packet.width endfn";
    assert_eq!(run(source).as_deref(), Ok(value("u64", "8u64").as_str()));
}

#[test]
fn associated_constants_bound() {
    let source="interface Packet do let width: U64 endinterface
        type Octet = U8 do impl Packet do let width: U64 = 8u64 endimpl endtype
        fn size {item: T} bits: U64 generic {T} where T: Packet do return T.Packet.width endfn
        fn main {} bits: U64 do return (size (Octet 0u8)) endfn";
    assert_eq!(run(source).as_deref(), Ok(value("u64", "8u64").as_str()));
}

#[test]
fn associated_constants_require_matching_keys() {
    let source = "interface Encoding generic {Unit} do let width: U64 endinterface
        type Wire = U8 do impl (Encoding U8) do let width: U64 = 8u64 endimpl endtype
        fn main {} bits: U64 do return Wire.(Encoding U8).width endfn";
    for bad in [
        "Wire.Encoding.width",
        "Wire.(Encoding U32).width",
        "Wire.(Encoding).width",
        "Wire.(Encoding Unit = U8).width",
        "Wire.(Encoding U8 U16).width",
        "Wire.(Encoding U8).absent",
    ] {
        assert!(
            !faults(&source.replace("Wire.(Encoding U8).width", bad)).is_empty(),
            "{bad}"
        );
    }
    let dynamic = source.replace("= 8u64", "= (U64.add 1u64 7u64)");
    assert!(
        faults(&dynamic)
            .iter()
            .any(|(code, _)| *code == DiagnosticCode::TypeNotConstant),
        "{:?}",
        faults(&dynamic)
    );
}
