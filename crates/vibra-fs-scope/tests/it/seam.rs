//! The rows of the POSIX adapter driven through the scripted system-call
//! seam (`vibra_fs_scope::sys`): a chosen call fails with a chosen `errno`,
//! a hook runs just before a call (an exchange on the real filesystem, or a
//! second operation), or a call answers another inode, device, or mount. So
//! every refusal branch runs on Linux and on macOS without a prepared volume.
//! The rows compile on every platform; where the adapter makes no POSIX call
//! (Windows) each prints its NOT RUN line, and the rows of step 05 hold.
//!
//! Where the platform table tells Linux from macOS (the mount identifier of
//! `statx`, `F_FULLFSYNC`), a row reads the platform's name and asserts the
//! entry of the one it runs on.

use std::cell::RefCell;
use std::fmt::Debug;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;

use vibra_fs_scope::sys::{Call, Errno, Installed, Logged, Script, When};
use vibra_fs_scope::{
    LockMode, RenameMode, ScopeError, ScopedDir, close, is_regular_file,
};

use crate::{
    APP, NEW, OLD, Sandbox, app_dir, assert_denied, create, is_already_exists,
    is_denied, is_denied_name, is_denied_reparse, is_io, is_not_a_directory,
    is_not_a_file, is_not_empty, is_not_found, is_unsupported, main_vib, not_run,
    publish_bytes, reserved, symlink_dir, symlink_file, workspace,
};

/// Whether the adapter of this build makes its calls through the seam;
/// prints the row's NOT RUN line otherwise.
fn seam_here(row: &str) -> bool {
    if Script::new().install().is_some() {
        true
    } else {
        not_run(
            row,
            "the adapter of this platform makes no POSIX call; the Windows rows of step 05 hold",
        );
        false
    }
}

/// Installs `script`; [`seam_here`] has answered true.
fn install(script: Script) -> Installed {
    script.install().expect("the seam is installed")
}

/// Whether the platform table gives this platform a mount identifier
/// (`statx` `STATX_MNT_ID`): Linux.
fn mount_ids() -> bool {
    std::env::consts::OS == "linux"
}

/// Whether the platform table adds `F_FULLFSYNC` after every `fsync`: macOS.
fn full_fsync() -> bool {
    std::env::consts::OS == "macos"
}

fn count(log: &[Logged], call: Call) -> usize {
    log.iter().filter(|logged| logged.call == call).count()
}

/// Writes a line to the process's standard error, past the harness's
/// capture, so that it is in the log of every run.
fn evidence(line: &str) {
    let _ = writeln!(std::io::stderr(), "{line}");
}

// Row `ATK-posix-uncertain-name-fails-closed`: a mount identity or a real
// name that cannot be established fails closed.
#[test]
fn atk_posix_uncertain_name_fails_closed() {
    let row = "ATK-posix-uncertain-name-fails-closed";
    if !seam_here(row) {
        return;
    }
    let sandbox = Sandbox::new("uncertain");
    fs::write(sandbox.inside().join("a.txt"), b"a").unwrap();
    let root = sandbox.root();
    let before = sandbox.inside_snapshot();

    if mount_ids() {
        let installed = install(Script::new().without_mount_id());
        assert_denied(
            ScopedDir::open_root(&sandbox.inside()),
            is_unsupported,
            &format!("{row}: a root without STATX_MNT_ID"),
        );
        assert_denied(
            root.open_read(&["a.txt"]),
            is_unsupported,
            &format!("{row}: an entry without STATX_MNT_ID"),
        );
        drop(installed);
    } else {
        not_run(
            &format!("{row}, a mount identifier the kernel does not give"),
            "macOS has no mount identifier; the device alone identifies a mount",
        );
    }

    // No entry of the opened inode: the scan finds none.
    let installed = install(Script::new().other_inode(When::call(Call::Fstat)));
    assert_denied(
        root.open_read(&["a.txt"]),
        is_denied_name,
        &format!("{row}: no entry of the inode"),
    );
    drop(installed);
    assert_eq!(sandbox.inside_snapshot(), before, "{row}: nothing changed");

    // Two entries of one inode: a hard link within the directory.
    fs::hard_link(
        sandbox.inside().join("a.txt"),
        sandbox.inside().join("b.txt"),
    )
    .unwrap();
    let before = sandbox.inside_snapshot();
    assert_denied(
        root.open_read(&["a.txt"]),
        is_denied_name,
        &format!("{row}: two entries of the inode"),
    );
    assert_denied(
        root.stat(&["b.txt"]),
        is_denied_name,
        &format!("{row}: two entries of the inode, stat"),
    );
    assert_eq!(sandbox.inside_snapshot(), before, "{row}: nothing changed");
}

// Row `ATK-posix-independent-scan`: a second real-name scan runs to its end
// while the first is paused at its third entry; each has its own stream.
#[test]
fn atk_posix_independent_scan() {
    let row = "ATK-posix-independent-scan";
    if !seam_here(row) {
        return;
    }
    let sandbox = Sandbox::new("independentscan");
    for name in ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt", "f.txt"] {
        fs::write(sandbox.inside().join(name), name).unwrap();
    }
    let root = sandbox.root();
    let second: Rc<RefCell<Option<Vec<String>>>> = Rc::new(RefCell::new(None));
    let installed = {
        let second = Rc::clone(&second);
        let path = sandbox.inside();
        install(
            Script::new().before(When::call(Call::Readdir).nth(3), move || {
                let other = ScopedDir::open_root(&path).unwrap();
                let names = other.stat(&["f.txt"]).unwrap().real_names;
                *second.borrow_mut() = Some(names);
            }),
        )
    };
    let first = root.open_read(&["a.txt"]).unwrap();
    let log = installed.log();
    drop(installed);
    assert_eq!(first.real_names(), ["a.txt"], "{row}: the paused scan");
    assert_eq!(
        second.borrow().clone(),
        Some(vec!["f.txt".to_owned()]),
        "{row}: the scan that ran during the pause"
    );
    let opens: Vec<usize> = log
        .iter()
        .enumerate()
        .filter(|(_, logged)| logged.call == Call::Fdopendir)
        .map(|(at, _)| at)
        .collect();
    assert!(opens.len() >= 2, "{row}: two scans at least: {log:?}");
    for at in &opens {
        let fresh = at
            .checked_sub(1)
            .and_then(|before| log.get(before))
            .expect("a call before the stream");
        assert!(
            fresh.call == Call::Openat && fresh.name == "." && fresh.fd != log[*at].fd,
            "{row}: each stream is opened on a fresh descriptor of its own: {log:?}"
        );
    }
    // The first stream was still open when the second was opened.
    let first_stream = log[opens[0]].fd;
    let closed = log
        .iter()
        .position(|logged| logged.call == Call::Closedir && logged.fd == first_stream)
        .expect("the first stream is closed");
    assert!(
        opens[1] < closed && log[opens[1]].fd != first_stream,
        "{row}: the two streams overlapped on two descriptors: {log:?}"
    );
}

