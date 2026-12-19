//! Field reads: `docs/spec/01-source-language.md`, "Names and paths";
//! `docs/spec/06-runtime.md`, "Evaluation" (a field read yields the selected
//! component) and "Reclamation" (dropping a parent does not invalidate a live
//! child).
//!
//! The receiver is evaluated once. The field is resolved on the checked type
//! of that receiver, by the storage order of step 09, and the projected value
//! keeps its own reference after the receiver is released. Expected values
//! are written from those rules, never taken from a run.

use vibra_exec::{Inst, Program};
use vibra_ir::Value;
use vibra_lower::{form, lower};

use crate::source::agrees;
use crate::support::{checked, refused_by_checker};

/// The cell indices of the field reads of `program`, in instruction order.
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
fn reads(source: &str, expected: Value) -> Program {
    agrees(source, expected)
}

/// A field of a declared record is the cell of its declaration, whatever
/// order the construction wrote.
#[test]
fn a_declared_field_is_the_cell_of_its_declaration() {
    let source = "
        type User of {name: Str id: U8} endtype
        fn sample returns r: Str do
          return User(id: 1u8 name: \"Ada\").name
        endfn";
    let program = reads(source, Value::Str("Ada".to_owned()));
    assert_eq!(indices(&program), [0]);
    let id = "
        type User of {name: Str id: U8} endtype
        fn sample returns r: U8 do
          return User(id: 1u8 name: \"Ada\").id
        endfn";
    assert_eq!(indices(&reads(id, Value::U8(1))), [1]);
}

/// A structural record is stored in the canonical order of its names, so a
/// field written first can be the later cell.
#[test]
fn a_structural_field_is_the_cell_of_its_canonical_name() {
    let source = "
        fn sample returns r: Str do
          return {b: \"x\" a: 1u8}.b
        endfn";
    let program = reads(source, Value::Str("x".to_owned()));
    assert_eq!(indices(&program), [1]);
    let first = "
        fn sample returns r: U8 do
          return {b: \"x\" a: 1u8}.a
        endfn";
    assert_eq!(indices(&reads(first, Value::U8(1))), [0]);
}

/// The receiver of a field read is a call, a binding, or another field read.
/// Nested records project through two reads.
#[test]
fn a_field_is_read_from_a_call_a_binding_and_a_nested_record() {
    let call = "
        type User of {name: Str} endtype
        fn make returns r: User do return User(name: \"Ada\") endfn
        fn sample returns r: Str do return make().name endfn";
    reads(call, Value::Str("Ada".to_owned()));

    let bound = "
        type User of {name: Str} endtype
        fn sample returns r: Str do
          let user be User(name: \"Ada\") endlet
          return user.name
        endfn";
    reads(bound, Value::Str("Ada".to_owned()));

    let nested = "
        type Inner of {city: Str} endtype
        type Outer of {inner: Inner} endtype
        fn sample returns r: Str do
          return Outer(inner: Inner(city: \"York\")).inner.city
        endfn";
    let program = reads(nested, Value::Str("York".to_owned()));
    assert_eq!(indices(&program), [0, 0]);
}

/// The projected value remains valid after the temporary that held its
/// container is released, and two reads of one field are two aliases.
#[test]
fn a_projected_value_outlives_its_container_and_aliases_twice() {
    let temporary = "
        type User of {name: Str} endtype
        fn take takes {s: Str} returns r: Str do return s endfn
        fn sample returns r: Str do
          return take(User(name: \"held\").name)
        endfn";
    reads(temporary, Value::Str("held".to_owned()));

    let twice = "
        type User of {name: Str} endtype
        fn sample returns r: Str do
          let user be User(name: \"Ada\") endlet
          let first be user.name endlet
          let second be user.name endlet
          return first
        endfn";
    let program = reads(twice, Value::Str("Ada".to_owned()));
    assert_eq!(indices(&program), [0, 0]);
}

/// A projected scalar is a typed consumer of its own: a `Bool` field is the
/// condition of an `if`, and a `U8` field is passed where a `U8` is required.
/// The verifier records `ANY` of a cell; the runtime still holds the class.
#[test]
fn a_projected_scalar_is_used_where_its_class_is_required() {
    let branch = "
        type Flag of {on: Bool} endtype
        fn sample returns r: U8 do
          return if Flag(on: Bool.true()).on then 1u8 else 0u8 endif
        endfn";
    reads(branch, Value::U8(1));

    let passed = "
        type Count of {n: U8} endtype
        fn take takes {n: U8} returns r: U8 do return n endfn
        fn sample returns r: U8 do
          return take(Count(n: 7u8).n)
        endfn";
    reads(passed, Value::U8(7));
}

/// A generic record instantiates the field type before the read.
#[test]
fn a_generic_record_projects_the_instantiated_field() {
    let source = "
        type Box(T) of {item: T} endtype
        fn sample returns r: Str do
          return Box(item: \"kept\").item
        endfn";
    reads(source, Value::Str("kept".to_owned()));
}

/// `Expr::Field` is in the slice. A missing field is refused by the checker,
/// never by an index of the lowering. `other pattern` and `entry parameter
/// that is a record` stay refused: neither follows from field access.
#[test]
fn field_reads_are_in_the_slice_and_the_residue_stays_refused() {
    assert!(form::SLICE.contains(&form::FIELD));
    assert!(!form::REFUSED.contains(&form::FIELD));
    assert!(form::REFUSED.contains(&form::OTHER_PATTERN));
    assert!(form::REFUSED.contains(&form::ENTRY_RECORD));

    let missing = "
        type User of {name: Str} endtype
        fn sample returns r: Str do
          return User(name: \"Ada\").id
        endfn";
    let diagnostics = refused_by_checker(missing);
    assert!(
        diagnostics.contains("UnknownRecordField")
            || diagnostics.contains("unknownRecordField"),
        "{diagnostics}"
    );

    let pattern = "
        fn sample returns r: U8 do
          return match 1u8
            case 1u8 1u8
            case _ 0u8
          endmatch
        endfn";
    assert_eq!(crate::refusal(&checked(pattern).1), form::OTHER_PATTERN);
}

/// The receiver of a field read is evaluated once.
#[test]
fn the_receiver_of_a_field_read_is_evaluated_once() {
    let source = "
        type User of {name: Str} endtype
        fn mark returns r: User do return User(name: \"once\") endfn
        fn sample returns r: Str do return mark().name endfn";
    let program = reads(source, Value::Str("once".to_owned()));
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
    // `sample` calls `mark` once; `mark` itself returns.
    assert_eq!(calls, 1, "{program}");
    let _ = lower(&checked(source).1).unwrap();
}
