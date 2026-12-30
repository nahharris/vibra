//! The edge of the lowering: the rarest programs it takes, and the witness of
//! a contract call it refuses, which only constructed IR has.

use std::sync::Arc;

use vibra_exec::{Inst, Program, Terminator};
use vibra_ir::{
    Binder, Bound, CheckedFunction, CheckedModuleSet, CheckedProgram, Implementation,
    ImplementationRecord, ModuleSetParts, SignatureRecord, Type, Value,
};
use vibra_lower::form;

use crate::fixtures::named;
use crate::source::agrees;
use crate::support::checked;
const LONELY: &str = "
interface Lonely
  fn get takes {x: Self} labelled {n: U8 be 1u8} returns r: U8 endfn
  proc later takes {x: Self} returns r: U8 endproc
  fn twice takes {x: Self} returns r: U8 do return (U8.add (Lonely.get x) (through x)) endfn
endinterface
fn through(T) takes {x: T} returns r: U8 given {T: Lonely} do return (Lonely.get x n = 2u8) endfn
";

/// `program` runs to `7` and selects nothing: an interface nothing implements
/// has no row to select from.
fn seven(body: &str) -> Program {
    let program = agrees(&format!("{LONELY}{body}"), Value::U8(7));
    assert!(program.implementations.is_empty(), "{program}");
    let selects = program
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.insts)
        .any(|inst| matches!(inst, Inst::Select { .. }));
    assert!(!selects, "{program}");
    program
}

/// 02, "Interface values": a call through an interface value runs the member
/// of the held type. Nothing implements `Lonely`, so no value holds one: the
/// call is checked, and ends in the trap of an impossible state.
#[test]
fn a_call_of_an_interface_nothing_implements_lowers_and_never_runs() {
    for call in [
        "Lonely.get(v)",
        "Lonely.get(v n: 3u8)",
        "Lonely.twice(v)",
        "U8.add(1u8 Lonely.get(v))",
    ] {
        let program = seven(&format!(
            "fn sample returns r: U8 do
  let x: (Option Lonely) be (Option.none) endlet
  return match x case (Option.some value = v) {call} case (Option.none) 7u8 endmatch
endfn"
        ));
        let traps = program
            .functions
            .iter()
            .flat_map(|function| &function.blocks)
            .filter(|block| matches!(block.term, Terminator::Trap { .. }))
            .count();
        // The end of the match, and the end of each call.
        assert!(traps >= 2, "{call}\n{program}");
    }
    // A member that is a procedure, and one in a callable that is not called.
    seven(
        "fn sample returns r: U8 do
  let x: (List Lonely) be [] endlet
  let f be lambda takes {v: Lonely} returns r: U8 do return (Lonely.get v) endlambda endlet
  let (Option.some value = v) be (x 0u64) else return 7u8 endlet
  let _ be (Lonely.later v) endlet
  return (f v)
endfn",
    );
}

