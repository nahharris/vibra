//! Guard edges and the calls actually entered at each scheduler quota.

use std::cell::RefCell;
use vibra_diagnostics::ByteSpan;
use vibra_exec::{Callee, Function, Program, Terminator};
use vibra_ir::{Body, FunctionBody, Value};
use vibra_lower::lower;
use vibra_nexus::{Code, Context, Outcome, Step, UNBOUNDED, run};
use vibra_nexus_eval::Evaluator;

use super::source::agrees;
use crate::support::{LIMIT, Refusing, checked, lowered, stepped};

struct Entries<'a> {
    code: Evaluator<'a>,
    calls: RefCell<Vec<u32>>,
}

impl Code for Entries<'_> {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        if ctx.resume().unwrap() == 0 {
            self.calls.borrow_mut().push(ctx.function().unwrap());
        }
        self.code.step(ctx)
    }
}

fn calls(program: &Program, expected: &[&str]) {
    for quota in [1, UNBOUNDED] {
        let code = Entries {
            code: Evaluator::new(program).unwrap(),
            calls: RefCell::default(),
        };
        let mut host = Refusing;
        let mut ctx = Context::new(LIMIT, code.code.globals(), &mut host);
        code.code.start(&mut ctx).unwrap();
        loop {
            match run(&mut ctx, &code, quota) {
                Outcome::Completed => break,
                Outcome::Yielded => {}
                other => panic!("{other:?}"),
            }
        }
        let names = code
            .calls
            .into_inner()
            .into_iter()
            .filter_map(|index| {
                program.functions[index as usize]
                    .name
                    .strip_prefix("app.core.")
            })
            .collect::<Vec<_>>();
        assert_eq!(names, expected, "{program}");
    }
}

pub(super) fn guarded(program: &Program) -> &Function {
    for function in &program.functions {
        for block in &function.blocks {
            assert!(!matches!(block.term, Terminator::Trap { .. }), "{program}");
        }
    }
    program
        .functions
        .iter()
        .find(|f| f.name == "app.core.guarded")
        .unwrap()
}

const ENTRY: &str = "
    fn allowed {n: U8} b: Bool do return (Equatable.equal n 1u8) endfn
    fn denied {} r: U8 do return 7u8 endfn
    fn body {} r: U8 do return 2u8 endfn
    fn guarded {n: U8} r: U8
      requires (allowed n) else (denied) endrequires
      do return (body) endfn";

#[test]
fn propagation_checks_the_failure_candidate_once_before_replacing_it() {
    let source = "
        fn absent {} r: (Option U8) do return (Option.none) endfn
        fn later {} r: U8 do return 1u8 endfn
        fn accept {candidate: (Option (List U8))} b: Bool do
          return false
        endfn
        fn replace {} r: (Option (List U8)) do
          return (Option.some value = [9u8])
        endfn
        fn sample {} r: (Option (List U8))
          ensures (accept r) else (replace) endensures
          do return (Option.some value = [3u8 try (absent) (later)]) endfn";
    let program = agrees(
        source,
        Value::Variant {
            case: "some".into(),
            fields: vec![("value".into(), Value::List(vec![Value::U8(9)]))],
        },
    );
    calls(&program, &["sample", "absent", "accept", "replace"]);
}

#[test]
fn atk_native_guard_no_trap() {
    for (arg, result, last) in [(0, 7, "denied"), (1, 2, "body")] {
        let source = format!(
            "{ENTRY}
            fn sample {{}} r: U8 do return (guarded {arg}u8) endfn"
        );
        let program = lower(&checked(&source).1).unwrap();
        let f = guarded(&program);
        let Terminator::Call { resume, .. } = f.blocks[0].term else {
            panic!("{program}")
        };
        let Terminator::Branch {
            then_block,
            else_block,
            ..
        } = f.blocks[resume.index()].term
        else {
            panic!("{program}")
        };
        assert_ne!(then_block, else_block);
        let Terminator::Call {
            callee: Callee::Direct(id),
            resume,
            ..
        } = f.blocks[else_block.index()].term
        else {
            panic!("{program}")
        };
        assert_eq!(program.functions[id.index()].name, "app.core.denied");
        assert!(matches!(
            f.blocks[resume.index()].term,
            Terminator::Return { .. }
        ));
        assert!(matches!(
            f.blocks[then_block.index()].term,
            Terminator::TailCall { .. }
        ));
        let program = agrees(&source, Value::U8(result));
        calls(&program, &["sample", "guarded", "allowed", last]);
    }
}

