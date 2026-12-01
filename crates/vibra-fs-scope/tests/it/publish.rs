//! The rows of the publish primitive on the real filesystem. `D` is the
//! scoped root (`Sandbox::inside`), holding `src/app/main.vib` with known
//! bytes; `outside` is the sibling the attacks aim at.
//!
//! [`publish`] is the caller's sequence the crate documents: the destination
//! opened for its real names and link count, the preflight, the reserved file
//! created, written, and flushed, the rename, the identity check, and the
//! directory's flush. A row stops it at a chosen point to stand for a failure
//! there. Each row first asks [`vibra_fs_scope::supported`] and prints
//! `NOT RUN <row>: no scoped directory adapter` where there is none.

use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use vibra_fs_scope::{
    LockMode, RenameMode, ScopeError, ScopedDir, ScopedFile, ScopedParent, WalkError,
    supported,
};

use crate::{
    NoChildStarting, SECRET, Sandbox, assert_denied, case_insensitive,
    is_already_exists, is_denied_name, is_denied_reparse, is_not_a_file, not_run,
    read_opened, short_name, start_child, symlink_dir, symlink_file,
};

const OLD: &[u8] = b"the old document\n";
const NEW: &[u8] = b"the new document, longer than the old one\n";
const APP: [&str; 2] = ["src", "app"];
const LOCK: &str = ".vibra-lock";

/// The reserved name of a destination's leaf, as the engine derives it.
fn reserved(leaf: &str) -> String {
    format!(".{leaf}.vibra-publish")
}

/// Whether the row can run here; prints its NOT RUN line otherwise.
fn gate(row: &str) -> bool {
    if supported() {
        true
    } else {
        not_run(row, "no scoped directory adapter");
        false
    }
}

/// A sandbox whose root `D` holds `src/app/main.vib` with [`OLD`].
fn workspace(case: &str) -> Sandbox {
    let sandbox = Sandbox::new(case);
    fs::create_dir_all(app_dir(&sandbox)).unwrap();
    fs::write(main_vib(&sandbox), OLD).unwrap();
    sandbox
}

fn app_dir(sandbox: &Sandbox) -> PathBuf {
    sandbox.inside().join("src").join("app")
}

fn main_vib(sandbox: &Sandbox) -> PathBuf {
    app_dir(sandbox).join("main.vib")
}

/// The names in `src/app`, sorted.
fn app_listing(sandbox: &Sandbox) -> Vec<String> {
    let mut names = fs::read_dir(app_dir(sandbox))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    names.sort();
    names
}

/// Sets or clears the read-only attribute of `path`.
#[cfg(windows)]
#[allow(
    clippy::permissions_set_readonly_false,
    reason = "on Windows this clears the read-only attribute and nothing else"
)]
fn set_read_only(path: &Path, read_only: bool) {
    let mut permissions = fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(read_only);
    fs::set_permissions(path, permissions).unwrap();
}

/// Where a row stops the caller's sequence, standing for a failure there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Point {
    /// After the reserved file is created, before any byte is written.
    BeforeWrite,
    /// After half the bytes are written: the write failed.
    HalfWritten,
    /// After every byte is written: the flush failed.
    FlushFailed,
    /// After the flush, before the rename.
    BeforeRename,
}

/// Why the caller's sequence stopped.
#[derive(Debug)]
enum Stopped {
    /// The adapter refused or failed.
    Scope(ScopeError),
    /// The destination's real names differ from the request.
    Alias(Vec<String>),
    /// The destination has more than one link.
    Links(u32),
    /// The destination does not name the staged object after the rename.
    NotStaged,
    /// The row stopped the sequence at this point.
    Hook(Point),
}

impl From<ScopeError> for Stopped {
    fn from(error: ScopeError) -> Self {
        Self::Scope(error)
    }
}

impl From<WalkError> for Stopped {
    fn from(error: WalkError) -> Self {
        Self::Scope(error.error)
    }
}

