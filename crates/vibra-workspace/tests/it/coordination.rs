//! The coordination of commands over a package set (M3 step 19):
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q56, and invariant I30.
//!
//! Two commands are emulated by two handles of one process: a lock taken
//! through one handle conflicts with a lock asked through another on every
//! platform, so a test holds a package with [`coordination::acquire`] or
//! pauses a command in a hook and runs a second one meanwhile.
//!
//! No test waits without a bound: each runs on its own thread and fails
//! after [`DEADLINE`] naming what it waited for, each command started from a
//! hook does the same, and each hook starts its command once. The two tests
//! that pause a `run` or a `test` at its first effect bound each wait by
//! [`budget`] of the same command run alone, since those waits do that
//! command's work.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use vibra_diagnostics::DiagnosticCode;
use vibra_workspace::edit::apply::Applied;
use vibra_workspace::edit::coordination::{
    self, COORDINATION, Event, Mode, hook, hook::Point,
};
use vibra_workspace::{Discovery, WorkspaceCapture};

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use vibra_host::driver::{
    Acquire, Action, Completion, Driver, DriverIdentity, Gate, Resolved, ResourceId,
};
use vibra_host::recipe::Provider;
use vibra_host::world::{HostWorld, WorldDriver, decode_world};
use vibra_workspace::edit::operations::decode_operations_operand;
use vibra_workspace::edit::plan::Operation;
use vibra_workspace::run::{Launch, RunOutcome, run_target, run_target_on};
use vibra_workspace::{Expectations, MemoryBudget, run_tests};

use crate::edit_apply::{P, case_operations, case_tree, revision_now, write};

/// Writes a `NOT RUN` line to the process's standard error, past the test
/// harness's capture, so that the line is in the log of a passing run too.
macro_rules! not_run {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}

/// The canonical path of `path`, as a command names its packages.
fn canonical(path: &Path) -> std::path::PathBuf {
    std::fs::canonicalize(path).expect("canonical")
}

fn codes(capture: &WorkspaceCapture) -> Vec<DiagnosticCode> {
    capture
        .diagnostics()
        .iter()
        .map(vibra_diagnostics::Diagnostic::code)
        .collect()
}

/// The longest a test, or a command a test started on another thread, may
/// take. A command that meets a held lock gives up after two seconds and a
/// little, so a run past this bound waits on something that never comes.
pub(crate) const DEADLINE: Duration = Duration::from_secs(30);

/// Runs `work` on its own thread and returns its answer, or fails the test
/// naming `what` once [`DEADLINE`] passes without one, or when `work` failed.
pub(crate) fn bounded<T: Send + 'static>(
    what: &str,
    work: impl FnOnce() -> T + Send + 'static,
) -> T {
    bounded_as(what, what, DEADLINE, work)
}

/// [`bounded`], with the thread that runs `work` named `name`, failing
/// once `limit` passes.
fn bounded_as<T: Send + 'static>(
    name: &str,
    what: &str,
    limit: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> T {
    let (answer, answered) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            let _ = answer.send(work());
        })
        .expect("a thread");
    match answered.recv_timeout(limit) {
        Ok(found) => found,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            panic!("waited {limit:?} for {what}, which did not finish")
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            panic!("{what} failed")
        }
    }
}

/// The guard of the child starts of these tests: [`start_child`] holds it
/// while it starts a child, and a test that asserts a lock it released is
/// free holds it for as long as the assertion depends on it.
static STARTING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// [`STARTING`], held: no child process of these tests is being started
/// while it lives. On Linux and macOS a child holds a copy of every
/// descriptor of its parent from its creation until it executes its
/// program, `O_CLOEXEC` or not, and with that copy the `flock(2)` lock of
/// the descriptor's open file description.
pub(crate) struct NoChildStarting {
    _held: std::sync::MutexGuard<'static, ()>,
}

impl NoChildStarting {
    /// Waits until no child is being started, then holds the guard.
    pub(crate) fn hold() -> Self {
        Self {
            _held: STARTING
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        }
    }
}

/// Starts `command`, holding [`NoChildStarting`] until `spawn` returns, which
/// on Linux and macOS is once the child has executed its program or failed
/// to; a caller that holds the guard passes it as `held`.
pub(crate) fn start_child(
    command: &mut std::process::Command,
    held: Option<&NoChildStarting>,
) -> std::io::Result<std::process::Child> {
    let _starting = held.is_none().then(NoChildStarting::hold);
    command.spawn()
}

/// `ATK-coordination-writer-blocked-by-reader`: a writer meets a package
/// held shared, waits at most two seconds and a little, is `@project.busy`
/// with nothing written, and applies once the reader released.
#[test]
fn atk_coordination_writer_blocked_by_reader() {
    bounded("a writer blocked by a reader", writer_blocked_by_reader);
}