#[test]
fn atk_native_bare_guard_no_code() {
    let clause = "requires (Equatable.equal n 1u8)";
    let source = format!(
        "fn guarded {{n: U8}} r: U8 {clause} do return n endfn
        fn sample {{}} r: U8 do return (guarded 1u8) endfn"
    );
    let mut guarded = agrees(&source, Value::U8(1));
    let mut plain = agrees(&source.replace(clause, ""), Value::U8(1));
    assert_eq!(guarded.functions.len(), 2);
    guarded.origins.clear();
    plain.origins.clear();
    assert_eq!(guarded, plain);
}

#[test]
fn bare_guard_at_plan_construction() {
    let clause = "requires (Equatable.equal n 1u8)";
    let source = format!(
        "proc work {{n: U8}} r: U8 {clause} do return n endproc
        fn sample {{}} r: U8 do let plan = (work 1u8) return 2u8 endfn"
    );
    let (_, guarded) = checked(&source);
    let (_, plain) = checked(&source.replace(clause, ""));
    assert_eq!(guarded.reachable(), plain.reachable());
    assert_eq!(guarded.reachable().len(), 2);
    for body in guarded.reachable() {
        let Body::Function(id) = body else { panic!() };
        let mut left = guarded.module_set().functions()[id].clone();
        let right = &plain.module_set().functions()[id];
        assert!(left.entry_guard.is_empty());
        let (FunctionBody::Expr(a), FunctionBody::Expr(b)) = (&left.body, &right.body)
        else {
            panic!()
        };
        assert!(a.same_form(b));
        left.origin = right.origin.clone();
        left.body = right.body.clone();
        assert_eq!(&left, right);
    }
}

/// The whole lowered programs are equal, the caller included, whether the plan
/// is awaited or not, and they end alike.
#[test]
fn bare_guard_of_a_procedure_adds_no_code() {
    let clause = "requires (Equatable.equal n 1u8)";
    let built = format!(
        "proc work {{n: U8}} r: U8 {clause} do return n endproc
        fn sample {{}} r: U8 do let plan = (work 1u8) return 2u8 endfn"
    );
    let mut guarded = agrees(&built, Value::U8(2));
    let mut plain = agrees(&built.replace(clause, ""), Value::U8(2));
    assert_eq!(guarded.functions.len(), 2);
    guarded.origins.clear();
    plain.origins.clear();
    assert_eq!(guarded, plain);

    let awaited = format!(
        "proc work {{n: U8}} r: U8 {clause} do return n endproc
        proc sample {{}} r: U8
          do let plan = (work 1u8) let _ = await plan
          return await plan endproc"
    );
    let mut guarded = lowered(&checked(&awaited).1);
    let mut plain = lowered(&checked(&awaited.replace(clause, "")).1);
    for quota in [1, UNBOUNDED] {
        let (left, right) = (stepped(&guarded, quota), stepped(&plain, quota));
        assert_eq!((left.bytes, left.visits), (vec![1], right.visits));
        assert_eq!(right.bytes, [1]);
    }
    // An await names its origin, which the clause moves in the source but not
    // in the table.
    guarded.origins.clear();
    plain.origins.clear();
    assert_eq!(guarded, plain);

    // The same clause with a consequence is code, so the comparison can fail.
    let kept = awaited.replace(clause, &format!("{clause} else 7u8 endrequires"));
    let mut kept = lowered(&checked(&kept).1);
    kept.origins.clear();
    assert_ne!(kept, plain);
}