// Row `ATK-posix-cross-device-refused`: a rename across devices is refused,
// with no copy and no second attempt; so is a destination on another device.
#[test]
fn atk_posix_cross_device_refused() {
    let row = "ATK-posix-cross-device-refused";
    if !seam_here(row) {
        return;
    }
    for (mode, leaf, call) in [
        (RenameMode::Replace, "main.vib", Call::Renameat),
        (RenameMode::NoReplace, "new.vib", Call::RenameExclusive),
    ] {
        let sandbox = workspace("crossdevice");
        let root = sandbox.root();
        let installed =
            install(Script::new().fail(When::call(call), Errno::CrossDevice));
        assert_denied(
            publish_bytes(&root, leaf, NEW, mode),
            is_denied_reparse,
            &format!("{row}: {mode:?}"),
        );
        let log = installed.log();
        drop(installed);
        assert_eq!(
            count(&log, Call::Renameat) + count(&log, Call::RenameExclusive),
            1,
            "{row}: one rename, never retried: {log:?}"
        );
        assert!(
            !log.iter()
                .any(|logged| logged.call == Call::Openat && logged.name == leaf),
            "{row}: nothing copied to the destination: {log:?}"
        );
        assert_eq!(
            fs::read(main_vib(&sandbox)).unwrap(),
            OLD,
            "{row}: unchanged"
        );
        assert!(
            !app_dir(&sandbox).join("new.vib").exists(),
            "{row}: no copy"
        );
    }
    let sandbox = workspace("crossdevicepreflight");
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    let installed = install(
        Script::new().other_device(When::call(Call::Fstatat).named("main.vib")),
    );
    assert_denied(
        parent.preflight("main.vib"),
        is_denied_reparse,
        &format!("{row}: a destination on another device"),
    );
    drop(installed);
    not_run(
        &format!("{row}, a real second device"),
        "no other device is mounted below a temporary root without privilege; \
         ATK-posix-mount-crossing-refused probes a real mount",
    );
}

/// The three sentences the crate's documentation records for the by-name
/// window, which the row asserts and no fourth may join.
const WINDOW: [&str; 3] = [
    "a destination exchanged and then overwritten by the staged bytes",
    "a removed name whose object was exchanged",
    "a name moved inside the held directory after its scan",
];

/// The lines of the crate's documentation and of the POSIX adapter's that
/// speak of detection, each of which must deny it.
fn detection_claims() -> Vec<String> {
    const DENIALS: [&str; 6] = [
        "cannot detect",
        "detects none",
        "not a detection",
        "does not detect",
        "none detected",
        "writer",
    ];
    [
        include_str!("../../src/lib.rs"),
        include_str!("../../src/posix.rs"),
    ]
    .iter()
    .flat_map(|source| source.lines())
    .filter(|line| line.trim_start().starts_with("//"))
    .filter(|line| line.contains("detect"))
    .filter(|line| !DENIALS.iter().any(|denial| line.contains(denial)))
    .map(str::to_owned)
    .collect()
}

// Row `ATK-posix-exchange-undetected-recorded`: each of the three exchanges
// acts on the exchanged entry inside the scope, the call succeeds, and the
// adapter reports nothing, as its documentation says.
#[test]
fn atk_posix_exchange_undetected_recorded() {
    let row = "ATK-posix-exchange-undetected-recorded";
    let docs = include_str!("../../src/lib.rs");
    let window = docs
        .split("## The by-name window on Linux and macOS")
        .nth(1)
        .and_then(|rest| rest.split("\n//! ## ").next())
        .expect("the crate documents the by-name window");
    let bullets: Vec<&str> = window
        .lines()
        .filter_map(|line| line.strip_prefix("//! - "))
        .map(|line| line.trim_end_matches([';', '.']))
        .collect();
    assert_eq!(bullets, WINDOW, "{row}: exactly the three exchanges");
    let table = docs
        .lines()
        .find(|line| line.starts_with("//! | what the by-name window cannot detect |"))
        .expect("the platform table's row");
    for sentence in WINDOW {
        assert!(
            table.contains(sentence),
            "{row}: the table names {sentence:?}"
        );
    }
    assert_eq!(
        detection_claims(),
        Vec::<String>::new(),
        "{row}: no sentence claims the adapter detects an exchange"
    );
    if !seam_here(row) {
        return;
    }

    // A destination exchanged for another regular file, then overwritten.
    let sandbox = workspace("exchangedestination");
    let outside = sandbox.outside_snapshot();
    let root = sandbox.root();
    let app = app_dir(&sandbox);
    let installed =
        install(Script::new().before(When::call(Call::Renameat), move || {
            fs::write(app.join("exchanged.tmp"), b"an exchanged destination").unwrap();
            fs::rename(app.join("exchanged.tmp"), app.join("main.vib")).unwrap();
        }));
    let (staged, still) =
        publish_bytes(&root, "main.vib", NEW, RenameMode::Replace).expect("no refusal");
    drop(installed);
    drop(staged);
    assert!(still, "{row}: the adapter reports nothing");
    assert_eq!(
        fs::read(main_vib(&sandbox)).unwrap(),
        NEW,
        "{row}: overwritten"
    );
    assert_eq!(
        fs::read_dir(app_dir(&sandbox)).unwrap().count(),
        1,
        "{row}: the exchanged file is gone, inside the held directory"
    );
    assert_eq!(sandbox.outside_snapshot(), outside, "{row}: the outside");

    // A removed name whose object was exchanged for another regular file.
    let sandbox = workspace("exchangeremoved");
    let outside = sandbox.outside_snapshot();
    let name = reserved("main.vib");
    fs::write(app_dir(&sandbox).join(&name), b"a leftover").unwrap();
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    let app = app_dir(&sandbox);
    let target = name.clone();
    let installed =
        install(Script::new().before(When::call(Call::Unlinkat), move || {
            fs::write(app.join("other.tmp"), b"another file").unwrap();
            fs::rename(app.join("other.tmp"), app.join(&target)).unwrap();
        }));
    parent.remove_file(&name).expect("no refusal");
    drop(installed);
    assert!(
        !app_dir(&sandbox).join(&name).exists(),
        "{row}: the name removed"
    );
    assert!(
        !app_dir(&sandbox).join("other.tmp").exists(),
        "{row}: the other one"
    );
    assert_eq!(
        fs::read(main_vib(&sandbox)).unwrap(),
        OLD,
        "{row}: main.vib"
    );
    assert_eq!(sandbox.outside_snapshot(), outside, "{row}: the outside");

    // A name moved inside the held directory after its scan: the open of
    // `main.vib` reports the scanned name, and the object is elsewhere.
    let sandbox = workspace("exchangemoved");
    let outside = sandbox.outside_snapshot();
    let root = sandbox.root();
    let app = app_dir(&sandbox);
    let installed = install(
        Script::new().before(When::call(Call::Closedir).nth(3), move || {
            fs::rename(app.join("main.vib"), app.join("moved.vib")).unwrap()
        }),
    );
    let mut file = root
        .open_read(&["src", "app", "main.vib"])
        .expect("no refusal");
    drop(installed);
    assert_eq!(
        file.real_names(),
        ["src", "app", "main.vib"],
        "{row}: nothing reported"
    );
    assert_eq!(
        file.read_at_most(1024).unwrap(),
        OLD,
        "{row}: the opened object"
    );
    assert!(!main_vib(&sandbox).exists(), "{row}: the name moved");
    assert!(
        app_dir(&sandbox).join("moved.vib").is_file(),
        "{row}: inside"
    );
    assert_eq!(sandbox.outside_snapshot(), outside, "{row}: the outside");
}

