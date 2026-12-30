//! Private representation: `docs/spec/02-type-system.md`, "Representation
//! visibility"; `docs/spec/03-effects.md`, "Brands"; `docs/spec/01-source-language.md`,
//! "Patterns"; `docs/spec/06-runtime.md`, "Evaluation".
//!
//! `representation @private` hides a type's constructor, its unwrapping and
//! destructuring patterns, and its field reads from every other module. The
//! checker decides that access before lowering. A value the owner built
//! keeps its defining identity when another module passes it back. Expected
//! values are written from those rules, never taken from a run.

use std::path::Path;
use std::sync::Arc;

use vibra_exec::{Inst, Program, verified};
use vibra_ir::{CheckedProgram, Type, Value, value_document};
use vibra_lower::{form, lower};
use vibra_nexus::{Context, Outcome, UNBOUNDED, run};
use vibra_nexus_eval::Evaluator;
use vibra_workspace::{
    Discovery, Expectations, RealTree, WorkspaceCapture, check_snapshot,
    edit::staged::StagedTree,
    eval::{EVAL_LIMITS, EvalOutcome, EvalRequest, eval},
};

use crate::source::agrees;
use crate::support::{LIMIT, Refusing, checked};

const PROJECT: &str = r#"{format = @project.v2 package = {name = "core" version = "0.1.0"}
targets = [{name = @app kind = @lib root = "src/app"}] dependencies = [=]}"#;

const MODEL: &str = "\
type Token of U8
  visibility @public
  representation @private
endtype

fn make
  takes {raw: U8}
  returns token: Token
  visibility @public
  do
    return Token(raw)
endfn

fn echo
  takes {token: Token}
  returns same: Token
  visibility @public
  do
    return token
endfn

fn read
  takes {token: Token}
  returns raw: U8
  visibility @public
  do
    let Token(raw) be token endlet
    return raw
endfn
";

/// Lowers `source` after the interpreter and the stepper agree on `expected`.
#[track_caller]
fn holds(source: &str, expected: Value) -> Program {
    agrees(source, expected)
}

fn captured_pair(model: &str, main: &str) -> WorkspaceCapture {
    let root = &Path::new(env!("CARGO_MANIFEST_DIR"))
        .canonicalize()
        .unwrap();
    let real = RealTree::new();
    let mut staged = StagedTree::new(&real);
    staged.write(root.join("project.vibon"), PROJECT.as_bytes().to_vec());
    staged.write(root.join("src/app/model.vib"), model.as_bytes().to_vec());
    staged.write(root.join("src/app/core.vib"), main.as_bytes().to_vec());
    WorkspaceCapture::capture_in(&staged, root, Discovery::Exact)
}

/// The checked program of a two-module library whose entry is `sample` of
/// `app.core`.
fn checked_pair(model: &str, main: &str) -> (WorkspaceCapture, CheckedProgram) {
    let capture = captured_pair(model, main);
    let snapshot = capture
        .snapshot()
        .unwrap_or_else(|| panic!("{:?}", capture.diagnostics()));
    let check = check_snapshot(snapshot, None, &Expectations::default());
    assert!(
        !check.has_errors(),
        "{model}\n{main}\n{:?}",
        check.diagnostics()
    );
    let result = check.check().unwrap();
    let set = result.module_set().unwrap();
    let entry = result
        .functions()
        .iter()
        .find(|(name, _)| name == "app.core.sample")
        .unwrap()
        .1;
    let program = CheckedProgram::for_entry(Arc::clone(set), entry).unwrap();
    (capture, program)
}

/// What the checker reports for a two-module library it refuses.
fn refused_pair(model: &str, main: &str) -> String {
    let capture = captured_pair(model, main);
    let snapshot = capture
        .snapshot()
        .unwrap_or_else(|| panic!("{:?}", capture.diagnostics()));
    let check = check_snapshot(snapshot, None, &Expectations::default());
    assert!(check.has_errors(), "{model}\n{main}");
    format!("{:?}", check.diagnostics())
}

