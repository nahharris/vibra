//! `docs/spec/06-runtime.md`, "Module-value initialization": a module value
//! is initialized lazily, on its first read, and exactly once per execution.
//! A read through a function value, a closure or a labelled default is that
//! same first read. Capturing a value reads it when the capture is built;
//! a body that names the module value reads it only when the body runs.

use vibra_exec::{GlobalId, Program, Terminator, verified};
use vibra_ir::{Body, Type, Value, value_document};
use vibra_nexus::{Context, Outcome, UNBOUNDED, run};
use vibra_nexus_eval::Evaluator;
use vibra_workspace::{
    Expectations,
    eval::{EVAL_LIMITS, EvalOutcome, EvalRequest, eval},
};

use crate::generics::named;
use crate::source::compare;
use crate::support::{LIMIT, Refusing, checked, lowered};

fn list(items: &[u8]) -> Value {
    Value::List(items.iter().copied().map(Value::U8).collect())
}

fn function_index(program: &vibra_ir::CheckedProgram, name: &str) -> usize {
    program
        .module_set()
        .functions()
        .iter()
        .position(|function| function.name.ends_with(name))
        .unwrap_or_else(|| panic!("no {name}"))
}

fn reads_of(program: &vibra_ir::CheckedProgram, body: Body) -> Vec<usize> {
    let flow = program.module_set().flow();
    let facts = match body {
        Body::Global(index) => &flow.globals[index],
        Body::Function(index) => &flow.functions[index],
        Body::Closure(index) => &flow.closures[index].1,
    };
    facts.reads.iter().copied().collect()
}

fn global_reads(program: &Program) -> Vec<(String, GlobalId)> {
    program
        .functions
        .iter()
        .flat_map(|function| {
            function.blocks.iter().filter_map(|block| match block.term {
                Terminator::Global { global, .. } => {
                    Some((function.name.clone(), global))
                }
                _ => None,
            })
        })
        .collect()
}

/// Interprets `sample`, lowers it, and runs the stepper at both quotas.
/// After the result is released, live storage is what the module values keep.
fn observe(source: &str, expected: &Value) -> Program {
    let (capture, checked) = checked(source);
    let program = lowered(&checked);
    let code = Evaluator::from_verified(verified(&program).unwrap()).unwrap();
    let set = checked.module_set();
    let Type::Fn(sig) = set.functions()[checked.entry()].signature.type_info() else {
        panic!("{source}")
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
        panic!("{source}\n{outcome:?}")
    };
    assert_eq!(
        value,
        value_document(expected, &sig.result, set.types()).unwrap(),
        "{source}"
    );
    for quota in [1, UNBOUNDED] {
        let mut host = Refusing;
        let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
        code.start(&mut ctx).unwrap();
        loop {
            match run(&mut ctx, &code, quota) {
                Outcome::Completed => break,
                Outcome::Yielded => {}
                other => panic!("{source}\n{other:?}"),
            }
        }
        compare(&mut ctx, expected);
        let result = ctx.result();
        ctx.store().drop_cell(result).unwrap();
        assert_eq!(ctx.retained(), Ok(ctx.live_size()), "{source}");
        assert_eq!(ctx.depth(), 0, "{source}");
    }
    program
}

fn retained_of(source: &str, expected: &Value) -> u64 {
    let program = observe(source, expected);
    let code = Evaluator::from_verified(verified(&program).unwrap()).unwrap();
    let mut host = Refusing;
    let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
    code.start(&mut ctx).unwrap();
    loop {
        match run(&mut ctx, &code, UNBOUNDED) {
            Outcome::Completed => break,
            Outcome::Yielded => {}
            other => panic!("{source}\n{other:?}"),
        }
    }
    let result = ctx.result();
    ctx.store().drop_cell(result).unwrap();
    ctx.retained().unwrap()
}

/// Guide 43, work 1: `reachable` follows a function used as a value and a
/// closure the entry creates. A capture of a module value is a read of the
/// creator. A body that names the module value is a read of that body.
#[test]
fn reachable_follows_a_wrapper_and_a_closure_and_keeps_capture_apart_from_a_body_read()
{
    let deferred = "let shared: (List U8) be [1u8] endlet
        fn readShared returns r: (List U8) do return shared endfn
        fn sample returns r: U8 do
          let viaValue be readShared endlet
          let viaClosure be lambda returns r: (List U8) do return shared endlambda endlet
          return 1u8
        endfn";
    let (_, program) = checked(deferred);
    let sample = function_index(&program, ".sample");
    let read = function_index(&program, ".readShared");
    assert!(
        program.reachable().contains(&Body::Function(read)),
        "{:?}",
        program.reachable()
    );
    assert!(
        program
            .reachable()
            .iter()
            .any(|body| matches!(body, Body::Closure(_))),
        "{:?}",
        program.reachable()
    );
    assert!(
        program.reachable().contains(&Body::Global(0)),
        "{:?}",
        program.reachable()
    );
    assert_eq!(
        reads_of(&program, Body::Function(sample)),
        Vec::<usize>::new()
    );
    assert_eq!(reads_of(&program, Body::Function(read)), vec![0]);
    let closure = program
        .reachable()
        .into_iter()
        .find_map(|body| match body {
            Body::Closure(index) => Some(index),
            _ => None,
        })
        .unwrap();
    assert_eq!(reads_of(&program, Body::Closure(closure)), vec![0]);

    let captured = "let shared: (List U8) be [1u8] endlet
        fn sample returns r: U8 do
          let held be shared endlet
          let viaClosure be lambda returns r: (List U8) do return held endlambda endlet
          return 1u8
        endfn";
    let (_, program) = checked(captured);
    let sample = function_index(&program, ".sample");
    assert_eq!(reads_of(&program, Body::Function(sample)), vec![0]);
    let closure = program
        .module_set()
        .flow()
        .closures
        .iter()
        .position(|_| true)
        .unwrap();
    assert_eq!(
        reads_of(&program, Body::Closure(closure)),
        Vec::<usize>::new()
    );
}

