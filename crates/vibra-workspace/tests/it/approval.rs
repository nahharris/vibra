//! Step 14: approvals over the engine. The trees are the cases of
//! `conformance/cases/GRANT/V2-GRANT-approval-*`, copied so that a row can
//! change them; every expectation is written from
//! `docs/spec/05-tooling.md`, "Snapshot, claim and witness identity", and
//! the questions it cites.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use vibra_diagnostics::{Diagnostic, DiagnosticCode};
use vibra_workspace::approval::pin::{self, Pinned};
use vibra_workspace::approval::{
    self, Approval, ApprovalState, ApprovalStatus, CauseKind, SelectionRelation,
};
use vibra_workspace::{
    Expectations, MemoryBudget, SourceSnapshot, TestSelector, check_snapshot,
    run_tests, workspace_revision,
};

use crate::support::{TempDir, capture};

/// The approval of `@gate` in tree `A`.
const APPROVAL: &str = "approvals/gate.vibon";

/// The one test the approval of `A` selects.
const FIRST: &str = "@tests.main.\"the summary counts each note and the total\"";

/// Another test of the same module.
const SECOND: &str =
    "@tests.main.\"the log holds each note, the summary, and the metric's line\"";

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
    let directory = TempDir::new(label);
    copy_tree(&case_tree(id), directory.path());
    directory
}

/// Tree `A` with its approval: the release program, current.
fn tree_a(label: &str) -> TempDir {
    copy_case("V2-GRANT-approval-current", label)
}

/// Replaces the first `old` of the file `relative` of `tree` with `new`.
fn edit(tree: &TempDir, relative: &str, old: &str, new: &str) {
    let text = tree.read(relative);
    assert!(text.contains(old), "no {old:?} in {relative}");
    tree.write(relative, &text.replacen(old, new, 1));
}

