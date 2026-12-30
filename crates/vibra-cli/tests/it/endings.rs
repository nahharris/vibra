//! Every ending of every command (M3 step 44, `ATK-schema-every-ending`):
//! `docs/spec/05-tooling.md`, "Versioned envelope and results", its result
//! table and the outcome table of a mutating command (Q50), and "A producer
//! MUST validate every document it emits".
//!
//! - Every supported command is driven to every result it can reach, the
//!   denied, stale, malformed, busy, interrupted-write and exhausted paths
//!   included; every envelope is validated against the command-result
//!   schema, and its exit and status are the ones the result table gives.
//!   A result a command cannot reach is listed in [`UNREACHABLE`] with the
//!   sentence that makes it so, and [`atk_schema_every_ending_listed`]
//!   checks that every pair is reached or listed, never both.
//! - The exhausted envelope and the trap envelope of every command are
//!   reached through the output stage, [`emit`], over the command's real
//!   response: the exhausted envelope with the response's `exhausted` set,
//!   the trap with a serializer that refuses the first document.
//! - Every row of the outcome table is driven for `edit`, `fmt`, `lint` and
//!   `approve`, with each pair a writer cannot reach listed by
//!   [`q50_unreachable`] with its sentence. The exhausted row is reached by
//!   the writer's own preview through the output stage, with the tree
//!   unchanged; the rows that reach the bound by size are
//!   `edit_apply::atk_output_bound_applied_edit`,
//!   `approve_write::atk_approve_write_oversized_refused`,
//!   `lint::atk_lint_write_oversized_refused` and
//!   `output_bound::a_formatted_module_past_the_bound_is_exhausted`, which
//!   this file does not repeat (each writes 17 MiB).
//! - The read-only comparison of step 19 is run over every preview the
//!   surface has at the exit ([`every_preview_at_the_exit_leaves_the_tree`]).
//!
//! Each line runs in this process through [`vibra_cli::run`], so a test hook
//! of the engine ([`hook::install`]) reaches the command's thread.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use serde_json::{Value, json};
use vibra_cli::args::{Invocation, parse};
use vibra_cli::inventory::{self, LINES};
use vibra_cli::render::{Response, emit};
use vibra_schema::{CommandOutcome, Envelope, HelpPayload, Payload, SchemaViolation};
use vibra_workspace::COMMAND_STACK;
use vibra_workspace::edit::coordination::{self, Hold, Mode, hook, hook::Point};
use vibra_workspace::edit::plan::digest;

use crate::support::{BINARY, ENTRY, LIBRARY, TempDir, codes};

/// The results of the result table, in its order.
const RESULTS: [&str; 8] = [
    "@command.ok",
    "@command.diagnostics",
    "@command.testFailed",
    "@command.invalidInput",
    "@command.operationalFailure",
    "@command.unavailable",
    "@command.trap",
    "@command.programFailed",
];

/// The sentence for `@command.testFailed` outside `test`.
const ONLY_TEST: &str = "only `test` runs tests, and `@command.testFailed` is \
                         \"at least one selected test failed\" (05, the result table)";

/// The sentence for `@command.programFailed` outside `run`.
const ONLY_RUN: &str = "only `run` runs a program, and `@command.programFailed` is \
                        \"the program returned a non-zero `ExitCode`\" (05, the result \
                        table, and \"Exit code of a program\")";

/// The sentence for an operational failure of a command that reads no
/// workspace.
const NO_WORKSPACE_FAILURE: &str = "the command reads no workspace and takes no package, so no package is busy, \
     no host or startup failure is reached and no memory is exhausted; the one \
     operational failure left, a command thread the platform cannot start (05, \
     \"tool, host, or startup failure\"), no test can cause";

/// The sentence for `@command.unavailable` of a command that reads no
/// workspace.
const NO_WORKSPACE_UNAVAILABLE: &str = "the command is supported and reads no workspace, so nothing it does is \"a \
     known operation outside the supported profile\" (05, the result table)";

/// The sentence for `@command.unavailable` of an edit.
const EDIT_UNAVAILABLE: &str = "an edit states the check of its result in the plan's `resultingDiagnostics`, \
     a `@tool.unavailable` among them, and \"the command result is the check's \
     verdict\" (05, \"Transactional edit plans\"): today `@command.diagnostics`, \
     status `refuted` ([`atk_schema_every_ending_edit_over_unavailable_check`]); \
     whether that status is the edit table's \"written, with resulting errors: \
     refuted\" or follows 07's \"Unavailable is not invalid\" is a question open \
     with the owner (`exit.md`, \"Open with the owner\")";

/// Every pair of a supported command and a result that no line reaches,
/// with the sentence that makes it so.
const UNREACHABLE: &[(&str, &str, &str)] = &[
    ("build", "@command.testFailed", ONLY_TEST),
    ("build", "@command.programFailed", ONLY_RUN),
    (
        "build",
        "@command.unavailable",
        "05 Build results gives a supported build a check diagnostic or a driver refusal",
    ),
    ("help", "@command.testFailed", ONLY_TEST),
    ("help", "@command.programFailed", ONLY_RUN),
    ("help", "@command.operationalFailure", NO_WORKSPACE_FAILURE),
    ("help", "@command.unavailable", NO_WORKSPACE_UNAVAILABLE),
    ("reference", "@command.testFailed", ONLY_TEST),
    ("reference", "@command.programFailed", ONLY_RUN),
    (
        "reference",
        "@command.operationalFailure",
        NO_WORKSPACE_FAILURE,
    ),
    (
        "reference",
        "@command.unavailable",
        NO_WORKSPACE_UNAVAILABLE,
    ),
    ("fmt", "@command.testFailed", ONLY_TEST),
    ("fmt", "@command.programFailed", ONLY_RUN),
    (
        "fmt",
        "@command.unavailable",
        "\"When checking is unavailable, or a module of the snapshot is over the \
         source nesting limit, formatting proceeds from exact syntax facts\" (05, \
         \"Formatting\")",
    ),
    ("check", "@command.testFailed", ONLY_TEST),
    ("check", "@command.programFailed", ONLY_RUN),
    ("test", "@command.programFailed", ONLY_RUN),
    ("run", "@command.testFailed", ONLY_TEST),
    ("lint", "@command.testFailed", ONLY_TEST),
    ("lint", "@command.programFailed", ONLY_RUN),
    ("approve", "@command.testFailed", ONLY_TEST),
    ("approve", "@command.programFailed", ONLY_RUN),
    ("eval", "@command.testFailed", ONLY_TEST),
    ("eval", "@command.programFailed", ONLY_RUN),
    ("query", "@command.testFailed", ONLY_TEST),
    ("query", "@command.programFailed", ONLY_RUN),
    (
        "query",
        "@command.unavailable",
        "a query states what it could not compute as a fact's status: \"Each \
         semantic field is `{status, value}`. The status is `exact`, `recovered`, \
         or `unavailable` (with a `null` value)\" (05, \"Structural position and \
         semantic envelope\")",
    ),
    ("edit replace", "@command.testFailed", ONLY_TEST),
    ("edit replace", "@command.programFailed", ONLY_RUN),
    ("edit replace", "@command.unavailable", EDIT_UNAVAILABLE),
    ("edit insert", "@command.testFailed", ONLY_TEST),
    ("edit insert", "@command.programFailed", ONLY_RUN),
    ("edit insert", "@command.unavailable", EDIT_UNAVAILABLE),
    ("edit remove", "@command.testFailed", ONLY_TEST),
    ("edit remove", "@command.programFailed", ONLY_RUN),
    ("edit remove", "@command.unavailable", EDIT_UNAVAILABLE),
    ("edit plan", "@command.testFailed", ONLY_TEST),
    ("edit plan", "@command.programFailed", ONLY_RUN),
    ("edit plan", "@command.unavailable", EDIT_UNAVAILABLE),
    ("edit rename", "@command.testFailed", ONLY_TEST),
    ("edit rename", "@command.programFailed", ONLY_RUN),
    ("edit rename", "@command.unavailable", EDIT_UNAVAILABLE),
    ("edit imports", "@command.testFailed", ONLY_TEST),
    ("edit imports", "@command.programFailed", ONLY_RUN),
    ("edit imports", "@command.unavailable", EDIT_UNAVAILABLE),
    ("edit fix", "@command.testFailed", ONLY_TEST),
    ("edit fix", "@command.programFailed", ONLY_RUN),
    ("edit fix", "@command.unavailable", EDIT_UNAVAILABLE),
];

