//! The commit of a plan (M3 step 19): `docs/spec/05-tooling.md`,
//! "Transactional edit plans", and `docs/roadmap/v0.0.2/m3/spec-questions.md`,
//! Q13, Q15, Q17, Q40, Q45, Q47, Q51, Q52, Q54, Q58.
//!
//! Each test copies the tree of a conformance case into a temporary
//! directory and writes its plan through [`apply::publish_source`]. A hook
//! ([`hook::install`]) is the test seam the step names: it observes each step
//! of the write path, fails one, or changes the tree between two steps. A
//! kill row runs the write in a child process of this test binary
//! ([`kill_child`]) that holds its real locks at the named point, where the
//! operating system ends it; the test then observes the tree and the locks.
//! A kill row shows the order of the operations, not durability across a
//! power loss.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use vibra_diagnostics::{DiagnosticCode, Level};
use vibra_workspace::edit::apply::{self, Applied, Destinations, Outcome, Request};
use vibra_workspace::edit::coordination::hook::{self, Point};
use vibra_workspace::edit::operations::decode_operations_operand;
use vibra_workspace::edit::plan::{Change, Operation};
use vibra_workspace::edit::{Planned, Proposal};
use vibra_workspace::{Discovery, Expectations, WorkspaceCapture};

use crate::support::{AT_SEAM, CREATED, KILL_SEAM, KILL_TREE, RETURNED, TempDir};

/// Writes a `NOT RUN` line to the process's standard error, past the test
/// harness's capture, so that the line is in the log of a passing run too.
macro_rules! not_run {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}

/// The cases of the edit commands.
fn cases() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/TOOL")
}

/// Copies the directory `from` and everything below it to `to`.
pub(crate) fn copy_directory(from: &Path, to: &Path) {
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
pub(crate) fn case_tree(case: &str) -> TempDir {
    let directory = TempDir::new(&format!("apply-{case}"));
    copy_directory(&cases().join(case).join("tree"), directory.path());
    directory
}

/// The operations of `case`.
pub(crate) fn case_operations(case: &str) -> Vec<Operation> {
    let text = std::fs::read_to_string(cases().join(case).join("operations.vibon"))
        .expect("operations");
    decode_operations_operand(text.trim()).expect("well-formed operations")
}

/// `P`: the plan of `V2-TOOL-edit-replace-body`.
pub(crate) const P: &str = "V2-TOOL-edit-replace-body";

/// The two-directory plan: `P`'s body and the body of the dependency's
/// `cents`, in `money/src/money/` and `src/app/`.
fn two_directories() -> Vec<Operation> {
    decode_operations_operand(
        "[{kind = @replace subject = @app.math.double.do text = \"return I32.mul(n 2i32)\"} \
         {kind = @replace subject = @money.cents.cents.do text = \"return 200i32\"}]",
    )
    .expect("operations")
}

/// The one-directory plan: two documents of `src/app/`.
fn one_directory() -> Vec<Operation> {
    decode_operations_operand(
        "[{kind = @replace subject = @app.math.double.do text = \"return I32.mul(n 2i32)\"} \
         {kind = @replace subject = @app.io.copy.do text = \"return 1i32\"}]",
    )
    .expect("operations")
}

/// Writes `operations` in `tree` under `expectations`, every result fitting.
pub(crate) fn write_with(
    tree: &Path,
    operations: &[Operation],
    expectations: &Expectations,
) -> Outcome {
    let plan = |capture: &WorkspaceCapture| {
        vibra_workspace::edit::plan(capture, operations).expect("operations")
    };
    apply::publish_source(&Request {
        workspace: tree,
        discovery: Discovery::Exact,
        expectations,
        destinations: Destinations::Source,
        fits: &|_| true,
        plan: &plan,
    })
}

/// Writes `operations` in `tree`.
pub(crate) fn write(tree: &Path, operations: &[Operation]) -> Outcome {
    write_with(tree, operations, &Expectations::default())
}

/// The preview of `operations` in `tree`: the proposal, nothing written.
fn preview(tree: &Path, operations: &[Operation]) -> Proposal {
    let capture = WorkspaceCapture::capture(tree, Discovery::Exact);
    match vibra_workspace::edit::plan(&capture, operations).expect("operations") {
        Planned::Plan(proposal) => *proposal,
        other => panic!("no plan: {other:?}"),
    }
}

/// The revision a following `check` names for the tree as it is.
pub(crate) fn revision_now(tree: &Path) -> Option<String> {
    WorkspaceCapture::capture(tree, Discovery::Exact)
        .revision()
        .map(str::to_owned)
}

/// Every file below `tree` and its bytes, by `/`-separated path, sorted.
pub(crate) fn listing(tree: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(root: &Path, at: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let mut entries = std::fs::read_dir(at)
            .expect("listing")
            .map(|entry| entry.expect("entry").path())
            .collect::<Vec<_>>();
        entries.sort();
        for path in entries {
            let name = path
                .strip_prefix(root)
                .expect("below the root")
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            if path.is_dir() {
                out.push((format!("{name}/"), Vec::new()));
                walk(root, &path, out);
            } else {
                out.push((name, std::fs::read(&path).expect("bytes")));
            }
        }
    }
    let mut out = Vec::new();
    walk(tree, tree, &mut out);
    out
}

/// The reserved files below `tree`.
fn reserved(tree: &Path) -> Vec<String> {
    listing(tree)
        .into_iter()
        .map(|(path, _)| path)
        .filter(|path| path.ends_with(apply::RESERVED_SUFFIX))
        .collect()
}

/// The written result of an outcome, or a panic naming it.
fn applied(outcome: &Outcome) -> &apply::Written {
    match &outcome.applied {
        Applied::Applied(written) => written,
        other => panic!("not applied: {other:?}"),
    }
}

/// The plan's documents' `(path, written, durable)`.
fn bits(proposal: &Proposal) -> Vec<(String, bool, bool)> {
    proposal
        .plan
        .documents
        .iter()
        .map(|document| (document.path.clone(), document.written, document.durable))
        .collect()
}

/// The steps of a write the hook recorded, each as text.
#[derive(Clone, Default)]
pub(crate) struct Steps(Arc<Mutex<Vec<String>>>);

impl Steps {
    pub(crate) fn push(&self, step: String) {
        self.0.lock().expect("steps").push(step);
    }

    pub(crate) fn all(&self) -> Vec<String> {
        self.0.lock().expect("steps").clone()
    }
}

/// The text of a step.
pub(crate) fn step(point: &Point<'_>) -> String {
    match point {
        Point::Replay(observation) => format!("Replay {observation:?}"),
        other => format!("{other:?}"),
    }
}

/// An injected failure.
fn failure() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::PermissionDenied, "injected by the test")
}

/// The diagnostic of a refusal or a stop, and its code.
fn code_of(outcome: &Outcome) -> Option<DiagnosticCode> {
    match &outcome.applied {
        Applied::Stale(_, diagnostic)
        | Applied::Denied(_, diagnostic)
        | Applied::Failed(_, diagnostic)
        | Applied::Interrupted(_, diagnostic) => Some(diagnostic.code()),
        Applied::Unmet(unmet) => match unmet.as_slice() {
            [diagnostic] => Some(diagnostic.code()),
            more => panic!("more than one unmet precondition: {more:?}"),
        },
        _ => None,
    }
}

/// Apply one document: the file holds the plan's bytes, the document is
/// written and durable, the resulting revision is the new tree's, and the
/// listing is as before but for the coordination file.
#[test]
fn apply_one_document() {
    let tree = case_tree(P);
    let before = listing(tree.path());
    let operations = case_operations(P);
    let proposal = preview(tree.path(), &operations);
    let outcome = write(tree.path(), &operations);
    let written = applied(&outcome);
    assert_eq!(
        bits(&written.proposal),
        [("src/app/math.vib".to_owned(), true, true)]
    );
    let expected = proposal
        .overlay
        .get("src/app/math.vib")
        .cloned()
        .flatten()
        .expect("new bytes");
    assert_eq!(
        std::fs::read(tree.join("src/app/math.vib")).expect("bytes"),
        expected
    );
    assert_eq!(written.resulting_revision, revision_now(tree.path()));
    assert!(reserved(tree.path()).is_empty());
    let after = listing(tree.path())
        .into_iter()
        .map(|(path, _)| path)
        .filter(|path| !path.ends_with(".vibra-lock"))
        .collect::<Vec<_>>();
    let before = before.into_iter().map(|(path, _)| path).collect::<Vec<_>>();
    assert_eq!(after, before);
}

/// `ATK-edit-apply-direct-write-carries-report`: the written plan is the
/// preview's, field for field but `written` and `durable`.
#[test]
fn atk_edit_apply_direct_write_carries_report() {
    let tree = case_tree(P);
    let operations = case_operations(P);
    let mut previewed = preview(tree.path(), &operations).plan;
    let outcome = write(tree.path(), &operations);
    let mut written = applied(&outcome).proposal.plan.clone();
    for document in written.documents.iter_mut().chain(&mut previewed.documents) {
        document.written = false;
        document.durable = false;
    }
    assert_eq!(written, previewed);
}

