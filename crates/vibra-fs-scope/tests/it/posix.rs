//! The rows of the POSIX adapter on the real filesystem, compiled on Linux
//! and macOS. `D` is the scoped root (`Sandbox::inside`) holding
//! `src/app/main.vib` with known bytes. A real-host probe that needs an
//! object the machine cannot make (a bind mount or a mounted image without
//! the permission, a remote volume, a case alias on a case-sensitive volume)
//! prints `NOT RUN <row>: <reason>`.

use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use vibra_fs_scope::{LockMode, RenameMode, ScopeError, ScopedDir};

use crate::{
    APP, NEW, NoChildStarting, OLD, SECRET, Sandbox, app_dir, assert_denied,
    case_insensitive, create, is_already_exists, is_denied, is_denied_reparse,
    is_not_a_file, is_unsupported, main_vib, not_run, output_of, publish_bytes,
    start_child, symlink_dir, symlink_file, workspace,
};

/// The names in `src/app`, sorted.
fn app_listing(sandbox: &Sandbox) -> Vec<String> {
    let mut names = fs::read_dir(app_dir(sandbox))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    names.sort();
    names
}

// Row `ATK-posix-no-follow`: a link as a directory component and as the
// last component is refused at the link; nothing outside is read, created,
// or changed.
#[test]
fn atk_posix_no_follow() {
    let row = "ATK-posix-no-follow";
    let sandbox = workspace("nofollow");
    fs::write(sandbox.outside().join("main.vib"), SECRET).unwrap();
    fs::remove_dir_all(app_dir(&sandbox)).unwrap();
    symlink_dir(&app_dir(&sandbox), &sandbox.outside()).unwrap();
    let outside = sandbox.outside_snapshot();
    let root = sandbox.root();
    let lock = sandbox.lock_secret();
    let file = ["src", "app", "main.vib"];
    assert_denied(root.open_read(&file), is_denied_reparse, row);
    assert_denied(root.open_for_replace(&file), is_denied_reparse, row);
    assert_denied(root.open_parent(&APP), is_denied_reparse, row);
    assert_denied(root.list(&APP), is_denied_reparse, row);
    assert_denied(root.stat(&file), is_denied_reparse, row);
    assert_denied(create(&root, &file), is_denied_reparse, row);
    drop(lock);
    assert_eq!(sandbox.outside_snapshot(), outside, "{row}: the outside");

    let sandbox = workspace("nofollowleaf");
    fs::remove_file(main_vib(&sandbox)).unwrap();
    symlink_file(&main_vib(&sandbox), &sandbox.secret()).unwrap();
    let outside = sandbox.outside_snapshot();
    let root = sandbox.root();
    let lock = sandbox.lock_secret();
    assert_denied(root.open_read(&file), is_denied_reparse, row);
    assert_denied(root.open_for_replace(&file), is_denied_reparse, row);
    assert_denied(root.stat(&file), is_denied_reparse, row);
    let parent = root.open_parent(&APP).unwrap();
    assert_denied(parent.preflight("main.vib"), is_denied_reparse, row);
    assert_denied(parent.create_new("main.vib"), is_already_exists, row);
    assert_denied(parent.remove_file("main.vib"), is_denied_reparse, row);
    drop(lock);
    assert_eq!(sandbox.outside_snapshot(), outside, "{row}: the outside");
    assert_eq!(fs::read(sandbox.secret()).unwrap(), SECRET);
}

// Row `ATK-posix-root-is-link`.
#[test]
fn atk_posix_root_is_link() {
    let sandbox = Sandbox::new("rootlink");
    let link = sandbox.base().join("rootlink");
    symlink_dir(&link, &sandbox.inside()).unwrap();
    assert_denied(
        ScopedDir::open_root(&link),
        is_denied_reparse,
        "ATK-posix-root-is-link",
    );
}

/// A mount made for a row, undone on drop.
struct Mounted {
    point: PathBuf,
}

impl Drop for Mounted {
    fn drop(&mut self) {
        let (program, undo) = if std::env::consts::OS == "macos" {
            ("hdiutil", ["detach", "-force"])
        } else {
            ("sudo", ["-n", "umount"])
        };
        let mut command = Command::new(program);
        command
            .args(undo)
            .arg(&self.point)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Ok(mut child) = start_child(&mut command, None) {
            let _ = child.wait();
        }
    }
}

