//! The writer of an approval document (M3 step 20):
//! `docs/spec/05-tooling.md`, "Snapshot, claim and witness identity" and
//! "Transactional edit plans", and `docs/roadmap/v0.0.2/m3/spec-questions.md`,
//! Q7, Q8, Q9, Q40, Q47, Q51, Q52, Q56, Q58, Q61.
//!
//! Each test copies `examples/gate` into a temporary directory and writes
//! the approval of a target through [`write_approval`]. A hook
//! ([`hook::install`]) observes each step of the one commit gate, fails one,
//! or changes the tree between two steps. The kill row runs the write in a
//! child process of this test binary ([`kill_child`]) that holds its real
//! locks before its move, where the operating system ends it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use vibra_diagnostics::{Diagnostic, DiagnosticCode};
use vibra_workspace::approval::{Approval, ApprovalStatus, CauseKind};
use vibra_workspace::approve_write::{
    ApprovalOutcome, ApprovalRequest, Checked, Renewal, write_approval,
};
use vibra_workspace::edit::apply::{self, Applied, Written};
use vibra_workspace::edit::coordination::hook::{self, Point};
use vibra_workspace::edit::coordination::{self, Mode};
use vibra_workspace::edit::operations::decode_operations_operand;
use vibra_workspace::edit::plan::Change;
use vibra_workspace::{
    ApprovalState, Discovery, Expectations, WorkspaceCapture, check_snapshot,
};

use crate::coordination::bounded;
use crate::edit_apply::{Steps, copy_directory, listing, revision_now, step};
use crate::support::{AT_SEAM, CREATED, KILL_SEAM, KILL_TREE, RETURNED, TempDir};

/// The approval document of `@gate`, and that of the second target.
const GATE: &str = "approvals/gate.vibon";
const OTHER: &str = "approvals/other.vibon";

/// A temporary copy of `examples/gate` without its `approvals/`: each row
/// starts from a target nobody approved.
fn gate(label: &str) -> TempDir {
    let directory = TempDir::new(&format!("approve-{label}"));
    copy_directory(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/gate"),
        directory.path(),
    );
    std::fs::remove_dir_all(directory.join("approvals")).expect("the approval");
    directory
}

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

/// [`gate`] with the second binary target `@other`.
fn two_targets(label: &str) -> TempDir {
    let tree = gate(label);
    let project =
        tree.read("project.vibon")
            .replacen("  ]\n  dependencies:", OTHER_TARGET, 1);
    assert!(project.contains("@other.main.main"));
    tree.write("project.vibon", &project);
    tree.write("src/other/main.vib", OTHER_MAIN);
    tree
}

/// Writes the approval of `target` in `tree` under `expectations`, every
/// result fitting.
fn write_with(
    tree: &Path,
    target: &str,
    expectations: &Expectations,
) -> ApprovalOutcome {
    write_approval(&ApprovalRequest {
        workspace: tree,
        discovery: Discovery::Exact,
        target,
        expectations,
        fits: &|_| true,
    })
}

/// Writes the approval of `target` in `tree`.
fn write(tree: &Path, target: &str) -> ApprovalOutcome {
    write_with(tree, target, &Expectations::default())
}

/// The written result of an outcome, or a panic naming it.
fn written(outcome: &ApprovalOutcome) -> &Written {
    match &outcome.applied {
        Applied::Applied(written) => written,
        other => panic!("not applied: {other:?} after {:?}", outcome.checked),
    }
}

/// The renewal the outcome planned, or a panic naming what was decided.
fn renewal(outcome: &ApprovalOutcome) -> &Renewal {
    match &outcome.checked {
        Some(Checked::Renewal(renewal)) => renewal,
        other => panic!("no renewal: {other:?}"),
    }
}

/// The diagnostic of a refusal or a stop.
fn stopped(outcome: &ApprovalOutcome) -> &Diagnostic {
    match &outcome.applied {
        Applied::Stale(_, diagnostic)
        | Applied::Denied(_, diagnostic)
        | Applied::Failed(_, diagnostic)
        | Applied::Interrupted(_, diagnostic) => diagnostic,
        Applied::Unmet(unmet) => match unmet.as_slice() {
            [diagnostic] => diagnostic,
            more => panic!("more than one unmet precondition: {more:?}"),
        },
        other => panic!("not stopped: {other:?}"),
    }
}

/// The documents' `(path, change, written, durable)` of a stopped write.
fn bits(outcome: &ApprovalOutcome) -> Vec<(String, Change, bool, bool)> {
    let proposal = match &outcome.applied {
        Applied::Stale(proposal, _)
        | Applied::Denied(proposal, _)
        | Applied::Failed(proposal, _)
        | Applied::Exhausted(proposal) => proposal,
        Applied::Interrupted(written, _) | Applied::Applied(written) => {
            &written.proposal
        }
        other => panic!("no plan: {other:?}"),
    };
    proposal
        .plan
        .documents
        .iter()
        .map(|document| {
            (
                document.path.clone(),
                document.change,
                document.written,
                document.durable,
            )
        })
        .collect()
}