/// The write of two documents in two directories, of two packages, under a
/// hook that records every step: the tree, the outcome, and the steps.
fn two_directories_recorded() -> (TempDir, Outcome, Vec<String>) {
    let tree = case_tree(P);
    let steps = Steps::default();
    let recorded = steps.clone();
    let _hook = hook::install(tree.path(), move |point| {
        recorded.push(step(point));
        Ok(())
    });
    let outcome = write(tree.path(), &two_directories());
    let steps = steps.all();
    (tree, outcome, steps)
}

/// `ATK-edit-apply-several-documents`: two documents in two directories, of
/// two packages, both hold their new bytes, each written and durable, and
/// the resulting revision is the new tree's.
#[test]
fn atk_edit_apply_several_documents() {
    let (tree, outcome, _) = two_directories_recorded();
    let written = applied(&outcome);
    assert_eq!(
        bits(&written.proposal),
        [
            ("money/src/money/cents.vib".to_owned(), true, true),
            ("src/app/math.vib".to_owned(), true, true),
        ]
    );
    assert!(tree.read("money/src/money/cents.vib").contains("200i32"));
    assert!(tree.read("src/app/math.vib").contains("I32.mul"));
    assert_eq!(written.resulting_revision, revision_now(tree.path()));
}

/// `ATK-edit-apply-order-of-operations`: the two documents of
/// [`two_directories_recorded`] are moved in path order; the holds precede
/// the replay, the render precedes the staging, every reserved file is
/// created, written, and flushed before the first move, each move is
/// followed by its identity check and its flush, and the holds are released
/// after the last flush.
#[test]
fn atk_edit_apply_order_of_operations() {
    let (_tree, _, steps) = two_directories_recorded();
    let position = |text: &str| {
        steps
            .iter()
            .position(|step| step.starts_with(text))
            .unwrap_or_else(|| panic!("no step {text}: {steps:#?}"))
    };
    let last = |text: &str| {
        steps
            .iter()
            .rposition(|step| step.starts_with(text))
            .unwrap_or_else(|| panic!("no step {text}"))
    };
    assert!(position("Acquired { mode: Exclusive }") < position("Planned"));
    assert!(position("Planned") < position("Rendered"));
    assert!(position("Rendered") < position("Replay"));
    assert!(last("Replay") < position("Stage("));
    assert!(last("StageFlush") < position("Move"));
    let tail = steps
        .iter()
        .skip(position("Move"))
        .map(String::as_str)
        .collect::<Vec<_>>();
    assert_eq!(
        tail,
        [
            "Move(\"money/src/money/cents.vib\")",
            "Identity(\"money/src/money/cents.vib\")",
            "Flush(\"money/src/money/cents.vib\")",
            "Move(\"src/app/math.vib\")",
            "Identity(\"src/app/math.vib\")",
            "Flush(\"src/app/math.vib\")",
            // The tree read again under the hold after the last move (RE-03).
            "Captured",
            "Released",
        ]
    );
}

/// The write of two documents in two directories on `tree` whose second
/// move fails after the first succeeded.
fn second_move_failed(tree: &TempDir) -> Outcome {
    let _hook = hook::install(tree.path(), |point| match point {
        Point::Move("src/app/math.vib") => Err(failure()),
        _ => Ok(()),
    });
    write(tree.path(), &two_directories())
}

/// `ATK-edit-apply-written-per-document`: a preview writes nothing; the
/// write writes both; a second move that fails after the first leaves the
/// first written and durable, the second not, and the plan not applied.
#[test]
fn atk_edit_apply_written_per_document() {
    let operations = two_directories();
    let tree = case_tree(P);
    let proposal = preview(tree.path(), &operations);
    assert!(
        bits(&proposal)
            .iter()
            .all(|(_, written, durable)| !written && !durable)
    );
    applied(&write(case_tree(P).path(), &operations));
    let outcome = second_move_failed(&tree);
    let Applied::Interrupted(written, _) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    assert_eq!(
        bits(&written.proposal),
        [
            ("money/src/money/cents.vib".to_owned(), true, true),
            ("src/app/math.vib".to_owned(), false, false),
        ]
    );
    assert!(!written.proposal.plan.applied());
}

/// `ATK-edit-apply-move-failed-after-another`: a second move that fails
/// after the first is `@module.ioError` at the second path with the reason,
/// and the result names the revision of the tree as it is, not the staged
/// one.
#[test]
fn atk_edit_apply_move_failed_after_another() {
    let staged = applied(&write(case_tree(P).path(), &two_directories()))
        .resulting_revision
        .clone();
    let tree = case_tree(P);
    let outcome = second_move_failed(&tree);
    let Applied::Interrupted(written, diagnostic) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    assert_eq!(diagnostic.code(), DiagnosticCode::ModuleIoError);
    assert_eq!(diagnostic.source_id(), Some("src/app/math.vib"));
    assert!(diagnostic.message().contains("injected by the test"));
    assert_eq!(written.resulting_revision, revision_now(tree.path()));
    assert_ne!(written.resulting_revision, staged);
    assert!(tree.read("money/src/money/cents.vib").contains("200i32"));
    assert!(!tree.read("src/app/math.vib").contains("I32.mul"));
    assert!(
        reserved(tree.path()).is_empty(),
        "{:?}",
        reserved(tree.path())
    );
}

/// `ATK-edit-apply-second-move-same-directory-failed`: the first document of
/// one directory is durable before the second move, which fails.
#[test]
fn atk_edit_apply_second_move_same_directory_failed() {
    let tree = case_tree(P);
    let original = tree.read("src/app/math.vib");
    let _hook = hook::install(tree.path(), |point| match point {
        Point::Move("src/app/math.vib") => Err(failure()),
        _ => Ok(()),
    });
    let outcome = write(tree.path(), &one_directory());
    let Applied::Interrupted(written, _) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    assert_eq!(
        bits(&written.proposal),
        [
            ("src/app/io.vib".to_owned(), true, true),
            ("src/app/math.vib".to_owned(), false, false),
        ]
    );
    assert!(tree.read("src/app/io.vib").contains("return 1i32"));
    assert_eq!(tree.read("src/app/math.vib"), original);
    assert!(reserved(tree.path()).is_empty());
}

/// `ATK-edit-apply-directory-flush-failed`: a flush that fails after the one
/// move leaves the document written, not durable, every document written,
/// and the staged revision; after the first of two moves, the second is not
/// written and the revision is the tree's.
#[test]
fn atk_edit_apply_directory_flush_failed() {
    let tree = case_tree(P);
    let _hook = hook::install(tree.path(), |point| match point {
        Point::Flush(_) => Err(failure()),
        _ => Ok(()),
    });
    let outcome = write(tree.path(), &case_operations(P));
    let Applied::Interrupted(written, diagnostic) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    assert_eq!(diagnostic.code(), DiagnosticCode::ModuleIoError);
    assert_eq!(diagnostic.source_id(), Some("src/app"));
    assert!(
        diagnostic
            .message()
            .contains("durability is not established")
    );
    assert_eq!(
        bits(&written.proposal),
        [("src/app/math.vib".to_owned(), true, false)]
    );
    assert!(written.proposal.plan.applied());
    assert_eq!(written.resulting_revision, revision_now(tree.path()));

    let tree = case_tree(P);
    let _hook = hook::install(tree.path(), |point| match point {
        Point::Flush("money/src/money/cents.vib") => Err(failure()),
        _ => Ok(()),
    });
    let outcome = write(tree.path(), &two_directories());
    let Applied::Interrupted(written, _) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    assert_eq!(
        bits(&written.proposal),
        [
            ("money/src/money/cents.vib".to_owned(), true, false),
            ("src/app/math.vib".to_owned(), false, false),
        ]
    );
    assert!(!written.proposal.plan.applied());
    assert_eq!(written.resulting_revision, revision_now(tree.path()));
    assert!(reserved(tree.path()).is_empty());
}

/// The plan a kill between two moves ends: a pinned file of the dependency,
/// moved first, and a pinned test helper of the root.
fn between_moves() -> Vec<Operation> {
    decode_operations_operand(
        "[{kind = @replace subject = @gatePure.paths.logName.do \
         text = \"return Str.concat(name \\\".text\\\")\"} \
         {kind = @replace subject = @tests.helpers.label.do text = \"return \\\"labels\\\"\"}]",
    )
    .expect("operations")
}

/// The first document of [`between_moves`] alone.
fn first_move_only() -> Vec<Operation> {
    decode_operations_operand(
        "[{kind = @replace subject = @gatePure.paths.logName.do \
         text = \"return Str.concat(name \\\".text\\\")\"}]",
    )
    .expect("operations")
}

/// The created-module case, whose write creates `src/app/deep/`.
const NESTED: &str = "V2-TOOL-edit-insert-module-nested-directory";