/// The caller's sequence: publishes `bytes` under `directory/leaf` with
/// `mode`, stopping at `stop`. On success it returns the kept handle on the
/// staged file, now the destination.
fn publish(
    root: &ScopedDir,
    directory: &[&str],
    leaf: &str,
    bytes: &[u8],
    mode: RenameMode,
    stop: Option<Point>,
) -> Result<ScopedFile, Stopped> {
    let mut request = directory.to_vec();
    request.push(leaf);
    if mode == RenameMode::Replace {
        let destination = root.open_for_replace(&request)?;
        let same = destination
            .real_names()
            .iter()
            .map(String::as_str)
            .eq(request.iter().copied());
        if !same {
            return Err(Stopped::Alias(destination.real_names().to_vec()));
        }
        if destination.links() > 1 {
            return Err(Stopped::Links(destination.links()));
        }
        // A rename over a name this handle holds would fail: it does not
        // share delete access.
        drop(destination);
    }
    let parent = root.open_parent(directory)?;
    parent.preflight(leaf)?;
    let mut staged = parent.create_for_publish(&reserved(leaf))?;
    let hook = |point: Point| {
        if stop == Some(point) {
            Err(Stopped::Hook(point))
        } else {
            Ok(())
        }
    };
    hook(Point::BeforeWrite)?;
    let half = bytes.len() / 2;
    staged.write_all(&bytes[..half])?;
    hook(Point::HalfWritten)?;
    staged.write_all(&bytes[half..])?;
    hook(Point::FlushFailed)?;
    staged.flush()?;
    hook(Point::BeforeRename)?;
    staged.rename_into(&parent, leaf, mode)?;
    if !staged.is_still(&parent, leaf)? {
        return Err(Stopped::NotStaged);
    }
    parent.flush()?;
    Ok(staged)
}

// Row "publish replaces".
#[test]
fn publish_replaces() {
    if !gate("publish replaces") {
        return;
    }
    let sandbox = workspace("replaces");
    let root = sandbox.root();
    let staged =
        publish(&root, &APP, "main.vib", NEW, RenameMode::Replace, None).unwrap();
    assert_eq!(fs::read(main_vib(&sandbox)).unwrap(), NEW);
    let parent = root.open_parent(&APP).unwrap();
    assert!(staged.is_still(&parent, "main.vib").unwrap());
    assert_eq!(staged.real_names(), ["src", "app", "main.vib"]);
    assert_eq!(
        app_listing(&sandbox),
        ["main.vib"],
        "no reserved file remains"
    );
}

// Row "publish creates".
#[test]
fn publish_creates() {
    if !gate("publish creates") {
        return;
    }
    let sandbox = workspace("creates");
    fs::remove_file(main_vib(&sandbox)).unwrap();
    let root = sandbox.root();
    let staged =
        publish(&root, &APP, "main.vib", NEW, RenameMode::NoReplace, None).unwrap();
    drop(staged);
    assert_eq!(fs::read(main_vib(&sandbox)).unwrap(), NEW);
    assert_eq!(app_listing(&sandbox), ["main.vib"]);
}

// Row `ATK-publish-failure-before-rename`, and the positions of "the
// destination's name never refers to a partial document": a failure before
// the write, after a partial write, at the flush, and after the flush before
// the rename leave the old bytes; after the rename the name holds the new.
#[test]
fn atk_publish_failure_before_rename() {
    let row = "ATK-publish-failure-before-rename";
    if !gate(row) {
        return;
    }
    let half = NEW.len() / 2;
    for (point, staged_bytes) in [
        (Point::BeforeWrite, &NEW[..0]),
        (Point::HalfWritten, &NEW[..half]),
        (Point::FlushFailed, NEW),
        (Point::BeforeRename, NEW),
    ] {
        let sandbox = workspace("failure");
        let before = sandbox.inside_snapshot();
        let root = sandbox.root();
        let stopped = publish(
            &root,
            &APP,
            "main.vib",
            NEW,
            RenameMode::Replace,
            Some(point),
        );
        assert!(
            matches!(stopped, Err(Stopped::Hook(at)) if at == point),
            "{row} at {point:?}: {stopped:?}"
        );
        assert_eq!(
            fs::read(main_vib(&sandbox)).unwrap(),
            OLD,
            "{row} at {point:?}: the destination holds the old bytes"
        );
        let leftover = app_dir(&sandbox).join(reserved("main.vib"));
        assert_eq!(
            fs::read(&leftover).unwrap(),
            staged_bytes,
            "{row} at {point:?}: the reserved file holds a prefix of the new bytes"
        );
        let mut after = sandbox.inside_snapshot();
        after.remove(&leftover);
        assert_eq!(after, before, "{row} at {point:?}: nothing else changed");
    }
    // Against: after the rename the name holds the new bytes.
    let sandbox = workspace("failureafter");
    let root = sandbox.root();
    drop(publish(&root, &APP, "main.vib", NEW, RenameMode::Replace, None).unwrap());
    assert_eq!(fs::read(main_vib(&sandbox)).unwrap(), NEW);
}

// Row `ATK-publish-reader-keeps-old-bytes`.
#[test]
fn atk_publish_reader_keeps_old_bytes() {
    let row = "ATK-publish-reader-keeps-old-bytes";
    if !gate(row) {
        return;
    }
    let sandbox = workspace("reader");
    // The standard library shares read, write, and delete access.
    let mut reader = fs::File::open(main_vib(&sandbox)).unwrap();
    let mut first = [0_u8; 4];
    reader.read_exact(&mut first).unwrap();
    let root = sandbox.root();
    drop(publish(&root, &APP, "main.vib", NEW, RenameMode::Replace, None).unwrap());
    let mut rest = Vec::new();
    reader.read_to_end(&mut rest).unwrap();
    let mut held = first.to_vec();
    held.extend(rest);
    assert_eq!(
        held, OLD,
        "{row}: the held handle reads the old bytes to its end"
    );
    assert_eq!(
        fs::read(main_vib(&sandbox)).unwrap(),
        NEW,
        "{row}: a new open reads the new bytes"
    );
}