/// Runs `program` with `args`; `Err` carries why it did not succeed.
fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let output = output_of(Command::new(program).args(args), None)
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{program} {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Mounts something at the empty directory `point`: on Linux a bind mount of
/// `source` (the same device, another mount), with `sudo -n`; on macOS a
/// small disk image attached at `point` (another device), with `hdiutil`.
fn mount_below(point: &Path, source: &Path, image: &Path) -> Result<Mounted, String> {
    let point_text = point.display().to_string();
    if std::env::consts::OS == "macos" {
        let image_text = image.display().to_string();
        run(
            "hdiutil",
            &[
                "create",
                "-size",
                "2m",
                "-fs",
                "HFS+",
                "-volname",
                "vibra",
                &image_text,
            ],
        )?;
        run(
            "hdiutil",
            &[
                "attach",
                "-nobrowse",
                "-mountpoint",
                &point_text,
                &image_text,
            ],
        )?;
    } else {
        let source_text = source.display().to_string();
        run(
            "sudo",
            &["-n", "mount", "--bind", &source_text, &point_text],
        )?;
    }
    Ok(Mounted {
        point: point.to_path_buf(),
    })
}

// Row `ATK-posix-mount-crossing-refused`: a real mount below the root, a
// bind mount on Linux (refused by its mount identifier, the device being the
// same) and a mounted image on macOS (refused by its device).
#[test]
fn atk_posix_mount_crossing_refused() {
    let row = "ATK-posix-mount-crossing-refused";
    let sandbox = Sandbox::new("mountcrossing");
    let point = sandbox.inside().join("m");
    fs::create_dir(&point).unwrap();
    let root = sandbox.root();
    let image = sandbox.base().join("image.dmg");
    let mounted = match mount_below(&point, &sandbox.outside(), &image) {
        Ok(mounted) => mounted,
        Err(reason) => return not_run(row, &format!("no mount can be made: {reason}")),
    };
    let _ = fs::write(point.join("probe.txt"), b"x");
    assert_denied(root.stat(&["m"]), is_denied_reparse, row);
    assert_denied(root.list(&["m"]), is_denied_reparse, row);
    assert_denied(root.open_parent(&["m"]), is_denied_reparse, row);
    assert_denied(root.open_read(&["m", "secret.txt"]), is_denied_reparse, row);
    assert_denied(root.open_read(&["m", "probe.txt"]), is_denied_reparse, row);
    drop(mounted);
}

/// A remote mount this machine already has, from `/proc/mounts` on Linux or
/// `mount` on macOS.
fn remote_mount() -> Option<PathBuf> {
    const REMOTE: [&str; 7] =
        ["nfs", "nfs4", "cifs", "smb3", "smbfs", "afpfs", "webdav"];
    let table = if std::env::consts::OS == "macos" {
        let output = output_of(&mut Command::new("mount"), None).ok()?;
        String::from_utf8_lossy(&output.stdout).into_owned()
    } else {
        fs::read_to_string("/proc/mounts").ok()?
    };
    table.lines().find_map(|line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let kind = if std::env::consts::OS == "macos" {
            line.split('(').nth(1)?.split(',').next()?.trim()
        } else {
            *fields.get(2)?
        };
        let point = if std::env::consts::OS == "macos" {
            line.split(" on ").nth(1)?.split(" (").next()?
        } else {
            *fields.get(1)?
        };
        REMOTE.contains(&kind).then(|| PathBuf::from(point))
    })
}

// Row `ATK-posix-remote-volume-refused`.
#[test]
fn atk_posix_remote_volume_refused() {
    let row = "ATK-posix-remote-volume-refused";
    let Some(point) = remote_mount() else {
        return not_run(row, "no NFS or SMB mount is reachable from this machine");
    };
    assert_denied(ScopedDir::open_root(&point), is_unsupported, row);
}

