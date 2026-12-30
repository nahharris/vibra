//! `vibra lint [TARGET] [--write]` (M3 step 34): the check `check` runs
//! over the same coverage, followed by one plan of every safe fix it
//! offers, previewed or written through the path every edit shares
//! (`docs/spec/05-tooling.md`, "Command surface", "Versioned envelope and
//! results", and "Command payloads"; `docs/roadmap/v0.0.2/m3/spec-questions.md`,
//! Q22, Q40, Q47, Q50). Every envelope is run in this process, so a hook
//! of the coordination module reaches it, and validates against the
//! command-result schema.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use vibra_cli::render::with_output_limit;
use vibra_workspace::edit::coordination::hook::{self, Point};
use vibra_workspace::edit::plan::digest;

use crate::approve::{approve_in, gate_copy};
use crate::support::{TempDir, codes};

const CLEAN: &str = "V2-TOOL-lint-clean";
const TWO: &str = "V2-TOOL-lint-two-fixes";
const TARGET: &str = "V2-TOOL-lint-target";
const UNSAFE: &str = "V2-TOOL-lint-unsafe-left";
const PINNED: &str = "V2-TOOL-lint-pinned-voids";

/// The tree of one fix: a test module without the assert import.
const ONE: &str = "V2-TOOL-fix-capability-missing-import";

/// The approval of `@gate` in the gate trees.
const GATE: &str = "approvals/gate.vibon";

/// The cases of the tooling commands.
fn cases() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/TOOL")
}

/// Copies the directory `from` and everything below it to `to`.
fn copy_directory(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("directory");
    for entry in std::fs::read_dir(from).expect("listing") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("kind").is_dir() {
            copy_directory(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

/// A temporary copy of the tree of `case`.
fn case_tree(case: &str) -> TempDir {
    let directory = TempDir::new(&format!("lint-{case}"));
    copy_directory(&cases().join(case).join("tree"), directory.path());
    directory
}

/// The outcome of one line run in this process.
struct Line {
    code: i32,
    document: Value,
    stdout: String,
}

/// Runs `arguments` in `directory` in this process; a JSON envelope must
/// validate.
fn line(directory: &Path, arguments: &[&str]) -> Line {
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let code = vibra_cli::run(
        arguments.iter().map(std::ffi::OsString::from),
        directory,
        &mut stdout,
        &mut stderr,
    );
    let stdout = String::from_utf8(stdout).expect("UTF-8");
    let document = if arguments.first() == Some(&"--format") {
        let value: Value =
            serde_json::from_str(stdout.trim_end()).expect("one envelope");
        vibra_schema::validate_command_result(&value)
            .unwrap_or_else(|violation| panic!("{arguments:?}: {violation}: {value}"));
        value
    } else {
        Value::Null
    };
    Line {
        code,
        document,
        stdout,
    }
}

/// The JSON envelope of `lint` with `arguments` in `directory`, and its exit
/// code.
fn lint(directory: &Path, arguments: &[&str]) -> (i32, Value) {
    let mut all = vec!["--format", "json", "lint"];
    all.extend_from_slice(arguments);
    let answer = line(directory, &all);
    (answer.code, answer.document)
}

/// The envelope of `check` in `directory`.
fn check(directory: &Path) -> Value {
    line(directory, &["--format", "json", "check"]).document
}

/// The paths of the documents of the plan of `document`, in order.
fn paths(document: &Value) -> Vec<String> {
    document["payload"]["plan"]["documents"]
        .as_array()
        .expect("documents")
        .iter()
        .map(|entry| entry["path"].as_str().expect("a path").to_owned())
        .collect()
}

/// The `(written, durable)` bits of the documents of the plan of
/// `document`, in order.
fn bits(document: &Value) -> Vec<(bool, bool)> {
    document["payload"]["plan"]["documents"]
        .as_array()
        .expect("documents")
        .iter()
        .map(|entry| {
            (
                entry["written"].as_bool().expect("written"),
                entry["durable"].as_bool().expect("durable"),
            )
        })
        .collect()
}

/// The codes of the resulting diagnostics of the plan of `document`.
fn resulting(document: &Value) -> Vec<String> {
    document["payload"]["plan"]["resultingDiagnostics"]
        .as_array()
        .expect("resulting diagnostics")
        .iter()
        .map(|diagnostic| diagnostic["code"].as_str().expect("a code").to_owned())
        .collect()
}

/// The `{target, state}` of each approval an envelope states.
fn states(document: &Value) -> Vec<(String, String)> {
    document["approvals"]
        .as_array()
        .expect("approvals")
        .iter()
        .map(|state| {
            (
                state["target"].as_str().expect("a target").to_owned(),
                state["state"].as_str().expect("a state").to_owned(),
            )
        })
        .collect()
}

/// Every file below `directory` with its bytes, but the coordination files
/// a writer leaves.
fn contents(directory: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut pending = vec![directory.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in std::fs::read_dir(&next).expect("listing") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if !path.to_string_lossy().ends_with(".vibra-lock") {
                let name = path
                    .strip_prefix(directory)
                    .expect("below")
                    .to_string_lossy()
                    .replace('\\', "/");
                found.push((name, std::fs::read(&path).expect("bytes")));
            }
        }
    }
    found.sort();
    found
}

/// An injected failure.
fn failure() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::PermissionDenied, "injected by the test")
}