// Row `ATK-publish-read-only-destination`: the attribute is set after the
// preflight, so the rename itself meets it. The platform table's Windows
// entry; on Linux and macOS the mode does not protect the name, which the row
// `posix::atk_posix_read_only_destination` asserts.
#[cfg(windows)]
#[test]
fn atk_publish_read_only_destination() {
    let row = "ATK-publish-read-only-destination";
    if !gate(row) {
        return;
    }
    let sandbox = workspace("readonly");
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    parent.preflight("main.vib").unwrap();
    let mut staged = parent.create_for_publish(&reserved("main.vib")).unwrap();
    staged.write_all(NEW).unwrap();
    staged.flush().unwrap();
    set_read_only(&main_vib(&sandbox), true);
    let renamed = staged.rename_into(&parent, "main.vib", RenameMode::Replace);
    assert!(
        matches!(renamed, Err(ScopeError::Io(_))),
        "{row}: the rename fails, got {renamed:?}"
    );
    assert_eq!(
        fs::read(main_vib(&sandbox)).unwrap(),
        OLD,
        "{row}: unchanged"
    );
    // The caller closes the staged handle, then removes the reserved file.
    drop(staged);
    parent.remove_file(&reserved("main.vib")).unwrap();
    assert_eq!(
        app_listing(&sandbox),
        ["main.vib"],
        "{row}: the reserved file is removed"
    );
    set_read_only(&main_vib(&sandbox), false);
}

/// One way to move a staged file into a name that must not exist. `exists`
/// is the check a check-then-rename would make, and `arrive` is a file that
/// appears after it.
type NoReplace = fn(
    &mut ScopedFile,
    &ScopedParent<'_>,
    &str,
    &dyn Fn() -> bool,
    &dyn Fn(),
) -> Result<(), ScopeError>;

/// The adapter's no-replace rename: one call.
fn one_call(
    staged: &mut ScopedFile,
    parent: &ScopedParent<'_>,
    leaf: &str,
    _exists: &dyn Fn() -> bool,
    arrive: &dyn Fn(),
) -> Result<(), ScopeError> {
    arrive();
    staged.rename_into(parent, leaf, RenameMode::NoReplace)
}

/// The hook the row must catch: a check followed by a replacing rename.
fn check_then_replace(
    staged: &mut ScopedFile,
    parent: &ScopedParent<'_>,
    leaf: &str,
    exists: &dyn Fn() -> bool,
    arrive: &dyn Fn(),
) -> Result<(), ScopeError> {
    if exists() {
        return Err(ScopeError::AlreadyExists);
    }
    arrive();
    staged.rename_into(parent, leaf, RenameMode::Replace)
}

/// The expectations of `ATK-publish-rename-no-replace` under `rename`:
/// into an absent `new.vib` the staged file is created; into a `new.vib`
/// that arrives the rename is `AlreadyExists` and both files keep their
/// bytes. `Err` names the first expectation that failed.
fn no_replace_row(rename: NoReplace) -> Result<(), String> {
    let sandbox = workspace("noreplace");
    let new_vib = app_dir(&sandbox).join("new.vib");
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    let exists = || new_vib.exists();

    let mut staged = parent.create_for_publish(&reserved("new.vib")).unwrap();
    staged.write_all(NEW).unwrap();
    staged.flush().unwrap();
    rename(&mut staged, &parent, "new.vib", &exists, &|| {})
        .map_err(|error| format!("into an absent name: {error}"))?;
    drop(staged);
    if fs::read(&new_vib).unwrap() != NEW {
        return Err("the absent name does not hold the staged bytes".to_owned());
    }

    fs::remove_file(&new_vib).unwrap();
    let mut staged = parent.create_for_publish(&reserved("new.vib")).unwrap();
    staged.write_all(NEW).unwrap();
    staged.flush().unwrap();
    let arrive = || fs::write(&new_vib, b"an arrival").unwrap();
    let second = rename(&mut staged, &parent, "new.vib", &exists, &arrive);
    drop(staged);
    if !matches!(second, Err(ScopeError::AlreadyExists)) {
        return Err(format!("into an arrival: {second:?}"));
    }
    if fs::read(&new_vib).unwrap() != b"an arrival" {
        return Err("the arrival was overwritten".to_owned());
    }
    if fs::read(app_dir(&sandbox).join(reserved("new.vib"))).unwrap() != NEW {
        return Err("the reserved file changed".to_owned());
    }
    Ok(())
}

