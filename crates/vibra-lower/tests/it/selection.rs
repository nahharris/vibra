//! `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Selection and dynamic
//! dispatch": a contract call on a receiver open in a type parameter selects
//! its member from the implementation table, and the entry of the selected
//! row passes the binders the match fixed, and those a bound's label fixes,
//! in front of the operands.

use vibra_exec::{Callee, Inst, Part, Program, Terminator};
use vibra_ir::Value;
use vibra_lower::form;

use crate::source::agrees;
use crate::support::checked;

/// `Holder`, implemented by `Box` with the item `I32` and by `Flag` with the
/// item `Bool`.
const HOLDER: &str = "
interface Holder
  type Item endtype
  fn first takes {value: Self} returns r: Item endfn
  fn weigh takes {value: Self item: Item} returns r: I32 endfn
endinterface
type Box of I32
  impl Holder
    type Item of I32 endtype
    fn first takes {value: Self} returns r: I32 do let Box(x) be value endlet return x endfn
    fn weigh takes {value: Self item: I32} returns r: I32 do return I32.add(item 1i32) endfn
  endimpl
endtype
type Flag of Bool
  impl Holder
    type Item of Bool endtype
    fn first takes {value: Self} returns r: Bool do let Flag(x) be value endlet return x endfn
    fn weigh takes {value: Self item: Bool} returns r: I32 do if item then return 10i32 else return 20i32 endif endfn
  endimpl
endtype
";

/// The selections of `program`, as the interface, the part and the number
/// of operands each names.
fn selections(program: &Program) -> Vec<(u32, Part, usize)> {
    program
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.insts)
        .filter_map(|inst| match inst {
            Inst::Select {
                interface,
                part,
                arguments,
                ..
            } => Some((*interface, *part, arguments.len())),
            _ => None,
        })
        .collect()
}

/// A generic function calls two members of its bound on its parameter: each
/// call selects the row of the type it runs at, and the item one member gives
/// is the operand of the other.
#[test]
fn a_call_on_a_parameter_selects_the_member_of_the_row_of_its_type() {
    let source = format!(
        "{HOLDER}
fn weight(T) takes {{t: T}} returns r: I32 given {{T: Holder}} do return Holder.weigh(t Holder.first(t)) endfn
fn sample returns r: I32 do return I32.add(weight(Box(4i32)) weight(Flag(Bool.true()))) endfn"
    );
    let program = agrees(&source, Value::I32(15));
    assert_eq!(
        selections(&program),
        // `weigh` is numbered first, when its call is met, and selected after
        // its operand `first` is.
        [(0, Part::Member(1), 0), (0, Part::Member(0), 0)],
        "{program}"
    );
    // One row for each implementation, each with an entry for each member.
    assert_eq!(program.implementations.len(), 2, "{program}");
    for row in &program.implementations {
        assert_eq!((row.interface, row.binders), (0, 0), "{program}");
        let members = row.members.iter().map(|(member, _)| *member);
        assert_eq!(members.collect::<Vec<_>>(), [0, 1], "{program}");
        for (_, entry) in &row.members {
            let entry = &program.functions[usize::try_from(entry.0).unwrap()];
            assert!(entry.env, "{program}");
            assert!(
                matches!(
                    entry.blocks[0].term,
                    Terminator::TailCall {
                        callee: Callee::Direct(_),
                        ..
                    }
                ),
                "{program}"
            );
        }
    }
}

/// The call that selects is in tail position: the transfer through the
/// selected value replaces the frame.
#[test]
fn a_selected_call_in_tail_position_is_a_tail_transfer() {
    let source = format!(
        "{HOLDER}
fn weigh(T) takes {{t: T item: I32}} returns r: I32 given {{T: Holder(Item: I32)}} do return Holder.weigh(t item) endfn
fn sample returns r: I32 do return weigh(Box(1i32) 41i32) endfn"
    );
    let program = agrees(&source, Value::I32(42));
    let tail = program
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .any(|block| {
            matches!(
                block.term,
                Terminator::TailCall {
                    callee: Callee::Indirect(_, _),
                    ..
                }
            )
        });
    assert!(tail, "{program}");
}