// Row `ATK-posix-reserved-source-exchanged-identity`: the reserved name
// exchanged before the rename renames the other file, and the writer's
// `is_still` tells it from a destination exchanged and overwritten.
#[test]
fn atk_posix_reserved_source_exchanged_identity() {
    let row = "ATK-posix-reserved-source-exchanged-identity";
    if !seam_here(row) {
        return;
    }
    let sandbox = workspace("sourceexchanged");
    let root = sandbox.root();
    let app = app_dir(&sandbox);
    let source = reserved("main.vib");
    let installed =
        install(Script::new().before(When::call(Call::Renameat), move || {
            fs::write(app.join("impostor.tmp"), b"an impostor").unwrap();
            fs::rename(app.join("impostor.tmp"), app.join(&source)).unwrap();
        }));
    let (staged, still) = publish_bytes(&root, "main.vib", NEW, RenameMode::Replace)
        .expect("the rename succeeds");
    drop(installed);
    assert!(!still, "{row}: the destination is the other file");
    assert_eq!(fs::read(main_vib(&sandbox)).unwrap(), b"an impostor");
    let parent = root.open_parent(&APP).unwrap();
    assert!(
        !staged.is_still(&parent, "main.vib").unwrap(),
        "{row}: kept descriptor"
    );

    let sandbox = workspace("destinationexchanged");
    let root = sandbox.root();
    let app = app_dir(&sandbox);
    let installed =
        install(Script::new().before(When::call(Call::Renameat), move || {
            fs::write(app.join("exchanged.tmp"), b"exchanged").unwrap();
            fs::rename(app.join("exchanged.tmp"), app.join("main.vib")).unwrap();
        }));
    let (staged, still) = publish_bytes(&root, "main.vib", NEW, RenameMode::Replace)
        .expect("the rename succeeds");
    drop(installed);
    assert!(still, "{row}: the staged object is installed");
    let parent = root.open_parent(&APP).unwrap();
    assert!(
        staged.is_still(&parent, "main.vib").unwrap(),
        "{row}: kept descriptor"
    );
    assert_eq!(fs::read(main_vib(&sandbox)).unwrap(), NEW);
}

// Row `ATK-posix-create-no-replace`: the no-replace rename creates an absent
// name, refuses an existing one with both files untouched, and a kernel or
// volume without the flag is `Unsupported` with no plain rename after it.
#[test]
fn atk_posix_create_no_replace() {
    let row = "ATK-posix-create-no-replace";
    if !seam_here(row) {
        return;
    }
    let sandbox = workspace("noreplacereal");
    let root = sandbox.root();
    let installed = install(Script::new());
    let created = publish_bytes(&root, "new.vib", NEW, RenameMode::NoReplace);
    let log = installed.log();
    drop(installed);
    match created {
        Err(ScopeError::Unsupported) => {
            return not_run(
                row,
                "the kernel or the volume lacks the no-replace rename (EINVAL or ENOTSUP)",
            );
        }
        other => {
            let (staged, still) = other.expect("the absent name is created");
            drop(staged);
            assert!(still, "{row}: the created name is the staged object");
        }
    }
    assert_eq!(count(&log, Call::Renameat), 0, "{row}: no plain rename");
    assert_eq!(fs::read(app_dir(&sandbox).join("new.vib")).unwrap(), NEW);

    let installed = install(Script::new());
    let occupied = publish_bytes(&root, "main.vib", NEW, RenameMode::NoReplace);
    let log = installed.log();
    drop(installed);
    assert_denied(
        occupied,
        is_already_exists,
        &format!("{row}: an existing name"),
    );
    let answered = log
        .iter()
        .find(|logged| logged.call == Call::RenameExclusive)
        .and_then(|logged| logged.failed);
    assert_eq!(
        answered,
        Some(Errno::Exists),
        "{row}: the call answered EEXIST"
    );
    evidence(&format!(
        "{row}: on {} the no-replace rename of an existing name answered {answered:?}",
        std::env::consts::OS
    ));
    assert_eq!(
        fs::read(main_vib(&sandbox)).unwrap(),
        OLD,
        "{row}: untouched"
    );
    assert_eq!(
        fs::read(app_dir(&sandbox).join(reserved("main.vib"))).unwrap(),
        NEW,
        "{row}: the staged file untouched"
    );

    for errno in [Errno::Invalid, Errno::NotSupported] {
        let sandbox = workspace("noreplaceflag");
        let root = sandbox.root();
        let installed =
            install(Script::new().fail(When::call(Call::RenameExclusive), errno));
        assert_denied(
            publish_bytes(&root, "new.vib", NEW, RenameMode::NoReplace),
            is_unsupported,
            &format!("{row}: {errno:?}"),
        );
        let log = installed.log();
        drop(installed);
        assert_eq!(
            count(&log, Call::Renameat),
            0,
            "{row}: no plain rename: {log:?}"
        );
        assert!(
            !app_dir(&sandbox).join("new.vib").exists(),
            "{row}: nothing created"
        );
    }
}

