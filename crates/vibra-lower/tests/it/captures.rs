//! `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Function values,
//! closures and plans": a function value, a closure and a plan keep the
//! descriptors of their type arguments as captures, a capture outlives the
//! activation that made it, and a call through a value evaluates the value
//! once, before its operands.

use vibra_exec::{Callee, FuncId, Function, Inst, Program, Slot, Terminator, verified};
use vibra_ir::arena::FUNCTION_HEADER;
use vibra_ir::{Type, Value};
use vibra_nexus::types::interned_bytes;
use vibra_nexus::{Context, Outcome, UNBOUNDED, run};
use vibra_nexus_eval::Evaluator;

use crate::generics::{descriptors, interned, named, resolved};
use crate::source::{agrees, compare};
use crate::support::{LIMIT, Refusing, checked, lowered};

const WRAP: &str = "fn wrap(T) takes {x: T} returns r: (List T) do return [x] endfn";

fn list(items: Vec<Value>) -> Value {
    Value::List(items)
}

fn bytes(items: &[u8]) -> Value {
    list(items.iter().copied().map(Value::U8).collect())
}

fn insts(function: &Function) -> impl Iterator<Item = &Inst> {
    function.blocks.iter().flat_map(|block| &block.insts)
}

/// The function value `function` builds: the function it names and its
/// captures. There is one.
#[track_caller]
fn value_of(program: &Program, function: &Function) -> (FuncId, Vec<Slot>) {
    let values = insts(function)
        .filter_map(|inst| match inst {
            Inst::Function {
                function, captures, ..
            } => Some((*function, captures.clone())),
            _ => None,
        })
        .collect::<Vec<_>>();
    let [value] = &values[..] else {
        panic!("{values:?}\n{program}")
    };
    value.clone()
}

/// The instruction of `function` that writes `slot` for the value or the
/// plan that captures it: the last write of the slot before that capture.
#[track_caller]
fn writer<'a>(program: &Program, function: &'a Function, slot: Slot) -> &'a Inst {
    let capture = insts(function)
        .position(|inst| match inst {
            Inst::Function { captures, .. } | Inst::Plan { captures, .. } => {
                captures.contains(&slot)
            }
            _ => false,
        })
        .unwrap_or_else(|| panic!("{slot:?} is no capture\n{program}"));
    insts(function)
        .take(capture)
        .filter(|inst| match inst {
            Inst::Type { dst, .. }
            | Inst::Instantiate { dst, .. }
            | Inst::Copy { dst, .. }
            | Inst::Cell { dst, .. } => *dst == slot,
            _ => false,
        })
        .last()
        .unwrap_or_else(|| panic!("{slot:?} is not written\n{program}"))
}

#[track_caller]
fn body(program: &Program, id: FuncId) -> &Function {
    program.function(id).unwrap_or_else(|| panic!("{program}"))
}

/// The cells of the environment `function` reads, in block order.
fn reads(function: &Function) -> Vec<u32> {
    let env = Slot(function.params);
    insts(function)
        .filter_map(|inst| match inst {
            Inst::Cell { object, index, .. } if *object == env => Some(*index),
            _ => None,
        })
        .collect()
}

/// Runs the entry of the verified `program`, a procedure, on the stepper at
/// each quota, holds its result to `expected`, and answers the bytes of the
/// types its context interned, which are all it leaves live.
#[track_caller]
fn awaited(program: &Program, expected: &Value) -> u64 {
    let code = Evaluator::from_verified(
        verified(program).unwrap_or_else(|error| panic!("{error}\n{program}")),
    )
    .unwrap();
    let mut interned = Vec::new();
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
        compare(&mut ctx, expected);
        let result = ctx.result();
        ctx.store().drop_cell(result).unwrap();
        assert_eq!(ctx.live_size(), ctx.stats().type_bytes, "{program}");
        interned.push(ctx.stats().type_bytes);
    }
    interned.dedup();
    let [interned] = interned[..] else {
        panic!("the quotas disagree: {interned:?}")
    };
    interned
}