// Row `ATK-publish-rename-no-replace`, and the positions of "a created
// document replaces nothing".
#[test]
fn atk_publish_rename_no_replace() {
    let row = "ATK-publish-rename-no-replace";
    if !gate(row) {
        return;
    }
    if let Err(failed) = no_replace_row(one_call) {
        panic!("{row}: {failed}");
    }
    assert!(
        no_replace_row(check_then_replace).is_err(),
        "{row}: a check followed by a replacing rename passes the row"
    );
}

// Row `ATK-publish-lock-identity`.
#[test]
fn atk_publish_lock_identity() {
    let row = "ATK-publish-lock-identity";
    if !gate(row) {
        return;
    }
    let sandbox = Sandbox::new("lockidentity");
    let lock_path = sandbox.inside().join(LOCK);
    fs::write(&lock_path, b"").unwrap();
    let root = sandbox.root();
    let holder = root.open_read(&[LOCK]).unwrap();
    holder.lock(LockMode::Exclusive).unwrap();
    let parent = root.open_parent(&[]).unwrap();
    assert!(
        holder.is_still(&parent, LOCK).unwrap(),
        "{row}: the name untouched"
    );

    // A hook replaces the name by another file.
    fs::rename(&lock_path, sandbox.inside().join("old-lock")).unwrap();
    fs::write(&lock_path, b"").unwrap();
    assert!(
        !holder.is_still(&parent, LOCK).unwrap(),
        "{row}: another file"
    );

    fs::remove_file(&lock_path).unwrap();
    assert!(!holder.is_still(&parent, LOCK).unwrap(), "{row}: no entry");

    fs::create_dir(&lock_path).unwrap();
    assert!(
        !holder.is_still(&parent, LOCK).unwrap(),
        "{row}: a directory"
    );
    fs::remove_dir(&lock_path).unwrap();

    match symlink_file(&lock_path, &sandbox.inside().join("old-lock")) {
        Ok(()) => assert!(!holder.is_still(&parent, LOCK).unwrap(), "{row}: a link"),
        Err(reason) => not_run(&format!("{row}, a link in the name's place"), &reason),
    }
}

// Row `ATK-publish-symlink-refused`.
#[test]
fn atk_publish_symlink_refused() {
    let row = "ATK-publish-symlink-refused";
    if !gate(row) {
        return;
    }
    let sandbox = workspace("symlink");
    fs::remove_dir_all(app_dir(&sandbox)).unwrap();
    if let Err(reason) = symlink_dir(&app_dir(&sandbox), &sandbox.outside()) {
        return not_run(row, &reason);
    }
    let inside = sandbox.inside_snapshot();
    let outside = sandbox.outside_snapshot();
    let root = sandbox.root();
    let lock = sandbox.lock_secret();
    assert_denied(root.open_parent(&APP), is_denied_reparse, row);
    let published = publish(&root, &APP, "main.vib", NEW, RenameMode::NoReplace, None);
    assert!(
        matches!(published, Err(Stopped::Scope(ScopeError::DeniedReparse))),
        "{row}: {published:?}"
    );
    drop(lock);
    assert_eq!(
        sandbox.inside_snapshot(),
        inside,
        "{row}: nothing created inside"
    );
    assert_eq!(
        sandbox.outside_snapshot(),
        outside,
        "{row}: nothing created outside"
    );
}

// Row `ATK-publish-alias-refused`: a case alias, and a short-name alias of a
// destination whose long name has one (`main.vib` is already an 8.3 name, so
// the volume gives it no other short name).
#[test]
fn atk_publish_alias_refused() {
    let row = "ATK-publish-alias-refused";
    if !gate(row) {
        return;
    }
    let sandbox = workspace("alias");
    let long = app_dir(&sandbox).join("longmodulename.vib");
    fs::write(&long, OLD).unwrap();
    let insensitive = case_insensitive(&app_dir(&sandbox));
    let before = sandbox.inside_snapshot();
    let root = sandbox.root();
    match insensitive {
        Ok(()) => {
            let published =
                publish(&root, &APP, "Main.vib", NEW, RenameMode::Replace, None);
            assert!(
                matches!(&published, Err(Stopped::Alias(real))
                    if real == &["src", "app", "main.vib"]),
                "{row}, case: {published:?}"
            );
            assert_eq!(
                sandbox.inside_snapshot(),
                before,
                "{row}, case: nothing created"
            );
        }
        Err(reason) => not_run(&format!("{row}, case"), &reason),
    }
    match short_name(&long) {
        Ok(short) => {
            let published =
                publish(&root, &APP, &short, NEW, RenameMode::Replace, None);
            assert!(
                matches!(&published, Err(Stopped::Alias(real))
                    if real == &["src", "app", "longmodulename.vib"]),
                "{row}, short name {short}: {published:?}"
            );
            assert_eq!(
                sandbox.inside_snapshot(),
                before,
                "{row}, short: nothing created"
            );
        }
        Err(reason) => not_run(&format!("{row}, short name"), &reason),
    }
}

