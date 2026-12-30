//! Guide 53, conversion and proof. `docs/spec/02-type-system.md`, "Guards
//! and callable types" and "Bare guards"; `docs/spec/06-runtime.md`,
//! "Callable contract execution" and "Tail calls": a callable converted to a
//! callable type keeps its own checks and no adapter adds one, a proved guard
//! leaves no predicate and still evaluates each operand once, and only an
//! exit check that remains keeps a call in `return` from replacing the
//! activation.

use vibra_exec::{Callee, Inst, Program, Terminator};
use vibra_ir::{Body, Value};
use vibra_lower::lower;

use super::guards::{
    CALLABLE, WATCHED, between, call_origins, consequences_at, guarded, list, watched,
};
use super::source::agrees;
use crate::support::{checked, refused_by_checker};

/// A named callable with both guards, a plain one of the same callable type,
/// and a function that returns the guarded one as a value.
const CONVERTED: &str = "
    fn guarded takes {n: U8} returns r: (List U8)
      requires (allowed n) else (denied)
      ensures (never r) else (replace)
      do return (body n) endfn
    fn plain takes {n: U8} returns r: (List U8) do return (other n) endfn
    fn pick returns f: (Fn {U8} (List U8)) do return guarded endfn";

/// Every function of `program` named `app.core.<name>`.
fn named<'a>(program: &'a Program, name: &str) -> &'a vibra_exec::Function {
    program
        .functions
        .iter()
        .find(|f| f.name == format!("app.core.{name}"))
        .unwrap_or_else(|| panic!("{name}: {program}"))
}

/// Guide 53 items 1 and 3: the same guarded callable called directly, passed
/// as a parameter, bound by a `let` at its callable type and returned from a
/// function gives the same consequence on a failed entry check and the same
/// replaced candidate on a failed exit check. The checks run once, inside the
/// callable itself: no adapter checks again, and the consequences keep the
/// origins written in its declaration.
#[test]
fn a_converted_callable_keeps_its_checks() {
    for (label, body) in [
        ("direct", "return guarded(ARG)"),
        ("parameter", "return apply(guarded ARG)"),
        (
            "binding",
            "let f: (Fn {U8} (List U8)) be guarded endlet return f(ARG)",
        ),
        ("returned", "let f be pick() endlet return f(ARG)"),
    ] {
        for (arg, result, expected) in [
            (0, [7], &["allowed", "denied"][..]),
            (1, [9], &["allowed", "body", "never", "replace"][..]),
        ] {
            let source = format!(
                "{CALLABLE}\n{CONVERTED}
                fn sample returns r: (List U8) do {} endfn",
                body.replace("ARG", &format!("{arg}u8"))
            );
            let program = agrees(&source, list(&result));
            watched(&program, &WATCHED, expected);
            for predicate in ["app.core.allowed", "app.core.never"] {
                let callers = call_origins(&program, predicate)
                    .into_iter()
                    .map(|(caller, _)| caller)
                    .collect::<Vec<_>>();
                assert_eq!(callers, ["app.core.guarded"], "{label}: {program}");
            }
            let declaration = between(&source, "fn guarded", "endfn");
            consequences_at(&program, &source, declaration);
        }
    }
}

/// Guide 53 item 1: the conversion keeps the callable type. `guarded` and
/// `plain` have one checked type, and each is accepted where the other is.
#[test]
fn a_guard_with_else_leaves_the_callable_type_unchanged() {
    let source = format!(
        "{CALLABLE}\n{CONVERTED}
        fn sample returns r: (List U8) do
          let f: (Fn {{U8}} (List U8)) be plain endlet
          let g: (Fn {{U8}} (List U8)) be guarded endlet
          let _ be (apply g 1u8) endlet
          return (apply f 1u8)
        endfn"
    );
    let (_, program) = checked(&source);
    let set = program.module_set();
    let types = ["guarded", "plain"].map(|name| {
        set.functions()
            .iter()
            .find(|f| f.name == format!("app.core.{name}"))
            .unwrap()
            .signature
            .type_info()
            .clone()
    });
    assert_eq!(types[0], types[1]);
    agrees(&source, list(&[1, 3]));
}

/// Guide 53 item 3 and `docs/spec/06-runtime.md`, "Tail calls": a converted
/// callable runs its exit check in its own activation, so the call through
/// the function value in `apply` replaces `apply`, while the call in
/// `guarded`'s `return`, which an `ensures … else` follows, does not.
#[test]
fn an_indirect_call_of_a_converted_callable_still_replaces_the_caller() {
    let source = format!(
        "{CALLABLE}\n{CONVERTED}
        fn sample returns r: (List U8) do return (apply guarded 1u8) endfn"
    );
    let program = lower(&checked(&source).1).unwrap();
    let apply = named(&program, "apply");
    assert!(
        apply.blocks.iter().any(|b| matches!(
            b.term,
            Terminator::TailCall {
                callee: Callee::Indirect(_, _),
                ..
            }
        )),
        "{program}"
    );
    assert!(
        guarded(&program)
            .blocks
            .iter()
            .all(|b| !matches!(b.term, Terminator::TailCall { .. })),
        "{program}"
    );
}

/// The checked functions the program reaches, by name.
fn reachable(source: &str) -> Vec<String> {
    let (_, program) = checked(source);
    let set = program.module_set();
    let mut names = program
        .reachable()
        .iter()
        .filter_map(|body| match body {
            Body::Function(id) => Some(set.functions()[*id].name.clone()),
            _ => None,
        })
        .collect::<Vec<_>>();
    names.sort();
    names
}