/// Guide 25, the first acceptance line: a module function as a value is a
/// function value over a wrapper, which takes the function's operands and an
/// environment and tail-calls the function. A call through the value in tail
/// position is an indirect tail transfer.
#[test]
fn a_module_function_as_a_value_is_called_through_its_wrapper() {
    let source = "fn pair takes {x: U8} returns r: (List U8) do return [x x] endfn
        fn apply takes {f: (Fn {U8} (List U8)) v: U8} returns r: (List U8) do
          return (f v)
        endfn
        fn sample returns r: (List U8) do return (apply pair 7u8) endfn";
    let program = agrees(source, bytes(&[7, 7]));
    let (wrapper, captures) = value_of(&program, named(&program, "sample"));
    assert!(captures.is_empty(), "{program}");
    let wrapper = body(&program, wrapper);
    assert_eq!(
        (wrapper.params, wrapper.env),
        (1, true),
        "{}\n{program}",
        wrapper.name
    );
    assert!(wrapper.name.ends_with("pair as a value"), "{program}");
    let [block] = &wrapper.blocks[..] else {
        panic!("{program}")
    };
    assert!(block.insts.is_empty(), "{program}");
    let Terminator::TailCall {
        callee: Callee::Direct(target),
        args,
    } = &block.term
    else {
        panic!("{program}")
    };
    assert_eq!(body(&program, *target).name, "app.core.pair", "{program}");
    assert_eq!(args, &[Slot(0)], "{program}");
    // `f(v)` is the last thing `apply` does: the value replaces its frame.
    let transfers = named(&program, "apply")
        .blocks
        .iter()
        .filter(|block| {
            matches!(
                block.term,
                Terminator::TailCall {
                    callee: Callee::Indirect(_, _),
                    ..
                }
            )
        })
        .count();
    assert_eq!(transfers, 1, "{program}");
}