/// The reserved files below `tree`.
fn reserved(tree: &Path) -> Vec<String> {
    listing(tree)
        .into_iter()
        .map(|(path, _)| path)
        .filter(|path| path.ends_with(apply::RESERVED_SUFFIX))
        .collect()
}

/// The approval states a following `check` of the whole workspace states,
/// and its diagnostics.
fn checked(tree: &Path) -> (Vec<ApprovalState>, Vec<Diagnostic>) {
    let capture = WorkspaceCapture::capture(tree, Discovery::Exact);
    let snapshot = capture.snapshot().expect("a snapshot");
    let check = check_snapshot(snapshot, None, &Expectations::default());
    (check.approvals().to_vec(), check.diagnostics().to_vec())
}

/// The state a following `check` gives the approval of `target`.
fn state_of(tree: &Path, target: &str) -> ApprovalState {
    checked(tree)
        .0
        .into_iter()
        .find(|state| state.target == target)
        .expect("the target's approval")
}

/// The identity of the document at `path` of `tree`: the digest of its bytes.
fn identity(tree: &TempDir, path: &str) -> String {
    Approval::decode(path, tree.read(path).as_bytes())
        .expect("an approval")
        .identity()
        .to_owned()
}

/// A pin on the approval `identity`.
fn pinned(identity: &str) -> Expectations {
    Expectations {
        revision: None,
        approval: Some(identity.to_owned()),
    }
}

/// An injected failure.
fn failure() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::PermissionDenied, "injected by the test")
}

/// Changes the policy of the binding `@logs`: its recipe changes, so an
/// approval of `@gate` becomes stale with the cause `@binding`.
fn change_policy(tree: &TempDir) {
    let project = tree.read("project.vibon");
    let changed = project.replacen("names: [\"gate.log\"]", "names: [\"gate.txt\"]", 1);
    assert_ne!(project, changed);
    tree.write("project.vibon", &changed);
}

/// Adds a type error to a module of `@gate`.
fn type_error(tree: &TempDir) {
    let tally = tree.read("src/gate/tally.vib");
    tree.write(
        "src/gate/tally.vib",
        &format!(
            "{tally}\nfn broken\n  returns r: I32\n  do\n    return \"text\"\nendfn\n"
        ),
    );
}

/// Appends one byte to the file `path` of `tree`.
fn one_byte(tree: &TempDir, path: &str) {
    let text = tree.read(path);
    tree.write(path, &format!("{text}\n"));
}

/// `ATK-approve-write-creates-document`: on a copy with an empty
/// `approvals/`, the document is created, decodes to the presentation's
/// bindings and the digests of the pinned set, and a following check states
/// it `@current`; nothing was found before it.
#[test]
fn atk_approve_write_creates_document() {
    let tree = gate("creates-document");
    std::fs::create_dir_all(tree.join("approvals")).expect("approvals");
    let outcome = write(tree.path(), "@gate");
    let found = written(&outcome);
    let renewal = renewal(&outcome);
    assert_eq!(
        bits(&outcome),
        [(GATE.to_owned(), Change::Created, true, true)]
    );
    assert!(renewal.presentation.approval.is_none());
    let document =
        Approval::decode(GATE, tree.read(GATE).as_bytes()).expect("the document");
    assert_eq!(document.identity(), renewal.candidate.identity());
    assert_eq!(tree.read(GATE), renewal.candidate.canonical_bytes());
    assert_eq!(
        document
            .bindings()
            .map(|binding| binding.leaf.clone())
            .collect::<std::collections::BTreeSet<_>>(),
        renewal
            .presentation
            .bindings
            .iter()
            .map(|binding| binding.leaf.clone())
            .collect::<std::collections::BTreeSet<_>>()
    );
    let snapshot = WorkspaceCapture::capture(tree.path(), Discovery::Exact)
        .snapshot()
        .cloned()
        .expect("a snapshot");
    assert_eq!(
        document.files(),
        vibra_workspace::approval::pinned(&snapshot).as_slice()
    );
    let state = state_of(tree.path(), "@gate");
    assert_eq!(state.state, ApprovalStatus::Current, "{state:?}");
    assert_eq!(state.identity, document.identity());
    assert_eq!(found.resulting_revision, revision_now(tree.path()));
}