/// Interpreter and stepper agree on a two-module program.
#[track_caller]
fn agrees_pair(model: &str, main: &str, expected: Value) -> Program {
    let (capture, checked) = checked_pair(model, main);
    let program = lower(&checked).unwrap_or_else(|error| panic!("{main}\n{error}"));
    let code = Evaluator::from_verified(verified(&program).unwrap()).unwrap();
    let set = checked.module_set();
    let Type::Fn(sig) = set.functions()[checked.entry()].signature.type_info() else {
        panic!()
    };
    let outcome = eval(
        &capture,
        &EvalRequest {
            subject: "@app.core.sample",
            arguments: &[],
            expectations: &Expectations::default(),
        },
        EVAL_LIMITS,
    )
    .outcome;
    let EvalOutcome::Value { value, .. } = outcome else {
        panic!("{main}\n{outcome:?}")
    };
    assert_eq!(
        value,
        value_document(&expected, &sig.result, set.types()).unwrap(),
        "{main}"
    );
    for quota in [1, UNBOUNDED] {
        let mut host = Refusing;
        let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
        code.start(&mut ctx).unwrap();
        loop {
            match run(&mut ctx, &code, quota) {
                Outcome::Completed => break,
                Outcome::Yielded => {}
                other => panic!("{main}\n{other:?}"),
            }
        }
        assert_eq!(
            ctx.result(),
            vibra_nexus::Cell::i32(u32::from(match expected {
                Value::U8(n) => n,
                _ => panic!("two-module roots return U8"),
            }))
        );
        let result = ctx.result();
        ctx.store().drop_cell(result).unwrap();
        assert_eq!(ctx.live_size(), 0, "{main}");
    }
    program
}

/// The owner of a private wrapper constructs it, unwraps it, and matches it.
#[test]
fn the_owner_builds_unwraps_and_matches_a_private_wrapper() {
    let built = "
        type Token of U8
          visibility @public
          representation @private
        endtype
        fn sample returns r: Token do
          return Token(7u8)
        endfn";
    holds(built, Value::Wrapper(Box::new(Value::U8(7))));

    let unwrapped = "
        type Token of U8
          visibility @public
          representation @private
        endtype
        fn sample returns r: U8 do
          let Token(raw) be Token(7u8) endlet
          return raw
        endfn";
    holds(unwrapped, Value::U8(7));

    let matched = "
        type Token of U8
          visibility @public
          representation @private
        endtype
        fn sample returns r: U8 do
          return match Token(7u8)
            case Token(raw) raw
          endmatch
        endfn";
    holds(matched, Value::U8(7));
}

/// The owner of a private record reads its field. A public representation
/// and an omitted section both expose the constructor in the declaring
/// module.
#[test]
fn a_private_field_is_read_in_the_owner_and_public_or_omitted_stays_open() {
    let field = "
        type Point of {x: U8 y: U8}
          visibility @public
          representation @private
        endtype
        fn sample returns r: U8 do
          return Point(x = 3u8 y = 9u8).x
        endfn";
    holds(field, Value::U8(3));

    let public = "
        type Token of U8
          visibility @public
          representation @public
        endtype
        fn sample returns r: U8 do
          let Token(raw) be Token(4u8) endlet
          return raw
        endfn";
    holds(public, Value::U8(4));

    let omitted = "
        type Token of U8 visibility @public endtype
        fn sample returns r: U8 do
          let Token(raw) be Token(5u8) endlet
          return raw
        endfn";
    holds(omitted, Value::U8(5));
}

/// A private variant is constructed and matched only in its owner.
#[test]
fn the_owner_builds_and_matches_a_private_variant() {
    let source = "
        type Flag
          visibility @public
          representation @private
          case on
          case off
        endtype
        fn sample returns r: U8 do
          return match Flag.on()
            case Flag.on() 1u8
            case Flag.off() 0u8
          endmatch
        endfn";
    holds(source, Value::U8(1));
}