/// A row whose binder only a bound's label fixes: the entry of `Bag(T)`'s
/// `size` reads `T` from its environment and selects the item of `T`'s row
/// of `Holder`. Two keys of `Holder` give two choices, `I32` and `Bool`.
#[test]
fn an_entry_selects_the_choice_that_fixes_a_binder_its_key_leaves_open() {
    let source = format!(
        "{HOLDER}
interface Sized
  fn size takes {{value: Self}} returns r: I32 endfn
endinterface
type Bag(T) of T given {{T: Holder}}
  impl Sized
    fn size takes {{value: Self}} returns r: I32 do let Bag(t) be value endlet return Holder.weigh(t Holder.first(t)) endfn
  endimpl
endtype
fn total(S) takes {{s: S}} returns r: I32 given {{S: Sized}} do return Sized.size(s) endfn
fn sample returns r: I32 do return I32.add(total(Bag(Box(4i32))) total(Bag(Flag(Bool.false())))) endfn"
    );
    let program = agrees(&source, Value::I32(25));
    let choices = selections(&program)
        .into_iter()
        .filter(|(_, part, _)| matches!(part, Part::Choice(_)))
        .count();
    assert_eq!(choices, 1, "{program}");
    // `Holder` gives its item, its only choice, in both of its rows.
    let holder = program
        .implementations
        .iter()
        .filter(|row| row.choices.len() == 1)
        .count();
    assert_eq!(holder, 2, "{program}");
}

fn ordering(case: &str) -> Value {
    Value::Variant {
        case: case.into(),
        fields: Vec::new(),
    }
}

/// The function of `program` whose name ends with `name`.
fn named<'p>(program: &'p Program, name: &str) -> &'p vibra_exec::Function {
    program
        .functions
        .iter()
        .find(|function| function.name.ends_with(name))
        .unwrap_or_else(|| panic!("no {name} in\n{program}"))
}

/// `Ordered` at a type parameter selects the declared row of the type it
/// runs at, as a declared interface does (`docs/spec/02-type-system.md`,
/// "Dict keys, equality, and order").
#[test]
fn a_structural_interface_selects_the_row_of_the_closed_type() {
    let source = "fn least(T) takes {a: T b: T} returns r: Ordering given {T: Ordered} do return Ordered.compare(a b) endfn
        fn sample returns r: Ordering do return least(1u8 2u8) endfn";
    let program = agrees(source, ordering("less"));
    assert_eq!(selections(&program), [(0, Part::Member(0), 0)], "{program}");
    // Only the row of `U8` is held: no descriptor of another type exists.
    assert_eq!(program.implementations.len(), 1, "{program}");
}

/// The inherited `Ordered.greater` at `I32` keeps one body: it calls
/// `compare` at its open `Self`, which selects the row of `I32`, and the
/// body is entered again at `U8` from the same function.
#[test]
fn an_inherited_default_of_ordered_selects_compare_at_each_receiver() {
    let source = "fn sample returns r: Bool do
          return Bool.and(Ordered.greater(3i32 2i32) Ordered.lessOrEqual(4u8 4u8))
        endfn";
    let program = agrees(
        source,
        Value::Variant {
            case: "true".into(),
            fields: Vec::new(),
        },
    );
    let greater = program
        .functions
        .iter()
        .filter(|function| function.name.ends_with("Ordered.greater"))
        .count();
    assert_eq!(greater, 1, "{program}");
    assert!(
        selections(&program)
            .iter()
            .any(|(_, part, _)| *part == Part::Member(0)),
        "{program}"
    );
}