/// `ATK-approve-write-creates-directory-once`: with no `approvals/`, the
/// write creates the directory once, before its reserved file; a second
/// write creates nothing and replaces the document; a write that fails
/// after the directory exists leaves the empty directory (Q52).
#[test]
fn atk_approve_write_creates_directory_once() {
    let tree = gate("directory-once");
    assert!(!tree.join("approvals").exists());
    let steps = Steps::default();
    let recorded = steps.clone();
    let hooked = hook::install(tree.path(), move |point| {
        recorded.push(step(point));
        Ok(())
    });
    written(&write(tree.path(), "@gate"));
    let all = steps.all();
    let created = all
        .iter()
        .filter(|step| step.starts_with("CreateDirectory"))
        .collect::<Vec<_>>();
    assert_eq!(created, ["CreateDirectory(\"approvals\")"], "{all:?}");
    let position = |prefix: &str| all.iter().position(|step| step.starts_with(prefix));
    assert!(position("CreateDirectory") < position("Stage("), "{all:?}");
    assert!(tree.join(GATE).is_file());
    drop(hooked);

    let first = tree.read(GATE);
    let steps = Steps::default();
    let recorded = steps.clone();
    let hooked = hook::install(tree.path(), move |point| {
        recorded.push(step(point));
        Ok(())
    });
    let again = write(tree.path(), "@gate");
    written(&again);
    assert_eq!(
        bits(&again),
        [(GATE.to_owned(), Change::Changed, true, true)]
    );
    assert!(
        !steps
            .all()
            .iter()
            .any(|step| step.starts_with("CreateDirectory"))
    );
    assert_eq!(tree.read(GATE), first);
    drop(hooked);

    let tree = gate("directory-stays");
    let _hook = hook::install(tree.path(), |point| match point {
        Point::Stage(_) => Err(failure()),
        _ => Ok(()),
    });
    let failed = write(tree.path(), "@gate");
    assert!(
        matches!(failed.applied, Applied::Failed(..)),
        "{:?}",
        failed.applied
    );
    assert!(tree.join("approvals").is_dir());
    assert_eq!(
        std::fs::read_dir(tree.join("approvals"))
            .expect("listing")
            .count(),
        0
    );
}

/// `ATK-approve-write-pins-by-kind`: the document pins the project file,
/// every module of `@tests`, the dependency's project file and every module
/// of the dependency, and nothing of `src/gate/`, no approval, no lock.
#[test]
fn atk_approve_write_pins_by_kind() {
    let tree = gate("pins-by-kind");
    written(&write(tree.path(), "@gate"));
    let document =
        Approval::decode(GATE, tree.read(GATE).as_bytes()).expect("the document");
    let files = document
        .files()
        .iter()
        .map(|file| file.source_id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        files,
        [
            "gate-pure/project.vibon",
            "gate-pure/src/gatePure/errors.vib",
            "gate-pure/src/gatePure/lines.vib",
            "gate-pure/src/gatePure/metric.vib",
            "gate-pure/src/gatePure/paths.vib",
            "project.vibon",
            "tests/main.vib",
        ]
    );
    for file in document.files() {
        assert_eq!(
            file.digest,
            vibra_workspace::edit::plan::digest(tree.read(&file.source_id).as_bytes())
        );
    }
}

/// `ATK-approve-write-then-stale`: after the write, one byte of a test
/// module, then one byte of a dependency module: each time a check states
/// the approval `@stale` with the changed file as its cause, and no
/// diagnostic.
#[test]
fn atk_approve_write_then_stale() {
    let tree = gate("then-stale");
    written(&write(tree.path(), "@gate"));
    for path in ["tests/main.vib", "gate-pure/src/gatePure/paths.vib"] {
        one_byte(&tree, path);
        let (states, diagnostics) = checked(tree.path());
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let state = states
            .iter()
            .find(|state| state.target == "@gate")
            .expect("the approval");
        assert_eq!(state.state, ApprovalStatus::Stale);
        assert!(
            state
                .causes
                .iter()
                .any(|cause| cause.kind == CauseKind::File && cause.subject == path),
            "{state:?}"
        );
    }
}

/// `ATK-approve-write-refused-on-error`: a type error refuses the write with
/// its diagnostics; nothing is written and no hold remains.
#[test]
fn atk_approve_write_refused_on_error() {
    let tree = gate("refused-on-error");
    type_error(&tree);
    let outcome = write(tree.path(), "@gate");
    let Some(Checked::Refused { diagnostics, .. }) = &outcome.checked else {
        panic!("{:?}", outcome.checked);
    };
    assert!(
        diagnostics.iter().any(Diagnostic::is_error),
        "{diagnostics:?}"
    );
    assert!(matches!(outcome.applied, Applied::Unplanned(_)));
    assert!(!tree.join("approvals").exists());
    let root = std::fs::canonicalize(tree.path()).expect("canonical");
    let hold =
        coordination::acquire(&root, std::slice::from_ref(&root), Mode::Exclusive)
            .expect("no hold remains");
    coordination::release(hold);
}