// Row `ATK-publish-hard-link-refused`.
#[test]
fn atk_publish_hard_link_refused() {
    let row = "ATK-publish-hard-link-refused";
    if !gate(row) {
        return;
    }
    let sandbox = workspace("hardlink");
    let other = sandbox.inside().join("other.vib");
    if let Err(error) = fs::hard_link(main_vib(&sandbox), &other) {
        return not_run(row, &error.to_string());
    }
    let before = sandbox.inside_snapshot();
    let root = sandbox.root();
    assert_eq!(
        root.open_for_replace(&["src", "app", "main.vib"])
            .unwrap()
            .links(),
        2
    );
    let published = publish(&root, &APP, "main.vib", NEW, RenameMode::Replace, None);
    assert!(
        matches!(published, Err(Stopped::Links(2))),
        "{row}: {published:?}"
    );
    assert_eq!(
        sandbox.inside_snapshot(),
        before,
        "{row}: both names unchanged"
    );
    assert_eq!(fs::read(&other).unwrap(), OLD);
}

// Row "reserved name exists".
#[test]
fn reserved_name_exists() {
    let row = "reserved name exists";
    if !gate(row) {
        return;
    }
    let sandbox = workspace("leftover");
    let leftover = app_dir(&sandbox).join(reserved("main.vib"));
    fs::write(&leftover, b"from a dead writer").unwrap();
    let root = sandbox.root();
    let published = publish(&root, &APP, "main.vib", NEW, RenameMode::Replace, None);
    assert!(
        matches!(published, Err(Stopped::Scope(ScopeError::AlreadyExists))),
        "{row}: {published:?}"
    );
    assert_eq!(fs::read(&leftover).unwrap(), b"from a dead writer");
    root.open_parent(&APP)
        .unwrap()
        .remove_file(&reserved("main.vib"))
        .unwrap();
    drop(publish(&root, &APP, "main.vib", NEW, RenameMode::Replace, None).unwrap());
    assert_eq!(fs::read(main_vib(&sandbox)).unwrap(), NEW);
    assert_eq!(app_listing(&sandbox), ["main.vib"]);
}

// Row `ATK-publish-remove-follows-no-link`.
#[test]
fn atk_publish_remove_follows_no_link() {
    let row = "ATK-publish-remove-follows-no-link";
    if !gate(row) {
        return;
    }
    let sandbox = workspace("removelink");
    let name = reserved("main.vib");
    let entry = app_dir(&sandbox).join(&name);
    let root = sandbox.root();
    match symlink_file(&entry, &sandbox.secret()) {
        Ok(()) => {
            let outside = sandbox.outside_snapshot();
            let lock = sandbox.lock_secret();
            let parent = root.open_parent(&APP).unwrap();
            assert_denied(parent.remove_file(&name), is_denied_reparse, row);
            drop(lock);
            assert!(
                fs::symlink_metadata(&entry)
                    .unwrap()
                    .file_type()
                    .is_symlink(),
                "{row}: the link is still there"
            );
            assert_eq!(
                sandbox.outside_snapshot(),
                outside,
                "{row}: the outside is unchanged"
            );
            assert_eq!(fs::read(sandbox.secret()).unwrap(), SECRET);
            fs::remove_file(&entry).unwrap();
        }
        Err(reason) => not_run(&format!("{row}, a link"), &reason),
    }
    fs::create_dir(&entry).unwrap();
    fs::write(entry.join("inner.vib"), OLD).unwrap();
    let before = sandbox.inside_snapshot();
    let parent = root.open_parent(&APP).unwrap();
    assert_denied(parent.remove_file(&name), is_not_a_file, row);
    assert_eq!(
        sandbox.inside_snapshot(),
        before,
        "{row}: the directory is unchanged"
    );
}

