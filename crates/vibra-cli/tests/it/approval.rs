//! Step 14: approvals through the command line. The trees are the cases of
//! `conformance/cases/GRANT/V2-GRANT-approval-*`, copied so that a row can
//! change them; every expectation is written from
//! `docs/spec/05-tooling.md`, "Snapshot, claim and witness identity",
//! "Command surface", and "Versioned envelope and results", and from
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q9, Q10, Q11, Q40, and Q61.
//!
//! A run needs the directory driver (`vibra_fs_scope::supported`): where it
//! is absent each run row writes `NOT RUN` and the other rows still pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use vibra_workspace::approval::{self, Approval};
use vibra_workspace::run::{CommandResult, Launch, run_target};
use vibra_workspace::{
    Discovery, Expectations, MemoryBudget, Mode, RealTree, SourceSnapshot,
    decode_world, workspace_revision,
};

use crate::support::{TempDir, VIBRA, codes, run_in, single_document};

/// The approval of `@gate`.
const APPROVAL: &str = "approvals/gate.vibon";

/// The approval of `@other` in the trees with two binary targets.
const OTHER: &str = "approvals/other.vibon";

/// The entry of `@gate`, the subject of a claim cause.
const ENTRY: &str =
    "sha256:9e05d52fa282bea74d0b45fbe673e577902b492b53604239b7afa085b517c979";

/// The one test the approval of `A` selects.
const FIRST: &str = "@tests.main.\"the summary counts each note and the total\"";

/// Another test of the same module.
const SECOND: &str =
    "@tests.main.\"the log holds each note, the summary, and the metric's line\"";

/// The variable the `@metrics` recipe reads.
const METRICS: &str = "GATE_METRICS";

/// What the program shows for `a.txt` (2 lines) and `b.txt` (3 lines).
const TWO_NOTES_SHOWN: &str = "a: 2 lines\nb: 3 lines\n2 notes, 5 lines\n";

/// The tree of the case `id` of `conformance/cases/GRANT`.
fn case_tree(id: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/GRANT")
        .join(id)
        .join("tree")
}