// Row `ATK-posix-real-name`: on a case-insensitive volume a request in
// another case reports the stored case.
#[test]
fn atk_posix_real_name() {
    let row = "ATK-posix-real-name";
    let sandbox = workspace("realname");
    if let Err(reason) = case_insensitive(&app_dir(&sandbox)) {
        return not_run(row, &reason);
    }
    let root = sandbox.root();
    let file = root.open_read(&["SRC", "App", "Main.vib"]).unwrap();
    assert_eq!(file.real_names(), ["src", "app", "main.vib"], "{row}");
    assert_eq!(
        root.stat(&["src", "app", "MAIN.VIB"]).unwrap().real_names,
        ["src", "app", "main.vib"],
        "{row}: stat"
    );
}

// Row `ATK-posix-exclusive-create`: a leaf that exists as a file, as a link,
// and as a directory.
#[test]
fn atk_posix_exclusive_create() {
    let row = "ATK-posix-exclusive-create";
    let sandbox = workspace("exclusive");
    let app = app_dir(&sandbox);
    symlink_file(&app.join("link.vib"), &sandbox.secret()).unwrap();
    fs::create_dir(app.join("dir.vib")).unwrap();
    let inside = sandbox.inside_snapshot();
    let outside = sandbox.outside_snapshot();
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    for leaf in ["main.vib", "link.vib", "dir.vib"] {
        assert_denied(
            parent.create_new(leaf),
            is_already_exists,
            &format!("{row}: {leaf}"),
        );
        assert_denied(
            parent.create_for_publish(leaf),
            is_already_exists,
            &format!("{row}: {leaf}, publish"),
        );
        assert_denied(
            parent.create_directory(leaf),
            is_already_exists,
            &format!("{row}: {leaf}, directory"),
        );
    }
    assert_eq!(sandbox.inside_snapshot(), inside, "{row}: nothing replaced");
    assert_eq!(sandbox.outside_snapshot(), outside, "{row}: the outside");
}

/// The mode a creation passes is the mode the entry gets, less the process's
/// mask, which an entry of the standard library shows. `openat` takes the mode
/// as a variadic argument, which Apple's convention for arm64 passes on the
/// stack and the others in a register.
#[test]
fn a_created_entry_has_the_mode_the_call_passes() {
    let sandbox = Sandbox::new("mode");
    let mode = |name: &str| {
        let entry = fs::metadata(sandbox.inside().join(name)).unwrap();
        entry.permissions().mode() & 0o7777
    };
    fs::write(sandbox.inside().join("masked"), "").unwrap();
    fs::create_dir(sandbox.inside().join("masked.d")).unwrap();
    let root = sandbox.root();
    let parent = root.open_parent(&[]).unwrap();
    parent.create_new("new").unwrap();
    parent.create_for_publish("staged").unwrap();
    parent.create_directory("made.d").unwrap();
    assert_eq!(mode("new"), 0o644 & mode("masked"));
    assert_eq!(mode("staged"), 0o644 & mode("masked"));
    assert_eq!(mode("made.d"), 0o755 & mode("masked.d"));
}

/// Only the file asked for gets the execute permission, within what the
/// process's mask left it, and a held file answers for its mode of the
/// moment. The bytes decide nothing: a copy of them is not executable.
#[test]
fn only_the_file_made_executable_is_executable() {
    let sandbox = Sandbox::new("executable");
    let path = |name: &str| sandbox.inside().join(name);
    let mode = |name: &str| {
        let entry = fs::metadata(path(name)).unwrap();
        entry.permissions().mode() & 0o7777
    };
    let root = sandbox.root();
    let parent = root.open_parent(&[]).unwrap();
    let mut program = parent.create_for_publish("program").unwrap();
    let mut copy = parent.create_new("copy").unwrap();
    program.write_all(NEW).unwrap();
    copy.write_all(NEW).unwrap();
    let before = mode("program");
    assert!(!program.owner_executable().unwrap());
    program.make_executable().unwrap();
    assert!(program.owner_executable().unwrap());
    assert_eq!(mode("program"), before | 0o100 | ((before & 0o044) >> 2));
    assert!(!copy.owner_executable().unwrap());
    assert_eq!(mode("copy"), before);

    let held = root.open_read(&["program"]).unwrap();
    assert!(held.owner_executable().unwrap());
    // The group's and the others' permission is not the owner's.
    for cleared in [0o644, 0o655] {
        fs::set_permissions(path("program"), fs::Permissions::from_mode(cleared))
            .unwrap();
        assert!(!held.owner_executable().unwrap(), "{cleared:o}");
    }
    assert_eq!(fs::read(path("program")).unwrap(), NEW);
}

