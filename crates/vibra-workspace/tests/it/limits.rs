//! The work limit of a test item: 05 "Program arguments, execution and
//! evaluation" (`m1Default` allows a test item 100,000,000 reductions and
//! charges an operation of the test world 1,024 reductions and one more per
//! byte it moves) and "Tests and selection" (an exhausted item is
//! `@test.exhausted`, the other items keep their results, and the suite
//! follows the precedence trap, operational exhaustion, unavailable, test
//! failed, ok). The limits here are small, so each test runs fast; the
//! corpus cases `V2-PROJECT-test-reductions-*` run the published one.

use vibra_interp::MemoryBudget;
use vibra_workspace::{
    HostWorld, Limit, Limits, SuiteResult, TestOutcome, TestRun, WORK_BUDGET,
    run_tests_in,
};

use crate::support::{LIBRARY, TempDir, capture};

const MAIN: &str = "fn answer returns r: I32 do return 42i32 endfn\n";

/// A procedure that awaits itself in tail position without end.
const SPIN: &str = "proc spin takes {n: U64} returns done: Void do\n  \
                    return await spin(U64.add(n 1u64))\nendproc\n";

const SPINS: &str = "test \"spins\" do\n  await spin(0u64)\nendtest\n";

const PASSES: &str = "test \"passes\" do assert.true(true) endtest\n";

const FAILS: &str = "test \"fails\" do assert.equal(1i32 2i32) endtest\n";

/// The test module `tests/run.vib`: the assert import, `SPIN`, and `tests`.
fn module(tests: &[&str]) -> String {
    let mut text = format!("use @std.assert enduse\n\n{SPIN}");
    for test in tests {
        text.push('\n');
        text.push_str(test);
    }
    text
}

/// The tests of `source` as `tests/run.vib`, each item within `reductions`
/// and the default memory budget.
fn run(source: &str, reductions: u64) -> TestRun {
    let tree = TempDir::project(
        "limits",
        LIBRARY,
        &[("src/app/main.vib", MAIN), ("tests/run.vib", source)],
    );
    let snapshot = capture(tree.path()).expect("the project captures");
    run_tests_in(
        &snapshot,
        None,
        &HostWorld::default(),
        Limits {
            reductions,
            memory: MemoryBudget::DEFAULT,
        },
        &vibra_workspace::Expectations::default(),
    )
    .expect("a valid selection")
}

fn outcomes(run: &TestRun) -> Vec<TestOutcome> {
    run.items()
        .iter()
        .map(|item| item.outcome().clone())
        .collect()
}

/// The reductions the one item of `source` performed, run within an
/// unbounded work limit.
fn count(source: &str) -> u64 {
    let run = run(source, u64::MAX);
    let [item] = run.items() else {
        panic!("one item")
    };
    assert_eq!(item.outcome(), &TestOutcome::Passed);
    item.instrumentation()
        .expect("a test that ran to its end is measured")
        .reduction_count
}

/// A test that writes `count` files through the test world, `bytes` bytes
/// each, then reads the first back.
fn writer(count: u64, bytes: usize) -> String {
    let text = "x".repeat(bytes);
    format!(
        "use @std.assert enduse\n\nuse @std.test.TestWorld enduse\n\n\
         use @std.fs.DirReadText enduse\n\nuse @std.fs.DirWriteText enduse\n\n\
         use @std.fs.RelativePath enduse\n\n\
         proc writeAll\n  takes {{writer: DirWriteText remaining: U64}}\n  \
         returns done: Void\n  performs {{DirWriteText}}\n  do\n    \
         let Result.ok(value = next) be U64.subChecked(remaining 1u64) else\n      \
         return void\n    endlet\n    \
         let Result.ok(value = at) be \
         RelativePath([Str.concat(From.convert(remaining) \".txt\")]) else\n      \
         return void\n    endlet\n    \
         let _ be await DirWriteText.write(writer at \"{text}\") endlet\n    \
         return await writeAll(writer next)\nendproc\n\n\
         test \"writes\"\n  takes {{world: TestWorld}}\n  \
         performs {{TestWorld DirReadText DirWriteText}}\n  do\n    \
         let {{readText = reader writeText = writer}} be \
         await TestWorld.directory(world) endlet\n    \
         await writeAll(writer {count}u64)\n    \
         let Result.ok(value = first) be RelativePath([\"1.txt\"]) endlet\n    \
         assert.equal(Result.ok(value = \"{text}\") await DirReadText.read(reader first))\n\
         endtest\n"
    )
}

/// Row "a long pure loop": a body that awaits a tail-recursive `proc`
/// without end reaches its work limit and is `@test.exhausted` naming the
/// reduction limit; the suite is an operational failure.
#[test]
fn a_long_pure_loop_exhausts_its_work() {
    let run = run(&module(&[SPINS]), 100_000);
    assert_eq!(outcomes(&run), [TestOutcome::Exhausted(Limit::Reductions)]);
    assert_eq!(run.result(), SuiteResult::OperationalFailure);
    assert!(run.items()[0].instrumentation().is_none());
}