fn writer_blocked_by_reader() {
    let tree = case_tree(P);
    tree.write(COORDINATION, "");
    let original = tree.read("src/app/math.vib");
    let root = canonical(tree.path());
    let reader =
        coordination::acquire(&root, std::slice::from_ref(&root), Mode::Shared)
            .expect("held");
    let started = Instant::now();
    let outcome = write(tree.path(), &case_operations(P));
    let waited = started.elapsed();
    let Applied::Blocked(diagnostics) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    assert_eq!(diagnostics[0].code(), DiagnosticCode::ProjectBusy);
    assert!(waited < Duration::from_secs(5), "{waited:?}");
    assert_eq!(tree.read("src/app/math.vib"), original);
    reader.release();
    assert!(matches!(
        write(tree.path(), &case_operations(P)).applied,
        Applied::Applied(_)
    ));
}

/// `ATK-coordination-reader-blocked-by-writer-busy`: a reader meets a package
/// held exclusively and is `@project.busy` with no revision; after the
/// writer, it reads the tree.
#[test]
fn atk_coordination_reader_blocked_by_writer_busy() {
    bounded("a reader blocked by a writer", reader_blocked_by_writer);
}

fn reader_blocked_by_writer() {
    let tree = case_tree(P);
    let root = canonical(tree.path());
    let writer =
        coordination::acquire(&root, std::slice::from_ref(&root), Mode::Exclusive)
            .expect("held");
    let capture = WorkspaceCapture::capture(tree.path(), Discovery::Exact);
    assert_eq!(codes(&capture), [DiagnosticCode::ProjectBusy]);
    assert_eq!(capture.revision(), None);
    assert!(capture.snapshot().is_none());
    writer.release();
    assert!(revision_now(tree.path()).is_some());
}

/// `ATK-coordination-reader-holds-across-capture`: a reader paused inside its
/// capture holds both packages, so a writer over both is busy and writes
/// nothing.
#[test]
fn atk_coordination_reader_holds_across_capture() {
    bounded(
        "a reader paused inside its capture",
        reader_holds_across_capture,
    );
}

fn reader_holds_across_capture() {
    let tree = case_tree(P);
    tree.write(COORDINATION, "");
    let original = tree.read("src/app/math.vib");
    let path = tree.path().to_path_buf();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(None));
    let record = std::sync::Arc::clone(&seen);
    {
        let once = AtomicBool::new(false);
        let _hook = hook::install(tree.path(), move |point| {
            if matches!(point, Point::Acquired { mode: Mode::Shared })
                && !once.swap(true, Ordering::SeqCst)
            {
                let path = path.clone();
                let outcome =
                    bounded("the writer beside the paused reader", move || {
                        write(&path, &case_operations(P)).applied
                    });
                *record.lock().expect("seen") =
                    Some(matches!(outcome, Applied::Blocked(_)));
            }
            Ok(())
        });
        let _ = revision_now(tree.path());
    }
    assert_eq!(*seen.lock().expect("seen"), Some(true));
    assert_eq!(tree.read("src/app/math.vib"), original);
}

/// `ATK-coordination-dependency-root`: a writer paused between its moves
/// holds the dependency, so a capture of the dependency's own root is busy.
#[test]
fn atk_coordination_dependency_root() {
    bounded("a writer paused between its moves", dependency_root);
}

fn dependency_root() {
    let tree = case_tree(P);
    let money = canonical(&tree.join("money"));
    let busy = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let found = std::sync::Arc::clone(&busy);
    let _hook = hook::install(tree.path(), move |point| {
        if matches!(point, Point::Move(_)) {
            let money = money.clone();
            let codes = bounded("the reader beside the paused writer", move || {
                codes(&WorkspaceCapture::capture(&money, Discovery::Exact))
            });
            found.lock().expect("busy").push(codes);
        }
        Ok(())
    });
    assert!(matches!(
        write(tree.path(), &case_operations(P)).applied,
        Applied::Applied(_)
    ));
    let busy = busy.lock().expect("busy").clone();
    assert_eq!(busy, [vec![DiagnosticCode::ProjectBusy]]);
}

/// `ATK-coordination-dependency-writer-after-validation`: a writer on the
/// dependency's own root, while the parent writer holds the whole set, is
/// busy although the parent moves no file there; after the parent, it
/// applies.
#[test]
fn atk_coordination_dependency_writer_after_validation() {
    bounded(
        "a dependency's writer beside the parent's",
        dependency_writer_after_validation,
    );
}