// Row `ATK-posix-rename-replaces`: the publish sequence with a second
// descriptor holding `main.vib` open.
#[test]
fn atk_posix_rename_replaces() {
    let row = "ATK-posix-rename-replaces";
    let sandbox = workspace("renamereplaces");
    let mut held = fs::File::open(main_vib(&sandbox)).unwrap();
    let root = sandbox.root();
    let (staged, still) =
        publish_bytes(&root, "main.vib", NEW, RenameMode::Replace).unwrap();
    drop(staged);
    assert!(still, "{row}: the destination is the staged object");
    let mut old = Vec::new();
    held.read_to_end(&mut old).unwrap();
    assert_eq!(old, OLD, "{row}: the old descriptor reads the old bytes");
    assert_eq!(
        fs::read(main_vib(&sandbox)).unwrap(),
        NEW,
        "{row}: a new open"
    );
    assert_eq!(
        app_listing(&sandbox),
        ["main.vib"],
        "{row}: no reserved file"
    );
}

// Row `ATK-posix-rename-target-not-a-file`: a directory, then a link, in the
// destination's place is refused by the preflight before anything is
// staged.
#[test]
fn atk_posix_rename_target_not_a_file() {
    let row = "ATK-posix-rename-target-not-a-file";
    for (case, expected) in [
        ("a directory", is_not_a_file as fn(&ScopeError) -> bool),
        ("a link", is_denied_reparse),
    ] {
        let sandbox = workspace("targetnotafile");
        fs::remove_file(main_vib(&sandbox)).unwrap();
        if case == "a directory" {
            fs::create_dir(main_vib(&sandbox)).unwrap();
        } else {
            symlink_file(&main_vib(&sandbox), &sandbox.secret()).unwrap();
        }
        let inside = sandbox.inside_snapshot();
        let outside = sandbox.outside_snapshot();
        let root = sandbox.root();
        assert_denied(
            publish_bytes(&root, "main.vib", NEW, RenameMode::Replace),
            expected,
            &format!("{row}: {case}"),
        );
        assert_eq!(
            sandbox.inside_snapshot(),
            inside,
            "{row}: {case}: unchanged"
        );
        assert_eq!(
            sandbox.outside_snapshot(),
            outside,
            "{row}: {case}: the outside"
        );
    }
}

// Row `ATK-posix-hard-link-refused`: `main.vib` has a second name elsewhere
// in `D`.
#[test]
fn atk_posix_hard_link_refused() {
    let row = "ATK-posix-hard-link-refused";
    let sandbox = workspace("hardlinkposix");
    fs::hard_link(main_vib(&sandbox), sandbox.inside().join("other.vib")).unwrap();
    let before = sandbox.inside_snapshot();
    let root = sandbox.root();
    let replace = root.open_for_replace(&["src", "app", "main.vib"]).unwrap();
    assert_eq!(replace.links(), 2, "{row}: the caller sees the second name");
    drop(replace);
    assert_denied(
        publish_bytes(&root, "main.vib", NEW, RenameMode::Replace),
        is_denied,
        &format!("{row}: the preflight"),
    );
    assert_eq!(
        sandbox.inside_snapshot(),
        before,
        "{row}: both names unchanged"
    );
}

// Row `ATK-posix-read-only-destination`: the platform table's Linux and
// macOS entry. The file's mode does not protect its name: the preflight
// passes and the rename replaces it.
#[test]
fn atk_posix_read_only_destination() {
    let row = "ATK-posix-read-only-destination";
    let sandbox = workspace("readonlyposix");
    fs::set_permissions(main_vib(&sandbox), fs::Permissions::from_mode(0o444)).unwrap();
    let root = sandbox.root();
    root.open_parent(&APP)
        .unwrap()
        .preflight("main.vib")
        .unwrap();
    let (staged, still) =
        publish_bytes(&root, "main.vib", NEW, RenameMode::Replace).unwrap();
    drop(staged);
    assert!(still, "{row}: replaced");
    assert_eq!(
        fs::read(main_vib(&sandbox)).unwrap(),
        NEW,
        "{row}: the new bytes"
    );
    assert_eq!(
        app_listing(&sandbox),
        ["main.vib"],
        "{row}: no reserved file"
    );
}