/// `help` lists `lint` as supported, offering the check's operation and the
/// edit's, and the documents an edit emits.
#[test]
fn help_lists_lint_as_supported() {
    let answer = line(Path::new("."), &["--format", "json", "help"]);
    assert_eq!(answer.code, 0);
    let lint = answer.document["payload"]["capabilities"]
        .as_array()
        .expect("capabilities")
        .iter()
        .find(|capability| capability["command"] == "lint")
        .expect("lint")
        .clone();
    assert_eq!(lint["supported"], true);
    assert_eq!(lint["operations"], json!(["workspaceCheck", "edit"]));
    assert_eq!(lint["profiles"], json!(["staticV2", "toolingV2"]));
    assert_eq!(
        lint["schemaIds"],
        json!([
            vibra_schema::COMMAND_RESULT_SCHEMA_ID,
            vibra_schema::DIAGNOSTIC_SCHEMA_ID,
            vibra_schema::EDIT_PLAN_SCHEMA_ID
        ])
    );
    let usage = line(Path::new("."), &["help"]).stdout;
    assert!(
        usage
            .lines()
            .any(|line| line.ends_with("lint [TARGET] [--write]")),
        "{usage}"
    );
}

/// `V2-TOOL-lint-clean`: a check with nothing to fix answers as `check`
/// does, `@command.ok`, `accepted: true`, `plan: null`, nothing to write so
/// `applied: true` and the snapshot's revision; `--write` answers the same
/// and writes nothing.
#[test]
fn v2_tool_lint_clean() {
    let tree = case_tree(CLEAN);
    let before = contents(tree.path());
    for arguments in [&[][..], &["--write"]] {
        let (code, document) = lint(tree.path(), arguments);
        assert_eq!(code, 0, "{arguments:?}: {document}");
        assert_eq!(document["result"], "@command.ok");
        assert_eq!(document["status"], "passed");
        assert_eq!(document["diagnostics"], json!([]));
        assert_eq!(
            document["payload"],
            json!({
                "accepted": true,
                "plan": null,
                "applied": true,
                "resultingRevision": document["workspaceRevision"].clone(),
            })
        );
        assert_eq!(
            document["workspaceRevision"],
            check(tree.path())["workspaceRevision"]
        );
    }
    assert_eq!(contents(tree.path()), before);
}