/// Not a row: the body of the child processes the kill rows start. With
/// [`KILL_SEAM`] and [`KILL_TREE`] it writes a plan in the tree, prints
/// [`AT_SEAM`] at the named point while it holds the real locks of the
/// write, and waits there to be ended; without them it does nothing.
#[test]
fn kill_child() {
    let (Ok(seam), Some(tree)) =
        (std::env::var(KILL_SEAM), std::env::var_os(KILL_TREE))
    else {
        return;
    };
    fn second_move(point: &Point<'_>) -> bool {
        matches!(point, Point::Move("tests/helpers.vib"))
    }
    fn first_stage(point: &Point<'_>) -> bool {
        matches!(point, Point::Stage(_))
    }
    let tree = PathBuf::from(tree);
    let (operations, at): (Vec<Operation>, fn(&Point<'_>) -> bool) = match seam.as_str()
    {
        "between-moves" => (between_moves(), second_move),
        "before-the-reserved-file" => (case_operations(NESTED), first_stage),
        other => panic!("no seam {other}"),
    };
    let _hook = hook::install(&tree, move |point| {
        if let Point::CreateDirectory(path) = point {
            println!("{CREATED}{path}");
        }
        if at(point) {
            println!("{AT_SEAM}");
            std::thread::sleep(crate::coordination::DEADLINE);
            // Never ended by the test: end as a kill would, not as a return.
            std::process::abort();
        }
        Ok(())
    });
    let _ = write(&tree, &operations);
    println!("{RETURNED}");
}

/// Runs [`kill_child`] on `tree` at `seam` in a child process and has the
/// operating system end it there ([`crate::support::killed_at`]).
fn killed_at(seam: &str, tree: &Path) -> Option<Vec<String>> {
    crate::support::killed_at(
        "edit_apply::kill_child",
        seam,
        tree,
        crate::coordination::DEADLINE,
        |command| crate::coordination::start_child(command, None),
    )
}
/// How long `run` waits before its command holds the packages of `tree`,
/// with how `run` ended.
fn until_held<T>(tree: &Path, run: impl FnOnce() -> T) -> (std::time::Duration, T) {
    let held = Arc::new(Mutex::new(None));
    let record = Arc::clone(&held);
    let started = std::time::Instant::now();
    let answer = {
        let _hook = hook::install(tree, move |point| {
            if matches!(point, Point::Acquired { .. }) {
                record
                    .lock()
                    .expect("held")
                    .get_or_insert_with(|| started.elapsed());
            }
            Ok(())
        });
        run()
    };
    let waited = held
        .lock()
        .expect("held")
        .expect("the command held the tree");
    (waited, answer)
}

/// The tree of `VOIDS` after a write ended by the operating system after
/// the first of its two moves, while it held both packages, with the
/// identity of the approval and the revision the plan expected; `None`
/// where the kill was not run.
fn killed_between_moves() -> Option<(TempDir, String, Option<String>)> {
    let tree = case_tree(VOIDS);
    let identity = approval_identity(tree.path());
    let planned = revision_now(tree.path());
    killed_at("between-moves", tree.path())?;
    Some((tree, identity, planned))
}

/// `ATK-coordination-dies-with-process`: no lock survives the write of
/// [`killed_between_moves`]: the next check holds the tree at once and
/// names a revision; the next writer holds the tree at once, removes the
/// leftover reserved file, and applies. No file is removed by hand.
#[test]
fn atk_coordination_dies_with_process() {
    let Some((tree, ..)) = killed_between_moves() else {
        return;
    };
    let (waited, capture) = until_held(tree.path(), || {
        WorkspaceCapture::capture(tree.path(), Discovery::Exact)
    });
    assert!(waited < std::time::Duration::from_secs(1), "{waited:?}");
    assert!(capture.revision().is_some());
    let (waited, outcome) =
        until_held(tree.path(), || write(tree.path(), &case_operations(VOIDS)));
    assert!(waited < std::time::Duration::from_secs(1), "{waited:?}");
    applied(&outcome);
    assert!(tree.read("tests/helpers.vib").contains("\"labels\""));
    assert!(reserved(tree.path()).is_empty());
}

/// `ATK-edit-apply-killed-between-moves`: the write of
/// [`killed_between_moves`] issued nothing. A check reads the tree as it
/// is, and names the revision and the diagnostics of that mixed tree; the
/// plan's revision expected is `@tool.stalePlan`; under the approval that
/// pinned the moved document a pinned write is `@project.staleApproval` and
/// an unpinned check states the approval `@stale`; the reserved file stays
/// until a writer applies.
#[test]
fn atk_edit_apply_killed_between_moves() {
    let Some((tree, identity, planned)) = killed_between_moves() else {
        return;
    };
    assert!(
        tree.read("gate-pure/src/gatePure/paths.vib")
            .contains("\".text\"")
    );
    assert!(tree.read("tests/helpers.vib").contains("\"notes\""));
    assert_eq!(reserved(tree.path()), ["tests/.helpers.vib.vibra-publish"]);

    let mixed = case_tree(VOIDS);
    applied(&write(mixed.path(), &first_move_only()));
    let expected = WorkspaceCapture::capture(mixed.path(), Discovery::Exact);
    let capture = WorkspaceCapture::capture(tree.path(), Discovery::Exact);
    assert_eq!(capture.revision(), expected.revision());
    assert_ne!(capture.revision().map(str::to_owned), planned);
    let codes = |capture: &WorkspaceCapture| {
        capture
            .diagnostics()
            .iter()
            .map(vibra_diagnostics::Diagnostic::code)
            .collect::<Vec<_>>()
    };
    assert_eq!(codes(&capture), codes(&expected));

    let stale = write_with(
        tree.path(),
        &case_operations(VOIDS),
        &Expectations {
            revision: planned,
            approval: None,
        },
    );
    assert_eq!(code_of(&stale), Some(DiagnosticCode::ToolStalePlan));
    let refused = write_with(tree.path(), &case_operations(VOIDS), &pinned(&identity));
    assert_eq!(
        code_of(&refused),
        Some(DiagnosticCode::ProjectStaleApproval),
        "{:?}",
        refused.applied
    );
    let state = approval_after(tree.path());
    assert_eq!(
        state.state,
        vibra_workspace::approval::ApprovalStatus::Stale
    );
    assert!(
        state
            .causes
            .iter()
            .any(|cause| cause.subject == "gate-pure/src/gatePure/paths.vib"),
        "{:?}",
        state.causes
    );
    assert_eq!(reserved(tree.path()), ["tests/.helpers.vib.vibra-publish"]);
}

/// `ATK-edit-apply-created-module`: a module two levels down is created with
/// its directory, by a no-replace rename.
#[test]
fn atk_edit_apply_created_module() {
    let case = "V2-TOOL-edit-insert-module-nested-directory";
    let tree = case_tree(case);
    assert!(!tree.join("src/app/deep").exists());
    let steps = Steps::default();
    let recorded = steps.clone();
    let _hook = hook::install(tree.path(), move |point| {
        recorded.push(step(point));
        Ok(())
    });
    let outcome = write(tree.path(), &case_operations(case));
    let written = applied(&outcome);
    assert_eq!(written.proposal.plan.documents[0].change, Change::Created);
    assert!(tree.read("src/app/deep/util.vib").contains("fn helper"));
    assert_eq!(
        steps
            .all()
            .iter()
            .filter(|step| step.starts_with("CreateDirectory"))
            .collect::<Vec<_>>(),
        ["CreateDirectory(\"src/app/deep\")"]
    );
    let capture = WorkspaceCapture::capture(tree.path(), Discovery::Exact);
    assert!(
        capture
            .snapshot()
            .expect("a snapshot")
            .modules()
            .any(|module| module.source_id() == "src/app/deep/util.vib")
    );
}

/// The created-module tree after a write of [`NESTED`] the operating system
/// ended once it had created `src/app/deep/` and before the reserved file:
/// the child created the one directory, it is there and empty, and the check that follows holds the
/// tree at once and names the old revision with no diagnostic. `None` when
/// the row cannot run here.
fn killed_after_the_directory() -> Option<TempDir> {
    let tree = case_tree(NESTED);
    let before = revision_now(tree.path());
    let printed = killed_at("before-the-reserved-file", tree.path())?;
    let created = printed
        .iter()
        .filter_map(|read| read.split_once(CREATED).map(|(_, path)| path))
        .collect::<Vec<_>>();
    assert_eq!(created, ["src/app/deep"], "one creation: {printed:?}");
    let deep = tree.join("src/app/deep");
    assert!(deep.is_dir());
    assert_eq!(std::fs::read_dir(&deep).expect("listing").count(), 0);
    assert!(reserved(tree.path()).is_empty());
    let (waited, capture) = until_held(tree.path(), || {
        WorkspaceCapture::capture(tree.path(), Discovery::Exact)
    });
    assert!(waited < std::time::Duration::from_secs(1), "{waited:?}");
    assert_eq!(capture.revision().map(str::to_owned), before);
    assert!(
        capture.diagnostics().is_empty(),
        "{:?}",
        capture.diagnostics()
    );
    Some(tree)
}

/// `ATK-edit-apply-created-module-directory-exists`: the write ended after it
/// created the directory leaves it empty; the same write again reuses it.
#[test]
fn atk_edit_apply_created_module_directory_exists() {
    let Some(tree) = killed_after_the_directory() else {
        return;
    };
    let steps = Steps::default();
    let recorded = steps.clone();
    let _hook = hook::install(tree.path(), move |point| {
        recorded.push(step(point));
        Ok(())
    });
    applied(&write(tree.path(), &case_operations(NESTED)));
    assert!(
        !steps
            .all()
            .iter()
            .any(|step| step.starts_with("CreateDirectory"))
    );
    assert!(tree.join("src/app/deep/util.vib").is_file());
}

/// `ATK-edit-apply-empty-directory-no-collision`: beside the empty directory
/// the ended write left, a plan creates the module file `deep.vib` and
/// applies, with no `@module.fileDirectoryCollision`.
#[test]
fn atk_edit_apply_empty_directory_no_collision() {
    let Some(tree) = killed_after_the_directory() else {
        return;
    };
    let beside = decode_operations_operand(
        "[{kind: @insert subject: @app.deep text: \"fn other returns r: I32 do return 2i32 endfn\"}]",
    )
    .expect("operations");
    let outcome = write(tree.path(), &beside);
    let written = applied(&outcome);
    assert_eq!(
        bits(&written.proposal),
        [("src/app/deep.vib".to_owned(), true, true)]
    );
    assert!(
        written
            .proposal
            .plan
            .resulting_diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code()
                != DiagnosticCode::ModuleFileDirectoryCollision),
        "{:?}",
        written.proposal.plan.resulting_diagnostics
    );
    assert!(tree.join("src/app/deep").is_dir());
    assert!(tree.read("src/app/deep.vib").contains("fn other"));
}

/// `ATK-edit-apply-new-sibling-in-merged-listing`: a file created in the
/// directory the plan adds to, between the capture and the first move, is
/// seen by the replay of the merged listing.
#[test]
fn atk_edit_apply_new_sibling_in_merged_listing() {
    let case = "V2-TOOL-edit-insert-module-document-created";
    let tree = case_tree(case);
    let sibling = tree.join("src/app/other.vib");
    let _hook = hook::install(tree.path(), move |point| {
        if matches!(point, Point::Rendered) {
            std::fs::write(&sibling, "fn other returns r: I32 do return 1i32 endfn\n")?;
        }
        Ok(())
    });
    let outcome = write(tree.path(), &case_operations(case));
    assert_eq!(code_of(&outcome), Some(DiagnosticCode::ToolStalePlan));
    assert!(!tree.join("src/app/util.vib").exists());
}

/// `ATK-edit-apply-create-no-replace`: a name that appears after the
/// preflight is never overwritten.
#[test]
fn atk_edit_apply_create_no_replace() {
    let case = "V2-TOOL-edit-insert-module-document-created";
    let tree = case_tree(case);
    let arrival = tree.join("src/app/util.vib");
    let _hook = hook::install(tree.path(), move |point| {
        if matches!(point, Point::Move(_)) {
            std::fs::write(&arrival, "arrived")?;
        }
        Ok(())
    });
    let outcome = write(tree.path(), &case_operations(case));
    let Applied::Failed(proposal, diagnostic) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    assert_eq!(diagnostic.code(), DiagnosticCode::ModuleIoError);
    assert!(bits(proposal).iter().all(|(_, written, _)| !written));
    assert_eq!(tree.read("src/app/util.vib"), "arrived");
    assert!(reserved(tree.path()).is_empty());
}

/// `ATK-edit-apply-removed-module`: the file is unlinked, its directory
/// stays.
#[test]
fn atk_edit_apply_removed_module() {
    let case = "V2-TOOL-edit-remove-module-document-removed";
    let tree = case_tree(case);
    let outcome = write(tree.path(), &case_operations(case));
    let written = applied(&outcome);
    let removed = written
        .proposal
        .plan
        .documents
        .iter()
        .find(|document| document.change == Change::Removed)
        .expect("a removed document");
    assert!(removed.written);
    assert!(!tree.join(&removed.path).exists());
    assert!(tree.join("src/app").is_dir());
}

/// `ATK-edit-apply-project-file`: the project file holds the new entry, laid
/// out by the source-preserving formatter.
#[test]
fn atk_edit_apply_project_file() {
    let case = "V2-TOOL-edit-project-effects-insert";
    let tree = case_tree(case);
    let outcome = write(tree.path(), &case_operations(case));
    let written = applied(&outcome);
    assert_eq!(written.proposal.plan.documents[0].path, "project.vibon");
    assert!(tree.read("project.vibon").contains("@std.io.StdoutBytes"));
}

/// `ATK-edit-apply-expect-revision`: an expected revision of another tree is
/// `@tool.stalePlan` with the bytes unchanged.
#[test]
fn atk_edit_apply_expect_revision() {
    let tree = case_tree(P);
    let original = tree.read("src/app/math.vib");
    let outcome = write_with(
        tree.path(),
        &case_operations(P),
        &Expectations {
            revision: Some(format!("sha256:{}", "0".repeat(64))),
            approval: None,
        },
    );
    assert_eq!(code_of(&outcome), Some(DiagnosticCode::ToolStalePlan));
    assert_eq!(tree.read("src/app/math.vib"), original);
}

/// `ATK-edit-apply-same-revision-different-operations`: the expected revision
/// identifies the input, not the operations: a write of other operations
/// than the preview's, expecting the preview's revision, applies.
#[test]
fn atk_edit_apply_same_revision_different_operations() {
    let tree = case_tree(P);
    let revision = revision_now(tree.path());
    let _ = preview(tree.path(), &case_operations(P));
    let outcome = write_with(
        tree.path(),
        &one_directory(),
        &Expectations {
            revision,
            approval: None,
        },
    );
    applied(&outcome);
}

/// A change of `path` between the capture and the first move, `contents`
/// appended or, with `None`, the file created: `@tool.stalePlan` with
/// nothing written. The tree's dependencies are all `@path`, so its
/// captures never read `project-lock.vibon`
/// (`docs/spec/04-programs-and-packages.md`, `project add`): its arrival is no
/// observation, and the rows' lock example does not apply to this tree.
fn replayed_change_is_stale(path: &'static str, contents: Option<&'static str>) {
    let tree = case_tree(P);
    let original = tree.read("src/app/math.vib");
    let target = tree.join(path);
    let _hook = hook::install(tree.path(), move |point| {
        if matches!(point, Point::Rendered) {
            match contents {
                Some(text) => {
                    let mut bytes = std::fs::read(&target)?;
                    bytes.extend_from_slice(text.as_bytes());
                    std::fs::write(&target, bytes)?;
                }
                None => std::fs::write(&target, "{}\n")?,
            }
        }
        Ok(())
    });
    let outcome = write(tree.path(), &case_operations(P));
    assert_eq!(
        code_of(&outcome),
        Some(DiagnosticCode::ToolStalePlan),
        "{path}"
    );
    if path != "src/app/math.vib" {
        assert_eq!(tree.read("src/app/math.vib"), original, "{path}");
    }
    assert!(reserved(tree.path()).is_empty());
}

/// `ATK-edit-apply-stale-document`: a byte change in the edited module.
#[test]
fn atk_edit_apply_stale_document() {
    replayed_change_is_stale("src/app/math.vib", Some("// changed\n"));
}

/// `ATK-edit-apply-unedited-input-changed`: a byte change in a module the
/// plan does not touch.
#[test]
fn atk_edit_apply_unedited_input_changed() {
    replayed_change_is_stale("src/app/model.vib", Some("// changed\n"));
}

/// `ATK-edit-apply-absent-input-appeared`: a file the captures found absent.
#[test]
fn atk_edit_apply_absent_input_appeared() {
    replayed_change_is_stale("src/app/util.vib", None);
}

/// `ATK-edit-apply-observations-replayed`: every observation of both
/// captures is replayed once.
#[test]
fn atk_edit_apply_observations_replayed() {
    let tree = case_tree(P);
    let operations = two_directories();
    let proposal = preview(tree.path(), &operations);
    let steps = Steps::default();
    let recorded = steps.clone();
    let _hook = hook::install(tree.path(), move |point| {
        if matches!(point, Point::Replay(_)) {
            recorded.push(step(point));
        }
        Ok(())
    });
    applied(&write(tree.path(), &operations));
    let replayed = steps.all();
    let mut expected = proposal
        .observations
        .iter()
        .map(|observation| format!("Replay {observation:?}"))
        .collect::<Vec<_>>();
    expected.dedup();
    let mut unique = Vec::new();
    for entry in expected {
        if !unique.contains(&entry) {
            unique.push(entry);
        }
    }
    let lock = |entry: &String| entry.contains(".vibra-lock");
    assert_eq!(
        replayed
            .iter()
            .filter(|entry| !lock(entry))
            .collect::<Vec<_>>(),
        unique
            .iter()
            .filter(|entry| !lock(entry))
            .collect::<Vec<_>>()
    );
}

/// The tree of `P` with `money` undeclared and the root's module no longer
/// calling it, and the plan that adds the dependency again.
fn dependency_undeclared() -> (TempDir, Vec<Operation>) {
    let tree = case_tree(P);
    let project = tree.read("project.vibon").replace(
        "dependencies = [\"money\" = {kind = @path path = \"money\"}]",
        "dependencies = [=]",
    );
    tree.write("project.vibon", &project);
    tree.write(
        "src/app/math.vib",
        "fn one returns r: I32 do return 1i32 endfn\n",
    );
    let operations = decode_operations_operand(
        "[{kind = @insert subject = @\"project.vibon\".dependencies text = \"\\\"money\\\" = {kind = @path path = \\\"money\\\"}\"}]",
    )
    .expect("operations");
    (tree, operations)
}

/// `ATK-edit-apply-dependency-added-applies`: a plan that adds a dependency on
/// an unchanged tree applies, the writer holding the new dependency with
/// the root.
#[test]
fn atk_edit_apply_dependency_added_applies() {
    let (tree, operations) = dependency_undeclared();
    let (outcome, events) =
        vibra_workspace::edit::coordination::record(|| write(tree.path(), &operations));
    applied(&outcome);
    assert!(tree.read("project.vibon").contains("money"));
    // The staged project reads `money`: the writer holds it with the root.
    let money = std::fs::canonicalize(tree.join("money")).expect("canonical");
    assert!(
        events.iter().any(|event| matches!(
            event,
            vibra_workspace::edit::coordination::Event::Acquire(
                packages,
                vibra_workspace::edit::coordination::Mode::Exclusive
            ) if packages.contains(&money)
        )),
        "{events:?}"
    );
}

/// `ATK-edit-apply-overlay-input-changed`: a change in a file only the staged
/// capture read is stale.
#[test]
fn atk_edit_apply_overlay_input_changed() {
    let (tree, operations) = dependency_undeclared();
    let cents = tree.join("money/src/money/cents.vib");
    let _hook = hook::install(tree.path(), move |point| {
        if matches!(point, Point::Rendered) {
            std::fs::write(&cents, "fn cents returns r: I32 do return 1i32 endfn\n")?;
        }
        Ok(())
    });
    let outcome = write(tree.path(), &operations);
    assert_eq!(code_of(&outcome), Some(DiagnosticCode::ToolStalePlan));
    assert!(!tree.read("project.vibon").contains("money"));
}

/// `ATK-edit-apply-two-writers-one-revision`: of two writers planned from one
/// revision exactly one applies.
#[test]
fn atk_edit_apply_two_writers_one_revision() {
    let tree = case_tree(P);
    let expectations = Expectations {
        revision: revision_now(tree.path()),
        approval: None,
    };
    applied(&write_with(tree.path(), &case_operations(P), &expectations));
    let first = tree.read("src/app/math.vib");
    let second = write_with(tree.path(), &one_directory(), &expectations);
    assert_eq!(code_of(&second), Some(DiagnosticCode::ToolStalePlan));
    assert_eq!(tree.read("src/app/math.vib"), first);
}

/// A planner whose plan `alter` changes before the commit.
fn write_altered(
    tree: &Path,
    operations: &[Operation],
    alter: fn(&mut Proposal),
) -> Outcome {
    write_altered_into(tree, operations, &alter, Destinations::Source)
}

/// A planner whose plan `alter` changes before its commit to
/// `destinations`.
fn write_altered_into(
    tree: &Path,
    operations: &[Operation],
    alter: &dyn Fn(&mut Proposal),
    destinations: Destinations,
) -> Outcome {
    let plan = |capture: &WorkspaceCapture| match vibra_workspace::edit::plan(
        capture, operations,
    )
    .expect("operations")
    {
        Planned::Plan(mut proposal) => {
            alter(&mut proposal);
            Planned::Plan(proposal)
        }
        other => other,
    };
    apply::publish_source(&Request {
        workspace: tree,
        discovery: Discovery::Exact,
        expectations: &Expectations::default(),
        destinations,
        fits: &|_| true,
        plan: &plan,
    })
}

/// `proposal` with its one document and its one edit moved to `path`.
fn retarget(proposal: &mut Proposal, path: &str) {
    let bytes = proposal.overlay.values().next().cloned().flatten();
    proposal.overlay.clear();
    proposal.overlay.insert(path.to_owned(), bytes);
    proposal.plan.documents[0].path = path.to_owned();
    proposal.plan.edits[0].path = path.to_owned();
}

/// The short name of the last component of `path`, when the volume keeps
/// one that differs from it.
#[cfg(windows)]
fn short_name(path: &Path) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let output = std::process::Command::new("cmd")
        .raw_arg(format!(
            "/c for %I in (\"{}\") do @echo %~snxI",
            path.display().to_string().trim_start_matches(r"\\?\")
        ))
        .output()
        .ok()?;
    let short = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    let long = path.file_name()?.to_str()?;
    (!short.is_empty() && short != long).then_some(short)
}

/// Short names are a Windows volume's.
#[cfg(not(windows))]
fn short_name(_path: &Path) -> Option<String> {
    None
}

/// `ATK-edit-apply-alias-refused` (03 rule 2): a plan whose path reaches a
/// module through another case of a directory, or a syntax-only file through
/// the short name of its directory, is refused before any reserved file is
/// created, nothing changed. The module rule refuses the case alias of a
/// source write; under the syntax-only destinations of `fmt`, which admit
/// the spelling, the real names refuse both. A volume without such an alias
/// prints `NOT RUN` for it.
#[test]
fn atk_edit_apply_alias_refused() {
    let tree = case_tree(P);
    tree.write("notes-directory/notes.vibon", "{a:   1}\n");
    let before = listing(tree.path());
    let steps = Steps::default();
    let recorded = steps.clone();
    let _hook = hook::install(tree.path(), move |point| {
        recorded.push(step(point));
        Ok(())
    });
    let mut aliases = Vec::new();
    if tree.join("SRC/app/math.vib").is_file() {
        aliases.push(("SRC/app/math.vib".to_owned(), Destinations::Source));
        aliases.push(("SRC/app/math.vib".to_owned(), Destinations::SyntaxOnly));
    } else {
        not_run!("NOT RUN: the volume has no case alias");
    }
    match short_name(&tree.join("notes-directory")) {
        Some(short) => {
            aliases.push((format!("{short}/notes.vibon"), Destinations::SyntaxOnly))
        }
        None => not_run!("NOT RUN: the volume keeps no short name"),
    }
    for (alias, destinations) in aliases {
        let label = format!("{alias} {destinations:?}");
        let outcome = write_altered_into(
            tree.path(),
            &case_operations(P),
            &|proposal| retarget(proposal, &alias),
            destinations,
        );
        assert!(
            matches!(outcome.applied, Applied::Failed(..)),
            "{label}: {:?}",
            outcome.applied
        );
        assert!(
            !steps.all().iter().any(|step| step.starts_with("Stage")),
            "{label}"
        );
        let after = listing(tree.path())
            .into_iter()
            .filter(|(path, _)| !path.ends_with(".vibra-lock"))
            .collect::<Vec<_>>();
        assert!(after == before, "{label}: the tree changed");
    }
}

/// `ATK-edit-apply-fingerprint-mismatch`: an altered fingerprint is refused
/// before any write.
#[test]
fn atk_edit_apply_fingerprint_mismatch() {
    let tree = case_tree(P);
    let original = tree.read("src/app/math.vib");
    let outcome = write_altered(tree.path(), &case_operations(P), |proposal| {
        proposal.plan.edits[0].fingerprint = format!("sha256:{}", "1".repeat(64));
    });
    assert_eq!(code_of(&outcome), Some(DiagnosticCode::ToolStalePlan));
    assert_eq!(tree.read("src/app/math.vib"), original);
}

/// A named change of a proposal.
type Alteration = (&'static str, fn(&mut Proposal));

/// `ATK-edit-apply-dotdot-refused`: a document that leaves the root is
/// refused before the first move, nothing written.
#[test]
fn atk_edit_apply_dotdot_refused() {
    destinations_refused(&[("../x.vib", |proposal| retarget(proposal, "../x.vib"))]);
}

/// `ATK-edit-apply-vendored-refused`: a document under `dep/` is refused
/// before the first move, nothing written.
#[test]
fn atk_edit_apply_vendored_refused() {
    destinations_refused(&[("dep/x/src/x.vib", |proposal| {
        retarget(proposal, "dep/x/src/x.vib")
    })]);
}

/// `ATK-edit-apply-destination-not-a-module`: an approval document, the lock,
/// a file that is no module, a reserved name, and the project file of a
/// held package are each refused before the first move, nothing written.
#[test]
fn atk_edit_apply_destination_not_a_module() {
    destinations_refused(&[
        ("approvals/app.vibon", |proposal| {
            retarget(proposal, "approvals/app.vibon");
        }),
        ("project-lock.vibon", |proposal| {
            retarget(proposal, "project-lock.vibon")
        }),
        ("src/app/notes.txt", |proposal| {
            retarget(proposal, "src/app/notes.txt")
        }),
        ("src/app/.x.vib.vibra-publish", |proposal| {
            retarget(proposal, "src/app/.x.vib.vibra-publish");
        }),
        ("money/project.vibon", |proposal| {
            retarget(proposal, "money/project.vibon");
        }),
    ]);
}

/// Each of `alterations`, a document the destination rule refuses, is
/// refused before the first move, nothing written.
fn destinations_refused(alterations: &[Alteration]) {
    for &(path, alter) in alterations {
        let tree = case_tree(P);
        // The destination exists, so the rule alone refuses it; an approval
        // or a lock the capture cannot read is left absent.
        if [
            "dep/x/src/x.vib",
            "src/app/notes.txt",
            "src/app/.x.vib.vibra-publish",
        ]
        .contains(&path)
        {
            tree.write(path, "{}\n");
        }
        let before = listing(tree.path());
        let steps = Steps::default();
        let recorded = steps.clone();
        let _hook = hook::install(tree.path(), move |point| {
            recorded.push(step(point));
            Ok(())
        });
        let outcome = write_altered(tree.path(), &case_operations(P), alter);
        let refused =
            matches!(outcome.applied, Applied::Failed(..) | Applied::Stale(..));
        if path == "money/project.vibon" {
            // A project file of a held package is a destination: its bytes
            // then differ from the plan's revision, which is stale.
            assert!(refused, "{path}: {:?}", outcome.applied);
        } else {
            assert!(
                matches!(outcome.applied, Applied::Failed(..)),
                "{path}: {:?}",
                outcome.applied
            );
        }
        if path.starts_with("../") {
            // The rule refuses a path that leaves the root before any later
            // step can meet it.
            assert_eq!(
                code_of(&outcome),
                Some(DiagnosticCode::ModulePathEscape),
                "{path}"
            );
        }
        assert!(
            !steps.all().iter().any(|step| step.starts_with("Stage")),
            "{path}"
        );
        let after = listing(tree.path())
            .into_iter()
            .filter(|(path, _)| !path.ends_with(".vibra-lock"))
            .collect::<Vec<_>>();
        assert!(after == before, "{path}: the tree changed");
    }
}

/// `ATK-publish-failure-injected`: a failed write or flush of a reserved
/// file leaves every destination as it was and no reserved file.
#[test]
fn atk_publish_failure_injected() {
    for at in ["StageWrite", "StageFlush"] {
        let tree = case_tree(P);
        let before = listing(tree.path());
        let _hook = hook::install(tree.path(), move |point| {
            if step(point).starts_with(at) {
                return Err(failure());
            }
            Ok(())
        });
        let outcome = write(tree.path(), &two_directories());
        let Applied::Failed(proposal, diagnostic) = &outcome.applied else {
            panic!("{at}: {:?}", outcome.applied);
        };
        assert_eq!(diagnostic.code(), DiagnosticCode::ModuleIoError, "{at}");
        assert!(bits(proposal).iter().all(|(_, written, _)| !written));
        let after = listing(tree.path())
            .into_iter()
            .filter(|(path, _)| !path.ends_with(".vibra-lock"))
            .collect::<Vec<_>>();
        assert!(after == before, "{at}: the tree changed");
    }
}

/// `ATK-publish-preflight-refused` and `ATK-edit-apply-hard-link-refused`: a
/// destination with a second hard link, or read-only, is refused before any
/// reserved file is created.
#[test]
fn atk_publish_preflight_refused() {
    let tree = case_tree(P);
    std::fs::hard_link(tree.join("src/app/math.vib"), tree.join("second.vib"))
        .expect("a hard link");
    let steps = Steps::default();
    let recorded = steps.clone();
    let _hook = hook::install(tree.path(), move |point| {
        recorded.push(step(point));
        Ok(())
    });
    let outcome = write(tree.path(), &case_operations(P));
    assert_eq!(code_of(&outcome), Some(DiagnosticCode::ModuleIoError));
    assert!(matches!(outcome.applied, Applied::Failed(..)));
    assert!(!steps.all().iter().any(|step| step.starts_with("Stage")));
    assert_eq!(
        tree.read("second.vib"),
        tree.read("src/app/math.vib"),
        "both names unchanged"
    );

    let tree = case_tree(P);
    let path = tree.join("src/app/math.vib");
    let original = std::fs::metadata(&path).expect("metadata").permissions();
    let mut permissions = original.clone();
    permissions.set_readonly(true);
    std::fs::set_permissions(&path, permissions).expect("read-only");
    let outcome = write(tree.path(), &case_operations(P));
    std::fs::set_permissions(&path, original).expect("writable");
    match read_only_refuses_a_rename() {
        Ok(()) => {
            assert_eq!(code_of(&outcome), Some(DiagnosticCode::ModuleIoError));
            assert!(reserved(tree.path()).is_empty());
        }
        Err(reason) => not_run!("NOT RUN: {reason}"),
    }
}

/// Whether a read-only destination refuses a rename over it, as the
/// read-only attribute does on Windows, or why it does not here.
#[cfg(windows)]
fn read_only_refuses_a_rename() -> Result<(), String> {
    Ok(())
}

/// Whether a read-only destination refuses a rename over it, or why it does
/// not here: on Linux and macOS the directory's permission decides, not the
/// file's mode bits.
#[cfg(not(windows))]
fn read_only_refuses_a_rename() -> Result<(), String> {
    Err("the read-only attribute is a Windows destination refusal".to_owned())
}

/// `ATK-edit-apply-leftover-reserved-file`: a leftover reserved file with
/// partial bytes is removed and the write completes; a capture reads
/// nothing from it.
#[test]
fn atk_edit_apply_leftover_reserved_file() {
    let tree = case_tree(P);
    let before = revision_now(tree.path());
    tree.write("src/app/.math.vib.vibra-publish", "fn half");
    assert_eq!(revision_now(tree.path()), before);
    let outcome = write(tree.path(), &case_operations(P));
    applied(&outcome);
    assert!(tree.read("src/app/math.vib").contains("I32.mul"));
    assert!(reserved(tree.path()).is_empty());
}

/// `ATK-edit-apply-symlink-refused`: a module that is a link to a file
/// outside the root is refused, and the outside file is unchanged.
#[test]
fn atk_edit_apply_symlink_refused() {
    let tree = case_tree(P);
    let outside = TempDir::new("apply-outside");
    outside.write("math.vib", &tree.read("src/app/math.vib"));
    std::fs::remove_file(tree.join("src/app/math.vib")).expect("removed");
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(
        outside.join("math.vib"),
        tree.join("src/app/math.vib"),
    );
    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_file(
        outside.join("math.vib"),
        tree.join("src/app/math.vib"),
    );
    if let Err(error) = linked {
        not_run!("NOT RUN: no file symbolic link on this host: {error}");
        return;
    }
    let original = outside.read("math.vib");
    let outcome = write(tree.path(), &case_operations(P));
    assert!(
        !matches!(outcome.applied, Applied::Applied(_)),
        "{:?}",
        outcome.applied
    );
    assert_eq!(outside.read("math.vib"), original);

    // The link replaces the module after the plan, before the first move:
    // the commit itself refuses it.
    let tree = case_tree(P);
    let module = tree.join("src/app/math.vib");
    let target = outside.join("math.vib");
    let _hook = hook::install(tree.path(), move |point| {
        if matches!(point, Point::Planned) {
            std::fs::remove_file(&module)?;
            #[cfg(unix)]
            std::os::unix::fs::symlink(&target, &module)?;
            #[cfg(windows)]
            std::os::windows::fs::symlink_file(&target, &module)?;
        }
        Ok(())
    });
    let outcome = write(tree.path(), &case_operations(P));
    assert!(
        matches!(outcome.applied, Applied::Stale(..) | Applied::Failed(..)),
        "{:?}",
        outcome.applied
    );
    assert_eq!(outside.read("math.vib"), original);
    assert!(
        std::fs::symlink_metadata(tree.join("src/app/math.vib"))
            .expect("the link")
            .file_type()
            .is_symlink(),
        "the link is not replaced"
    );
}

/// `ATK-output-bound-applied-edit`: a result whose largest form does not fit
/// writes nothing and creates no reserved file.
#[test]
fn atk_output_bound_applied_edit() {
    let tree = case_tree(P);
    let original = tree.read("src/app/math.vib");
    let steps = Steps::default();
    let recorded = steps.clone();
    let _hook = hook::install(tree.path(), move |point| {
        recorded.push(step(point));
        Ok(())
    });
    let operations = case_operations(P);
    let plan = |capture: &WorkspaceCapture| {
        vibra_workspace::edit::plan(capture, &operations).expect("operations")
    };
    let outcome = apply::publish_source(&Request {
        workspace: tree.path(),
        discovery: Discovery::Exact,
        expectations: &Expectations::default(),
        destinations: Destinations::Source,
        fits: &|_| false,
        plan: &plan,
    });
    assert!(matches!(outcome.applied, Applied::Exhausted(_)));
    assert_eq!(tree.read("src/app/math.vib"), original);
    assert!(!steps.all().iter().any(|step| step.starts_with("Stage")));
}

/// `ATK-output-bound-interrupted-at-boundary`: the worst result the bound is
/// asked about carries every document unwritten and a failure record whose
/// reason is [`apply::REASON_LIMIT`] characters at the plan's longest path;
/// a longer reason is cut to the limit.
#[test]
fn atk_output_bound_interrupted_at_boundary() {
    let tree = case_tree(P);
    let operations = two_directories();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&asked);
    let fits = move |worst: &apply::Worst<'_>| {
        seen.lock().expect("seen").push((
            worst.failure.source_id().map(str::to_owned),
            worst.failure.message().chars().count(),
            bits(worst.proposal),
        ));
        true
    };
    let plan = |capture: &WorkspaceCapture| {
        vibra_workspace::edit::plan(capture, &operations).expect("operations")
    };
    let _hook = hook::install(tree.path(), |point| match point {
        Point::Move("src/app/math.vib") => Err(failure()),
        _ => Ok(()),
    });
    let outcome = apply::publish_source(&Request {
        workspace: tree.path(),
        discovery: Discovery::Exact,
        expectations: &Expectations::default(),
        destinations: Destinations::Source,
        fits: &fits,
        plan: &plan,
    });
    assert!(matches!(outcome.applied, Applied::Interrupted(..)));
    let asked = asked.lock().expect("asked").clone();
    assert_eq!(asked.len(), 1);
    let (path, length, documents) = &asked[0];
    assert_eq!(path.as_deref(), Some("money/src/money/cents.vib"));
    assert_eq!(*length, apply::REASON_LIMIT);
    assert!(
        documents
            .iter()
            .all(|(_, written, durable)| !written && !durable)
    );
    let long = "é".repeat(apply::REASON_LIMIT);
    let cut = apply::cut(long);
    assert!(cut.len() <= apply::REASON_LIMIT);
    assert!(cut.len() > apply::REASON_LIMIT - 2);
}