/// Guide 25, the second acceptance line: a function value of a generic
/// function at `U8` captures the descriptor of `U8`, and the wrapper reads it
/// from its environment and passes it first. One wrapper serves the function
/// at every type.
#[test]
fn a_function_value_of_a_generic_function_holds_the_descriptor_of_its_argument() {
    let source = "fn id(T) takes {x: T} returns r: T do return x endfn
        fn apply takes {f: (Fn {U8} U8) v: U8} returns r: U8 do return (f v) endfn
        fn applyText takes {f: (Fn {Str} Str) v: Str} returns r: Str do
          return (f v)
        endfn
        fn text returns r: Str do return (applyText id \"warm\") endfn
        fn sample returns r: U8 do
          let _ be (text) endlet
          return (apply id 7u8)
        endfn";
    let program = agrees(source, Value::U8(7));
    let sample = named(&program, "sample");
    let (wrapper, captures) = value_of(&program, sample);
    let [capture] = captures[..] else {
        panic!("{program}")
    };
    let Inst::Type { ty, .. } = writer(&program, sample, capture) else {
        panic!("{program}")
    };
    assert_eq!(resolved(&program, *ty), Type::U8, "{program}");
    // The value `text` builds is over the same wrapper, at `Str`.
    let text = named(&program, "text");
    let (other, captures) = value_of(&program, text);
    assert_eq!(other, wrapper, "{program}");
    let [capture] = captures[..] else {
        panic!("{program}")
    };
    let Inst::Type { ty, .. } = writer(&program, text, capture) else {
        panic!("{program}")
    };
    assert_eq!(resolved(&program, *ty).to_string(), "Str", "{program}");

    let wrapper = body(&program, wrapper);
    assert_eq!((wrapper.params, wrapper.env), (1, true), "{program}");
    assert_eq!(reads(wrapper), [FUNCTION_HEADER], "{program}");
    let [block] = &wrapper.blocks[..] else {
        panic!("{program}")
    };
    let [Inst::Cell { dst, .. }] = block.insts[..] else {
        panic!("{program}")
    };
    let Terminator::TailCall {
        callee: Callee::Direct(target),
        args,
    } = &block.term
    else {
        panic!("{program}")
    };
    assert_eq!(body(&program, *target).name, "app.core.id", "{program}");
    assert_eq!(
        args,
        &[dst, Slot(0)],
        "the descriptor comes first\n{program}"
    );
    assert_eq!(interned(&program), 0);
}

/// Guide 25, the second acceptance line: a closure that outlives its generic
/// creator instantiates with the creator's argument. Its value holds the
/// value capture and then the creator's descriptor; its body, which has no
/// descriptor slot, reads the descriptor from its environment where it
/// instantiates.
#[test]
fn a_closure_that_outlives_its_generic_creator_instantiates_with_its_argument() {
    let source = format!(
        "{WRAP}
        fn make(T) takes {{x: T}} returns f: (Fn {{}} (List (List T))) do
          return lambda returns r: (List (List T)) do return (wrap (wrap x)) endlambda
        endfn
        fn sample returns r: (List (List U8)) do
          let f be (make 7u8) endlet
          return (f)
        endfn"
    );
    let program = agrees(&source, list(vec![bytes(&[7])]));
    let make = named(&program, "make");
    let (closure, captures) = value_of(&program, make);
    let [_, descriptor] = captures[..] else {
        panic!("{program}")
    };
    // The creator's descriptor is its slot 0, copied after the value.
    assert!(
        matches!(
            writer(&program, make, descriptor),
            Inst::Copy { src: Slot(0), .. }
        ),
        "{program}"
    );
    let closure = body(&program, closure);
    assert_eq!((closure.params, closure.env), (0, true), "{program}");
    // The capture `x` is cell 0 after the header, the descriptor of `T` the
    // cell after the one value capture: read once for `wrap` at `T`, and once
    // for the instantiation of `List(T)`.
    let (value, descriptor) = (FUNCTION_HEADER, FUNCTION_HEADER + 1);
    let mut read = reads(closure);
    read.sort_unstable();
    assert_eq!(read, [value, descriptor, descriptor], "{program}");
    let [Inst::Instantiate { ty, args, .. }] = descriptors(closure)[..] else {
        panic!("{program}")
    };
    assert_eq!(
        resolved(&program, *ty),
        Type::List(Box::new(Type::Binder(0))),
        "{program}"
    );
    let [arg] = args[..] else { panic!("{program}") };
    let instantiate = insts(closure)
        .position(|inst| matches!(inst, Inst::Instantiate { .. }))
        .unwrap();
    let before = insts(closure).take(instantiate).collect::<Vec<_>>();
    assert!(
        before.iter().any(|inst| matches!(
            inst,
            Inst::Cell { dst, index, .. } if *dst == arg && *index == descriptor
        )),
        "{program}"
    );
    // The program holds no `List(U8)`: the context interns it.
    assert_eq!(interned(&program), interned_bytes(1));
}

/// A closure made by a closure captures the descriptors its creator read
/// from its own environment, and a capture is read after both creators
/// returned.
#[test]
fn a_closure_of_a_closure_keeps_the_descriptor_of_the_first_creator() {
    let source = format!(
        "{WRAP}
        fn make(T) takes {{x: T}} returns f: (Fn {{}} (Fn {{}} (List (List T)))) do
          return lambda returns g: (Fn {{}} (List (List T))) do
            return lambda returns r: (List (List T)) do return (wrap (wrap x)) endlambda
          endlambda
        endfn
        fn sample returns r: (List (List U8)) do
          let f be (make 7u8) endlet
          let g be (f) endlet
          return (g)
        endfn"
    );
    let program = agrees(&source, list(vec![bytes(&[7])]));
    let (outer, _) = value_of(&program, named(&program, "make"));
    let outer = body(&program, outer);
    let (_, captures) = value_of(&program, outer);
    let [value, descriptor] = captures[..] else {
        panic!("{program}")
    };
    for (slot, cell) in [(value, FUNCTION_HEADER), (descriptor, FUNCTION_HEADER + 1)] {
        assert!(
            matches!(
                writer(&program, outer, slot),
                Inst::Cell { index, .. } if *index == cell
            ),
            "{program}"
        );
    }
    assert_eq!(interned(&program), interned_bytes(1));
}

/// Guide 25, the second acceptance line and work item 4: a plan over a
/// generic procedure captures the descriptor with its operand, and each of
/// two awaits passes it again and instantiates: the second answers the node
/// the first interned.
#[test]
fn a_plan_awaited_twice_instantiates_each_time() {
    let source = format!(
        "{WRAP}
        proc build(T) takes {{x: T}} returns r: (List (List T)) do
          return (wrap (wrap x))
        endproc
        proc sample returns r: (List (List (List U8))) do
          let plan be (build 7u8) endlet
          let first be await plan endlet
          let second be await plan endlet
          return [first second]
        endproc"
    );
    let program = lowered(&checked(&source).1);
    let sample = named(&program, "sample");
    let captures = insts(sample)
        .find_map(|inst| match inst {
            Inst::Plan { captures, .. } => Some(captures),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{program}"));
    let [descriptor, _] = captures[..] else {
        panic!("{program}")
    };
    assert!(
        matches!(writer(&program, sample, descriptor), Inst::Type { .. }),
        "{program}"
    );
    assert_eq!(descriptors(named(&program, "build")).len(), 1, "{program}");
    let nested = || list(vec![bytes(&[7])]);
    let interned = awaited(&program, &list(vec![nested(), nested()]));
    assert_eq!(interned, interned_bytes(1));
}

/// A procedure used as a value and an anonymous procedure that captures:
/// applying the value builds a plan and enters nothing, and each `await` of
/// the plan calls the value with the operands the plan kept.
#[test]
fn a_plan_over_a_procedure_value_calls_the_value_at_each_await() {
    let source = "proc echo takes {n: U8} returns r: U8 do return n endproc
        proc twice takes {p: (Proc {U8} U8) n: U8} returns r: (List U8) do
          let plan be (p n) endlet
          let first be await plan endlet
          let second be await plan endlet
          return [first second]
        endproc
        proc sample returns r: (List (List U8)) do
          let k be 4u8 endlet
          let named be await (twice echo 3u8) endlet
          let anonymous be await (twice
            procLambda takes {n: U8} returns r: U8 do return k endprocLambda
            9u8
          ) endlet
          return [named anonymous]
        endproc";
    let program = lowered(&checked(source).1);
    let twice = named(&program, "twice");
    let (function, captures) = insts(twice)
        .find_map(|inst| match inst {
            Inst::Plan {
                function, captures, ..
            } => Some((*function, captures)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{program}"));
    assert_eq!(captures.len(), 2, "the value, then its operand\n{program}");
    let apply = body(&program, function);
    assert_eq!((apply.params, apply.env), (2, false), "{program}");
    let [block] = &apply.blocks[..] else {
        panic!("{program}")
    };
    assert!(
        matches!(&block.term, Terminator::TailCall {
            callee: Callee::Indirect(Slot(0), _),
            args,
        } if args == &[Slot(1)]),
        "{program}"
    );
    // Building the plan transfers nothing: the awaits alone leave `twice`.
    let entered = twice
        .blocks
        .iter()
        .filter(|block| {
            matches!(
                block.term,
                Terminator::Call { .. } | Terminator::TailCall { .. }
            )
        })
        .count();
    assert_eq!(entered, 2, "{program}");
    let expected = list(vec![bytes(&[3, 3]), bytes(&[4, 4])]);
    assert_eq!(awaited(&program, &expected), 0);
}

/// Guide 25, the first acceptance line and work item 3: the callee of a call
/// through a value is evaluated once, before the operands, into a slot the
/// transfer borrows.
#[test]
fn the_callee_of_an_indirect_call_is_evaluated_once_before_its_operands() {
    let source = "fn pair takes {x: U8} returns r: (List U8) do return [x x] endfn
        fn pick returns f: (Fn {U8} (List U8)) do return pair endfn
        fn operand returns r: U8 do return 7u8 endfn
        fn sample returns r: (List U8) do return ((pick) (operand)) endfn";
    let program = agrees(source, bytes(&[7, 7]));
    let sample = named(&program, "sample");
    let name = |id: FuncId| body(&program, id).name.clone();
    let mut order = Vec::new();
    let mut held = None;
    let mut operand = None;
    for block in &sample.blocks {
        match &block.term {
            Terminator::Call {
                callee: Callee::Direct(id),
                dst,
                ..
            } => {
                let name = name(*id);
                if name.ends_with("pick") {
                    held = Some(*dst);
                } else {
                    operand = Some(*dst);
                }
                order.push(name);
            }
            Terminator::TailCall {
                callee: Callee::Indirect(slot, _),
                args,
            } => {
                assert_eq!(Some(*slot), held, "{program}");
                assert_eq!(args[..], [operand.unwrap()], "{program}");
                order.push("the value".to_owned());
            }
            other => panic!("{other:?}\n{program}"),
        }
    }
    assert_eq!(
        order,
        ["app.core.pick", "app.core.operand", "the value"],
        "{program}"
    );
}

const ID: &str = "fn id(T) takes {x: T} returns r: T do return x endfn";

/// Guide 25, work item 3 (step 24, Q2): an omitted default that names a
/// generic function as a value is written in the terms of its callee and
/// evaluated in the caller's frame, so the descriptor its value captures is
/// that of the call's type argument: `U8` where `pick` is called at `U8`,
/// and `List(U)` instantiated over the caller's descriptor where a generic
/// caller calls it at `List(U)`.
#[test]
fn a_default_that_names_a_generic_function_is_lowered_at_the_type_arguments_of_the_call()
 {
    let source = format!(
        "{ID}
        fn pick(T) takes {{v: T}} labelled {{f: (Fn {{T}} T) be id}} returns r: T do
          return (f v)
        endfn
        fn outer(U) takes {{v: U}} returns r: (List U) do return (pick [v]) endfn
        fn sample returns r: (List U8) do
          let _ be (pick 1u8) endlet
          return (outer 7u8)
        endfn"
    );
    let program = agrees(&source, bytes(&[7]));
    let sample = named(&program, "sample");
    let (wrapper, captures) = value_of(&program, sample);
    let [capture] = captures[..] else {
        panic!("{program}")
    };
    let Inst::Type { ty, .. } = writer(&program, sample, capture) else {
        panic!("{program}")
    };
    assert_eq!(resolved(&program, *ty), Type::U8, "{program}");

    let outer = named(&program, "outer");
    let (other, captures) = value_of(&program, outer);
    assert_eq!(other, wrapper, "{program}");
    let [capture] = captures[..] else {
        panic!("{program}")
    };
    let Inst::Instantiate { ty, args, .. } = writer(&program, outer, capture) else {
        panic!("{program}")
    };
    assert_eq!(
        resolved(&program, *ty),
        Type::List(Box::new(Type::Binder(0))),
        "{program}"
    );
    assert_eq!(args, &[Slot(0)], "{program}");
    assert_eq!(interned(&program), interned_bytes(1));
}

/// The same for a default that is an anonymous callable: its creator is the
/// callee, whose descriptors it captures at the type arguments of the call,
/// and its body is lowered under the callee's positions.
#[test]
fn a_default_that_is_an_anonymous_callable_captures_the_type_arguments_of_the_call() {
    let source = format!(
        "{WRAP}
        fn pick(T) takes {{v: T}}
          labelled {{f: (Fn {{T}} List(T)) be fn takes {{x: T}} returns r: List(T) do
            return wrap(x)
          endfn}}
          returns r: (List T) do
          return (f v)
        endfn
        fn outer(U) takes {{v: U}} returns r: (List (List U)) do
          return (pick [v])
        endfn
        fn sample returns r: (List (List U8)) do
          let _ be (pick 1u8) endlet
          return (outer 7u8)
        endfn"
    );
    let program = agrees(&source, list(vec![bytes(&[7])]));
    let outer = named(&program, "outer");
    let (closure, captures) = value_of(&program, outer);
    let [capture] = captures[..] else {
        panic!("{program}")
    };
    assert!(
        matches!(writer(&program, outer, capture), Inst::Instantiate { .. }),
        "{program}"
    );
    let closure = body(&program, closure);
    assert_eq!((closure.params, closure.env), (1, true), "{program}");
    assert_eq!(reads(closure), [FUNCTION_HEADER], "{program}");
    // List(U8), the one type the program does not hold: pick is called
    // at it, and the closure captures it. wrap is called at the
    // descriptor the closure read.
    assert_eq!(interned(&program), interned_bytes(1));
}

#[test]
fn a_call_of_a_value_fills_only_omitted_labels() {
    let source = |call: &str| {
        format!(
            "fn sample returns r: U8 do
              let f be fn takes {{x: U8}} labelled {{s: U8 be 1u8}} returns r: U8 do
                return s
              endfn endlet
              return {call}
            endfn"
        )
    };
    agrees(&source("f(2u8 s: 3u8)"), Value::U8(3));
    agrees(&source("f(2u8)"), Value::U8(1));
}

#[test]
fn indirect_defaults_run_once_in_label_order_after_written_operands() {
    let source =
        "fn gather takes {x: U8} labelled {z: U8 be 7u8 a: U8 be 2u8 b: U8 be 3u8}
          returns r: (List U8) do return [x a b z] endfn
        fn pick returns f: (Fn {U8 a: U8 b: U8 z: U8} (List U8)) do return gather endfn
        fn last returns r: U8 do return 9u8 endfn
        fn first returns r: U8 do return 1u8 endfn
        fn sample returns r: (List U8) do return ((pick) z = (last) (first)) endfn";
    let program = agrees(source, bytes(&[1, 2, 3, 9]));
    for quota in [1, UNBOUNDED] {
        let ran = crate::support::stepped(&program, quota);
        let visits = ran
            .visits
            .iter()
            .map(|v| v.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            visits,
            [
                "sample",
                "pick",
                "last",
                "first",
                "pick default a",
                "pick default b",
                "gather as a value",
                "gather"
            ]
        );
    }
}

#[test]
fn an_indirect_default_uses_the_selected_generic_descriptors() {
    agrees(
        &format!(
            "{ID}
        fn pick(T) takes {{x: T}} labelled {{f: (Fn {{T}} T) be id}} returns r: T do
          return (f x)
        endfn
        fn outer(U) takes {{x: U}} returns r: (List U) do
          let g: (Fn {{List(U) f: (Fn {{List(U)}} List(U))}} (List U)) be pick endlet
          return (g [x])
        endfn
        fn sample returns r: (List U8) do return (outer 7u8) endfn"
        ),
        bytes(&[7]),
    );
}

#[test]
fn an_early_return_drops_the_held_callee_and_skips_later_arguments() {
    let source = "fn stop returns r: (Option U8) do return (Option.none) endfn
        fn spin returns r: U8 do return (spin) endfn
        fn sample returns r: (Option U8) do
          let k be [3u8] endlet
          let f be lambda takes {x: U8 y: U8} labelled {z: U8 be 4u8} returns r: (Option U8) do
            let _ be k endlet
            return (Option.some value = x)
          endlambda endlet
          return (f z = 9u8 try (stop) (spin))
        endfn";
    agrees(
        source,
        Value::Variant {
            case: "none".to_owned(),
            fields: vec![],
        },
    );
}