// Row `ATK-publish-directory-created-once`, and the positions of "nothing is
// created and then removed".
#[test]
fn atk_publish_directory_created_once() {
    let row = "ATK-publish-directory-created-once";
    if !gate(row) {
        return;
    }
    let sandbox = workspace("mkdir");
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    parent.create_directory("deep").unwrap();
    assert!(app_dir(&sandbox).join("deep").is_dir(), "{row}: created");
    fs::write(app_dir(&sandbox).join("deep").join("kept.vib"), OLD).unwrap();
    let before = sandbox.inside_snapshot();
    assert_denied(parent.create_directory("deep"), is_already_exists, row);
    assert_eq!(
        sandbox.inside_snapshot(),
        before,
        "{row}: the existing one is kept"
    );

    let sandbox = workspace("mkdircase");
    if let Err(reason) = case_insensitive(&app_dir(&sandbox)) {
        return not_run(&format!("{row}, a case alias"), &reason);
    }
    fs::create_dir(app_dir(&sandbox).join("Deep")).unwrap();
    fs::write(app_dir(&sandbox).join("deepfile"), OLD).unwrap();
    let before = sandbox.inside_snapshot();
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    assert_denied(parent.create_directory("deep"), is_already_exists, row);
    assert_denied(parent.create_directory("DEEPFILE"), is_already_exists, row);
    assert_eq!(sandbox.inside_snapshot(), before, "{row}: nothing replaced");
    assert_eq!(app_listing(&sandbox), ["Deep", "deepfile", "main.vib"]);
}

// Row "rename into another directory refused".
#[test]
fn rename_into_another_directory_refused() {
    let row = "rename into another directory refused";
    if !gate(row) {
        return;
    }
    let sandbox = workspace("renameaway");
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    let mut staged = parent.create_for_publish(&reserved("main.vib")).unwrap();
    staged.write_all(NEW).unwrap();
    staged.flush().unwrap();
    let before = sandbox.inside_snapshot();
    for leaf in ["..\\main.vib", "a\\b", "..", "src/main.vib", "C:main.vib"] {
        assert_denied(
            staged.rename_into(&parent, leaf, RenameMode::Replace),
            is_denied_name,
            &format!("{row}: {leaf:?}"),
        );
    }
    assert_eq!(sandbox.inside_snapshot(), before, "{row}: nothing moved");
}

fn is_denied(error: &ScopeError) -> bool {
    matches!(error, ScopeError::Denied)
}

// Row `ATK-publish-rename-needs-publish-creation`: least authority. A file a
// runtime driver creates (`create_new`), reads, or replaces carries no delete
// access, so no rename of it is ever attempted; only a file
// `create_for_publish` created is renamed.
#[test]
fn atk_publish_rename_needs_publish_creation() {
    let row = "ATK-publish-rename-needs-publish-creation";
    if !gate(row) {
        return;
    }
    let sandbox = workspace("renameauthority");
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    let mut created = parent.create_new("other.vib").unwrap();
    created.write_all(NEW).unwrap();
    created.flush().unwrap();
    assert!(
        !created.renamable(),
        "{row}: a created file is not renamable"
    );
    let mut read = root.open_read(&["src", "app", "main.vib"]).unwrap();
    assert!(!read.renamable(), "{row}: a read file is not renamable");
    let before = sandbox.inside_snapshot();
    for (case, file) in [("create_new", &mut created), ("open_read", &mut read)] {
        for (leaf, mode) in [
            ("main.vib", RenameMode::Replace),
            ("new.vib", RenameMode::NoReplace),
        ] {
            assert_denied(
                file.rename_into(&parent, leaf, mode),
                is_denied,
                &format!("{row}: {case} into {leaf}"),
            );
        }
    }
    drop((created, read));
    let mut replace = root.open_for_replace(&["src", "app", "main.vib"]).unwrap();
    assert!(
        !replace.renamable(),
        "{row}: a replace file is not renamable"
    );
    assert_denied(
        replace.rename_into(&parent, "new.vib", RenameMode::NoReplace),
        is_denied,
        &format!("{row}: open_for_replace into new.vib"),
    );
    drop(replace);
    assert_eq!(sandbox.inside_snapshot(), before, "{row}: nothing moved");
    assert_eq!(fs::read(main_vib(&sandbox)).unwrap(), OLD);
    // Against: the staged file of a publication is renamed.
    let mut staged = parent.create_for_publish(&reserved("new.vib")).unwrap();
    assert!(staged.renamable(), "{row}: a staged file is renamable");
    staged.write_all(NEW).unwrap();
    staged.flush().unwrap();
    staged
        .rename_into(&parent, "new.vib", RenameMode::NoReplace)
        .unwrap();
    assert_eq!(fs::read(app_dir(&sandbox).join("new.vib")).unwrap(), NEW);
    assert_eq!(app_listing(&sandbox), ["main.vib", "new.vib", "other.vib"]);
}

// Row "directory flush".
#[test]
fn directory_flush() {
    let row = "directory flush";
    if !gate(row) {
        return;
    }
    let sandbox = workspace("dirflush");
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    let mut staged = parent.create_for_publish(&reserved("main.vib")).unwrap();
    staged.write_all(NEW).unwrap();
    staged.flush().unwrap();
    staged
        .rename_into(&parent, "main.vib", RenameMode::Replace)
        .unwrap();
    parent.flush().unwrap();
    assert_eq!(fs::read(main_vib(&sandbox)).unwrap(), NEW);
}