/// The results every supported command reaches through the output stage:
/// the exhausted envelope is `@command.diagnostics`, and a document the
/// serializer refuses is `@command.trap`.
const THROUGH_OUTPUT: [&str; 2] = ["@command.diagnostics", "@command.trap"];

// --- Trees -------------------------------------------------------------

/// `@app.math`.
const MATH: &str = "fn add\n  takes {left: I32 right: I32}\n  returns sum: I32\n  \
                    visibility @public\n  do\n    return (I32.add left right)\nendfn\n";

/// `@app.math` unformatted.
const MATH_UNFORMATTED: &str = "fn  add\n  takes {left: I32 right: I32}\n  returns sum: I32\n  \
                                visibility @public\n  do\n    return (I32.add left right)\nendfn\n";

/// `@app.deep`: one argument, a refutable `requires`, and a recursion that
/// exhausts memory.
const DEEP: &str = "fn double takes {n: I32} returns r: I32 do return (I32.add n n) endfn\n\
fn half takes {n: I32} returns r: I32 requires (Ordered.greater n 0i32) do return n endfn\n\
fn grow takes {n: I32} returns r: (List I32) do return (List.append (grow n) n) endfn\n";

/// A module that does not check.
const BAD: &str = "fn bad returns r: I32 do return true endfn\n";

/// The imports of a test module that calls `math.add`.
const PREAMBLE: &str = "use @std.assert\n\nuse @app.math\n\n";

const ADDS: &str =
    "test \"adds\" do (assert.equal 3i32 (math.add 1i32 2i32)) endtest\n";

/// A test that does not check: an argument of the wrong type.
const ADDS_ILL_TYPED: &str =
    "test \"adds\" do (assert.equal true (math.add 1i32 2i32)) endtest\n";

const ADDS_WRONG: &str =
    "test \"adds\" do (assert.equal 4i32 (math.add 1i32 2i32)) endtest\n";

/// A test whose closure reaches a form the checker does not support
/// (`test_command`'s `UNAVAILABLE`).
const OPEN_TEST: &str = "interface Holder(T)\n  given {T: Iter}\n  fn pick\n    \
                         takes {holder: Self source: T}\n    returns found: I32\n    \
                         do\n      let _ be (Iter.next source) endlet\n      \
                         return 1i32\n  endfn\nendinterface\n\n\
                         type Box of I32\n  impl (Holder (List I32))\n  endimpl\nendtype\n\n\
                         test \"open\" do (assert.equal 1i32 (Holder.pick (Box 1i32) [1i32])) \
                         endtest\n";

/// The same form in a function.
const OPEN: &str = "interface Holder(T)\n  given {T: Iter}\n  fn pick\n    \
                    takes {holder: Self source: T}\n    returns found: I32\n    \
                    do\n      let _ be (Iter.next source) endlet\n      \
                    return 1i32\n  endfn\nendinterface\n\n\
                    type Box of I32\n  impl (Holder (List I32))\n  endimpl\nendtype\n\n\
                    fn open returns r: I32 do return (Holder.pick (Box 1i32) [1i32]) endfn\n";

/// A test module that needs the import `lint` adds.
fn needs_import(name: &str) -> String {
    format!(
        "use @app.math\n\ntest \"{name}\" do assert.equal(3i32 math.add(1i32 2i32)) endtest\n"
    )
}

/// A binary target with a Git dependency.
const GIT_BINARY: &str = "{format = @project.v2 package = {name = \"hello\" version = \"0.1.0\"} \
                          targets = [{name = @app kind = @bin root = \"src/app\" entry = @app.main.main \
                          effects = [] grants = [=]}] dependencies = [\"money\" = {kind = @git git = \
                          \"https://example.com/money.git\" rev = \
                          \"0123456789abcdef0123456789abcdef01234567\"}]}";

/// A library target with a Git dependency.
const GIT_LIBRARY: &str = "{format = @project.v2 package = {name = \"hello\" version = \"0.1.0\"} \
                           targets = [{name = @app kind = @lib root = \"src/app\"}] \
                           dependencies = [\"money\" = {kind = @git git = \
                           \"https://example.com/money.git\" rev = \
                           \"0123456789abcdef0123456789abcdef01234567\"}]}";

/// The case trees of the edit commands.
fn cases() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/TOOL")
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("directory");
    for entry in std::fs::read_dir(from).expect("listing") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("kind").is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

/// The gate tree: a binary target, a test module, an approval of `@gate`,
/// and a path dependency.
const GATE: &str = "V2-TOOL-edit-replace-test-voids-approval";

/// A tree a line runs over.
#[derive(Clone, Copy, Debug)]
enum Tree {
    /// A library, `@app.math`, `@app.deep`, and a passing test.
    Lib,
    /// [`Tree::Lib`] with `@app.math` unformatted.
    Unformatted,
    /// [`Tree::Lib`] whose test fails.
    Failing,
    /// [`Tree::Lib`] with a module that does not check.
    Broken,
    /// [`Tree::Lib`] whose test does not check.
    BrokenTest,
    /// Two test modules, each missing the import `lint` adds.
    Imports,
    /// [`Tree::Imports`] with a module that does not check.
    ImportsBroken,
    /// A binary target whose entry returns 0.
    Bin,
    /// [`Tree::Bin`] whose entry returns 1.
    ExitOne,
    /// [`Tree::Bin`] with a module that does not check.
    BinBroken,
    /// A library with a Git dependency.
    Git,
    /// A binary target with a Git dependency.
    GitBin,
    /// A library whose module and test reach a form the checker does not
    /// support.
    Open,
    /// A project file of the wrong shape.
    BadProject,
    /// The gate tree.
    Gate,
    /// The case tree of `V2-TOOL-edit-fix-duplicate-root`.
    Duplicate,
}

impl Tree {
    fn build(self) -> TempDir {
        let label = format!("endings-{self:?}");
        let lib = |extra: &[(&str, &str)], math: &str, test: &str| {
            let tests = format!("{PREAMBLE}{test}");
            let mut files = vec![
                ("src/app/math.vib", math),
                ("src/app/deep.vib", DEEP),
                ("tests/math.vib", tests.as_str()),
            ];
            files.extend_from_slice(extra);
            TempDir::project(&label, LIBRARY, &files)
        };
        let imports = |extra: &[(&str, &str)]| {
            let (a, b) = (needs_import("a"), needs_import("b"));
            let mut files = vec![
                ("src/app/math.vib", MATH),
                ("tests/a.vib", a.as_str()),
                ("tests/b.vib", b.as_str()),
            ];
            files.extend_from_slice(extra);
            TempDir::project(&label, LIBRARY, &files)
        };
        let case = |case: &str| {
            let tree = TempDir::new(&label);
            copy(&cases().join(case).join("tree"), tree.path());
            tree
        };
        match self {
            Self::Lib => lib(&[], MATH, ADDS),
            Self::Unformatted => lib(&[], MATH_UNFORMATTED, ADDS),
            Self::Failing => lib(&[], MATH, ADDS_WRONG),
            Self::Broken => lib(&[("src/app/bad.vib", BAD)], MATH, ADDS),
            Self::BrokenTest => lib(&[], MATH, ADDS_ILL_TYPED),
            Self::Imports => imports(&[]),
            Self::ImportsBroken => imports(&[("src/app/bad.vib", BAD)]),
            Self::Bin => {
                TempDir::project(&label, BINARY, &[("src/app/main.vib", ENTRY)])
            }
            Self::ExitOne => TempDir::project(
                &label,
                BINARY,
                &[(
                    "src/app/main.vib",
                    &ENTRY.replace("ExitCode(0u8)", "ExitCode(1u8)"),
                )],
            ),
            Self::BinBroken => TempDir::project(
                &label,
                BINARY,
                &[("src/app/main.vib", ENTRY), ("src/app/bad.vib", BAD)],
            ),
            Self::Git => {
                TempDir::project(&label, GIT_LIBRARY, &[("src/app/math.vib", MATH)])
            }
            Self::GitBin => {
                TempDir::project(&label, GIT_BINARY, &[("src/app/main.vib", ENTRY)])
            }
            Self::Open => {
                let tests = format!("{PREAMBLE}{OPEN_TEST}");
                TempDir::project(
                    &label,
                    LIBRARY,
                    &[
                        ("src/app/math.vib", MATH),
                        ("src/app/open.vib", OPEN),
                        ("tests/math.vib", &tests),
                    ],
                )
            }
            Self::BadProject => TempDir::project(
                &label,
                "{format = @project.v2 package = 1u8}",
                &[("src/app/math.vib", MATH)],
            ),
            Self::Gate => case(GATE),
            Self::Duplicate => case("V2-TOOL-edit-fix-duplicate-root"),
        }
    }
}