/// Row "a test within the limit", the boundary: a body that performs `c`
/// reductions passes within `c` and is exhausted within `c - 1`.
#[test]
fn a_test_within_its_limit_passes_and_one_fewer_exhausts_it() {
    let source = module(&[PASSES]);
    let needed = count(&source);
    assert_eq!(outcomes(&run(&source, needed)), [TestOutcome::Passed]);
    assert_eq!(
        outcomes(&run(&source, needed - 1)),
        [TestOutcome::Exhausted(Limit::Reductions)]
    );
}

/// Q27: each operation of the test world is charged 1,024 reductions for
/// the call and one per byte of the data it moves, on the item's count and
/// no clock. A write of `k` bytes and the read of them back move `2k` bytes
/// more than the same two operations on the empty text, and each written
/// file costs at least the call's charge. Then one row per line of R2's
/// table, and the values a member of `TestWorld` installs (R3).
#[test]
fn each_world_operation_is_charged_per_call_and_per_byte() {
    let empty = count(&writer(1, 0));
    for bytes in [1, 100, 4_096] {
        let moved = count(&writer(1, bytes));
        assert_eq!(moved - empty, 2 * bytes as u64, "{bytes} bytes");
    }
    let one = count(&writer(1, 0));
    let hundred = count(&writer(100, 0));
    assert!(hundred - one >= 99 * 1_024, "{one} then {hundred}");
    // The count is the same on every run: no clock enters it.
    assert_eq!(count(&writer(100, 0)), hundred);
    // One row per line of R2 (step 22 report): the data an operation moves
    // is the value it delivers to a resource or returns from one; what
    // names the resource is not moved. Each pair differs by `k` bytes of
    // one value and nothing else.
    let k = 37;
    let long = "y".repeat(k);
    let rows: [(&str, String, String, u64); 6] = [
        // A stream read: standard input installed by `streams` (R3) and
        // read back.
        (
            "a stream read",
            stdin_read(""),
            stdin_read(&long),
            2 * k as u64,
        ),
        // `readEntries`: the names returned; the fixture's paths name
        // files and are not data.
        (
            "readEntries",
            entries_read("a"),
            entries_read(&format!("a{long}")),
            k as u64,
        ),
        // `readArgs`: the arguments installed by `environment` (R3) and
        // returned.
        ("readArgs", args_read(""), args_read(&long), 2 * k as u64),
        // An environment read: the value installed and returned; not the
        // name.
        (
            "readVar value",
            var_read("N", ""),
            var_read("N", &long),
            2 * k as u64,
        ),
        (
            "readVar name",
            var_read("N", "v"),
            var_read(&format!("N{long}"), "v"),
            0,
        ),
        // `random.generateBytes`: the bytes returned; the count is not data.
        ("generateBytes", random_read(0), random_read(k), k as u64),
    ];
    for (row, small, large, difference) in rows {
        assert_eq!(count(&large) - count(&small), difference, "{row}");
    }
    // A path names the resource: a write to a longer path costs the same.
    assert_eq!(
        count(&path_write(&format!("a{long}.txt"))),
        count(&path_write("a.txt")),
        "a path"
    );
}

/// A test that takes a world, imports `uses`, performs `TestWorld` and
/// `performs`, and runs `body`.
fn world_test(uses: &[&str], performs: &str, body: &str) -> String {
    let mut text =
        String::from("use @std.assert enduse\n\nuse @std.test.TestWorld enduse\n\n");
    for path in uses {
        text.push_str(&format!("use {path} enduse\n\n"));
    }
    text.push_str(&format!(
        "test \"moves\"\n  takes {{world: TestWorld}}\n  performs {{TestWorld {performs}}}\n  do\n{body}endtest\n"
    ));
    text
}

fn stdin_read(input: &str) -> String {
    world_test(
        &["@std.io.StdinText"],
        "StdinText",
        &format!(
            "    let {{stdinText: input}} be await TestWorld.streams(world stdin: \"{input}\") endlet\n    \
             let _ be await StdinText.read(input 65536u64) endlet\n"
        ),
    )
}

fn entries_read(name: &str) -> String {
    world_test(
        &["@std.fs.DirList", "@std.fs.RelativePath"],
        "DirList",
        &format!(
            "    let Result.ok(value: file) be RelativePath([\"{name}\"]) endlet\n    \
             let Result.ok(value: here) be RelativePath([]) endlet\n    \
             let {{list: lister}} be await TestWorld.directory(world files: [file: \"x\"]) endlet\n    \
             let _ be await DirList.entries(lister here) endlet\n"
        ),
    )
}

fn args_read(argument: &str) -> String {
    world_test(
        &["@std.env.EnvReadArgs"],
        "EnvReadArgs",
        &format!(
            "    let {{arguments: args}} be await TestWorld.environment(world arguments: [\"{argument}\"]) endlet\n    \
             let _ be await EnvReadArgs.read(args) endlet\n"
        ),
    )
}