/// `ATK-edit-apply-with-resulting-error` and `ATK-edit-apply-with-warning`:
/// a plan with a resulting error or warning is written, and a following
/// capture reports the same diagnostics.
#[test]
fn atk_edit_apply_with_resulting_diagnostics() {
    for (case, level) in [
        ("V2-TOOL-edit-replace-resulting-error", Level::Error),
        ("V2-TOOL-edit-replace-resulting-warning", Level::Warning),
    ] {
        let tree = case_tree(case);
        let outcome = write(tree.path(), &case_operations(case));
        let written = applied(&outcome);
        let diagnostics = &written.proposal.plan.resulting_diagnostics;
        let has = |wanted: Level| {
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.level() == wanted)
        };
        assert!(has(level), "{case}: {diagnostics:?}");
        if level == Level::Warning {
            assert!(!has(Level::Error), "{case}: {diagnostics:?}");
        }
        if level == Level::Error {
            assert!(
                diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.code() == DiagnosticCode::TypeMismatch),
                "{case}: {diagnostics:?}"
            );
        }
        assert!(written.proposal.plan.applied());
        assert_eq!(written.resulting_revision, revision_now(tree.path()));
    }
}

/// `ATK-edit-apply-installed-object-checked`: the destination's entry
/// exchanged for another regular file at the seam between the move and the
/// identity check; the check finds it is not the staged object, the write
/// stops, and the plan's facts are emptied. A platform that refuses the
/// exchange while the staged file is open prints `NOT RUN` with its reason.
#[test]
fn atk_edit_apply_installed_object_checked() {
    let tree = case_tree(P);
    let destination = tree.join("src/app/math.vib");
    let other = tree.join("src/app/other.tmp");
    let exchanged: Arc<Mutex<Option<io::Result<()>>>> = Arc::new(Mutex::new(None));
    let seen = Arc::clone(&exchanged);
    let _hook = hook::install(tree.path(), move |point| {
        if matches!(point, Point::Identity(_)) {
            let result = std::fs::write(
                &other,
                "fn exchanged returns r: I32 do return 3i32 endfn\n",
            )
            .and_then(|()| std::fs::rename(&other, &destination));
            *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(result);
        }
        Ok(())
    });
    let outcome = write(tree.path(), &case_operations(P));
    let exchange = exchanged
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .expect("the identity check's seam was reached");
    if let Err(error) = exchange {
        not_run!(
            "NOT RUN: the destination cannot be exchanged while the staged file is open: {error}"
        );
        return;
    }
    let Applied::Interrupted(written, diagnostic) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    assert_eq!(diagnostic.code(), DiagnosticCode::ModuleIoError);
    assert!(
        diagnostic
            .message()
            .contains("does not hold the staged document")
    );
    assert_eq!(
        bits(&written.proposal),
        [("src/app/math.vib".to_owned(), true, true)]
    );
    assert!(written.proposal.plan.postconditions.is_empty());
    assert!(written.proposal.plan.voids.is_empty());
    assert!(!written.proposal.plan.complete);
    assert_eq!(written.resulting_revision, revision_now(tree.path()));
    assert!(tree.read("src/app/math.vib").contains("exchanged"));
}