fn dependency_writer_after_validation() {
    let tree = case_tree(P);
    let money = tree.join("money");
    let operations = vibra_workspace::edit::operations::decode_operations_operand(
        "[{kind = @replace subject = @money.cents.cents.do text = \"return 300i32\"}]",
    )
    .expect("operations");
    let busy = std::sync::Arc::new(std::sync::Mutex::new(None));
    let found = std::sync::Arc::clone(&busy);
    {
        let money = money.clone();
        let operations = operations.clone();
        let once = AtomicBool::new(false);
        let _hook = hook::install(tree.path(), move |point| {
            if matches!(point, Point::Planned) && !once.swap(true, Ordering::SeqCst) {
                let money = money.clone();
                let operations = operations.clone();
                let outcome = bounded("the dependency's writer", move || {
                    write(&money, &operations).applied
                });
                *found.lock().expect("busy") =
                    Some(matches!(outcome, Applied::Blocked(_)));
            }
            Ok(())
        });
        assert!(matches!(
            write(tree.path(), &case_operations(P)).applied,
            Applied::Applied(_)
        ));
    }
    assert_eq!(*busy.lock().expect("busy"), Some(true));
    assert!(!tree.read("money/src/money/cents.vib").contains("300i32"));
    assert!(matches!(
        write(&money, &operations).applied,
        Applied::Applied(_)
    ));
    assert!(tree.read("money/src/money/cents.vib").contains("300i32"));
}

/// A package with no coordination file, read once.
fn read_once() -> crate::support::TempDir {
    let tree = case_tree(P);
    let _ = revision_now(tree.path());
    tree
}

/// `ATK-coordination-reader-writes-nothing`: a reader creates no
/// coordination file.
#[test]
fn atk_coordination_reader_writes_nothing() {
    bounded("a reader of a package with no coordination file", || {
        let tree = read_once();
        assert!(
            !tree.join(COORDINATION).exists(),
            "a reader creates nothing"
        );
    });
}

/// `ATK-coordination-file-permanent`: a writer creates the coordination file
/// once, empty, and no later command removes it.
#[test]
fn atk_coordination_file_permanent() {
    bounded("the permanent coordination file", file_permanent);
}

fn file_permanent() {
    let tree = read_once();
    assert!(matches!(
        write(tree.path(), &case_operations(P)).applied,
        Applied::Applied(_)
    ));
    assert_eq!(std::fs::read(tree.join(COORDINATION)).expect("file"), b"");
    let removal = vibra_workspace::edit::operations::decode_operations_operand(
        "[{kind = @remove subject = @app.model}]",
    )
    .expect("operations");
    let _ = write(tree.path(), &removal);
    let _ = revision_now(tree.path());
    assert!(tree.join(COORDINATION).is_file());
}

/// `ATK-coordination-lock-not-regular-refused`: a coordination file that is a
/// directory or has two links is `@project.ioError` at the file before any
/// read, and nothing is locked.
#[test]
fn atk_coordination_lock_not_regular_refused() {
    bounded(
        "a coordination file that is not regular",
        lock_not_regular_refused,
    );
}

fn lock_not_regular_refused() {
    let tree = case_tree(P);
    std::fs::create_dir(tree.join(COORDINATION)).expect("a directory");
    let capture = WorkspaceCapture::capture(tree.path(), Discovery::Exact);
    assert_eq!(codes(&capture), [DiagnosticCode::ProjectIoError]);
    assert_eq!(capture.diagnostics()[0].source_id(), Some(COORDINATION));
    assert!(capture.snapshot().is_none());

    let tree = case_tree(P);
    tree.write(COORDINATION, "");
    std::fs::hard_link(tree.join(COORDINATION), tree.join("second")).expect("a link");
    let capture = WorkspaceCapture::capture(tree.path(), Discovery::Exact);
    assert_eq!(codes(&capture), [DiagnosticCode::ProjectIoError]);
    assert!(matches!(
        write(tree.path(), &case_operations(P)).applied,
        Applied::Blocked(_)
    ));
}

/// `ATK-coordination-lock-identity`: a coordination file replaced between
/// the open and the lock, or between the lock and the identity check, is
/// tried again on the new file, so once the writer holds the package a
/// second writer's lock on the file under the name is busy; with the file
/// removed, a writer creates it. Where an open handle keeps its name, as on
/// Windows, the replacement is refused and the position prints `NOT RUN`.
#[test]
fn atk_coordination_lock_identity() {
    bounded("a replaced coordination file", lock_identity);
}