// --- Running a line ----------------------------------------------------

/// The outcome of one JSON line run in this process.
struct Ran {
    code: i32,
    document: Value,
}

/// Runs `--format json` and `arguments` in `directory` in this process; the
/// envelope is validated against the command-result schema.
fn json(directory: &Path, arguments: &[&str]) -> Ran {
    let mut all = vec!["--format", "json"];
    all.extend_from_slice(arguments);
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let code = vibra_cli::run(
        all.iter().map(OsString::from),
        directory,
        &mut stdout,
        &mut stderr,
    );
    let text = String::from_utf8(stdout).expect("UTF-8");
    let document: Value = serde_json::from_str(text.trim_end())
        .unwrap_or_else(|error| panic!("{arguments:?}: {error}: {text}"));
    vibra_schema::validate_command_result(&document)
        .unwrap_or_else(|violation| panic!("{arguments:?}: {violation}: {document}"));
    Ran { code, document }
}

/// The exit code the result table gives `result`.
fn exit_of(result: &str) -> i32 {
    match result {
        "@command.ok" => 0,
        "@command.diagnostics" | "@command.testFailed" => 1,
        "@command.invalidInput" => 2,
        "@command.operationalFailure" => 3,
        "@command.unavailable" => 4,
        "@command.trap" => 5,
        "@command.programFailed" => 6,
        other => panic!("not a result: {other}"),
    }
}

/// The statuses the result table admits for `result`.
fn statuses_of(result: &str) -> &'static [&'static str] {
    match result {
        "@command.ok" => &["passed"],
        "@command.diagnostics" => &["refuted", "unknown"],
        "@command.testFailed" => &["refuted"],
        "@command.unavailable" => &["unsupported"],
        _ => &["unknown"],
    }
}

/// Checks `ran` is `result` with its exit and an admitted status.
fn assert_result(ran: &Ran, result: &str, context: &str) {
    let document = &ran.document;
    assert_eq!(document["result"], result, "{context}: {document}");
    assert_eq!(ran.code, exit_of(result), "{context}: {document}");
    let status = document["status"].as_str().expect("status");
    assert!(
        statuses_of(result).contains(&status),
        "{context}: status {status}: {document}"
    );
}

/// The interval between two tries of a command over a package a test holds
/// until the command ends.
const HELD_INTERVAL: std::time::Duration = std::time::Duration::from_millis(1);

/// Holds the package at the root of `tree` as another command would.
fn held(tree: &TempDir) -> Hold {
    let root = std::fs::canonicalize(tree.path()).expect("root");
    coordination::acquire(&root, std::slice::from_ref(&root), Mode::Exclusive)
        .expect("held")
}

/// The revision no snapshot has.
fn zero() -> String {
    format!("sha256:{}", "0".repeat(64))
}

/// `D(@i32, n)`.
fn int(n: i32) -> String {
    format!("{{format = @value.v2 typeInfo = @i32 value = {n}i32}}")
}

// --- Every command to every result -------------------------------------

/// How a row's line meets its tree.
#[derive(Clone, Copy, Debug)]
enum Meet {
    /// The line runs over the tree as built.
    Free,
    /// Another command holds the tree's package.
    Busy,
}

/// One line of [`rows`]: the tree, how it is met, the line, and the result
/// it gives.
struct Row {
    tree: Tree,
    meet: Meet,
    line: Vec<String>,
    result: &'static str,
}

fn row(tree: Tree, meet: Meet, line: &[&str], result: &'static str) -> Row {
    Row {
        tree,
        meet,
        line: line.iter().map(|word| (*word).to_owned()).collect(),
        result,
    }
}

/// The well-formed line of every supported command that answers
/// `@command.ok`, by command name, and its tree.
fn ok_lines() -> Vec<(&'static str, Tree, Vec<String>)> {
    let double = int(21);
    let lines: Vec<(&str, Tree, Vec<&str>)> = vec![
        ("help", Tree::Lib, vec!["help"]),
        ("reference", Tree::Lib, vec!["reference", "grammar"]),
        ("fmt", Tree::Lib, vec!["fmt", "src/app/math.vib"]),
        ("check", Tree::Lib, vec!["check"]),
        ("test", Tree::Lib, vec!["test"]),
        ("run", Tree::Bin, vec!["run"]),
        ("build", Tree::Bin, vec!["build"]),
        ("lint", Tree::Lib, vec!["lint"]),
        ("approve", Tree::Bin, vec!["approve", "@app"]),
        (
            "eval",
            Tree::Lib,
            vec!["eval", "@app.deep.double", "--arg", &double],
        ),
        ("query", Tree::Lib, vec!["query", "@app.math.add"]),
        (
            "edit replace",
            Tree::Lib,
            vec![
                "edit",
                "replace",
                "@app.math.add.do",
                "\"return I32.add(right left)\"",
            ],
        ),
        (
            "edit insert",
            Tree::Lib,
            vec![
                "edit",
                "insert",
                "@app.math",
                "\"fn one returns r: I32 do return 1i32 endfn\"",
            ],
        ),
        (
            "edit remove",
            Tree::Lib,
            vec!["edit", "remove", "@app.deep.half"],
        ),
        (
            "edit plan",
            Tree::Lib,
            vec![
                "edit",
                "plan",
                "[{kind = @replace subject = @app.math.add.do text = \"return I32.add(right left)\"}]",
            ],
        ),
        (
            "edit rename",
            Tree::Lib,
            vec!["edit", "rename", "@app.math.add", "plus"],
        ),
        (
            "edit imports",
            Tree::Lib,
            vec!["edit", "imports", "src/app/math.vib"],
        ),
        (
            "edit fix",
            Tree::Duplicate,
            vec!["edit", "fix", "@app.main.read"],
        ),
    ];
    lines
        .into_iter()
        .map(|(name, tree, line)| {
            (name, tree, line.into_iter().map(str::to_owned).collect())
        })
        .collect()
}

/// The mutating commands' names.
const MUTATING: [&str; 10] = [
    "fmt",
    "lint",
    "approve",
    "edit replace",
    "edit insert",
    "edit remove",
    "edit plan",
    "edit rename",
    "edit imports",
    "edit fix",
];