/// `ATK-approve-write-refused-on-test-error` and
/// `ATK-approve-write-refused-on-dependency-error`: the check covers every
/// module the approval pins, so a type error in a module under `tests/`, or
/// in a module of the `@path` dependency, refuses with that diagnostic;
/// nothing is written.
#[test]
fn atk_approve_write_refused_on_test_error() {
    refused_on_error_in(&gate("test-error"), "tests/main.vib");
}

/// The dependency half of [`atk_approve_write_refused_on_test_error`].
#[test]
fn atk_approve_write_refused_on_dependency_error() {
    refused_on_error_in(
        &gate("dependency-error"),
        "gate-pure/src/gatePure/errors.vib",
    );
}

/// `ATK-approve-write-refused-on-other-target-error`: the check is the one
/// `check` runs, so a type error in the own module of a second binary
/// target, `@other`, refuses the write of `@gate` too (Q8); nothing is
/// written.
#[test]
fn atk_approve_write_refused_on_other_target_error() {
    refused_on_error_in(&two_targets("other-target-error"), "src/other/main.vib");
}

/// A type error added to the module `path` of `tree` refuses the write of
/// `@gate`.
fn refused_on_error_in(tree: &TempDir, path: &str) {
    let text = tree.read(path);
    tree.write(
        path,
        &format!("{text}\nfn wrong returns r: I32 do return \"text\" endfn\n"),
    );
    let outcome = write(tree.path(), "@gate");
    let Some(Checked::Refused { diagnostics, .. }) = &outcome.checked else {
        panic!("{path}: {:?}", outcome.checked);
    };
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic.is_error()
            && diagnostic.code() == DiagnosticCode::TypeMismatch
            && diagnostic.source_id() == Some(path)),
        "{path}: {diagnostics:?}"
    );
    assert!(matches!(outcome.applied, Applied::Unplanned(_)));
    assert!(!tree.join("approvals").exists(), "{path}");
}

/// `ATK-approve-write-renewal`: a changed policy makes the approval `@stale`
/// with the cause `@binding`; the write proceeds, its `previous` is the
/// stale approval and its document a new one, and a following check states
/// it `@current`.
#[test]
fn atk_approve_write_renewal() {
    let tree = gate("renewal");
    written(&write(tree.path(), "@gate"));
    let old = identity(&tree, GATE);
    change_policy(&tree);
    let state = state_of(tree.path(), "@gate");
    assert_eq!(state.state, ApprovalStatus::Stale);
    assert!(
        state
            .causes
            .iter()
            .any(|cause| cause.kind == CauseKind::Binding && cause.subject == "@logs"),
        "{state:?}"
    );
    let outcome = write(tree.path(), "@gate");
    written(&outcome);
    let renewal = renewal(&outcome);
    let previous = renewal.presentation.approval.as_ref().expect("previous");
    assert_eq!(previous.state, ApprovalStatus::Stale);
    assert_eq!(previous.identity, old);
    let new = identity(&tree, GATE);
    assert_ne!(new, old);
    assert_eq!(new, renewal.candidate.identity());
    // The outcome states the tree the write read (RE-15): the approval found,
    // stale; a check of the tree after states the one written, current.
    let found = outcome
        .approvals
        .iter()
        .find(|state| state.target == "@gate")
        .expect("the approval found");
    assert_eq!(found.state, ApprovalStatus::Stale);
    assert_eq!(found.identity, old);
    let state = state_of(tree.path(), "@gate");
    assert_eq!(state.state, ApprovalStatus::Current, "{state:?}");
    assert_eq!(state.identity, new);
}

/// `ATK-approve-write-renewal-keeps-other-errors`: the stale approval with a
/// type error as well: the error refuses, nothing is written.
#[test]
fn atk_approve_write_renewal_keeps_other_errors() {
    let tree = gate("renewal-errors");
    written(&write(tree.path(), "@gate"));
    let old = tree.read(GATE);
    change_policy(&tree);
    type_error(&tree);
    let outcome = write(tree.path(), "@gate");
    assert!(
        matches!(outcome.checked, Some(Checked::Refused { .. })),
        "{:?}",
        outcome.checked
    );
    assert!(matches!(outcome.applied, Applied::Unplanned(_)));
    assert_eq!(tree.read(GATE), old);
    assert!(reserved(tree.path()).is_empty());
}