/// `V2-TOOL-lint-two-fixes` (the chapter's reading, Q22 as refined by Q50):
/// the duplicate root and the missing import are both fixed by one plan of
/// two edits over two documents, in path order; its result has no error,
/// so the preview is `@command.ok` and `accepted: true`. The removal states
/// a `@witness` and no `@claim`; the insertion states no postcondition.
#[test]
fn v2_tool_lint_two_fixes() {
    let tree = case_tree(TWO);
    let before = contents(tree.path());
    let checked = check(tree.path());
    assert_eq!(
        codes(&checked),
        ["@effect.duplicateRoot", "@module.missingRequiredImport"]
    );
    let (code, document) = lint(tree.path(), &[]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["diagnostics"], json!([]));
    let payload = &document["payload"];
    assert_eq!(payload["accepted"], true);
    assert_eq!(payload["applied"], false);
    assert_eq!(payload["resultingRevision"], Value::Null);
    assert_eq!(paths(&document), ["src/app/main.vib", "tests/smoke.vib"]);
    assert_eq!(payload["plan"]["edits"].as_array().expect("edits").len(), 2);
    assert_eq!(payload["plan"]["operations"], json!([]));
    assert_eq!(resulting(&document), Vec::<String>::new());
    let kinds = payload["plan"]["postconditions"]
        .as_array()
        .expect("postconditions")
        .iter()
        .map(|fact| fact["kind"].as_str().expect("a kind"))
        .collect::<Vec<_>>();
    assert_eq!(kinds, ["@witness"]);
    assert_eq!(document["workspaceRevision"], checked["workspaceRevision"]);
    assert_eq!(contents(tree.path()), before, "a preview writes nothing");
}

