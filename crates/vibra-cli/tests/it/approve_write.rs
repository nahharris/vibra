//! `vibra approve TARGET --write` (M3 step 20): the approval document of a
//! binary target written through the one commit gate. Every expectation is
//! written from `docs/spec/05-tooling.md`, "Command surface", "Versioned
//! envelope and results", "Command payloads", "Snapshot, claim and witness
//! identity", and "Transactional edit plans", and from
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q7, Q8, Q40, Q47, Q56, Q58,
//! Q61. Each test runs the command in this process over a copy of
//! `examples/gate`; a hook ([`hook::install`]) fails a step of the write.

use std::path::Path;

use serde_json::{Value, json};
use vibra_workspace::edit::coordination::hook::{self, Point};
use vibra_workspace::edit::coordination::{self, Event, Mode, record};
use vibra_workspace::edit::plan::digest;

use crate::approve::{approve_in, gate_copy};
use crate::support::{TempDir, codes, files, run_in, single_document};

/// The approval document of `@gate`, and that of the second target.
const GATE: &str = "approvals/gate.vibon";
const OTHER: &str = "approvals/other.vibon";

/// The second binary target `@other` the two-target rows add.
const OTHER_TARGET: &str = "    {
      name = @other
      kind = @bin
      root = \"src/other\"
      entry = @other.main.main
      effects = [@std.io.StdoutText]
      grants = [
        @out = {provider = @host.io.stdout resource = {kind = @processStream} after = []}
      ]
    }
  ]
  dependencies =";

/// The program of `@other`.
const OTHER_MAIN: &str = "use @std.io.StdoutText enduse

use @std.process.ExitCode enduse

proc main
  takes {out: StdoutText}
  returns code: ExitCode
  performs {StdoutText}
  visibility @public
  do
    let _ be await StdoutText.write(out \"other\\n\") endlet
    return ExitCode(0u8)
endproc
";

/// A copy of the gate program with the second binary target `@other`.
fn two_targets(label: &str) -> TempDir {
    let tree = gate_copy(label);
    let project =
        tree.read("project.vibon")
            .replacen("  ]\n  dependencies:", OTHER_TARGET, 1);
    assert!(project.contains("@other.main.main"));
    tree.write("project.vibon", &project);
    tree.write("src/other/main.vib", OTHER_MAIN);
    tree
}

/// The envelope of `approve TARGET --write` with `more` in `tree`, which
/// must validate.
fn write(tree: &Path, target: &str, more: &[&str]) -> (i32, Value) {
    let mut arguments = vec![target, "--write"];
    arguments.extend_from_slice(more);
    approve_in(tree, &arguments)
}

/// The envelope of `check` in `tree`, which must validate.
fn check(tree: &Path) -> Value {
    let outcome = run_in(tree, &["--format", "json", "check"]);
    let document = single_document(&outcome.stdout);
    vibra_schema::validate_command_result(&document)
        .unwrap_or_else(|violation| panic!("check: {violation}"));
    document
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

/// The state and identity a following `check` gives the approval of
/// `target`.
fn checked(tree: &Path, target: &str) -> (String, String) {
    let document = check(tree);
    let state = document["approvals"]
        .as_array()
        .expect("approvals")
        .iter()
        .find(|state| state["target"] == target)
        .unwrap_or_else(|| panic!("no approval of {target}: {document}"));
    (
        state["state"].as_str().expect("a state").to_owned(),
        state["identity"].as_str().expect("an identity").to_owned(),
    )
}

/// The identity of the document at `path` of `tree`.
fn identity(tree: &TempDir, path: &str) -> String {
    digest(tree.read(path).as_bytes())
}

/// Changes the policy of the binding `@logs`: its recipe changes.
fn change_policy(tree: &TempDir) {
    let project = tree.read("project.vibon");
    let changed = project.replacen("names: [\"gate.log\"]", "names: [\"gate.txt\"]", 1);
    assert_ne!(project, changed);
    tree.write("project.vibon", &changed);
}

/// Adds a type error to a module of `@gate`.
fn type_error(tree: &TempDir) {
    let main = tree.read("src/gate/main.vib");
    tree.write(
        "src/gate/main.vib",
        &format!("{main}\nfn wrong returns r: I32 do return \"text\" endfn\n"),
    );
}

/// An injected failure.
fn failure() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::PermissionDenied, "injected by the test")
}