const EXIT: &str = "
    fn accepted {n: U8} b: Bool do return (Equatable.equal n 1u8) endfn
    fn replace {n: U8} r: U8 do return 9u8 endfn
    fn body {n: U8} r: U8 do return n endfn";

fn exit_edges(program: &Program, returns: usize) {
    let f = guarded(program);
    let mut jumps = Vec::new();
    for block in &f.blocks {
        match block.term {
            Terminator::TailCall { .. } => panic!("tail call bypasses exit: {program}"),
            Terminator::Jump(target) => jumps.push(target),
            _ => {}
        }
    }
    assert_eq!(jumps.len(), returns, "{program}");
    assert!(jumps.iter().all(|target| target == &jumps[0]));
    let Terminator::Call {
        callee: Callee::Direct(id),
        resume,
        ..
    } = f.blocks[jumps[0].index()].term
    else {
        panic!("{program}")
    };
    assert_eq!(program.functions[id.index()].name, "app.core.accepted");
    let Terminator::Branch {
        then_block,
        else_block,
        ..
    } = f.blocks[resume.index()].term
    else {
        panic!("{program}")
    };
    assert!(matches!(
        f.blocks[then_block.index()].term,
        Terminator::Return { .. }
    ));
    let Terminator::Call {
        callee: Callee::Direct(id),
        resume,
        ..
    } = f.blocks[else_block.index()].term
    else {
        panic!("{program}")
    };
    assert_eq!(program.functions[id.index()].name, "app.core.replace");
    assert!(matches!(
        f.blocks[resume.index()].term,
        Terminator::Return { .. }
    ));
}

#[test]
fn atk_native_exit_guard_once() {
    for (n, result) in [(1, 1), (2, 9)] {
        let source = format!(
            "{EXIT}
            fn guarded {{n: U8}} r: U8
              ensures (accepted r) else (replace r) endensures
              do return (body n) endfn
            fn sample {{}} r: U8 do return (guarded {n}u8) endfn"
        );
        let program = lower(&checked(&source).1).unwrap();
        exit_edges(&program, 1);
        let program = agrees(&source, Value::U8(result));
        let mut expected = vec!["sample", "guarded", "body", "accepted"];
        if n != 1 {
            expected.push("replace");
        }
        calls(&program, &expected);
    }
}

#[test]
fn both_body_returns_use_one_exit() {
    for (arg, result) in [("(Option.none)", 9), ("(Option.some value = 1u8)", 1)] {
        let source = format!(
            "{EXIT}
            fn guarded {{x: (Option U8)}} r: U8
              ensures (accepted r) else (replace r) endensures
              do
                let (Option.some value = n) = x otherwise return 2u8 endlet
                return (body n)
            endfn
            fn sample {{}} r: U8 do return (guarded {arg}) endfn"
        );
        exit_edges(&lower(&checked(&source).1).unwrap(), 2);
        let program = agrees(&source, Value::U8(result));
        if result == 9 {
            calls(&program, &["sample", "guarded", "accepted", "replace"]);
        } else {
            calls(&program, &["sample", "guarded", "body", "accepted"]);
        }
    }
}

#[test]
fn entry_failure_skips_body_and_exit() {
    for (arg, result) in [("false", 7), ("true", 9)] {
        let source = format!(
            "{EXIT}
            fn guarded {{allowed: Bool}} r: U8
              requires allowed else 7u8 endrequires
              ensures (accepted r) else (replace r) endensures
              do return (body 2u8) endfn
            fn sample {{}} r: U8 do return (guarded {arg}) endfn"
        );
        let program = lower(&checked(&source).1).unwrap();
        exit_edges(&program, 1);
        let f = guarded(&program);
        let Terminator::Branch { else_block, .. } = f.blocks[0].term else {
            panic!("{program}")
        };
        assert!(matches!(
            f.blocks[else_block.index()].term,
            Terminator::Return { .. }
        ));
        let program = agrees(&source, Value::U8(result));
        if result == 7 {
            calls(&program, &["sample", "guarded"]);
        } else {
            calls(
                &program,
                &["sample", "guarded", "body", "accepted", "replace"],
            );
        }
    }
}