/// The gate tree with its approval of `@gate`.
const VOIDS: &str = "V2-TOOL-edit-replace-test-voids-approval";

/// The identity of the one approval of `tree`.
fn approval_identity(tree: &Path) -> String {
    let capture = WorkspaceCapture::capture(tree, Discovery::Exact);
    let states =
        vibra_workspace::approval::state(capture.snapshot().expect("snapshot"), None);
    states.first().expect("an approval").identity.clone()
}

/// The state of the approval of `tree` a check decides.
fn approval_after(tree: &Path) -> vibra_workspace::ApprovalState {
    let capture = WorkspaceCapture::capture(tree, Discovery::Exact);
    let check = vibra_workspace::check_snapshot(
        capture.snapshot().expect("snapshot"),
        None,
        &Expectations::default(),
    );
    check.approvals().first().expect("an approval").clone()
}

fn pinned(identity: &str) -> Expectations {
    Expectations {
        revision: None,
        approval: Some(identity.to_owned()),
    }
}

/// `ATK-edit-apply-pinned-approval-denied`: an edit that voids the pinned
/// approval is refused, related to the voided file, with nothing written.
#[test]
fn atk_edit_apply_pinned_approval_denied() {
    let tree = case_tree(VOIDS);
    let before = listing(tree.path());
    let identity = approval_identity(tree.path());
    let outcome = write_with(tree.path(), &case_operations(VOIDS), &pinned(&identity));
    let Applied::Denied(_, diagnostic) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    assert_eq!(diagnostic.code(), DiagnosticCode::ToolActionDenied);
    assert!(
        diagnostic
            .related()
            .iter()
            .any(
                |related| related.source_id.as_deref() == Some("tests/helpers.vib")
                    && related.span.start() == 0
            ),
        "{diagnostic:?}"
    );
    let after = listing(tree.path())
        .into_iter()
        .filter(|(path, _)| !path.ends_with(".vibra-lock"))
        .collect::<Vec<_>>();
    assert!(after == before, "nothing written");
}

