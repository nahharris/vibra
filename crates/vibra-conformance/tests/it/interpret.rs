//! The `interpret` cases of the committed corpus, observed beyond their
//! results.
//!
//! `docs/spec/05-tooling.md`, "One source alone", checks an `interpret`
//! source as a one-module workspace with the embedded standard library, so
//! every such module set holds the functions of `@std.bool`. The check is
//! the one `interpret` runs before it executes the entry.
//! `docs/spec/06-runtime.md`, "Tail calls", requires a call in tail position
//! to replace its caller's activation, so the tail case runs at depth one.

use vibra_conformance::differential::{
    Executor, Observation, Quota, compare_observation,
};
use vibra_conformance::{
    Case, ConformanceOperation, Corpus, INTERPRET_BUDGET, InterpretHandler,
    ProfileHandler, Verdict, corpus_root, observe_interpretation,
};
use vibra_diagnostics::Level;
use vibra_interp::{Execution, RuntimeError};
use vibra_ir::{SourceOrigin, Trap};
use vibra_types::{check_source, interpret};

use crate::support::{rules, scratch_directory, write};

fn interpret_cases() -> Vec<Case> {
    let corpus = Corpus::discover(corpus_root()).expect("the corpus loads");
    corpus
        .cases()
        .iter()
        .filter(|case| case.manifest().operation == ConformanceOperation::Interpret)
        .cloned()
        .collect()
}

fn execution(id: &str) -> Execution {
    let cases = interpret_cases();
    let case = cases
        .iter()
        .find(|case| case.manifest().id == id)
        .unwrap_or_else(|| panic!("the corpus has `{id}`"));
    let source_id = case
        .manifest()
        .inputs
        .source
        .as_deref()
        .expect("one source");
    let source = case.read_file(source_id).expect("the source reads");
    match interpret(source_id, &source, INTERPRET_BUDGET).run {
        Some(Ok(execution)) => execution,
        other => panic!("`{id}` did not run to a result: {other:?}"),
    }
}

#[test]
fn every_interpret_module_set_holds_the_functions_of_std_bool() {
    let cases = interpret_cases();
    assert!(!cases.is_empty(), "the corpus has interpret cases");
    let holds = |case: &Case| {
        let id = &case.manifest().id;
        let source_id = case
            .manifest()
            .inputs
            .source
            .as_deref()
            .expect("one source");
        let source = case.read_file(source_id).expect("the source reads");
        let check = check_source(source_id, &source);
        assert!(check.module_set().is_some(), "`{id}` has a module set");
        for member in ["not", "and", "or", "xor"] {
            let name = format!("std.bool.Bool.{member}");
            assert!(
                check
                    .functions()
                    .iter()
                    .any(|(function, _)| *function == name),
                "the module set of `{id}` lacks `{name}`"
            );
        }
    };
    // The checks are independent: they run on as many threads as the host
    // has, each over its share of the cases.
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let share = cases.len().div_ceil(threads);
    std::thread::scope(|scope| {
        for chunk in cases.chunks(share) {
            scope.spawn(move || chunk.iter().for_each(holds));
        }
    });
}

/// `main` returns `count(100000i32 0i32)` and `count` returns a call to
/// itself until `n` is zero: one transfer from `main` and one for each of
/// the 100000 steps, all at the depth of one activation.
#[test]
fn the_tail_loop_runs_at_depth_one() {
    let run = execution("V2-RUNTIME-tail-loop");
    assert_eq!(run.instrumentation.max_activation_depth, 1);
    assert_eq!(run.instrumentation.tail_transfer_count, 100_001);
}

/// `main` transfers to `even`; each of the 100000 steps transfers between
/// `even` and `odd` through the functions their record argument holds.
#[test]
fn the_tail_call_through_a_field_runs_at_depth_one() {
    let run = execution("V2-RUNTIME-tail-through-value");
    assert_eq!(run.instrumentation.max_activation_depth, 1);
    assert_eq!(run.instrumentation.tail_transfer_count, 100_001);
}

/// `main` transfers to its closure, which transfers to itself through the
/// record parameter that holds it for each of the 100000 steps.
#[test]
fn the_tail_call_through_a_closure_runs_at_depth_one() {
    let run = execution("V2-RUNTIME-tail-through-closure");
    assert_eq!(run.instrumentation.max_activation_depth, 1);
    assert_eq!(run.instrumentation.tail_transfer_count, 100_001);
}