/// A tuple and a record compare component by component in storage order,
/// each by the row its component's descriptor selects; the first component
/// that is not `equal` decides, and the last is a tail call.
#[test]
fn a_tuple_and_a_record_compare_by_their_components_rows() {
    let source = "fn order(T) takes {a: T b: T} returns r: Ordering given {T: Ordered} do return Ordered.compare(a b) endfn
        fn same(T) takes {a: T b: T} returns r: Bool given {T: Equatable} do return Equatable.equal(a b) endfn
        fn isLess takes {o: Ordering} returns r: Bool do match o case Ordering.less() return true case _ return false endmatch endfn
        fn isGreater takes {o: Ordering} returns r: Bool do match o case Ordering.greater() return true case _ return false endmatch endfn
        fn isEqual takes {o: Ordering} returns r: Bool do match o case Ordering.equal() return true case _ return false endmatch endfn
        fn sample returns r: Bool do
          return Bool.and(
            Bool.and(isLess(order({1u8 9u16} {1u8 10u16})) isGreater(order({x: 2u8 y: 1u16} {x: 1u8 y: 5u16})))
            Bool.and(isEqual(Ordered.compare({4u8 5u8} {4u8 5u8})) Bool.not(same({x: 3u8 y: 4u16} {x: 3u8 y: 5u16})))
          )
        endfn";
    let program = agrees(
        source,
        Value::Variant {
            case: "true".into(),
            fields: Vec::new(),
        },
    );
    let tuple = named(&program, "the structural compare of a tuple of 2");
    let tail = tuple.blocks.iter().any(|block| {
        matches!(
            block.term,
            Terminator::TailCall {
                callee: Callee::Indirect(_, _),
                ..
            }
        )
    });
    assert!(tail, "{program}");
    named(&program, "the structural equal of {x y}");
}

/// An atom equals by its text. `Equatable` has a row for `Atom` and for each
/// atom singleton type a descriptor names.
#[test]
fn an_atom_equals_by_its_text() {
    let source = "fn same(T) takes {a: T b: T} returns r: Bool given {T: Equatable} do return Equatable.equal(a b) endfn
        fn sample returns r: Bool do
          let x: Atom be @red endlet
          let y: Atom be @blue endlet
          return Bool.and(same(x x) Bool.not(same(x y)))
        endfn";
    let program = agrees(
        source,
        Value::Variant {
            case: "true".into(),
            fields: Vec::new(),
        },
    );
    named(&program, "the structural equal of Atom");
}

/// 02 "Dict keys, equality, and order": atoms are ordered lexicographically
/// by the UTF-8 bytes of their spelling. `Ordered` has a row for `Atom`, and a
/// call of it that selects at an atom's descriptor answers that order: a
/// prefix is `less`, the first differing scalar decides whatever follows, a
/// multibyte scalar comes after every ASCII one, and equal spellings are
/// `equal`. Every answer is the reference interpreter's too.
#[test]
fn an_atom_is_ordered_by_its_spelling() {
    let order = |case: &str| Value::Variant {
        case: case.into(),
        fields: Vec::new(),
    };
    for (left, right, expected) in [
        ("@a", "@a", "equal"),
        ("@a", "@ab", "less"),
        ("@ab", "@a", "greater"),
        ("@b", "@ab", "greater"),
        ("@az", "@b", "less"),
        // The spelling keeps the quotes of a string part, so a quoted atom
        // comes before a bare word; two quoted parts compare their scalars.
        ("@\"\u{e9}\"", "@z", "less"),
        ("@a.\"\u{e9}\"", "@a.\"z\"", "greater"),
        ("@\"\u{e9}\"", "@\"\u{1f600}\"", "less"),
        ("@k.(1)", "@k.(2)", "less"),
    ] {
        let source = format!(
            "fn least(T) takes {{a: T b: T}} returns r: Ordering given {{T: Ordered}} do return Ordered.compare(a b) endfn
        fn sample returns r: Ordering do
          let x: Atom be {left} endlet
          let y: Atom be {right} endlet
          return least(x y)
        endfn"
        );
        let program = agrees(&source, order(expected));
        named(&program, "the structural compare of Atom");
    }
}
#[test]
fn destination_dispatch_uses_both_closed_keys_at_each_activation() {
    let source = "fn widen(T) takes {n: I16} returns r: T given {T: From(I16)} do return From.convert(n) endfn
fn sample returns r: I32 do
  let a: I32 be widen(1i16) endlet
  let b: I64 be widen(2i16) endlet
  let c: I32 be widen(3i16) endlet
  return I32.add(a c)
endfn";
    let program = agrees(source, Value::I32(4));
    assert_eq!(selections(&program), [(0, Part::Member(0), 1)]);
    assert_eq!(program.implementations.len(), 2, "{program}");
}