/// Copies every file under `from` to `to`.
fn copy_tree(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).expect("a readable case tree") {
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

/// A fresh copy of the tree of the case `id`.
fn copy_case(id: &str, label: &str) -> TempDir {
    let directory = TempDir::new(&format!("approval-{label}"));
    copy_tree(&case_tree(id), directory.path());
    directory
}

/// Tree `A` with its approval: the release program, current.
fn tree_a(label: &str) -> TempDir {
    copy_case("V2-GRANT-approval-current", label)
}

/// Tree `A` with a second binary target `@other`, both approved, current.
fn tree_b(label: &str) -> TempDir {
    let tree = copy_case("V2-GRANT-approval-two-targets-shared-tests", label);
    edit(
        &tree,
        "tests/main.vib",
        "// what one run",
        "// What one run",
    );
    tree
}

/// Replaces the one `old` of the file `relative` of `tree` with `new`.
fn edit(tree: &TempDir, relative: &str, old: &str, new: &str) {
    let text = tree.read(relative);
    assert_eq!(
        text.matches(old).count(),
        1,
        "{old:?} occurs once in {relative}"
    );
    tree.write(relative, &text.replacen(old, new, 1));
}

/// A digest no input of these trees has.
fn nobody(byte: &str) -> String {
    format!("sha256:{}", byte.repeat(32))
}

/// The identity of the approval document `relative` under `tree`, as the
/// decoder gives it; the engine's host test holds that identity to the
/// SHA-256 of the file's bytes.
fn identity_at(tree: &Path, relative: &str) -> String {
    let bytes = fs::read(tree.join(relative)).expect("the approval");
    Approval::decode(relative, &bytes)
        .expect("the approval decodes")
        .identity()
        .to_owned()
}

/// [`identity_at`] of a copied tree.
fn identity(tree: &TempDir, relative: &str) -> String {
    identity_at(tree.path(), relative)
}

/// The snapshot of `tree`, which must capture.
fn snapshot_of(tree: &Path) -> SourceSnapshot {
    let captured =
        SourceSnapshot::capture(&RealTree::new(), tree, Discovery::Exact, Mode::Shared);
    if let Some(hold) = captured.hold {
        hold.release();
    }
    captured.snapshot.expect("a snapshot")
}

/// The digest of the pinned file `source_id` of `tree`.
fn pinned_digest(tree: &Path, source_id: &str) -> String {
    approval::pinned(&snapshot_of(tree))
        .into_iter()
        .find(|file| file.source_id == source_id)
        .map(|file| file.digest)
        .expect("a pinned file")
}

/// The envelope of `vibra --format json ARGUMENTS...` run in `directory`,
/// checked against the published schema, and the exit code.
fn cli(directory: &Path, arguments: &[&str]) -> (i32, Value) {
    let mut line = vec!["--format", "json"];
    line.extend_from_slice(arguments);
    let outcome = run_in(directory, &line);
    let document = single_document(&outcome.stdout);
    vibra_schema::validate_command_result(&document).unwrap_or_else(|violation| {
        panic!("the envelope of {line:?} violates its schema: {violation}")
    });
    (outcome.code, document)
}

/// One stated approval: its target, state, and causes as `(kind, subject)`.
type Stated = (String, String, Vec<(String, String)>);

/// One row's expected approval, as [`Stated`] is written.
type Expected<'a> = (&'a str, &'a str, Vec<(&'a str, &'a str)>);

/// Each stated approval of `document`.
fn stated(document: &Value) -> Vec<Stated> {
    document["approvals"]
        .as_array()
        .expect("approvals")
        .iter()
        .map(|approval| {
            let causes = approval["causes"]
                .as_array()
                .expect("causes")
                .iter()
                .map(|cause| {
                    (
                        cause["kind"].as_str().expect("a kind").to_owned(),
                        cause["subject"].as_str().expect("a subject").to_owned(),
                    )
                })
                .collect();
            (
                approval["target"].as_str().expect("a target").to_owned(),
                approval["state"].as_str().expect("a state").to_owned(),
                causes,
            )
        })
        .collect()
}

/// One stated approval, for the expectations.
fn one(
    target: &str,
    state: &str,
    causes: &[(&str, &str)],
) -> (String, String, Vec<(String, String)>) {
    (
        target.to_owned(),
        state.to_owned(),
        causes
            .iter()
            .map(|(kind, subject)| ((*kind).to_owned(), (*subject).to_owned()))
            .collect(),
    )
}

/// The source identities the related locations of the diagnostic `index`
/// of `document` name.
fn related_sources(document: &Value, index: usize) -> Vec<String> {
    document["diagnostics"][index]["related"]
        .as_array()
        .expect("related")
        .iter()
        .filter_map(|related| related["span"]["sourceId"].as_str().map(str::to_owned))
        .collect()
}

/// The text the primary span of the diagnostic `index` of `document`
/// covers in `tree`.
fn primary_text(tree: &TempDir, document: &Value, index: usize) -> (String, String) {
    let span = &document["diagnostics"][index]["primarySpan"];
    let source = span["sourceId"].as_str().expect("a source").to_owned();
    let start =
        usize::try_from(span["start"].as_u64().expect("a start")).expect("small");
    let end = usize::try_from(span["end"].as_u64().expect("an end")).expect("small");
    let text = tree.read(&source)[start..end].to_owned();
    (source, text)
}

/// Whether the directory driver exists (`vibra_fs_scope::supported`);
/// writes `NOT RUN` for `row` to standard error, past the harness's capture,
/// when not.
fn has_directory_driver(row: &str) -> bool {
    use std::io::Write as _;
    if vibra_fs_scope::supported() {
        return true;
    }
    let _ = writeln!(
        std::io::stderr(),
        "NOT RUN: {row}: no directory driver on this platform"
    );
    false
}

/// A working directory for a run: `logs/` empty and `notes/` holding
/// `a.txt` (two lines) and `b.txt` (three).
fn scene(label: &str) -> TempDir {
    let directory = TempDir::new(&format!("approval-run-{label}"));
    fs::create_dir_all(directory.join("logs")).expect("the log directory");
    directory.write("notes/a.txt", "one\ntwo\n");
    directory.write("notes/b.txt", "1\n2\n3");
    directory
}

/// What the built binary did.
struct Ran {
    code: i32,
    stdout: String,
    stderr: String,
}

/// `vibra --workspace WORKSPACE ARGUMENTS... -- NOTES`, run by the built
/// binary in `directory` with `GATE_METRICS` unset.
fn vibra_run(
    directory: &Path,
    workspace: &Path,
    arguments: &[&str],
    notes: &Path,
) -> Ran {
    let output = Command::new(VIBRA)
        .arg("--workspace")
        .arg(workspace)
        .args(arguments)
        .arg("--")
        .arg(notes)
        .current_dir(directory)
        .env_remove(METRICS)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("the binary runs");
    Ran {
        code: output.status.code().expect("an exit status"),
        stdout: String::from_utf8(output.stdout).expect("UTF-8"),
        stderr: String::from_utf8(output.stderr).expect("UTF-8"),
    }
}

/// The envelope of `vibra --workspace W --format json run ...`.
fn run_envelope(
    directory: &Path,
    workspace: &Path,
    arguments: &[&str],
    notes: &Path,
) -> (i32, Value) {
    let mut line = vec!["--format", "json", "run"];
    line.extend_from_slice(arguments);
    let ran = vibra_run(directory, workspace, &line, notes);
    let document = single_document(&ran.stdout);
    vibra_schema::validate_command_result(&document).unwrap_or_else(|violation| {
        panic!("the envelope of {line:?} violates its schema: {violation}")
    });
    (ran.code, document)
}

/// The workspace revision of the snapshot of `tree`.
fn revision_of(tree: &Path) -> String {
    workspace_revision(&snapshot_of(tree).revision_records()).expect("a revision")
}

/// `ATK-approval-state-stated`: every `workspaceCheck` tree of the matrix
/// that says "stated", through `check`: accepted with no diagnostic, and
/// the state and causes the row names, in the order of Q9, each approval
/// with the identity of its document's bytes. A changed binding also
/// changes the claim, which holds the target's approved bindings and
/// policies (05, the claim row of the identity table).
#[test]
fn atk_approval_state_stated() {
    let file = |subject| ("@file", subject);
    let claim = ("@claim", ENTRY);
    let rows: Vec<(&str, Vec<Expected<'_>>)> = vec![
        (
            "V2-GRANT-approval-current",
            vec![("@gate", "@current", vec![])],
        ),
        ("V2-GRANT-approval-absent-runs", vec![]),
        (
            "V2-GRANT-approval-stale-test",
            vec![("@gate", "@stale", vec![file("tests/main.vib")])],
        ),
        (
            "V2-GRANT-approval-stale-helper",
            vec![("@gate", "@stale", vec![file("tests/helpers.vib")])],
        ),
        (
            "V2-GRANT-approval-helper-in-own-target-not-pinned",
            vec![("@gate", "@current", vec![])],
        ),
        (
            "V2-GRANT-approval-stale-test-added",
            vec![("@gate", "@stale", vec![file("tests/extra.vib")])],
        ),
        (
            "V2-GRANT-approval-stale-fixture-constant",
            vec![("@gate", "@stale", vec![file("tests/main.vib")])],
        ),
        (
            "V2-GRANT-approval-stale-project-file",
            vec![("@gate", "@stale", vec![file("project.vibon")])],
        ),
        (
            "V2-GRANT-approval-stale-dependency",
            vec![(
                "@gate",
                "@stale",
                vec![file("gate-pure/src/gatePure/lines.vib")],
            )],
        ),
        (
            "V2-GRANT-approval-stale-claim",
            vec![("@gate", "@stale", vec![claim])],
        ),
        (
            "V2-GRANT-approval-unapproved-binding",
            vec![(
                "@gate",
                "@stale",
                vec![file("project.vibon"), ("@binding", "@notes.reader"), claim],
            )],
        ),
        (
            "V2-GRANT-approval-binding-added",
            vec![(
                "@gate",
                "@stale",
                vec![
                    file("project.vibon"),
                    file("tests/main.vib"),
                    ("@binding", "@echo"),
                    claim,
                ],
            )],
        ),
        (
            "V2-GRANT-approval-one-fault",
            vec![(
                "@gate",
                "@stale",
                vec![file("project.vibon"), ("@binding", "@logs"), claim],
            )],
        ),
        (
            "V2-GRANT-approval-body-edit-current",
            vec![("@gate", "@current", vec![])],
        ),
        (
            "V2-GRANT-approval-module-added-current",
            vec![("@gate", "@current", vec![])],
        ),
        (
            "V2-GRANT-approval-result-renamed-current",
            vec![("@gate", "@current", vec![])],
        ),
        (
            "V2-GRANT-approval-pinned-set-by-kind",
            vec![("@gate", "@current", vec![])],
        ),
        (
            "V2-GRANT-approval-selection-missing",
            vec![(
                "@gate",
                "@stale",
                vec![("@selection", "@tests.main.\"no such test\"")],
            )],
        ),
        (
            "V2-GRANT-approval-two-targets-shared-tests",
            vec![
                ("@gate", "@stale", vec![file("tests/main.vib")]),
                ("@other", "@stale", vec![file("tests/main.vib")]),
            ],
        ),
        (
            "V2-GRANT-approval-ignored-entry",
            vec![("@gate", "@current", vec![])],
        ),
    ];
    for (id, expected) in rows {
        let tree = case_tree(id);
        let (code, document) = cli(&tree, &["check"]);
        assert_eq!(code, 0, "{id}: {document}");
        assert_eq!(document["diagnostics"], json!([]), "{id}");
        let expected = expected
            .iter()
            .map(|(target, state, causes)| one(target, state, causes))
            .collect::<Vec<_>>();
        assert_eq!(stated(&document), expected, "{id}");
        for approval in document["approvals"].as_array().expect("approvals") {
            let name = approval["target"]
                .as_str()
                .expect("a target")
                .trim_start_matches('@');
            let relative = format!("approvals/{name}.vibon");
            assert_eq!(approval["identity"], identity_at(&tree, &relative), "{id}");
        }
    }

    // The toolchain cause names the approved digest.
    let tree = case_tree("V2-GRANT-approval-stale-toolchain");
    let text = fs::read_to_string(tree.join(APPROVAL)).expect("the approval");
    let approved = text
        .split("toolchain = \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("a toolchain digest");
    let (code, document) = cli(&tree, &["check"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(
        stated(&document),
        [one("@gate", "@stale", &[("@toolchain", approved)])]
    );

    // The dependency's project file is pinned too.
    let tree = tree_a("dependency-project");
    edit(
        &tree,
        "gate-pure/project.vibon",
        "{\n",
        "{\n  // The pure helpers.\n",
    );
    let (_, document) = cli(tree.path(), &["check"]);
    assert_eq!(
        stated(&document),
        [one(
            "@gate",
            "@stale",
            &[("@file", "gate-pure/project.vibon")]
        )]
    );

    // A test module removed: every source record of `@tests` is pinned.
    let tree = tree_a("test-removed");
    fs::remove_file(tree.join("tests/helpers.vib")).expect("remove the module");
    let (code, document) = cli(tree.path(), &["check"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(
        stated(&document),
        [one("@gate", "@stale", &[("@file", "tests/helpers.vib")])]
    );

    // A binding's limits: the project file and the leaf, each known from
    // the bytes; the claim, which holds the approved bindings, may follow.
    let tree = tree_a("binding-limits");
    edit(
        &tree,
        "project.vibon",
        "@args = {provider = @host.env.args resource = {kind = @processArguments} after = []}",
        "@args = {provider = @host.env.args resource = {kind = @processArguments} limits = {invocations = 4u64} after = []}",
    );
    let (code, document) = cli(tree.path(), &["check"]);
    assert_eq!(code, 0, "{document}");
    let [(target, state, causes)] = &stated(&document)[..] else {
        panic!("one approval: {document}");
    };
    assert_eq!((target.as_str(), state.as_str()), ("@gate", "@stale"));
    let byte_causes = [
        ("@file".to_owned(), "project.vibon".to_owned()),
        ("@binding".to_owned(), "@args".to_owned()),
    ];
    assert_eq!(causes.get(..2), Some(&byte_causes[..]), "{document}");
    assert!(
        causes[2..].is_empty()
            || causes[2..] == [("@claim".to_owned(), ENTRY.to_owned())],
        "{document}"
    );

    // Two targets over the same tests, with no change: both current.
    let tree = tree_b("two-current");
    let (_, document) = cli(tree.path(), &["check"]);
    assert_eq!(
        stated(&document),
        [
            one("@gate", "@current", &[]),
            one("@other", "@current", &[])
        ]
    );
}

/// `ATK-approval-envelope-names-identity`: `check`, `test`, and `run` on
/// `A` each state the one approval, current, with the identity of its
/// file's bytes.
#[test]
fn atk_approval_envelope_names_identity() {
    let tree = tree_a("identity");
    let expected = json!([{
        "target": "@gate",
        "identity": identity(&tree, APPROVAL),
        "state": "@current",
        "causes": []
    }]);
    for command in [&["check"][..], &["test"][..]] {
        let (code, document) = cli(tree.path(), command);
        assert_eq!(code, 0, "{command:?}: {document}");
        assert_eq!(document["approvals"], expected, "{command:?}");
    }
    if !has_directory_driver("ATK-approval-envelope-names-identity, run") {
        return;
    }
    let scene = scene("identity");
    let (code, document) =
        run_envelope(scene.path(), tree.path(), &[], &scene.join("notes"));
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["approvals"], expected);
}

/// `ATK-approval-expected-current`: a pin on the current approval admits
/// the check.
#[test]
fn atk_approval_expected_current() {
    let tree = tree_a("expected-current");
    let pin = identity(&tree, APPROVAL);
    let (code, document) = cli(tree.path(), &["check", "--expect-approval", &pin]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["diagnostics"], json!([]));
    assert_eq!(stated(&document), [one("@gate", "@current", &[])]);
}

/// `ATK-approval-expected-missing`: with no approval the pin is one
/// `@project.staleApproval` with no location, and nothing else.
#[test]
fn atk_approval_expected_missing() {
    let tree = copy_case("V2-GRANT-approval-absent-runs", "expected-missing");
    let pin = identity(&tree_a("expected-missing-source"), APPROVAL);
    let (code, document) = cli(tree.path(), &["check", "--expect-approval", &pin]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(codes(&document), ["@project.staleApproval"]);
    assert_eq!(
        document["diagnostics"][0]["primarySpan"]["sourceId"],
        Value::Null
    );
    assert_eq!(document["approvals"], json!([]));
}

/// `ATK-approval-expected-replaced`: a freshly written, current approval of
/// another selection is stated, but is not the pin, which is refused at the
/// fresh document's `format`.
#[test]
fn atk_approval_expected_replaced() {
    let tree = tree_a("expected-replaced");
    let pin = identity(&tree, APPROVAL);
    edit(&tree, APPROVAL, FIRST, SECOND);
    let (code, document) = cli(tree.path(), &["check", "--expect-approval", &pin]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(codes(&document), ["@project.staleApproval"]);
    assert_eq!(
        primary_text(&tree, &document, 0),
        (APPROVAL.to_owned(), "@approval.v2".to_owned())
    );
    assert_eq!(
        document["approvals"][0]["identity"],
        identity(&tree, APPROVAL)
    );
    assert_eq!(stated(&document), [one("@gate", "@current", &[])]);
}

/// `ATK-approval-expected-void`: a pin on a stale approval is the one
/// `@project.staleApproval`, related to the changed file.
#[test]
fn atk_approval_expected_void() {
    let tree = copy_case("V2-GRANT-approval-stale-test", "expected-void");
    let pin = identity(&tree, APPROVAL);
    let (code, document) = cli(tree.path(), &["check", "--expect-approval", &pin]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(codes(&document), ["@project.staleApproval"]);
    assert_eq!(related_sources(&document, 0), ["tests/main.vib"]);
    assert_eq!(
        stated(&document),
        [one("@gate", "@stale", &[("@file", "tests/main.vib")])]
    );
}

/// `ATK-approval-expected-binding`: a pin on an approval whose binding
/// changed is one `@grant.invalidBinding` at the recipe, and nothing else.
#[test]
fn atk_approval_expected_binding() {
    let tree = copy_case("V2-GRANT-approval-unapproved-binding", "expected-binding");
    let pin = identity(&tree, APPROVAL);
    let (code, document) = cli(tree.path(), &["check", "--expect-approval", &pin]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(codes(&document), ["@grant.invalidBinding"]);
    let (source, recipe) = primary_text(&tree, &document, 0);
    assert_eq!(source, "project.vibon");
    assert!(recipe.contains("\".md\""), "the reader's recipe: {recipe}");
}

/// `ATK-approval-expected-absent-without-option`: with no approval and no
/// pin, `check`, `test`, and `run` are accepted and state nothing; with the
/// replaced approval and no pin, the fresh document is stated current.
#[test]
fn atk_approval_expected_absent_without_option() {
    let tree = copy_case("V2-GRANT-approval-absent-runs", "absent-without");
    for command in [&["check"][..], &["test"][..]] {
        let (code, document) = cli(tree.path(), command);
        assert_eq!(code, 0, "{command:?}: {document}");
        assert_eq!(document["approvals"], json!([]), "{command:?}");
    }
    if has_directory_driver("ATK-approval-expected-absent-without-option, run") {
        let scene = scene("absent-without");
        let (code, document) =
            run_envelope(scene.path(), tree.path(), &[], &scene.join("notes"));
        assert_eq!(code, 0, "{document}");
        assert_eq!(document["approvals"], json!([]));
    }
    let replaced = tree_a("replaced-without");
    edit(&replaced, APPROVAL, FIRST, SECOND);
    let (code, document) = cli(replaced.path(), &["check"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(
        document["approvals"][0]["identity"],
        identity(&replaced, APPROVAL)
    );
    assert_eq!(stated(&document), [one("@gate", "@current", &[])]);
}

/// `ATK-approval-matrix`: on `A` with a second target whose approval is
/// stale by its claim, every command that takes a snapshot states both
/// approvals; the partial check states the uncovered target's
/// `@unchecked`, since its one cause needs the check; a test run that stops
/// before its check (a test module that does not parse, a module past the
/// nesting limit) states both as `check` does on the same tree; a command
/// that takes no snapshot, or whose capture fails, carries `approvals: []`
/// and `workspaceRevision: null`.
#[test]
fn atk_approval_matrix() {
    let tree = tree_b("matrix");
    let other = fs::read_to_string(tree.join(OTHER)).expect("the approval");
    let claim = other
        .split("claim: \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("a claim")
        .to_owned();
    edit(&tree, OTHER, &claim, &nobody("ab"));
    let other_entry = other
        .split("entry: \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("an entry")
        .to_owned();
    tree.write("notes.vibon", "{a = 1i32}\n");
    let claimed = one("@other", "@stale", &[("@claim", &other_entry)]);

    let (code, document) = cli(tree.path(), &["check"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(
        stated(&document),
        [one("@gate", "@current", &[]), claimed.clone()]
    );

    let (code, document) = cli(tree.path(), &["check", "@gate"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(
        stated(&document),
        [
            one("@gate", "@current", &[]),
            one("@other", "@unchecked", &[])
        ]
    );

    let (code, document) = cli(tree.path(), &["test"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(stated(&document), [one("@gate", "@current", &[]), claimed]);

    // Neither claim is decided without a check.
    let unchecked = [
        one("@gate", "@unchecked", &[]),
        one("@other", "@unchecked", &[]),
    ];
    for command in [&["query", "@workspace"][..], &["fmt", "tests/main.vib"][..]] {
        let (code, document) = cli(tree.path(), command);
        assert_eq!(code, 0, "{command:?}: {document}");
        assert_eq!(stated(&document), unchecked, "{command:?}");
    }

    let unparsed = tree_b("matrix-unparsed");
    unparsed.write("tests/broken.vib", UNPARSED_TEST);
    let added = [("@file", "tests/broken.vib")];
    stops_early_stating(
        &unparsed,
        &[&["test"]],
        &["@syntax.unmatchedDelimiter", "@syntax.unmatchedDelimiter"],
        &[
            one("@gate", "@stale", &added),
            one("@other", "@stale", &added),
        ],
    );
    let deep = tree_b("matrix-deep");
    deep.write("src/gate/deep.vib", &past_the_nesting_limit());
    stops_early_stating(
        &deep,
        &[&["test"], &["test", FIRST]],
        &["@tool.limitExceeded"],
        &[
            one("@gate", "@unchecked", &[]),
            one("@other", "@unchecked", &[]),
        ],
    );

    let fault = TempDir::project(
        "approval-matrix-fault",
        "{format = @project.v2 package = {name = \"t\"}}",
        &[],
    );
    let none: [(&Path, &[&str]); 4] = [
        (tree.path(), &["help"]),
        (tree.path(), &["reference", "grammar"]),
        (tree.path(), &["query", "@type.mismatch"]),
        (fault.path(), &["check"]),
    ];
    for (directory, command) in none {
        let (_, document) = cli(directory, command);
        assert_eq!(document["approvals"], json!([]), "{command:?}");
        assert_eq!(document["workspaceRevision"], Value::Null, "{command:?}");
    }

    if has_directory_driver("ATK-approval-matrix, run") {
        let scene = scene("matrix");
        let (code, document) =
            run_envelope(scene.path(), tree.path(), &["@gate"], &scene.join("notes"));
        assert_eq!(code, 0, "{document}");
        let targets = stated(&document)
            .into_iter()
            .map(|(target, _, _)| target)
            .collect::<Vec<_>>();
        assert_eq!(targets, ["@gate", "@other"]);
    }
}

/// `ATK-approval-byte-cause-decides-unchecked`: a pinned byte changed makes
/// `@gate`'s approval stale under a partial check that does not cover it
/// and under a syntax-only `fmt` alike; with the byte restored and the
/// entry's row changed instead, the partial check states it `@unchecked`.
#[test]
fn atk_approval_byte_cause_decides_unchecked() {
    let tree = tree_b("byte-cause");
    tree.write("notes.vibon", "{a = 1i32}\n");
    edit(
        &tree,
        "tests/main.vib",
        "// What one run",
        "// what one run",
    );
    let byte = one("@gate", "@stale", &[("@file", "tests/main.vib")]);
    for command in [&["check", "@other"][..], &["fmt", "notes.vibon"][..]] {
        let (code, document) = cli(tree.path(), command);
        assert_eq!(code, 0, "{command:?}: {document}");
        assert_eq!(stated(&document).first(), Some(&byte), "{command:?}");
    }
    edit(
        &tree,
        "tests/main.vib",
        "// what one run",
        "// What one run",
    );
    edit(
        &tree,
        "src/gate/main.vib",
        "performs {EnvReadArgs DirList DirReadText DirWriteText StdoutText}\n  visibility @public",
        "performs {EnvReadArgs EnvReadVar DirList DirReadText DirWriteText StdoutText}\n  visibility @public",
    );
    let (_, document) = cli(tree.path(), &["check", "@other"]);
    assert_eq!(
        stated(&document).first(),
        Some(&one("@gate", "@unchecked", &[]))
    );
}

/// `ATK-approval-fmt-syntax-only-states`: a syntax-only `fmt` states what
/// the bytes decide and nothing a check would. With no byte cause the claim
/// is the one undecided cause, so the approval is `@unchecked` (Q61, and
/// 05: a syntax-only `fmt` never decides a claim); a dependency module's
/// byte makes it `@stale` with `@file`; a changed entry row is a cause only
/// a check knows, so it stays `@unchecked`.
#[test]
fn atk_approval_fmt_syntax_only_states() {
    let tree = tree_a("fmt-states");
    tree.write("notes.vibon", "{a = 1i32}\n");
    let fmt = |tree: &TempDir| {
        let (code, document) = cli(tree.path(), &["fmt", "notes.vibon"]);
        assert_eq!(code, 0, "{document}");
        stated(&document)
    };
    assert_eq!(fmt(&tree), [one("@gate", "@unchecked", &[])]);
    edit(
        &tree,
        "gate-pure/src/gatePure/lines.vib",
        "    return breaks",
        "    return U64.add(breaks 0u64)",
    );
    assert_eq!(
        fmt(&tree),
        [one(
            "@gate",
            "@stale",
            &[("@file", "gate-pure/src/gatePure/lines.vib")]
        )]
    );
    edit(
        &tree,
        "gate-pure/src/gatePure/lines.vib",
        "    return U64.add(breaks 0u64)",
        "    return breaks",
    );
    edit(
        &tree,
        "src/gate/main.vib",
        "performs {EnvReadArgs DirList DirReadText DirWriteText StdoutText}\n  visibility @public",
        "performs {EnvReadArgs EnvReadVar DirList DirReadText DirWriteText StdoutText}\n  visibility @public",
    );
    assert_eq!(fmt(&tree), [one("@gate", "@unchecked", &[])]);
}

/// `ATK-pin-run-target-mismatch`: `@gate`'s approval does not admit
/// `run @other`, and admits `run @gate`, which proceeds.
#[test]
fn atk_pin_run_target_mismatch() {
    let tree = tree_b("run-target");
    let pin = identity(&tree, APPROVAL);
    let scene = scene("run-target");
    let (code, document) = run_envelope(
        scene.path(),
        tree.path(),
        &["@other", "--expect-approval", &pin],
        &scene.join("notes"),
    );
    assert_eq!(code, 1, "{document}");
    assert_eq!(codes(&document), ["@project.staleApproval"]);
    if !has_directory_driver("ATK-pin-run-target-mismatch, run @gate") {
        return;
    }
    let (code, document) = run_envelope(
        scene.path(),
        tree.path(),
        &["@gate", "--expect-approval", &pin],
        &scene.join("notes"),
    );
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["payload"]["stdout"], TWO_NOTES_SHOWN);
}

/// `ATK-pin-empty-voids-not-admission` through the command line: a write
/// pinned to an approval no document has is refused, and nothing is
/// written.
#[test]
fn atk_pin_empty_voids_not_admission() {
    let tree = tree_a("empty-voids");
    let text = tree.read("tests/main.vib");
    let unformatted = format!("{text}\n\n\n");
    tree.write("tests/main.vib", &unformatted);
    let (code, document) = cli(
        tree.path(),
        &[
            "fmt",
            "tests/main.vib",
            "--write",
            "--expect-approval",
            &nobody("cd"),
        ],
    );
    assert_eq!(code, 1, "{document}");
    assert_eq!(codes(&document), ["@project.staleApproval"]);
    assert_eq!(
        tree.read("tests/main.vib"),
        unformatted,
        "nothing is written"
    );
}

/// The `@logs` recipe of the copy whose log is a module of `@tests`: its
/// file rule names `gate.vib`.
const LOG_INTO_TESTS_RECIPE: &str =
    "sha256:dc5f380a111b1bac8f80cf154aff239fe1e57f8d3c4a4cfa521db3a7c396b3b7";

/// The entry's claim in that copy, which holds the changed policy.
const LOG_INTO_TESTS_CLAIM: &str =
    "sha256:ae735e86f84410a12466e0edb98b1db3436f5572992661fe1f634e710960ffbb";

/// `ATK-run-pin-admits-snapshot`: the pin admits the snapshot the run starts
/// from. `run @gate --expect-approval D` proceeds when the program writes
/// `logs/gate.log`, and when a copy's `@logs` grant reaches a module of
/// `@tests`, a pinned file; the envelope describes the starting snapshot;
/// in human format the program's bytes go straight through and the tool
/// writes nothing; a following `check` states the second copy's approval
/// stale.
#[test]
fn atk_run_pin_admits_snapshot() {
    if !has_directory_driver("ATK-run-pin-admits-snapshot") {
        return;
    }
    let tree = tree_a("run-pin");
    let pin = identity(&tree, APPROVAL);
    let scene = scene("run-pin");
    let revision = revision_of(tree.path());
    let (code, document) = run_envelope(
        scene.path(),
        tree.path(),
        &["@gate", "--expect-approval", &pin],
        &scene.join("notes"),
    );
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["workspaceRevision"], revision);
    assert_eq!(stated(&document), [one("@gate", "@current", &[])]);
    assert!(scene.join("logs/gate.log").is_file());
    let human = vibra_run(
        scene.path(),
        tree.path(),
        &["run", "@gate", "--expect-approval", &pin],
        &scene.join("notes"),
    );
    assert_eq!(
        (human.code, human.stdout.as_str(), human.stderr.as_str()),
        (0, TWO_NOTES_SHOWN, "")
    );

    // The copy: its log is `tests/logs/gate.vib`, a module of `@tests`.
    let copy = tree_a("run-pin-pinned");
    let project_before = pinned_digest(copy.path(), "project.vibon");
    edit(
        &copy,
        "project.vibon",
        "names: [\"gate.log\"]",
        "names: [\"gate.vib\"]",
    );
    edit(
        &copy,
        "src/gate/main.vib",
        "RelativePath([\"gate.log\"])",
        "RelativePath([\"gate.vib\"])",
    );
    let approval = copy.read(APPROVAL);
    let logs_recipe = approval
        .split("{leaf = @logs recipe = \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the @logs recipe")
        .to_owned();
    let claim = approval
        .split("claim: \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the claim")
        .to_owned();
    let approval = approval
        .replace(&logs_recipe, LOG_INTO_TESTS_RECIPE)
        .replace(&claim, LOG_INTO_TESTS_CLAIM)
        .replace(
            &project_before,
            &pinned_digest(copy.path(), "project.vibon"),
        );
    copy.write(APPROVAL, &approval);
    fs::create_dir_all(copy.join("tests/logs")).expect("the log directory");
    let pin = identity(&copy, APPROVAL);
    let (_, before) = cli(copy.path(), &["check"]);
    assert_eq!(stated(&before), [one("@gate", "@current", &[])], "{before}");
    let revision = revision_of(copy.path());
    let (code, document) = run_envelope(
        &copy.join("tests"),
        copy.path(),
        &["@gate", "--expect-approval", &pin],
        &scene.join("notes"),
    );
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["workspaceRevision"], revision);
    assert_eq!(stated(&document), [one("@gate", "@current", &[])]);
    assert!(copy.join("tests/logs/gate.vib").is_file());
    let (_, after) = cli(copy.path(), &["check"]);
    assert_eq!(after["approvals"][0]["state"], "@stale", "{after}");
    assert!(
        stated(&after)[0]
            .2
            .contains(&("@file".to_owned(), "tests/logs/gate.vib".to_owned())),
        "{after}"
    );
}

/// A copy of `V2-GRANT-approval-stale-test`, whose approval is stale, and
/// that approval's identity.
fn stale_test_tree() -> (TempDir, String) {
    let tree = copy_case("V2-GRANT-approval-stale-test", "test-admitted");
    let pin = identity(&tree, APPROVAL);
    (tree, pin)
}

/// `command`, a `test` under a pin on the stale approval of
/// [`stale_test_tree`], is refused with the one `@project.staleApproval`
/// and runs nothing.
fn pinned_run_refused(tree: &TempDir, command: &[&str]) {
    let (code, document) = cli(tree.path(), command);
    assert_eq!(code, 1, "{command:?}: {document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(codes(&document), ["@project.staleApproval"]);
    assert_eq!(document["payload"]["tests"], json!([]), "no item runs");
}

/// `ATK-test-selected-run-admitted`: a selected `test` under a pin on a
/// stale approval is refused and runs nothing.
#[test]
fn atk_test_selected_run_admitted() {
    let (tree, pin) = stale_test_tree();
    pinned_run_refused(&tree, &["test", FIRST, "--expect-approval", &pin]);
}

/// `ATK-test-whole-suite-admitted`: a whole-suite `test` under a pin on a
/// stale approval is refused and runs nothing.
#[test]
fn atk_test_whole_suite_admitted() {
    let (tree, pin) = stale_test_tree();
    pinned_run_refused(&tree, &["test", "--expect-approval", &pin]);
}

/// `ATK-test-stale-unpinned-runs`: with no pin the tests run and the
/// approval is stated stale with no diagnostic.
#[test]
fn atk_test_stale_unpinned_runs() {
    let (tree, _) = stale_test_tree();
    let (code, document) = cli(tree.path(), &["test"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["diagnostics"], json!([]));
    assert_eq!(document["payload"]["passed"], 7);
    assert_eq!(
        stated(&document),
        [one("@gate", "@stale", &[("@file", "tests/main.vib")])]
    );
}

/// The primary span of the one diagnostic of `document`, after asserting
/// that it is `code` in `source_id`.
fn only_fault<'d>(document: &'d Value, code: &str, source_id: &str) -> &'d Value {
    assert_eq!(codes(document), [code], "{document}");
    let span = &document["diagnostics"][0]["primarySpan"];
    assert_eq!(span["sourceId"], source_id, "{document}");
    span
}

/// `ATK-approval-decode-fault-position`: an approval with the unknown
/// field `signer` stops the capture; the fault's span renders against the
/// document's own text: `signer` begins line 27 of `approvals/gate.vibon`,
/// after its two spaces of indentation.
#[test]
fn atk_approval_decode_fault_position() {
    let tree = copy_case("V2-GRANT-approval-decode-unknown-field", "fault-position");
    let (code, document) = cli(tree.path(), &["check"]);
    assert_eq!(code, 1, "{document}");
    let span = only_fault(&document, "@data.invalidShape", APPROVAL);
    assert_eq!(span["start"], 2122);
    assert_eq!(span["startPosition"], json!({"line": 27, "column": 3}));
    assert_eq!(document["approvals"], json!([]));
}

/// `ATK-approval-dependency-fault-position`: a dependency's project file
/// with the unknown field `extra` added as its sixth line, after `{`,
/// `format`, `package`, `targets`, and `dependencies`, stops the capture;
/// the fault's span renders against that file's text, at line 6, column 3.
#[test]
fn atk_approval_dependency_fault_position() {
    let tree = tree_a("dependency-fault-position");
    edit(
        &tree,
        "gate-pure/project.vibon",
        "  dependencies = [=]\n",
        "  dependencies = [=]\n  extra = 1u8\n",
    );
    let (code, document) = cli(tree.path(), &["check"]);
    assert_eq!(code, 1, "{document}");
    let span = only_fault(&document, "@data.invalidShape", "gate-pure/project.vibon");
    assert_eq!(span["startPosition"], json!({"line": 6, "column": 3}));
}

/// The source nesting limit `m1Default` publishes.
const NESTING_LIMIT: usize = 1_024;

/// A module value whose initializer is nested one level past the limit:
/// `NESTING_LIMIT + 1` `do` blocks around `1i32`.
fn past_the_nesting_limit() -> String {
    format!(
        "let x: I32 be {}1i32{} endlet\n",
        "do ".repeat(NESTING_LIMIT + 1),
        " enddo".repeat(NESTING_LIMIT + 1)
    )
}

/// A test module that does not parse: a string that reaches the end of the
/// file, swallowing the `endlet` of its `let`.
const UNPARSED_TEST: &str = "let x: Text be \"open endlet\n";

/// Each test run of `runs` on `tree` stops before its check with the
/// diagnostics `codes_of_run`, and no item; each states the approvals as
/// `check` does on the same tree, and those are `expected`.
fn stops_early_stating(
    tree: &TempDir,
    runs: &[&[&str]],
    codes_of_run: &[&str],
    expected: &[Stated],
) {
    let (exit, checked) = cli(tree.path(), &["check"]);
    assert_eq!(exit, 1, "check = {checked}");
    assert_eq!(stated(&checked), expected, "check = {checked}");
    for command in runs {
        let (exit, run) = cli(tree.path(), command);
        assert_eq!(exit, 1, "{command:?}: {run}");
        assert_eq!(run["result"], "@command.diagnostics", "{command:?}");
        assert_eq!(codes(&run), codes_of_run, "{command:?}: {run}");
        assert_eq!(run["payload"]["tests"], json!([]), "{command:?}: no item");
        assert_eq!(run["approvals"], checked["approvals"], "{command:?}");
        assert_eq!(run["workspaceRevision"], checked["workspaceRevision"]);
    }
}
/// `ATK-approval-test-parse-error-states`: a test module that does not
/// parse stops the run before its check (05, "Tests and selection", 2);
/// the run states `@gate`'s approval as `check` does on that tree: `@stale`
/// with the byte cause, the added test module, which is pinned. The string
/// reaches the end of the file, and the `let` it swallows is never closed:
/// two `@syntax.unmatchedDelimiter` (01, "Literals"; 07, the recovery
/// table). A selected run parses only its own module, so it does not stop.
#[test]
fn atk_approval_test_parse_error_states() {
    let tree = tree_a("test-parse-error");
    tree.write("tests/broken.vib", UNPARSED_TEST);
    stops_early_stating(
        &tree,
        &[&["test"]],
        &["@syntax.unmatchedDelimiter", "@syntax.unmatchedDelimiter"],
        &[one("@gate", "@stale", &[("@file", "tests/broken.vib")])],
    );
}

/// `ATK-approval-test-limit-fault-states`: a module of `@gate` nested past
/// the source nesting limit stops the run before any test module is read;
/// the run states `@gate`'s approval as `check` does on that tree:
/// `@unchecked`, since no pinned byte changed (the target's own module is
/// not pinned) and the claim needs the check the limit stops.
#[test]
fn atk_approval_test_limit_fault_states() {
    let tree = tree_a("test-limit-fault");
    tree.write("src/gate/deep.vib", &past_the_nesting_limit());
    stops_early_stating(
        &tree,
        &[&["test"], &["test", FIRST]],
        &["@tool.limitExceeded"],
        &[one("@gate", "@unchecked", &[])],
    );
}

/// `V2-RUNTIME-run-stale-approval-refused`: the release program with a
/// stale test, run under a world with a pin on the stale approval, is
/// refused with the one `@project.staleApproval`, an empty startup, and no
/// event.
#[test]
fn run_stale_approval_refused() {
    let tree = copy_case("V2-GRANT-approval-stale-test", "run-refused");
    let pin = identity(&tree, APPROVAL);
    let world_case = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../conformance/cases/GRANT/V2-GRANT-release-optional-absent/world.vibon",
    );
    let world_text = fs::read(world_case).expect("the world");
    let world = decode_world(None, &world_text).expect("the world decodes");
    let snapshot = snapshot_of(tree.path());

    let pinned = Expectations {
        revision: None,
        approval: Some(pin),
    };
    let refused = run_target(
        &snapshot,
        None,
        Launch::World(&world),
        MemoryBudget::DEFAULT,
        &pinned,
    );
    assert_eq!(refused.result, CommandResult::Diagnostics);
    assert_eq!(
        refused
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code().as_atom())
            .collect::<Vec<_>>(),
        ["@project.staleApproval"]
    );
    assert!(refused.startup.bindings.is_empty());
    assert!(refused.trace.events.is_empty());
    assert_eq!(refused.approvals.len(), 1);
    let reported = run_target(
        &snapshot,
        None,
        Launch::World(&world),
        MemoryBudget::DEFAULT,
        &Expectations::default(),
    );
    assert_eq!(
        reported.result,
        CommandResult::Ok,
        "{:?}",
        reported.diagnostics
    );
}

// Step 24 (b): the fixes of the review of identity, RI-02 to RI-09 and
// RI-14 (`docs/roadmap/v0.0.2/m3/evidence/fix-identity.md`). Every
// expectation is written from `docs/spec/05-tooling.md` and the rulings of
// step 24; none is a saved output.

/// The four trees of RI-02, each tree `A` with one fault of the capture:
/// a module beside a directory of its name, the approval renamed to a name
/// that differs only by case, a second approval document of no target, and
/// the first with a comment added to a source, a test, and a dependency's
/// module.
fn capture_faults(label: &str) -> Vec<(&'static str, TempDir)> {
    let collision = |label: &str| {
        let tree = tree_a(label);
        tree.write(
            "tests/main/extra.vib",
            "fn unused returns n: I32 do return 1i32 endfn\n",
        );
        tree
    };
    let renamed = tree_a(&format!("{label}-renamed"));
    fs::rename(
        renamed.join(APPROVAL),
        renamed.join("approvals/Gate.vibon.moved"),
    )
    .expect("a rename");
    fs::rename(
        renamed.join("approvals/Gate.vibon.moved"),
        renamed.join("approvals/Gate.vibon"),
    )
    .expect("a rename");
    let nothing = tree_a(&format!("{label}-nothing"));
    nothing.write("approvals/nothing.vibon", &nothing.read(APPROVAL));
    let noted = collision(&format!("{label}-noted"));
    for relative in [
        "src/gate/tally.vib",
        "tests/main.vib",
        "gate-pure/src/gatePure/lines.vib",
    ] {
        let text = noted.read(relative);
        noted.write(relative, &format!("{text}// note\n"));
    }
    vec![
        ("collision", collision(&format!("{label}-collision"))),
        ("renamed", renamed),
        ("nothing", nothing),
        ("noted", noted),
    ]
}

/// The value the envelope stated beside a capture fault before RI-02: the
/// revision of the project record and the toolchain record alone.
fn project_and_toolchain_only(tree: &TempDir) -> String {
    let project = fs::read(tree.join("project.vibon")).expect("the project file");
    let records = [
        vibra_workspace::RevisionRecord::new(
            vibra_workspace::RevisionKind::Project,
            "project.vibon",
            project,
        ),
        vibra_workspace::embedded_toolchain_record().expect("the toolchain record"),
    ];
    workspace_revision(&records).expect("a revision")
}

/// `V2-TOOL-fix-identity-failed-capture-no-revision` (RI-02): Q61, "a
/// command whose capture failed asserts nothing and carries `approvals: []`
/// with `workspaceRevision: null`". On each of the four trees, `check`,
/// `test`, `run`, `approve`, `fmt`, and `query` answer a `null` revision and
/// no approval, and each answers a capture diagnostic or, for the
/// syntax-only `fmt`, none.
#[test]
fn atk_fix_identity_failed_capture_no_revision() {
    let lines: [&[&str]; 6] = [
        &["check"],
        &["test"],
        &["run"],
        &["approve", "@gate"],
        &["fmt", "src/gate/main.vib"],
        &["query", "@gate.main.main"],
    ];
    for (fault, tree) in capture_faults("ri02") {
        for line in lines {
            let (_, document) = cli(tree.path(), line);
            assert_eq!(
                document["workspaceRevision"],
                Value::Null,
                "{fault} {line:?}: {document}"
            );
            assert_eq!(
                document["approvals"],
                json!([]),
                "{fault} {line:?}: {document}"
            );
        }
    }
}

/// `V2-TOOL-fix-identity-failed-capture-expected-revision` (RI-02): on a
/// tree whose capture failed an expected revision matches nothing, the
/// project-and-toolchain value included, and `fmt --write` given it is
/// `@tool.stalePlan` with nothing written; the same write with no
/// expectation is how such a tree is repaired, and writes.
#[test]
fn atk_fix_identity_failed_capture_expected_revision() {
    for (fault, tree) in capture_faults("ri02-expect") {
        edit(
            &tree,
            "tests/main.vib",
            "assert.equal(2u8 code)",
            "assert.equal(2u8    code)",
        );
        let before = tree.read("tests/main.vib");
        let partial = project_and_toolchain_only(&tree);
        let (code, refused) = cli(
            tree.path(),
            &[
                "fmt",
                "tests/main.vib",
                "--write",
                "--expect-revision",
                &partial,
            ],
        );
        assert_eq!(code, 1, "{fault}: {refused}");
        assert_eq!(codes(&refused), ["@tool.stalePlan"], "{fault}: {refused}");
        assert_eq!(refused["payload"]["written"], false, "{fault}");
        assert_eq!(tree.read("tests/main.vib"), before, "{fault}");

        let (code, written) = cli(tree.path(), &["fmt", "tests/main.vib", "--write"]);
        assert_eq!(code, 0, "{fault}: {written}");
        assert_eq!(written["payload"]["written"], true, "{fault}: {written}");
        assert_eq!(written["workspaceRevision"], Value::Null, "{fault}");
        assert!(
            tree.read("tests/main.vib")
                .contains("assert.equal(2u8 code)"),
            "{fault}"
        );
    }
}
/// Every entry beneath `directory` but the coordination files, by its `/`
/// path, with its bytes: the tree a refused command must leave equal.
fn tree_bytes(directory: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    for relative in crate::support::files(directory) {
        if relative.ends_with(".vibra-lock") {
            continue;
        }
        let bytes = fs::read(directory.join(&relative)).expect("the bytes");
        found.push((relative, bytes));
    }
    found
}

/// Runs `line` as a preview and with `--write` on `tree`: both leave the
/// tree equal and answer the same exit, result, diagnostics, revision, and
/// approvals; that answer's exit and codes.
fn preview_and_write(tree: &TempDir, line: &[&str]) -> (i32, Vec<String>) {
    let before = tree_bytes(tree.path());
    let (preview_code, preview) = cli(tree.path(), line);
    let mut written = line.to_vec();
    written.push("--write");
    let (write_code, write) = cli(tree.path(), &written);
    assert_eq!(tree_bytes(tree.path()), before, "{line:?}: the tree");
    assert_eq!(preview_code, write_code, "{line:?}: {preview} {write}");
    for member in ["result", "diagnostics", "workspaceRevision", "approvals"] {
        assert_eq!(preview[member], write[member], "{line:?}: {member}");
    }
    (write_code, codes(&write))
}

/// `V2-TOOL-fix-identity-preconditions-together` (RI-08): the pin and the
/// expected revision are preconditions on the snapshot the command read
/// first, decided together before the plan; each that does not hold is
/// stated in the one refusal, in the envelope's order (by source, so the
/// `@tool.stalePlan`, which has no location, before the
/// `@project.staleApproval` at the `format` field of the approval found in
/// the pin's place). The review's three lines, each as a preview and as a
/// write, tree equal: both wrong states both codes; a syntax rejection of
/// the text is the plan's and is not reached; the pin alone wrong states
/// it alone.
#[test]
fn atk_fix_identity_preconditions_together() {
    let tree = tree_a("ri08");
    let wrong = nobody("00");
    let text = "\"return \\\"none\\n\\\"\"";
    let open = "\"return (\"";
    let (code, both) = preview_and_write(
        &tree,
        &[
            "edit",
            "replace",
            "@gate.main.meanText.do",
            text,
            "--expect-approval",
            &wrong,
            "--expect-revision",
            &wrong,
        ],
    );
    assert_eq!(code, 1);
    assert_eq!(both, ["@tool.stalePlan", "@project.staleApproval"]);
    let (code, syntax) = preview_and_write(
        &tree,
        &[
            "edit",
            "replace",
            "@gate.main.meanText.do",
            open,
            "--expect-approval",
            &wrong,
        ],
    );
    assert_eq!(code, 1);
    assert_eq!(syntax, ["@project.staleApproval"]);
    let (code, pin) = preview_and_write(
        &tree,
        &[
            "edit",
            "replace",
            "@gate.main.meanText.do",
            text,
            "--expect-approval",
            &wrong,
        ],
    );
    assert_eq!(code, 1);
    assert_eq!(pin, ["@project.staleApproval"]);
    // The same two preconditions on `fmt` and on `approve`.
    for line in [vec!["fmt", "src/gate/main.vib"], vec!["approve", "@gate"]] {
        let mut both = line.clone();
        both.extend(["--expect-approval", &wrong, "--expect-revision", &wrong]);
        let (code, codes) = preview_and_write(&tree, &both);
        assert_eq!(code, 1, "{both:?}");
        assert_eq!(
            codes,
            ["@tool.stalePlan", "@project.staleApproval"],
            "{both:?}"
        );
    }
}

/// `V2-TOOL-fix-identity-pin-beside-capture-fault` (RI-06): a capture that
/// failed has no snapshot, so a pin does not hold on it ("be current for the
/// snapshot") and an expected revision matches nothing. `check`, `test`,
/// `run`, and `approve`, which report the capture's faults, state the fault
/// and the stale approval in the one refusal, in the envelope's order (the
/// stale approval, which has no location since no approval was read,
/// first); the syntax-only `fmt` reports no fault of its own and states the
/// stale approval alone. Each mutating line answers as a preview what its
/// write answers, tree equal. Under a pin that names the approval in the
/// tree, the same.
#[test]
fn atk_fix_identity_pin_beside_capture_fault() {
    for (fault, tree) in capture_faults("ri06") {
        let pin = match fault {
            "renamed" => identity(&tree, "approvals/Gate.vibon"),
            _ => identity(&tree, APPROVAL),
        };
        let expected_fault = match fault {
            "collision" | "noted" => "@module.fileDirectoryCollision",
            _ => "@data.invalidValue",
        };
        for pinned in [nobody("00"), pin] {
            for line in [&["check"][..], &["test"], &["run"]] {
                let mut arguments = line.to_vec();
                arguments.extend(["--expect-approval", pinned.as_str()]);
                let (code, document) = cli(tree.path(), &arguments);
                assert_eq!(code, 1, "{fault} {arguments:?}: {document}");
                let found = codes(&document);
                assert_eq!(
                    found.first().map(String::as_str),
                    Some("@project.staleApproval"),
                    "{fault} {arguments:?}: {document}"
                );
                assert!(
                    found[1..].iter().all(|code| code == expected_fault)
                        && found.len() > 1,
                    "{fault} {arguments:?}: {document}"
                );
            }
            let (code, approved) = preview_and_write(
                &tree,
                &["approve", "@gate", "--expect-approval", &pinned],
            );
            assert_eq!(code, 1, "{fault}");
            assert_eq!(
                approved.first().map(String::as_str),
                Some("@project.staleApproval")
            );
            assert!(
                approved[1..].iter().all(|code| code == expected_fault)
                    && approved.len() > 1,
                "{fault}: {approved:?}"
            );
            let (code, formatted) = preview_and_write(
                &tree,
                &["fmt", "src/gate/main.vib", "--expect-approval", &pinned],
            );
            assert_eq!(code, 1, "{fault}");
            assert_eq!(formatted, ["@project.staleApproval"], "{fault}");
        }
    }
}

/// `V2-TOOL-fix-identity-fmt-incomplete` (RI-05): a plan made where the
/// state before had no snapshot is marked `complete: false`, and the `fmt`
/// payload carries the same mark, `false` exactly when a plan's would be. On
/// the review's two trees, a capture fault beside `approvals/gate.vibon`,
/// `fmt tests/main.vib --write` of the pinned module is written with
/// `voids: []` and `complete: false`; on the same tree with no fault, its
/// approval renewed over the spaced bytes so that it is current before the
/// write, the same write names the approval in `voids`, cause `@file`, and
/// is `complete: true`.
#[test]
fn atk_fix_identity_fmt_incomplete() {
    let spaced = |tree: &TempDir| {
        edit(
            tree,
            "tests/main.vib",
            "assert.equal(2u8 code)",
            "assert.equal(2u8    code)",
        );
    };
    let base = tree_a("ri05-base");
    let faults = capture_faults("ri05");
    for (fault, tree) in faults
        .iter()
        .filter(|(fault, _)| matches!(*fault, "collision" | "nothing"))
    {
        spaced(tree);
        let (code, document) = cli(tree.path(), &["fmt", "tests/main.vib", "--write"]);
        assert_eq!(code, 0, "{fault}: {document}");
        assert_eq!(
            document["payload"],
            json!({
                "path": "tests/main.vib",
                "changed": true,
                "written": true,
                "durable": true,
                "text": null,
                "voids": [],
                "complete": false,
            }),
            "{fault}"
        );
    }
    // The spaced bytes void the approval by hand; it is renewed over them,
    // so it is current for the snapshot the write reads.
    spaced(&base);
    let (code, renewed) = cli(base.path(), &["approve", "@gate", "--write"]);
    assert_eq!(code, 0, "{renewed}");
    let approved = identity(&base, APPROVAL);
    let (code, document) = cli(base.path(), &["fmt", "tests/main.vib", "--write"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(
        document["payload"],
        json!({
            "path": "tests/main.vib",
            "changed": true,
            "written": true,
            "durable": true,
            "text": null,
            "voids": [{
                "target": "@gate",
                "identity": approved,
                "causes": [{"kind": "@file", "subject": "tests/main.vib"}],
            }],
            "complete": true,
        })
    );
}

/// Runs `line` with `--expect-approval pin` on `tree`, a pin that does not
/// hold because the pinned file `gone` no longer exists: the refusal is the
/// one `@project.staleApproval`, never a trap, related at offset 0 of
/// `gone`, line 1, column 1 of an empty text, and the approval is stated
/// `@stale` with the `@file` cause of `gone`.
fn stale_pin_renders(tree: &TempDir, pin: &str, gone: &str) {
    let lines: [&[&str]; 5] = [
        &["check"],
        &["test"],
        &["run"],
        &["fmt", "src/gate/main.vib"],
        &["approve", "@gate"],
    ];
    for line in lines {
        let mut arguments = line.to_vec();
        arguments.extend(["--expect-approval", pin]);
        let (code, document) = cli(tree.path(), &arguments);
        assert_eq!(code, 1, "{arguments:?}: {document}");
        assert_eq!(
            codes(&document),
            ["@project.staleApproval"],
            "{arguments:?}"
        );
        let related = document["diagnostics"][0]["related"]
            .as_array()
            .expect("the related spans");
        assert!(
            related.iter().any(|related| {
                related["span"]["sourceId"] == gone
                    && related["span"]["start"] == 0
                    && related["span"]["startPosition"]
                        == json!({"line": 1, "column": 1})
            }),
            "{arguments:?}: {document}"
        );
        let approvals = document["approvals"].as_array().expect("the approvals");
        assert!(
            approvals.iter().any(|approval| {
                approval["identity"] == pin
                    && approval["state"] == "@stale"
                    && approval["causes"].as_array().is_some_and(|causes| {
                        causes.contains(&json!({"kind": "@file", "subject": gone}))
                    })
            }),
            "{arguments:?}: {document}"
        );
    }
}

/// `V2-TOOL-fix-identity-pinned-file-gone` (RI-03): totality, no refusal
/// answers `@command.trap`. The review's probe A: `tests/helper.vib`
/// approved and then deleted, and `tests/main.vib` renamed
/// `tests/Main.vib` under the approval of the base tree; each of `check`,
/// `test`, `run`, `fmt`, and `approve` under the pin answers the stale
/// approval, its related location in the file that does not exist at line
/// 1, column 1.
#[test]
fn atk_fix_identity_pinned_file_gone() {
    let tree = tree_a("ri03-gone");
    tree.write(
        "tests/helper.vib",
        "fn unused returns n: I32 do return 1i32 endfn\n",
    );
    let (code, written) = cli(tree.path(), &["approve", "@gate", "--write"]);
    assert_eq!(code, 0, "{written}");
    let pin = identity(&tree, APPROVAL);
    fs::remove_file(tree.join("tests/helper.vib")).expect("a removal");
    stale_pin_renders(&tree, &pin, "tests/helper.vib");

    let renamed = tree_a("ri03-renamed");
    let pin = identity(&renamed, APPROVAL);
    fs::rename(
        renamed.join("tests/main.vib"),
        renamed.join("tests/main.vib.moved"),
    )
    .expect("a rename");
    fs::rename(
        renamed.join("tests/main.vib.moved"),
        renamed.join("tests/Main.vib"),
    )
    .expect("a rename");
    stale_pin_renders(&renamed, &pin, "tests/main.vib");
}

/// The `(line, column)` of the human line of `code` at `source`, from
/// standard error.
fn human_position(stderr: &str, source: &str, code: &str) -> (u64, u64) {
    let line = stderr
        .lines()
        .find(|line| line.starts_with(&format!("{source}:")) && line.contains(code))
        .unwrap_or_else(|| panic!("no line of {code} at {source}: {stderr}"));
    let mut parts = line[source.len() + 1..].splitn(3, ':');
    let mut number = || {
        parts
            .next()
            .and_then(|part| part.parse().ok())
            .unwrap_or_else(|| panic!("no position: {line}"))
    };
    (number(), number())
}

/// `V2-TOOL-fix-identity-refusal-one-position` (RI-03): the review's probe
/// B, the pin of the base tree after a pinned file changed (`// note`
/// appended to `tests/main.vib`) and after a binding changed. `fmt` without
/// `--write` and `check` answer the refusal in JSON, never a trap, and its
/// primary location is the one position of the human line, the same for
/// both commands.
#[test]
fn atk_fix_identity_refusal_one_position() {
    let noted = tree_a("ri03-noted");
    let pin = identity(&noted, APPROVAL);
    let text = noted.read("tests/main.vib");
    noted.write("tests/main.vib", &format!("{text}// note\n"));
    let binding = copy_case("V2-GRANT-approval-one-fault", "ri03-binding");
    let binding_pin = identity(&binding, APPROVAL);
    for (tree, pin, code, source) in [
        (&noted, pin, "@project.staleApproval", APPROVAL),
        (
            &binding,
            binding_pin,
            "@grant.invalidBinding",
            "project.vibon",
        ),
    ] {
        let mut positions = Vec::new();
        for line in [&["fmt", "src/gate/main.vib"][..], &["check"]] {
            let mut arguments = line.to_vec();
            arguments.extend(["--expect-approval", pin.as_str()]);
            let (exit, document) = cli(tree.path(), &arguments);
            assert_eq!(exit, 1, "{arguments:?}: {document}");
            assert_eq!(codes(&document), [code], "{arguments:?}");
            let span = &document["diagnostics"][0]["primarySpan"];
            assert_eq!(span["sourceId"], source, "{arguments:?}");
            let json_position = (
                span["startPosition"]["line"].as_u64().expect("a line"),
                span["startPosition"]["column"].as_u64().expect("a column"),
            );
            let human = run_in(tree.path(), &arguments);
            assert_eq!(human.code, 1, "{arguments:?}: {}", human.stderr);
            assert_eq!(
                human_position(&human.stderr, source, code),
                json_position,
                "{arguments:?}"
            );
            positions.push(json_position);
        }
        assert_eq!(positions[0], positions[1], "{code}: fmt and check");
    }
}

/// `V2-TOOL-fix-identity-approval-file-hash` (RI-09): an approval's
/// identity is `sha256:` and the SHA-256 of its file's bytes, as built (Q7:
/// "a person computes it with any hashing tool"), and a document whose
/// bytes are not canonical is an approval under its file's hash, no fault.
/// The review's probe, one LF appended to the approval of the base tree:
/// `check` states it `@current` under the file's hash, and the pin by that
/// hash is admitted; the identity of the canonical bytes names no approval
/// found.
#[test]
fn atk_fix_identity_approval_file_hash() {
    let tree = tree_a("ri09");
    let canonical = identity(&tree, APPROVAL);
    let mut bytes = fs::read(tree.join(APPROVAL)).expect("the approval");
    bytes.push(b'\n');
    fs::write(tree.join(APPROVAL), &bytes).expect("written");
    let hashed = vibra_workspace::edit::plan::digest(&bytes);
    assert_ne!(hashed, canonical);
    let (code, document) = cli(tree.path(), &["check"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(codes(&document), Vec::<String>::new());
    assert_eq!(
        document["approvals"],
        json!([{"target": "@gate", "identity": hashed, "state": "@current", "causes": []}])
    );
    let (code, document) = cli(tree.path(), &["check", "--expect-approval", &hashed]);
    assert_eq!(code, 0, "{document}");
    let (code, document) =
        cli(tree.path(), &["check", "--expect-approval", &canonical]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(codes(&document), ["@project.staleApproval"]);
}

/// `V2-TOOL-fix-identity-digest-operand` (RI-14): an operand of
/// `--expect-approval` or `--expect-revision` that is not `sha256:` and 64
/// lower-case hexadecimal digits can equal no identity: it is
/// `@command.invalidInput`, exit 2, with no diagnostic, decided from the
/// argument alone before anything is read. The review's three lines, a
/// digest in upper case, and one without the prefix; the tree is equal.
#[test]
fn atk_fix_identity_digest_operand() {
    let tree = tree_a("ri14");
    let before = tree_bytes(tree.path());
    let hex = "586a4b19684d51479962490d4a971d99d14a64ac831ffc2742fd69ef2c963a87";
    let upper = format!("sha256:{}", hex.to_uppercase());
    let lines: [Vec<&str>; 6] = [
        vec!["check", "--expect-approval", "586a4b19"],
        vec!["check", "--expect-approval", ""],
        vec![
            "fmt",
            "src/gate/main.vib",
            "--write",
            "--expect-revision",
            "7a2f",
        ],
        vec!["check", "--expect-approval", &upper],
        vec!["check", "--expect-approval", hex],
        vec!["approve", "@gate", "--write", "--expect-revision", hex],
    ];
    for line in lines {
        let (code, document) = cli(tree.path(), &line);
        assert_eq!(code, 2, "{line:?}: {document}");
        assert_eq!(document["result"], "@command.invalidInput", "{line:?}");
        assert_eq!(document["diagnostics"], json!([]), "{line:?}");
        assert_eq!(document["workspaceRevision"], Value::Null, "{line:?}");
    }
    assert_eq!(tree_bytes(tree.path()), before);
}

/// `V2-TOOL-fix-identity-lint-preconditions-together` (RI-08): `lint`, a
/// mutating command through the one gate, given a wrong pin and a wrong
/// expected revision states both in the one refusal, in the envelope's
/// order, as a preview and with `--write`, tree equal.
#[test]
fn atk_fix_identity_lint_preconditions_together() {
    let tree = tree_a("ri08-lint");
    let wrong = nobody("00");
    let (code, codes) = preview_and_write(
        &tree,
        &[
            "lint",
            "--expect-approval",
            &wrong,
            "--expect-revision",
            &wrong,
        ],
    );
    assert_eq!(code, 1);
    assert_eq!(codes, ["@tool.stalePlan", "@project.staleApproval"]);
}

/// `V2-TOOL-fix-identity-lint-failed-capture` (RI-02, RI-06): on each of the
/// four trees whose capture fails, `lint` states no revision and no
/// approval; under a pin it states the stale approval and then the capture's
/// faults, which it reports as `check` does, as a preview and with
/// `--write`, tree equal.
#[test]
fn atk_fix_identity_lint_failed_capture() {
    for (fault, tree) in capture_faults("lint") {
        let (_, document) = cli(tree.path(), &["lint"]);
        assert_eq!(
            document["workspaceRevision"],
            Value::Null,
            "{fault}: {document}"
        );
        assert_eq!(document["approvals"], json!([]), "{fault}: {document}");
        let (code, found) =
            preview_and_write(&tree, &["lint", "--expect-approval", &nobody("00")]);
        assert_eq!(code, 1, "{fault}");
        assert_eq!(
            found.first().map(String::as_str),
            Some("@project.staleApproval"),
            "{fault}: {found:?}"
        );
        assert!(found.len() > 1, "{fault}: the capture's faults: {found:?}");
    }
}

/// `V2-TOOL-fix-identity-lint-digest-operand` (RI-14): an operand of
/// `lint`'s `--expect-approval` or `--expect-revision` that is no digest is
/// invalid input, exit 2, no diagnostic, no revision, tree equal.
#[test]
fn atk_fix_identity_lint_digest_operand() {
    let tree = tree_a("ri14-lint");
    let before = tree_bytes(tree.path());
    for line in [
        &["lint", "--expect-approval", "586a4b19"][..],
        &["lint", "--write", "--expect-revision", "7a2f"],
    ] {
        let (code, document) = cli(tree.path(), line);
        assert_eq!(code, 2, "{line:?}: {document}");
        assert_eq!(document["result"], "@command.invalidInput", "{line:?}");
        assert_eq!(document["diagnostics"], json!([]), "{line:?}");
        assert_eq!(document["workspaceRevision"], Value::Null, "{line:?}");
    }
    assert_eq!(tree_bytes(tree.path()), before);
}