/// The environment variable that turns [`lock_child_helper`] into a lock
/// holder: `hold|<root>`, `spawn|<root>`, or `sleep|`.
const CHILD: &str = "VIBRA_FS_SCOPE_POSIX_CHILD";

const LOCK: &str = ".vibra-lock";

/// Starts this test binary as a child running [`lock_child_helper`] with
/// `task`; `held` is the caller's [`NoChildStarting`], when it holds it.
fn spawn_child(task: &str, stdout: Stdio, held: Option<&NoChildStarting>) -> Child {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "posix::lock_child_helper",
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

/// Not a row: the body of the child processes of the lock row. Without
/// [`CHILD`] it does nothing.
#[test]
fn lock_child_helper() {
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

// Row `ATK-posix-lock-dies-with-process`. The row asserts the lock free
// after a holder of this process is dropped and after a child holder ends,
// so it holds `NoChildStarting` through its last such assertion: a child
// another test is starting meanwhile would hold a copy of a dropped
// descriptor, and its lock, until it executes its program.
#[test]
fn atk_posix_lock_dies_with_process() {
    let row = "ATK-posix-lock-dies-with-process";
    let sandbox = Sandbox::new("posixlock");
    let lock_path = sandbox.inside().join(LOCK);
    fs::write(&lock_path, b"").unwrap();
    let root = sandbox.root();

    let quiet = NoChildStarting::hold();
    let first = root.open_read(&[LOCK]).unwrap();
    let second = root.open_read(&[LOCK]).unwrap();
    first.lock(LockMode::Shared).unwrap();
    second.lock(LockMode::Shared).unwrap();
    let third = root.open_read(&[LOCK]).unwrap();
    let started = Instant::now();
    assert_busy_at_once(third.lock(LockMode::Exclusive), started, row);
    drop((first, second));
    third.lock(LockMode::Exclusive).unwrap();
    let fourth = root.open_read(&[LOCK]).unwrap();
    let started = Instant::now();
    assert_busy_at_once(
        fourth.lock(LockMode::Shared),
        started,
        &format!("{row}, shared beside exclusive"),
    );
    drop((third, fourth));

    // A child holds the lock and is killed.
    let task = format!("hold|{}", sandbox.inside().display());
    let mut holder = spawn_child(&task, Stdio::piped(), Some(&quiet));
    wait_locked(&mut holder);
    let next = root.open_read(&[LOCK]).unwrap();
    let started = Instant::now();
    assert_busy_at_once(
        next.lock(LockMode::Exclusive),
        started,
        &format!("{row}, while the child lives"),
    );
    holder.kill().unwrap();
    holder.wait().unwrap();
    let started = Instant::now();
    next.lock(LockMode::Exclusive).unwrap();
    assert!(started.elapsed() < Duration::from_secs(1), "{row}: at once");
    drop(next);

    // A holder spawns a child that outlives it; the child holds no
    // descriptor, so a writer after the holder's death locks at once.
    let task = format!("spawn|{}", sandbox.inside().display());
    let mut holder = spawn_child(&task, Stdio::piped(), Some(&quiet));
    let sleeper = wait_locked(&mut holder);
    holder.kill().unwrap();
    holder.wait().unwrap();
    let writer = root.open_read(&[LOCK]).unwrap();
    let locked = writer.lock(LockMode::Exclusive);
    let mut kill = Command::new("kill");
    kill.args(["-9", &sleeper.to_string()]);
    if let Ok(mut child) = start_child(&mut kill, Some(&quiet)) {
        let _ = child.wait();
    }
    drop(quiet);
    assert!(
        locked.is_ok(),
        "{row}: the spawned child kept the lock: {locked:?}"
    );

    // A holder's name replaced by another file after the lock.
    let parent = root.open_parent(&[]).unwrap();
    assert!(writer.is_still(&parent, LOCK).unwrap(), "{row}: untouched");
    fs::rename(&lock_path, sandbox.inside().join("old-lock")).unwrap();
    fs::write(&lock_path, b"").unwrap();
    assert!(!writer.is_still(&parent, LOCK).unwrap(), "{row}: replaced");
    assert!(lock_path.is_file(), "{row}: no file removed");
    assert_eq!(fs::read_dir(sandbox.inside()).unwrap().count(), 2);
}