#[test]
fn destination_dispatch_checks_both_examples() {
    for source in [
        include_str!(
            "../../../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-destination-alternating/main.vib"
        ),
        include_str!(
            "../../../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-destination-result/main.vib"
        ),
    ] {
        let (_, program) = checked(&source.replacen("fn main", "fn sample", 1));
        let program = vibra_lower::lower(&program).unwrap();
        assert_eq!(selections(&program), [(0, Part::Member(0), 1)]);
        assert_eq!(program.implementations.len(), 2);
    }
}

#[test]
fn destination_dispatch_in_a_dead_branch_still_reaches_its_member() {
    let source = "
type Hidden of U8
  impl From(I16)
    fn convert takes {value: I16} returns converted: Self do
      let _ be fn labelled {d: Dict(U8 U8) be [1u8: 2u8]} returns r: Dict(U8 U8) do return d endfn endlet
      return Hidden(1u8)
    endfn
  endimpl
endtype
fn widen(T) takes {n: I16} returns r: T given {T: From(I16)} do return From.convert(n) endfn
fn sample returns r: I32 do
  if Bool.false() then
    let x: Hidden be widen(2i16) endlet
    return 0i32
  else
    return widen(3i16)
  endif
endfn";
    let (_, program) = checked(source);
    assert_eq!(crate::refusal(&program), form::OTHER_LITERAL);
}

#[test]
fn destination_dispatch_distinguishes_two_sources_for_one_destination() {
    let source = "
fn widen(S T) takes {n: S} returns r: T given {T: From(S)} do return From.convert(n) endfn
fn sample returns r: I32 do
  let a: I32 be widen(-1i8) endlet
  let b: I32 be widen(255u8) endlet
  return I32.add(a b)
endfn";
    let program = agrees(source, Value::I32(254));
    assert_eq!(selections(&program), [(0, Part::Member(0), 1)]);
    let [a, b] = program.implementations.as_slice() else {
        panic!("{program}")
    };
    assert_eq!(a.receiver, b.receiver);
    assert_ne!(a.arguments, b.arguments);
}

#[test]
fn destination_dispatch_reaches_only_the_requested_parser() {
    let source = r#"use @std.core.ConversionError enduse
fn parse(T) takes {s: Str} returns r: Result(T ConversionError)
  given {T: TryFrom(Str Error: ConversionError)} do return TryFrom.convert(s) endfn
fn sample returns r: Result(U8 ConversionError) do return parse("-1") endfn"#;
    let (_, program) = checked(source);
    let uses = vibra_lower::uses(&program);
    let symbols = uses
        .intrinsics
        .iter()
        .map(|row| row.symbol())
        .collect::<Vec<_>>();
    assert_eq!(symbols, ["u8.parse"]);
}

/// Only the direct call names Box. A value of the same function can still
/// enter the other implementation, so narrowing to Box would lose Flag.
#[test]
fn destination_dispatch_keeps_the_keys_of_an_escaped_function() {
    let source = "
interface Make
  fn make returns r: Self endfn
endinterface
type Box of I32
  impl Make
    fn make returns r: Self do return Box(5i32) endfn
  endimpl
endtype
type Flag of I32
  impl Make
    fn make returns r: Self do return Flag(9i32) endfn
  endimpl
endtype
fn make(T) returns r: T given {T: Make} do return Make.make() endfn
fn sample returns r: I32 do
  let x: Box be make() endlet
  let f: Fn({} Flag) be make endlet
  let Box(a) be x endlet
  let Flag(b) be f() endlet
  return I32.add(a b)
endfn";
    let program = agrees(source, Value::I32(14));
    assert_eq!(program.implementations.len(), 2);
}

#[test]
fn inherited_member_keeps_self_and_its_own_bound_separate() {
    let source = include_str!("../../../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-default-selected/main.vib").replace("fn main", "fn sample");
    let program = agrees(&source, Value::I32(46));
    assert_eq!(program.implementations.len(), 2);
}