/// Guide 43, work 2: a direct reader, a function value and a closure share
/// one initializer ID. Two reads initialize once.
#[test]
fn a_direct_reader_a_wrapper_and_a_closure_share_one_initializer() {
    let source = "let shared: (List U8) be [7u8] endlet
        fn readShared returns r: (List U8) do return shared endfn
        fn sample returns r: (List U8) do
          let first be shared endlet
          let viaValue be readShared endlet
          let viaClosure be lambda returns r: (List U8) do return shared endlambda endlet
          let second be (viaValue) endlet
          let third be (viaClosure) endlet
          let _ be first endlet
          let _ be second endlet
          return third
        endfn";
    let program = observe(source, &list(&[7]));
    assert_eq!(program.globals.len(), 1, "{program}");
    let reads = global_reads(&program);
    assert!(
        reads.iter().all(|(_, global)| *global == GlobalId(0)),
        "{reads:?}\n{program}"
    );
    assert!(reads.len() >= 3, "{reads:?}\n{program}");
    let sample = named(&program, "sample");
    assert!(
        sample.blocks.iter().any(|block| matches!(
            block.term,
            Terminator::Global {
                global: GlobalId(0),
                ..
            }
        )),
        "{program}"
    );
}

/// Capturing a module value initializes it when the closure is built.
/// Naming it in the body, or taking a function value whose body names it,
/// leaves it unread until that body runs.
#[test]
fn capturing_a_module_value_reads_it_before_the_closure_runs() {
    let deferred = "let shared: (List U8) be [1u8 2u8] endlet
        fn readShared returns r: (List U8) do return shared endfn
        fn sample returns r: U8 do
          let viaClosure be lambda returns r: (List U8) do return shared endlambda endlet
          let viaValue be readShared endlet
          let _ be viaClosure endlet
          let _ be viaValue endlet
          return 1u8
        endfn";
    assert_eq!(
        retained_of(deferred, &Value::U8(1)),
        0,
        "a deferred read stays unread"
    );

    let captured = "let shared: (List U8) be [1u8 2u8] endlet
        fn sample returns r: U8 do
          let held be shared endlet
          let viaClosure be lambda returns r: (List U8) do return held endlambda endlet
          let _ be viaClosure endlet
          return 1u8
        endfn";
    assert!(
        retained_of(captured, &Value::U8(1)) > 0,
        "capturing the value initializes it"
    );
}

/// Guide 43, work 3: after the readers and the result are released, live
/// storage is the module graph, counting a shared child once. A fresh
/// context starts empty.
#[test]
fn dropping_the_final_reader_retains_exactly_the_module_graph() {
    let source = "let shared: (List U8) be [1u8 2u8 3u8] endlet
        fn sample returns r: (List U8) do
          let viaClosure be lambda returns r: (List U8) do return shared endlambda endlet
          let first be shared endlet
          let second be (viaClosure) endlet
          let _ be first endlet
          return second
        endfn";
    let program = observe(source, &list(&[1, 2, 3]));
    let code = Evaluator::from_verified(verified(&program).unwrap()).unwrap();
    for quota in [1, UNBOUNDED] {
        let mut host = Refusing;
        let mut first = Context::new(LIMIT, code.globals(), &mut host);
        code.start(&mut first).unwrap();
        loop {
            match run(&mut first, &code, quota) {
                Outcome::Completed => break,
                Outcome::Yielded => {}
                other => panic!("{other:?}"),
            }
        }
        let result = first.result();
        first.store().drop_cell(result).unwrap();
        let kept = first.live_size();
        assert!(kept > 0);
        assert_eq!(first.retained(), Ok(kept));
        drop(first);

        let mut host = Refusing;
        let mut fresh = Context::new(LIMIT, code.globals(), &mut host);
        assert_eq!(fresh.live_size(), 0);
        assert_eq!(fresh.retained(), Ok(0));
        code.start(&mut fresh).unwrap();
        loop {
            match run(&mut fresh, &code, quota) {
                Outcome::Completed => break,
                Outcome::Yielded => {}
                other => panic!("{other:?}"),
            }
        }
        let result = fresh.result();
        fresh.store().drop_cell(result).unwrap();
        assert_eq!(fresh.retained(), Ok(fresh.live_size()));
        assert_eq!(fresh.live_size(), kept);
    }
}

/// A labelled default that names a module value holding a function reads
/// that value on the omitted path, and a later direct read reuses it.
#[test]
fn a_default_that_names_a_module_value_shares_the_initializer() {
    let source = "let inc: (Fn {U8} U8) be lambda takes {x: U8} returns r: U8 do
          return (U8.add x 1u8)
        endlambda endlet
        fn apply takes {v: U8} labelled {f: (Fn {U8} U8) be inc} returns r: U8 do
          return (f v)
        endfn
        fn sample returns r: U8 do
          let first be (apply 1u8) endlet
          return (inc first)
        endfn";
    let program = observe(source, &Value::U8(3));
    assert_eq!(program.globals.len(), 1, "{program}");
    let reads = global_reads(&program);
    assert!(reads.len() >= 2, "{reads:?}\n{program}");
    assert!(
        reads.iter().all(|(_, global)| *global == GlobalId(0)),
        "{reads:?}\n{program}"
    );
}