/// `ATK-approve-write-pinned-renewal-refused`: under the pin of `@gate`'s
/// own approval the write is `@tool.actionDenied`, even with the same bytes
/// (Q40); under the pin of `@other`'s current approval it writes
/// `gate.vibon`, and `other.vibon` stays current.
#[test]
fn atk_approve_write_pinned_renewal_refused() {
    let tree = two_targets("pinned-renewal");
    written(&write(tree.path(), "@gate"));
    written(&write(tree.path(), "@other"));
    let gate_identity = identity(&tree, GATE);
    let other_identity = identity(&tree, OTHER);
    let before = tree.read(GATE);

    let refused = write_with(tree.path(), "@gate", &pinned(&gate_identity));
    assert!(
        matches!(refused.applied, Applied::Denied(..)),
        "{:?}",
        refused.applied
    );
    assert_eq!(stopped(&refused).code(), DiagnosticCode::ToolActionDenied);
    assert_eq!(tree.read(GATE), before);
    let other = write_with(tree.path(), "@gate", &pinned(&other_identity));
    written(&other);
    assert_eq!(
        bits(&other),
        [(GATE.to_owned(), Change::Changed, true, true)]
    );
    let state = state_of(tree.path(), "@other");
    assert_eq!(state.state, ApprovalStatus::Current);
    assert_eq!(state.identity, other_identity);
    assert_eq!(
        state_of(tree.path(), "@gate").state,
        ApprovalStatus::Current
    );

    change_policy(&tree);
    let refused = write_with(tree.path(), "@gate", &pinned(&gate_identity));
    assert_eq!(
        stopped(&refused).code(),
        DiagnosticCode::GrantInvalidBinding,
        "a pin whose binding changed refuses before anything else"
    );
    assert_eq!(tree.read(GATE), before);
}
/// `ATK-approve-write-expected-mismatch`: a pin no approval has is
/// `@project.staleApproval`; the file is unchanged.
#[test]
fn atk_approve_write_expected_mismatch() {
    let tree = gate("expected-mismatch");
    written(&write(tree.path(), "@gate"));
    let before = tree.read(GATE);
    let unknown = format!("sha256:{}", "0".repeat(64));
    let refused = write_with(tree.path(), "@gate", &pinned(&unknown));
    assert_eq!(
        stopped(&refused).code(),
        DiagnosticCode::ProjectStaleApproval
    );
    assert_eq!(tree.read(GATE), before);
}

/// `ATK-approve-write-expect-revision`: a revision a cooperating edit has
/// since advanced is `@tool.stalePlan` with nothing written; the new one
/// writes.
#[test]
fn atk_approve_write_expect_revision() {
    let tree = gate("expect-revision");
    let planned = revision_now(tree.path());
    let operations = decode_operations_operand(
        "[{kind = @replace subject = @gate.tally.title.do text = \"return name\"}]",
    )
    .expect("operations");
    let edited = crate::edit_apply::write(tree.path(), &operations);
    assert!(
        matches!(edited.applied, Applied::Applied(_)),
        "{:?}",
        edited.applied
    );
    let advanced = revision_now(tree.path());
    assert_ne!(advanced, planned);
    let stale = write_with(
        tree.path(),
        "@gate",
        &Expectations {
            revision: planned,
            approval: None,
        },
    );
    assert_eq!(stopped(&stale).code(), DiagnosticCode::ToolStalePlan);
    // The expected revision is decided before the check and the plan.
    assert!(
        matches!(stale.applied, Applied::Unmet(_)) && stale.checked.is_none(),
        "{:?}",
        stale.applied
    );
    assert!(!tree.join(GATE).exists());
    written(&write_with(
        tree.path(),
        "@gate",
        &Expectations {
            revision: advanced,
            approval: None,
        },
    ));
    assert!(tree.join(GATE).is_file());
}

/// `ATK-approve-write-approval-changed-before-replay`: an approval document
/// replaced between the capture and the replay, the target's own and, in a
/// second run, another target's that no pin names, is `@tool.stalePlan` with
/// nothing written: the approval documents were read through the recording
/// view and their digests are replayed (Q51).
#[test]
fn atk_approve_write_approval_changed_before_replay() {
    for changed in [GATE, OTHER] {
        let tree = two_targets("changed-before-replay");
        written(&write(tree.path(), "@gate"));
        written(&write(tree.path(), "@other"));
        change_policy(&tree);
        let replaced = format!("{}\n", tree.read(changed));
        let target = tree.join(changed);
        let once = AtomicBool::new(false);
        let bytes = replaced.clone();
        let _hook = hook::install(tree.path(), move |point| {
            if matches!(point, Point::Rendered) && !once.swap(true, Ordering::SeqCst) {
                std::fs::write(&target, &bytes)?;
            }
            Ok(())
        });
        let outcome = write(tree.path(), "@gate");
        assert_eq!(
            stopped(&outcome).code(),
            DiagnosticCode::ToolStalePlan,
            "{changed}: {:?}",
            outcome.applied
        );
        assert_eq!(tree.read(changed), replaced);
        assert!(reserved(tree.path()).is_empty());
    }
}