/// Two tests of one module that lack the assert import: 07 reports the
/// module once, at its first test's name, so the plan has one edit and one
/// insertion, which repairs the module.
#[test]
fn two_tests_of_one_module_make_one_edit() {
    let tree = case_tree(ONE);
    tree.write(
        "tests/smoke.vib",
        "test \"starts\"\n  do\nendtest\n\ntest \"stops\"\n  do\nendtest\n",
    );
    let checked = check(tree.path());
    assert_eq!(codes(&checked), ["@module.missingRequiredImport"]);
    assert_eq!(checked["diagnostics"][0]["primarySpan"]["start"], 5);
    let (code, document) = lint(tree.path(), &[]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(paths(&document), ["tests/smoke.vib"]);
    let edits = document["payload"]["plan"]["edits"]
        .as_array()
        .expect("edits");
    assert_eq!(edits.len(), 1, "{document}");
    let replacement = edits[0]["replacement"].as_str().expect("a replacement");
    assert_eq!(replacement.matches("use @std.assert enduse").count(), 1);
    assert_eq!(resulting(&document), Vec::<String>::new());
}

/// `V2-TOOL-lint-target`: `lint @app` covers `@app` alone, as `check @app`
/// does, so its plan omits `tests/`; `@app` checks clean after it, so the
/// answer is `@command.ok`, and the plan's resulting diagnostics are those
/// of the same coverage. Without a target both documents are planned. A
/// target that is no atom, or that names no local target, is invalid input.
#[test]
fn v2_tool_lint_target() {
    let tree = case_tree(TARGET);
    let (code, document) = lint(tree.path(), &["@app"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["payload"]["accepted"], true);
    assert_eq!(paths(&document), ["src/app/main.vib"]);
    assert_eq!(document["diagnostics"], json!([]));
    assert!(resulting(&document).is_empty(), "{document}");
    let (code, whole) = lint(tree.path(), &[]);
    assert_eq!(code, 0, "{whole}");
    assert_eq!(paths(&whole), ["src/app/main.vib", "tests/smoke.vib"]);
    let before = contents(tree.path());
    for operand in ["@nothing", "notAnAtom"] {
        for write in [false, true] {
            let mut arguments = vec![operand];
            if write {
                arguments.push("--write");
            }
            let (code, refused) = lint(tree.path(), &arguments);
            assert_eq!(code, 2, "{arguments:?}: {refused}");
            assert_eq!(refused["result"], "@command.invalidInput");
            assert_eq!(refused["payload"], json!({}));
        }
    }
    assert_eq!(contents(tree.path()), before);
}

/// `V2-TOOL-lint-unsafe-left`: the duplicate root is fixed by one edit, and
/// the mismatch, which offers no fix, stays in the envelope:
/// `@command.diagnostics`, `accepted: false`.
#[test]
fn v2_tool_lint_unsafe_left() {
    let tree = case_tree(UNSAFE);
    let (code, document) = lint(tree.path(), &[]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["payload"]["accepted"], false);
    assert_eq!(paths(&document), ["src/app/main.vib"]);
    assert_eq!(
        document["payload"]["plan"]["edits"]
            .as_array()
            .expect("edits")
            .len(),
        1
    );
    assert_eq!(codes(&document), ["@type.mismatch"]);
    assert_eq!(resulting(&document), ["@type.mismatch"]);
}

/// One coverage for the fixes and the verdict, on the tree of
/// `V2-TOOL-lint-unsafe-left`: an error in `tests/` that offers no fix and
/// a fix in `src/`. `lint @app` answers as `check @app` would on the fixed
/// tree: `accepted: true`, `@command.ok`; `lint` with no target covers
/// `@tests` and keeps the error: `accepted: false`.
#[test]
fn v2_tool_lint_target_verdict() {
    let tree = case_tree(UNSAFE);
    let (code, target) = lint(tree.path(), &["@app"]);
    assert_eq!(code, 0, "{target}");
    assert_eq!(target["result"], "@command.ok");
    assert_eq!(target["payload"]["accepted"], true);
    assert_eq!(paths(&target), ["src/app/main.vib"]);
    assert_eq!(target["diagnostics"], json!([]));
    assert!(resulting(&target).is_empty(), "{target}");
    let (code, whole) = lint(tree.path(), &[]);
    assert_eq!(code, 1, "{whole}");
    assert_eq!(whole["result"], "@command.diagnostics");
    assert_eq!(whole["payload"]["accepted"], false);
    assert_eq!(codes(&whole), ["@type.mismatch"]);
}

/// `V2-TOOL-lint-pinned-voids`: the missing import in a test module the
/// current approval of `@gate` pins: the plan holds the fix and lists that
/// approval in `voids`, against its identity, with the file as its cause;
/// the envelope states the approval current, as the snapshot read first
/// holds it.
#[test]
fn v2_tool_lint_pinned_voids() {
    let tree = case_tree(PINNED);
    let (code, document) = lint(tree.path(), &[]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(paths(&document), ["tests/helpers.vib"]);
    let voids = &document["payload"]["plan"]["voids"];
    assert_eq!(voids.as_array().expect("voids").len(), 1, "{document}");
    assert_eq!(voids[0]["target"], "@gate");
    assert_eq!(voids[0]["identity"], digest(tree.read(GATE).as_bytes()));
    assert!(
        voids[0]["causes"]
            .as_array()
            .expect("causes")
            .iter()
            .any(|cause| cause["kind"] == "@file"
                && cause["subject"] == "tests/helpers.vib"),
        "{document}"
    );
    assert_eq!(
        states(&document),
        [("@gate".to_owned(), "@current".to_owned())]
    );
}

/// `ATK-lint-write`: the one fix is written through the write path:
/// `@command.ok`, exit 0, `accepted: true`, `applied: true`, the document
/// written and durable, `resultingRevision` the new tree's; the written plan
/// is the previewed one, and a following `lint` is clean.
#[test]
fn atk_lint_write() {
    let tree = case_tree(ONE);
    let (_, preview) = lint(tree.path(), &[]);
    let human = line(tree.path(), &["lint"]);
    assert_eq!(human.code, 0);
    assert!(
        human.stdout.contains("planned @changed tests/smoke.vib"),
        "{}",
        human.stdout
    );
    let (code, document) = lint(tree.path(), &["--write"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["status"], "passed");
    let payload = &document["payload"];
    assert_eq!(payload["accepted"], true);
    assert_eq!(payload["applied"], true);
    assert_eq!(bits(&document), [(true, true)]);
    assert_eq!(
        payload["plan"]["edits"],
        preview["payload"]["plan"]["edits"]
    );
    assert_eq!(document["workspaceRevision"], preview["workspaceRevision"]);
    let after = check(tree.path());
    assert_eq!(after["result"], "@command.ok");
    assert_eq!(payload["resultingRevision"], after["workspaceRevision"]);
    assert!(
        tree.read("tests/smoke.vib")
            .starts_with("use @std.assert enduse\n")
    );
    let (code, again) = lint(tree.path(), &[]);
    assert_eq!(code, 0, "{again}");
    assert_eq!(again["payload"]["plan"], Value::Null);
    assert_eq!(again["payload"]["accepted"], true);
}

/// `ATK-lint-write-several`: fixes in two documents are written in path
/// order, each written and durable, `applied: true`. Under a hook that
/// fails the second move: the first written, the second not, `applied:
/// false`, `@command.operationalFailure`, exit 3, status `unknown`,
/// `@module.ioError` at the second document, and `resultingRevision` the
/// revision a following `check` names.
#[test]
fn atk_lint_write_several() {
    let tree = case_tree(TWO);
    let (code, document) = lint(tree.path(), &["--write"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(paths(&document), ["src/app/main.vib", "tests/smoke.vib"]);
    assert_eq!(bits(&document), [(true, true), (true, true)]);
    assert_eq!(document["payload"]["applied"], true);
    assert_eq!(check(tree.path())["result"], "@command.ok");

    let tree = case_tree(TWO);
    let _hook = hook::install(tree.path(), |point| match point {
        Point::Move("tests/smoke.vib") => Err(failure()),
        _ => Ok(()),
    });
    let (code, document) = lint(tree.path(), &["--write"]);
    assert_eq!(code, 3, "{document}");
    assert_eq!(document["result"], "@command.operationalFailure");
    assert_eq!(document["status"], "unknown");
    assert_eq!(codes(&document), ["@module.ioError"]);
    assert_eq!(
        document["diagnostics"][0]["primarySpan"]["sourceId"],
        "tests/smoke.vib"
    );
    assert_eq!(bits(&document), [(true, true), (false, false)]);
    assert_eq!(document["payload"]["applied"], false);
    assert_eq!(document["payload"]["accepted"], false);
    assert_eq!(
        document["payload"]["resultingRevision"],
        check(tree.path())["workspaceRevision"]
    );
}

/// The tree of one fix, a test module without the assert import, with a
/// comment of `length` bytes of padding in the test's body. The fix's edit
/// is the test, printed whole, so every answer that holds the plan grows by
/// one byte per byte of padding, beside the digits of the edit's end offset.
fn padded(length: usize) -> TempDir {
    let tree = case_tree(ONE);
    tree.write(
        "tests/smoke.vib",
        &format!(
            "test \"starts\"\n  do\n    // {}\nendtest\n",
            "x".repeat(length)
        ),
    );
    tree
}

/// The JSON line of `lint --write` in `tree` with every move failing, and
/// its exit code.
fn failing_write(tree: &TempDir) -> (i32, String) {
    let _hook = hook::install(tree.path(), |point| match point {
        Point::Move(_) => Err(failure()),
        _ => Ok(()),
    });
    let outcome = line(tree.path(), &["--format", "json", "lint", "--write"]);
    (outcome.code, outcome.stdout)
}

/// The bound the tests of the output bound run under, in bytes, newline
/// included: the published bound is 16 MiB, and these lower it
/// ([`with_output_limit`]) so that a result at the bound is a small tree.
const BOUND: usize = 90_000;

/// The bound of `outputBytes` under [`with_output_limit`] of [`BOUND`].
fn bound() -> usize {
    BOUND
}

/// The padding of the calibration: the edit's end offset then has the
/// digits it has near the bound.
const CALIBRATION: usize = 50_000;

/// Whether `tree`'s write was refused at the bound: the exhausted envelope,
/// and nothing staged or written.
fn exhausted(tree: &TempDir) {
    let before = contents(tree.path());
    let (code, document) = lint(tree.path(), &["--write"]);
    assert_eq!(code, 1, "{}", document["result"]);
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["limits"]["reached"], json!(["outputBytes"]));
    assert_eq!(codes(&document), ["@tool.limitExceeded"]);
    assert_eq!(document["payload"]["applied"], false);
    assert_eq!(document["payload"]["plan"], Value::Null);
    assert_eq!(contents(tree.path()), before, "nothing staged or written");
}

/// `ATK-lint-write-oversized-refused`: no write is begun whose largest
/// result cannot be returned (I31, Q58), and that result is rendered as
/// `lint`'s own envelope, `accepted` included.
///
/// The largest result is a write whose move failed, with the plan's bits
/// `false`, a resulting revision, and `apply`'s worst failure record
/// (`@project.ioError`, 1024 `\u0001`, the plan's longest path). It is
/// measured from a real move failure, its failure record replaced by the
/// worst one and its revision given. With the largest result exactly at
/// the bound the write is done; one byte over, it is refused with nothing
/// written; and with the edit-shaped envelope, which has no `accepted`,
/// exactly at the bound, lint's is over and the write is refused.
#[test]
fn atk_lint_write_oversized_refused() {
    with_output_limit(BOUND as u64, oversized_refused);
}

/// The body of [`atk_lint_write_oversized_refused`], under [`BOUND`].
fn oversized_refused() {
    let calibration = padded(CALIBRATION);
    let (code, moved) = failing_write(&calibration);
    drop(calibration);
    assert_eq!(code, 3, "{}", &moved[..moved.len().min(2000)]);
    let mut worst: Value =
        serde_json::from_str(moved.trim_end()).expect("one envelope");
    assert_eq!(worst["payload"]["accepted"], false);
    assert_eq!(worst["payload"]["resultingRevision"], Value::Null);
    worst["payload"]["resultingRevision"] = json!(digest(b""));
    let [failure] = worst["diagnostics"]
        .as_array_mut()
        .expect("diagnostics")
        .as_mut_slice()
    else {
        panic!("one failure record");
    };
    assert_eq!(failure["code"], "@module.ioError");
    failure["code"] = json!("@project.ioError");
    failure["message"] = json!("\u{1}".repeat(1024));
    failure["primarySpan"]["sourceId"] = json!("tests/smoke.vib");
    let largest = serde_json::to_string(&worst).expect("JSON").len() + 1;
    let edit_shaped = largest - "\"accepted\":false,".len();

    // Exactly at the bound: the write is done.
    let tree = padded(CALIBRATION + bound() - largest);
    let (code, document) = lint(tree.path(), &["--write"]);
    assert_eq!(code, 0, "{}", document["result"]);
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["limits"]["reached"], json!([]));
    assert_eq!(document["payload"]["applied"], true);
    assert!(
        tree.read("tests/smoke.vib")
            .starts_with("use @std.assert enduse\n")
    );
    drop(tree);

    // One byte over: refused, nothing written.
    exhausted(&padded(CALIBRATION + bound() + 1 - largest));

    // The edit-shaped envelope exactly at the bound; lint's is over.
    exhausted(&padded(CALIBRATION + bound() - edit_shaped));
}
/// `ATK-lint-write-pinned-denied`: `--expect-approval` with the current
/// approval of `@gate`, and the fix in `tests/`, which that approval pins:
/// the result would void the pin, so the write is `@tool.actionDenied` and
/// writes nothing, and the preview answers the same.
#[test]
fn atk_lint_write_pinned_denied() {
    let tree = case_tree(PINNED);
    let pin = digest(tree.read(GATE).as_bytes());
    let before = contents(tree.path());
    for arguments in [
        &["--expect-approval", pin.as_str()][..],
        &["--write", "--expect-approval", pin.as_str()],
    ] {
        let (code, document) = lint(tree.path(), arguments);
        assert_eq!(code, 1, "{arguments:?}: {document}");
        assert_eq!(document["result"], "@command.diagnostics");
        assert_eq!(codes(&document), ["@tool.actionDenied"]);
        assert_eq!(document["payload"]["accepted"], false);
        assert_eq!(document["payload"]["applied"], false);
        assert_eq!(contents(tree.path()), before, "{arguments:?}");
    }
}

/// `ATK-lint-write-writes-no-approval`, the lint arm of the not-by-plan row
/// of `approve --write`: on a copy of `examples/gate` approved and then made
/// stale by a change to a pinned file, `lint --write` writes its fix and no
/// approval; the envelope states the approval stale, and the plan voids
/// nothing, since a stale approval is not in force. On a tree whose
/// approval is current, the fix voids it: the plan names it in `voids`, the
/// approval document is still not written, and a following check states it
/// stale.
#[test]
fn atk_lint_write_writes_no_approval() {
    let tree = gate_copy("lint-not-by-plan");
    let (code, approved) = approve_in(tree.path(), &["@gate", "--write"]);
    assert_eq!(code, 0, "{approved}");
    let approval = tree.read(GATE);
    let helpers =
        std::fs::read_to_string(cases().join(PINNED).join("tree/tests/helpers.vib"))
            .expect("helpers");
    tree.write("tests/helpers.vib", &helpers);
    assert_eq!(
        states(&check(tree.path())),
        [("@gate".to_owned(), "@stale".to_owned())]
    );
    let (code, document) = lint(tree.path(), &["--write"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["payload"]["applied"], true);
    assert_eq!(paths(&document), ["tests/helpers.vib"]);
    assert_eq!(document["payload"]["plan"]["voids"], json!([]));
    assert_eq!(
        states(&document),
        [("@gate".to_owned(), "@stale".to_owned())]
    );
    assert_eq!(tree.read(GATE), approval, "no approval is written");

    let tree = case_tree(PINNED);
    let approval = tree.read(GATE);
    let (code, document) = lint(tree.path(), &["--write"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["payload"]["applied"], true);
    assert_eq!(document["payload"]["plan"]["voids"][0]["target"], "@gate");
    assert_eq!(
        states(&document),
        [("@gate".to_owned(), "@current".to_owned())]
    );
    assert_eq!(tree.read(GATE), approval, "no approval is written");
    assert_eq!(
        states(&check(tree.path())),
        [("@gate".to_owned(), "@stale".to_owned())]
    );
}

/// RB-24, `ATK-fix-breadth-lint-repeats-once`: the trees of the cases
/// `V2-EFFECT-row-duplicate-thrice` and
/// `V2-EFFECT-target-effects-duplicate-thrice` under `lint`: a row, and a
/// target's `effects` list, that name one interface three times have two
/// `@effect.duplicateRoot` diagnostics, each with its one fix; `lint`
/// previews one plan that edits the one document, and one `lint --write`
/// leaves the workspace accepted, the row or list naming the interface once (chapter 03,
/// "Effect ceilings"; chapter 07, "each later entry, related to the first";
/// Q22).
#[test]
fn one_lint_repairs_every_repeat_of_a_row() {
    for (case, document, entry) in [
        (
            "V2-EFFECT-row-duplicate-thrice",
            "src/app/main.vib",
            "StdoutText",
        ),
        (
            "V2-EFFECT-target-effects-duplicate-thrice",
            "project.vibon",
            "effects = [@std.io.StdoutText]",
        ),
    ] {
        let directory = TempDir::new(&format!("lint-{case}"));
        copy_directory(
            &cases().join("../EFFECT").join(case).join("tree"),
            directory.path(),
        );
        let checked = check(directory.path());
        assert_eq!(
            codes(&checked),
            ["@effect.duplicateRoot", "@effect.duplicateRoot"],
            "{case}: {checked}"
        );
        for diagnostic in checked["diagnostics"].as_array().expect("diagnostics") {
            assert_eq!(
                diagnostic["fixes"].as_array().map(Vec::len),
                Some(1),
                "{case}"
            );
        }
        let (code, preview) = lint(directory.path(), &[]);
        assert_eq!(code, 0, "{case}: {preview}");
        assert_eq!(paths(&preview), [document], "{case}: {preview}");
        assert_eq!(preview["payload"]["accepted"], true, "{case}: {preview}");
        let (code, written) = lint(directory.path(), &["--write"]);
        assert_eq!(code, 0, "{case}: {written}");
        assert_eq!(written["payload"]["applied"], true, "{case}: {written}");
        assert_eq!(written["payload"]["accepted"], true, "{case}: {written}");
        assert_eq!(
            codes(&check(directory.path())),
            Vec::<String>::new(),
            "{case}"
        );
        let text =
            std::fs::read_to_string(directory.path().join(document)).expect("read");
        assert!(text.contains(entry), "{case}: {text}");
    }
}

/// RB-14, `ATK-fix-breadth-fix-after-trailing-comment`: the fix of a
/// missing import in a test module whose first import ends in a comment
/// inserts the import after it, one blank line between the two imports, as
/// between any two top-level forms (chapter 01, "Canonical format": "one
/// blank line between top-level forms"); the result is accepted and is
/// canonical, so `fmt` changes nothing.
#[test]
fn a_fix_after_a_trailing_comment_keeps_the_blank_line() {
    let directory = TempDir::project(
        "lint-trailing-comment",
        "{format = @project.v2 package = {name = \"t\" version = \"0.1.0\"} targets = [{name = @app kind = @lib root = \"src/app\"}] dependencies = [=]}",
        &[
            (
                "src/app/ok.vib",
                "fn one\n  returns n: I32\n  visibility @public\n  do\n    return 1i32\nendfn\n",
            ),
            (
                "tests/t.vib",
                "use @app.ok enduse // tail\n\ntest \"t\"\n  do\n    let k be ok.one() endlet\nendtest\n",
            ),
        ],
    );
    assert_eq!(
        codes(&check(directory.path())),
        ["@module.missingRequiredImport"]
    );
    let (code, written) = lint(directory.path(), &["--write"]);
    assert_eq!(code, 0, "{written}");
    assert_eq!(written["payload"]["accepted"], true, "{written}");
    assert_eq!(
        directory.read("tests/t.vib"),
        "use @app.ok enduse // tail\n\nuse @std.assert enduse\n\ntest \"t\"\n  do\n    let k be ok.one() endlet\nendtest\n"
    );
    let formatted = line(
        directory.path(),
        &["--format", "json", "fmt", "tests/t.vib"],
    );
    assert_eq!(formatted.code, 0, "{}", formatted.stdout);
    assert_eq!(
        formatted.document["payload"]["changed"], false,
        "{}",
        formatted.stdout
    );
}

/// RB-15, `V2-TOOL-fix-query-preview-sizes-its-write`: a preview is its
/// write without the moves, so it is refused wherever its write would be,
/// the output bound included (chapter 05, "Versioned envelope and results":
/// "the largest result the write can end with would exceed `outputBytes`,
/// for a preview as for the write"; Q58). At the review's two sizes of a
/// test module that misses its `@std.assert` import, a string of `n`
/// letters in its body, 77,216 and 3,216 bytes under the bound (the
/// review's 16,700,000 and 16,774,000 at 16 MiB): at the first the preview
/// and `--write` both answer the plan, one document, `accepted: true`; at
/// the second, where the preview alone would fit and the largest result of
/// the write would not, both answer the exhausted envelope with
/// `limits.reached: ["outputBytes"]` and write nothing.
#[test]
fn a_preview_is_refused_where_its_write_would_be() {
    with_output_limit(PREVIEW_BOUND as u64, preview_refused_where_its_write_is);
}

/// The bound [`a_preview_is_refused_where_its_write_would_be`] runs under.
const PREVIEW_BOUND: usize = 200_000;

/// The body of [`a_preview_is_refused_where_its_write_would_be`].
fn preview_refused_where_its_write_is() {
    let module = "fn one\n  returns n: I32\n  visibility @public\n  do\n    return 1i32\nendfn\n";
    let test = |letters: usize| {
        format!(
            "use @app.m enduse\n\ntest \"t\"\n  do\n    let s be \"{}\" endlet\n    let k be m.one() endlet\nendtest\n",
            "a".repeat(letters)
        )
    };
    for (letters, fits) in [
        (PREVIEW_BOUND - 77_216, true),
        (PREVIEW_BOUND - 3_216, false),
    ] {
        let text = test(letters);
        let tree = |label: &str| {
            TempDir::project(
                label,
                "{format = @project.v2 package = {name = \"t\" version = \"0.1.0\"} targets = [{name = @app kind = @lib root = \"src/app\"}] dependencies = [=]}",
                &[("src/app/m.vib", module), ("tests/t.vib", &text)],
            )
        };
        let previewed = tree("lint-bound-preview");
        let written = tree("lint-bound-write");
        for (directory, arguments) in
            [(&previewed, &[][..]), (&written, &["--write"][..])]
        {
            let (code, document) = lint(directory.path(), arguments);
            let reached = &document["limits"]["reached"];
            if fits {
                assert_eq!(code, 0, "{letters} {arguments:?}");
                assert_eq!(reached, &json!([]), "{letters} {arguments:?}");
                assert_eq!(
                    paths(&document),
                    ["tests/t.vib"],
                    "{letters} {arguments:?}"
                );
                assert_eq!(document["payload"]["accepted"], true, "{letters}");
            } else {
                assert_eq!(code, 1, "{letters} {arguments:?}");
                assert_eq!(document["status"], "unknown", "{letters} {arguments:?}");
                assert_eq!(codes(&document), ["@tool.limitExceeded"], "{letters}");
                assert_eq!(reached, &json!(["outputBytes"]), "{letters} {arguments:?}");
                assert_eq!(document["payload"]["plan"], Value::Null, "{letters}");
                assert_eq!(directory.read("tests/t.vib"), text, "{letters}");
            }
        }
    }
}