fn lock_identity() {
    for at in ["Opened", "Locked"] {
        let tree = case_tree(P);
        tree.write(COORDINATION, "");
        let file = tree.join(COORDINATION);
        let root = canonical(tree.path());
        let replaced = std::sync::Arc::new(std::sync::Mutex::new(None));
        let probed = std::sync::Arc::new(std::sync::Mutex::new(None));
        let (replacement, probe) = (
            std::sync::Arc::clone(&replaced),
            std::sync::Arc::clone(&probed),
        );
        let (once, probe_once) = (AtomicBool::new(false), AtomicBool::new(false));
        let _hook = hook::install(tree.path(), move |point| {
            if format!("{point:?}") == at && !once.swap(true, Ordering::SeqCst) {
                let staged = file.with_extension("new");
                std::fs::write(&staged, "")?;
                let renamed = std::fs::rename(&staged, &file);
                *replacement.lock().expect("replaced") = Some(renamed.is_ok());
                if renamed.is_err() {
                    std::fs::remove_file(&staged)?;
                }
            }
            if matches!(
                point,
                Point::Acquired {
                    mode: Mode::Exclusive
                }
            ) && !probe_once.swap(true, Ordering::SeqCst)
            {
                let root = root.clone();
                let second = bounded("a second writer's lock", move || {
                    coordination::acquire(
                        &root,
                        std::slice::from_ref(&root),
                        Mode::Exclusive,
                    )
                    .map(coordination::Hold::release)
                    .is_ok()
                });
                *probe.lock().expect("probed") = Some(second);
            }
            Ok(())
        });
        let outcome = write(tree.path(), &case_operations(P));
        assert!(
            matches!(outcome.applied, Applied::Applied(_)),
            "{at}: {:?}",
            outcome.applied
        );
        match *replaced.lock().expect("replaced") {
            Some(true) => assert_eq!(
                *probed.lock().expect("probed"),
                Some(false),
                "{at}: the writer holds the file under the name"
            ),
            Some(false) => not_run!(
                "NOT RUN: {at}: an open handle keeps its name here, so the coordination file cannot be replaced under it"
            ),
            None => panic!("{at}: the hook was not reached"),
        }
    }
    let tree = case_tree(P);
    assert!(matches!(
        write(tree.path(), &case_operations(P)).applied,
        Applied::Applied(_)
    ));
    std::fs::remove_file(tree.join(COORDINATION)).expect("removed");
    assert!(revision_now(tree.path()).is_some());
    assert!(!tree.join(COORDINATION).exists());
}

/// `ATK-coordination-concurrent-first-creation`: two writers on a package
/// with no coordination file, started together: one file exists, and each
/// applies or is busy.
#[test]
fn atk_coordination_concurrent_first_creation() {
    bounded("two first writers", concurrent_first_creation);
}

fn concurrent_first_creation() {
    // Another writer creates the file between this writer's open, which
    // found none, and its creation: the creation meets the file, and the
    // writer locks it and applies.
    let tree = case_tree(P);
    let file = tree.join(COORDINATION);
    let once = AtomicBool::new(false);
    {
        let _hook = hook::install(tree.path(), move |point| {
            if matches!(point, Point::Creating) && !once.swap(true, Ordering::SeqCst) {
                std::fs::write(&file, "")?;
            }
            Ok(())
        });
        let outcome = write(tree.path(), &case_operations(P));
        assert!(
            matches!(outcome.applied, Applied::Applied(_)),
            "{:?}",
            outcome.applied
        );
    }

    let tree = case_tree(P);
    let path = tree.path().to_path_buf();
    let (answer, answered) = std::sync::mpsc::channel();
    for _ in 0..2 {
        let path = path.clone();
        let answer = answer.clone();
        std::thread::spawn(move || {
            let _ = answer.send(write(&path, &case_operations(P)).applied);
        });
    }
    let outcomes = (0..2)
        .map(|_| {
            answered
                .recv_timeout(DEADLINE)
                .expect("each first writer answers before the deadline")
        })
        .collect::<Vec<_>>();
    assert!(
        outcomes
            .iter()
            .any(|outcome| matches!(outcome, Applied::Applied(_))),
        "{outcomes:?}"
    );
    for outcome in &outcomes {
        match outcome {
            Applied::Applied(_) | Applied::Unplanned(_) => {}
            Applied::Blocked(diagnostics) => assert_eq!(
                diagnostics
                    .iter()
                    .map(vibra_diagnostics::Diagnostic::code)
                    .collect::<Vec<_>>(),
                [DiagnosticCode::ProjectBusy]
            ),
            other => panic!("{other:?}"),
        }
    }
    let locks = std::fs::read_dir(tree.path())
        .expect("listing")
        .filter(|entry| {
            entry.as_ref().is_ok_and(|entry| {
                entry.file_name().to_string_lossy().contains("vibra-lock")
            })
        })
        .count();
    assert_eq!(locks, 1);
}

/// `ATK-coordination-lock-not-inherited`: a child process started while a
/// writer holds its locks holds no handle on the file once it executes, so
/// a writer that follows the holder's release acquires at once.
#[test]
fn atk_coordination_lock_not_inherited() {
    bounded("a writer after a child's start", lock_not_inherited);
}