/// Every line of the matrix, by result.
fn rows() -> Vec<Row> {
    let mut rows = Vec::new();
    let zero = zero();
    for (name, tree, line) in ok_lines() {
        let words = line.iter().map(String::as_str).collect::<Vec<_>>();
        rows.push(row(tree, Meet::Free, &words, "@command.ok"));
        // A stale revision refuses every mutating command before its plan.
        if MUTATING.contains(&name) {
            let mut stale = words.clone();
            stale.extend(["--expect-revision", zero.as_str()]);
            rows.push(row(tree, Meet::Free, &stale, "@command.diagnostics"));
        }
        // A package another command holds is busy for every command that
        // reads a workspace. The busy forms of each line are the host
        // tests `edit_apply::every_line_over_a_held_package_is_busy` and
        // `edit_apply::every_command_that_takes_the_hold_has_its_busy_forms`
        // (Q68); this row is the busy ending of each command's envelope.
        if !matches!(name, "help" | "reference") {
            rows.push(row(tree, Meet::Busy, &words, "@command.operationalFailure"));
        }
        // An option the line does not take is malformed.
        let mut malformed = words.clone();
        malformed.push("--nosuch");
        rows.push(row(tree, Meet::Free, &malformed, "@command.invalidInput"));
    }
    let half = int(0);
    let one = int(1);
    let more: Vec<(Tree, Vec<&str>, &'static str)> = vec![
        // Diagnostics that prevent admission.
        (
            Tree::Broken,
            vec!["fmt", "src/app/bad.vib"],
            "@command.diagnostics",
        ),
        (Tree::Broken, vec!["check"], "@command.diagnostics"),
        (Tree::BrokenTest, vec!["test"], "@command.diagnostics"),
        (Tree::BinBroken, vec!["run"], "@command.diagnostics"),
        (Tree::BinBroken, vec!["build"], "@command.diagnostics"),
        (Tree::GitBin, vec!["build"], "@command.diagnostics"),
        (Tree::Lib, vec!["build"], "@command.invalidInput"),
        (
            Tree::Bin,
            vec!["build", "--target", "unlisted-vibra-platform"],
            "@command.operationalFailure",
        ),
        (Tree::Broken, vec!["lint"], "@command.diagnostics"),
        (
            Tree::BinBroken,
            vec!["approve", "@app"],
            "@command.diagnostics",
        ),
        (
            Tree::Lib,
            vec!["eval", "@app.deep.half", "--arg", &half],
            "@command.diagnostics",
        ),
        (
            Tree::BadProject,
            vec!["query", "@app.math.add"],
            "@command.diagnostics",
        ),
        // A failed test.
        (Tree::Failing, vec!["test"], "@command.testFailed"),
        // Ill-formed operands and subjects.
        (Tree::Lib, vec!["help", "nosuch"], "@command.invalidInput"),
        (
            Tree::Lib,
            vec!["reference", "nosuch"],
            "@command.invalidInput",
        ),
        (Tree::Lib, vec!["check", "@nosuch"], "@command.invalidInput"),
        (Tree::Lib, vec!["test", "@nosuch"], "@command.invalidInput"),
        (Tree::Lib, vec!["run"], "@command.invalidInput"),
        (Tree::Lib, vec!["lint", "@nosuch"], "@command.invalidInput"),
        (Tree::Lib, vec!["approve", "@app"], "@command.invalidInput"),
        (
            Tree::Lib,
            vec!["eval", "not a subject"],
            "@command.invalidInput",
        ),
        (
            Tree::Lib,
            vec!["query", "@app.math.nosuch"],
            "@command.invalidInput",
        ),
        (
            Tree::Lib,
            vec!["edit", "remove", "@app.math.nosuch"],
            "@command.invalidInput",
        ),
        (
            Tree::Lib,
            vec!["edit", "plan", "not operations"],
            "@command.invalidInput",
        ),
        (
            Tree::Lib,
            vec!["edit", "fix", "@app.math.add"],
            "@command.invalidInput",
        ),
        // A startup failure, and memory exhaustion.
        (Tree::Gate, vec!["run"], "@command.operationalFailure"),
        (
            Tree::Lib,
            vec!["eval", "@app.deep.grow", "--arg", &one],
            "@command.operationalFailure",
        ),
        // Forms outside the supported profile.
        (Tree::Git, vec!["check"], "@command.unavailable"),
        (Tree::Open, vec!["test"], "@command.unavailable"),
        (Tree::GitBin, vec!["run"], "@command.unavailable"),
        (Tree::Git, vec!["lint"], "@command.unavailable"),
        (
            Tree::GitBin,
            vec!["approve", "@app"],
            "@command.unavailable",
        ),
        (
            Tree::Open,
            vec!["eval", "@app.open.open"],
            "@command.unavailable",
        ),
        // A non-zero exit code of the program.
        (Tree::ExitOne, vec!["run"], "@command.programFailed"),
    ];
    for (tree, line, result) in more {
        rows.push(row(tree, Meet::Free, &line, result));
    }
    // A busy package met by a well-formed operand that needs the capture.
    for line in [
        &["test", "@tests.math.\"adds\""][..],
        &["check", "@app"],
        &["lint", "@app"],
        &["query", "@workspace"],
    ] {
        rows.push(row(
            Tree::Lib,
            Meet::Busy,
            line,
            "@command.operationalFailure",
        ));
    }
    // A fault decided from the arguments alone precedes the hold and is
    // invalid input whatever the package's state (Q68): a target is one
    // identifier, and a test selector ends in its string part.
    for line in [
        &["test", "@tests.math"][..],
        &["check", "@app.math"],
        &["lint", "@app.math"],
    ] {
        rows.push(row(Tree::Lib, Meet::Busy, line, "@command.invalidInput"));
    }
    rows
}

/// `ATK-schema-every-ending`, an edit whose resulting check holds only
/// `@tool.unavailable`: what the tool answers today, `@command.diagnostics`,
/// status `refuted`, the unavailability among the plan's
/// `resultingDiagnostics`, nothing written. Whether the status is the edit
/// table's "written, with resulting errors: refuted" or follows 07's
/// "Unavailable is not invalid" is a question open with the owner
/// (`docs/roadmap/v0.0.2/m3/exit.md`, "Open questions").
#[test]
fn atk_schema_every_ending_edit_over_unavailable_check() {
    let tree = Tree::Open.build();
    let before = tree_of(&tree);
    let ran = json(
        tree.path(),
        &[
            "edit",
            "replace",
            "@app.math.add.do",
            "\"return I32.add(right left)\"",
        ],
    );
    assert_result(
        &ran,
        "@command.diagnostics",
        "edit over an unavailable check",
    );
    assert_eq!(ran.document["status"], "refuted", "{}", ran.document);
    assert_eq!(ran.document["diagnostics"], json!([]), "{}", ran.document);
    let resulting = ran.document["payload"]["plan"]["resultingDiagnostics"]
        .as_array()
        .expect("resulting diagnostics")
        .iter()
        .map(|diagnostic| diagnostic["code"].as_str().expect("code"))
        .collect::<Vec<_>>();
    assert!(
        !resulting.is_empty()
            && resulting.iter().all(|code| *code == "@tool.unavailable"),
        "{}",
        ran.document
    );
    assert_eq!(tree_of(&tree), before);
}

/// The command name a line selects.
fn command_of(line: &[String]) -> String {
    let words = line.iter().map(String::as_str).collect::<Vec<_>>();
    LINES
        .iter()
        .filter(|candidate| !candidate.words.is_empty())
        .filter(|candidate| words.starts_with(candidate.words))
        .max_by_key(|candidate| candidate.words.len())
        .map(inventory::Line::name)
        .unwrap_or_else(|| panic!("no command line selects {line:?}"))
}

/// The names of the supported commands.
fn supported() -> Vec<String> {
    LINES
        .iter()
        .filter(|line| line.supported && !line.words.is_empty())
        .map(inventory::Line::name)
        .collect()
}

/// Runs every row of `result` and checks each answers it.
fn run_rows(result: &str) {
    let rows = rows();
    let selected = rows
        .iter()
        .filter(|row| row.result == result)
        .collect::<Vec<_>>();
    assert!(!selected.is_empty(), "no row reaches {result}");
    // Every row runs, and every row that fails is named at the end.
    let mut failed = Vec::new();
    for row in selected {
        let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_row(row, result);
        }));
        if let Err(cause) = checked {
            let message = cause
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| cause.downcast_ref::<&str>().map(|text| (*text).to_owned()))
                .unwrap_or_default();
            failed.push(message);
        }
    }
    assert!(
        failed.is_empty(),
        "{} rows failed:\n{}",
        failed.len(),
        failed.join("\n")
    );
}