/// The environment variable that turns [`child_process_helper`] into a lock
/// holder: `hold|<root>`, `spawn|<root>`, or `sleep|`.
const CHILD: &str = "VIBRA_FS_SCOPE_PUBLISH_CHILD";

/// Starts this test binary as a child running [`child_process_helper`] with
/// `task`; `held` is the caller's [`NoChildStarting`], when it holds it.
fn spawn_child(task: &str, stdout: Stdio, held: Option<&NoChildStarting>) -> Child {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "publish::child_process_helper",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, task)
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(Stdio::null());
    start_child(&mut command, held).unwrap()
}

/// Waits for the child's `LOCKED pid=<pid>;` line and returns the pid.
fn wait_locked(child: &mut Child) -> u32 {
    let stdout = child.stdout.take().unwrap();
    for line in BufReader::new(stdout).lines() {
        let line = line.unwrap();
        if let Some(rest) = line.split("LOCKED pid=").nth(1) {
            return rest.split(';').next().unwrap().parse().unwrap();
        }
    }
    panic!("the child exited without taking its lock");
}

/// Not a row: the body of the child processes the lock rows start. Without
/// [`CHILD`] it does nothing.
#[test]
fn child_process_helper() {
    let Ok(task) = std::env::var(CHILD) else {
        return;
    };
    let (mode, root) = task.split_once('|').unwrap();
    if mode == "sleep" {
        thread::sleep(Duration::from_secs(60));
        return;
    }
    let root = ScopedDir::open_root(Path::new(root)).unwrap();
    let holder = root.open_read(&[LOCK]).unwrap();
    holder.lock(LockMode::Exclusive).unwrap();
    let pid = if mode == "spawn" {
        spawn_child("sleep|", Stdio::null(), None).id()
    } else {
        std::process::id()
    };
    println!("LOCKED pid={pid};");
    thread::sleep(Duration::from_secs(60));
    drop(holder);
}

/// Ends the process `pid`, which this test started, while the test holds
/// `held`.
fn kill(pid: u32, held: &NoChildStarting) {
    #[cfg(windows)]
    let mut command = Command::new("taskkill");
    #[cfg(windows)]
    command.args(["/PID", &pid.to_string(), "/F"]);
    #[cfg(unix)]
    let mut command = Command::new("kill");
    #[cfg(unix)]
    command.args(["-9", &pid.to_string()]);
    command.stdout(Stdio::null()).stderr(Stdio::null());
    if let Ok(mut child) = start_child(&mut command, Some(held)) {
        let _ = child.wait();
    }
}

#[track_caller]
fn assert_busy_at_once(result: Result<(), ScopeError>, started: Instant, case: &str) {
    assert!(
        matches!(result, Err(ScopeError::Busy)),
        "{case}: {result:?}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "{case}: the refusal took {:?}",
        started.elapsed()
    );
}

// Row `ATK-publish-lock-shared-exclusive`, and the positions of "the lock
// dies with its holder". The row asserts the lock free after holders of
// this process are dropped and after a child holder ends, so it holds
// `NoChildStarting` through its last such assertion: a child another test
// is starting meanwhile would hold a copy of a dropped descriptor, and its
// lock, until it executes its program.
#[test]
fn atk_publish_lock_shared_exclusive() {
    let row = "ATK-publish-lock-shared-exclusive";
    if !gate(row) {
        return;
    }
    let sandbox = Sandbox::new("lockmodes");
    let lock_path = sandbox.inside().join(LOCK);
    fs::write(&lock_path, b"").unwrap();
    let root = sandbox.root();

    let quiet = NoChildStarting::hold();
    let first = root.open_read(&[LOCK]).unwrap();
    let second = root.open_read(&[LOCK]).unwrap();
    let third = root.open_read(&[LOCK]).unwrap();
    first.lock(LockMode::Shared).unwrap();
    second.lock(LockMode::Shared).unwrap();
    let started = Instant::now();
    assert_busy_at_once(third.lock(LockMode::Exclusive), started, row);
    drop((first, second));
    third.lock(LockMode::Exclusive).unwrap();
    let fourth = root.open_read(&[LOCK]).unwrap();
    let started = Instant::now();
    assert_busy_at_once(
        fourth.lock(LockMode::Shared),
        started,
        &format!("{row}, shared"),
    );
    drop((third, fourth));

    // A holder killed: the next holder proceeds, and no file was removed.
    let task = format!("hold|{}", sandbox.inside().display());
    let mut holder = spawn_child(&task, Stdio::piped(), Some(&quiet));
    wait_locked(&mut holder);
    let next = root.open_read(&[LOCK]).unwrap();
    let started = Instant::now();
    assert_busy_at_once(
        next.lock(LockMode::Exclusive),
        started,
        &format!("{row}, child"),
    );
    holder.kill().unwrap();
    holder.wait().unwrap();
    next.lock(LockMode::Exclusive).unwrap();
    drop(next);
    assert!(lock_path.is_file(), "{row}: no file removed");

    // A process the holder spawned outlives it, and a writer that follows the
    // holder's death locks at once. Windows releases the byte-range locks a
    // process took when that process ends, even while a child holds an
    // inherited handle, so this outcome cannot show whether it inherited one:
    // `windows::tests::no_handle_is_inheritable` in the crate checks the
    // inheritance flag of every handle the adapter opens.
    let task = format!("spawn|{}", sandbox.inside().display());
    let mut holder = spawn_child(&task, Stdio::piped(), Some(&quiet));
    let sleeper = wait_locked(&mut holder);
    holder.kill().unwrap();
    holder.wait().unwrap();
    let writer = root.open_read(&[LOCK]).unwrap();
    let locked = writer.lock(LockMode::Exclusive);
    kill(sleeper, &quiet);
    drop(quiet);
    assert!(
        locked.is_ok(),
        "{row}: the spawned child kept the lock: {locked:?}"
    );
    assert!(lock_path.is_file(), "{row}: no file removed");
}

