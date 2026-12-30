//! Plans lowered from checked sources against the reference interpreter: the
//! value, the ordinals, and the parents, at both scheduler quotas.

// The sources and the stepper's half, shared with the tests of `vibra-lower`.
#[path = "../../../vibra-lower/tests/support/plans.rs"]
mod support;
// The programs of the tail matrix, stepped by the tests of `vibra-lower`.
#[path = "../../../vibra-lower/tests/support/tails.rs"]
mod tails;

use support::{
    DEEP, POSITIONS, Refusing, checked, checked_modules, checked_test, deep,
    invocations, lowered, stepped,
};
use tails::{
    CALLEES, ENDINGS, OTHER_POSITIONS, TAIL_POSITIONS, after, dispatched, positioned,
    tried,
};
use vibra_interp::{MemoryBudget, run, run_entry, run_test_probing};
use vibra_ir::{CheckedProgram, Type, Value, value_document};
use vibra_nexus::UNBOUNDED;

/// The bytes of a `U8` or of a `List(U8)` as the interpreter writes them.
fn canonical(program: &CheckedProgram, bytes: &[u8]) -> String {
    let set = program.module_set();
    let Type::Proc(signature) = set.functions()[program.entry()].signature.type_info()
    else {
        panic!("the entry is a procedure")
    };
    let value = match (&signature.result, bytes) {
        (Type::List(_), _) => {
            Value::List(bytes.iter().copied().map(Value::U8).collect())
        }
        (_, [byte]) => Value::U8(*byte),
        _ => panic!("{bytes:?}"),
    };
    value_document(&value, &signature.result, set.types()).unwrap()
}

/// Runs `source` on both executors. The value is that of `sample` run as an
/// entry. The invocations are those of a test body that awaits it, the one
/// program whose invocations the interpreter reports.
fn agrees(name: &str, source: &str, result: &[u8]) -> Vec<(u64, Option<u64>)> {
    let (_capture, entry) = checked(source);
    let mut host = Refusing;
    let reference =
        run_entry(&entry, Vec::new(), 1, &mut host, MemoryBudget::DEFAULT).unwrap();
    assert_eq!(reference.canonical, canonical(&entry, result), "{name}");
    let program = lowered(&entry);
    for quota in [1, UNBOUNDED] {
        let run = stepped(&program, quota);
        assert_eq!(canonical(&entry, &run.bytes), reference.canonical, "{name}");
    }

    let test = checked_test(source);
    let probe = test
        .module_set()
        .functions()
        .iter()
        .position(|function| function.name == "app.core.probe")
        .unwrap();
    let (execution, reference) =
        run_test_probing(&test, MemoryBudget::DEFAULT, probe).unwrap();
    assert_eq!(execution.failure, None, "{name}");
    let reference = reference
        .iter()
        .map(|invocation| (invocation.ordinal, invocation.parent))
        .collect::<Vec<_>>();
    // The test body is invocation 1, and `sample` the first it awaits.
    assert_eq!(reference.first(), Some(&(2, Some(1))), "{name}");
    let program = lowered(&test);
    for quota in [1, UNBOUNDED] {
        assert!(
            invocations(&stepped(&program, quota)) == reference,
            "{name}, quota {quota}"
        );
    }
    reference
}

#[test]
fn lowered_positions_follow_the_reference() {
    for position in &POSITIONS {
        let reference = agrees(position.name, &position.source(), position.result);
        // One more invocation stands before each than when `sample` is the
        // entry, so the reference holds the numbers counted by hand as well.
        let counted = position
            .invocations
            .iter()
            .map(|(ordinal, parent)| (ordinal + 1, Some(parent + 1)));
        assert!(
            reference.iter().skip(1).copied().eq(counted),
            "{}: {reference:?}",
            position.name
        );
    }
}

#[test]
fn a_deep_tail_chain_follows_the_reference() {
    let reference = agrees("deep", &deep(), &[5]);
    // The body of `sample`, then one for each await of `spin`.
    assert_eq!(reference.len() as u64, DEEP + 1);
}

/// The most activations the interpreter holds in a run of `source` at
/// `depth`, whose result is its depth.
fn activations(name: &str, source: &str, depth: u32, awaits: bool) -> usize {
    let source = source.replace("DEPTH", &format!("{depth}i32"));
    let (_capture, entry) = checked(&source);
    let mut host = Refusing;
    let budget = MemoryBudget::DEFAULT;
    let ended = if awaits {
        run_entry(&entry, Vec::new(), 1, &mut host, budget)
    } else {
        run(&entry, budget)
    };
    let run = ended.unwrap_or_else(|error| panic!("{name}: {error:?}"));
    assert!(
        run.canonical.contains(&format!("value = {depth}i32")),
        "{name}: {}",
        run.canonical
    );
    run.instrumentation.max_activation_depth
}

/// `docs/spec/06-runtime.md`, "Tail calls": the reference keeps a few
/// activations in each tail position and for each callee, as the stepper and
/// the linked process do, and one activation per hop anywhere else.
fn reference_follows(awaits: bool) {
    let positions =
        TAIL_POSITIONS.map(|(name, body)| (name, positioned(body, "", awaits)));
    let callees = CALLEES.map(|(name, body)| (name, dispatched(body, awaits)));
    let endings = ENDINGS.map(|(name, _, last)| (name, after(last, awaits)));
    for (name, source) in positions.into_iter().chain(callees).chain(endings) {
        let peak = activations(name, &source, 2_000, awaits);
        assert!(peak <= 6, "{name}: {peak}");
    }
    let others = OTHER_POSITIONS
        .map(|(name, guard, body)| (name, positioned(body, guard, awaits)));
    for (name, source) in others
        .into_iter()
        .chain([("the operand of try", tried(awaits))])
    {
        let peak = activations(name, &source, 500, awaits);
        assert!(peak > 500, "{name}: {peak}");
    }
}

#[test]
fn the_reference_follows_the_tail_matrix_of_calls() {
    reference_follows(false);
}

#[test]
fn the_reference_follows_the_tail_matrix_of_awaits() {
    reference_follows(true);
}

/// The loop of the demo and of its division variant on the reference: the
/// callback of `app.core` and `count` of `app.ticks` replace each other, so a
/// thousand rounds hold what a hundred do.
#[test]
fn the_reference_keeps_the_rounds_of_the_demo_flat() {
    for id in [
        "V2-RUNTIME-demo-optional-granted",
        "V2-RUNTIME-demo-division",
    ] {
        let ticks = crate::support::workspace_root()
            .join("conformance/cases/RUNTIME")
            .join(id)
            .join("tree/src/app/ticks.vib");
        let ticks = std::fs::read_to_string(ticks).unwrap();
        let [few, demo] = [100, 1_000].map(|rounds| {
            let core = format!(
                "use @app.ticks enduse
                fn onward takes {{round: ticks.Round remaining: U64}} returns text: Str
                  do return ticks.count(round remaining) endfn
                fn sample returns text: Str
                  do return ticks.count(ticks.Round(run = onward) {rounds}u64) endfn"
            );
            let (_capture, entry) =
                checked_modules(&[("ticks", &ticks), ("core", &core)]);
            let run = run(&entry, MemoryBudget::DEFAULT).unwrap();
            assert!(run.canonical.contains("done"), "{}", run.canonical);
            run.instrumentation.max_activation_depth
        });
        assert_eq!(few, demo, "{id}");
    }
}