/// `main` transfers to `sum(100000i32)`, which nests 100000 non-tail calls
/// down to `sum(0i32)`: 100001 activations alive at once.
#[test]
fn the_non_tail_recursion_keeps_one_activation_per_call() {
    let run = execution("V2-RUNTIME-non-tail-depth");
    assert_eq!(run.instrumentation.max_activation_depth, 100_001);
    assert_eq!(run.instrumentation.tail_transfer_count, 1);
}

/// `docs/spec/02-type-system.md`, "Bare guards": a bare `where` is an
/// obligation discharged where the value is made, with no run-time check. A
/// value that crosses an interface value is not checked again: the run of
/// `V2-CONTRACT-ingress-interface-value` takes the same reductions as the same
/// source with its `where` section written as spaces.
#[test]
fn a_value_through_an_interface_value_is_not_checked_again() {
    let id = "V2-CONTRACT-ingress-interface-value";
    let cases = interpret_cases();
    let case = cases
        .iter()
        .find(|case| case.manifest().id == id)
        .expect("the corpus has the case");
    let source = case.read_file("main.vib").expect("the source reads");
    let section = "where isPositive ";
    let plain = source.replacen(section, &" ".repeat(section.len()), 1);
    assert_ne!(source, plain);
    let run = |text: &str| match interpret("main.vib", text, INTERPRET_BUDGET).run {
        Some(Ok(execution)) => execution,
        other => panic!("the source did not run to a result: {other:?}"),
    };
    let guarded = run(&source);
    let unguarded = run(&plain);
    assert_eq!(
        guarded.instrumentation.reduction_count,
        unguarded.instrumentation.reduction_count
    );
    assert_eq!(guarded.canonical, unguarded.canonical);
}

/// 07 "Case operations and inputs": an `interpret` run that ends in a trap
/// is `unknown`, and the case observes the trap's diagnostic by its code,
/// its level and its origin, and no result. Supported source does not trap,
/// so the ending is the interpreter's `RuntimeError::Trap` of a checked
/// source.
#[test]
fn an_interpret_run_that_traps_is_unknown_with_the_trap_diagnostic() {
    let source = "fn main returns r: U8 do return 7u8 endfn\n";
    let outcome = interpret("main.vib", source, INTERPRET_BUDGET);
    assert!(
        matches!(outcome.run, Some(Ok(_))),
        "the source returns: {:?}",
        outcome.run
    );
    let origin = outcome
        .check
        .module_set()
        .zip(outcome.check.entry())
        .and_then(|(set, entry)| set.functions().get(entry))
        .map(|function| function.origin.clone())
        .expect("the root");
    for (trap, origin) in [
        (Trap::InvalidHostValue, Some(origin.clone())),
        (Trap::InvalidCheckedProgram, None),
    ] {
        let mut trapped = outcome.clone();
        trapped.run = Some(Err(RuntimeError::Trap {
            trap,
            origin: origin.clone(),
            message: "the run trapped".to_owned(),
        }));
        let observation = observe_interpretation(&trapped).expect("a trap is observed");
        assert_eq!(observation.verdict, Verdict::Unknown, "{trap:?}");
        assert_eq!(observation.host_event, None, "{trap:?}");
        assert_eq!(observation.result, None, "{trap:?}");
        let diagnostic = observation
            .diagnostics
            .last()
            .unwrap_or_else(|| panic!("{trap:?}: a trap diagnostic"));
        assert_eq!(diagnostic.code(), trap_code(trap), "{trap:?}");
        assert_eq!(diagnostic.level(), Level::Error, "{trap:?}");
        assert_eq!(
            diagnostic.source_id(),
            origin.as_ref().map(SourceOrigin::source_id),
            "{trap:?}"
        );
        assert_eq!(
            diagnostic.primary_span(),
            origin
                .as_ref()
                .map_or(vibra_diagnostics::ByteSpan::empty_at(0), SourceOrigin::span),
            "{trap:?}"
        );

        let corpus = scratch_interpret(
            "V2-RUNTIME-interpret-trap-expects-result",
            source,
            "verdict = \"accepted\"\nresult = \"result.vibon\"\n",
            Some("{format: @value.v2 typeInfo: @u8 value: 7u8}\n"),
        );
        let compared = Observation {
            verdict: observation.verdict,
            host_event: observation.host_event,
            diagnostics: Some(observation.diagnostics.clone()),
            document: observation.result.clone(),
            dispatches: None,
            process: None,
        };
        let mismatch = compare_observation(
            only_case(&corpus),
            Executor::Interpreter,
            Quota::Unbounded,
            &compared,
        )
        .expect("the run compares")
        .expect("the run differs");
        assert_eq!(mismatch.difference.path, "verdict", "{trap:?}");
    }

    let corpus = scratch_interpret(
        "V2-RUNTIME-interpret-trap-handler",
        source,
        "verdict = \"accepted\"\nresult = \"result.vibon\"\n",
        Some("{format: @value.v2 typeInfo: @u8 value: 7u8}\n"),
    );
    let case = only_case(&corpus);
    let observed = InterpretHandler
        .run(case)
        .expect("the returning source is observed");
    assert_eq!(observed.verdict, Verdict::Accepted);
}