/// The importer receives a value from the factory, passes it back unchanged,
/// and reads it through the owner's reader. Construction, unwrap, match and
/// field access stay in the owner.
#[test]
fn a_factory_value_crosses_the_import_and_returns_unchanged() {
    let main = "\
use @app.model enduse

fn sample returns r: U8 do
  return model.read(model.echo(model.make(7u8)))
endfn
";
    let program = agrees_pair(MODEL, main, Value::U8(7));
    let builds = program
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.insts)
        .filter(|inst| matches!(inst, Inst::Build { .. }))
        .count();
    assert!(builds >= 1, "{program}");
    assert!(form::SLICE.contains(&form::CONSTRUCTION_WRAPPER));
    assert!(form::SLICE.contains(&form::CONSTRUCTION_CASE));
    assert!(form::SLICE.contains(&form::CONSTRUCTION_RECORD));
    assert!(form::SLICE.contains(&form::CONSTRUCTION_TUPLE));
    assert!(form::SLICE.contains(&form::FIELD));
}

/// An importer that constructs, unwraps, matches, or reads a private
/// representation is refused by the checker, so lowering never sees it. A
/// following valid declaration is still checked.
#[test]
fn imported_private_uses_are_refused_before_lowering() {
    let constructed = refused_pair(
        MODEL,
        "\
use @app.model enduse

fn sample returns r: U8 do
  return model.read(model.Token(7u8))
endfn

fn later returns r: U8 do return 1u8 endfn
",
    );
    assert!(
        constructed.contains("NameInaccessibleRepresentation")
            || constructed.contains("inaccessibleRepresentation"),
        "{constructed}"
    );

    let unwrapped = refused_pair(
        MODEL,
        "\
use @app.model enduse

fn sample returns r: U8 do
  let model.Token(raw) be model.make(7u8) endlet
  return raw
endfn
",
    );
    assert!(
        unwrapped.contains("NameInaccessibleRepresentation")
            || unwrapped.contains("inaccessibleRepresentation"),
        "{unwrapped}"
    );

    let matched = refused_pair(
        MODEL,
        "\
use @app.model enduse

fn sample returns r: U8 do
  return match model.make(7u8)
    case model.Token(raw) raw
  endmatch
endfn
",
    );
    assert!(
        matched.contains("NameInaccessibleRepresentation")
            || matched.contains("inaccessibleRepresentation"),
        "{matched}"
    );

    let field = refused_pair(
        "\
type Point of {x: U8 y: U8}
  visibility @public
  representation @private
endtype

fn origin
  returns point: Point
  visibility @public
  do
    return Point(x = 0u8 y = 0u8)
endfn
",
        "\
use @app.model enduse

fn sample returns r: U8 do
  return model.origin().x
endfn
",
    );
    assert!(
        field.contains("NameInaccessibleRepresentation")
            || field.contains("inaccessibleRepresentation"),
        "{field}"
    );

    let variant = refused_pair(
        "\
type Flag
  visibility @public
  representation @private
  case on
  case off
endtype

fn yes
  returns flag: Flag
  visibility @public
  do
    return Flag.on()
endfn
",
        "\
use @app.model enduse

fn sample returns r: model.Flag do
  return model.Flag.on()
endfn
",
    );
    assert!(
        variant.contains("NameInaccessibleRepresentation")
            || variant.contains("inaccessibleRepresentation"),
        "{variant}"
    );
}