/// The seam [`kill_child`] stops at: the move of `approvals/gate.vibon`,
/// after its reserved file was written and flushed.
fn before_the_move(point: &Point<'_>) -> bool {
    matches!(point, Point::Move(GATE))
}

/// Not a row: the body of the child process the kill row starts. With
/// [`KILL_SEAM`] and [`KILL_TREE`] it writes the approval of `@gate` in the
/// tree, prints [`AT_SEAM`] before the move while it holds the real locks of
/// the write, and waits there to be ended; without them it does nothing.
#[test]
fn kill_child() {
    let (Ok(seam), Some(tree)) =
        (std::env::var(KILL_SEAM), std::env::var_os(KILL_TREE))
    else {
        return;
    };
    assert_eq!(seam, "before-the-move");
    let tree = PathBuf::from(tree);
    let flushed = Arc::new(Mutex::new(false));
    let seen = Arc::clone(&flushed);
    let _hook = hook::install(&tree, move |point| {
        if let Point::CreateDirectory(path) = point {
            println!("{CREATED}{path}");
        }
        if matches!(point, Point::StageFlush(GATE)) {
            *seen.lock().expect("flushed") = true;
        }
        if before_the_move(point) {
            assert!(
                *seen.lock().expect("flushed"),
                "the reserved file was flushed"
            );
            println!("{AT_SEAM}");
            std::thread::sleep(crate::coordination::DEADLINE);
            // Never ended by the test: end as a kill would, not as a return.
            std::process::abort();
        }
        Ok(())
    });
    let _ = write(&tree, "@gate");
    println!("{RETURNED}");
}

/// `ATK-approve-write-interrupted`: a write the operating system ended after
/// its reserved file was flushed and before its move leaves the old
/// approval; a check reads the tree as it is, states the old approval, and
/// counts the leftover reserved file as no record; the next write removes
/// the leftover and writes. A failing move is a failure with
/// `@project.ioError` of the document, nothing written, and the old approval
/// stands.
#[test]
fn atk_approve_write_interrupted() {
    let tree = gate("interrupted");
    written(&write(tree.path(), "@gate"));
    let old = tree.read(GATE);
    let old_identity = identity(&tree, GATE);
    change_policy(&tree);
    let Some(printed) = crate::support::killed_at(
        "approve_write::kill_child",
        "before-the-move",
        tree.path(),
        crate::coordination::DEADLINE,
        |command| crate::coordination::start_child(command, None),
    ) else {
        return;
    };
    assert!(
        !printed.iter().any(|read| read.contains(CREATED)),
        "{printed:?}"
    );
    assert_eq!(tree.read(GATE), old);
    assert_eq!(
        reserved(tree.path()),
        ["approvals/.gate.vibon.vibra-publish"]
    );
    let capture = WorkspaceCapture::capture(tree.path(), Discovery::Exact);
    assert!(
        capture.diagnostics().is_empty(),
        "the leftover is no record: {:?}",
        capture.diagnostics()
    );
    let (states, diagnostics) = checked(tree.path());
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(states.len(), 1, "{states:?}");
    assert_eq!(states[0].identity, old_identity);
    assert_eq!(states[0].state, ApprovalStatus::Stale);

    let again = write(tree.path(), "@gate");
    written(&again);
    assert!(reserved(tree.path()).is_empty());
    assert_ne!(tree.read(GATE), old);
    assert_eq!(
        state_of(tree.path(), "@gate").state,
        ApprovalStatus::Current
    );

    let tree = gate("move-failed");
    written(&write(tree.path(), "@gate"));
    let old = tree.read(GATE);
    change_policy(&tree);
    let _hook = hook::install(tree.path(), |point| match point {
        Point::Move(_) => Err(failure()),
        _ => Ok(()),
    });
    let failed = write(tree.path(), "@gate");
    assert!(
        matches!(failed.applied, Applied::Failed(..)),
        "{:?}",
        failed.applied
    );
    let diagnostic = stopped(&failed);
    assert_eq!(diagnostic.code(), DiagnosticCode::ProjectIoError);
    assert_eq!(diagnostic.source_id(), Some(GATE));
    assert_eq!(
        bits(&failed),
        [(GATE.to_owned(), Change::Changed, false, false)]
    );
    assert_eq!(tree.read(GATE), old);
    assert!(reserved(tree.path()).is_empty());
}