// Row `ATK-posix-remove-swapped-entry`: between `fstatat` and `unlinkat` the
// reserved file is exchanged for a link to a file outside, then for an
// empty directory, then for one that holds a file.
#[test]
fn atk_posix_remove_swapped_entry() {
    let row = "ATK-posix-remove-swapped-entry";
    if !seam_here(row) {
        return;
    }
    let sandbox = workspace("removeswapped");
    let name = reserved("main.vib");
    let entry = app_dir(&sandbox).join(&name);
    fs::write(&entry, b"a leftover").unwrap();
    let outside = sandbox.outside_snapshot();
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    let (link, secret) = (entry.clone(), sandbox.secret());
    let installed =
        install(Script::new().before(When::call(Call::Unlinkat), move || {
            fs::remove_file(&link).unwrap();
            symlink_file(&link, &secret).unwrap();
        }));
    parent.remove_file(&name).expect("the link is removed");
    drop(installed);
    assert!(
        fs::symlink_metadata(&entry).is_err(),
        "{row}: the link removed"
    );
    assert_eq!(
        sandbox.outside_snapshot(),
        outside,
        "{row}: its target untouched"
    );

    // An empty directory, which a removal of a directory would take: flags
    // 0 do not.
    fs::write(&entry, b"a leftover").unwrap();
    let empty = entry.clone();
    let installed =
        install(Script::new().before(When::call(Call::Unlinkat), move || {
            fs::remove_file(&empty).unwrap();
            fs::create_dir(&empty).unwrap();
        }));
    let removed = parent.remove_file(&name);
    drop(installed);
    assert!(
        removed.is_err(),
        "{row}: the empty directory is no file: {removed:?}"
    );
    assert!(entry.is_dir(), "{row}: the empty directory kept");
    fs::remove_dir(&entry).unwrap();

    fs::write(&entry, b"a leftover").unwrap();
    let directory = entry.clone();
    let installed =
        install(Script::new().before(When::call(Call::Unlinkat), move || {
            fs::remove_file(&directory).unwrap();
            fs::create_dir(&directory).unwrap();
            fs::write(directory.join("inner.vib"), OLD).unwrap();
        }));
    let removed = parent.remove_file(&name);
    drop(installed);
    assert!(
        removed.is_err(),
        "{row}: the directory is no file: {removed:?}"
    );
    assert_eq!(
        fs::read(entry.join("inner.vib")).unwrap(),
        OLD,
        "{row}: kept"
    );
    assert_eq!(sandbox.outside_snapshot(), outside, "{row}: the outside");
}

// Row `ATK-posix-durability-calls`: the order of the durability calls of the
// publish sequence. Evidence of the call order, not of durability across a
// power loss.
#[test]
fn atk_posix_durability_calls() {
    let row = "ATK-posix-durability-calls";
    if !seam_here(row) {
        return;
    }
    let sandbox = workspace("durability");
    let root = sandbox.root();
    let installed = install(Script::new());
    drop(publish_bytes(&root, "main.vib", NEW, RenameMode::Replace).unwrap());
    let log = installed.log();
    drop(installed);
    let order: Vec<(Call, i32)> = log
        .iter()
        .filter(|logged| {
            matches!(logged.call, Call::Fsync | Call::FullFsync | Call::Renameat)
        })
        .map(|logged| (logged.call, logged.fd))
        .collect();
    let directory = log
        .iter()
        .find(|logged| logged.call == Call::Renameat)
        .map(|logged| logged.fd)
        .expect("the rename");
    let file = order.first().map(|(_, fd)| *fd).expect("the file's flush");
    assert_ne!(file, directory, "{row}: the first flush is the file's");
    let expected = if full_fsync() {
        vec![
            (Call::Fsync, file),
            (Call::FullFsync, file),
            (Call::Renameat, directory),
            (Call::Fsync, directory),
            (Call::FullFsync, directory),
        ]
    } else {
        vec![
            (Call::Fsync, file),
            (Call::Renameat, directory),
            (Call::Fsync, directory),
        ]
    };
    assert_eq!(order, expected, "{row} on {}", std::env::consts::OS);
    evidence(&format!(
        "{row}: on {} the calls were {:?} (call order, not durability)",
        std::env::consts::OS,
        order.iter().map(|(call, _)| *call).collect::<Vec<_>>()
    ));
}

// The POSIX twin of `ATK-publish-rename-needs-publish-creation`: a file
// `create_for_publish` did not make is `Denied` before any call.
#[test]
fn atk_posix_rename_needs_publish_creation() {
    let row = "ATK-posix-rename-needs-publish-creation";
    if !seam_here(row) {
        return;
    }
    let sandbox = workspace("renameauthorityseam");
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    let mut created = parent.create_new("other.vib").unwrap();
    let mut read = root.open_read(&["src", "app", "main.vib"]).unwrap();
    let mut replace = root.open_for_replace(&["src", "app", "main.vib"]).unwrap();
    let before = sandbox.inside_snapshot();
    for (case, file) in [
        ("create_new", &mut created),
        ("open_read", &mut read),
        ("open_for_replace", &mut replace),
    ] {
        for mode in [RenameMode::Replace, RenameMode::NoReplace] {
            let installed = install(Script::new());
            assert_denied(
                file.rename_into(&parent, "new.vib", mode),
                is_denied,
                &format!("{row}: {case}, {mode:?}"),
            );
            assert_eq!(installed.log(), Vec::new(), "{row}: {case}: no call made");
        }
    }
    assert_eq!(sandbox.inside_snapshot(), before, "{row}: nothing moved");
}

/// The branch listing of `ATK-posix-seam-every-branch`: each case's label
/// and what it answered, printed when the row ends.
#[derive(Default)]
struct Branches {
    seen: Vec<String>,
}

impl Branches {
    /// Asserts that `result` is the typed refusal `expected` and records the
    /// branch.
    #[track_caller]
    fn refused<T: Debug, E: Into<ScopeError>>(
        &mut self,
        label: &str,
        result: Result<T, E>,
        expected: fn(&ScopeError) -> bool,
    ) {
        let result = result.map_err(Into::into);
        match &result {
            Err(error) if expected(error) => {
                self.seen.push(format!("{label}: {error}"));
            }
            other => panic!("ATK-posix-seam-every-branch, {label}: got {other:?}"),
        }
    }

    /// Records a branch whose answer is not a refusal.
    fn answered(&mut self, label: &str, answer: &str) {
        self.seen.push(format!("{label}: {answer}"));
    }
}

impl Drop for Branches {
    fn drop(&mut self) {
        for line in &self.seen {
            evidence(&format!("SEAM BRANCH {line}"));
        }
    }
}