fn lock_not_inherited() {
    let tree = case_tree(P);
    let root = canonical(tree.path());
    let hold =
        coordination::acquire(&root, std::slice::from_ref(&root), Mode::Exclusive)
            .expect("held");
    let mut command = waiting_child();
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null());
    // The start returns once the child executed its program; no other child
    // starts from here to the second acquisition, so no copy of the released
    // handle can be the one that holds the lock.
    let mut child = start_child(&mut command, None).expect("a child");
    let quiet = NoChildStarting::hold();
    hold.release();
    let started = Instant::now();
    let again =
        coordination::acquire(&root, std::slice::from_ref(&root), Mode::Exclusive);
    assert!(again.is_ok(), "the child holds no handle");
    assert!(started.elapsed() < Duration::from_secs(1));
    if let Ok(again) = again {
        again.release();
    }
    drop(quiet);
    let _ = child.kill();
    let _ = child.wait();
}

/// `ATK-coordination-first-write-race`: a reader that found no coordination
/// file holds nothing; a writer that creates the file and writes after the
/// reader's last read makes the reader find the file at its end,
/// discard its capture, and begin again, so it names the new tree's
/// revision, never a mix.
#[test]
fn atk_coordination_first_write_race() {
    bounded("a reader raced by the first writer", first_write_race);
}

fn first_write_race() {
    let tree = case_tree(P);
    let path = tree.path().to_path_buf();
    let applied = std::sync::Arc::new(std::sync::Mutex::new(None));
    let record = std::sync::Arc::clone(&applied);
    let named = {
        let once = AtomicBool::new(false);
        let _hook = hook::install(tree.path(), move |point| {
            if matches!(point, Point::Captured) && !once.swap(true, Ordering::SeqCst) {
                let path = path.clone();
                let outcome = bounded("the first writer", move || {
                    write(&path, &case_operations(P)).applied
                });
                *record.lock().expect("applied") =
                    Some(matches!(outcome, Applied::Applied(_)));
            }
            Ok(())
        });
        revision_now(tree.path())
    };
    assert_eq!(*applied.lock().expect("applied"), Some(true));
    assert!(tree.read("src/app/math.vib").contains("I32.mul"));
    assert_eq!(named, revision_now(tree.path()));
}

/// `packages` in the order the coordination acquires them: the byte order
/// of their real root paths.
fn in_byte_order(mut packages: Vec<std::path::PathBuf>) -> Vec<std::path::PathBuf> {
    packages.sort_by(|left, right| {
        left.as_os_str()
            .as_encoded_bytes()
            .cmp(right.as_os_str().as_encoded_bytes())
    });
    packages
}

/// `ATK-coordination-discovery-grows-set`: a check locks the root first,
/// discovery names the dependency, the root is released and both are
/// acquired in the byte order of their real root paths, and both are
/// released once the capture is complete; a discovery that names a new
/// package on every round is `@project.busy` after the bounded rounds.
#[test]
fn atk_coordination_discovery_grows_set() {
    bounded("a discovery that grows the set", discovery_grows_set);
}

fn discovery_grows_set() {
    let tree = case_tree(P);
    tree.write(COORDINATION, "");
    tree.write("money/.vibra-lock", "");
    let root = canonical(tree.path());
    let both = in_byte_order(vec![root.clone(), canonical(&tree.join("money"))]);
    let (capture, events) = coordination::record(|| {
        WorkspaceCapture::capture(tree.path(), Discovery::Search)
    });
    assert!(capture.revision().is_some(), "{:?}", capture.diagnostics());
    assert_eq!(
        events,
        [
            Event::Acquire(vec![root.clone()], Mode::Shared),
            Event::Release(vec![root]),
            Event::Acquire(both.clone(), Mode::Shared),
            Event::Release(both),
        ]
    );

    let tree = case_tree(P);
    tree.write(COORDINATION, "");
    let directory = tree.path().to_path_buf();
    let rounds = std::sync::Arc::new(std::sync::Mutex::new(0_usize));
    let counted = std::sync::Arc::clone(&rounds);
    let _hook = hook::install(tree.path(), move |point| {
        if matches!(point, Point::Acquired { mode: Mode::Shared }) {
            let mut count = counted.lock().expect("rounds");
            *count += 1;
            let name = format!("extra{count}");
            let package = directory.join(&name);
            std::fs::create_dir_all(package.join("src").join(&name)).expect("package");
            std::fs::write(
                package.join("project.vibon"),
                format!(
                    "{{format = @project.v2 package = {{name = \"{name}\" version = \"0.1.0\"}} targets = [{{name = @{name} kind = @lib root = \"src/{name}\"}}] dependencies = [=]}}"
                ),
            )
            .expect("project");
            let project = directory.join("project.vibon");
            let text = std::fs::read_to_string(&project).expect("project");
            std::fs::write(
                &project,
                text.replacen(
                    "dependencies = [",
                    &format!(
                        "dependencies = [\"{name}\" = {{kind = @path path = \"{name}\"}} "
                    ),
                    1,
                ),
            )
            .expect("project");
        }
        Ok(())
    });
    let capture = WorkspaceCapture::capture(tree.path(), Discovery::Search);
    assert_eq!(codes(&capture), [DiagnosticCode::ProjectBusy]);
    assert_eq!(capture.revision(), None);
    assert_eq!(*rounds.lock().expect("rounds"), coordination::ROUNDS);
}