/// Runs `row` and checks it answers `result`.
fn run_row(row: &Row, result: &str) {
    let tree = row.tree.build();
    let hold = matches!(row.meet, Meet::Busy).then(|| held(&tree));
    let words = row.line.iter().map(String::as_str).collect::<Vec<_>>();
    // A package held for the whole command is busy after the same tries
    // whatever the time between them.
    let interval = if hold.is_some() {
        HELD_INTERVAL
    } else {
        coordination::INTERVAL
    };
    let ran = coordination::with_interval(interval, || json(tree.path(), &words));
    drop(hold);
    let context = format!("{:?} {:?} {words:?}", row.tree, row.meet);
    assert_result(&ran, result, &context);
    assert_eq!(
        ran.document["command"],
        command_of(&row.line),
        "{context}: {}",
        ran.document
    );
    if matches!(row.meet, Meet::Busy) && result == "@command.operationalFailure" {
        assert_eq!(codes(&ran.document), ["@project.busy"], "{context}");
        assert_eq!(ran.document["workspaceRevision"], Value::Null, "{context}");
    }
}

/// `ATK-schema-every-ending`, the listing: every pair of a supported
/// command and a result is reached by a row or through the output stage,
/// or listed in [`UNREACHABLE`] with a sentence, and never both; every
/// supported command has a line that answers `@command.ok`.
#[test]
fn atk_schema_every_ending_listed() {
    let mut reached = BTreeSet::new();
    for row in rows() {
        reached.insert((command_of(&row.line), row.result.to_owned()));
    }
    let commands = supported();
    for command in &commands {
        for result in THROUGH_OUTPUT {
            reached.insert((command.clone(), result.to_owned()));
        }
    }
    let ok = ok_lines()
        .into_iter()
        .map(|(name, _, line)| {
            assert_eq!(command_of(&line), name, "{line:?}");
            name.to_owned()
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(
        ok,
        commands.iter().cloned().collect::<BTreeSet<_>>(),
        "one line per supported command"
    );
    let mut missing = Vec::new();
    for command in &commands {
        for result in RESULTS {
            let pair = (command.clone(), result.to_owned());
            let listed = UNREACHABLE
                .iter()
                .filter(|(name, unreached, _)| name == command && *unreached == result)
                .collect::<Vec<_>>();
            assert!(listed.len() <= 1, "{command} {result} listed twice");
            match (reached.contains(&pair), listed.first()) {
                (true, Some(_)) => panic!("{command} {result} is reached and listed"),
                (false, None) => missing.push(format!("{command} {result}")),
                (false, Some((_, _, sentence))) => {
                    assert!(!sentence.is_empty(), "{command} {result}");
                }
                (true, None) => {}
            }
        }
    }
    assert!(
        missing.is_empty(),
        "neither reached nor listed: {missing:#?}"
    );
    for (command, _, _) in UNREACHABLE {
        assert!(commands.iter().any(|name| name == command), "{command}");
    }
}

/// `ATK-schema-every-ending`: every command's line that answers
/// `@command.ok`.
#[test]
fn atk_schema_every_ending_ok() {
    run_rows("@command.ok");
}

/// `ATK-schema-every-ending`: static diagnostics, and every mutating
/// command refused under a stale revision before its plan.
#[test]
fn atk_schema_every_ending_diagnostics() {
    run_rows("@command.diagnostics");
}

/// `ATK-schema-every-ending`: a failed test.
#[test]
fn atk_schema_every_ending_test_failed() {
    run_rows("@command.testFailed");
}

/// `ATK-schema-every-ending`: every command with an option it does not
/// take, and the ill-formed operands and subjects.
#[test]
fn atk_schema_every_ending_invalid_input() {
    run_rows("@command.invalidInput");
}

/// `ATK-schema-every-ending`: every command that reads a workspace meets a
/// busy package; a startup failure; memory exhaustion.
#[test]
fn atk_schema_every_ending_operational_failure() {
    run_rows("@command.operationalFailure");
}

/// `ATK-schema-every-ending`: forms outside the supported profile.
#[test]
fn atk_schema_every_ending_unavailable() {
    run_rows("@command.unavailable");
}

/// `ATK-schema-every-ending`: a program's non-zero exit code.
#[test]
fn atk_schema_every_ending_program_failed() {
    run_rows("@command.programFailed");
}

// --- Through the output stage ------------------------------------------

/// The response the command of `arguments` computes in `directory`, on a
/// thread of the command stack's size, as `vibra_cli::run` dispatches it.
fn response(directory: &Path, arguments: &[String]) -> Response {
    let mut all = vec![OsString::from("--format"), OsString::from("json")];
    all.extend(arguments.iter().map(OsString::from));
    let Ok(invocation) = parse(&all, directory) else {
        panic!("{arguments:?} is well formed");
    };
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(COMMAND_STACK)
            .spawn_scoped(scope, || dispatch(&invocation))
            .expect("a command thread")
            .join()
            .expect("the command does not panic")
    })
}

/// [`vibra_cli::run`]'s dispatch of one supported line.
fn dispatch(invocation: &Invocation) -> Response {
    let line = invocation.line;
    match line.words {
        ["help"] => Response::new(
            invocation.globals.format,
            line.name(),
            CommandOutcome::Ok,
            Payload::Help(HelpPayload {
                usage: vibra_cli::help::usage(),
                capabilities: inventory::capabilities(),
            }),
        ),
        ["fmt"] => vibra_cli::fmt::run(invocation),
        ["check"] => vibra_cli::check::run(invocation),
        ["test"] => vibra_cli::test::run(invocation),
        ["run"] => vibra_cli::run::run(invocation),
        ["build"] => vibra_cli::build::run(invocation),
        ["lint"] => vibra_cli::lint::run(invocation),
        ["approve"] => vibra_cli::approve::run(invocation),
        ["eval"] => vibra_cli::eval::run(invocation),
        ["query"] => vibra_cli::query::run(invocation),
        ["reference"] => vibra_cli::reference::run(invocation),
        ["edit", "replace"] => vibra_cli::edit::replace::run(invocation),
        ["edit", "insert"] => vibra_cli::edit::insert::run(invocation),
        ["edit", "remove"] => vibra_cli::edit::remove::run(invocation),
        ["edit", "plan"] => vibra_cli::edit::plan::run(invocation),
        ["edit", "rename"] => vibra_cli::edit::rename::run(invocation),
        ["edit", "imports"] => vibra_cli::edit::imports::run(invocation),
        ["edit", "fix"] => vibra_cli::edit::fix::run(invocation),
        other => panic!("not a supported line: {other:?}"),
    }
}

/// What [`emit`] writes for `response` with `serialize`: the exit code and
/// the one document, validated.
fn emitted(
    response: &Response,
    serialize: &dyn Fn(&Envelope) -> Result<String, SchemaViolation>,
) -> (i32, Value) {
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let code = emit(response, &mut stdout, &mut stderr, serialize);
    let text = String::from_utf8(stdout).expect("UTF-8");
    let body = text.strip_suffix('\n').expect("one final newline");
    assert!(!body.contains('\n'), "one line");
    let document: Value = serde_json::from_str(body).expect("one JSON value");
    vibra_schema::validate_command_result(&document)
        .unwrap_or_else(|violation| panic!("{violation}: {document}"));
    (code, document)
}

/// The revision `response` names, as an envelope writes it.
fn revision_of(response: &Response) -> Value {
    response
        .workspace_revision
        .as_deref()
        .map_or(Value::Null, |revision| json!(revision))
}

/// The fields every exhausted envelope has (05, "Versioned envelope and
/// results"; Q28, Q58).
fn assert_exhausted(code: i32, document: &Value, command: &str) {
    assert_eq!(code, 1, "{command}: {document}");
    assert_eq!(document["command"], command);
    assert_eq!(document["result"], "@command.diagnostics", "{command}");
    assert_eq!(document["status"], "unknown", "{command}");
    assert_eq!(codes(document), ["@tool.limitExceeded"], "{command}");
    assert_eq!(
        document["diagnostics"][0]["primarySpan"]["sourceId"],
        Value::Null,
        "{command}"
    );
    assert_eq!(
        document["limits"]["reached"],
        json!(["outputBytes"]),
        "{command}"
    );
    assert_eq!(document["limits"]["complete"], false, "{command}");
}

