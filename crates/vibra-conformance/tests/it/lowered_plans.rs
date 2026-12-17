//! Plans lowered from checked sources against the reference interpreter: the
//! value, the ordinals, and the parents, at both scheduler quotas.

// The sources and the stepper's half, shared with the tests of `vibra-lower`.
#[path = "../../../vibra-lower/tests/support/plans.rs"]
mod support;

use support::{
    DEEP, POSITIONS, Refusing, checked, checked_test, deep, invocations, lowered,
    stepped,
};
use vibra_interp::{MemoryBudget, run_entry, run_test_probing};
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