/// `ATK-coordination-one-order`: a writer on the root and a writer on the
/// dependency, each paused in turn with its first lock taken while the other
/// runs, acquire in the one byte order; the one that runs never waits on a
/// lock it holds against the other: paused on the root, the dependency's
/// writer applies and then the root's; paused on the dependency, the root's
/// writer is busy and the dependency's then applies.
#[test]
fn atk_coordination_one_order() {
    bounded("two writers in one order", one_order);
}

fn one_order() {
    for paused_on_root in [true, false] {
        let tree = case_tree(P);
        tree.write(COORDINATION, "");
        tree.write("money/.vibra-lock", "");
        let root = tree.path().to_path_buf();
        let money = tree.join("money");
        let money_operations =
            vibra_workspace::edit::operations::decode_operations_operand(
                "[{kind = @replace subject = @money.cents.cents.do text = \"return 300i32\"}]",
            )
            .expect("operations");
        let (paused, other) = if paused_on_root {
            (
                (root.clone(), case_operations(P)),
                (money.clone(), money_operations),
            )
        } else {
            (
                (money.clone(), money_operations),
                (root.clone(), case_operations(P)),
            )
        };
        let ran = std::sync::Arc::new(std::sync::Mutex::new(None));
        let found = std::sync::Arc::clone(&ran);
        let _hook = hook::install(tree.path(), move |point| {
            let on_paused = std::thread::current().name() == Some("paused");
            if on_paused
                && matches!(point, Point::Locked)
                && found.lock().expect("ran").is_none()
            {
                let (directory, operations) = other.clone();
                let answer = bounded("the writer beside the paused one", move || {
                    let (outcome, events) =
                        coordination::record(|| write(&directory, &operations));
                    (matches!(outcome.applied, Applied::Applied(_)), events)
                });
                *found.lock().expect("ran") = Some(answer);
            }
            Ok(())
        });
        let (applied, events) =
            bounded_as("paused", "the paused writer", DEADLINE, move || {
                let (outcome, events) =
                    coordination::record(|| write(&paused.0, &paused.1));
                (matches!(outcome.applied, Applied::Applied(_)), events)
            });
        let (other_applied, other_events) = ran
            .lock()
            .expect("ran")
            .clone()
            .expect("the other writer ran");
        assert!(applied, "paused on the root: {paused_on_root}");
        assert_eq!(other_applied, paused_on_root);
        for event in events.iter().chain(&other_events) {
            if let Event::Acquire(packages, _) = event {
                assert_eq!(*packages, in_byte_order(packages.clone()));
            }
        }
        let held_both = |events: &[Event]| {
            events.iter().any(|event| {
                matches!(event, Event::Acquire(packages, Mode::Exclusive) if packages.len() == 2)
            })
        };
        assert!(
            held_both(if paused_on_root {
                &events
            } else {
                &other_events
            }),
            "the root's writer acquires both packages"
        );
    }
}

/// A child that waits a few seconds: how the host makes one.
#[cfg(windows)]
fn waiting_child() -> std::process::Command {
    let mut command = std::process::Command::new("ping");
    command.args(["-n", "4", "127.0.0.1"]);
    command
}

/// A child that waits a few seconds: how the host makes one.
#[cfg(not(windows))]
fn waiting_child() -> std::process::Command {
    let mut command = std::process::Command::new("sleep");
    command.arg("3");
    command
}

/// The case of `run @gate` on `D`: the release program, its `@path`
/// dependency `gate-pure`, its tests, and the world it runs in.
fn run_case() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/RUNTIME/V2-RUNTIME-run-stale-approval-reported")
}

/// A temporary copy of the tree of [`run_case`], whose two packages have
/// their coordination files, as after their first write: a reader then
/// holds a real shared lock on each.
fn run_tree() -> crate::support::TempDir {
    let directory = crate::support::TempDir::new("run-releases");
    crate::edit_apply::copy_directory(&run_case().join("tree"), directory.path());
    for package in [
        directory.path().to_path_buf(),
        directory.path().join("gate-pure"),
    ] {
        std::fs::write(package.join(COORDINATION), "").expect("a coordination file");
    }
    directory
}

/// The world of [`run_case`].
fn run_world() -> HostWorld {
    let bytes = std::fs::read(run_case().join("world.vibon")).expect("the world");
    decode_world(Some("world.vibon"), &bytes).expect("a valid world")
}

/// The writer of the row: a body of the root package's test helpers.
fn helper_writer() -> Vec<Operation> {
    decode_operations_operand(
        "[{kind = @replace subject = @tests.helpers.label.do text = \"return \\\"labels\\\"\"}]",
    )
    .expect("operations")
}

/// A command paused at its first effect, once: the test learns that it is
/// there, and lets it go.
struct Pause {
    reached: Mutex<Option<Sender<()>>>,
    go: Mutex<Receiver<()>>,
}