/// `ATK-edit-apply-unpinned-approval-voided`: the edit of
/// [`atk_edit_apply_pinned_approval_denied`] with no pin applies, its voids
/// name the approval with the `@file` cause, and a check states the
/// approval `@stale` with that cause.
#[test]
fn atk_edit_apply_unpinned_approval_voided() {
    let tree = case_tree(VOIDS);
    let identity = approval_identity(tree.path());
    let outcome = write(tree.path(), &case_operations(VOIDS));
    let written = applied(&outcome);
    let voids = &written.proposal.plan.voids;
    assert_eq!(voids.len(), 1, "{voids:?}");
    assert_eq!(voids[0].identity, identity);
    assert_eq!(
        voids[0]
            .causes
            .iter()
            .map(|cause| (cause.kind, cause.subject.as_str()))
            .collect::<Vec<_>>(),
        [(
            vibra_workspace::approval::CauseKind::File,
            "tests/helpers.vib"
        )]
    );
    let state = approval_after(tree.path());
    assert_eq!(
        state.state,
        vibra_workspace::approval::ApprovalStatus::Stale
    );
    assert_eq!(state.causes, voids[0].causes);
}

/// `ATK-edit-apply-pin-missing-refused`: a pin no approval has is
/// `@project.staleApproval` before anything else.
#[test]
fn atk_edit_apply_pin_missing_refused() {
    let tree = case_tree(VOIDS);
    let missing = pinned(&format!("sha256:{}", "0".repeat(64)));
    let outcome = write_with(tree.path(), &case_operations(VOIDS), &missing);
    // Refused before the plan, the one unmet precondition (RI-08).
    let Applied::Unmet(unmet) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    assert_eq!(
        unmet.iter().map(|unmet| unmet.code()).collect::<Vec<_>>(),
        [DiagnosticCode::ProjectStaleApproval]
    );
}