/// 07 "Case operations and inputs": the first function with no parameters is
/// called. Its name has no part in the choice, so a function named `main` is
/// entered only when no function without parameters precedes it. A function
/// that takes a parameter is never the root, wherever it stands, and a call
/// enters the function it names in every order.
#[test]
fn the_root_is_the_first_function_without_parameters() {
    let result = |text: &str| match interpret("main.vib", text, INTERPRET_BUDGET).run {
        Some(Ok(execution)) => execution.canonical,
        other => panic!("the source did not run to a result: {other:?}"),
    };
    let shown =
        |value: &str| format!("{{format: @value.v2 typeInfo: @u8 value: {value}}}");
    let main = "fn main returns r: U8 do\n  let {_ b} be {first() second()} endlet\n  return b\nendfn\n";
    let first = "fn first returns r: U8 do return 1u8 endfn\n";
    let second = "fn second returns r: U8 do return 2u8 endfn\n";
    // `first` is the root: `main` is never entered.
    assert_eq!(result(&format!("{first}{second}{main}")), shown("1u8"));
    assert_eq!(result(&format!("{first}{main}{second}")), shown("1u8"));
    // `second` is the root.
    assert_eq!(result(&format!("{second}{first}{main}")), shown("2u8"));
    // `main` is the root, and its second call enters `second`.
    assert_eq!(result(&format!("{main}{first}{second}")), shown("2u8"));

    // Callees that take a parameter precede `main` and are not roots: `main`
    // is called, and each call enters the function it names.
    let takes = "fn first takes {x: U8} returns r: U8 do return 1u8 endfn\n\
                 fn second takes {x: U8} returns r: U8 do return 2u8 endfn\n\
                 fn main returns r: U8 do\n  let {a b} be {first(7u8) second(7u8)} endlet\n  return ";
    assert_eq!(result(&format!("{takes}a\nendfn\n")), shown("1u8"));
    assert_eq!(result(&format!("{takes}b\nendfn\n")), shown("2u8"));
}

fn trap_code(trap: Trap) -> vibra_diagnostics::DiagnosticCode {
    trap.code()
}

fn scratch_interpret(
    id: &str,
    source: &str,
    expect: &str,
    result: Option<&str>,
) -> Corpus {
    let base = scratch_directory(id);
    write(&base, "rules.tsv", &rules(&[(id, "active")]));
    let directory = format!("cases/RUNTIME/{id}");
    write(
        &base,
        &format!("{directory}/case.toml"),
        &format!(
            "id = \"{id}\"\n\
             rule = \"{id}\"\n\
             profile = \"interpreterV2\"\n\
             operation = \"interpret\"\n\
             description = \"07-diagnostics-and-conformance.md#case-operations-and-inputs\"\n\
             \n\
             [inputs]\n\
             source = \"main.vib\"\n\
             \n\
             [expect]\n\
             {expect}"
        ),
    );
    write(&base, &format!("{directory}/main.vib"), source);
    if let Some(result) = result {
        write(&base, &format!("{directory}/result.vibon"), result);
    }
    Corpus::discover(base.join("cases")).expect("the scratch corpus loads")
}

fn only_case(corpus: &Corpus) -> &Case {
    let [case] = corpus.cases() else {
        panic!("the corpus has one case")
    };
    case
}
