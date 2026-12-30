//! `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Generic activations":
//! a function takes one descriptor for each of its type arguments before its
//! operands, and every call, tail call and plan passes them.

use vibra_exec::{
    Callee, Function, Inst, Program, Slot, Terminator, TypeRef, verified,
};
use vibra_ir::{Type, Value};
use vibra_lower::lower;
use vibra_nexus::types::interned_bytes;
use vibra_nexus::{Context, Outcome, UNBOUNDED, run};
use vibra_nexus_eval::Evaluator;

use crate::source::agrees;
use crate::support::{LIMIT, Refusing, checked, lowered, stepped};

#[track_caller]
pub(super) fn named<'a>(program: &'a Program, name: &str) -> &'a Function {
    program
        .functions
        .iter()
        .find(|function| function.name.strip_prefix("app.core.") == Some(name))
        .unwrap_or_else(|| panic!("no `{name}` in\n{program}"))
}

/// The instructions of `function` that write a descriptor, in block order.
pub(super) fn descriptors(function: &Function) -> Vec<&Inst> {
    function
        .blocks
        .iter()
        .flat_map(|block| &block.insts)
        .filter(|inst| matches!(inst, Inst::Type { .. } | Inst::Instantiate { .. }))
        .collect()
}

/// The operands of each direct transfer of `function`, in block order.
pub(super) fn transfers(function: &Function) -> Vec<&[Slot]> {
    function
        .blocks
        .iter()
        .filter_map(|block| match &block.term {
            Terminator::Call {
                callee: Callee::Direct(_),
                args,
                ..
            }
            | Terminator::TailCall {
                callee: Callee::Direct(_),
                args,
            } => Some(args.as_slice()),
            _ => None,
        })
        .collect()
}

#[track_caller]
pub(super) fn resolved(program: &Program, ty: TypeRef) -> Type {
    program.resolve_type(ty).unwrap()
}

/// What the stepper leaves of `program` at each quota: the bytes of the
/// types its context interned.
pub(super) fn interned(program: &Program) -> u64 {
    let code = Evaluator::from_verified(verified(program).unwrap()).unwrap();
    let mut bytes = Vec::new();
    for quota in [1, UNBOUNDED] {
        let mut host = Refusing;
        let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
        code.start(&mut ctx).unwrap();
        loop {
            match run(&mut ctx, &code, quota) {
                Outcome::Completed => break,
                Outcome::Yielded => {}
                other => panic!("{other:?}\n{program}"),
            }
        }
        let result = ctx.result();
        ctx.store().drop_cell(result).unwrap();
        assert_eq!(ctx.live_size(), ctx.stats().type_bytes, "{program}");
        bytes.push(ctx.stats().type_bytes);
    }
    bytes.dedup();
    let [bytes] = bytes[..] else {
        panic!("the quotas disagree: {bytes:?}")
    };
    bytes
}