/// `sha256:` and the SHA-256 of `bytes`.
fn sha(bytes: &[u8]) -> String {
    let mut text = String::from("sha256:");
    for byte in Sha256::digest(bytes) {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

/// The snapshot of `tree`, which must capture.
fn snapshot(tree: &Path) -> SourceSnapshot {
    capture(tree).unwrap_or_else(|faults| panic!("{tree:?} captures: {faults:?}"))
}

/// The states a full check of `tree` gives.
fn states(tree: &Path) -> Vec<ApprovalState> {
    let snapshot = snapshot(tree);
    check_snapshot(&snapshot, None, &Expectations::default())
        .approvals()
        .to_vec()
}

/// The kinds and subjects of the causes of `state`.
fn causes(state: &ApprovalState) -> Vec<(CauseKind, &str)> {
    state
        .causes
        .iter()
        .map(|cause| (cause.kind, cause.subject.as_str()))
        .collect()
}

/// A pin on `identity`.
fn pinned_to(identity: &str) -> Expectations {
    Expectations {
        revision: None,
        approval: Some(identity.to_owned()),
    }
}

/// The text the primary span of `diagnostic` covers in the file `relative`
/// of `tree`.
fn primary_text(tree: &TempDir, diagnostic: &Diagnostic, relative: &str) -> String {
    assert_eq!(diagnostic.source_id(), Some(relative), "{diagnostic:?}");
    let span = diagnostic.primary_span();
    tree.read(relative)
        .get(span.start()..span.end())
        .expect("a span inside the file")
        .to_owned()
}

/// The source identities the related locations of `diagnostic` name.
fn related_sources(diagnostic: &Diagnostic) -> Vec<String> {
    diagnostic
        .related()
        .iter()
        .filter_map(|related| related.source_id.clone())
        .collect()
}

/// The `@approval.v2` example of 05, laid out over several lines.
const EXAMPLE: &str = r#"{
  format = @approval.v2
  target = @hello
  entry = "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
  claim = "sha256:cb751abac030a18afb8628a850b862ce120c4b3b75ff79fa05334a9e5430505d"
  bindings = [
    {
      leaf = @out
      recipe = "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"
    }
  ]
  files = [
    {
      sourceId = "project.vibon"
      digest = "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"
    }
    {
      sourceId = "tests/main.vib"
      digest = "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"
    }
  ]
  selection = [@tests.main."prints"]
  toolchain = "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"
}
"#;

/// The canonical bytes of [`EXAMPLE`]: one line, its fields in schema order,
/// one space between elements.
const EXAMPLE_CANONICAL: &str = concat!(
    r#"{format = @approval.v2 target = @hello "#,
    r#"entry = "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad" "#,
    r#"claim = "sha256:cb751abac030a18afb8628a850b862ce120c4b3b75ff79fa05334a9e5430505d" "#,
    r#"bindings = [{leaf = @out recipe = "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"}] "#,
    r#"files = [{sourceId = "project.vibon" digest = "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"} "#,
    r#"{sourceId = "tests/main.vib" digest = "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"}] "#,
    r#"selection = [@tests.main."prints"] "#,
    r#"toolchain = "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"}"#,
);

/// `V2-GRANT-approval-decode-example`: the example of 05 decodes, its
/// identity is the SHA-256 of its bytes, and `selection` holds atoms.
#[test]
fn decode_example() {
    let approval = Approval::decode("approvals/hello.vibon", EXAMPLE.as_bytes())
        .expect("the example decodes");
    assert_eq!(approval.identity(), sha(EXAMPLE.as_bytes()));
    assert_eq!(approval.target(), "@hello");
    assert_eq!(
        approval.selection().collect::<Vec<_>>(),
        ["@tests.main.\"prints\""]
    );
    assert_eq!(approval.files().len(), 2);
    assert_eq!(approval.canonical_bytes(), EXAMPLE_CANONICAL);
    // The selector is an atom: the same text as a string is a shape fault.
    let as_string = EXAMPLE.replace(
        "selection = [@tests.main.\"prints\"]",
        "selection = [\"@tests.main.prints\"]",
    );
    let faults = Approval::decode("approvals/hello.vibon", as_string.as_bytes())
        .expect_err("a string is not an atom");
    assert_eq!(
        faults.first().map(Diagnostic::code),
        Some(DiagnosticCode::DataInvalidShape)
    );
}

/// `V2-GRANT-approval-round-trip`: the example laid out over several lines
/// and on one line have the same canonical bytes, and decoding those bytes
/// gives them back.
#[test]
fn round_trip() {
    let laid_out = Approval::decode("approvals/hello.vibon", EXAMPLE.as_bytes())
        .expect("the example decodes");
    let one_line =
        Approval::decode("approvals/hello.vibon", EXAMPLE_CANONICAL.as_bytes())
            .expect("its canonical bytes decode");
    assert_eq!(laid_out.canonical_bytes(), one_line.canonical_bytes());
    assert_eq!(one_line.canonical_bytes(), EXAMPLE_CANONICAL);
    // The identity is of the file's bytes, here the canonical bytes.
    assert_eq!(one_line.identity(), sha(EXAMPLE_CANONICAL.as_bytes()));
}

/// `ATK-approval-no-signature-is-data`: a `signature` field is refused, and
/// the approval code holds no authority: it neither reaches the host nor
/// names a filesystem function.
#[test]
fn atk_approval_no_signature_is_data() {
    let signed = EXAMPLE.replace(
        "  toolchain =",
        "  signature = \"sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f\"\n  toolchain =",
    );
    let faults = Approval::decode("approvals/hello.vibon", signed.as_bytes())
        .expect_err("an unknown field is refused");
    assert_eq!(
        faults.iter().map(Diagnostic::code).collect::<Vec<_>>(),
        [DiagnosticCode::DataInvalidShape]
    );
    let start = signed.find("signature").expect("the field");
    assert_eq!(
        faults
            .first()
            .map(|fault| (fault.primary_span().start(), fault.primary_span().end())),
        Some((start, start + "signature".len()))
    );
    for source in [
        include_str!("../../src/approval.rs"),
        include_str!("../../src/approval/pin.rs"),
    ] {
        for forbidden in [
            "vibra_host",
            "broker",
            "Broker",
            "std::fs",
            "Grant {",
            "-> Grant",
        ] {
            assert!(
                !source.contains(forbidden),
                "approval code names {forbidden:?}"
            );
        }
    }
}

/// `V2-GRANT-approval-pinned-set-by-kind`: the project files, the modules
/// of `@tests` and of the path dependency, and nothing else, each with the
/// digest of its bytes.
#[test]
fn pinned_set_by_kind() {
    let tree = case_tree("V2-GRANT-approval-pinned-set-by-kind");
    let pinned = approval::pinned(&snapshot(&tree));
    let expected = [
        "gate-pure/project.vibon",
        "gate-pure/src/gatePure/errors.vib",
        "gate-pure/src/gatePure/lines.vib",
        "gate-pure/src/gatePure/metric.vib",
        "gate-pure/src/gatePure/paths.vib",
        "project.vibon",
        "tests/helpers.vib",
        "tests/main.vib",
    ];
    assert_eq!(
        pinned
            .iter()
            .map(|file| file.source_id.as_str())
            .collect::<Vec<_>>(),
        expected
    );
    for file in &pinned {
        let bytes = fs::read(tree.join(&file.source_id)).expect("the file");
        assert_eq!(file.digest, sha(&bytes), "{}", file.source_id);
    }
}

/// `ATK-approval-pinned-set-first-renewal-two-targets`: an approval record
/// never enters the pinned set, so a first approval, a renewal, and a second
/// target's approval pin the same files.
#[test]
fn atk_approval_pinned_set_first_renewal_two_targets() {
    let first = copy_case("V2-GRANT-approval-absent-runs", "pinned-first");
    let renewal = tree_a("pinned-renewal");
    let two = copy_case("V2-GRANT-approval-two-targets-shared-tests", "pinned-two");
    edit(&two, "tests/main.vib", "// what one run", "// What one run");
    let of = |tree: &TempDir| approval::pinned(&snapshot(tree.path()));
    let (first, renewal, two) = (of(&first), of(&renewal), of(&two));
    assert_eq!(first, renewal);
    let ids = |files: &[approval::PinnedFile]| {
        files
            .iter()
            .map(|file| file.source_id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&two), ids(&first));
    // Only the project file, which declares the second target, differs.
    for (left, right) in first.iter().zip(&two) {
        assert_eq!(
            left.digest == right.digest,
            left.source_id != "project.vibon",
            "{}",
            left.source_id
        );
    }
}

/// `ATK-approval-lock-pinned-when-read`, the part this release can drive:
/// on `A`, whose dependencies are all `@path`, a `project-lock.vibon`
/// dropped into the tree is neither read nor pinned, and changes nothing.
#[test]
fn atk_approval_lock_pinned_when_read() {
    let tree = tree_a("lock-dropped");
    let before = snapshot(tree.path());
    tree.write(
        "project-lock.vibon",
        "{format = @projectLock.v2 packages = []}\n",
    );
    let after = snapshot(tree.path());
    assert_eq!(approval::pinned(&before), approval::pinned(&after));
    assert_eq!(
        workspace_revision(&before.revision_records()).expect("a revision"),
        workspace_revision(&after.revision_records()).expect("a revision")
    );
    let stated = states(tree.path());
    assert_eq!(stated.len(), 1);
    assert_eq!(
        stated.first().map(|state| state.state),
        Some(ApprovalStatus::Current)
    );
}

/// The revision row: an approval is an admitted input, so changing it
/// changes the workspace revision.
#[test]
fn revision_changes_with_the_approval() {
    let tree = tree_a("revision");
    let before = workspace_revision(&snapshot(tree.path()).revision_records())
        .expect("a revision");
    edit(&tree, APPROVAL, FIRST, &format!("{SECOND} {FIRST}"));
    let after = workspace_revision(&snapshot(tree.path()).revision_records())
        .expect("a revision");
    assert_ne!(before, after);
}

/// A file symbolic link at `link` to `target`: how the host makes one.
#[cfg(unix)]
fn symlink_file(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

/// A file symbolic link at `link` to `target`: how the host makes one.
#[cfg(windows)]
fn symlink_file(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_file(target, link)
}
/// The link row: an approval document that is a symbolic link is
/// `@project.ioError` at the document.
#[test]
fn approval_link_is_an_io_error() {
    let tree = tree_a("approval-link");
    let real = tree.join("elsewhere.vibon");
    fs::rename(tree.join(APPROVAL), &real).expect("move the approval");
    if let Err(error) = symlink_file(&real, &tree.join(APPROVAL)) {
        eprintln!(
            "no file symbolic link (Developer Mode or elevation is needed): {error}"
        );
        return;
    }
    let faults = capture(tree.path()).expect_err("a link is refused");
    assert_eq!(
        faults
            .iter()
            .map(|fault| (fault.code(), fault.source_id()))
            .collect::<Vec<_>>(),
        [(DiagnosticCode::ProjectIoError, Some(APPROVAL))]
    );
}

/// `V2-GRANT-approval-case-collision`: `tests/Main.vib` beside
/// `tests/main.vib` fails discovery, so nothing is stated. A host that folds
/// case holds one file, and the collision rule is the snapshot's own test.
#[test]
fn case_collision_states_nothing() {
    let tree = tree_a("approval-case");
    tree.write("tests/Main.vib", "// another module\n");
    let sensitive = tree.read("tests/main.vib") != "// another module\n";
    if sensitive {
        let faults = capture(tree.path()).expect_err("a case collision");
        assert!(
            faults
                .iter()
                .any(|fault| fault.code() == DiagnosticCode::ModuleCaseCollision),
            "{faults:?}"
        );
    } else {
        eprintln!("the host folds case: tests/Main.vib replaced tests/main.vib");
    }
}

/// `ATK-approval-expected-current` and `ATK-approval-expected-missing` over
/// the engine: with no pin nothing is decided; a pin on the current
/// approval is admitted; with no approval the pin is one
/// `@project.staleApproval` with no location.
#[test]
fn pin_admits_current_and_refuses_missing() {
    let tree = tree_a("pin-current");
    let snapshot = snapshot(tree.path());
    let identity = sha(tree.read(APPROVAL).as_bytes());
    let found = approval::state(
        &snapshot,
        Some(check_snapshot(&snapshot, None, &Expectations::default()).claims()),
    );
    assert_eq!(
        pin::admit(&Expectations::default(), Some(&snapshot), &found, None),
        Ok(None)
    );
    let admitted = pin::admit(&pinned_to(&identity), Some(&snapshot), &found, None)
        .expect("admitted")
        .expect("a pin");
    assert_eq!(
        (admitted.target(), admitted.identity()),
        ("@gate", identity.as_str())
    );
    let checked = check_snapshot(&snapshot, Some("@gate"), &pinned_to(&identity));
    assert!(
        checked.diagnostics().is_empty(),
        "{:?}",
        checked.diagnostics()
    );

    let bare = copy_case("V2-GRANT-approval-absent-runs", "pin-missing");
    let checked =
        check_snapshot(&self::snapshot(bare.path()), None, &pinned_to(&identity));
    assert!(checked.approvals().is_empty());
    let [refusal] = checked.diagnostics() else {
        panic!("one diagnostic: {:?}", checked.diagnostics());
    };
    assert_eq!(refusal.code(), DiagnosticCode::ProjectStaleApproval);
    assert_eq!(refusal.source_id(), None);
}

/// `ATK-approval-expected-replaced`: a freshly written, current approval of
/// another selection is stated but is not the pin.
#[test]
fn pin_refuses_a_replaced_approval() {
    let tree = tree_a("pin-replaced");
    let old = sha(tree.read(APPROVAL).as_bytes());
    edit(&tree, APPROVAL, FIRST, SECOND);
    let fresh = sha(tree.read(APPROVAL).as_bytes());
    let checked = check_snapshot(&snapshot(tree.path()), None, &pinned_to(&old));
    let [refusal] = checked.diagnostics() else {
        panic!("one diagnostic: {:?}", checked.diagnostics());
    };
    assert_eq!(refusal.code(), DiagnosticCode::ProjectStaleApproval);
    assert_eq!(primary_text(&tree, refusal, APPROVAL), "@approval.v2");
    assert_eq!(
        checked
            .approvals()
            .iter()
            .map(|state| (state.identity.as_str(), state.state))
            .collect::<Vec<_>>(),
        [(fresh.as_str(), ApprovalStatus::Current)]
    );
}

/// `ATK-approval-expected-void`: a pin on a stale approval is one
/// `@project.staleApproval`, related to the changed file.
#[test]
fn pin_refuses_a_stale_approval() {
    let tree = tree_a("pin-stale");
    let identity = sha(tree.read(APPROVAL).as_bytes());
    edit(
        &tree,
        "tests/main.vib",
        "// What one run",
        "// what one run",
    );
    let checked = check_snapshot(&snapshot(tree.path()), None, &pinned_to(&identity));
    let [refusal] = checked.diagnostics() else {
        panic!("one diagnostic: {:?}", checked.diagnostics());
    };
    assert_eq!(refusal.code(), DiagnosticCode::ProjectStaleApproval);
    assert_eq!(related_sources(refusal), ["tests/main.vib"]);
    assert_eq!(checked.approvals().len(), 1);
}

/// `ATK-approval-expected-binding` and the pinned half of
/// `V2-GRANT-approval-unapproved-binding` and `V2-GRANT-approval-one-fault`:
/// a changed binding under a pin is one `@grant.invalidBinding` at the
/// recipe in the project file, related to the other causes.
#[test]
fn pin_refuses_a_changed_binding_once() {
    let tree = tree_a("pin-binding");
    let identity = sha(tree.read(APPROVAL).as_bytes());
    edit(
        &tree,
        "project.vibon",
        "value = \".txt\"",
        "value = \".md\"",
    );
    let checked = check_snapshot(&snapshot(tree.path()), None, &pinned_to(&identity));
    let [refusal] = checked.diagnostics() else {
        panic!("one diagnostic: {:?}", checked.diagnostics());
    };
    assert_eq!(refusal.code(), DiagnosticCode::GrantInvalidBinding);
    let recipe = primary_text(&tree, refusal, "project.vibon");
    assert!(
        recipe.contains("\".md\""),
        "the recipe of the reader: {recipe}"
    );
    // The other causes: the project file at its start, and the claim, which
    // holds the target's approved bindings and policies (05, the claim row of
    // the identity table), at the approval's `claim`.
    assert_eq!(related_sources(refusal), ["project.vibon", APPROVAL]);

    let one_fault = copy_case("V2-GRANT-approval-one-fault", "pin-one-fault");
    let identity = sha(one_fault.read(APPROVAL).as_bytes());
    let checked =
        check_snapshot(&snapshot(one_fault.path()), None, &pinned_to(&identity));
    assert_eq!(
        checked
            .diagnostics()
            .iter()
            .map(Diagnostic::code)
            .collect::<Vec<_>>(),
        [DiagnosticCode::GrantInvalidBinding]
    );
}

/// `ATK-pin-run-target-mismatch` over the engine: `@gate`'s approval does
/// not admit a command whose target is `@other`, and admits one of `@gate`.
#[test]
fn pin_is_the_approval_of_the_target() {
    let tree = copy_case("V2-GRANT-approval-two-targets-shared-tests", "pin-target");
    edit(
        &tree,
        "tests/main.vib",
        "// what one run",
        "// What one run",
    );
    let snapshot = snapshot(tree.path());
    let gate = sha(tree.read(APPROVAL).as_bytes());
    let found = states(tree.path());
    assert!(
        found
            .iter()
            .all(|state| state.state == ApprovalStatus::Current),
        "{found:?}"
    );
    let refusal =
        pin::admit(&pinned_to(&gate), Some(&snapshot), &found, Some("@other"))
            .expect_err("not @other's approval");
    assert_eq!(refusal.code(), DiagnosticCode::ProjectStaleApproval);
    assert!(
        pin::admit(&pinned_to(&gate), Some(&snapshot), &found, Some("@gate")).is_ok()
    );
}

/// `ATK-pin-empty-voids-not-admission` over the engine: a pin no approval
/// has, decided with an empty list of states, is refused.
#[test]
fn atk_pin_empty_voids_not_admission() {
    let tree = tree_a("pin-empty");
    let snapshot = snapshot(tree.path());
    let nobody = sha(b"no approval has this identity");
    for found in [Vec::new(), states(tree.path())] {
        let refusal = pin::admit(&pinned_to(&nobody), Some(&snapshot), &found, None)
            .expect_err("never admitted");
        assert_eq!(refusal.code(), DiagnosticCode::ProjectStaleApproval);
    }
    let refusal =
        pin::admit(&pinned_to(&nobody), None, &[], None).expect_err("never admitted");
    assert_eq!(refusal.code(), DiagnosticCode::ProjectStaleApproval);
}

/// The writer's second decision: a staged result that keeps the pinned
/// approval current is admitted, and one that voids it is one
/// `@tool.actionDenied` with no location, related to the cause.
#[test]
fn admit_result_refuses_a_voiding_result() {
    let tree = tree_a("admit-result");
    let identity = sha(tree.read(APPROVAL).as_bytes());
    let before = snapshot(tree.path());
    let pinned: Pinned = pin::admit(
        &pinned_to(&identity),
        Some(&before),
        &states(tree.path()),
        None,
    )
    .expect("admitted")
    .expect("a pin");
    let repaired = before
        .with_module_bytes(
            "src/gate/tally.vib",
            tree.read("src/gate/tally.vib")
                .replace("\" lines\"", "\" line(s)\"")
                .as_bytes(),
        )
        .expect("a module of the snapshot");
    let check = check_snapshot(&repaired, None, &Expectations::default());
    assert_eq!(
        pin::admit_result(&pinned, &repaired, check.approvals()),
        Ok(())
    );
    let voiding = before
        .with_module_bytes(
            "tests/main.vib",
            tree.read("tests/main.vib")
                .replace("// What one run", "// what one run")
                .as_bytes(),
        )
        .expect("a module of the snapshot");
    let check = check_snapshot(&voiding, None, &Expectations::default());
    let denied = pin::admit_result(&pinned, &voiding, check.approvals())
        .expect_err("the result voids the pin");
    assert_eq!(denied.code(), DiagnosticCode::ToolActionDenied);
    assert_eq!(denied.source_id(), None);
    assert_eq!(related_sources(&denied), ["tests/main.vib"]);
}

/// `ATK-test-selected-run-admitted`, `ATK-test-whole-suite-admitted`, and
/// `ATK-test-stale-unpinned-runs` over the engine: under a pin on a stale
/// approval a selected and a whole-suite run are refused and run nothing;
/// with no pin the items run and the approval is stated stale.
#[test]
fn test_runs_are_admitted() {
    let tree = tree_a("test-admitted");
    let identity = sha(tree.read(APPROVAL).as_bytes());
    edit(
        &tree,
        "tests/main.vib",
        "// What one run",
        "// what one run",
    );
    let snapshot = snapshot(tree.path());
    let selector = TestSelector::parse(FIRST).expect("a selector");
    for selected in [Some(&selector), None] {
        let run = run_tests(
            &snapshot,
            selected,
            MemoryBudget::DEFAULT,
            &pinned_to(&identity),
        )
        .expect("a valid selection");
        assert!(run.items().is_empty(), "nothing runs");
        assert_eq!(
            run.diagnostics()
                .iter()
                .map(Diagnostic::code)
                .collect::<Vec<_>>(),
            [DiagnosticCode::ProjectStaleApproval]
        );
        assert_eq!(run.approvals().len(), 1);
    }
    let run = run_tests(
        &snapshot,
        None,
        MemoryBudget::DEFAULT,
        &Expectations::default(),
    )
    .expect("a valid selection");
    assert_eq!(run.items().len(), 7);
    assert!(run.diagnostics().is_empty(), "{:?}", run.diagnostics());
    let [stated] = run.approvals() else {
        panic!("one approval: {:?}", run.approvals());
    };
    assert_eq!(stated.approval.state, ApprovalStatus::Stale);
    assert_eq!(
        causes(&stated.approval),
        [(CauseKind::File, "tests/main.vib")]
    );
}

/// How a run of `selector` on `tree` relates to the approved selection,
/// the approval stated current.
fn relation(tree: &TempDir, selector: Option<&str>) -> SelectionRelation {
    let selector = selector.map(|text| TestSelector::parse(text).expect("a selector"));
    let run = run_tests(
        &snapshot(tree.path()),
        selector.as_ref(),
        MemoryBudget::DEFAULT,
        &Expectations::default(),
    )
    .expect("a valid selection");
    let [stated] = run.approvals() else {
        panic!("one approval: {:?}", run.approvals());
    };
    assert_eq!(stated.approval.state, ApprovalStatus::Current);
    stated.selection
}

/// `ATK-test-selection-equal` over the engine: the approved selection run
/// again, and any one selection beside itself, is equal.
#[test]
fn atk_test_selection_equal() {
    let tree = tree_a("test-selection");
    assert_eq!(relation(&tree, Some(FIRST)), SelectionRelation::Equal);
    let both = BTreeSet::from([FIRST.to_owned(), SECOND.to_owned()]);
    assert_eq!(
        SelectionRelation::of(&both, &both),
        SelectionRelation::Equal
    );
}

/// `ATK-test-selection-covers` over the engine: the whole suite covers the
/// approved selection.
#[test]
fn atk_test_selection_covers() {
    let tree = tree_a("test-selection");
    assert_eq!(relation(&tree, None), SelectionRelation::Covers);
}

/// `ATK-test-selection-other` over the engine: a selection the approved one
/// does not hold is other.
#[test]
fn atk_test_selection_other() {
    let tree = tree_a("test-selection");
    assert_eq!(relation(&tree, Some(SECOND)), SelectionRelation::Other);
}

/// `ATK-test-selection-part` over the engine: one test of an approved
/// selection of two is part of it.
#[test]
fn atk_test_selection_part() {
    let tree = tree_a("test-selection");
    edit(&tree, APPROVAL, FIRST, &format!("{SECOND} {FIRST}"));
    assert_eq!(relation(&tree, Some(FIRST)), SelectionRelation::Part);
}

/// `ATK-approval-voided-matches-admit`: for a staged change of each voiding
/// kind, `voided` holds one entry per approval `state` reports stale on the
/// staged snapshot, with the same causes and the approved identity; none
/// for a change to the code under repair; with no check the byte causes
/// stand and the claim cause is absent.
#[test]
fn atk_approval_voided_matches_admit() {
    let tree = tree_a("voided");
    let before_snapshot = snapshot(tree.path());
    let before = states(tree.path());
    let identity = sha(tree.read(APPROVAL).as_bytes());
    assert_eq!(
        before.first().map(|state| state.state),
        Some(ApprovalStatus::Current)
    );

    let staged_module = |path: &str, old: &str, new: &str| {
        before_snapshot
            .with_module_bytes(path, tree.read(path).replacen(old, new, 1).as_bytes())
            .expect("a module of the snapshot")
    };
    let wider = copy_case("V2-GRANT-approval-current", "voided-claim");
    edit(
        &wider,
        "project.vibon",
        "        @std.io.StdoutText\n      ]",
        "        @std.io.StderrText\n        @std.io.StdoutText\n      ]",
    );
    let binding = copy_case("V2-GRANT-approval-unapproved-binding", "voided-binding");
    let staged = [
        (
            staged_module("tests/main.vib", "// What one run", "// what one run"),
            true,
        ),
        (snapshot(wider.path()), true),
        (snapshot(binding.path()), true),
        (
            staged_module("src/gate/tally.vib", "\" lines\"", "\" line(s)\""),
            false,
        ),
    ];
    for (after, voids) in &staged {
        let check = check_snapshot(after, None, &Expectations::default());
        let stated = approval::state(after, Some(check.claims()));
        let voided = approval::voided(&before, after, Some(check.claims()));
        let stale = stated
            .iter()
            .filter(|state| state.state == ApprovalStatus::Stale)
            .collect::<Vec<_>>();
        assert_eq!(voided.len(), stale.len());
        assert_eq!(!voided.is_empty(), *voids, "{voided:?}");
        for (void, state) in voided.iter().zip(&stale) {
            assert_eq!(void.identity, identity);
            assert_eq!(void.causes, state.causes);
        }
        let unchecked = approval::voided(&before, after, None);
        let bytes_only = approval::state(after, None);
        for void in &unchecked {
            assert!(
                void.causes
                    .iter()
                    .all(|cause| cause.kind != CauseKind::Claim)
            );
            let state = bytes_only
                .iter()
                .find(|state| state.target == void.target)
                .expect("stated");
            assert_eq!(void.causes, state.causes);
        }
    }
    // The claim change is known only under a check.
    let (after, _) = &staged[1];
    let check = check_snapshot(after, None, &Expectations::default());
    let voided = approval::voided(&before, after, Some(check.claims()));
    assert_eq!(
        voided.first().map(causes),
        Some(vec![
            (CauseKind::File, "project.vibon"),
            (
                CauseKind::Claim,
                "sha256:9e05d52fa282bea74d0b45fbe673e577902b492b53604239b7afa085b517c979"
            ),
        ])
    );
    assert_eq!(
        approval::voided(&before, after, None).first().map(causes),
        Some(vec![(CauseKind::File, "project.vibon")])
    );
}
