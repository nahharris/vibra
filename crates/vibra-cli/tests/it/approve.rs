//! `vibra approve TARGET [--write]` (step 18): the preview of a binary
//! target's authority. Every expectation is written from
//! `docs/spec/03-effects.md`, "Target admission" and "Filesystem policies",
//! and `docs/spec/05-tooling.md`, "Command surface" and "Command payloads".

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use crate::support::{
    TempDir, VIBRA, codes, envelope_in, files, run_in, single_document,
};

/// The gate program.
fn gate() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/gate")
}

/// Copies every file under `from` to `to`.
fn copy_tree(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).expect("a readable tree") {
        let path = entry.expect("an entry").path();
        let target = to.join(path.file_name().expect("a name"));
        if path.is_dir() {
            fs::create_dir_all(&target).expect("a directory");
            copy_tree(&path, &target);
        } else {
            fs::copy(&path, &target).expect("a copy");
        }
    }
}

/// A fresh copy of the gate program without its approval: each row starts
/// from a target nobody approved.
pub(crate) fn gate_copy(label: &str) -> TempDir {
    let directory = TempDir::new(label);
    copy_tree(&gate(), directory.path());
    fs::remove_dir_all(directory.join("approvals")).expect("the approval");
    directory
}

/// The envelope of `approve` with `arguments` in `directory`, which must
/// validate, whatever approvals it states.
pub(crate) fn approve_in(directory: &Path, arguments: &[&str]) -> (i32, Value) {
    let mut line = vec!["--format", "json", "approve"];
    line.extend_from_slice(arguments);
    let outcome = run_in(directory, &line);
    let document = single_document(&outcome.stdout);
    vibra_schema::validate_command_result(&document)
        .unwrap_or_else(|violation| panic!("{line:?}: {violation}"));
    (outcome.code, document)
}

/// 05 "Command surface": a target that is not an atom, names no target, or
/// names a library is invalid input, with no snapshot, no diagnostic, and
/// the empty payload, as for `run`. The library is the tree of
/// `V2-TOOL-approve-not-a-target`, which checks.
#[test]
fn not_a_target() {
    let tree = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/TOOL/V2-TOOL-approve-not-a-target/tree");
    let (code, check) = envelope_in(&tree, &["--format", "json", "check"]);
    assert_eq!(code, 0, "the tree checks: {check}");
    for operand in ["@lib", "@nothing", "notAnAtom"] {
        for write in [false, true] {
            let mut arguments = vec!["--format", "json", "approve", operand];
            if write {
                arguments.push("--write");
            }
            let (code, document) = envelope_in(&tree, &arguments);
            assert_eq!(code, 2, "{arguments:?}: {document}");
            assert_eq!(document["result"], "@command.invalidInput");
            assert_eq!(document["command"], "approve");
            assert_eq!(document["workspaceRevision"], Value::Null);
            assert_eq!(document["diagnostics"], json!([]));
            assert_eq!(document["payload"], json!({}));
        }
    }
    assert!(!tree.join("approvals").exists(), "nothing is written");
}