impl Pause {
    /// The pause, what tells the test it is reached, and what lets it go.
    fn new() -> (Arc<Self>, Receiver<()>, Sender<()>) {
        let (reached, is_reached) = channel();
        let (go, gone) = channel();
        let pause = Self {
            reached: Mutex::new(Some(reached)),
            go: Mutex::new(gone),
        };
        (Arc::new(pause), is_reached, go)
    }

    /// The first time only: marks `label` in the command's log, tells the
    /// test, and waits until the test lets it go or drops what lets it go,
    /// which [`while_paused`] does whatever happens.
    fn at(&self, label: &str) {
        let reached = self
            .reached
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let Some(reached) = reached else {
            return;
        };
        coordination::mark(label);
        let _ = reached.send(());
        let _ = self
            .go
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .recv();
    }
}

/// The world driver, paused at its first host call: the program's first
/// effect.
struct Paused {
    inner: WorldDriver,
    pause: Arc<Pause>,
}

impl Driver for Paused {
    fn identity(&self, provider: Provider) -> Option<DriverIdentity> {
        self.inner.identity(provider)
    }

    fn acquire(&mut self, provider: Provider, resource: &Resolved) -> Acquire {
        self.inner.acquire(provider, resource)
    }

    fn release(&mut self, resource: ResourceId) -> Result<(), String> {
        self.inner.release(resource)
    }

    fn call(
        &mut self,
        resource: ResourceId,
        action: &Action<'_>,
        gate: &mut dyn Gate,
    ) -> Completion {
        self.pause.at("first call");
        self.inner.call(resource, action, gate)
    }
}

/// The bound of each wait of [`while_paused`], from what the same command
/// took `alone`: four times that, and ten seconds more.
///
/// The property these waits guard is that the command and the writer each
/// end: a command that kept its hold past its first effect is seen by the
/// writer, which meets the held lock, gives up after two seconds and a
/// little, and is refused (`written` is then `Err`); a command or a writer
/// that waits on something that never comes is seen by these bounds. Each
/// wait does at most the work the command did alone (a capture, a check,
/// the run up to its first effect, or the writer's own capture and check),
/// so the bound grows with the machine's load as the work does, where a
/// fixed number measured the machine.
fn budget(alone: Duration) -> Duration {
    alone * 4 + Duration::from_secs(10)
}

/// Runs `command` on its own thread under [`coordination::record`]; once it
/// is paused at its first effect, the root's writer writes on another
/// thread, and the command is let go. Each of the three waits is bounded by
/// `limit` ([`budget`]). The command's answer, its log, and what the write
/// ended as: `Ok` when it applied.
fn while_paused<T: Send + 'static>(
    tree: &Path,
    (reached, go): (Receiver<()>, Sender<()>),
    limit: Duration,
    command: impl FnOnce() -> T + Send + 'static,
) -> (T, Vec<Event>, Result<(), String>) {
    let (answer, answered) = channel();
    std::thread::spawn(move || {
        let _ = answer.send(coordination::record(command));
    });
    let written = match reached.recv_timeout(limit) {
        Ok(()) => {
            let root = tree.to_path_buf();
            bounded_as(
                "a writer while the command is paused",
                "a writer while the command is paused",
                limit,
                move || match write(&root, &helper_writer()).applied {
                    Applied::Applied(_) => Ok(()),
                    Applied::Blocked(diagnostics) => Err(format!(
                        "refused {:?}",
                        diagnostics
                            .iter()
                            .map(vibra_diagnostics::Diagnostic::code)
                            .collect::<Vec<_>>()
                    )),
                    other => Err(format!("{other:?}")),
                },
            )
        }
        Err(_) => Err(format!(
            "the command did not reach its first effect within {limit:?}"
        )),
    };
    let _ = go.send(());
    match answered.recv_timeout(limit) {
        Ok((value, events)) => (value, events, written),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            panic!("waited {limit:?} for the command to end once let go")
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            panic!("the command failed")
        }
    }
}

/// In `events`, the shared hold over `packages` was taken, the capture
/// marked `captured`, and the hold released, all before `marker`.
fn released_before(events: &[Event], marker: &str, packages: &[std::path::PathBuf]) {
    let Some(at) = events
        .iter()
        .position(|event| matches!(event, Event::Mark(label) if label == marker))
    else {
        panic!("no `{marker}` in {events:?}");
    };
    let before = events.get(..at).unwrap_or_default();
    let Some(acquired) = before
        .iter()
        .rposition(|event| matches!(event, Event::Acquire(..)))
    else {
        panic!("nothing acquired before `{marker}`: {events:?}");
    };
    let Some(Event::Acquire(held, Mode::Shared)) = before.get(acquired) else {
        panic!("the last hold before `{marker}` is not shared: {events:?}");
    };
    let mut held_sorted = held.clone();
    held_sorted.sort();
    let mut expected = packages.to_vec();
    expected.sort();
    assert_eq!(held_sorted, expected, "the hold covers both packages");
    let after = before.get(acquired..).unwrap_or_default();
    let captured = after
        .iter()
        .position(|event| matches!(event, Event::Mark(label) if label == "captured"));
    let released = after.iter().position(
        |event| matches!(event, Event::Release(released) if released == held),
    );
    assert!(
        matches!((captured, released), (Some(captured), Some(released)) if captured < released),
        "captured, then released, before `{marker}`: {events:?}"
    );
}