/// `ATK-approve-write-oversized-refused`: a result that does not fit is
/// refused before anything is staged, with nothing written; the same write
/// whose result fits writes; the largest result is rendered before the
/// move, so a move that then fails still answers whole (Q58).
#[test]
fn atk_approve_write_oversized_refused() {
    let tree = gate("oversized");
    let steps = Steps::default();
    let recorded = steps.clone();
    let hooked = hook::install(tree.path(), move |point| {
        recorded.push(step(point));
        Ok(())
    });
    let refused = write_approval(&ApprovalRequest {
        workspace: tree.path(),
        discovery: Discovery::Exact,
        target: "@gate",
        expectations: &Expectations::default(),
        fits: &|_| false,
    });
    assert!(
        matches!(refused.applied, Applied::Exhausted(_)),
        "{:?}",
        refused.applied
    );
    assert_eq!(
        bits(&refused),
        [(GATE.to_owned(), Change::Created, false, false)]
    );
    assert!(
        !steps.all().iter().any(
            |step| step.starts_with("Stage") || step.starts_with("CreateDirectory")
        ),
        "{:?}",
        steps.all()
    );
    assert!(!tree.join("approvals").exists());
    written(&write(tree.path(), "@gate"));
    drop(hooked);

    let tree = gate("rendered-before-move");
    let steps = Steps::default();
    let recorded = steps.clone();
    let _hook = hook::install(tree.path(), move |point| {
        recorded.push(step(point));
        match point {
            Point::Move(_) => Err(failure()),
            _ => Ok(()),
        }
    });
    let rendered = steps.clone();
    let failed = write_approval(&ApprovalRequest {
        workspace: tree.path(),
        discovery: Discovery::Exact,
        target: "@gate",
        expectations: &Expectations::default(),
        fits: &|worst| {
            assert!(!worst.worst.failure.message().is_empty());
            assert!(worst.worst.failure.message().len() <= apply::REASON_LIMIT);
            rendered.push("fits".to_owned());
            true
        },
    });
    assert!(
        matches!(failed.applied, Applied::Failed(..)),
        "{:?}",
        failed.applied
    );
    let all = steps.all();
    let fits = all.iter().position(|step| step == "fits");
    let moved = all.iter().position(|step| step.starts_with("Move"));
    assert!(fits.is_some() && fits < moved, "{all:?}");
}

/// `ATK-approve-write-creates-no-grant`: writing an approval makes no
/// context and asks no driver for anything: `approve_write` and every
/// engine module it reaches name no context, driver, startup, or world of
/// the host; the document holds digests and identities only.
#[test]
fn atk_approve_write_creates_no_grant() {
    let mut seen = std::collections::BTreeSet::new();
    let mut pending = vec!["approve_write".to_owned()];
    let mut found = Vec::new();
    while let Some(name) = pending.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let code = crate::present::module_code(&name);
        for reach in crate::present::HOST_REACH {
            if code.contains(reach) {
                found.push(format!("{name} names {reach}"));
            }
        }
        pending.extend(crate::present::named_modules(&code));
    }
    assert!(
        seen.contains("edit") && seen.contains("present"),
        "{seen:?}"
    );
    assert!(found.is_empty(), "{found:?}");

    let tree = gate("no-grant");
    written(&write(tree.path(), "@gate"));
    let document =
        Approval::decode(GATE, tree.read(GATE).as_bytes()).expect("the document");
    let digest = |text: &str| {
        text.strip_prefix("sha256:").is_some_and(|hex| {
            hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
    };
    assert!(digest(document.entry()) && digest(document.claim()));
    assert!(digest(document.toolchain()));
    assert!(document.bindings().all(|binding| digest(&binding.recipe)));
    assert!(document.files().iter().all(|file| digest(&file.digest)));
    let text = tree.read(GATE);
    for live in ["@host.", "resource:", "policy:", "provider:"] {
        assert!(!text.contains(live), "{live} in {text}");
    }
}

/// `ATK-approve-write-through-publisher`: `write_approval` is the one caller
/// of `apply`'s approval destination; one exclusive hold over the package
/// set is taken before the check's first read and released after the move;
/// a package held by another command is `@project.busy` and nothing is
/// written.
#[test]
fn atk_approve_write_through_publisher() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut callers = Vec::new();
    let mut directories = vec![source.clone()];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(&directory).expect("listing") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                directories.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("source");
            for line in text.lines() {
                let code = line.trim_start();
                if code.starts_with("//") || code.contains("fn publish_approval") {
                    continue;
                }
                if code.contains("publish_approval(") {
                    callers.push(
                        path.strip_prefix(&source)
                            .expect("below src")
                            .to_string_lossy()
                            .replace('\\', "/"),
                    );
                }
            }
        }
    }
    assert_eq!(callers, ["approve_write.rs"]);

    let tree = gate("through-publisher");
    let steps = Steps::default();
    let recorded = steps.clone();
    let hooked = hook::install(tree.path(), move |point| {
        recorded.push(step(point));
        Ok(())
    });
    written(&write(tree.path(), "@gate"));
    drop(hooked);
    let all = steps.all();
    let acquired = all
        .iter()
        .enumerate()
        .filter(|(_, step)| step.starts_with("Acquired"))
        .map(|(at, step)| (at, step.as_str()))
        .collect::<Vec<_>>();
    // The root alone first, then the set grown by the dependency the capture
    // read (Q56): every hold is exclusive, and nothing is read before one.
    assert!(!acquired.is_empty(), "{all:?}");
    assert!(
        acquired
            .iter()
            .all(|(_, how)| *how == "Acquired { mode: Exclusive }"),
        "{all:?}"
    );
    let (first, _) = acquired[0];
    let (last, _) = acquired[acquired.len() - 1];
    assert!(
        all[..first]
            .iter()
            .all(|step| ["Creating", "Opened", "Locked"].contains(&step.as_str())),
        "nothing is read before the hold: {all:?}"
    );
    let reads = |step: &String| {
        step.starts_with("Captured")
            || step.starts_with("Planned")
            || step.starts_with("Replay")
    };
    assert!(all[..last].iter().all(|step| !reads(step)), "{all:?}");
    assert_eq!(
        all.iter()
            .filter(|step| step.starts_with("Planned"))
            .count(),
        1,
        "one plan: {all:?}"
    );
    let at = |name: &str| all.iter().position(|step| step.starts_with(name));
    assert!(at("Planned") > Some(last), "{all:?}");
    assert!(at("Flush") > at("Move"), "{all:?}");
    assert_eq!(all.last().map(String::as_str), Some("Released"), "{all:?}");
    assert_eq!(
        all[last..]
            .iter()
            .filter(|step| step.as_str() == "Released")
            .count(),
        1,
        "released once, after the move: {all:?}"
    );
    let tree = gate("held-elsewhere");
    let root = std::fs::canonicalize(tree.path()).expect("canonical");
    let held =
        coordination::acquire(&root, std::slice::from_ref(&root), Mode::Exclusive)
            .expect("held");
    let workspace = tree.path().to_path_buf();
    let outcome = bounded("a write of a held package", move || {
        write(&workspace, "@gate")
    });
    coordination::release(held);
    let Applied::Blocked(diagnostics) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code() == DiagnosticCode::ProjectBusy)
    );
    assert!(outcome.checked.is_none());
    assert!(!tree.join("approvals").exists());
}