/// Guide 24, the first acceptance line: a generic identity at two types. The
/// function takes its type argument first, and each call writes the
/// descriptor of the type it is called at and passes it first.
#[test]
fn a_generic_identity_takes_the_descriptor_of_its_type_argument_first() {
    let source = "fn id(T) takes {x: T} returns r: T do return x endfn
        fn text returns r: Str do return (id \"warm\") endfn
        fn sample returns r: (List U8) do
          let _ be (text) endlet
          return [(id 7u8)]
        endfn";
    let program = agrees(source, Value::List(vec![Value::U8(7)]));
    let id = named(&program, "id");
    assert_eq!(id.params, 2, "{program}");
    assert!(descriptors(id).is_empty(), "{program}");
    for (caller, expected) in [("sample", Type::U8), ("text", str_type(&program))] {
        let caller = named(&program, caller);
        let [Inst::Type { dst, ty }] = descriptors(caller)[..] else {
            panic!("{program}")
        };
        assert_eq!(resolved(&program, *ty), expected, "{program}");
        let call = transfers(caller)
            .into_iter()
            .find(|args| args.len() == 2)
            .unwrap_or_else(|| panic!("{program}"));
        assert_eq!(call[0], *dst, "the descriptor comes first\n{program}");
    }
    assert_eq!(interned(&program), 0);
}

/// The type `Str` of the library, as `program` holds it.
fn str_type(program: &Program) -> Type {
    (0..program.types.len())
        .map(|index| resolved(program, TypeRef(u32::try_from(index).unwrap())))
        .find(|ty| ty.to_string() == "Str")
        .unwrap_or_else(|| panic!("no `Str` in\n{program}"))
}

const NEST: &str = "fn wrap(T) takes {x: T} returns r: (List T) do return [x] endfn
    fn nest(T) takes {x: T} returns r: (List (List T)) do return (wrap (wrap x)) endfn";

/// Guide 24, the first and second acceptance lines: a nested generic
/// container. A type argument that is the caller's own is the descriptor the
/// caller was passed; one built around it is instantiated over the frame's
/// descriptors, and is the node the program holds when it holds the type.
#[test]
fn a_type_built_around_a_type_argument_is_instantiated_over_the_frame() {
    let nested = |value: u8| Value::List(vec![Value::List(vec![Value::U8(value)])]);
    let source = format!(
        "{NEST}
        fn sample returns r: (List (List U8)) do
          let _ be (nest 1u8) endlet
          return (nest 7u8)
        endfn"
    );
    let program = agrees(&source, nested(7));
    let nest = named(&program, "nest");
    assert_eq!(nest.params, 2, "{program}");
    // `wrap(x)` is at `T`: the descriptor in slot 0, copied. `wrap(…)` of its
    // result is at `List(T)`: the open node, instantiated over slot 0.
    let [Inst::Instantiate { ty, args, .. }] = descriptors(nest)[..] else {
        panic!("{program}")
    };
    assert_eq!(
        resolved(&program, *ty),
        Type::List(Box::new(Type::Binder(0))),
        "{program}"
    );
    assert_eq!(args, &[Slot(0)], "{program}");
    let copies = nest
        .blocks
        .iter()
        .flat_map(|block| &block.insts)
        .filter(|inst| matches!(inst, Inst::Copy { src: Slot(0), .. }))
        .count();
    assert_eq!(copies, 1, "{program}");
    // The program holds no `List(U8)`: the context interns it, once for
    // both calls.
    assert_eq!(interned(&program), interned_bytes(1));

    // With a call at `List(U8)` the program holds the type, and the
    // instantiation answers its index: nothing is interned.
    let held = format!(
        "{NEST}
        fn sample returns r: (List (List U8)) do
          let _ be (wrap [1u8]) endlet
          return (nest 7u8)
        endfn"
    );
    let program = agrees(&held, nested(7));
    assert!(
        (0..program.types.len()).any(|index| resolved(
            &program,
            TypeRef(u32::try_from(index).unwrap())
        ) == Type::List(Box::new(Type::U8))),
        "{program}"
    );
    assert_eq!(interned(&program), 0);
}

/// Guide 24, the third acceptance line: a tail loop that swaps its type
/// arguments at each transfer passes the descriptors it was passed, in the
/// other order, and runs in one frame of a constant size.
#[test]
fn a_tail_loop_that_swaps_its_type_arguments_runs_in_a_constant_frame() {
    let (_, checked) = checked(
        "fn spin(T U) takes {x: T y: U} returns r: U8 do return (spin y x) endfn
        fn sample returns r: U8 do return (spin 1u8 \"a\") endfn",
    );
    let program = lower(&checked).unwrap();
    verified(&program).unwrap_or_else(|error| panic!("{error}\n{program}"));
    let spin = named(&program, "spin");
    assert_eq!(spin.params, 4, "{program}");
    assert!(descriptors(spin).is_empty(), "{program}");
    let [args] = transfers(spin)[..] else {
        panic!("{program}")
    };
    // The first two operands are copies of the descriptors, swapped.
    let copied = |slot: Slot| {
        spin.blocks
            .iter()
            .flat_map(|block| &block.insts)
            .find_map(|inst| match inst {
                Inst::Copy { dst, src } if *dst == slot => Some(*src),
                _ => None,
            })
    };
    assert_eq!(
        (copied(args[0]), copied(args[1])),
        (Some(Slot(1)), Some(Slot(0))),
        "{program}"
    );

    let code = Evaluator::new(&program).unwrap();
    let mut host = Refusing;
    let mut ctx = Context::new(LIMIT, 0, &mut host);
    code.start(&mut ctx).unwrap();
    assert_eq!(run(&mut ctx, &code, 2), Outcome::Yielded);
    let live = ctx.live_size();
    let mut ctx = Context::new(LIMIT, 0, &mut host);
    code.start(&mut ctx).unwrap();
    assert_eq!(run(&mut ctx, &code, 100_001), Outcome::Yielded);
    assert_eq!(ctx.depth(), 1);
    assert_eq!(ctx.stats().max_depth, 1);
    assert_eq!(ctx.stats().tail_transfers, 100_001);
    assert_eq!(ctx.live_size(), live);
    assert_eq!(ctx.stats().type_bytes, 0);
}

const NAMED: &str = "
interface Named
  fn name takes {x: Self} returns r: Str do return (label x) endfn
endinterface
interface Tagged
  fn tag takes {x: Self} returns r: Str endfn
endinterface
fn label(T) takes {x: T} returns r: Str do return \"named\" endfn
type Box of U8
  impl Named endimpl
endtype
type Holder(T) of T
  impl Tagged
    fn tag takes {x: Self} returns r: Str do return (label x) endfn
  endimpl
endtype";

/// A default member takes the descriptor of its receiver type after those of
/// the interface's parameters and its own; a member of a generic
/// implementation takes those of the implementation's binders.
#[test]
fn a_member_takes_the_descriptors_of_its_activation() {
    let source = format!(
        "{NAMED}
        fn sample returns r: (List Str) do
          return [(Named.name (Box 1u8)) (Tagged.tag (Holder 2u8))]
        endfn"
    );
    let named_text = || Value::Str("named".into());
    let program = agrees(&source, Value::List(vec![named_text(), named_text()]));
    let members = program
        .functions
        .iter()
        .filter(|function| {
            function.name.ends_with(".name") || function.name.ends_with(".tag")
        })
        .collect::<Vec<_>>();
    let [first, second] = members[..] else {
        panic!("{program}")
    };
    for member in [first, second] {
        // One descriptor, then the receiver.
        assert_eq!(member.params, 2, "{program}");
        let [args] = transfers(member)[..] else {
            panic!("{program}")
        };
        assert_eq!(args.len(), 2, "{program}");
    }
    // The default member passes `Self` on: the descriptor it was passed. The
    // member of `Holder(T)` passes `Holder(T)`, instantiated over `T`.
    let shapes = [first, second].map(|member| match descriptors(member)[..] {
        [] => None,
        [Inst::Instantiate { ty, args, .. }] => {
            Some((resolved(&program, *ty).to_string(), args.clone()))
        }
        _ => panic!("{program}"),
    });
    assert!(shapes.contains(&None), "{program}");
    assert!(
        shapes
            .iter()
            .flatten()
            .any(|(ty, args)| ty.contains("Holder") && args == &[Slot(0)]),
        "{shapes:?}\n{program}"
    );
    // The entry writes the closed descriptors: of `Box`, and of `U8` for the
    // binder of the implementation of `Holder(T)`.
    let closed = descriptors(named(&program, "sample"))
        .into_iter()
        .map(|inst| match inst {
            Inst::Type { ty, .. } => resolved(&program, *ty).to_string(),
            other => panic!("{other:?}\n{program}"),
        })
        .collect::<Vec<_>>();
    assert_eq!(closed, ["Box", "U8"], "{program}");
    assert_eq!(interned(&program), interned_bytes(1));
}

/// A plan over a generic procedure captures the descriptors before the
/// operands, in parameter order, so each `await` passes them again.
#[test]
fn a_plan_over_a_generic_procedure_captures_the_descriptors_first() {
    let source = "
        proc echo(T) takes {n: T} returns r: T do return n endproc
        proc sample returns r: (List U8) do
          let plan be (echo 3u8) endlet
          let first be await plan endlet
          let second be await plan endlet
          return [first second]
        endproc";
    let program = lowered(&checked(source).1);
    assert_eq!(named(&program, "echo").params, 2, "{program}");
    let sample = named(&program, "sample");
    let [Inst::Type { dst, ty }] = descriptors(sample)[..] else {
        panic!("{program}")
    };
    assert_eq!(resolved(&program, *ty), Type::U8, "{program}");
    let captures = sample
        .blocks
        .iter()
        .flat_map(|block| &block.insts)
        .find_map(|inst| match inst {
            Inst::Plan { captures, .. } => Some(captures),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{program}"));
    assert_eq!(captures.len(), 2, "{program}");
    assert_eq!(captures[0], *dst, "{program}");
    for quota in [1, UNBOUNDED] {
        assert_eq!(stepped(&program, quota).bytes, [3, 3]);
    }
}

/// The invariant of a generic type runs its predicate at the arguments of
/// the type that is built.
#[test]
fn the_predicate_of_a_generic_invariant_takes_the_arguments_of_the_type() {
    let source = "
        fn any(T) takes {x: T} returns r: Bool do return (Bool.true) endfn
        type Kept(T) of T where any else @app.core.refused endtype
        fn sample returns r: (Result (Kept U8) @app.core.refused) do
          return (Kept 7u8)
        endfn";
    let (_, checked) = checked(source);
    let program = lower(&checked).unwrap_or_else(|error| panic!("{error}"));
    verified(&program).unwrap_or_else(|error| panic!("{error}\n{program}"));
    assert_eq!(named(&program, "any").params, 2, "{program}");
    let sample = named(&program, "sample");
    let [Inst::Type { dst, ty }] = descriptors(sample)[..] else {
        panic!("{program}")
    };
    assert_eq!(resolved(&program, *ty), Type::U8, "{program}");
    let [args] = transfers(sample)[..] else {
        panic!("{program}")
    };
    assert_eq!((args.len(), args[0]), (2, *dst), "{program}");
    assert_eq!(interned(&program), 0);
}

/// Guide 24, the fifth item of the work: the values of the earlier steps
/// pass through a generic call. Each is passed to a generic identity, held
/// twice by a generic function called at a type built around the same
/// argument, and is the value it was.
#[test]
fn the_values_of_earlier_steps_pass_through_a_generic_call() {
    let some = |value: u8| Value::Variant {
        case: "some".into(),
        fields: vec![("value".into(), Value::U8(value))],
    };
    for (ty, expr, expected) in [
        ("Bool", "Bool.true()", Value::bool(true)),
        ("U8", "255u8", Value::U8(255)),
        ("Void", "void", Value::Void),
        ("Str", "\"héllo\"", Value::Str("héllo".into())),
        (
            "ExitCode",
            "ExitCode(37u8)",
            Value::Wrapper(Box::new(Value::U8(37))),
        ),
        ("Option(U8)", "Option.some(value: 7u8)", some(7)),
        (
            "Option(U8)",
            "Option.none()",
            Value::Variant {
                case: "none".into(),
                fields: vec![],
            },
        ),
        (
            "List(Str)",
            "[\"a\" \"b\"]",
            Value::List(vec![Value::Str("a".into()), Value::Str("b".into())]),
        ),
    ] {
        let imports = if ty == "ExitCode" {
            "use @std.process.ExitCode"
        } else {
            ""
        };
        let source = format!(
            "{imports}
            fn id(T) takes {{x: T}} returns r: T do return x endfn
            fn hold(T) takes {{x: T}} returns r: (List T) do return [(id x) x] endfn
            fn twice(T) takes {{x: T}} returns r: (List (List T)) do
              return (hold (hold x))
            endfn
            fn sample returns r: (List (List {ty})) do
              let x: {ty} be {expr} endlet
              return (twice (id x))
            endfn"
        );
        let pair = Value::List(vec![expected.clone(), expected]);
        let program = agrees(&source, Value::List(vec![pair.clone(), pair]));
        for name in ["id", "hold", "twice"] {
            assert_eq!(named(&program, name).params, 2, "{ty}\n{program}");
        }
    }
}

/// A generic call that omits a label passes the descriptor, then the
/// operand, then the default the callee declares.
#[test]
fn a_generic_call_with_a_default_passes_the_descriptor_first() {
    let source =
        "fn pick(T) takes {x: T} labelled {n: U8 be 3u8} returns r: (List T) do
          if (Equatable.equal n 3u8) then return [x] else return [] endif
        endfn
        fn sample returns r: (List Str) do return (pick \"a\") endfn";
    let program = agrees(source, Value::List(vec![Value::Str("a".into())]));
    assert_eq!(named(&program, "pick").params, 3, "{program}");
    let sample = named(&program, "sample");
    let [Inst::Type { dst, ty }] = descriptors(sample)[..] else {
        panic!("{program}")
    };
    assert_eq!(resolved(&program, *ty), str_type(&program), "{program}");
    let [args] = transfers(sample)[..] else {
        panic!("{program}")
    };
    assert_eq!((args.len(), args[0]), (3, *dst), "{program}");
}

/// The slot each field read of `function` reads its receiver from: the source
/// of the copy that fills the object of each `Inst::Cell`, in block order.
fn receivers(function: &Function) -> Vec<(Slot, u32)> {
    let insts: Vec<_> = function
        .blocks
        .iter()
        .flat_map(|block| &block.insts)
        .collect();
    insts
        .iter()
        .filter_map(|inst| match inst {
            Inst::Cell { object, index, .. } => Some((*object, *index)),
            _ => None,
        })
        .map(|(object, index)| {
            let from = insts
                .iter()
                .find_map(|inst| match inst {
                    Inst::Copy { dst, src } if *dst == object => Some(*src),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("no copy into {object:?}"));
            (from, index)
        })
        .collect()
}

/// A field read of a parameter inside a generic function reads the frame's
/// slot of that parameter, which comes after the descriptors: with two type
/// arguments the parameter at checked position 1 is slot 3, never slot 1,
/// which holds a descriptor. The cell is the field's, whatever the type
/// argument: `a` before `b` in a structural record, the declaration's order
/// in a declared one.
#[test]
fn a_field_read_of_a_parameter_reads_the_slot_after_the_descriptors() {
    const READS: &str = "type Box(T) of {label: Str item: T} endtype
        fn item(T) takes {box: (Box T)} returns r: T do return box.item endfn
        fn second(T U) takes {first: T pair: {a: U b: T}} returns r: U do
          return pair.a
        endfn
        fn last(T U) takes {first: T pair: {a: U b: T}} returns r: T do
          return pair.b
        endfn";
    let text = |value: &str| Value::Str(value.to_owned());
    let item = ("item", 2, (Slot(1), 1));
    let pair = "(\"x\" {a: 9u8 b: \"y\"})";
    for (ty, arguments, expected, (name, params, receiver)) in [
        (
            "Str",
            "(Box(label: \"a\" item: \"warm\"))",
            text("warm"),
            item,
        ),
        ("U8", "(Box(label: \"b\" item: 7u8))", Value::U8(7), item),
        ("U8", pair, Value::U8(9), ("second", 4, (Slot(3), 0))),
        ("Str", pair, text("y"), ("last", 4, (Slot(3), 1))),
    ] {
        // Only the function the root reaches is lowered.
        let source = format!(
            "{READS}
            fn sample returns r: {ty} do return {name}{arguments} endfn"
        );
        let program = agrees(&source, expected);
        let function = named(&program, name);
        assert_eq!(function.params, params, "{name}\n{program}");
        assert_eq!(receivers(function), [receiver], "{name}\n{program}");
        assert_eq!(interned(&program), 0, "{name} at {ty}");
    }
}