/// `ATK-schema-every-ending`, the exhausted envelope of every command: the
/// response of each command's well-formed line, answered by its exhausted
/// envelope at the output stage, validates and is the exhausted envelope of
/// that command, with the command's revision.
#[test]
fn atk_schema_every_ending_exhausted() {
    for (name, tree, line) in ok_lines() {
        let tree = tree.build();
        let mut answered = response(tree.path(), &line);
        answered.exhausted = true;
        let (code, document) =
            emitted(&answered, &|envelope| envelope.to_validated_json());
        assert_exhausted(code, &document, name);
        assert_eq!(
            document["workspaceRevision"],
            revision_of(&answered),
            "{name}"
        );
    }
}

/// `ATK-schema-every-ending`, the trap envelope of every command: a
/// serializer that refuses the command's document makes the output stage
/// answer `@command.trap`, exit 5, status `unknown`, with the command's
/// name and revision, and that envelope validates.
#[test]
fn atk_schema_every_ending_trap() {
    for (name, tree, line) in ok_lines() {
        let tree = tree.build();
        let answered = response(tree.path(), &line);
        let first = Cell::new(true);
        let (code, document) = emitted(&answered, &|envelope| {
            if first.replace(false) {
                Err(SchemaViolation::new(
                    "command result",
                    vec!["refused by the test".to_owned()],
                ))
            } else {
                envelope.to_validated_json()
            }
        });
        assert_eq!(code, 5, "{name}: {document}");
        assert_eq!(document["command"], name);
        assert_eq!(document["result"], "@command.trap", "{name}");
        assert_eq!(document["status"], "unknown", "{name}");
        assert_eq!(
            document["workspaceRevision"],
            revision_of(&answered),
            "{name}"
        );
    }
}

// --- The outcome table of a mutating command (Q50) -----------------------

/// A writer of the outcome table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Writer {
    Edit,
    Fmt,
    Lint,
    Approve,
}

/// A row of the outcome table (05, "Versioned envelope and results").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    /// Written, with warnings only or none.
    Written,
    /// Written, with resulting errors.
    WrittenWithErrors,
    /// Refused before the first move.
    Refused,
    /// The largest result would exceed `outputBytes`.
    Exhausted,
    /// A busy package, or a failure before the first move.
    BeforeTheFirstMove,
    /// A move that failed after another succeeded.
    MoveAfterAnother,
    /// A directory flush that failed after a move.
    FlushFailed,
    /// Changed behind the tool after the replay.
    ChangedBehind,
    /// An ill-formed operand or subject.
    IllFormed,
}

const OUTCOMES: [Outcome; 9] = [
    Outcome::Written,
    Outcome::WrittenWithErrors,
    Outcome::Refused,
    Outcome::Exhausted,
    Outcome::BeforeTheFirstMove,
    Outcome::MoveAfterAnother,
    Outcome::FlushFailed,
    Outcome::ChangedBehind,
    Outcome::IllFormed,
];

/// The sentence that makes `outcome` unreachable for `writer`, if one
/// does.
fn q50_unreachable(writer: Writer, outcome: Outcome) -> Option<&'static str> {
    match (writer, outcome) {
        (Writer::Fmt, Outcome::WrittenWithErrors) => Some(
            "`fmt`'s outcome \"diagnostics prevent writing\" has `written: false` \
             (05, \"Formatting\")",
        ),
        (Writer::Approve, Outcome::WrittenWithErrors) => Some(
            "`approve --write` writes \"after a check in which every error but the \
             approval diagnostics of this target refuses\" (Q8)",
        ),
        (Writer::Fmt | Writer::Approve, Outcome::MoveAfterAnother) => Some(
            "\"`fmt` and `approve` write one document\" (05, \"Versioned envelope \
             and results\"), so no move follows another",
        ),
        _ => None,
    }
}

/// Every entry beneath `directory`, the coordination files included when
/// `coordination`, by its path with `/` separators: a directory as `None`,
/// a file as its bytes.
fn contents(directory: &Path, coordination: bool) -> BTreeMap<String, Option<Vec<u8>>> {
    let mut found = BTreeMap::new();
    let mut pending = vec![directory.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in std::fs::read_dir(&next).expect("listing") {
            let path = entry.expect("entry").path();
            let relative = path
                .strip_prefix(directory)
                .expect("beneath")
                .to_string_lossy()
                .replace('\\', "/");
            if path.is_dir() {
                found.insert(relative, None);
                pending.push(path);
            } else if coordination
                || path.file_name().is_some_and(|name| name != ".vibra-lock")
            {
                found.insert(relative, Some(std::fs::read(&path).expect("bytes")));
            }
        }
    }
    found
}

/// The tree's entries but its coordination files, which a writer creates.
fn tree_of(tree: &TempDir) -> BTreeMap<String, Option<Vec<u8>>> {
    contents(tree.path(), false)
}

/// The `[written, durable]` of each document a writer's envelope states.
fn documents(writer: Writer, document: &Value) -> Vec<(bool, bool)> {
    let payload = &document["payload"];
    let pair = |entry: &Value| {
        (
            entry["written"].as_bool().expect("written"),
            entry["durable"].as_bool().expect("durable"),
        )
    };
    match writer {
        Writer::Edit | Writer::Lint => payload["plan"]["documents"]
            .as_array()
            .expect("documents")
            .iter()
            .map(pair)
            .collect(),
        Writer::Fmt | Writer::Approve => vec![pair(payload)],
    }
}

/// `applied`, for the writers that carry it.
fn applied(writer: Writer, document: &Value) -> Option<bool> {
    matches!(writer, Writer::Edit | Writer::Lint)
        .then(|| document["payload"]["applied"].as_bool().expect("applied"))
}

/// The tree and the write line of `writer` that writes with warnings only
/// or none: two documents for the writers that write several.
fn write_line(writer: Writer) -> (Tree, Vec<&'static str>) {
    match writer {
        Writer::Edit => (
            Tree::Lib,
            vec![
                "edit",
                "plan",
                "[{kind = @replace subject = @app.math.add.do text = \"return I32.add(right left)\"} \
                 {kind = @replace subject = @app.deep.double.do text = \"return I32.mul(n 2i32)\"}]",
                "--write",
            ],
        ),
        Writer::Fmt => (
            Tree::Unformatted,
            vec!["fmt", "src/app/math.vib", "--write"],
        ),
        Writer::Lint => (Tree::Imports, vec!["lint", "--write"]),
        Writer::Approve => (Tree::Bin, vec!["approve", "@app", "--write"]),
    }
}

/// A module of [`write_line`]'s tree that the write leaves unedited.
fn unedited(writer: Writer) -> &'static str {
    match writer {
        Writer::Edit | Writer::Fmt => "tests/math.vib",
        Writer::Lint => "src/app/math.vib",
        Writer::Approve => "src/app/main.vib",
    }
}

fn failure() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::PermissionDenied, "injected by the test")
}

/// A line of `writer` over the gate tree `tree` whose result would void the
/// current approval of `@gate`, pinned to it; the tree is prepared so that
/// the approval is current and the write changes a file it pins.
fn denied_line(writer: Writer, tree: &TempDir) -> Vec<String> {
    // Changes a file the approval pins and renews the approval over it.
    let renewed = |path: &str, changed: &str| {
        let original = tree.read(path);
        tree.write(path, changed);
        let approval = tree.read("approvals/gate.vibon");
        tree.write(
            "approvals/gate.vibon",
            &approval
                .replace(&digest(original.as_bytes()), &digest(changed.as_bytes())),
        );
    };
    let line: Vec<&str> = match writer {
        Writer::Edit => vec![
            "edit",
            "replace",
            "@tests.helpers.label.do",
            "\"return \\\"other\\\"\"",
            "--write",
        ],
        Writer::Fmt => {
            let changed =
                tree.read("tests/helpers.vib")
                    .replacen("fn label", "fn  label", 1);
            renewed("tests/helpers.vib", &changed);
            vec!["fmt", "tests/helpers.vib", "--write"]
        }
        Writer::Lint => {
            // A test that needs the import `lint` adds.
            let changed = format!(
                "{}\ntest \"assert\" do assert.equal(1i32 1i32) endtest\n",
                tree.read("tests/helpers.vib")
            );
            renewed("tests/helpers.vib", &changed);
            vec!["lint", "--write"]
        }
        Writer::Approve => vec!["approve", "@gate", "--write"],
    };
    let pin = digest(tree.read("approvals/gate.vibon").as_bytes());
    let mut line = line.into_iter().map(str::to_owned).collect::<Vec<_>>();
    line.extend(["--expect-approval".to_owned(), pin]);
    line
}

