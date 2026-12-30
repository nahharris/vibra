//! `docs/spec/02-type-system.md`, "Generics": a generic anonymous callable
//! bound by `let` stays generic, and each use instantiates it.
//! `docs/spec/06-runtime.md`, "Generic instantiation": a closure keeps the
//! type arguments of the activation that created it, and a generic anonymous
//! callable adds its own.
//!
//! The checked IR has no generic closure: each use of a generic anonymous
//! callable is a closure whose own type parameters are already replaced by
//! the type arguments of that use, written in the positions of its creator.
//! So the two substitutions stay apart by construction: the creator's
//! descriptors are captures, read from the environment, and a type argument
//! of the use is a type of the body, closed or open in the creator alone.

use vibra_exec::{FuncId, Function, Inst, Program, Slot};
use vibra_ir::arena::FUNCTION_HEADER;
use vibra_ir::{Type, Value};
use vibra_nexus::types::interned_bytes;

use crate::generics::{descriptors, interned, named, resolved};
use crate::source::agrees;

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

/// The function values `function` builds, in block order: the body each
/// names and its captures.
fn values(function: &Function) -> Vec<(FuncId, Vec<Slot>)> {
    insts(function)
        .filter_map(|inst| match inst {
            Inst::Function {
                function, captures, ..
            } => Some((*function, captures.clone())),
            _ => None,
        })
        .collect()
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

/// The types of the descriptors `function` writes, in block order: a closed
/// one as it is, an instantiated one as its open node.
fn written(program: &Program, function: &Function) -> Vec<String> {
    descriptors(function)
        .into_iter()
        .map(|inst| match inst {
            Inst::Type { ty, .. } | Inst::Instantiate { ty, .. } => {
                resolved(program, *ty).to_string()
            }
            _ => unreachable!(),
        })
        .collect()
}

/// Guide 26, "two uses": one generic anonymous callable bound by `let` and
/// used at `Str`, at `U8` and at `List(U8)`. Each use is a closure over a
/// body of its own that takes the operand alone: the type argument of the
/// use is no parameter and no capture, and the body writes its descriptor as
/// a closed type.
#[test]
fn each_use_of_a_generic_anonymous_callable_is_a_closure_at_its_type_arguments() {
    let source = format!(
        "{WRAP}
        fn sample returns r: (List (List U8)) do
          let one be lambda(T) takes {{x: T}} returns r: (List T) do
            return (wrap x)
          endlambda endlet
          let _ be (one \"a\") endlet
          return (one (one 7u8))
        endfn"
    );
    let program = agrees(&source, list(vec![bytes(&[7])]));
    let uses = values(named(&program, "sample"));
    assert_eq!(uses.len(), 3, "{program}");
    let mut at = Vec::new();
    for (id, captures) in &uses {
        assert!(captures.is_empty(), "{program}");
        let closure = body(&program, *id);
        assert_eq!(closure.params, 1, "{program}");
        assert!(reads(closure).is_empty(), "{program}");
        let [inst] = descriptors(closure)[..] else {
            panic!("{program}")
        };
        assert!(matches!(inst, Inst::Type { .. }), "{program}");
        at.extend(written(&program, closure));
    }
    at.sort_unstable();
    assert_eq!(at, ["List(U8)", "Str", "U8"], "{program}");
    let mut bodies = uses.iter().map(|(id, _)| *id).collect::<Vec<_>>();
    bodies.sort_unstable();
    bodies.dedup();
    assert_eq!(bodies.len(), 3, "one body for each use\n{program}");
    assert_eq!(interned(&program), 0);
}

/// Guide 26, the creator's and the call's substitutions apart: a generic
/// anonymous callable made in a generic function and used at the creator's
/// own parameter, at a type built around it, and at a closed type. The
/// creator's descriptor is a capture of each closure. The use at `T` passes
/// the capture on, the use at `List(T)` instantiates over it, and the use at
/// `U8` never reads it. The creator runs at two types.
#[test]
fn a_use_at_the_creators_parameter_reads_the_creators_descriptor() {
    let source = format!(
        "{WRAP}
        fn make(T) takes {{x: T}} returns r: (List (List T)) do
          let one be lambda(U) takes {{y: U}} returns r: (List U) do
            return (wrap y)
          endlambda endlet
          let _ be (one 1u8) endlet
          return (one (one x))
        endfn
        fn sample returns r: (List (List U8)) do
          let _ be (make \"a\") endlet
          return (make 7u8)
        endfn"
    );
    let program = agrees(&source, list(vec![bytes(&[7])]));
    let make = named(&program, "make");
    let uses = values(make);
    assert_eq!(uses.len(), 3, "{program}");
    let mut shapes = Vec::new();
    for (id, captures) in &uses {
        // No value is captured: the one capture is the descriptor of `T`,
        // the creator's slot 0.
        let [capture] = captures[..] else {
            panic!("{program}")
        };
        let copied = insts(make).any(
            |inst| matches!(inst, Inst::Copy { dst, src: Slot(0) } if *dst == capture),
        );
        assert!(copied, "{program}");
        let closure = body(&program, *id);
        assert_eq!((closure.params, closure.env), (1, true), "{program}");
        shapes.push((written(&program, closure), reads(closure)));
    }
    shapes.sort();
    let descriptor = FUNCTION_HEADER;
    assert_eq!(
        shapes,
        [
            // At `T`: the capture is the descriptor `wrap` takes.
            (vec![], vec![descriptor]),
            // At `List(T)`: the open node over the capture.
            (
                vec![Type::List(Box::new(Type::Binder(0))).to_string()],
                vec![descriptor]
            ),
            // At `U8`: closed, and the environment is not read.
            (vec!["U8".to_owned()], vec![]),
        ],
        "{program}"
    );
    // `List(Str)` and `List(U8)`, once each: the program holds neither.
    assert_eq!(interned(&program), 2 * interned_bytes(1));
}

/// Guide 26, "shadowed type parameters": two anonymous callables that each
/// declare a `T`, the second using the first at its own `T` and at a type
/// built around it, inside a function that has a parameter of its own. The
/// `T` of a use of `inner` is the type the use names, never the `T` of the
/// callable around it.
#[test]
fn a_type_parameter_named_as_another_callables_is_its_own() {
    let source = format!(
        "{WRAP}
        fn make(V) takes {{v: V}} returns r: (List (List (List V))) do
          let inner be lambda(T) takes {{x: T}} returns r: (List T) do
            return (wrap x)
          endlambda endlet
          let outer be lambda(T) takes {{x: T}} returns r: (List (List T)) do
            return (inner (inner x))
          endlambda endlet
          let _ be (outer 1u8) endlet
          return (outer [v])
        endfn
        fn sample returns r: (List (List (List U8))) do
          let _ be (make \"a\") endlet
          return (make 7u8)
        endfn"
    );
    let program = agrees(&source, list(vec![list(vec![bytes(&[7])])]));
    let make = named(&program, "make");
    let uses = values(make);
    assert_eq!(uses.len(), 2, "the two uses of `outer`\n{program}");
    let mut inner = Vec::new();
    for (id, _) in &uses {
        let outer = body(&program, *id);
        let made = values(outer);
        assert_eq!(made.len(), 2, "the two uses of `inner`\n{program}");
        let mut at = Vec::new();
        for (id, _) in &made {
            at.extend(written(&program, body(&program, *id)));
        }
        at.sort_unstable();
        inner.push(at);
    }
    inner.sort();
    let open = |depth: usize| {
        let mut ty = Type::Binder(0);
        for _ in 0..depth {
            ty = Type::List(Box::new(ty));
        }
        ty.to_string()
    };
    assert_eq!(
        inner,
        [
            // In `outer` at `List(V)`: `inner` at `List(V)` and at
            // `List(List(V))`.
            vec![open(1), open(2)],
            // In `outer` at `U8`: `inner` at `U8` and at `List(U8)`.
            vec!["List(U8)".to_owned(), "U8".to_owned()],
        ],
        "{program}"
    );
}

/// Guide 26, a type argument no operand fixes: the expected type of the
/// application gives it, and the body writes the descriptor of that type.
#[test]
fn a_type_argument_no_operand_fixes_comes_from_the_expected_type() {
    let source = format!(
        "{WRAP}
        fn sample returns r: (List (List U8)) do
          let empty be lambda(T) returns r: (List T) do return [] endlambda endlet
          let none: (List Str) be (empty) endlet
          let some: (List U8) be (empty) endlet
          return (wrap some)
        endfn"
    );
    let program = agrees(&source, list(vec![bytes(&[])]));
    let uses = values(named(&program, "sample"));
    assert_eq!(uses.len(), 2, "{program}");
    for (id, captures) in &uses {
        assert!(captures.is_empty(), "{program}");
        assert_eq!(body(&program, *id).params, 0, "{program}");
    }
}