/// `ATK-approve-write-not-by-plan`: after a pinned file changed and the
/// approval is stale, an edit's `--write` writes no approval: the document
/// is the same bytes.
#[test]
fn atk_approve_write_not_by_plan() {
    let tree = gate("not-by-plan");
    written(&write(tree.path(), "@gate"));
    let before = tree.read(GATE);
    one_byte(&tree, "tests/main.vib");
    assert_eq!(state_of(tree.path(), "@gate").state, ApprovalStatus::Stale);
    let operations = decode_operations_operand(
        "[{kind = @replace subject = @gate.tally.title.do text = \"return name\"}]",
    )
    .expect("operations");
    let edited = crate::edit_apply::write(tree.path(), &operations);
    let Applied::Applied(found) = &edited.applied else {
        panic!("{:?}", edited.applied);
    };
    assert!(
        found
            .proposal
            .plan
            .documents
            .iter()
            .all(|document| !document.path.starts_with("approvals/"))
    );
    assert_eq!(tree.read(GATE), before);
    assert_eq!(state_of(tree.path(), "@gate").state, ApprovalStatus::Stale);
}

/// `ATK-approve-write-two-targets`: the approval of the second binary
/// target is its own document; `gate.vibon` is unchanged.
#[test]
fn atk_approve_write_two_targets() {
    let tree = two_targets("two-targets");
    written(&write(tree.path(), "@gate"));
    let before = tree.read(GATE);
    let outcome = write(tree.path(), "@other");
    written(&outcome);
    assert_eq!(
        bits(&outcome),
        [(OTHER.to_owned(), Change::Created, true, true)]
    );
    let document =
        Approval::decode(OTHER, tree.read(OTHER).as_bytes()).expect("the document");
    assert_eq!(document.target(), "@other");
    assert_eq!(tree.read(GATE), before);
    assert_eq!(
        state_of(tree.path(), "@other").state,
        ApprovalStatus::Current
    );
    assert_eq!(
        state_of(tree.path(), "@gate").state,
        ApprovalStatus::Current
    );
}

/// A name that is no binary target is no write: a library, and a name the
/// project does not declare.
#[test]
fn approve_write_not_a_binary_target() {
    let tree = gate("not-a-target");
    for target in ["@gatePure", "@nope"] {
        let outcome = write(tree.path(), target);
        assert!(
            matches!(outcome.checked, Some(Checked::NotATarget(_))),
            "{target}: {:?}",
            outcome.checked
        );
        assert!(matches!(outcome.applied, Applied::Unplanned(_)));
    }
    assert!(!tree.join("approvals").exists());
}