/// `tests/main.vib` of the tree of `VOIDS` with a line added by hand, which
/// leaves its approval stale.
fn main_changed_by_hand(tree: &TempDir) -> String {
    format!("{}\n// changed by hand\n", tree.read("tests/main.vib"))
}

/// The tree of `VOIDS` and the identity of its approval, which the hand
/// change of [`main_changed_by_hand`] then left stale.
fn approval_stale_by_hand() -> (TempDir, String) {
    let tree = case_tree(VOIDS);
    let identity = approval_identity(tree.path());
    tree.write("tests/main.vib", &main_changed_by_hand(&tree));
    (tree, identity)
}

/// `ATK-edit-apply-pin-changed-after-preview`: a pin whose approval's file
/// changes once the write holds the tree is `@project.staleApproval`.
#[test]
fn atk_edit_apply_pin_changed_after_preview() {
    let tree = case_tree(VOIDS);
    let identity = approval_identity(tree.path());
    let changed = main_changed_by_hand(&tree);
    let target = tree.join("tests/main.vib");
    {
        let target = target.clone();
        let changed = changed.clone();
        let _hook = hook::install(tree.path(), move |point| {
            if matches!(point, Point::Acquired { .. }) {
                std::fs::write(&target, &changed)?;
            }
            Ok(())
        });
        let outcome =
            write_with(tree.path(), &case_operations(VOIDS), &pinned(&identity));
        assert_eq!(
            code_of(&outcome),
            Some(DiagnosticCode::ProjectStaleApproval),
            "{:?}",
            outcome.applied
        );
    }
    assert_eq!(tree.read("tests/main.vib"), changed);
}

/// `ATK-edit-apply-pin-stale-refused`: a pin stale in the pre-state is
/// `@project.staleApproval` with nothing written.
#[test]
fn atk_edit_apply_pin_stale_refused() {
    let (tree, identity) = approval_stale_by_hand();
    let outcome = write_with(tree.path(), &case_operations(VOIDS), &pinned(&identity));
    assert_eq!(
        code_of(&outcome),
        Some(DiagnosticCode::ProjectStaleApproval)
    );
    assert!(tree.read("tests/helpers.vib").contains("\"notes\""));
}

