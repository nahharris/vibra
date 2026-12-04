//! The coordination of commands over a package set (M3 step 19):
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q56, and invariant I30.
//!
//! Two commands are emulated by two handles of one process: a lock taken
//! through one handle conflicts with a lock asked through another on every
//! platform, so a test holds a package with [`coordination::acquire`] or
//! pauses a command in a hook and runs a second one meanwhile.

use std::path::Path;
use std::time::{Duration, Instant};

use vibra_diagnostics::DiagnosticCode;
use vibra_workspace::edit::apply::Applied;
use vibra_workspace::edit::coordination::{
    self, COORDINATION, Event, Mode, hook, hook::Point,
};
use vibra_workspace::{Discovery, WorkspaceCapture};

use crate::edit_apply::{P, case_operations, case_tree, revision_now, write};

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

/// `ATK-coordination-writer-blocked-by-reader`: a writer meets a package
/// held shared, waits at most two seconds and a little, is `@project.busy`
/// with nothing written, and applies once the reader released.
#[test]
fn atk_coordination_writer_blocked_by_reader() {
    let tree = case_tree(P);
    tree.write(COORDINATION, "");
    let original = tree.read("src/app/math.vib");
    let root = canonical(tree.path());
    let reader =
        coordination::acquire(&root, &[root.clone()], Mode::Shared).expect("held");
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
fn atk_coordination_reader_blocked_by_writer() {
    let tree = case_tree(P);
    let root = canonical(tree.path());
    let writer =
        coordination::acquire(&root, &[root.clone()], Mode::Exclusive).expect("held");
    let capture = WorkspaceCapture::capture(tree.path(), Discovery::Exact);
    assert_eq!(codes(&capture), [DiagnosticCode::ProjectBusy]);
    assert_eq!(capture.revision(), None);
    assert!(capture.snapshot().is_none());
    writer.release();
    assert!(revision_now(tree.path()).is_some());
}

/// `ATK-coordination-reader-holds-across-capture` and
/// `ATK-coordination-dependency-root`: a reader paused inside its capture
/// holds both packages, so a writer over both is busy and writes nothing;
/// a writer paused between its moves holds the dependency, so a capture of
/// the dependency's own root is busy.
#[test]
fn atk_coordination_no_read_between_moves() {
    let tree = case_tree(P);
    tree.write(COORDINATION, "");
    let original = tree.read("src/app/math.vib");
    let path = tree.path().to_path_buf();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(None));
    let record = std::sync::Arc::clone(&seen);
    {
        let _hook = hook::install(tree.path(), move |point| {
            if matches!(point, Point::Acquired { mode: Mode::Shared })
                && record.lock().expect("seen").is_none()
            {
                let path = path.clone();
                let outcome = std::thread::spawn(move || {
                    write(&path, &case_operations(P)).applied
                })
                .join()
                .expect("the writer");
                *record.lock().expect("seen") =
                    Some(matches!(outcome, Applied::Blocked(_)));
            }
            Ok(())
        });
        let _ = revision_now(tree.path());
    }
    assert_eq!(*seen.lock().expect("seen"), Some(true));
    assert_eq!(tree.read("src/app/math.vib"), original);

    let tree = case_tree(P);
    let money = canonical(&tree.join("money"));
    let busy = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let found = std::sync::Arc::clone(&busy);
    let _hook = hook::install(tree.path(), move |point| {
        if matches!(point, Point::Move(_)) {
            let money = money.clone();
            let codes = std::thread::spawn(move || {
                codes(&WorkspaceCapture::capture(&money, Discovery::Exact))
            })
            .join()
            .expect("the reader");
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
    let tree = case_tree(P);
    let money = tree.join("money");
    let operations = vibra_workspace::edit::operations::decode_operations_operand(
        "[{kind: @replace subject: @money.cents.cents.do text: \"return 300i32\"}]",
    )
    .expect("operations");
    let busy = std::sync::Arc::new(std::sync::Mutex::new(None));
    let found = std::sync::Arc::clone(&busy);
    {
        let money = money.clone();
        let operations = operations.clone();
        let _hook = hook::install(tree.path(), move |point| {
            if matches!(point, Point::Planned) && found.lock().expect("busy").is_none()
            {
                let money = money.clone();
                let operations = operations.clone();
                let outcome =
                    std::thread::spawn(move || write(&money, &operations).applied)
                        .join()
                        .expect("the second writer");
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

/// `ATK-coordination-file-permanent` and `ATK-coordination-reader-writes-nothing`:
/// a reader creates no coordination file; a writer creates it once, empty,
/// and no later command removes it.
#[test]
fn atk_coordination_file_permanent() {
    let tree = case_tree(P);
    let _ = revision_now(tree.path());
    assert!(
        !tree.join(COORDINATION).exists(),
        "a reader creates nothing"
    );
    assert!(matches!(
        write(tree.path(), &case_operations(P)).applied,
        Applied::Applied(_)
    ));
    assert_eq!(std::fs::read(tree.join(COORDINATION)).expect("file"), b"");
    let removal = vibra_workspace::edit::operations::decode_operations_operand(
        "[{kind: @remove subject: @app.model}]",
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
/// tried again on the new file; with the file removed, a writer creates it.
#[test]
fn atk_coordination_lock_identity() {
    for at in ["Opened", "Locked"] {
        let tree = case_tree(P);
        tree.write(COORDINATION, "");
        let file = tree.join(COORDINATION);
        let replaced = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let once = std::sync::Arc::clone(&replaced);
        let _hook = hook::install(tree.path(), move |point| {
            if format!("{point:?}") == at
                && !once.swap(true, std::sync::atomic::Ordering::SeqCst)
            {
                let staged = file.with_extension("new");
                std::fs::write(&staged, "")?;
                std::fs::rename(&staged, &file)?;
            }
            Ok(())
        });
        let outcome = write(tree.path(), &case_operations(P));
        if cfg!(windows) && at == "Opened" {
            // An open handle keeps the name: the rename over it is refused,
            // and the write goes on with the file it opened.
            assert!(!matches!(outcome.applied, Applied::Killed), "{at}");
        } else {
            assert!(
                matches!(outcome.applied, Applied::Applied(_)),
                "{at}: {:?}",
                outcome.applied
            );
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
    let tree = case_tree(P);
    let path = tree.path().to_path_buf();
    let writers = (0..2)
        .map(|_| {
            let path = path.clone();
            std::thread::spawn(move || write(&path, &case_operations(P)).applied)
        })
        .collect::<Vec<_>>();
    let outcomes = writers
        .into_iter()
        .map(|writer| writer.join().expect("a writer"))
        .collect::<Vec<_>>();
    assert!(
        outcomes
            .iter()
            .any(|outcome| matches!(outcome, Applied::Applied(_))),
        "{outcomes:?}"
    );
    for outcome in &outcomes {
        assert!(
            matches!(
                outcome,
                Applied::Applied(_) | Applied::Blocked(_) | Applied::Unplanned(_)
            ),
            "{outcome:?}"
        );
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
    let tree = case_tree(P);
    let root = canonical(tree.path());
    let hold =
        coordination::acquire(&root, &[root.clone()], Mode::Exclusive).expect("held");
    let mut child = if cfg!(windows) {
        std::process::Command::new("ping")
            .args(["-n", "4", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
    } else {
        std::process::Command::new("sleep").arg("3").spawn()
    }
    .expect("a child");
    // The child has executed once it is listed as running; give it the
    // moment its start takes on Linux and macOS.
    std::thread::sleep(Duration::from_millis(300));
    hold.release();
    let started = Instant::now();
    let again = coordination::acquire(&root, &[root.clone()], Mode::Exclusive);
    assert!(again.is_ok(), "the child holds no handle");
    assert!(started.elapsed() < Duration::from_secs(1));
    if let Ok(again) = again {
        again.release();
    }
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
    let tree = case_tree(P);
    let path = tree.path().to_path_buf();
    let applied = std::sync::Arc::new(std::sync::Mutex::new(None));
    let record = std::sync::Arc::clone(&applied);
    let named = {
        let _hook = hook::install(tree.path(), move |point| {
            if matches!(point, Point::Captured)
                && record.lock().expect("applied").is_none()
            {
                let path = path.clone();
                let outcome = std::thread::spawn(move || {
                    write(&path, &case_operations(P)).applied
                })
                .join()
                .expect("the writer");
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
                    "{{format: @project.v2 package: {{name: \"{name}\" version: \"0.1.0\"}} targets: [{{name: @{name} kind: @lib root: \"src/{name}\"}}] dependencies: [:]}}"
                ),
            )
            .expect("project");
            let project = directory.join("project.vibon");
            let text = std::fs::read_to_string(&project).expect("project");
            std::fs::write(
                &project,
                text.replacen(
                    "dependencies: [",
                    &format!(
                        "dependencies: [\"{name}\": {{kind: @path path: \"{name}\"}} "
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
    for paused_on_root in [true, false] {
        let tree = case_tree(P);
        tree.write(COORDINATION, "");
        tree.write("money/.vibra-lock", "");
        let root = tree.path().to_path_buf();
        let money = tree.join("money");
        let money_operations =
            vibra_workspace::edit::operations::decode_operations_operand(
                "[{kind: @replace subject: @money.cents.cents.do text: \"return 300i32\"}]",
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
                let answer = std::thread::spawn(move || {
                    let (outcome, events) =
                        coordination::record(|| write(&directory, &operations));
                    (matches!(outcome.applied, Applied::Applied(_)), events)
                })
                .join()
                .expect("the other writer");
                *found.lock().expect("ran") = Some(answer);
            }
            Ok(())
        });
        let (applied, events) = std::thread::Builder::new()
            .name("paused".to_owned())
            .spawn(move || {
                let (outcome, events) =
                    coordination::record(|| write(&paused.0, &paused.1));
                (matches!(outcome.applied, Applied::Applied(_)), events)
            })
            .expect("the paused writer")
            .join()
            .expect("the paused writer");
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