/// Runs `line` over a fresh `tree`, checks it answers `result` with its exit
/// and status, and returns the tree, its entries before the line, and the
/// answer.
fn outcome_line(
    tree: Tree,
    line: &[&str],
    result: &str,
) -> (TempDir, BTreeMap<String, Option<Vec<u8>>>, Ran) {
    let tree = tree.build();
    let before = tree_of(&tree);
    let ran = json(tree.path(), line);
    assert_result(&ran, result, &format!("{line:?}"));
    (tree, before, ran)
}

/// Drives `writer` to `outcome` and checks its row of the outcome table.
#[allow(clippy::too_many_lines)]
fn q50(writer: Writer, outcome: Outcome) {
    let context = format!("{writer:?} {outcome:?}");
    let (tree, line) = write_line(writer);
    match outcome {
        Outcome::Written => {
            let (_, _, ran) = outcome_line(tree, &line, "@command.ok");
            assert_eq!(ran.document["status"], "passed", "{context}");
            let written = documents(writer, &ran.document);
            let expected = match writer {
                Writer::Edit | Writer::Lint => 2,
                Writer::Fmt | Writer::Approve => 1,
            };
            assert_eq!(written, vec![(true, true); expected], "{context}");
            assert_ne!(applied(writer, &ran.document), Some(false), "{context}");
        }
        Outcome::WrittenWithErrors => {
            let (tree, line) = match writer {
                Writer::Edit => (
                    Tree::Lib,
                    vec![
                        "edit",
                        "replace",
                        "@app.math.add.do",
                        "\"return true\"",
                        "--write",
                    ],
                ),
                Writer::Lint => (Tree::ImportsBroken, line),
                Writer::Fmt | Writer::Approve => unreachable!("{context}"),
            };
            let (_, _, ran) = outcome_line(tree, &line, "@command.diagnostics");
            assert_eq!(ran.document["status"], "refuted", "{context}");
            let written = documents(writer, &ran.document);
            assert!(
                !written.is_empty() && written.iter().all(|&(written, _)| written),
                "{context}: {}",
                ran.document
            );
            assert_eq!(applied(writer, &ran.document), Some(true), "{context}");
        }
        Outcome::Refused => {
            let zero = zero();
            let with = |extra: &[&str]| {
                line.iter()
                    .chain(extra)
                    .map(|word| (*word).to_owned())
                    .collect::<Vec<_>>()
            };
            let mut refusals = vec![
                (tree, with(&["--expect-revision", &zero]), "@tool.stalePlan"),
                (
                    tree,
                    with(&["--expect-approval", &zero]),
                    "@project.staleApproval",
                ),
            ];
            if writer == Writer::Edit {
                let twice = "[{kind = @replace subject = @app.math.add.do text = \"return left\"} \
                             {kind = @replace subject = @app.math.add.do text = \"return right\"}]";
                refusals.push((
                    Tree::Lib,
                    ["edit", "plan", twice, "--write"]
                        .map(str::to_owned)
                        .to_vec(),
                    "@tool.invalidPlan",
                ));
                refusals.push((
                    Tree::Lib,
                    [
                        "edit",
                        "replace",
                        "@app.math.add.do",
                        "\"return 1i32 endfn fn x returns r: I32 do return 2i32\"",
                        "--write",
                    ]
                    .map(str::to_owned)
                    .to_vec(),
                    "@syntax.invalidForm",
                ));
            }
            for (tree, line, code) in refusals {
                let words = line.iter().map(String::as_str).collect::<Vec<_>>();
                let (tree, before, ran) =
                    outcome_line(tree, &words, "@command.diagnostics");
                assert_eq!(ran.document["status"], "refuted", "{context} {code}");
                assert_eq!(codes(&ran.document), [code], "{context}: {}", ran.document);
                assert_eq!(tree_of(&tree), before, "{context} {code}");
            }
            // The pin of an approval the result would void.
            let gate = Tree::Gate.build();
            let line = denied_line(writer, &gate);
            let words = line.iter().map(String::as_str).collect::<Vec<_>>();
            let before = tree_of(&gate);
            let ran = json(gate.path(), &words);
            assert_result(
                &ran,
                "@command.diagnostics",
                &format!("{context} {words:?}"),
            );
            assert_eq!(ran.document["status"], "refuted", "{context}");
            assert_eq!(
                codes(&ran.document),
                ["@tool.actionDenied"],
                "{context}: {}",
                ran.document
            );
            assert_eq!(tree_of(&gate), before, "{context}: denied");
        }
        Outcome::Exhausted => {
            // The writer's preview, answered by its exhausted envelope: "for a
            // preview as for the write: nothing written".
            let tree = tree.build();
            let before = tree_of(&tree);
            let preview = line
                .iter()
                .filter(|word| **word != "--write")
                .map(|word| (*word).to_owned())
                .collect::<Vec<_>>();
            let mut answered = response(tree.path(), &preview);
            answered.exhausted = true;
            let (code, document) =
                emitted(&answered, &|envelope| envelope.to_validated_json());
            assert_exhausted(code, &document, &command_of(&preview));
            assert_eq!(tree_of(&tree), before, "{context}");
        }
        Outcome::BeforeTheFirstMove => {
            // A busy package.
            let built = tree.build();
            let before = tree_of(&built);
            let hold = held(&built);
            let ran = coordination::with_interval(HELD_INTERVAL, || {
                json(built.path(), &line)
            });
            drop(hold);
            assert_result(&ran, "@command.operationalFailure", &context);
            assert_eq!(codes(&ran.document), ["@project.busy"], "{context}");
            assert_eq!(tree_of(&built), before, "{context}: busy");
            // A failure before the first move: the reserved file of the
            // first document cannot be created.
            let built = tree.build();
            let before = tree_of(&built);
            let _hook = hook::install(built.path(), |point| match point {
                Point::Stage(_) => Err(failure()),
                _ => Ok(()),
            });
            let ran = json(built.path(), &line);
            assert_result(&ran, "@command.operationalFailure", &context);
            assert!(
                documents(writer, &ran.document)
                    .iter()
                    .all(|&(written, _)| !written),
                "{context}: {}",
                ran.document
            );
            assert_ne!(applied(writer, &ran.document), Some(true), "{context}");
            // No document is written; a write "creates a directory only for a
            // module or an `approvals/` the plan creates" (Q17), which the
            // failure may leave.
            let after = tree_of(&built);
            let files = |entries: &BTreeMap<String, Option<Vec<u8>>>| {
                entries
                    .iter()
                    .filter(|(_, bytes)| bytes.is_some())
                    .map(|(path, bytes)| (path.clone(), bytes.clone()))
                    .collect::<BTreeMap<_, _>>()
            };
            assert_eq!(files(&after), files(&before), "{context}: staged");
            for (path, bytes) in &after {
                assert!(
                    before.contains_key(path)
                        || (bytes.is_none() && path == "approvals"),
                    "{context}: {path} was created"
                );
            }
        }
        Outcome::MoveAfterAnother => {
            let built = tree.build();
            let moves = Arc::new(AtomicUsize::new(0));
            let seen = Arc::clone(&moves);
            let _hook = hook::install(built.path(), move |point| match point {
                Point::Move(_) if seen.fetch_add(1, Ordering::SeqCst) == 1 => {
                    Err(failure())
                }
                _ => Ok(()),
            });
            let ran = json(built.path(), &line);
            assert_result(&ran, "@command.operationalFailure", &context);
            assert_eq!(moves.load(Ordering::SeqCst), 2, "{context}");
            let mut written = documents(writer, &ran.document);
            written.sort_unstable();
            assert_eq!(
                written,
                [(false, false), (true, true)],
                "{context}: {}",
                ran.document
            );
            assert_eq!(applied(writer, &ran.document), Some(false), "{context}");
        }
        Outcome::FlushFailed => {
            let built = tree.build();
            let _hook = hook::install(built.path(), |point| match point {
                Point::Flush(_) => Err(failure()),
                _ => Ok(()),
            });
            let ran = json(built.path(), &line);
            assert_result(&ran, "@command.operationalFailure", &context);
            let written = documents(writer, &ran.document);
            assert_eq!(
                written
                    .iter()
                    .filter(|&&bits| bits == (true, false))
                    .count(),
                1,
                "{context}: {}",
                ran.document
            );
            assert!(
                written.iter().all(|&bits| bits != (true, true)),
                "{context}: the write stops at the failed flush"
            );
        }
        Outcome::ChangedBehind => {
            // Another program changes a module the write leaves unedited once
            // the first reserved file exists.
            let built = tree.build();
            let path = built.join(unedited(writer));
            let once = AtomicBool::new(false);
            let _hook = hook::install(built.path(), move |point| {
                if matches!(point, Point::Stage(_))
                    && !once.swap(true, Ordering::SeqCst)
                {
                    let mut bytes = std::fs::read(&path)?;
                    bytes.extend_from_slice(b"// changed by another program\n");
                    std::fs::write(&path, bytes)?;
                }
                Ok(())
            });
            let ran = json(built.path(), &line);
            assert_result(&ran, "@command.operationalFailure", &context);
            assert_eq!(
                codes(&ran.document),
                ["@tool.stalePlan"],
                "{context}: {}",
                ran.document
            );
            assert!(
                documents(writer, &ran.document)
                    .iter()
                    .all(|&(written, _)| written),
                "{context}: {}",
                ran.document
            );
            // `complete` is a field of a plan and of `fmt`'s payload;
            // `approve`'s payload has none (05, "Command payloads").
            let complete = match writer {
                Writer::Edit | Writer::Lint => {
                    Some(&ran.document["payload"]["plan"]["complete"])
                }
                Writer::Fmt => Some(&ran.document["payload"]["complete"]),
                Writer::Approve => {
                    assert_eq!(
                        ran.document["payload"].get("complete"),
                        None,
                        "{context}"
                    );
                    None
                }
            };
            if let Some(complete) = complete {
                assert_eq!(complete, false, "{context}: {}", ran.document);
            }
        }
        Outcome::IllFormed => {
            let (tree, line) = match writer {
                Writer::Edit => (
                    Tree::Lib,
                    vec![
                        "edit",
                        "replace",
                        "not a subject",
                        "\"return 1i32\"",
                        "--write",
                    ],
                ),
                Writer::Fmt => (
                    Tree::Lib,
                    vec!["fmt", "src/app/math.vib", "--write", "--nosuch"],
                ),
                Writer::Lint => (Tree::Lib, vec!["lint", "@nosuch", "--write"]),
                Writer::Approve => (Tree::Lib, vec!["approve", "@app", "--write"]),
            };
            let (tree, before, ran) =
                outcome_line(tree, &line, "@command.invalidInput");
            assert_eq!(ran.document["workspaceRevision"], Value::Null, "{context}");
            assert_eq!(ran.document["diagnostics"], json!([]), "{context}");
            assert_eq!(tree_of(&tree), before, "{context}");
        }
    }
}