/// A dict default is one value: its entries in key order, one of each key.
#[test]
fn a_dict_constant_is_the_list_of_its_pairs_in_key_order() {
    let program = agrees(
        "
fn pick labelled {xs: (Dict U8 Str) be [2u8 = \"b\" 1u8 = \"a\" 2u8 = \"c\"]} returns r: (Dict U8 Str) do return xs endfn
fn sample returns r: Str do
  let xs be (pick) endlet
  let (Option.some value = a) be (xs 1u8) else return \"\" endlet
  let (Option.some value = c) be (xs 2u8) else return \"\" endlet
  return (Str.concat a c)
endfn",
        Value::Str("ac".into()),
    );
    let texts = program
        .constants
        .iter()
        .filter(|constant| matches!(constant, vibra_exec::Constant::Str(text) if text == "b"))
        .count();
    assert_eq!(texts, 0, "the replaced value is not in the constant");
}

/// The subject of a `match` is any expression, one that names a function or
/// writes one included.
#[test]
fn a_match_on_a_function_binds_it() {
    for subject in ["k", "fn returns r: U8 do return 7u8 endfn"] {
        agrees(
            &format!(
                "fn k returns r: U8 do return 7u8 endfn
fn sample returns r: U8 do return match {subject} case (f f) endmatch endfn"
            ),
            Value::U8(7),
        );
    }
}

/// A program that calls `Shown.show` through an interface value, beside the
/// one implementation of `Shown`, and a bound that names `List(U8)`.
const SHOWN: &str = "
interface Shown
  fn show takes {x: Self} returns r: U8 endfn
endinterface
type Box(T) of (List T)
  impl Shown
    fn show takes {x: Self} returns r: U8 do return 7u8 endfn
  endimpl
endtype
fn bounded(T) takes {x: T} returns r: T given {T: (Iter Item = (List U8))} do return x endfn
fn sample returns r: U8 do
  let x: (Option Shown) be (Option.none) endlet
  return match x case (Option.some value = v) (Shown.show v) case (Option.none) 7u8 endmatch
endfn";

/// `program`, of [`SHOWN`], whose implementation has a second binder `U` that
/// only its first one fixes, by the bound `Iter(Item: List(U))`.
fn with_a_binder_inside_a_choice(program: &CheckedProgram) -> CheckedProgram {
    let set = program.module_set();
    let mut functions: Vec<CheckedFunction> = set.functions().to_vec();
    let bounded = functions
        .iter()
        .find(|function| function.name.ends_with(".bounded"))
        .expect("the source declares the bound");
    let bound = bounded.signature.binders()[0]
        .bound()
        .expect("a bound")
        .clone();
    let bound = Bound {
        choices: named(vec![("Item", Type::list(Type::Binder(1)))]),
        ..bound
    };
    let binders = vec![
        Binder::new("T", Some(bound)).unwrap(),
        Binder::new("U", None).unwrap(),
    ];
    let mut implementations = set.implementations().to_vec();
    let row = implementations
        .iter_mut()
        .find(|row| row.contract().interface.path().ends_with(".Shown"))
        .expect("the source implements the interface");
    let (_, member) = row.members()[0];
    let show = &mut functions[member];
    show.signature =
        SignatureRecord::new(binders.clone(), show.signature.type_info().clone())
            .unwrap();
    *row = Implementation::new(
        ImplementationRecord::new(
            binders,
            row.contract().clone(),
            row.receiver().clone(),
            row.record().choices().clone(),
        )
        .unwrap(),
        row.members().to_vec(),
    )
    .unwrap();
    let set = CheckedModuleSet::try_new(ModuleSetParts {
        library: set.library().clone(),
        types: set.types().types().values().cloned().collect(),
        interfaces: set.interfaces().values().cloned().collect(),
        globals: set.globals().to_vec(),
        functions,
        implementations,
    })
    .expect("the constructed set is valid");
    CheckedProgram::for_entry(Arc::clone(&set), program.entry()).unwrap()
}

/// The witness of `non-static contract call`. An `impl` declares no
/// parameters of its own, so its key names every one: no source has a binder
/// a selection would take out of a choice. Constructed IR has, and the call is
/// refused before anything is lowered.
#[test]
fn a_binder_inside_a_choice_refuses_the_contract_call() {
    agrees(SHOWN, Value::U8(7));
    let (_, source) = checked(SHOWN);
    let constructed = with_a_binder_inside_a_choice(&source);
    assert_eq!(crate::refusal(&constructed), form::DYNAMIC_CONTRACT);
}

/// 06, "Closures": a closure reads the values it captured and the arguments
/// of each call, whichever it selects, and one inside another captures what
/// the outer one holds.
#[test]
fn a_closure_reads_its_captures_and_its_parameters_on_each_call() {
    agrees(
        "
fn choose takes {left: Str right: Str} returns f: (Fn {Bool Str} Str) do
  return lambda takes {first: Bool last: Str} returns r: Str do
    return (Str.concat if first then left else right endif last)
  endlambda
endfn
fn sample returns r: Str do
  let f be (choose \"a\" \"b\") endlet
  return (Str.concat (f (Bool.true) \"1\") (f (Bool.false) \"2\"))
endfn",
        Value::Str("a1b2".into()),
    );
    agrees(
        "
fn nest takes {n: U8} returns f: (Fn {U8} (Fn {U8} U8)) do
  return lambda takes {m: U8} returns g: (Fn {U8} U8) do
    return lambda takes {k: U8} returns r: U8 do
      return (U8.sub (U8.sub n m) k)
    endlambda
  endlambda
endfn
fn sample returns r: U8 do
  let f be (nest 20u8) endlet
  let g be (f 3u8) endlet
  return (U8.add (g 1u8) (g 2u8))
endfn",
        Value::U8(31),
    );
}