// Row `ATK-publish-preflight-refusals`, and the positions of "the preflight
// refuses what is known to fail".
#[test]
fn atk_publish_preflight_refusals() {
    let row = "ATK-publish-preflight-refusals";
    if !gate(row) {
        return;
    }
    let check = |sandbox: &Sandbox,
                 expected: fn(&Result<(), ScopeError>) -> bool,
                 case: &str| {
        let inside = sandbox.inside_snapshot();
        let outside = sandbox.outside_snapshot();
        let root = sandbox.root();
        let parent = root.open_parent(&APP).unwrap();
        let answer = parent.preflight("main.vib");
        assert!(expected(&answer), "{row}, {case}: {answer:?}");
        assert_eq!(
            sandbox.inside_snapshot(),
            inside,
            "{row}, {case}: nothing changed"
        );
        assert_eq!(
            sandbox.outside_snapshot(),
            outside,
            "{row}, {case}: nothing changed"
        );
    };

    let plain = workspace("preflightplain");
    check(&plain, Result::is_ok, "a plain file");

    let absent = workspace("preflightabsent");
    fs::remove_file(main_vib(&absent)).unwrap();
    check(&absent, Result::is_ok, "absent");

    let directory = workspace("preflightdir");
    fs::remove_file(main_vib(&directory)).unwrap();
    fs::create_dir(main_vib(&directory)).unwrap();
    check(
        &directory,
        |answer| matches!(answer, Err(ScopeError::NotAFile)),
        "a directory",
    );

    let link = workspace("preflightlink");
    fs::remove_file(main_vib(&link)).unwrap();
    match symlink_file(&main_vib(&link), &link.secret()) {
        Ok(()) => check(
            &link,
            |answer| matches!(answer, Err(ScopeError::DeniedReparse)),
            "a symbolic link",
        ),
        Err(reason) => not_run(&format!("{row}, a symbolic link"), &reason),
    }

    let linked = workspace("preflighthardlink");
    match fs::hard_link(main_vib(&linked), linked.inside().join("other.vib")) {
        Ok(()) => check(
            &linked,
            |answer| matches!(answer, Err(ScopeError::Denied)),
            "two hard links",
        ),
        Err(error) => not_run(&format!("{row}, two hard links"), &error.to_string()),
    }

    // The platform table's Windows entry; on Linux and macOS the preflight
    // passes a read-only file, which `posix::atk_posix_read_only_destination`
    // asserts.
    #[cfg(windows)]
    {
        let read_only = workspace("preflightreadonly");
        set_read_only(&main_vib(&read_only), true);
        check(
            &read_only,
            |answer| matches!(answer, Err(ScopeError::ReadOnly)),
            "the read-only attribute",
        );
        set_read_only(&main_vib(&read_only), false);
    }
}

// Row "capability".
#[test]
fn capability() {
    assert!(supported(), "this build has a scoped directory adapter");
}

// The staged file's handle is the one `read_opened` reads through once it is
// the destination: the bytes a reader sees are the ones the writer flushed.
#[test]
fn the_kept_handle_is_the_destination() {
    if !gate("the kept handle is the destination") {
        return;
    }
    let sandbox = workspace("kepthandle");
    let root = sandbox.root();
    drop(publish(&root, &APP, "main.vib", NEW, RenameMode::Replace, None).unwrap());
    let mut reread = root.open_read(&["src", "app", "main.vib"]).unwrap();
    assert_eq!(read_opened(&mut reread), NEW);
    assert_eq!(reread.links(), 1);
}