/// 03 "Target admission": for each grant the resource, the operation, the
/// policy, and the limits, from the project file alone; 04 "Startup
/// order"; 03 "Two limits of this design"; Q7's one limit. A preview writes
/// nothing and states the approval found, none here.
#[test]
fn presents_the_gate_program() {
    let tree = gate_copy("approve-preview");
    let before = files(tree.path());
    let (code, document) =
        envelope_in(tree.path(), &["--format", "json", "approve", "@gate"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["status"], "passed");
    let payload = &document["payload"];
    assert_eq!(payload["target"], "@gate");
    assert_eq!(payload["entry"]["kind"], "@proc");
    let leaves = payload["bindings"]
        .as_array()
        .expect("bindings")
        .iter()
        .map(|binding| binding["leaf"].as_str().expect("a leaf"))
        .collect::<Vec<_>>();
    assert_eq!(
        leaves,
        [
            "@args",
            "@logs",
            "@notes.list",
            "@notes.reader",
            "@out",
            "@vars",
            "@metrics"
        ]
    );
    let reader = &payload["bindings"][3];
    assert_eq!(reader["operationInterface"]["path"], "@std.fs.DirReadText");
    assert_eq!(reader["provider"], "@host.fs.directory");
    assert_eq!(
        reader["resource"],
        "{kind = @argumentPath index = 0u64 source = @args}"
    );
    assert_eq!(reader["source"], "@args");
    assert_eq!(reader["after"], json!(["@args"]));
    assert_eq!(reader["limits"], Value::Null);
    let terms = reader["terms"].as_str().expect("terms");
    assert_eq!(
        terms,
        "{format = @scopePolicy.v1 family = @filesystem expression = {kind = @fileRule \
         root = @notes.reader prefix = [] depth = @children actions = [@read] names = \
         {kind = @suffix value = \".txt\"}}}"
    );
    assert!(
        reader["policy"]
            .as_str()
            .is_some_and(|hash| hash.starts_with("sha256:"))
    );
    assert_eq!(payload["bindings"][4]["policy"], "");
    assert_eq!(payload["bindings"][4]["terms"], Value::Null);
    assert_eq!(
        payload["designLimits"]
            .as_array()
            .expect("limits")
            .iter()
            .map(|limit| limit["atom"].as_str().expect("an atom"))
            .collect::<Vec<_>>(),
        ["@authorityFollowsOpenedDirectory", "@hardLinkReplaceDenied"]
    );
    assert_eq!(payload["codeUnderRepair"], json!(["@gate"]));
    assert_eq!(payload["previous"], Value::Null);
    assert_eq!(payload["approval"]["state"], "@none");
    assert_eq!(payload["written"], false);
    assert_eq!(payload["durable"], false);
    assert_eq!(payload["path"], Value::Null);
    assert_eq!(files(tree.path()), before, "a preview writes nothing");
}

/// 03: "presentable in plain terms from the project file alone": the
/// variable the `@metrics` leaf would read, set or not, changes nothing of
/// what the built tool writes.
#[test]
fn atk_approve_from_project_alone() {
    let tree = gate_copy("approve-alone");
    let metrics = tree.join("metrics");
    fs::create_dir_all(&metrics).expect("a directory");
    let output = |set: bool| {
        let mut command = Command::new(VIBRA);
        command
            .current_dir(tree.path())
            .args(["--format", "json", "approve", "@gate"]);
        if set {
            command.env("GATE_METRICS", &metrics);
        } else {
            command.env_remove("GATE_METRICS");
        }
        let output = command.output().expect("vibra runs");
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        String::from_utf8(output.stdout).expect("UTF-8")
    };
    let set = output(true);
    let unset = output(false);
    assert_eq!(set, unset);
    assert!(set.contains("GATE_METRICS"), "the name as written: {set}");
    assert!(
        !set.contains(&metrics.display().to_string().replace('\\', "\\\\")),
        "the variable's value is never read"
    );
}

/// 05, `run`'s shape: a target whose entry has no claim, here because its
/// own signature names a type that does not exist, answers its diagnostics
/// and no presentation.
#[test]
fn atk_approve_refused_on_error() {
    let tree = gate_copy("approve-error");
    let main = tree.read("src/gate/main.vib");
    let broken = main.replacen("    out: StdoutText\n", "    out: Missing\n", 1);
    assert_ne!(broken, main, "the entry's parameter is written so");
    tree.write("src/gate/main.vib", &broken);
    let (code, document) =
        envelope_in(tree.path(), &["--format", "json", "approve", "@gate"]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert!(!codes(&document).is_empty(), "{document}");
    assert_eq!(document["payload"], json!({}));
    let human = run_in(tree.path(), &["approve", "@gate"]);
    assert_eq!(human.code, 1);
    assert!(human.stdout.is_empty(), "{}", human.stdout);
}

/// 05 "Claim and witness": an error that no field of the entry's claim is
/// computed from leaves the claim and the binding plan decided, so the
/// preview answers the error and presents the target beside it, as it
/// presents the tree without the error.
#[test]
fn approve_presents_beside_an_error_in_tests() {
    let clean = gate_copy("approve-beside-clean");
    let (code, expected) = approve_in(clean.path(), &["@gate"]);
    assert_eq!(code, 0, "{expected}");
    let tree = gate_copy("approve-beside");
    let tests = tree.read("tests/main.vib");
    tree.write(
        "tests/main.vib",
        &format!("{tests}\nfn wrong returns r: I32 do return \"text\" endfn\n"),
    );
    let (code, document) = approve_in(tree.path(), &["@gate"]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    let diagnostics = document["diagnostics"].as_array().expect("diagnostics");
    assert_eq!(diagnostics.len(), 1, "{document}");
    assert_eq!(diagnostics[0]["code"], "@type.mismatch");
    assert_eq!(diagnostics[0]["primarySpan"]["sourceId"], "tests/main.vib");
    let payload = &document["payload"];
    for field in ["target", "entry", "claim", "bindings"] {
        assert_ne!(payload[field], Value::Null, "{field}: {document}");
        assert_eq!(payload[field], expected["payload"][field], "{field}");
    }
}

/// Q8: each record describes one document. `previous` is the approval the
/// snapshot holds, with its own state and identity; `approval` is the
/// document computed, `@current` when it is the one installed and `@none`
/// otherwise. With no approval, `previous` is null and the candidate
/// `@none`; with the candidate installed, both are `@current` with one
/// identity; once a pinned file changes, `previous` is `@stale` with the
/// identity found and the candidate `@none` with another, and the
/// envelope's `approvals` states what changed.
#[test]
fn atk_approve_state_and_identity() {
    let tree = gate_copy("approve-state");
    let (_, none) = approve_in(tree.path(), &["@gate"]);
    assert_eq!(none["payload"]["previous"], Value::Null);
    assert_eq!(none["payload"]["approval"]["state"], "@none");
    assert_eq!(none["approvals"], json!([]));
    let identity = none["payload"]["approval"]["identity"].clone();
    let snapshot = vibra_workspace::SourceSnapshot::capture(
        &vibra_workspace::RealTree::new(),
        tree.path(),
        vibra_workspace::Discovery::Exact,
        vibra_workspace::Mode::Shared,
    );
    if let Some(hold) = snapshot.hold {
        hold.release();
    }
    let snapshot = snapshot.snapshot.expect("a snapshot");
    let check = vibra_workspace::check_snapshot(
        &snapshot,
        Some("@gate"),
        &vibra_workspace::Expectations::default(),
    );
    let presentation = vibra_workspace::present::present(&snapshot, &check, "@gate")
        .expect("presents");
    let candidate =
        vibra_workspace::present::approval_document(&presentation, &snapshot)
            .expect("a candidate");
    assert_eq!(identity, candidate.identity());
    tree.write("approvals/gate.vibon", &candidate.canonical_bytes());
    let (code, current) = approve_in(tree.path(), &["@gate"]);
    assert_eq!(code, 0, "{current}");
    assert_eq!(
        current["payload"]["previous"],
        json!({"state": "@current", "identity": identity})
    );
    assert_eq!(current["payload"]["approval"]["state"], "@current");
    assert_eq!(current["payload"]["approval"]["identity"], identity);
    assert_eq!(current["approvals"][0]["state"], "@current");
    assert_eq!(current["approvals"][0]["identity"], identity);
    let project = tree.read("project.vibon");
    tree.write("project.vibon", &format!("{project}\n"));
    let (code, stale) = approve_in(tree.path(), &["@gate"]);
    assert_eq!(code, 0, "{stale}");
    assert_eq!(
        stale["payload"]["previous"],
        json!({"state": "@stale", "identity": identity})
    );
    assert_eq!(stale["payload"]["approval"]["state"], "@none");
    assert_ne!(stale["payload"]["approval"]["identity"], identity);
    assert_eq!(stale["approvals"][0]["identity"], identity);
    assert_eq!(
        stale["approvals"][0]["causes"],
        json!([{"kind": "@file", "subject": "project.vibon"}])
    );
    let human = run_in(tree.path(), &["approve", "@gate"]);
    assert!(human.stdout.contains("project.vibon"), "{}", human.stdout);
}

/// Q7, Q8: the units an approval does not pin are listed, a library of the
/// package included, and the human format prints each with the limit, the
/// two limits of the design with their sentences, and the policies as
/// rules.
#[test]
fn atk_approve_code_under_repair_shown() {
    let tree = gate_copy("approve-repair");
    let project = tree.read("project.vibon").replacen(
        "  ]\n  dependencies:",
        "    {name = @gateLib kind = @lib root = \"src/gateLib\"}\n  ]\n  dependencies =",
        1,
    );
    tree.write("project.vibon", &project);
    tree.write(
        "src/gateLib/count.vib",
        "fn one returns r: I32 do return 1i32 endfn\n",
    );
    let (code, document) =
        envelope_in(tree.path(), &["--format", "json", "approve", "@gate"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(
        document["payload"]["codeUnderRepair"],
        json!(["@gate", "@gateLib"])
    );
    let human = run_in(tree.path(), &["approve", "@gate"]);
    assert_eq!(human.code, 0, "{}", human.stderr);
    for limit in document["payload"]["designLimits"]
        .as_array()
        .expect("limits")
    {
        let sentence = limit["sentence"].as_str().expect("a sentence");
        assert!(human.stdout.contains(sentence), "{sentence}");
    }
    let repair = human
        .stdout
        .lines()
        .find(|line| line.contains("@gateLib"))
        .expect("the code under repair is printed");
    assert!(
        repair.contains("@gate,") || repair.contains("@gate "),
        "{repair}"
    );
    assert!(human.stdout.contains("\".txt\""), "the rule in plain terms");
    assert!(human.stdout.contains("@notes.reader"));
}