/// The lowered program of `source`, without origins, which the written
/// clauses move.
fn stripped(source: &str) -> Program {
    let mut program = agrees_any(source);
    program.origins.clear();
    program
}

fn agrees_any(source: &str) -> Program {
    lower(&checked(source).1).unwrap_or_else(|error| panic!("{source}\n{error}"))
}

/// Operands with work of their own: `double` is entered once per call.
const OPERANDS: &str = "
    fn allowed takes {n: U8} returns b: Bool do return (Equatable.equal n 1u8) endfn
    fn double takes {x: U8} returns r: U8 do return (U8.add x x) endfn
    fn body takes {n: U8} returns r: U8 do return n endfn";

/// Guide 53 item 2: a guard with `else` whose predicate the checker proves
/// true by rule 1 is removed with its consequence. The program is the one
/// without the clause, the predicate's function is not even reached, and the
/// argument is still evaluated once. The proof holds for an entry and an
/// exit guard, and for a bare `ensures`.
#[test]
fn a_proved_guard_leaves_no_predicate_and_evaluates_operands_once() {
    for clause in [
        "requires allowed(1u8) else 7u8",
        "ensures allowed(1u8) else 9u8",
        "ensures allowed(1u8)",
        "requires true else 7u8",
    ] {
        let source = format!(
            "{OPERANDS}
            fn guarded takes {{n: U8}} returns r: U8 {clause} do return (body n) endfn
            fn sample returns r: U8 do return (guarded (double 3u8)) endfn"
        );
        let plain = source.replace(clause, "");
        assert_eq!(stripped(&source), stripped(&plain), "{clause}");
        assert!(
            !reachable(&source)
                .iter()
                .any(|name| name == "app.core.allowed"),
            "{clause}"
        );
        let program = agrees(&source, Value::U8(6));
        // No instruction of the guarded function asks for a predicate, and no
        // call is made but the body.
        let f = guarded(&program);
        assert!(
            f.blocks
                .iter()
                .flat_map(|b| &b.insts)
                .all(|inst| !matches!(inst, Inst::Intrinsic { .. })),
            "{clause}: {program}"
        );
        watched(
            &program,
            &["allowed", "double", "body"],
            &["double", "body"],
        );
    }
}

/// Guide 53 item 2: proving an entry check false selects the written
/// consequence and does not delete it. The body never runs, and the operand
/// is still evaluated once.
#[test]
fn a_guard_proved_false_selects_its_consequence() {
    let source = format!(
        "{OPERANDS}
        fn guarded takes {{n: U8}} returns r: U8 requires (allowed 0u8) else 7u8 do return (body n) endfn
        fn sample returns r: U8 do return (guarded (double 3u8)) endfn"
    );
    let program = agrees(&source, Value::U8(7));
    watched(&program, &["allowed", "double", "body"], &["double"]);
}

/// Guide 53 item 3 and C2: only an exit check that remains keeps the call in
/// `return` from replacing the activation. A proved `ensures`, bare or with
/// `else`, is no work; an `ensures … else` the checker cannot prove is.
#[test]
fn only_a_remaining_exit_check_keeps_a_return_call_from_replacing() {
    for (clause, replaces) in [
        ("", true),
        ("ensures allowed(1u8)", true),
        ("ensures allowed(1u8) else 9u8", true),
        ("requires allowed(n) else 7u8", true),
        ("ensures allowed(r) else 9u8", false),
    ] {
        let source = format!(
            "{OPERANDS}
            fn guarded takes {{n: U8}} returns r: U8 {clause} do return (body n) endfn
            fn sample returns r: U8 do return (guarded 1u8) endfn"
        );
        let program = agrees_any(&source);
        let tail = guarded(&program).blocks.iter().any(|b| {
            matches!(
                b.term,
                Terminator::TailCall {
                    callee: Callee::Direct(_),
                    ..
                }
            )
        });
        assert_eq!(tail, replaces, "{clause}: {program}");
        agrees(&source, Value::U8(1));
    }
}

/// Guide 53 item 3: an unproved bare guard stays a checker error. It is
/// never moved to run time, neither at a direct call nor by a conversion
/// to a callable type, of a named or an anonymous callable.
#[test]
fn an_unproved_bare_guard_is_a_checker_error() {
    let pos = "fn allowed takes {n: U8} returns b: Bool do return (Equatable.equal n 1u8) endfn
        fn apply takes {f: (Fn {U8} U8) n: U8} returns r: U8 do return (f n) endfn
        fn pos takes {n: U8} returns r: U8 requires (allowed n) do return n endfn";
    for (body, code) in [
        (
            "fn sample takes {k: U8} returns r: U8 do return (pos k) endfn",
            "code: ContractUnproved,",
        ),
        (
            "fn sample returns r: U8 do return (apply pos 1u8) endfn",
            "code: ContractObligationLost,",
        ),
        (
            "fn sample returns r: U8 do
               let c be lambda takes {x: U8} returns s: U8 requires (allowed x) do return x endlambda endlet
               return (apply c 1u8)
             endfn",
            "code: ContractObligationLost,",
        ),
    ] {
        let reported = refused_by_checker(&format!("{pos}\n{body}"));
        assert!(reported.contains(code), "{body}\n{reported}");
    }
    // The same calls with the guard given an `else` check and run.
    let source = format!(
        "{}\nfn sample returns r: U8 do return apply(pos 0u8) endfn",
        pos.replace("requires allowed(n)", "requires allowed(n) else 5u8")
    );
    agrees(&source, Value::U8(5));
}