/// `ATK-edit-apply-stale-approval-stated`: with no pin, a write on a tree
/// whose approval is stale applies, states the approval `@stale`, and
/// raises nothing.
#[test]
fn atk_edit_apply_stale_approval_stated() {
    let (tree, _) = approval_stale_by_hand();
    let outcome = write(tree.path(), &case_operations(VOIDS));
    let written = applied(&outcome);
    // The outcome states the tree the write read (RE-15), where the approval
    // is stale; a check of the tree after states it stale too.
    let state = outcome.approvals.first().expect("the approval is stated");
    assert_eq!(
        state.state,
        vibra_workspace::approval::ApprovalStatus::Stale
    );
    assert_eq!(
        approval_after(tree.path()).state,
        vibra_workspace::approval::ApprovalStatus::Stale
    );
    assert!(
        written
            .proposal
            .plan
            .resulting_diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code() != DiagnosticCode::ProjectStaleApproval)
    );
}

/// `ATK-edit-apply-incomplete-capture-pinned-refused` and
/// `ATK-edit-apply-project-record-restored`: a plan whose staged capture
/// fails is refused under a pin, related to the capture fault; without the
/// pin it applies with its facts unavailable and voids the approval with
/// the `@file project.vibon` cause; the record restored from the
/// marker-only capture applies again.
#[test]
fn atk_edit_apply_incomplete_capture() {
    let tree = case_tree(VOIDS);
    let original = tree.read("project.vibon");
    let identity = approval_identity(tree.path());
    let broken = decode_operations_operand(
        "[{kind = @replace subject = @\"project.vibon\".package.name text = \"1u8\"}]",
    )
    .expect("operations");
    let outcome = write_with(tree.path(), &broken, &pinned(&identity));
    let Applied::Denied(_, diagnostic) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    assert_eq!(diagnostic.code(), DiagnosticCode::ToolActionDenied);
    assert!(!diagnostic.related().is_empty(), "{diagnostic:?}");
    assert_eq!(tree.read("project.vibon"), original);

    let outcome = write(tree.path(), &broken);
    let written = applied(&outcome);
    assert!(!written.proposal.plan.complete);
    assert!(written.proposal.plan.postconditions.is_empty());
    assert_eq!(
        written
            .proposal
            .plan
            .voids
            .iter()
            .flat_map(|voided| voided.causes.iter().map(|cause| cause.subject.as_str()))
            .collect::<Vec<_>>(),
        ["project.vibon"]
    );
    let capture = WorkspaceCapture::capture(tree.path(), Discovery::Exact);
    assert!(capture.snapshot().is_none());
    assert!(!capture.diagnostics().is_empty());

    let restore = decode_operations_operand(&format!(
        "[{{kind = @replace subject = @\"project.vibon\" text = {}}}]",
        vibon_string(&original)
    ))
    .expect("operations");
    let outcome = write(tree.path(), &restore);
    let written = applied(&outcome);
    assert!(written.proposal.plan.applied());
    assert_eq!(written.resulting_revision, revision_now(tree.path()));
    assert_eq!(tree.read("project.vibon"), original);
}
/// `text` as one canonical VIBON string.
fn vibon_string(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n");
    format!("\"{escaped}\"")
}

// Step 26 (a), RE-03: the tree read again after the last move
// (`docs/roadmap/v0.0.2/m3/evidence/fix-edits.md`).

/// The hook points of the one document of tree P's plan at which another
/// program changes the tree after the replay: before the reserved file is
/// created, and before the move.
const AFTER_THE_REPLAY: [&str; 2] =
    ["Stage(\"src/app/math.vib\")", "Move(\"src/app/math.vib\")"];

/// Writes tree P's plan while `change` runs once at the hook point `at`.
fn write_changed_at(
    tree: &TempDir,
    at: &'static str,
    change: impl Fn() -> io::Result<()> + Send + Sync + 'static,
) -> Outcome {
    let once = std::sync::atomic::AtomicBool::new(false);
    let _hook = hook::install(tree.path(), move |point| {
        if step(point) == at && !once.swap(true, std::sync::atomic::Ordering::SeqCst) {
            change()?;
        }
        Ok(())
    });
    write(tree.path(), &case_operations(P))
}

/// The answer of a write whose tree, read again after its last move, is not
/// the plan's result: `@tool.stalePlan` naming the revision `check` names,
/// every document written and durable as the moves left it, the plan marked
/// as describing the plan (`complete: false`), and the tree's revision.
fn assert_not_the_result(outcome: &Outcome, tree: &Path, at: &str) {
    let Applied::Interrupted(written, diagnostic) = &outcome.applied else {
        panic!("{at}: {:?}", outcome.applied);
    };
    assert_eq!(diagnostic.code(), DiagnosticCode::ToolStalePlan, "{at}");
    let plan = &written.proposal.plan;
    assert!(
        plan.documents
            .iter()
            .all(|document| document.written && document.durable),
        "{at}"
    );
    assert!(plan.applied(), "{at}");
    assert!(!plan.complete, "{at}");
    assert!(plan.postconditions.is_empty(), "{at}");
    let named = revision_now(tree);
    assert_eq!(written.resulting_revision, named, "{at}");
    // A tree whose capture fails (a directory link in a source root) has no
    // revision, and none is named (RI-02): the plan's result's alone.
    let stated = match &named {
        Some(named) => {
            assert!(
                diagnostic.message().contains(named.as_str()),
                "{at}: {diagnostic:?}"
            );
            2
        }
        None => 1,
    };
    assert_eq!(
        diagnostic.message().matches("sha256:").count(),
        stated,
        "{at}: every revision that exists is named: {diagnostic:?}"
    );
}

/// `ATK-fix-edit-junction-after-the-replay` (RE-03, the review's first
/// change): the source root is moved and a directory link to a copy
/// outside the tree takes its name after the replay, before the reserved
/// file is created and before the move; the write answers that the tree is
/// not its result.
#[test]
fn atk_fix_edit_junction_after_the_replay() {
    for at in AFTER_THE_REPLAY {
        let tree = case_tree(P);
        let outside = TempDir::new("fix-edit-outside");
        copy_directory(&tree.join("src/app"), outside.path());
        let before = listing(outside.path());
        let (app, moved, target) = (
            tree.join("src/app"),
            tree.join("src/app-real"),
            outside.path().to_path_buf(),
        );
        // Another program's exchange; the system may refuse to rename a
        // directory the writer holds open (Windows at the move).
        let exchanged = Arc::new(Mutex::new(None::<io::Result<()>>));
        let record = Arc::clone(&exchanged);
        let outcome = write_changed_at(&tree, at, move || {
            let result = std::fs::rename(&app, &moved);
            if result.is_ok() {
                crate::support::link_directory(&target, &app);
            }
            *record.lock().unwrap_or_else(PoisonError::into_inner) = Some(result);
            Ok(())
        });
        let exchanged = exchanged
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .expect("the hook ran");
        match exchanged {
            Ok(()) => assert_not_the_result(&outcome, tree.path(), at),
            Err(error) => {
                not_run!(
                    "NOT RUN atk_fix_edit_junction_after_the_replay at {at}: the system \
                     refused the rename of the directory the writer holds: {error}"
                );
                let Applied::Applied(written) = &outcome.applied else {
                    panic!("{at}: {:?}", outcome.applied);
                };
                assert_eq!(written.resulting_revision, revision_now(tree.path()));
            }
        }
        assert_eq!(
            listing(outside.path()),
            before,
            "{at}: nothing lands outside"
        );
    }
}

/// `ATK-fix-edit-unedited-module-after-the-replay` (RE-03, the review's
/// second change): another program rewrites the unedited module
/// `src/app/model.vib` after the replay; the write answers that the tree is
/// not its result.
#[test]
fn atk_fix_edit_unedited_module_after_the_replay() {
    for at in AFTER_THE_REPLAY {
        let tree = case_tree(P);
        let model = tree.join("src/app/model.vib");
        let outcome = write_changed_at(&tree, at, move || {
            let mut bytes = std::fs::read(&model)?;
            bytes.extend_from_slice(b"// changed by another program\n");
            std::fs::write(&model, bytes)
        });
        assert_not_the_result(&outcome, tree.path(), at);
    }
}

/// `ATK-fix-edit-destination-rewritten-is-the-limit` (RE-03, the review's
/// third change): another program rewrites the destination itself after
/// the replay; the move replaces its bytes and the tree read again is the
/// plan's result, so the write is applied with the revision `check` names.
/// Closing this interval needs a compare-and-exchange the platforms do not
/// give: it is the limit the architecture states for a write behind the
/// tool.
#[test]
fn atk_fix_edit_destination_rewritten_is_the_limit() {
    for at in AFTER_THE_REPLAY {
        let tree = case_tree(P);
        let math = tree.join("src/app/math.vib");
        let outcome = write_changed_at(&tree, at, move || {
            std::fs::write(&math, "fn other returns r: I32 do return 7i32 endfn\n")
        });
        let Applied::Applied(written) = &outcome.applied else {
            panic!("{at}: {:?}", outcome.applied);
        };
        assert_eq!(
            written.resulting_revision,
            revision_now(tree.path()),
            "{at}"
        );
    }
}