/// Every row of the outcome table for `writer`: reached, or listed by
/// [`q50_unreachable`] with its sentence.
fn q50_writer(writer: Writer) {
    for outcome in OUTCOMES {
        match q50_unreachable(writer, outcome) {
            Some(sentence) => assert!(!sentence.is_empty()),
            None => q50(writer, outcome),
        }
    }
}

/// `ATK-schema-every-ending`, the outcome table for `edit`.
#[test]
fn atk_schema_every_ending_q50_edit() {
    q50_writer(Writer::Edit);
}

/// `ATK-schema-every-ending`, the outcome table for `fmt`.
#[test]
fn atk_schema_every_ending_q50_fmt() {
    q50_writer(Writer::Fmt);
}

/// `ATK-schema-every-ending`, the outcome table for `lint`.
#[test]
fn atk_schema_every_ending_q50_lint() {
    q50_writer(Writer::Lint);
}

/// `ATK-schema-every-ending`, the outcome table for `approve`.
#[test]
fn atk_schema_every_ending_q50_approve() {
    q50_writer(Writer::Approve);
}

// --- Read-only at the exit ---------------------------------------------

/// The lines that read the workspace or preview a write, over the gate
/// tree: step 19's lines and a line of every other command of the surface
/// at the exit.
const PREVIEWS: &[&[&str]] = &[
    &["help"],
    &["check"],
    &["lint"],
    &["query", "@gate.tally.line"],
    &["eval", "@gate.tally.describe"],
    &["test"],
    &["reference", "grammar"],
    &["fmt", "src/gate/tally.vib"],
    &["fmt", "project.vibon"],
    &["edit", "replace", "@gate.tally.title.do", "\"return name\""],
    &[
        "edit",
        "insert",
        "@gate.tally",
        "\"fn one returns r: I32 do return 1i32 endfn\"",
    ],
    &["edit", "remove", "@gate.tally.describe"],
    &[
        "edit",
        "plan",
        "[{kind = @replace subject = @gate.tally.title.do text = \"return name\"}]",
    ],
    &["edit", "rename", "@gate.tally.title", "heading"],
    &["edit", "imports", "src/gate/tally.vib"],
    &["edit", "fix", "@gate.tally.line"],
    &["approve", "@gate"],
    &["project", "init"],
    &["project", "inspect"],
    &["project", "add", "dependency", "other"],
    &["project", "remove", "dependency", "gatePure"],
    &["project", "sync"],
    &["mcp"],
];

/// Running the entry can change the tree. Build also writes, by publishing a pair.
const NOT_A_PREVIEW: (&str, &str) = (
    "run",
    "`run` runs the target's program, whose grants may write: it previews \
     nothing (05, \"Program arguments, execution and evaluation\")",
);

/// The read-only comparison of step 19 (Q17) over every preview the surface
/// has at the exit: each line answers, and the listing and every byte of
/// the gate tree, a leftover reserved file and the coordination files
/// included, are as they were. Every line except `run` and `build` has a
/// line here.
#[test]
fn every_preview_at_the_exit_leaves_the_tree() {
    for line in LINES.iter().filter(|line| !line.words.is_empty()) {
        if line.words == ["build"] {
            // Build has no preview. See installed_build for both a
            // selected generation and a refused publication.
            assert!(!line.options.iter().any(|option| option.name == "--write"));
            continue;
        }
        if line.name() == NOT_A_PREVIEW.0 {
            assert!(!NOT_A_PREVIEW.1.is_empty());
            continue;
        }
        assert!(
            PREVIEWS
                .iter()
                .any(|preview| preview.starts_with(line.words)),
            "no preview of `{}`",
            line.name()
        );
    }
    for coordinated in [false, true] {
        let tree = Tree::Gate.build();
        tree.write("src/gate/.tally.vib.vibra-publish", "fn half");
        if coordinated {
            tree.write(".vibra-lock", "");
            tree.write("gate-pure/.vibra-lock", "");
        }
        let before = contents(tree.path(), true);
        for line in PREVIEWS {
            let ran = json(tree.path(), line);
            assert_ne!(
                ran.document["result"], "@command.trap",
                "{line:?}: {}",
                ran.document
            );
            assert_ne!(ran.code, 3, "{line:?}: {}", ran.document);
            assert_eq!(
                contents(tree.path(), true),
                before,
                "{line:?} changed the tree (coordinated: {coordinated})"
            );
        }
        assert_eq!(before.contains_key(".vibra-lock"), coordinated);
    }
}
