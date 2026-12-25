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
    Case, ConformanceOperation, Corpus, CorpusError, INTERPRET_BUDGET,
    InterpretHandler, ProfileHandler, Verdict, case_entry, corpus_root,
    observe_interpretation,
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
    let entry = case_entry(case).expect("the case names its entry");
    match interpret(source_id, &source, entry, INTERPRET_BUDGET)
        .expect("the entry names the root")
        .run
    {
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
    let entry = case_entry(case).expect("the case names its entry");
    let run = |text: &str| match interpret("main.vib", text, entry, INTERPRET_BUDGET)
        .expect("the entry names the root")
        .run
    {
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
    let outcome = interpret("main.vib", source, "@app.main.main", INTERPRET_BUDGET)
        .expect("the source declares main");
    assert!(
        matches!(outcome.run, Some(Ok(_))),
        "the source returns: {:?}",
        outcome.run
    );
    let origin = outcome
        .check
        .module_set()
        .zip(outcome.root)
        .and_then(|(set, root)| set.functions().get(root))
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
            turns: None,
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

/// 07 "Case operations and inputs": the case names its root with `entry`, and
/// that function is called, wherever it stands. Neither its position nor its
/// name has a part in the choice: a function declared after other functions
/// without parameters is entered when it is named, and a call enters the
/// function it names in every order.
#[test]
fn the_root_is_the_function_the_entry_names() {
    let result = |text: &str, entry: &str| match interpret(
        "main.vib",
        text,
        entry,
        INTERPRET_BUDGET,
    )
    .expect("the entry names the root")
    .run
    {
        Some(Ok(execution)) => execution.canonical,
        other => panic!("the source did not run to a result: {other:?}"),
    };
    let shown =
        |value: &str| format!("{{format: @value.v2 typeInfo: @u8 value: {value}}}");
    let main = "fn main returns r: U8 do\n  let {_ b} be {first() second()} endlet\n  return b\nendfn\n";
    let first = "fn first returns r: U8 do return 1u8 endfn\n";
    let second = "fn second returns r: U8 do return 2u8 endfn\n";
    for order in [
        format!("{first}{second}{main}"),
        format!("{first}{main}{second}"),
        format!("{second}{first}{main}"),
        format!("{main}{first}{second}"),
    ] {
        // `main` is entered, and its second call enters `second`.
        assert_eq!(result(&order, "@app.main.main"), shown("2u8"), "{order}");
        assert_eq!(result(&order, "@app.main.first"), shown("1u8"), "{order}");
        assert_eq!(result(&order, "@app.main.second"), shown("2u8"), "{order}");
    }

    // An accepted source whose function the entry does not name, or names
    // with a parameter, has no root.
    let takes = "fn first takes {x: U8} returns r: U8 do return 1u8 endfn\n\
                 fn main returns r: U8 do return first(7u8) endfn\n";
    assert_eq!(result(takes, "@app.main.main"), shown("1u8"));
    for entry in [
        "@app.main.first",
        "@app.main.absent",
        "@app.main",
        "@std.bool.Bool.not",
    ] {
        let error = interpret("main.vib", takes, entry, INTERPRET_BUDGET)
            .expect_err("the entry names no root");
        assert_eq!(error.entry(), entry);
    }
    let labelled = "fn first labelled {x: U8 be 1u8} returns r: U8 do return x endfn\n";
    assert!(
        interpret("main.vib", labelled, "@app.main.first", INTERPRET_BUDGET).is_err()
    );

    // A check that refutes the source reports the check alone, whatever the
    // entry names.
    let refuted = "fn main returns r: U8 do return true endfn\n";
    for entry in ["@app.main.main", "@app.main.absent"] {
        let outcome = interpret("main.vib", refuted, entry, INTERPRET_BUDGET)
            .expect("a refuted check is reported");
        assert!(outcome.check.has_errors(), "{entry}");
        assert!(outcome.run.is_none() && outcome.root.is_none(), "{entry}");
    }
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
    scratch_entry(id, source, "entry = '@app.main.main'\n", expect, result)
        .expect("the scratch corpus loads")
}

/// A corpus of one `interpret` case whose `inputs` end with `entry`, which
/// may be empty.
fn scratch_entry(
    id: &str,
    source: &str,
    entry: &str,
    expect: &str,
    result: Option<&str>,
) -> Result<Corpus, CorpusError> {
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
             {entry}\
             \n\
             [expect]\n\
             {expect}"
        ),
    );
    write(&base, &format!("{directory}/main.vib"), source);
    if let Some(result) = result {
        write(&base, &format!("{directory}/result.vibon"), result);
    }
    Corpus::discover(base.join("cases"))
}

fn only_case(corpus: &Corpus) -> &Case {
    let [case] = corpus.cases() else {
        panic!("the corpus has one case")
    };
    case
}

/// 07 "Case operations and inputs": the loader holds an `interpret` case's
/// `entry` to its source. A root declared after other functions without
/// parameters loads; a case without `entry`, or whose `entry` names no
/// function the source declares at its top level, or one with a parameter,
/// positional or labelled, is malformed, whatever the check of the source
/// finds.
#[test]
fn the_loader_holds_the_entry_to_the_source() {
    let source = "fn first returns r: U8 do return 1u8 endfn\n\
                  fn taking takes {x: U8} returns r: U8 do return x endfn\n\
                  fn labelling labelled {x: U8 be 1u8} returns r: U8 do return x endfn\n\
                  type Box case box endtype\n\
                  fn main returns r: U8 do return 2u8 endfn\n";
    let expect = "verdict = \"accepted\"\n";
    let loads = |id: &str, entry: &str| {
        scratch_entry(id, source, &format!("entry = '{entry}'\n"), expect, None)
    };
    loads("V2-RUNTIME-entry-later", "@app.main.main")
        .expect("a named later root loads");
    loads("V2-RUNTIME-entry-earlier", "@app.main.first")
        .expect("a named first root loads");
    let missing = scratch_entry("V2-RUNTIME-entry-missing", source, "", expect, None)
        .expect_err("a case without entry is malformed")
        .to_string();
    assert!(missing.contains("requires the `entry`"), "{missing}");
    for (id, entry, needle) in [
        (
            "V2-RUNTIME-entry-unknown",
            "@app.main.absent",
            "names no function",
        ),
        (
            "V2-RUNTIME-entry-type",
            "@app.main.Box",
            "names no function",
        ),
        (
            "V2-RUNTIME-entry-takes",
            "@app.main.taking",
            "with parameters",
        ),
        (
            "V2-RUNTIME-entry-labels",
            "@app.main.labelling",
            "with parameters",
        ),
    ] {
        let error = loads(id, entry)
            .expect_err("the entry is malformed")
            .to_string();
        assert!(error.contains(needle), "{entry}: {error}");
    }
    // A source the check refutes is held to its entry as written.
    let refuted = "fn main returns r: U8 do return true endfn\n";
    scratch_entry(
        "V2-RUNTIME-entry-refuted",
        refuted,
        "entry = '@app.main.main'\n",
        "verdict = \"refuted\"\n",
        None,
    )
    .expect("a refuted source with its entry loads");
    let error = scratch_entry(
        "V2-RUNTIME-entry-refuted-unknown",
        refuted,
        "entry = '@app.main.absent'\n",
        "verdict = \"refuted\"\n",
        None,
    )
    .expect_err("the entry is malformed")
    .to_string();
    assert!(error.contains("names no function"), "{error}");
}