// Row `ATK-posix-seam-every-branch`: every error the adapter maps, through
// every primitive, gives the typed `ScopeError` the platform table names.
#[test]
#[allow(clippy::too_many_lines, reason = "one case per branch of the adapter")]
fn atk_posix_seam_every_branch() {
    let row = "ATK-posix-seam-every-branch";
    if !seam_here(row) {
        return;
    }
    let mut branches = Branches::default();
    let sandbox = workspace("everybranch");
    let inside = sandbox.inside();
    fs::write(inside.join("f.txt"), b"f").unwrap();
    fs::create_dir(inside.join("d")).unwrap();
    symlink_dir(&inside.join("l"), &inside.join("d")).unwrap();
    let root = sandbox.root();
    let open_root = || ScopedDir::open_root(&inside);

    // The root.
    for (errno, expected, label) in [
        (
            Errno::Loop,
            is_denied_reparse as fn(&ScopeError) -> bool,
            "open_root: open ELOOP",
        ),
        (
            Errno::NotDirectory,
            is_denied_reparse,
            "open_root: open ENOTDIR, a directory in its place",
        ),
        (Errno::NoEntry, is_not_found, "open_root: open ENOENT"),
        (Errno::Access, is_io, "open_root: open EACCES"),
    ] {
        let installed = install(Script::new().fail(When::call(Call::Open), errno));
        branches.refused(label, open_root(), expected);
        drop(installed);
    }
    let installed =
        install(Script::new().fail(When::call(Call::Open), Errno::NotDirectory));
    branches.refused(
        "open_root: open ENOTDIR of a file",
        ScopedDir::open_root(&inside.join("f.txt")),
        is_not_a_directory,
    );
    drop(installed);
    let installed =
        install(Script::new().fail(When::call(Call::Open), Errno::NotDirectory));
    branches.refused(
        "open_root: open ENOTDIR of a link",
        ScopedDir::open_root(&inside.join("l")),
        is_denied_reparse,
    );
    drop(installed);
    let installed = install(Script::new().fail(When::call(Call::Fstat), Errno::Access));
    branches.refused("open_root: fstat fails", open_root(), is_io);
    drop(installed);
    let installed = install(Script::new().remote_volume());
    branches.refused("open_root: a remote volume", open_root(), is_unsupported);
    drop(installed);
    let installed =
        install(Script::new().fail(When::call(Call::Fstatfs), Errno::Access));
    branches.refused("open_root: fstatfs fails", open_root(), is_unsupported);
    drop(installed);
    let installed =
        install(Script::new().fail(When::call(Call::Fdopendir), Errno::Access));
    branches.refused(
        "open_root: the entries cannot be read",
        open_root(),
        is_unsupported,
    );
    drop(installed);
    if mount_ids() {
        let installed =
            install(Script::new().fail(When::call(Call::Statx), Errno::Access));
        branches.refused("open_root: statx fails", open_root(), is_unsupported);
        drop(installed);
        let installed = install(Script::new().without_mount_id());
        branches.refused("open_root: no STATX_MNT_ID", open_root(), is_unsupported);
        drop(installed);
    }

    // The walk.
    for (errno, expected, label) in [
        (
            Errno::Loop,
            is_denied_reparse as fn(&ScopeError) -> bool,
            "walk: openat ELOOP",
        ),
        (Errno::NoEntry, is_not_found, "walk: openat ENOENT"),
        (
            Errno::NameTooLong,
            is_denied_name,
            "walk: openat ENAMETOOLONG",
        ),
        (Errno::Access, is_io, "walk: openat EACCES"),
    ] {
        let installed =
            install(Script::new().fail(When::call(Call::Openat).named("src"), errno));
        branches.refused(label, root.open_parent(&APP), expected);
        drop(installed);
    }
    let installed = install(
        Script::new()
            .fail(When::call(Call::Openat).named("f.txt"), Errno::NotDirectory),
    );
    branches.refused(
        "walk: openat ENOTDIR of a file",
        root.open_parent(&["f.txt"]),
        is_not_a_directory,
    );
    drop(installed);
    let installed = install(
        Script::new().fail(When::call(Call::Openat).named("l"), Errno::NotDirectory),
    );
    branches.refused(
        "walk: openat ENOTDIR of a link",
        root.open_parent(&["l"]),
        is_denied_reparse,
    );
    drop(installed);
    // The entry was exchanged between the open and the second look: a
    // directory, or nothing, is in the name's place by then.
    for (name, label) in [
        ("d", "walk: openat ENOTDIR, a directory in its place"),
        ("gone", "walk: openat ENOTDIR, no entry in its place"),
    ] {
        let installed = install(
            Script::new()
                .fail(When::call(Call::Openat).named(name), Errno::NotDirectory),
        );
        branches.refused(label, root.open_parent(&[name]), is_denied_reparse);
        drop(installed);
    }
    let installed = install(
        Script::new().fail(When::call(Call::Openat).named("f.txt"), Errno::IsDirectory),
    );
    branches.refused(
        "walk: openat EISDIR",
        root.open_for_replace(&["f.txt"]),
        is_not_a_file,
    );
    drop(installed);
    let installed = install(Script::new().fail(When::call(Call::Fstat), Errno::Access));
    branches.refused("walk: fstat fails", root.open_parent(&APP), is_io);
    drop(installed);
    let installed = install(Script::new().other_device(When::call(Call::Fstat)));
    branches.refused(
        "walk: another device",
        root.open_parent(&APP),
        is_denied_reparse,
    );
    drop(installed);
    if mount_ids() {
        let installed = install(Script::new().other_mount(When::call(Call::Statx)));
        branches.refused(
            "walk: another mount",
            root.open_parent(&APP),
            is_denied_reparse,
        );
        drop(installed);
        let installed =
            install(Script::new().fail(When::call(Call::Statx), Errno::Access));
        branches.refused("walk: statx fails", root.open_parent(&APP), is_unsupported);
        drop(installed);
        let installed = install(Script::new().without_mount_id());
        branches.refused(
            "walk: no STATX_MNT_ID",
            root.open_parent(&APP),
            is_unsupported,
        );
        drop(installed);
    } else {
        not_run(
            &format!("{row}, the mount identifier"),
            "macOS has no mount identifier; the device alone identifies a mount",
        );
    }
    branches.refused("walk: a link", root.stat(&["l"]), is_denied_reparse);
    branches.refused(
        "walk: a directory for a file",
        root.open_read(&["d"]),
        is_not_a_file,
    );
    branches.refused(
        "walk: a file for a directory",
        root.list(&["f.txt"]),
        is_not_a_directory,
    );
    let installed =
        install(Script::new().fail(When::call(Call::Readdir), Errno::Access));
    branches.refused("real name: the scan fails", root.open_parent(&APP), is_io);
    drop(installed);
    let installed = install(Script::new().other_inode(When::call(Call::Fstat)));
    branches.refused(
        "real name: no entry",
        root.open_parent(&APP),
        is_denied_name,
    );
    drop(installed);

    // Creation, removal, directories, flushes.
    let parent = root.open_parent(&APP).unwrap();
    for (errno, expected, label) in [
        (
            Errno::Exists,
            is_already_exists as fn(&ScopeError) -> bool,
            "create: EEXIST",
        ),
        (Errno::Loop, is_denied_reparse, "create: ELOOP"),
        (Errno::Access, is_io, "create: EACCES"),
    ] {
        let installed =
            install(Script::new().fail(When::call(Call::Openat).named("n.vib"), errno));
        branches.refused(label, parent.create_new("n.vib"), expected);
        drop(installed);
    }
    branches.refused(
        "create: an existing name",
        create(&root, &["src", "app", "main.vib"]),
        is_already_exists,
    );
    let installed = install(
        Script::new().fail(When::call(Call::Fstatat).named("main.vib"), Errno::Access),
    );
    branches.refused(
        "remove: fstatat fails",
        parent.remove_file("main.vib"),
        is_io,
    );
    drop(installed);
    branches.refused(
        "remove: absent",
        parent.remove_file("absent.vib"),
        is_not_found,
    );
    let top = root.open_parent(&[]).unwrap();
    branches.refused("remove: a link", top.remove_file("l"), is_denied_reparse);
    branches.refused("remove: a directory", top.remove_file("d"), is_not_a_file);
    for (errno, expected, label) in [
        (
            Errno::Access,
            is_io as fn(&ScopeError) -> bool,
            "remove: unlinkat EACCES",
        ),
        (Errno::IsDirectory, is_not_a_file, "remove: unlinkat EISDIR"),
    ] {
        let installed = install(Script::new().fail(When::call(Call::Unlinkat), errno));
        branches.refused(label, top.remove_file("f.txt"), expected);
        drop(installed);
    }
    assert!(inside.join("f.txt").is_file(), "{row}: nothing removed");
    branches.refused(
        "mkdir: EEXIST",
        top.create_directory("d"),
        is_already_exists,
    );
    let installed =
        install(Script::new().fail(When::call(Call::Mkdirat), Errno::Access));
    branches.refused("mkdir: EACCES", top.create_directory("e"), is_io);
    drop(installed);
    let installed = install(Script::new().fail(When::call(Call::Fsync), Errno::Access));
    branches.refused("directory flush: fsync fails", parent.flush(), is_io);
    drop(installed);
    let mut created = parent.create_new("flushed.vib").unwrap();
    let installed = install(Script::new().fail(When::call(Call::Fsync), Errno::Access));
    branches.refused("file flush: fsync fails", created.flush(), is_io);
    drop(installed);
    if full_fsync() {
        let installed =
            install(Script::new().fail(When::call(Call::FullFsync), Errno::Access));
        branches.refused("file flush: F_FULLFSYNC fails", created.flush(), is_io);
        drop(installed);
        let installed =
            install(Script::new().fail(When::call(Call::FullFsync), Errno::Access));
        branches.refused("directory flush: F_FULLFSYNC fails", parent.flush(), is_io);
        drop(installed);
    }

    // The preflight.
    let installed = install(
        Script::new().fail(When::call(Call::Fstatat).named("main.vib"), Errno::Access),
    );
    branches.refused(
        "preflight: fstatat fails",
        parent.preflight("main.vib"),
        is_io,
    );
    drop(installed);
    branches.refused("preflight: a link", top.preflight("l"), is_denied_reparse);
    branches.refused("preflight: a directory", top.preflight("d"), is_not_a_file);
    let installed = install(Script::new().other_device(When::call(Call::Fstatat)));
    branches.refused(
        "preflight: another device",
        parent.preflight("main.vib"),
        is_denied_reparse,
    );
    drop(installed);
    if mount_ids() {
        let installed = install(Script::new().other_mount(When::call(Call::Statx)));
        branches.refused(
            "preflight: another mount",
            parent.preflight("main.vib"),
            is_denied_reparse,
        );
        drop(installed);
        let installed = install(Script::new().without_mount_id());
        branches.refused(
            "preflight: no STATX_MNT_ID",
            parent.preflight("main.vib"),
            is_unsupported,
        );
        drop(installed);
    }
    fs::hard_link(inside.join("f.txt"), app_dir(&sandbox).join("twice.vib")).unwrap();
    branches.refused(
        "preflight: two links",
        parent.preflight("twice.vib"),
        is_denied,
    );
    parent.preflight("absent.vib").unwrap();
    branches.answered("preflight: absent", "passes");

    // The rename.
    let stage = || {
        let _ = fs::remove_file(app_dir(&sandbox).join(reserved("new.vib")));
        let mut staged = parent.create_for_publish(&reserved("new.vib")).unwrap();
        staged.write_all(NEW).unwrap();
        staged
    };
    let mut staged = stage();
    branches.refused(
        "rename: a leaf the profile refuses",
        staged.rename_into(&parent, "a/b", RenameMode::Replace),
        is_denied_name,
    );
    let installed = install(Script::new().fail(When::call(Call::Fstat), Errno::Access));
    branches.refused(
        "rename: fstat fails",
        staged.rename_into(&parent, "new.vib", RenameMode::Replace),
        is_io,
    );
    drop(installed);
    let source = reserved("new.vib");
    let installed = install(
        Script::new().fail(When::call(Call::Fstatat).named(&source), Errno::NoEntry),
    );
    branches.refused(
        "rename: the source is gone",
        staged.rename_into(&parent, "new.vib", RenameMode::Replace),
        is_not_found,
    );
    drop(installed);
    let installed =
        install(Script::new().other_inode(When::call(Call::Fstatat).named(&source)));
    branches.refused(
        "rename: the source is another object",
        staged.rename_into(&parent, "new.vib", RenameMode::Replace),
        is_denied,
    );
    drop(installed);
    for (call, mode, errno, expected, label) in [
        (
            Call::Renameat,
            RenameMode::Replace,
            Errno::CrossDevice,
            is_denied_reparse as fn(&ScopeError) -> bool,
            "rename: renameat EXDEV",
        ),
        (
            Call::Renameat,
            RenameMode::Replace,
            Errno::IsDirectory,
            is_not_a_file,
            "rename: renameat EISDIR",
        ),
        (
            Call::Renameat,
            RenameMode::Replace,
            Errno::Access,
            is_io,
            "rename: renameat EACCES",
        ),
        (
            Call::RenameExclusive,
            RenameMode::NoReplace,
            Errno::Exists,
            is_already_exists,
            "rename: no-replace EEXIST",
        ),
        (
            Call::RenameExclusive,
            RenameMode::NoReplace,
            Errno::Invalid,
            is_unsupported,
            "rename: no-replace EINVAL",
        ),
        (
            Call::RenameExclusive,
            RenameMode::NoReplace,
            Errno::NotSupported,
            is_unsupported,
            "rename: no-replace ENOTSUP",
        ),
        (
            Call::RenameExclusive,
            RenameMode::NoReplace,
            Errno::CrossDevice,
            is_denied_reparse,
            "rename: no-replace EXDEV",
        ),
    ] {
        let installed = install(Script::new().fail(When::call(call), errno));
        branches.refused(
            label,
            staged.rename_into(&parent, "new.vib", mode),
            expected,
        );
        drop(installed);
    }
    drop(staged);
    let mut staged = stage();
    staged
        .rename_into(&parent, "new.vib", RenameMode::NoReplace)
        .unwrap();
    branches.answered("rename: no-replace into an absent name", "renamed");

    // The lock and the identity check.
    let installed =
        install(Script::new().fail(When::call(Call::Flock), Errno::WouldBlock));
    branches.refused(
        "lock: EWOULDBLOCK",
        staged.lock(LockMode::Exclusive),
        |error| matches!(error, ScopeError::Busy),
    );
    drop(installed);
    let installed = install(Script::new().fail(When::call(Call::Flock), Errno::Access));
    branches.refused("lock: EACCES", staged.lock(LockMode::Shared), is_io);
    drop(installed);
    let installed = install(Script::new().fail(When::call(Call::Fstat), Errno::Access));
    branches.refused(
        "is_still: fstat fails",
        staged.is_still(&parent, "new.vib"),
        is_io,
    );
    drop(installed);
    let installed = install(
        Script::new().fail(When::call(Call::Fstatat).named("new.vib"), Errno::Access),
    );
    branches.refused(
        "is_still: fstatat fails",
        staged.is_still(&parent, "new.vib"),
        is_io,
    );
    drop(installed);
    assert!(
        !staged.is_still(&parent, "absent.vib").unwrap(),
        "{row}: no entry"
    );
    branches.answered("is_still: no entry", "false");

    // The listing, the close, and the standard stream's kind.
    let listing = root.list(&APP).unwrap();
    let installed =
        install(Script::new().fail(When::call(Call::Readdir), Errno::Access));
    branches.refused("entries: readdir fails", listing.entries(), is_io);
    drop(installed);
    let file = fs::File::open(inside.join("f.txt")).unwrap();
    let installed = install(Script::new().fail(When::call(Call::Close), Errno::Access));
    let closed = close(file);
    drop(installed);
    assert!(closed.is_err(), "{row}: the close's failure is reported");
    branches.answered("close: close fails", "reported");
    let file = fs::File::open(inside.join("f.txt")).unwrap();
    let installed = install(Script::new().fail(When::call(Call::Fstat), Errno::Access));
    assert!(
        !is_regular_file(&file),
        "{row}: unknown is not a regular file"
    );
    drop(installed);
    branches.answered("is_regular_file: fstat fails", "false");
    not_unicode(&mut branches, &sandbox, &root);
}