#[test]
fn invariant_checks_the_raw_path() {
    let imports = "use @std.fs.RelativePath
                   use @std.policy.ScopeError";
    for (name, valid) in [("a.txt", true), ("..", false)] {
        let source = format!(
            r#"{imports}
            fn make {{names: (List Str)}} r: (Result RelativePath ScopeError)
              do return (RelativePath names) endfn
            fn sample {{}} r: (Result RelativePath ScopeError)
              do return (make ["{name}"]) endfn"#
        );
        let expected = if valid {
            Value::Variant {
                case: "ok".into(),
                fields: vec![(
                    "value".into(),
                    Value::Wrapper(Box::new(Value::List(vec![Value::Str(
                        name.into(),
                    )]))),
                )],
            }
        } else {
            Value::Variant {
                case: "err".into(),
                fields: vec![(
                    "error".into(),
                    Value::Variant {
                        case: "invalidPath".into(),
                        fields: vec![],
                    },
                )],
            }
        };
        let program = agrees(&source, expected);
        let make = program
            .functions
            .iter()
            .find(|f| f.name == "app.core.make")
            .unwrap();
        let Terminator::Call {
            resume,
            callee: Callee::Direct(predicate),
            ..
        } = make.blocks[0].term
        else {
            panic!("{program}")
        };
        assert!(
            program.functions[predicate.index()]
                .blocks
                .iter()
                .flat_map(|b| &b.insts)
                .any(|inst| matches!(
                    inst,
                    vibra_exec::Inst::Intrinsic {
                        intrinsic: vibra_ir::external::CompilerIntrinsic::FsValidNames,
                        ..
                    }
                ))
        );
        let Terminator::Branch { then_block, .. } = make.blocks[resume.index()].term
        else {
            panic!("{program}")
        };
        let wrappers = make
            .blocks
            .iter()
            .enumerate()
            .flat_map(|(id, b)| {
                b.insts.iter().filter_map(move |inst| {
                    matches!(
                        inst,
                        vibra_exec::Inst::Build {
                            kind: vibra_exec::ObjectKind::Wrapper,
                            ..
                        }
                    )
                    .then_some(id)
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(wrappers, [then_block.index()]);
        assert!(
            make.blocks
                .iter()
                .all(|b| !matches!(b.term, Terminator::Trap { .. }))
        );
    }
    agrees(
        &format!(
            r#"{imports}
        fn sample {{}} r: U8 do
          let (Result.ok value = _) = (RelativePath ["a.txt"])
          return 1u8
        endfn"#
        ),
        Value::U8(1),
    );
}

#[test]
fn wrapper_with_constant_consequence() {
    agrees("type Good = U8 invariant lambda {n: U8} b: Bool do return (Bool.true) endlambda else 0u8 endinvariant endtype
          fn sample {} r: (Result Good U8) do return (Good 1u8) endfn",
        Value::Variant { case: "ok".into(), fields: vec![("value".into(), Value::Wrapper(Box::new(Value::U8(1))))] });
}

#[test]
fn nested_entry_guards_stop_at_first_failure() {
    for (first, second, value) in [
        ("false", "false", 3),
        ("true", "false", 4),
        ("true", "true", 5),
    ] {
        let source = format!("fn inner {{permit: Bool}} r: U8 requires permit else 4u8 endrequires do return 5u8 endfn
            fn guarded {{permit: Bool next: Bool}} r: U8 requires permit else 3u8 endrequires do return (inner next) endfn
            fn sample {{}} r: U8 do return (guarded {first} {second}) endfn");
        let program = agrees(&source, Value::U8(value));
        guarded(&program);
        for f in &program.functions {
            if matches!(f.name.as_str(), "app.core.guarded" | "app.core.inner") {
                let Terminator::Branch { else_block, .. } = f.blocks[0].term else {
                    panic!("{program}")
                };
                assert!(matches!(
                    f.blocks[else_block.index()].term,
                    Terminator::Return { .. }
                ));
            }
        }
        if value == 3 {
            calls(&program, &["sample", "guarded"]);
        } else {
            calls(&program, &["sample", "guarded", "inner"]);
        }
    }
}

#[test]
fn fallible_record_exposes_only_the_declared_error() {
    let program = agrees(
        "type Entry = {z: Str a: U8} invariant allowed else [4u8 3u8] endinvariant endtype
        fn allowed {raw: {a: U8 z: Str}} b: Bool do return (Bool.false) endfn
        fn sample {} r: (Result Entry (List U8)) do
          return (Entry a = 1u8 z = \"private\") endfn",
        Value::Variant {
            case: "err".into(),
            fields: vec![(
                "error".into(),
                Value::List(vec![Value::U8(4), Value::U8(3)]),
            )],
        },
    );
    calls(&program, &["sample", "allowed"]);
}

#[test]
fn nested_consequence_preserves_order() {
    agrees(
        "type Problem = (List U8)
        type Good = U8 invariant accepted else (Problem [4u8 3u8]) endinvariant endtype
        fn accepted {n: U8} b: Bool do return (Equatable.equal n 1u8) endfn
        fn sample {} r: (Result Good Problem) do return (Good 2u8) endfn",
        Value::Variant {
            case: "err".into(),
            fields: vec![(
                "error".into(),
                Value::Wrapper(Box::new(Value::List(vec![Value::U8(4), Value::U8(3)]))),
            )],
        },
    );
}

#[test]
fn bare_invariant_leaves_only_the_wrapper() {
    let source = "type Good = U8 invariant accepted endtype
        fn accepted {n: U8} b: Bool do return (Equatable.equal n 1u8) endfn
        fn sample {} r: Good do return (Good 1u8) endfn";
    let value = Value::Wrapper(Box::new(Value::U8(1)));
    let mut bare = agrees(source, value.clone());
    let mut plain = agrees(&source.replace("where accepted", ""), value);
    bare.origins.clear();
    plain.origins.clear();
    assert_eq!(bare, plain);
}

/// The full names of the functions entered at `quota`, in order.
fn entries(program: &Program, quota: u64) -> Vec<String> {
    let code = Entries {
        code: Evaluator::new(program).unwrap(),
        calls: RefCell::default(),
    };
    let mut host = Refusing;
    let mut ctx = Context::new(LIMIT, code.code.globals(), &mut host);
    code.code.start(&mut ctx).unwrap();
    loop {
        match run(&mut ctx, &code, quota) {
            Outcome::Completed => break,
            Outcome::Yielded => {}
            other => panic!("{other:?}"),
        }
    }
    code.calls
        .into_inner()
        .into_iter()
        .map(|index| program.functions[index as usize].name.clone())
        .collect()
}

/// The functions of `app.core` named in `watched` are entered in the order
/// `expected` gives, at each quota.
pub(super) fn watched(program: &Program, watched: &[&str], expected: &[&str]) {
    for quota in [1, UNBOUNDED] {
        let names = entries(program, quota);
        let names = names
            .iter()
            .filter_map(|name| name.strip_prefix("app.core."))
            .filter(|name| watched.contains(name))
            .collect::<Vec<_>>();
        assert_eq!(names, expected, "{program}");
    }
}

/// For each call of the function named `callee`, the name of the function
/// that makes it and the span of its origin. The origin table holds one
/// origin for each instruction and each terminator, in program order.
pub(super) fn call_origins(program: &Program, callee: &str) -> Vec<(String, ByteSpan)> {
    let mut position = 0;
    let mut origins = Vec::new();
    for function in &program.functions {
        for block in &function.blocks {
            position += block.insts.len();
            if let Terminator::Call {
                callee: Callee::Direct(id),
                ..
            }
            | Terminator::TailCall {
                callee: Callee::Direct(id),
                ..
            } = &block.term
                && program.functions[id.index()].name == callee
            {
                origins.push((function.name.clone(), program.origins[position].span()));
            }
            position += 1;
        }
    }
    origins
}

/// Each call of `app.core.denied` and `app.core.replace` is made outside
/// `sample`, at an origin whose text is the consequence written inside the
/// bytes `within` of `source`.
pub(super) fn consequences_at(program: &Program, source: &str, within: ByteSpan) {
    for (callee, text) in [("denied", "(denied)"), ("replace", "(replace)")] {
        let origins = call_origins(program, &format!("app.core.{callee}"));
        assert!(!origins.is_empty(), "{program}");
        for (caller, span) in origins {
            assert_ne!(caller, "app.core.sample", "{program}");
            assert_eq!(span.text(source), Some(text), "{program}");
            assert!(within.contains_span(span), "{span:?} {within:?}");
        }
    }
}

/// The bytes of `source` from `from` to the end of `to` after it.
pub(super) fn between(source: &str, from: &str, to: &str) -> ByteSpan {
    let start = source.find(from).unwrap();
    let end = start + source[start..].find(to).unwrap() + to.len();
    ByteSpan::new(start, end)
}

/// The predicates and consequences the callable tests below share. Each
/// returns a list, so a candidate the exit guard replaces is storage the run
/// must release.
pub(super) const CALLABLE: &str = "
    fn allowed {n: U8} b: Bool do return (Equatable.equal n 1u8) endfn
    fn denied {} r: (List U8) do return [7u8] endfn
    fn never {r: (List U8)} b: Bool do return (Bool.false) endfn
    fn replace {} r: (List U8) do return [9u8] endfn
    fn body {n: U8} r: (List U8) do return [n 2u8] endfn
    fn other {n: U8} r: (List U8) do return [n 3u8] endfn
    fn apply {f: (Fn {U8} (List U8)) n: U8} r: (List U8) do return (f n) endfn";

pub(super) const WATCHED: [&str; 6] =
    ["allowed", "denied", "never", "replace", "body", "other"];

pub(super) fn list(values: &[u8]) -> Value {
    Value::List(values.iter().map(|value| Value::U8(*value)).collect())
}

/// `docs/spec/02-type-system.md`, "Guards with `else`" and "Guards and
/// callable types": an anonymous callable's `requires … else` runs once on
/// entry, and when it fails its consequence is the result and neither the
/// body nor the `ensures`, which would fail too, runs. When it holds, the
/// candidate the body returns fails the `ensures` and is replaced once.
/// Called by its `let` name and through a function value alike.
#[test]
fn anonymous_entry_failure_skips_the_body_and_a_failing_exit() {
    let closure = "lambda {x: U8} s: (List U8)
          requires (allowed x) else (denied) endrequires
          ensures (never s) else (replace) endensures
          do return (body x) endlambda";
    for call in ["(c ARG)", "(apply c ARG)"] {
        for (arg, result, expected) in [
            (0, [7], &["allowed", "denied"][..]),
            (1, [9], &["allowed", "body", "never", "replace"][..]),
        ] {
            let source = format!(
                "{CALLABLE}
                fn sample {{}} r: (List U8) do
                  let c = {closure}
                  return {}
                endfn",
                call.replace("ARG", &format!("{arg}u8"))
            );
            let program = agrees(&source, list(&result));
            watched(&program, &WATCHED, expected);
            consequences_at(
                &program,
                &source,
                between(&source, "let c =", "endlambda"),
            );
        }
    }
}

/// An interface whose abstract member `size` both types supply and whose
/// default member `area` both inherit, under the same declared guards.
const SIZED: &str = "
    interface Sized
      do fn size
        {value: Self n: U8} r: (List U8)
        requires (allowed n) else (denied) endrequires
        ensures (never r) else (replace) endensures
      endfn
      fn area
        {value: Self n: U8} r: (List U8)
        requires (allowed n) else (denied) endrequires
        ensures (never r) else (replace) endensures
        do
          return (body n)
      endfn
    endinterface
    type A = U8
      do impl Sized
        do fn size {value: Self m: U8} s: (List U8) do return (other m) endfn
      endimpl
    endtype
    type B = U8
      do impl Sized
        do fn size {value: Self k: U8} t: (List U8) do return (other k) endfn
      endimpl
    endtype
    fn measure {t: T k: U8} r: (List U8) generic {T} where T: Sized do
      return (Sized.MEMBER t k)
    endfn";

/// `docs/spec/02-type-system.md`, "Guards and callable types": a contract
/// guard with `else` runs on every call of every implementation, a supplied
/// member and an inherited one alike, at a closed receiver, through an
/// interface value and at a bounded type parameter. A failed entry check
/// gives the declared consequence once and skips the body and the failing
/// exit check; a passing one runs the implementation's own body and
/// replaces its candidate once. Every copy keeps the contract's origins.
#[test]
fn member_guards_run_once_in_supplied_and_inherited_bodies() {
    for (member, own) in [("size", "other"), ("area", "body")] {
        for receiver in ["A", "B"] {
            for call in [
                "(Sized.MEMBER (RECV 1u8) ARG)",
                "(Sized.MEMBER held ARG)",
                "(measure (RECV 1u8) ARG)",
            ] {
                for (arg, result, expected) in [
                    (0, [7], vec!["allowed", "denied"]),
                    (1, [9], vec!["allowed", own, "never", "replace"]),
                ] {
                    let call = call
                        .replace("RECV", receiver)
                        .replace("ARG", &format!("{arg}u8"));
                    let source = format!(
                        "{CALLABLE}
{SIZED}
                        fn sample {{}} r: (List U8) do
                          let held: Sized = ({receiver} 1u8)
                          return {call}
                        endfn"
                    )
                    .replace("MEMBER", member);
                    let program = agrees(&source, list(&result));
                    watched(&program, &WATCHED, &expected);
                    let interface = between(&source, "interface Sized", "endinterface");
                    consequences_at(&program, &source, interface);
                }
            }
        }
    }
}

/// The same declared obligation in a supplied and an inherited member: a
/// bare contract `requires` that a dominating branch establishes leaves no
/// code in either, and both run their bodies.
#[test]
fn a_bare_member_requires_leaves_no_code_in_either_implementation() {
    let bare = SIZED
        .replace(
            "requires (allowed n) else (denied) endrequires",
            "requires (allowed n)",
        )
        .replace("ensures (never r) else (replace) endensures\n", "")
        .replace(
            "return (Sized.MEMBER t k)",
            "if (allowed k) do return (Sized.MEMBER t k) else return (denied) endif",
        );
    for (member, own) in [("size", 3), ("area", 2)] {
        for receiver in ["A", "B"] {
            for (arg, result) in [(1, vec![1, own]), (0, vec![7])] {
                let source = format!(
                    "{CALLABLE}\n{bare}
                    fn sample {{}} r: (List U8) do return (measure ({receiver} 1u8) {arg}u8) endfn"
                )
                .replace("MEMBER", member);
                let program = agrees(&source, list(&result));
                let callers = call_origins(&program, "app.core.allowed")
                    .into_iter()
                    .map(|(caller, _)| caller)
                    .collect::<Vec<_>>();
                assert_eq!(callers, ["app.core.measure"], "{program}");
            }
        }
    }
}

#[test]
fn first_failing_requirement_skips_later_guards_and_exit_check() {
    let declarations = "
        fn first {n: U8} b: Bool do return (Ordered.greater n 0u8) endfn
        fn second {n: U8} b: Bool do return (Ordered.greater n 1u8) endfn
        fn exit {n: U8} b: Bool do return false endfn
        fn guarded {n: U8} r: U8
          requires (first n) else 7u8 endrequires
          requires (second n) else 8u8 endrequires
          ensures (exit r) else 9u8 endensures
          do return n endfn";
    let order = ["sample", "guarded", "first", "second", "exit"];
    for (input, result, count) in [(0, 7, 3), (1, 8, 4), (2, 9, 5)] {
        let source = format!(
            "{declarations} fn sample {{}} r: U8 do return (guarded {input}u8) endfn"
        );
        let program = agrees(&source, Value::U8(result));
        calls(&program, &order[..count]);
    }
}
