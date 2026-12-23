//! The test root: a `workspaceTest` case on the stepper and in a linked
//! harness, observed as the `@testRun.v2` document of the runner.
//!
//! `docs/roadmap/v0.0.3/m1/README.md`, "Harness roots and private
//! observation", `docs/spec/04-programs-and-packages.md`, "Tests" and
//! "Assertions", `docs/spec/06-runtime.md`, "Test assertions", and
//! `docs/spec/07-diagnostics-and-conformance.md`, "Differential execution".
//! The documents here are written by hand, in the canonical form of the
//! encoder, and never taken from a run; the one value read from the tree is
//! its revision, which chapter 04 states as a function of the snapshot.

use std::path::PathBuf;

use vibra_build::{
    ArchiveProfile, BuildOptions, Toolchain, archive, build_root_program, native_target,
};
use vibra_conformance::differential::{
    self, Executables, Executor, Judged, Observed, Quota, judge, native_root_frame,
};
use vibra_conformance::process::DEFAULT_DEADLINE;
use vibra_conformance::root::{Rendering, RootError, stepper_test_frame};
use vibra_conformance::test_root::{executed, plan};
use vibra_conformance::{Case, Corpus, HandlerError, INTERPRET_BUDGET, corpus_root};
use vibra_diagnostics::ByteSpan;
use vibra_exec::{
    Block, FuncId, Function, Inst, ObjectKind, OriginId, Program, ScalarClass, Slot,
    Terminator, verified,
};
use vibra_host::root_data::{
    Frame, RootKind, RootRecord, TestEnding, decode_frame, encode_frame,
};
use vibra_interp::MemoryBudget;
use vibra_ir::arena::tree::{Node, Tree};
use vibra_ir::external::CompilerIntrinsic;
use vibra_ir::{SourceOrigin, Trap};
use vibra_lower::{equality_observes, equality_types, form, test_uses};
use vibra_nexus::UNBOUNDED;
use vibra_nexus_eval::Evaluator;
use vibra_workspace::{
    Discovery, Expectations, Mode, RealTree, SourceSnapshot, run_tests_with,
    workspace_revision,
};

use crate::support::{rules, scratch_directory, write};

const PROJECT: &str = "{format: @project.v2 package: {name: \"hello\" version: \"0.1.0\"} targets: [{name: @app kind: @lib root: \"src/app\"}] dependencies: [:]}";
const BOOL_TYPE: &str = "{kind: @declared path: @std.bool.Bool seed: \"sha256:4268661a9b49c6b0bb8e217b87210f192a927e613ae076c3286270365f3334c7\" arguments: []}";
#[test]
fn world_fixtures_and_conflict_are_isolated() {
    let corpus = Corpus::discover(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases"),
    )
    .unwrap();
    let case = corpus
        .cases()
        .iter()
        .find(|c| c.manifest().id == "V2-RUNTIME-test-world-fixtures")
        .unwrap();
    matched_everywhere(case, "world_fixtures");
}

#[test]
fn world_output_is_local_and_the_write_is_submitted_once() {
    let source = r#"use @std.assert enduse

use @std.test.TestWorld enduse

use @std.io.StdoutText enduse

test "writes"
  takes {world: TestWorld}
  performs {TestWorld StdoutText}
  do
    let {stdoutText: out} be await TestWorld.streams(world stdin: "a") endlet
    let _ be await StdoutText.write(out "x") endlet
    let {stdout: bytes} be await TestWorld.output(world) endlet
    assert.equal(1u64 Bytes.length(bytes))
endtest

test "fresh"
  takes {world: TestWorld}
  performs {TestWorld}
  do
    let {stdout: bytes} be await TestWorld.output(world) endlet
    assert.equal(0u64 Bytes.length(bytes))
endtest
"#;
    let corpus = scratch(
        "V2-PROJECT-test-world-output",
        source,
        &[("writes", Item::Passed), ("fresh", Item::Passed)],
        "@command.ok",
    );
    let case = only(&corpus);
    let directory = scratch_directory("world-output");
    let executables = Executables::new(directory.clone()).without_cache();
    for executor in [Executor::Stepper, Executor::Native] {
        if executor == Executor::Native && native_target().is_err() {
            continue;
        }
        for &quota in Quota::ALL {
            let observed =
                differential::observe(case, executor, quota, &executables).unwrap();
            let Observed::Observation(result) = observed else {
                panic!("{observed:?}")
            };
            let document = result.document.unwrap();
            assert_eq!(document.matches("@test.passed").count(), 2, "{document}");
            assert_eq!(
                document.matches("op: \"io.stdoutText\"").count(),
                1,
                "{document}"
            );
            assert!(
                document.contains("invocation: 3u64 parent: 1u64"),
                "{document}"
            );
            assert!(
                document.contains("issuedBy: {kind: @testWorld}"),
                "{document}"
            );
        }
    }
    drop(executables);
    std::fs::remove_dir_all(directory).unwrap();
}

/// The one test file of a scratch case.
const TESTS: &str = "tests/t.vib";

/// `text` as a canonical string: in quotes, with a quote and a backslash
/// escaped. The texts here hold no other character that is escaped.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The canonical text of the `Bool` whose case is `case`.
fn bool_text(case: &str) -> String {
    format!("{{kind: @enum typeInfo: {BOOL_TYPE} variant: @{case}}}")
}