/// A script, the refusal it leads to, and what it stands for.
type Refused = (Script, fn(&ScopeError) -> bool, &'static str);

/// The scripts both removals of a held object refuse in the same way, each
/// failing before the removal is asked of the system.
fn refused_before_the_removal() -> Vec<Refused> {
    let look = || When::call(Call::Fstatat);
    let mut cases: Vec<Refused> = vec![
        (
            Script::new().fail(When::call(Call::Fstat), Errno::Access),
            is_io as fn(&ScopeError) -> bool,
            "fstat of the held object fails",
        ),
        (
            Script::new().fail(When::call(Call::Fdopendir), Errno::Access),
            is_io,
            "the scan fails",
        ),
        (
            Script::new().fail(look(), Errno::Access),
            is_io,
            "fstatat fails",
        ),
        (
            Script::new().fail(look(), Errno::NoEntry),
            is_not_found,
            "absent",
        ),
        (
            Script::new().other_inode(look()),
            is_denied,
            "another object",
        ),
        (
            Script::new().other_device(look()),
            is_denied_reparse,
            "another device",
        ),
    ];
    if mount_ids() {
        cases.push((
            Script::new().other_mount(When::call(Call::Statx)),
            is_denied_reparse,
            "another mount",
        ));
        cases.push((
            Script::new().without_mount_id(),
            is_unsupported,
            "no STATX_MNT_ID",
        ));
    }
    cases
}

// Row `ATK-posix-remove-empty-branches`: every refusal of the removal of a
// held directory, and what an exchange before the call leaves.
#[test]
fn atk_posix_remove_empty_branches() {
    let row = "ATK-posix-remove-empty-branches";
    if !seam_here(row) {
        return;
    }
    let mut branches = Branches::default();
    let sandbox = workspace("removeemptybranches");
    let app = app_dir(&sandbox);
    let directory = app.join("g");
    fs::create_dir(&directory).unwrap();
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    let held = || root.open_parent(&["src", "app", "g"]).unwrap();

    for (script, expected, label) in refused_before_the_removal() {
        let generation = held();
        let installed = install(script);
        let removed = parent.remove_empty("g", generation);
        let log = installed.log();
        drop(installed);
        branches.refused(&format!("remove_empty: {label}"), removed, expected);
        assert_eq!(count(&log, Call::RemoveDirectory), 0, "{row}: {label}");
    }
    for (errno, expected, label) in [
        (
            Errno::NotEmpty,
            is_not_empty as fn(&ScopeError) -> bool,
            "remove_empty: ENOTEMPTY",
        ),
        (Errno::Exists, is_not_empty, "remove_empty: EEXIST"),
        (
            Errno::NotDirectory,
            is_not_a_directory,
            "remove_empty: ENOTDIR",
        ),
        (Errno::Access, is_io, "remove_empty: EACCES"),
    ] {
        let generation = held();
        let installed =
            install(Script::new().fail(When::call(Call::RemoveDirectory), errno));
        let removed = parent.remove_empty("g", generation);
        drop(installed);
        branches.refused(label, removed, expected);
    }
    assert!(directory.is_dir(), "{row}: nothing removed");

    // Renamed between the scan and the look: the object is the held one, and
    // the stored name the scan read is not the one asked for.
    let generation = held();
    let (from, to) = (directory.clone(), app.join("h"));
    let installed =
        install(Script::new().before(When::call(Call::Fstatat), move || {
            fs::rename(&from, &to).unwrap();
        }));
    let removed = parent.remove_empty("h", generation);
    drop(installed);
    branches.refused("remove_empty: another stored name", removed, is_denied_name);
    fs::rename(app.join("h"), &directory).unwrap();

    // Exchanged before the call for a directory with an entry, which stays,
    // and for an empty one, which goes: the recorded window.
    for (entry, label) in [(true, "with an entry"), (false, "empty")] {
        let generation = held();
        let (from, to) = (directory.clone(), app.join("moved"));
        let installed = install(Script::new().before(
            When::call(Call::RemoveDirectory),
            move || {
                fs::rename(&from, &to).unwrap();
                fs::create_dir(&from).unwrap();
                if entry {
                    fs::write(from.join("arrival"), OLD).unwrap();
                }
            },
        ));
        let removed = parent.remove_empty("g", generation);
        drop(installed);
        if entry {
            branches.refused("remove_empty: exchanged", removed, is_not_empty);
            assert_eq!(fs::read(directory.join("arrival")).unwrap(), OLD, "{row}");
            fs::remove_dir_all(&directory).unwrap();
        } else {
            removed.unwrap();
            branches.answered("remove_empty: exchanged for an empty one", "removed");
            assert!(!directory.exists(), "{row}: {label}");
        }
        assert!(app.join("moved").is_dir(), "{row}: {label}: the held one");
        fs::rename(app.join("moved"), &directory).unwrap();
    }
}

// Row `ATK-posix-remove-held-branches`: every refusal of the removal of a
// verified file, and an exchange before the call.
#[test]
fn atk_posix_remove_held_branches() {
    let row = "ATK-posix-remove-held-branches";
    if !seam_here(row) {
        return;
    }
    let mut branches = Branches::default();
    let sandbox = workspace("removeheldbranches");
    let app = app_dir(&sandbox);
    let main = main_vib(&sandbox);
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    let held = || root.open_read(&["src", "app", "main.vib"]).unwrap();

    for (script, expected, label) in refused_before_the_removal() {
        let file = held();
        let installed = install(script);
        let removed = file.remove_held(&parent, "main.vib");
        let log = installed.log();
        drop(installed);
        branches.refused(&format!("remove_held: {label}"), removed, expected);
        assert_eq!(count(&log, Call::Unlinkat), 0, "{row}: {label}");
    }
    let file = held();
    let installed =
        install(Script::new().fail(When::call(Call::Unlinkat), Errno::Access));
    let removed = file.remove_held(&parent, "main.vib");
    drop(installed);
    branches.refused("remove_held: unlinkat EACCES", removed, is_io);
    let created = parent.create_new("made").unwrap();
    let installed = install(Script::new());
    let removed = created.remove_held(&parent, "made");
    let log = installed.log();
    drop(installed);
    branches.refused("remove_held: a created file", removed, is_denied);
    assert_eq!(log, Vec::new(), "{row}: no call made");
    assert_eq!(fs::read(&main).unwrap(), OLD, "{row}: nothing removed");

    let file = held();
    let (from, to) = (main.clone(), app.join("moved.vib"));
    let installed =
        install(Script::new().before(When::call(Call::Fstatat), move || {
            fs::rename(&from, &to).unwrap();
        }));
    let removed = file.remove_held(&parent, "moved.vib");
    drop(installed);
    branches.refused("remove_held: another stored name", removed, is_denied_name);
    fs::rename(app.join("moved.vib"), &main).unwrap();

    // Exchanged before the call for an empty directory, which stays.
    let file = held();
    let (from, to) = (main.clone(), app.join("moved.vib"));
    let installed =
        install(Script::new().before(When::call(Call::Unlinkat), move || {
            fs::rename(&from, &to).unwrap();
            fs::create_dir(&from).unwrap();
        }));
    let removed = file.remove_held(&parent, "main.vib");
    drop(installed);
    assert!(removed.is_err(), "{row}: a directory is no file");
    assert!(main.is_dir(), "{row}: the directory kept");
    assert_eq!(fs::read(app.join("moved.vib")).unwrap(), OLD, "{row}");
}

// Row `ATK-posix-held-state-branches`: the failures of the execute
// permission and of the comparison of two directories.
#[test]
fn atk_posix_held_state_branches() {
    let row = "ATK-posix-held-state-branches";
    if !seam_here(row) {
        return;
    }
    let mut branches = Branches::default();
    let sandbox = workspace("heldstatebranches");
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    let program = parent.create_new("program").unwrap();
    for (call, label) in [
        (Call::Fstat, "make_executable: fstat fails"),
        (Call::Fchmod, "make_executable: fchmod fails"),
    ] {
        let installed = install(Script::new().fail(When::call(call), Errno::Access));
        let made = program.make_executable();
        drop(installed);
        branches.refused(label, made, is_io);
        assert!(!program.owner_executable().unwrap(), "{row}: {label}");
    }
    let installed = install(Script::new());
    program.make_executable().unwrap();
    assert_eq!(installed.calls(), [Call::Fstat, Call::Fchmod], "{row}");
    drop(installed);
    let read = root.open_read(&["src", "app", "main.vib"]).unwrap();
    let installed = install(Script::new());
    let made = read.make_executable();
    let log = installed.log();
    drop(installed);
    branches.refused("make_executable: an opened file", made, is_denied);
    assert_eq!(log, Vec::new(), "{row}: no call made");
    let installed = install(Script::new().fail(When::call(Call::Fstat), Errno::Access));
    let answer = program.owner_executable();
    drop(installed);
    branches.refused("owner_executable: fstat fails", answer, is_io);

    let fresh = root.open_parent(&APP).unwrap();
    for nth in [1, 2] {
        let look = || When::call(Call::Fstat).nth(nth);
        let installed = install(Script::new().fail(look(), Errno::Access));
        let answer = parent.same_directory(&fresh);
        drop(installed);
        branches.refused("same_directory: fstat fails", answer, is_io);
        for script in [
            Script::new().other_inode(look()),
            Script::new().other_device(look()),
        ] {
            let installed = install(script);
            let answer = parent.same_directory(&fresh);
            drop(installed);
            assert!(!answer.unwrap(), "{row}: another object");
        }
    }
    branches.answered("same_directory: another inode or device", "false");
    assert!(parent.same_directory(&fresh).unwrap(), "{row}: untouched");
}

/// The listing of a directory holding a name that is not UTF-8, which Linux
/// stores and macOS refuses to create.
fn not_unicode(branches: &mut Branches, sandbox: &Sandbox, root: &ScopedDir) {
    let row = "ATK-posix-seam-every-branch, a name that is not UTF-8";
    let directory: PathBuf = sandbox.inside().join("bytes");
    fs::create_dir(&directory).unwrap();
    if let Err(reason) = write_non_utf8(&directory) {
        return not_run(row, &reason);
    }
    branches.refused(
        "entries: a name that is not UTF-8",
        root.list(&["bytes"]).unwrap().entries(),
        |error| matches!(error, ScopeError::NotUnicode),
    );
}

#[cfg(unix)]
fn write_non_utf8(directory: &std::path::Path) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    fs::write(directory.join(OsStr::from_bytes(b"\xff.vib")), b"").map_err(|error| {
        format!("the volume refuses a name that is not UTF-8: {error}")
    })
}

#[cfg(not(unix))]
fn write_non_utf8(_directory: &std::path::Path) -> Result<(), String> {
    Err("not reached: the seam rows return first".to_owned())
}