/// Every file under `tree` but the coordination files a writer creates.
fn contents(tree: &Path) -> Vec<String> {
    files(tree)
        .into_iter()
        .filter(|path| !path.ends_with(".vibra-lock"))
        .collect()
}

/// The reserved files below `tree`.
fn reserved(tree: &Path) -> Vec<String> {
    files(tree)
        .into_iter()
        .filter(|path| path.ends_with(".vibra-publish"))
        .collect()
}

/// `ATK-approve-write-creates-document`: on a copy with an empty
/// `approvals/`, the payload states the document written and durable at its
/// path, no previous approval, and the written approval `@current` with the
/// digest of the bytes written; the envelope states the tree the write read,
/// which holds no approval (RE-15), and a following check states the one
/// written `@current`.
#[test]
fn atk_approve_write_creates_document() {
    let tree = gate_copy("write-creates");
    std::fs::create_dir_all(tree.join("approvals")).expect("approvals");
    let (_, preview) = approve_in(tree.path(), &["@gate"]);
    let (code, document) = write(tree.path(), "@gate", &[]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["status"], "passed");
    assert_eq!(document["diagnostics"], json!([]));
    let payload = &document["payload"];
    assert_eq!(payload["written"], true);
    assert_eq!(payload["durable"], true);
    assert_eq!(payload["path"], GATE);
    assert_eq!(payload["previous"], Value::Null);
    assert_eq!(payload["approval"]["state"], "@current");
    let written = identity(&tree, GATE);
    assert_eq!(payload["approval"]["identity"], written.as_str());
    assert_eq!(
        payload["approval"]["identity"], preview["payload"]["approval"]["identity"],
        "the document the preview computed"
    );
    assert_eq!(payload["bindings"], preview["payload"]["bindings"]);
    assert_eq!(states(&document), []);
    assert_eq!(
        checked(tree.path(), "@gate"),
        ("@current".to_owned(), written)
    );
}

/// `ATK-approve-write-creates-directory-once`: with no `approvals/`, the
/// write creates it and the document; a second write creates nothing new
/// and answers the document it replaced as `previous`.
#[test]
fn atk_approve_write_creates_directory_once() {
    let tree = gate_copy("write-directory");
    assert!(!tree.join("approvals").exists());
    let before = contents(tree.path());
    let (code, document) = write(tree.path(), "@gate", &[]);
    assert_eq!(code, 0, "{document}");
    let mut expected = before;
    expected.push(GATE.to_owned());
    expected.sort();
    assert_eq!(contents(tree.path()), expected);
    let first = identity(&tree, GATE);
    let (code, again) = write(tree.path(), "@gate", &[]);
    assert_eq!(code, 0, "{again}");
    assert_eq!(contents(tree.path()), expected, "nothing more is created");
    assert_eq!(
        again["payload"]["previous"],
        json!({"state": "@current", "identity": first})
    );
    assert_eq!(again["payload"]["approval"]["identity"], first.as_str());
}