fn var_read(name: &str, value: &str) -> String {
    world_test(
        &["@std.env.EnvReadVar"],
        "EnvReadVar",
        &format!(
            "    let name be \"{name}\" endlet\n    \
             let {{variables: vars}} be await TestWorld.environment(world variables: [name: \"{value}\"]) endlet\n    \
             let _ be await EnvReadVar.read(vars name) endlet\n"
        ),
    )
}

fn random_read(bytes: usize) -> String {
    world_test(
        &["@std.random.RandomBytes"],
        "RandomBytes",
        &format!(
            "    let generator be await TestWorld.random(world) endlet\n    \
             let _ be await RandomBytes.generate(generator {bytes}u64) endlet\n"
        ),
    )
}

fn path_write(name: &str) -> String {
    world_test(
        &["@std.fs.DirWriteText", "@std.fs.RelativePath"],
        "DirWriteText",
        &format!(
            "    let Result.ok(value: at) be RelativePath([\"{name}\"]) endlet\n    \
             let {{writeText: writer}} be await TestWorld.directory(world) endlet\n    \
             let _ be await DirWriteText.write(writer at \"x\") endlet\n"
        ),
    )
}

/// Row "a long run of test-world operations": writes whose evaluation alone
/// fits the limit exhaust it through their charges.
#[test]
fn a_long_run_of_world_operations_exhausts_its_work() {
    let source = writer(1_000, 1);
    let needed = count(&source);
    assert!(needed >= 1_000 * 1_025, "{needed}");
    assert_eq!(outcomes(&run(&source, needed)), [TestOutcome::Passed]);
    let charged = run(&source, 1_000 * 1_025 - 1);
    assert_eq!(
        outcomes(&charged),
        [TestOutcome::Exhausted(Limit::Reductions)]
    );
    // Only the writes that completed are in the trace.
    let written = charged.items()[0].trace().events.len();
    assert!(written < 1_000, "{written} events");
}

/// Rows "the suite's precedence" and "the other items run": an exhausted
/// item alone, after a failed one, and before a passing one, each item
/// keeping its own result; against, all passed.
#[test]
fn an_exhausted_item_leaves_the_others_their_results() {
    let alone = run(&module(&[SPINS]), 100_000);
    assert_eq!(alone.result(), SuiteResult::OperationalFailure);
    let after = run(&module(&[FAILS, SPINS]), 100_000);
    assert_eq!(after.result(), SuiteResult::OperationalFailure);
    let after = outcomes(&after);
    assert!(
        matches!(after[0], TestOutcome::AssertionFailed(_)),
        "{after:?}"
    );
    assert_eq!(after[1], TestOutcome::Exhausted(Limit::Reductions));
    let before = run(&module(&[SPINS, PASSES]), 100_000);
    assert_eq!(before.result(), SuiteResult::OperationalFailure);
    assert_eq!(
        outcomes(&before),
        [
            TestOutcome::Exhausted(Limit::Reductions),
            TestOutcome::Passed
        ]
    );
    let passed = run(
        &module(&[PASSES, PASSES.replace("passes", "again").as_str()]),
        100_000,
    );
    assert_eq!(passed.result(), SuiteResult::Ok);
}

/// 07 "Persistent observations": the `@testRun.v2` observation records the
/// exhausted item and keeps every other record.
#[test]
fn the_observation_records_the_exhausted_item() {
    let run = run(&module(&[SPINS, PASSES]), 100_000);
    let document = run.document();
    assert!(
        document.contains("result = @command.operationalFailure"),
        "{document}"
    );
    assert!(
        document.contains(
            "{name = @tests.run.\"spins\" result = @test.exhausted auditTrace ="
        ),
        "{document}"
    );
    assert!(
        document.contains(
            "{name = @tests.run.\"passes\" result = @test.passed auditTrace ="
        ),
        "{document}"
    );
}

/// Row "both limits named", the runner's half: an item that exhausts its
/// memory, then one that exhausts its work, end `Exhausted(Memory)` and then
/// `Exhausted(Reductions)`, in the order they ran. The command line names
/// the limits in that order (`vibra-cli` `src/test/tests.rs`,
/// `an_exhausted_item_names_its_limit`).
#[test]
fn memory_then_work_are_reached_in_the_order_the_items_ran() {
    let grows = "fn grow\n  takes {items: List(I32)}\n  returns count: U64\n  do\n    \
                 return grow(List.concat(items items))\nendfn\n\n\
                 test \"grows\" do assert.equal(0u64 grow([1i32])) endtest\n";
    let run = run(&module(&[grows, SPINS]), 1_000_000);
    assert_eq!(
        outcomes(&run),
        [
            TestOutcome::Exhausted(Limit::Memory),
            TestOutcome::Exhausted(Limit::Reductions)
        ]
    );
    assert_eq!(run.result(), SuiteResult::OperationalFailure);
}

/// The published budget is `m1Default`'s 100,000,000 reductions, and a body
/// far below it is not stopped.
#[test]
fn the_published_budget_holds_a_short_test() {
    assert_eq!(WORK_BUDGET, 100_000_000);
    let run = run(&module(&[PASSES]), WORK_BUDGET);
    assert_eq!(outcomes(&run), [TestOutcome::Passed]);
}
