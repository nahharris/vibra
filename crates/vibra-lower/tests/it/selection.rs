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
                    callee: Callee::Indirect(_),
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

/// A member of an interface a type may implement with no declaration keeps
/// its refusal: a receiver may have no row.
#[test]
fn a_structural_interface_keeps_its_refusal() {
    let source = "fn least(T) takes {a: T b: T} returns r: Ordering given {T: Ordered} do return Ordered.compare(a b) endfn
        fn sample returns r: Ordering do return least(1u8 2u8) endfn";
    let (_, program) = checked(source);
    assert_eq!(crate::refusal(&program), form::DYNAMIC_CONTRACT);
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
  fn get takes {x: Self} returns r: Char do return 'a' endfn
endinterface
type Box of U8 impl Read endimpl endtype
fn read(T) takes {x: T} returns r: Char given {T: Read} do return Read.get(x) endfn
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