/// What one test of a hand-written run says.
enum Item<'a> {
    Passed,
    Unobservable(&'a str),
    /// A false `assert.true` or `assert.false`: the row and its call.
    Failed(&'a str, &'a str),
    /// A false `assert.equal`: its call, expected then actual.
    Unequal(&'a str, String, String),
}

/// A scratch corpus of one `workspaceTest` case `id` whose one test file is
/// `source`, and whose `@testRun.v2` is written by hand from `items`: each
/// test's name and what it says, with the suite result `result`.
fn scratch(id: &str, source: &str, items: &[(&str, Item<'_>)], result: &str) -> Corpus {
    // A failed assertion refutes the suite (chapter 05, `"TestItem`").
    let verdict = if result == "@command.testFailed" {
        "refuted"
    } else {
        "accepted"
    };
    let base = scratch_directory(id);
    write(&base, "rules.tsv", &rules(&[(id, "active")]));
    let directory = format!("cases/PROJECT/{id}");
    write(
        &base,
        &format!("{directory}/case.toml"),
        &format!(
            "id = \"{id}\"\n\
             rule = \"{id}\"\n\
             profile = \"interpreterV2\"\n\
             operation = \"workspaceTest\"\n\
             description = \"04-programs-and-packages.md#tests\"\n\
             \n\
             [inputs]\n\
             tree = \"tree\"\n\
             project = \"tree/project.vibon\"\n\
             \n\
             [expect]\n\
             verdict = \"{verdict}\"\n\
             testRun = \"test-run.vibon\"\n"
        ),
    );
    write(&base, &format!("{directory}/tree/project.vibon"), PROJECT);
    write(
        &base,
        &format!("{directory}/tree/src/app/main.vib"),
        "fn one returns r: U8 do return 1u8 endfn\n",
    );
    write(&base, &format!("{directory}/tree/{TESTS}"), source);
    // The document needs the revision of the tree it describes, so it is
    // written once the tree is.
    write(&base, &format!("{directory}/test-run.vibon"), "{}\n");
    let corpus =
        Corpus::discover(base.join("cases")).expect("the scratch corpus loads");
    let revision = revision(only(&corpus));
    let trace = format!(
        "{{format: @auditTrace.v2 revision: \"{revision}\" drivers: [{{provider: \
         @hostWorld.v2 version: \"0.0.2\"}}] policies: [:] redaction: @none events: []}}"
    );
    let span = |call: &str| {
        let start = source.find(call).unwrap_or_else(|| panic!("`{call}`"));
        assert_eq!(source.matches(call).count(), 1, "`{call}` once");
        format!(
            "primarySpan: {{sourceId: \"{TESTS}\" start: {start}u64 end: {}u64}}",
            start + call.len()
        )
    };
    let tests: Vec<String> = items
        .iter()
        .map(|(name, item)| {
            let name = format!("@tests.t.{}", quoted(name));
            match item {
                Item::Unobservable(call) => format!(
                    "    {{name: {name} result: @test.assertionFailed failure: {{kind: \
                     @observation assertion: \"assert.equal\" {} observationError: \
                     {{code: @tool.unsupportedValue typeInfo: @any}}}} auditTrace: {trace}}}",
                    span(call)
                ),
                Item::Passed => {
                    format!("    {{name: {name} result: @test.passed auditTrace: {trace}}}")
                }
                Item::Failed(row, call) => format!(
                    "    {{name: {name} result: @test.assertionFailed failure: {{kind: \
                     @assertion assertion: \"{row}\" {}}} auditTrace: {trace}}}",
                    span(call)
                ),
                Item::Unequal(call, expected, actual) => format!(
                    "    {{name: {name} result: @test.assertionFailed failure: {{kind: \
                     @assertion assertion: \"assert.equal\" expected: {} actual: {} {}}} \
                     auditTrace: {trace}}}",
                    quoted(expected),
                    quoted(actual),
                    span(call)
                ),
            }
        })
        .collect();
    let document = format!(
        "{{\n  format: @testRun.v2\n  result: {result}\n  tests: [\n{}\n  ]\n}}\n",
        tests.join("\n")
    );
    write(&base, &format!("{directory}/test-run.vibon"), &document);
    Corpus::discover(base.join("cases")).expect("the scratch corpus loads")
}

/// The tree of `case`, captured as the runner captures it.
fn snapshot(case: &Case) -> SourceSnapshot {
    let tree = case
        .tree_directory()
        .expect("the tree is named")
        .expect("the case has a tree");
    let captured = SourceSnapshot::capture(
        &RealTree::new(),
        &tree,
        Discovery::Exact,
        Mode::Shared,
    );
    if let Some(hold) = captured.hold {
        hold.release();
    }
    captured.snapshot.expect("the snapshot is captured")
}

/// The revision of the tree of `case`.
fn revision(case: &Case) -> String {
    workspace_revision(&snapshot(case).revision_records()).expect("a revision")
}

fn only(corpus: &Corpus) -> &Case {
    let [case] = corpus.cases() else {
        panic!("the corpus has one case")
    };
    case
}

/// What an executor of this process answers for `case`.
fn observe(
    case: &Case,
    executor: Executor,
    quota: Quota,
) -> Result<Observed, HandlerError> {
    let none = Executables::new(PathBuf::new());
    differential::observe(case, executor, quota, &none)
}

/// Every executor this host has matches `case`: the interpreter, the stepper
/// at both quotas and, with a native target, the linked harness at both.
fn matched_everywhere(case: &Case, name: &str) {
    for executor in [Executor::Interpreter, Executor::Stepper] {
        let judged = judge(case, executor, observe);
        assert!(matches!(judged, Judged::Matched), "{executor}: {judged:?}");
    }
    if let Err(reason) = native_target() {
        return crate::differential::not_run(name, reason);
    }
    let directory = scratch_directory(&format!("{name}-native"));
    let executables = Executables::new(directory.clone()).without_cache();
    let judged = judge(case, Executor::Native, |case, executor, quota| {
        differential::observe(case, executor, quota, &executables)
    });
    assert!(matches!(judged, Judged::Matched), "native: {judged:?}");
    // One executable, run once at each quota.
    assert_eq!((executables.builds(), executables.runs()), (1, 2));
    drop(executables);
    std::fs::remove_dir_all(&directory).expect("the executable is removed");
}

/// The reason the stepper and the linked harness give for refusing `case`,
/// the same at both quotas; native code builds nothing for it.
fn refused_whole(case: &Case, name: &str) -> String {
    let mut reasons = Vec::new();
    for &quota in Quota::ALL {
        match observe(case, Executor::Stepper, quota) {
            Ok(Observed::Unavailable(reason)) => reasons.push(reason),
            other => panic!("the stepper at {quota}: {other:?}"),
        }
    }
    assert_eq!(reasons[0], reasons[1]);
    if native_target().is_ok() {
        let directory = scratch_directory(&format!("{name}-native"));
        let executables = Executables::new(directory.clone()).without_cache();
        for &quota in Quota::ALL {
            let observed =
                differential::observe(case, Executor::Native, quota, &executables);
            let Ok(Observed::Unavailable(reason)) = observed else {
                panic!("native code at {quota}: {observed:?}")
            };
            assert_eq!(reason, reasons[0], "{quota}");
        }
        assert_eq!((executables.builds(), executables.runs()), (0, 0));
        drop(executables);
        std::fs::remove_dir_all(&directory).expect("the directory is removed");
    }
    reasons.swap_remove(0)
}

/// Step 62's first acceptance item, and the agreement of the second: a
/// passing and a failing `assert.true`, `assert.false` and `assert.equal`
/// over `Bool`, `U8` and `Str`, mixed in one suite, each failure with its row,
/// the span of its call and, for `assert.equal`, the canonical text of both
/// operands. Every executor writes the hand-written run, at both quotas.
#[test]
fn every_assertion_passes_and_fails_as_the_hand_written_run_says() {
    let source = "use @std.assert enduse\n\
                  \n\
                  test \"true holds\" do assert.true(true) endtest\n\
                  \n\
                  test \"true fails\" do assert.true(false) endtest\n\
                  \n\
                  test \"false holds\" do assert.false(false) endtest\n\
                  \n\
                  test \"false fails\" do assert.false(true) endtest\n\
                  \n\
                  test \"bool equal\" do assert.equal(true true) endtest\n\
                  \n\
                  test \"bool differs\" do assert.equal(true false) endtest\n\
                  \n\
                  test \"u8 equal\" do assert.equal(7u8 7u8) endtest\n\
                  \n\
                  test \"u8 differs\" do assert.equal(7u8 8u8) endtest\n\
                  \n\
                  test \"str equal\" do assert.equal(\"warm\" \"warm\") endtest\n\
                  \n\
                  test \"str differs\" do assert.equal(\"warm\" \"cold\") endtest\n";
    let corpus = scratch(
        "V2-PROJECT-test-root-assertions",
        source,
        &[
            ("true holds", Item::Passed),
            (
                "true fails",
                Item::Failed("assert.true", "assert.true(false)"),
            ),
            ("false holds", Item::Passed),
            (
                "false fails",
                Item::Failed("assert.false", "assert.false(true)"),
            ),
            ("bool equal", Item::Passed),
            (
                "bool differs",
                Item::Unequal(
                    "assert.equal(true false)",
                    bool_text("true"),
                    bool_text("false"),
                ),
            ),
            ("u8 equal", Item::Passed),
            (
                "u8 differs",
                Item::Unequal("assert.equal(7u8 8u8)", "7u8".into(), "8u8".into()),
            ),
            ("str equal", Item::Passed),
            (
                "str differs",
                Item::Unequal(
                    "assert.equal(\"warm\" \"cold\")",
                    quoted("warm"),
                    quoted("cold"),
                ),
            ),
        ],
        "@command.testFailed",
    );
    matched_everywhere(
        only(&corpus),
        "every_assertion_passes_and_fails_as_the_hand_written_run_says",
    );
}

/// Module values are initialized again in each test: two tests read one, and
/// each runs in a fresh context that initializes it, so their reports count
/// the same work and each keeps the value after its run.
#[test]
fn module_values_are_initialized_again_in_each_test() {
    let source = "use @std.assert enduse\n\
                  \n\
                  let greeting: Str be \"warm\" endlet\n\
                  \n\
                  test \"reads\" do assert.equal(\"warm\" greeting) endtest\n\
                  \n\
                  test \"reads again\" do assert.equal(\"warm\" greeting) endtest\n";
    let corpus = scratch(
        "V2-PROJECT-test-root-fresh-module-values",
        source,
        &[("reads", Item::Passed), ("reads again", Item::Passed)],
        "@command.ok",
    );
    let case = only(&corpus);
    matched_everywhere(case, "module_values_are_initialized_again_in_each_test");

    let snapshot = snapshot(case);
    let ran = run_tests_with(&snapshot, None, &Expectations::default(), |suite| {
        let plan = plan(suite).expect("the tests lower").expect("two tests");
        let code = Evaluator::from_verified(verified(plan.lowered()).unwrap()).unwrap();
        for quota in [UNBOUNDED, 1] {
            let frame =
                stepper_test_frame(&code, &plan.table(), quota, INTERPRET_BUDGET)
                    .unwrap();
            let table = frame.tests.expect("a table");
            let [reads, again] = table.reports.as_slice() else {
                panic!("{:?}", table.reports)
            };
            assert_eq!(reads.counters, again.counters, "at {quota}");
            assert!(reads.counters.retained > 0, "{:?}", reads.counters);
        }
        Err(())
    });
    // The closure ran: the runner hands on what it answers.
    assert!(matches!(ran, Ok(Err(()))));
}

/// Step 45: no operand type of `assert.equal` refuses a case. A case that
/// compares two `Option(U8)` values and uses a dictionary default is refused
/// for the nonempty dictionary constant before running the
/// comparison.
#[test]
fn an_equality_is_refused_for_no_operand_type() {
    let source = "use @std.assert enduse\n\
                  \n\
                  test \"bool\" do assert.true(true) endtest\n\
                  \n\
                  test \"option\" do\n  \
                    let none: Option(U8) be Option.none() endlet\n  \
                    assert.equal(none none)\n\
                  endtest\n\
                  \n\
                  test \"convert\" do\n  \
                    let _ be fn labelled {d: Dict(U8 U8) be [1u8: 2u8]} returns r: Dict(U8 U8) do return d endfn endlet\n  \
                    assert.true(true)\n\
                  endtest\n";
    let corpus = scratch(
        "V2-PROJECT-test-root-other-equality",
        source,
        &[
            ("bool", Item::Passed),
            ("option", Item::Passed),
            ("convert", Item::Passed),
        ],
        "@command.ok",
    );
    let case = only(&corpus);
    assert!(matches!(
        judge(case, Executor::Interpreter, observe),
        Judged::Matched
    ));
    assert_eq!(
        refused_whole(case, "an_equality_is_refused_for_no_operand_type"),
        "not lowered: other literal"
    );
}

/// The text of the interface value that holds `value` at the type `ty`.
fn held(ty: &str, value: &str) -> String {
    format!(
        "{{kind: @interface held: {{format: @value.v2 typeInfo: {ty} value: {value}}}}}"
    )
}

/// Step 12's `assert.equal`: two interface values that hold equal values of
/// one type are equal, two that hold different values of one type are not,
/// and two whose held values are stored alike at different types (`0u8` and
/// `void` are one scalar) are not, since their descriptors differ. A failure
/// shows each operand with the type it holds.
#[test]
fn interface_values_are_equal_by_held_type_and_held_value() {
    let source = "use @std.assert enduse\n\
                  \n\
                  test \"one type\" do\n  \
                    let a: Any be 7u8 endlet\n  \
                    let b: Any be 7u8 endlet\n  \
                    assert.equal(a b)\n\
                  endtest\n\
                  \n\
                  test \"one type differs\" do\n  \
                    let c: Any be 7u8 endlet\n  \
                    let d: Any be 8u8 endlet\n  \
                    assert.equal(c d)\n\
                  endtest\n\
                  \n\
                  test \"other type\" do\n  \
                    let e: Any be 0u8 endlet\n  \
                    let f: Any be void endlet\n  \
                    assert.equal(e f)\n\
                  endtest\n";
    let corpus = scratch(
        "V2-PROJECT-test-root-interface-equality",
        source,
        &[
            ("one type", Item::Passed),
            (
                "one type differs",
                Item::Unequal(
                    "assert.equal(c d)",
                    held("@u8", "7u8"),
                    held("@u8", "8u8"),
                ),
            ),
            (
                "other type",
                Item::Unequal(
                    "assert.equal(e f)",
                    held("@u8", "0u8"),
                    held("@void", "void"),
                ),
            ),
        ],
        "@command.testFailed",
    );
    matched_everywhere(
        only(&corpus),
        "interface_values_are_equal_by_held_type_and_held_value",
    );
}

#[test]
fn a_world_grant_hidden_in_a_collection_has_no_encoding() {
    let source = "use @std.assert enduse\nuse @std.test.TestWorld enduse\n\
        test \"sealed\" takes {world: TestWorld} do\n\
          let hidden: Any be [world] endlet\n\
          assert.equal(hidden hidden)\nendtest\n";
    let corpus = scratch(
        "V2-PROJECT-test-hidden-grant",
        source,
        &[("sealed", Item::Unobservable("assert.equal(hidden hidden)"))],
        "@command.testFailed",
    );
    let judgment = judge(only(&corpus), Executor::Interpreter, observe);
    assert!(matches!(judgment, Judged::Matched), "{judgment:?}");
}

/// A world is available only to its test. Other refusals remain whole-suite.
#[test]
fn a_world_is_available_but_a_refused_form_still_refuses_the_case() {
    let world = "use @std.assert enduse\n\
                 \n\
                 use @std.test.TestWorld enduse\n\
                 \n\
                 test \"plain\" do assert.true(true) endtest\n\
                 \n\
                 test \"worldly\" takes {world: TestWorld} do assert.true(true) endtest\n";
    let corpus = scratch(
        "V2-PROJECT-test-root-world",
        world,
        &[("plain", Item::Passed), ("worldly", Item::Passed)],
        "@command.ok",
    );
    let case = only(&corpus);
    assert!(matches!(
        judge(case, Executor::Interpreter, observe),
        Judged::Matched
    ));
    matched_everywhere(case, "a_test_that_takes_its_world");

    let form = "use @std.assert enduse\n\
                \n\
                test \"plain\" do assert.true(true) endtest\n\
                \n\
                test \"convert\" do\n  \
                  let _ be fn labelled {d: Dict(U8 U8) be [1u8: 2u8]} returns r: Dict(U8 U8) do return d endfn endlet\n  \
                  assert.true(true)\n\
                endtest\n";
    let corpus = scratch(
        "V2-PROJECT-test-root-refused-form",
        form,
        &[("plain", Item::Passed), ("convert", Item::Passed)],
        "@command.ok",
    );
    let case = only(&corpus);
    assert!(matches!(
        judge(case, Executor::Interpreter, observe),
        Judged::Matched
    ));
    assert_eq!(
        refused_whole(case, "a_test_over_a_refused_form"),
        "not lowered: other literal"
    );
}

// --- Hand-built tables ---------------------------------------------------------

const LIMIT: MemoryBudget = MemoryBudget::new(1 << 16);

/// A table written in the execution IR: a test that passes, one that traps,
/// one whose `assert.true` is false, one that builds until its memory is
/// exhausted, and one more that passes. Checked source cannot trap, so the
/// trap is written here.
fn hand_table() -> Program {
    let scalar = |dst, bits| Inst::Scalar {
        dst: Slot(dst),
        class: ScalarClass::I32,
        bits,
    };
    let returns = |slot| Terminator::Return { value: Slot(slot) };
    let block = |insts, term| Block { insts, term };
    let passes = |name: &str| {
        Function::new(
            name,
            0,
            false,
            1,
            vec![block(vec![scalar(0, 0)], returns(0))],
        )
    };
    let traps = Function::new(
        "traps",
        0,
        false,
        1,
        vec![block(
            Vec::new(),
            Terminator::Trap {
                trap: Trap::InvalidHostValue,
                origin: OriginId(1),
            },
        )],
    );
    let fails = Function::new(
        "fails",
        0,
        false,
        2,
        vec![block(
            vec![
                scalar(0, 0),
                Inst::Intrinsic {
                    dst: Slot(1),
                    intrinsic: CompilerIntrinsic::AssertTrue,
                    args: vec![Slot(0)],
                    origin: OriginId(2),
                },
            ],
            returns(1),
        )],
    );
    // Each pass wraps the list it has in a list of one.
    let exhausts = Function::new(
        "exhausts",
        0,
        false,
        1,
        vec![
            block(
                vec![Inst::Build {
                    dst: Slot(0),
                    kind: ObjectKind::List,
                    variant: 0,
                    cells: Vec::new(),
                }],
                Terminator::Jump(vibra_exec::BlockId(1)),
            ),
            block(
                vec![Inst::Build {
                    dst: Slot(0),
                    kind: ObjectKind::List,
                    variant: 0,
                    cells: vec![Slot(0)],
                }],
                Terminator::Jump(vibra_exec::BlockId(1)),
            ),
        ],
    );
    Program::new(
        vec![
            passes("passes"),
            traps,
            fails,
            exhausts,
            passes("passes after"),
        ],
        FuncId(0),
    )
    .with_origins(vec![
        SourceOrigin::new("tests/t.vib", ByteSpan::new(3, 9)),
        SourceOrigin::new("tests/t.vib", ByteSpan::new(20, 34)),
    ])
}

/// What each report of `frame` ended with.
fn endings(frame: &Frame) -> Vec<TestEnding> {
    let table = frame.tests.as_ref().expect("a table");
    table.reports.iter().map(|report| report.ending).collect()
}

/// A trap and a memory event each end their own test, and the test after
/// each still runs: on the stepper and in the linked harness, at both quotas,
/// with the same reports, report for report.
#[test]
fn a_trap_and_a_memory_event_end_only_their_own_test() {
    let program = hand_table();
    let table = vec![0, 1, 2, 3, 4];
    let code = Evaluator::from_verified(verified(&program).expect("it verifies"))
        .expect("an evaluator");
    let expected = [
        TestEnding::Passed,
        TestEnding::Trap,
        TestEnding::Failed,
        TestEnding::MemoryExhausted,
        TestEnding::Passed,
    ];
    let stepped: Vec<Frame> = Quota::ALL
        .iter()
        .map(|&quota| {
            let checkpoints = match quota {
                Quota::Unbounded => UNBOUNDED,
                Quota::One => 1,
            };
            let frame = stepper_test_frame(&code, &table, checkpoints, LIMIT).unwrap();
            assert_eq!(endings(&frame), expected, "{quota}");
            let reports = &frame.tests.as_ref().unwrap().reports;
            let failure = reports[2].failure.as_ref().expect("the failure");
            assert_eq!(failure.row, CompilerIntrinsic::AssertTrue);
            assert_eq!(
                failure.origin,
                Some(SourceOrigin::new("tests/t.vib", ByteSpan::new(20, 34)))
            );
            assert_eq!(failure.operands, None);
            let [trap] = reports[1].diagnostics.as_slice() else {
                panic!("{:?}", reports[1].diagnostics)
            };
            assert_eq!(trap.code, Trap::InvalidHostValue.code());
            assert_eq!(
                trap.origin,
                Some(SourceOrigin::new("tests/t.vib", ByteSpan::new(3, 9)))
            );
            frame
        })
        .collect();

    let Ok(target) = native_target() else {
        return crate::differential::not_run(
            "a_trap_and_a_memory_event_end_only_their_own_test",
            "no native target",
        );
    };
    let toolchain = Toolchain::from_machine().expect("the linker of this machine");
    let directory = scratch_directory("hand-built-tests");
    let options = BuildOptions {
        triple: target.triple().to_owned(),
        toolchain,
        archive: archive(ArchiveProfile::Harness).expect("the harness archive"),
        work_dir: directory.join("work"),
        output: directory.join("tests.exe"),
    };
    let record = RootRecord {
        root: RootKind::Test,
        tests: table.clone(),
    };
    let built = build_root_program(&program, &record, "tests", &options).unwrap();
    for (&quota, stepped) in Quota::ALL.iter().zip(&stepped) {
        let (linked, process) =
            native_root_frame(&built.executable, quota, LIMIT, DEFAULT_DEADLINE)
                .unwrap_or_else(|error| panic!("{quota}: {error}"));
        assert_eq!(process.status, 0, "{quota}");
        assert_eq!(linked.root, RootKind::Test);
        let (linked, stepped) = (
            linked.tests.as_ref().unwrap(),
            stepped.tests.as_ref().unwrap(),
        );
        assert_eq!(linked.table, table);
        for (index, (linked, stepped)) in
            linked.reports.iter().zip(&stepped.reports).enumerate()
        {
            let what = format!("test {index} at {quota}");
            assert_eq!(linked.ending, stepped.ending, "{what}");
            assert_eq!(linked.diagnostics, stepped.diagnostics, "{what}");
            assert_eq!(linked.failure, stepped.failure, "{what}");
            assert_eq!(linked.dispatches, stepped.dispatches, "{what}");
            if linked.ending == TestEnding::Passed {
                assert_eq!(linked.counters.live, linked.counters.retained, "{what}");
            }
        }
        assert_eq!(linked.reports.len(), expected.len());
    }
    std::fs::remove_dir_all(&directory).expect("the executable is removed");
}

/// A frame that does not report the table the case ran fails the harness: a
/// cut frame does not decode, and a frame of another table, of fewer reports
/// or of another root is no answer for the case.
#[test]
fn a_frame_that_is_not_the_tables_fails_the_harness() {
    let source = "use @std.assert enduse\n\
                  \n\
                  test \"one\" do assert.true(true) endtest\n\
                  \n\
                  test \"two\" do assert.false(false) endtest\n";
    let corpus = scratch(
        "V2-PROJECT-test-root-frames",
        source,
        &[("one", Item::Passed), ("two", Item::Passed)],
        "@command.ok",
    );
    let snapshot = snapshot(only(&corpus));
    let ran = run_tests_with(&snapshot, None, &Expectations::default(), |suite| {
        let plan = plan(suite).expect("the tests lower").expect("two tests");
        let code = Evaluator::from_verified(verified(plan.lowered()).unwrap()).unwrap();
        let frame =
            stepper_test_frame(&code, &plan.table(), UNBOUNDED, INTERPRET_BUDGET)
                .unwrap();
        assert!(executed(&frame, &plan, suite, UNBOUNDED).is_ok());

        // A cut frame is no frame.
        let text = encode_frame(&frame);
        let cut = &text.as_bytes()[..text.len() - 2];
        assert!(decode_frame(cut).is_err());

        // Another table, one report fewer, and another root.
        let mut other = frame.clone();
        other.tests.as_mut().unwrap().table = vec![1, 0];
        let mut fewer = frame.clone();
        let tests = fewer.tests.as_mut().unwrap();
        tests.table.pop();
        tests.reports.pop();
        let mut expression = frame.clone();
        expression.root = RootKind::Expression;
        expression.tests = None;
        for (what, wrong) in [
            ("another table", other),
            ("fewer reports", fewer),
            ("another root", expression),
        ] {
            let error = executed(&wrong, &plan, suite, UNBOUNDED).expect_err(what);
            assert!(matches!(error, RootError::Frame(_)), "{what}: {error}");
        }
        Err(())
    });
    assert!(matches!(ran, Ok(Err(()))));
}

/// Step 45: the lowering compares every encodable type, and the harness
/// renders every one of them, so no `workspaceTest` case is refused for an
/// assertion. A type other than the first comparisons is the form
/// `assert.equal of another type`, which the walk names and lowers.
#[test]
fn every_type_the_process_compares_is_one_it_renders() {
    let source = "use @std.assert enduse\n\
                  \n\
                  type Point of {x: I32 y: I32} endtype\n\
                  \n\
                  type Shape case circle {radius: F64} case empty endtype\n\
                  \n\
                  type Celsius of F64 endtype\n\
                  \n\
                  test \"types\" do\n  \
                    assert.equal(7u8 7u8)\n  \
                    assert.equal(void void)\n  \
                    assert.equal(true true)\n  \
                    assert.equal(\"warm\" \"warm\")\n  \
                    assert.equal([1u8] [1u8])\n  \
                    assert.equal('a' 'a')\n  \
                    assert.equal(Point(x: 1i32 y: 2i32) Point(x: 1i32 y: 2i32))\n  \
                    assert.equal(Shape.empty() Shape.empty())\n  \
                    assert.equal(Celsius(1.5f64) Celsius(1.5f64))\n  \
                    assert.equal({a: 1i32 b: \"b\"} {a: 1i32 b: \"b\"})\n  \
                    assert.equal({1i32 @red} {1i32 @red})\n  \
                    assert.equal(Option.some(value: 1u8) Option.some(value: 1u8))\n\
                  endtest\n";
    let corpus = scratch(
        "V2-PROJECT-test-root-compared-types",
        source,
        &[("types", Item::Passed)],
        "@command.ok",
    );
    let case = only(&corpus);
    matched_everywhere(case, "every_type_the_process_compares_is_one_it_renders");
    let snapshot = snapshot(case);
    let ran = run_tests_with(&snapshot, None, &Expectations::default(), |suite| {
        let set = suite.set.expect("a checked set");
        let plan = plan(suite).expect("the tests lower").expect("one test");
        let types = equality_types(plan.program());
        assert_eq!(types.len(), 12, "{types:?}");
        let mut first = 0;
        for (_, ty) in &types {
            let ty = ty.as_ref().expect("direct comparison");
            assert!(Rendering::at(set, ty).is_ok(), "{ty:?}");
            first += usize::from(equality_observes(set, ty));
        }
        assert_eq!(first, 6);
        let uses = test_uses(plan.program());
        assert!(uses.forms.contains(form::OTHER_EQUALITY), "{uses:?}");
        assert!(!uses.forms.contains(form::OPEN_WIDENING), "{uses:?}");
        assert!(form::SLICE.contains(&form::OTHER_EQUALITY));
        assert!(!form::REFUSED.contains(&form::OTHER_EQUALITY));
        Err(())
    });
    assert!(matches!(ran, Ok(Err(()))));
}

/// The corpus case of step 45, on every executor of this host at both
/// quotas: every value kind compares as its canonical encoding does, every
/// failing kind is rendered as the hand-written run says, a generic operand is
/// rendered at its type at run time, and an operand that cannot be shown is
/// `@tool.unsupportedValue`. The one field of the run not derived by hand is
/// the revision, which is the snapshot's.
#[test]
fn every_value_kind_compares_and_renders_on_every_executor() {
    let corpus = Corpus::discover(corpus_root()).expect("the corpus loads");
    let case = corpus
        .cases()
        .iter()
        .find(|case| case.manifest().id == "V2-RUNTIME-assert-equal-kinds")
        .expect("the case");
    let document = case.read_file("test-run.vibon").expect("the run reads");
    let revision = format!("revision: \"{}\"", revision(case));
    assert_eq!(document.matches("revision: ").count(), 9);
    assert_eq!(document.matches(&revision).count(), 9, "{revision}");
    matched_everywhere(
        case,
        "every_value_kind_compares_and_renders_on_every_executor",
    );

    // The held type of the last test is built at run time by a generic
    // function: its report carries the node its context interned, without
    // which the failure cannot be rendered.
    let snapshot = snapshot(case);
    let ran = run_tests_with(&snapshot, None, &Expectations::default(), |suite| {
        let plan = plan(suite).expect("the tests lower").expect("nine tests");
        let code = Evaluator::from_verified(verified(plan.lowered()).unwrap()).unwrap();
        let frame =
            stepper_test_frame(&code, &plan.table(), UNBOUNDED, INTERPRET_BUDGET)
                .unwrap();
        assert!(executed(&frame, &plan, suite, UNBOUNDED).is_ok());
        let mut bare = frame.clone();
        let last = bare.tests.as_mut().unwrap().reports.last_mut().unwrap();
        let failure = last.failure.as_mut().expect("the last test fails");
        assert!(!failure.types.is_empty(), "{failure:?}");
        failure.types.clear();
        assert!(executed(&bare, &plan, suite, UNBOUNDED).is_err());
        Err(())
    });
    assert!(matches!(ran, Ok(Err(()))));
}

/// The source of a generic comparison: `same` compares at its own parameter.
const GENERIC: &str = "use @std.assert enduse\n\
                       \n\
                       type Point of {x: I32 y: I32} endtype\n\
                       \n\
                       fn same(T)\n  \
                         takes {expected: T actual: T}\n  \
                         returns done: Void\n  \
                         given {T: Encodable}\n  \
                         do\n    \
                           assert.equal(expected actual)\n    \
                           return void\n\
                       endfn\n\
                       \n\
                       test \"points\" do same(Point(x: 1i32 y: 2i32) Point(x: 2i32 y: 2i32)) endtest\n\
                       \n\
                       test \"held\" do\n  \
                         let held: Any be fn takes {v: I32} returns r: I32 do return v endfn endlet\n  \
                         same(held held)\n\
                       endtest\n\
                       \n\
                       test \"numbers\" do same(1u8 1u8) endtest\n";

/// The text of a declared `Point` of the generic source.
fn point(x: u8, y: u8) -> String {
    format!(
        "{{kind: @record typeInfo: {{kind: @declared path: @tests.t.Point seed: \
         \"sha256:{POINT_SEED}\" arguments: []}} fields: {{x: {x}i32 y: {y}i32}}}}"
    )
}

/// The identity of `@tests.t.Point` in package `hello` 0.1.0, by the hash
/// of `docs/spec/02-type-system.md`, "Declared types".
const POINT_SEED: &str =
    "0d8e6e93e476d03c115fbd5232dc307b63a5e056b71bc02d720b3f620014de77";

/// Step 45: at a type open in its activation, `assert.equal` packs each
/// operand with the descriptor of the type it has at run time, and compares
/// the two interface values; a failure is rendered at that type, and an
/// operand that cannot be shown is observed at it. The packed operands are
/// built before the row, from two widenings the walk names.
#[test]
fn a_generic_comparison_is_rendered_at_its_type_at_run_time() {
    let corpus = scratch(
        "V2-PROJECT-test-root-generic-equality",
        GENERIC,
        &[
            (
                "points",
                Item::Unequal(
                    "assert.equal(expected actual)",
                    point(1, 2),
                    point(2, 2),
                ),
            ),
            ("held", Item::Unobservable("assert.equal(expected actual)")),
            ("numbers", Item::Passed),
        ],
        "@command.testFailed",
    );
    let case = only(&corpus);
    matched_everywhere(
        case,
        "a_generic_comparison_is_rendered_at_its_type_at_run_time",
    );
    let snapshot = snapshot(case);
    let ran = run_tests_with(&snapshot, None, &Expectations::default(), |suite| {
        let plan = plan(suite).expect("the tests lower").expect("three tests");
        let uses = test_uses(plan.program());
        for name in [
            form::OTHER_EQUALITY,
            form::OPEN_WIDENING,
            form::WIDEN_TO_INTERFACE,
        ] {
            assert!(uses.forms.contains(name), "{name}: {uses:?}");
        }
        // In `same`, each operand of the row is an interface value built
        // before it. The registry body of `std.assert.equal` is lowered as
        // well; its operands are its parameters.
        let packed = plan
            .lowered()
            .functions
            .iter()
            .filter(|function| function.name == "tests.t.same")
            .flat_map(|function| &function.blocks)
            .filter_map(|block| {
                let row = block.insts.iter().position(|inst| {
                    matches!(
                        inst,
                        Inst::Intrinsic {
                            intrinsic: CompilerIntrinsic::AssertEqual,
                            ..
                        }
                    )
                })?;
                let Some(Inst::Intrinsic { args, .. }) = block.insts.get(row) else {
                    return None;
                };
                Some(args.iter().all(|arg| {
                    block.insts[..row].iter().any(|inst| {
                        matches!(
                            inst,
                            Inst::Build { dst, kind: ObjectKind::Interface, .. } if dst == arg
                        )
                    })
                }))
            })
            .collect::<Vec<_>>();
        assert_eq!(packed, [true]);

        // A failure whose operands are not packed, or are packed with two
        // descriptors, is no failure of the program: the harness fails.
        let code = Evaluator::from_verified(verified(plan.lowered()).unwrap()).unwrap();
        let frame =
            stepper_test_frame(&code, &plan.table(), UNBOUNDED, INTERPRET_BUDGET)
                .unwrap();
        assert!(executed(&frame, &plan, suite, UNBOUNDED).is_ok());
        let operands = |frame: &mut Frame, test: usize| {
            frame.tests.as_mut().unwrap().reports[test]
                .failure
                .as_mut()
                .unwrap()
                .operands
                .take()
                .unwrap()
        };
        let mut unpacked = frame.clone();
        let unpacked_tree = Tree::new(vec![Node::Scalar {
            class: vibra_ir::arena::class::I32,
            bits: 1,
        }])
        .unwrap();
        unpacked.tests.as_mut().unwrap().reports[0]
            .failure
            .as_mut()
            .unwrap()
            .operands = Some((unpacked_tree.clone(), unpacked_tree));
        let error = executed(&unpacked, &plan, suite, UNBOUNDED).expect_err("unpacked");
        assert!(matches!(error, RootError::Misfit { .. }), "{error}");

        let mut two = frame.clone();
        let (expected, actual) = operands(&mut two, 1);
        let mut nodes = actual.nodes().to_vec();
        let descriptor = nodes
            .iter_mut()
            .find_map(|node| match node {
                Node::Type { index } => Some(index),
                _ => None,
            })
            .expect("a descriptor");
        *descriptor = descriptor.checked_add(1).unwrap();
        let actual = Tree::new(nodes).unwrap();
        two.tests.as_mut().unwrap().reports[1]
            .failure
            .as_mut()
            .unwrap()
            .operands = Some((expected, actual));
        let error =
            executed(&two, &plan, suite, UNBOUNDED).expect_err("two descriptors");
        assert!(matches!(error, RootError::Frame(_)), "{error}");
        Err(())
    });
    assert!(matches!(ran, Ok(Err(()))));
}

#[test]
fn binary_stream_trace_rejects_a_replayed_write() {
    rejects_replay(
        "V2-GRANT-test-stream-binary",
        "stream-binary",
        &[("io.stdinBytes", 3), ("io.stderrBytes", 4)],
    );
}

#[test]
fn refused_read_has_a_dispatch_but_only_the_retry_on_the_parent_has_an_event() {
    // The fixture checks limitExceeded followed by the intact abc and
    // exactly one completed event (invocation 4) in all five observations.
    rejects_replay(
        "V2-GRANT-limit-stdin-over",
        "stdin-over",
        &[("io.stdinBytes", 3), ("io.stdinBytes", 4)],
    );
}

fn rejects_replay(id: &str, label: &str, expected: &[(&str, u64)]) {
    let corpus = Corpus::discover(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases"),
    )
    .unwrap();
    let case = corpus
        .cases()
        .iter()
        .find(|case| case.manifest().id == id)
        .unwrap();
    matched_everywhere(case, label);
    let snapshot = snapshot(case);
    let ran = run_tests_with(&snapshot, None, &Expectations::default(), |suite| {
        let plan = plan(suite).unwrap().unwrap();
        let code = Evaluator::from_verified(verified(plan.lowered()).unwrap()).unwrap();
        for quota in [UNBOUNDED, 1] {
            let mut frame =
                stepper_test_frame(&code, &plan.table(), quota, INTERPRET_BUDGET)
                    .unwrap();
            assert!(executed(&frame, &plan, suite, quota).is_ok());
            let report = &mut frame.tests.as_mut().unwrap().reports[0];
            assert_eq!(report.counters.live, report.counters.retained);
            let calls = &mut report.dispatches;
            assert_eq!(
                calls
                    .iter()
                    .map(|d| (d.symbol.as_str(), d.invocation))
                    .collect::<Vec<_>>(),
                expected
            );
            // Keep the completed trace intact. A second submission alone must fail.
            let replay = calls.last().unwrap().clone();
            calls.push(replay);
            assert!(matches!(
                executed(&frame, &plan, suite, quota),
                Err(RootError::Frame(_))
            ));
        }
        Err(())
    });
    assert!(matches!(ran, Ok(Err(()))));
}

/// One value is called twice. Only the tail call fails. A direct assertion
/// inside an indirectly entered helper keeps its own span.
#[test]
fn assertion_values_report_the_invocation_that_failed() {
    let source = r#"use @std.assert enduse

fn check takes {predicate: Fn({Bool} Void)} returns done: Void do
    predicate(false)
    return predicate(true)
endfn

fn inner takes {flag: Bool} returns done: Void do
    assert.true(flag)
    return void
endfn

test "tail" do check(assert.false) endtest
test "direct" do
    let invoke: Fn({Bool} Void) be inner endlet
    invoke(false)
endtest
"#;
    let corpus = scratch(
        "V2-PROJECT-test-root-assertion-values",
        source,
        &[
            ("tail", Item::Failed("assert.false", "predicate(true)")),
            ("direct", Item::Failed("assert.true", "assert.true(flag)")),
        ],
        "@command.testFailed",
    );
    matched_everywhere(
        only(&corpus),
        "assertion_values_report_the_invocation_that_failed",
    );
}