/// A public representation can be constructed from another module. An
/// omitted section follows the declaration's visibility.
#[test]
fn a_public_or_omitted_representation_is_constructed_across_modules() {
    let public_model = "\
type Token of U8
  visibility @public
  representation @public
endtype

fn read
  takes {token: Token}
  returns raw: U8
  visibility @public
  do
    let Token(raw) be token endlet
    return raw
endfn
";
    let public_main = "\
use @app.model enduse

fn sample returns r: U8 do
  return model.read(model.Token(4u8))
endfn
";
    agrees_pair(public_model, public_main, Value::U8(4));

    let omitted_model = "\
type Token of U8 visibility @public endtype

fn read
  takes {token: Token}
  returns raw: U8
  visibility @public
  do
    let Token(raw) be token endlet
    return raw
endfn
";
    let omitted_main = "\
use @app.model enduse

fn sample returns r: U8 do
  return model.read(model.Token(5u8))
endfn
";
    agrees_pair(omitted_model, omitted_main, Value::U8(5));
}

/// Two wrappers of the same shape from different modules stay distinct. The
/// importer cannot pass one where the other is required.
#[test]
fn a_same_shaped_type_from_another_module_is_not_the_imported_type() {
    let diagnostics = refused_pair(
        MODEL,
        "\
use @app.model enduse

type Other of U8
  visibility @public
  representation @private
endtype

fn sample returns r: U8 do
  return model.read(Other(7u8))
endfn
",
    );
    assert!(
        diagnostics.contains("Token") && diagnostics.contains("Other"),
        "{diagnostics}"
    );
}

/// A brand over a grant is constructed only in the declaring module. The
/// checker refuses a forged construction, so no execution program is built.
#[test]
fn a_forged_brand_is_refused_and_never_lowered() {
    let owner = "
        use @std.fs.DirWriteText enduse
        type LogDir of DirWriteText
          visibility @public
          representation @private
        endtype
        fn sample returns r: U8 do
          return 1u8
        endfn";
    let _ = checked(owner);

    let forged = refused_pair(
        "\
use @std.fs.DirWriteText enduse

type LogDir of DirWriteText
  visibility @public
  representation @private
endtype

fn wrap
  takes {writer: DirWriteText}
  returns dir: LogDir
  visibility @public
  do
    return LogDir(writer)
endfn
",
        "\
use @app.model enduse
use @std.fs.DirWriteText enduse

fn sample takes {writer: DirWriteText} returns r: model.LogDir do
  return model.LogDir(writer)
endfn
",
    );
    assert!(
        forged.contains("NameInaccessibleRepresentation")
            || forged.contains("inaccessibleRepresentation"),
        "{forged}"
    );
}

/// Lowering of a checked private wrapper uses the same construction as a
/// public one. Visibility is not an execution instruction.
#[test]
fn lowering_emits_no_visibility_instruction() {
    let source = "
        type Token of U8
          visibility @public
          representation @private
        endtype
        fn sample returns r: Token do
          return Token(7u8)
        endfn";
    let program = holds(source, Value::Wrapper(Box::new(Value::U8(7))));
    let text = format!("{program}");
    assert!(!text.to_lowercase().contains("visib"), "{text}");
    let _ = checked(source);
}

#[test]
fn ingress_private_factory_checks_the_instantiated_representation() {
    let model = "
        type Token(T) of {T Bool}
          visibility @public
          representation @private
          where fn takes {raw: {T Bool}} returns ok: Bool do
            let {_ flag} be raw endlet return flag
          endfn else 9u8
        endtype
        fn make takes {flag: Bool} returns r: Result(Token(U8) U8)
          visibility @public
          do return Token(4u8 flag) endfn
        fn read takes {token: Token(U8)} returns r: U8
          visibility @public
          do let Token(n _) be token endlet return n endfn";
    for (flag, expected) in [("true", 4), ("false", 9)] {
        let main = format!(
            "use @app.model enduse
             fn sample returns r: U8 do
               match model.make(Bool.{flag}())
                 case Result.ok(value = t) return model.read(t)
                 case Result.err(error = e) return e
               endmatch
             endfn"
        );
        agrees_pair(model, &main, Value::U8(expected));
    }
}