#[test]
fn preflight_visits_an_inherited_body_even_in_a_dead_branch() {
    let source = "
interface Read
  fn get takes {x: Self} returns r: U8 do let _ be fn labelled {d: Dict(U8 U8) be [1u8: 2u8]} returns r: Dict(U8 U8) do return d endfn endlet return 1u8 endfn
endinterface
type Box of U8 impl Read endimpl endtype
fn read(T) takes {x: T} returns r: U8 given {T: Read} do return Read.get(x) endfn
fn sample returns r: U8 do if Bool.false() then let c be read(Box(1u8)) endlet return 2u8 else return 1u8 endif endfn";
    let (_, program) = checked(source);
    assert_eq!(crate::refusal(&program), form::OTHER_LITERAL);
}

#[test]
fn inherited_procedure_fills_once_and_runs_on_each_await() {
    let source = "
interface Read
  type Item endtype
  proc get takes {x: Self} labelled {items: List(Item) be []} returns r: U8 do return 7u8 endproc
endinterface
type Box(T) of T impl Read type Item of T endtype endimpl endtype
proc read(T) takes {x: T} returns r: U8 performs {Read} given {T: Read} do
  let p be Read.get(x) endlet
  let a be await p endlet
  return U8.add(a await p)
endproc
proc sample returns r: U8 performs {Read} do return await read(Box(1u8)) endproc";
    let program = crate::support::lowered(&checked(source).1);
    for quota in [1, vibra_nexus::UNBOUNDED] {
        let run = crate::support::stepped(&program, quota);
        assert_eq!(run.bytes, [14]);
        assert_eq!(
            run.visits
                .iter()
                .filter(|visit| visit.name.ends_with(" default items"))
                .count(),
            1
        );
    }
}

#[test]
fn rejected_members_do_not_hide_a_following_valid_definition() {
    for (members, expected) in [
        ("", "TypeMissingAbstractMember"),
        (
            "fn read takes {x: Self} returns r: U8 do return 0u8 endfn fn extra takes {x: Self} returns r: U8 do return 1u8 endfn",
            "TypeDefaultOverride",
        ),
    ] {
        let source = format!(
            "
interface Read
  fn read takes {{x: Self}} returns r: U8 endfn
  fn extra takes {{x: Self}} returns r: U8 do return Read.read(x) endfn
endinterface
type Box of U8 impl Read {members} endimpl endtype
fn sample returns r: U8 do return 1u8 endfn"
        );
        let diagnostics = crate::support::refused_by_checker(&source);
        assert!(diagnostics.contains(expected), "{diagnostics}");
        assert_eq!(
            diagnostics.matches("Diagnostic {").count(),
            1,
            "{diagnostics}"
        );
    }
}

#[test]
fn inherited_guard_runs_under_the_selected_interface_arguments() {
    let source = "
interface Feed(S)
  fn feed takes {x: Self item: S ok: Bool} returns r: I32 requires ok else 3i32 do return 9i32 endfn
endinterface
type Box(T) of T impl Feed(T) endimpl endtype
fn check(T S) takes {x: T item: S ok: Bool} returns r: I32 given {T: Feed(S)} do return Feed.feed(x item ok) endfn
fn sample returns r: I32 do return I32.add(check(Box(1u8) 2u8 Bool.false()) check(Box(1i32) 2i32 Bool.true())) endfn";
    agrees(source, Value::I32(12));
}

#[test]
fn a_dict_key_with_no_static_comparison_is_compared_by_its_selected_row() {
    let source = "
fn count(K) takes {a: K b: K} returns n: U64 given {K: Ordered} do
  let d: Dict(K U8) be [a: 1u8 b: 2u8] endlet
  return List.length(Dict.entries(d))
endfn
fn sample returns n: U64 do
  let d: Dict({I32 I32} U8) be [{2i32 1i32}: 1u8 {1i32 5i32}: 2u8 {1i32 3i32}: 3u8] endlet
  return U64.add(List.length(Dict.entries(d)) count(1u8 2u8))
endfn";
    let program = agrees(source, Value::U64(5));
    assert!(
        program
            .functions
            .iter()
            .any(|function| function.name == "the structural compare of a tuple of 2"),
    );
}