/// `ATK-approve-write-refused-on-error`: a type error answers its
/// diagnostics and no presentation; nothing is written.
#[test]
fn atk_approve_write_refused_on_error() {
    let tree = gate_copy("write-error");
    type_error(&tree);
    let before = contents(tree.path());
    let (code, document) = write(tree.path(), "@gate", &[]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert!(
        codes(&document).contains(&"@type.mismatch".to_owned()),
        "{document}"
    );
    assert_eq!(document["payload"], json!({}));
    assert_eq!(contents(tree.path()), before);
    assert!(!tree.join("approvals").exists());
}

/// `ATK-approve-write-refused-on-test-error` and
/// `ATK-approve-write-refused-on-dependency-error`: a type error in a module
/// under `tests/`, or in a module of the `@path` dependency, both pinned by
/// the approval, answers `@command.diagnostics` with that diagnostic and no
/// presentation; nothing is written.
#[test]
fn atk_approve_write_refused_on_test_error() {
    refused_on_error_in(&gate_copy("write-test-error"), "tests/main.vib");
}

/// The dependency half of [`atk_approve_write_refused_on_test_error`].
#[test]
fn atk_approve_write_refused_on_dependency_error() {
    refused_on_error_in(
        &gate_copy("write-dependency-error"),
        "gate-pure/src/gatePure/errors.vib",
    );
}

/// `ATK-approve-write-refused-on-other-target-error`: the check is the one
/// `check` runs, so a type error in the own module of a second binary
/// target, `@other`, refuses `approve @gate --write` too (Q8); nothing is
/// written.
#[test]
fn atk_approve_write_refused_on_other_target_error() {
    refused_on_error_in(
        &two_targets("write-other-target-error"),
        "src/other/main.vib",
    );
}

/// `ATK-approve-write-preview-agrees`: on a tree with a type error in
/// `tests/main.vib`, `approve @gate` and `approve @gate --write` run the one
/// check and state the same result, the same diagnostics and the same
/// approvals; the write presents nothing, and nothing is written.
#[test]
fn atk_approve_write_preview_agrees() {
    let tree = gate_copy("write-preview-agrees");
    let path = "tests/main.vib";
    let text = tree.read(path);
    tree.write(
        path,
        &format!("{text}\nfn wrong returns r: I32 do return \"text\" endfn\n"),
    );
    let before = contents(tree.path());
    let (preview_code, preview) = approve_in(tree.path(), &["@gate"]);
    let (write_code, written) = write(tree.path(), "@gate", &[]);
    assert_eq!(preview_code, write_code, "{preview}\n{written}");
    assert_eq!(preview["result"], "@command.diagnostics", "{preview}");
    assert_eq!(preview["result"], written["result"]);
    assert_eq!(preview["diagnostics"], written["diagnostics"]);
    assert_eq!(preview["approvals"], written["approvals"]);
    // The preview's payload is whatever it can present beside the error;
    // the write presents nothing.
    assert_eq!(written["payload"], json!({}));
    assert_eq!(contents(tree.path()), before);
}

/// A type error added to the module `path` of `tree` refuses the write of
/// `@gate`.
fn refused_on_error_in(tree: &TempDir, path: &str) {
    let text = tree.read(path);
    tree.write(
        path,
        &format!("{text}\nfn wrong returns r: I32 do return \"text\" endfn\n"),
    );
    let before = contents(tree.path());
    let (code, document) = write(tree.path(), "@gate", &[]);
    assert_eq!(code, 1, "{path}: {document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert!(
        document["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .any(|diagnostic| diagnostic["code"] == "@type.mismatch"
                && diagnostic["primarySpan"]["sourceId"] == path),
        "{path}: {document}"
    );
    assert_eq!(document["payload"], json!({}));
    assert_eq!(contents(tree.path()), before);
    assert!(!tree.join("approvals").exists(), "{path}");
}

/// `ATK-approve-write-renewal`: a changed policy makes the approval stale
/// with the cause `@binding`; the write proceeds, `previous` is the stale
/// approval and `approval` the new one, `@current`, as two fields (Q61); a
/// following check states it `@current`. The human format prints the path
/// and both identities.
#[test]
fn atk_approve_write_renewal() {
    let tree = gate_copy("write-renewal");
    write(tree.path(), "@gate", &[]);
    let old = identity(&tree, GATE);
    change_policy(&tree);
    let stale = check(tree.path());
    let causes = &stale["approvals"][0]["causes"];
    assert!(
        causes
            .as_array()
            .expect("causes")
            .iter()
            .any(|cause| cause["kind"] == "@binding" && cause["subject"] == "@logs"),
        "{stale}"
    );
    let (code, document) = write(tree.path(), "@gate", &[]);
    assert_eq!(code, 0, "{document}");
    let new = identity(&tree, GATE);
    assert_ne!(new, old);
    assert_eq!(
        document["payload"]["previous"],
        json!({"state": "@stale", "identity": old})
    );
    assert_eq!(
        document["payload"]["approval"],
        json!({"state": "@current", "identity": new})
    );
    assert_eq!(checked(tree.path(), "@gate"), ("@current".to_owned(), new));

    change_policy_back(&tree);
    let newer_from = identity(&tree, GATE);
    let human = run_in(tree.path(), &["approve", "@gate", "--write"]);
    assert_eq!(human.code, 0, "{}", human.stderr);
    let newer = identity(&tree, GATE);
    assert!(human.stdout.contains(GATE), "{}", human.stdout);
    assert!(human.stdout.contains(&newer), "{}", human.stdout);
    assert!(human.stdout.contains(&newer_from), "{}", human.stdout);
}

/// Restores the policy [`change_policy`] changed.
fn change_policy_back(tree: &TempDir) {
    let project = tree.read("project.vibon");
    tree.write(
        "project.vibon",
        &project.replacen("names: [\"gate.txt\"]", "names: [\"gate.log\"]", 1),
    );
}

/// `ATK-approve-write-renewal-keeps-other-errors`: the stale approval and a
/// type error: the error refuses, nothing is written.
#[test]
fn atk_approve_write_renewal_keeps_other_errors() {
    let tree = gate_copy("write-renewal-errors");
    write(tree.path(), "@gate", &[]);
    let before = tree.read(GATE);
    change_policy(&tree);
    type_error(&tree);
    let outcome = run_in(
        tree.path(),
        &["--format", "json", "approve", "@gate", "--write"],
    );
    let document = single_document(&outcome.stdout);
    vibra_schema::validate_command_result(&document).expect("valid");
    assert_eq!(outcome.code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert!(codes(&document).contains(&"@type.mismatch".to_owned()));
    assert_eq!(tree.read(GATE), before);
}

/// `ATK-approve-write-pinned-renewal-refused`: pinned to `@gate`'s own
/// approval the write is `@tool.actionDenied`, the file unchanged, even
/// with the same bytes (Q40); pinned to `@other`'s current approval it
/// writes `gate.vibon` and `other.vibon` stays current.
#[test]
fn atk_approve_write_pinned_renewal_refused() {
    let tree = two_targets("write-pinned");
    write(tree.path(), "@gate", &[]);
    write(tree.path(), "@other", &[]);
    let gate = identity(&tree, GATE);
    let other = identity(&tree, OTHER);
    let before = tree.read(GATE);
    let (code, refused) = write(tree.path(), "@gate", &["--expect-approval", &gate]);
    assert_eq!(code, 1, "{refused}");
    assert_eq!(refused["result"], "@command.diagnostics");
    assert_eq!(codes(&refused), ["@tool.actionDenied"]);
    assert_eq!(refused["payload"]["written"], false);
    assert_eq!(refused["payload"]["path"], Value::Null);
    assert_eq!(tree.read(GATE), before);
    assert!(reserved(tree.path()).is_empty());

    let (code, written) = write(tree.path(), "@gate", &["--expect-approval", &other]);
    assert_eq!(code, 0, "{written}");
    assert_eq!(written["payload"]["written"], true);
    assert_eq!(
        checked(tree.path(), "@other"),
        ("@current".to_owned(), other)
    );
}

/// `ATK-approve-write-expected-mismatch`: a pin no approval has is
/// `@project.staleApproval`; the file is unchanged.
#[test]
fn atk_approve_write_expected_mismatch() {
    let tree = gate_copy("write-mismatch");
    write(tree.path(), "@gate", &[]);
    let before = tree.read(GATE);
    let unknown = format!("sha256:{}", "0".repeat(64));
    let (code, document) =
        write(tree.path(), "@gate", &["--expect-approval", &unknown]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(codes(&document), ["@project.staleApproval"]);
    assert_eq!(tree.read(GATE), before);
}

/// `ATK-approve-write-expect-revision`: after a cooperating `edit … --write`
/// advanced the tree, the revision planned against is `@tool.stalePlan`
/// with nothing written; the new revision writes.
#[test]
fn atk_approve_write_expect_revision() {
    let tree = gate_copy("write-revision");
    let planned = check(tree.path())["workspaceRevision"]
        .as_str()
        .expect("a revision")
        .to_owned();
    let edited = run_in(
        tree.path(),
        &[
            "--format",
            "json",
            "edit",
            "replace",
            "@gate.tally.title.do",
            "\"return name\"",
            "--write",
        ],
    );
    assert_eq!(edited.code, 0, "{}", edited.stdout);
    let advanced = check(tree.path())["workspaceRevision"]
        .as_str()
        .expect("a revision")
        .to_owned();
    assert_ne!(advanced, planned);
    let (code, stale) = write(tree.path(), "@gate", &["--expect-revision", &planned]);
    assert_eq!(code, 1, "{stale}");
    assert_eq!(codes(&stale), ["@tool.stalePlan"]);
    // Decided before the check and the plan: nothing presented.
    assert_eq!(stale["payload"], json!({}));
    assert!(!tree.join("approvals").exists());
    let (code, written) =
        write(tree.path(), "@gate", &["--expect-revision", &advanced]);
    assert_eq!(code, 0, "{written}");
    assert!(tree.join(GATE).is_file());
}

/// `ATK-approve-write-interrupted`, the failing move: the result is
/// `@command.operationalFailure` with `@project.ioError` of the document,
/// nothing written, and the old approval stands.
#[test]
fn atk_approve_write_move_failed() {
    let tree = gate_copy("write-move-failed");
    write(tree.path(), "@gate", &[]);
    let old = tree.read(GATE);
    change_policy(&tree);
    let _hook = hook::install(tree.path(), |point| match point {
        Point::Move(_) => Err(failure()),
        _ => Ok(()),
    });
    let (code, document) = write(tree.path(), "@gate", &[]);
    assert_eq!(code, 3, "{document}");
    assert_eq!(document["result"], "@command.operationalFailure");
    assert_eq!(codes(&document), ["@project.ioError"]);
    assert_eq!(
        document["diagnostics"][0]["primarySpan"]["sourceId"], GATE,
        "{document}"
    );
    assert_eq!(document["payload"]["written"], false);
    assert_eq!(document["payload"]["durable"], false);
    assert_eq!(document["payload"]["path"], Value::Null);
    assert_eq!(tree.read(GATE), old);
    assert!(reserved(tree.path()).is_empty());
}

/// The `@vars` names of the gate program with one more name of `length`
/// bytes: the presented resource, and the envelope, grow by `length`.
fn padded(label: &str, length: usize) -> TempDir {
    let tree = gate_copy(label);
    let project = tree.read("project.vibon");
    let padded = project.replacen(
        "names: [\"GATE_METRICS\"]",
        &format!("names = [\"GATE_METRICS\" \"y{}\"]", "x".repeat(length)),
        1,
    );
    assert_ne!(project, padded);
    tree.write("project.vibon", &padded);
    tree
}

/// The bound [`atk_approve_write_oversized_refused`] runs under, in bytes,
/// newline included: the published bound is 16 MiB, and the test lowers it
/// ([`with_output_limit`]) so that a result at the bound is a small tree.
const BOUND: usize = 200_000;

/// The bound of `outputBytes` under [`with_output_limit`] of [`BOUND`].
fn bound() -> usize {
    BOUND
}

/// The JSON line of `approve @gate --write` in `tree` under a hook that
/// fails `failing`, and its exit code.
fn failing_write(tree: &TempDir, failing: fn(&Point<'_>) -> bool) -> (i32, String) {
    let _hook = hook::install(tree.path(), move |point| {
        if failing(point) {
            Err(failure())
        } else {
            Ok(())
        }
    });
    let outcome = run_in(
        tree.path(),
        &["--format", "json", "approve", "@gate", "--write"],
    );
    (outcome.code, outcome.stdout)
}

/// `ATK-approve-write-oversized-refused`: a result that renders past the
/// bound is the exhausted envelope with `written: false` and nothing
/// staged; without the padding the same command writes. With the largest
/// result 1 KiB under the bound and the move failing, the failure envelope
/// is emitted whole; with it just past the bound the write is refused
/// before its move although its failure envelope alone would fit: the
/// largest result decides, rendered before the move (Q58).
///
/// The largest result is the envelope of a write whose flush failed after
/// its move, with its one diagnostic at its longest (a reason of 1024
/// characters each rendered as `\u0001`, and the document's path) and the
/// approvals of both captures, none before the first write. It is measured
/// on the unpadded tree, and every byte of padding adds one byte to it.
#[test]
fn atk_approve_write_oversized_refused() {
    vibra_cli::render::with_output_limit(BOUND as u64, oversized_refused);
}

/// The body of [`atk_approve_write_oversized_refused`], under [`BOUND`].
fn oversized_refused() {
    let tree = padded("write-oversized", BOUND + 1024);
    let before = contents(tree.path());
    let (code, document) = write(tree.path(), "@gate", &[]);
    assert_eq!(code, 1);
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["limits"]["reached"], json!(["outputBytes"]));
    assert_eq!(codes(&document), ["@tool.limitExceeded"]);
    assert_eq!(document["payload"]["written"], false);
    assert_eq!(document["payload"]["path"], Value::Null);
    assert_eq!(contents(tree.path()), before, "nothing staged or written");
    drop(tree);
    let tree = padded("write-unpadded", 0);
    let (code, document) = write(tree.path(), "@gate", &[]);
    assert_eq!(code, 0, "{document}");

    // The largest result of the unpadded tree, from its flush failure.
    let calibration = padded("write-calibration", 0);
    let (code, flushed) =
        failing_write(&calibration, |point| matches!(point, Point::Flush(_)));
    assert_eq!(code, 3, "{flushed}");
    let mut worst = single_document(&flushed);
    assert_eq!(worst["payload"]["written"], true);
    assert_eq!(worst["payload"]["durable"], false);
    worst["diagnostics"][0]["message"] = json!("\u{1}".repeat(1024));
    worst["diagnostics"][0]["primarySpan"]["sourceId"] = json!(GATE);
    let largest = serde_json::to_string(&worst).expect("JSON").len() + 1;
    let calibration = padded("write-calibration-move", 0);
    let (code, moved) =
        failing_write(&calibration, |point| matches!(point, Point::Move(_)));
    assert_eq!(code, 3, "{moved}");
    let failed = moved.len();
    assert!(failed < largest);

    // 1 KiB under the bound: the failure envelope is emitted whole.
    let under = bound() - 1024 - largest;
    let tree = padded("write-under", under);
    let (code, text) = failing_write(&tree, |point| matches!(point, Point::Move(_)));
    assert_eq!(code, 3);
    assert_eq!(text.len(), failed + under, "one byte of output per byte");
    let document = single_document(&text);
    vibra_schema::validate_command_result(&document).expect("valid");
    assert_eq!(document["result"], "@command.operationalFailure");
    assert_eq!(codes(&document), ["@project.ioError"]);
    assert_eq!(document["limits"]["reached"], json!([]));
    assert!(!tree.join(GATE).exists());
    drop(tree);

    // Past the bound by 256 bytes, while the failure alone would fit.
    let over = bound() + 256 - largest;
    assert!(failed + over < bound());
    let tree = padded("write-over", over);
    let (code, text) = failing_write(&tree, |point| matches!(point, Point::Move(_)));
    assert_eq!(code, 1, "the largest result decides");
    let document = single_document(&text);
    assert_eq!(document["limits"]["reached"], json!(["outputBytes"]));
    assert!(!tree.join("approvals").exists());
}

/// `ATK-approve-write-through-publisher`: the command holds the root, then
/// the root and its dependency, each exclusively, and releases once after
/// its move; no shared capture precedes the hold (Q56). A package held by
/// another command is `@project.busy` with nothing read or written.
#[test]
fn atk_approve_write_through_publisher() {
    let tree = gate_copy("write-publisher");
    let invocation = vibra_cli::args::parse(
        &["approve".into(), "@gate".into(), "--write".into()],
        tree.path(),
    )
    .expect("a well-formed line");
    let (response, events) = record(|| vibra_cli::approve::run(&invocation));
    assert!(
        response.diagnostics.is_empty(),
        "{:?}",
        response.diagnostics
    );
    let root = std::fs::canonicalize(tree.path()).expect("the root");
    let dependency = std::fs::canonicalize(tree.join("gate-pure")).expect("gate-pure");
    let mut both = vec![root.clone(), dependency];
    both.sort_by(|left, right| {
        left.as_os_str()
            .as_encoded_bytes()
            .cmp(right.as_os_str().as_encoded_bytes())
    });
    assert_eq!(
        events,
        [
            Event::Acquire(vec![root.clone()], Mode::Exclusive),
            Event::Release(vec![root.clone()]),
            Event::Acquire(both.clone(), Mode::Exclusive),
            Event::Release(both),
        ]
    );
    assert!(tree.join(GATE).is_file());

    let tree = gate_copy("write-busy");
    let root = std::fs::canonicalize(tree.path()).expect("the root");
    let held =
        coordination::acquire(&root, std::slice::from_ref(&root), Mode::Exclusive)
            .expect("held");
    let directory = tree.path().to_path_buf();
    let (sent, received) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sent.send(write(&directory, "@gate", &[]));
    });
    let answer = received.recv_timeout(std::time::Duration::from_secs(30));
    coordination::release(held);
    let (code, document) = answer.expect("the write answers within 30 s");
    assert_eq!(code, 3, "{document}");
    assert_eq!(document["result"], "@command.operationalFailure");
    assert_eq!(codes(&document), ["@project.busy"]);
    assert_eq!(document["workspaceRevision"], Value::Null);
    assert_eq!(document["payload"], json!({}));
    assert!(!tree.join("approvals").exists());
}

/// `ATK-approve-write-not-by-plan`: an `edit … --write` and a `fmt --write`
/// write no approval. With the approval stale after a pinned file changed,
/// each states it `@stale` and leaves `gate.vibon` as it was; with it
/// current, an edit of a pinned file names it in `voids` and leaves it as
/// it was.
#[test]
fn atk_approve_write_not_by_plan() {
    let tree = gate_copy("write-not-by-plan");
    write(tree.path(), "@gate", &[]);
    let before = tree.read(GATE);
    let helper = "tests/main.vib";
    let text = tree.read(helper);
    tree.write(helper, &format!("{text}\n\n\n"));
    assert_eq!(checked(tree.path(), "@gate").0, "@stale");
    let edited = run_in(
        tree.path(),
        &[
            "--format",
            "json",
            "edit",
            "replace",
            "@gate.tally.title.do",
            "\"return name\"",
            "--write",
        ],
    );
    let document = single_document(&edited.stdout);
    assert_eq!(edited.code, 0, "{document}");
    assert_eq!(
        states(&document),
        [("@gate".to_owned(), "@stale".to_owned())]
    );
    assert_eq!(tree.read(GATE), before);
    // A module no approval pins, so that the pinned change stays.
    let tally = "src/gate/tally.vib";
    let unformatted = tree.read(tally);
    tree.write(tally, &format!("{unformatted}\n\n\n"));
    let formatted = run_in(tree.path(), &["--format", "json", "fmt", tally, "--write"]);
    let document = single_document(&formatted.stdout);
    assert_eq!(formatted.code, 0, "{document}");
    assert_eq!(document["payload"]["written"], true, "{document}");
    assert_eq!(
        states(&document),
        [("@gate".to_owned(), "@stale".to_owned())]
    );
    assert_eq!(tree.read(GATE), before);

    let tree = gate_copy("write-voids");
    write(tree.path(), "@gate", &[]);
    let before = tree.read(GATE);
    let gate = identity(&tree, GATE);
    let edited = run_in(
        tree.path(),
        &[
            "--format",
            "json",
            "edit",
            "replace",
            "@gatePure.paths.logName.do",
            "\"return Str.concat(name \\\".text\\\")\"",
            "--write",
        ],
    );
    let document = single_document(&edited.stdout);
    assert_eq!(edited.code, 0, "{document}");
    let voids = document["payload"]["plan"]["voids"]
        .as_array()
        .expect("voids");
    assert!(
        voids
            .iter()
            .any(|voided| voided["target"] == "@gate"
                && voided["identity"] == gate.as_str()),
        "{document}"
    );
    assert_eq!(tree.read(GATE), before);
    assert_eq!(checked(tree.path(), "@gate").0, "@stale");
}

/// `ATK-approve-write-two-targets`: `approve @other --write` writes
/// `other.vibon`; `gate.vibon` is unchanged.
#[test]
fn atk_approve_write_two_targets() {
    let tree = two_targets("write-two");
    write(tree.path(), "@gate", &[]);
    let before = tree.read(GATE);
    let (code, document) = write(tree.path(), "@other", &[]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["payload"]["target"], "@other");
    assert_eq!(document["payload"]["path"], OTHER);
    assert_eq!(tree.read(GATE), before);
    assert_eq!(checked(tree.path(), "@other").0, "@current");
    assert_eq!(checked(tree.path(), "@gate").0, "@current");
}

/// 05 "Command surface": `help` lists `approve` supported, with `--write`.
#[test]
fn help_lists_the_write() {
    let outcome = run_in(Path::new("."), &["--format", "json", "help"]);
    let document = single_document(&outcome.stdout);
    let approve = document["payload"]["capabilities"]
        .as_array()
        .expect("capabilities")
        .iter()
        .find(|capability| capability["command"] == "approve")
        .expect("approve");
    assert_eq!(approve["supported"], true);
    assert!(
        document["payload"]["usage"]
            .as_str()
            .expect("usage")
            .contains("approve TARGET [--write]\n")
    );
}