/// The canonical root and dependency of a copy of [`run_case`].
fn run_packages(tree: &Path) -> Vec<std::path::PathBuf> {
    vec![canonical(tree), canonical(&tree.join("gate-pure"))]
}

/// `ATK-coordination-run-releases-before-program`, `run`: `run @gate` on `D`
/// holds both packages shared until its capture is complete and releases
/// them before the program's first effect; a writer of the root applies
/// while the program is paused there, and the program ends as it does
/// alone. Each wait is bounded by [`budget`] of the run alone, which waits
/// on nothing: no other command holds a package.
#[test]
fn atk_coordination_run_releases_before_program() {
    let summary = |outcome: RunOutcome| {
        (outcome.result, outcome.application_code, outcome.stdout)
    };
    let started = Instant::now();
    let alone = {
        let tree = run_tree();
        let capture = WorkspaceCapture::capture(tree.path(), Discovery::Exact);
        summary(run_target(
            capture.snapshot().expect("the tree captures"),
            None,
            Launch::World(&run_world()),
            MemoryBudget::DEFAULT,
            &Expectations::default(),
        ))
    };
    let limit = budget(started.elapsed());
    let tree = run_tree();
    let packages = run_packages(tree.path());
    let _hook = hook::install(&canonical(tree.path()), |point| {
        if matches!(point, Point::Captured) {
            coordination::mark("captured");
        }
        Ok(())
    });
    let (pause, reached, go) = Pause::new();
    let path = tree.path().to_path_buf();
    let (outcome, events, written) =
        while_paused(tree.path(), (reached, go), limit, move || {
            let capture = WorkspaceCapture::capture(&path, Discovery::Exact);
            let world = run_world();
            let mut driver = Paused {
                inner: WorldDriver::new(&world),
                pause,
            };
            summary(run_target_on(
                capture.snapshot().expect("the tree captures"),
                None,
                &mut driver,
                MemoryBudget::DEFAULT,
                &Expectations::default(),
                |driver| {
                    let output = driver.inner.output();
                    (output.stdout.to_vec(), output.stderr.to_vec())
                },
            ))
        });
    assert_eq!(
        written,
        Ok(()),
        "the root's writer while the program is paused at its first effect"
    );
    released_before(&events, "first call", &packages);
    assert_eq!(outcome, alone, "the program ends as it does alone");
    assert!(tree.read("tests/helpers.vib").contains("labels"));
}

/// `ATK-coordination-run-releases-before-program`, `test`: `test` of the
/// whole suite on `D` releases both packages before its first item; a writer
/// of the root applies while that item is paused, and the suite ends as it
/// does alone. Each wait is bounded by [`budget`] of the suite alone, which
/// waits on nothing: no other command holds a package.
#[test]
fn atk_coordination_test_releases_before_first_item() {
    let summary = |path: &Path| {
        let capture = WorkspaceCapture::capture(path, Discovery::Exact);
        let run = run_tests(
            capture.snapshot().expect("the tree captures"),
            None,
            MemoryBudget::DEFAULT,
            &Expectations::default(),
        )
        .expect("the whole suite");
        let items = run
            .items()
            .iter()
            .map(|item| (item.selector().to_string(), format!("{:?}", item.outcome())))
            .collect::<Vec<_>>();
        (format!("{:?}", run.result()), items)
    };
    let started = Instant::now();
    let alone = summary(run_tree().path());
    let limit = budget(started.elapsed());
    let tree = run_tree();
    let packages = run_packages(tree.path());
    let (pause, reached, go) = Pause::new();
    let _hook = hook::install(&canonical(tree.path()), move |point| {
        match point {
            Point::Captured => coordination::mark("captured"),
            Point::Item(_) => pause.at("first item"),
            _ => {}
        }
        Ok(())
    });
    let path = tree.path().to_path_buf();
    let (suite, events, written) =
        while_paused(tree.path(), (reached, go), limit, move || summary(&path));
    assert_eq!(
        written,
        Ok(()),
        "the root's writer while the suite is paused at its first item"
    );
    released_before(&events, "first item", &packages);
    assert!(!suite.1.is_empty(), "the suite has items");
    assert_eq!(suite, alone, "the suite ends as it does alone");
    assert!(tree.read("tests/helpers.vib").contains("labels"));
}
