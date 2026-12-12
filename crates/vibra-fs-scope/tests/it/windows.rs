//! The filesystem helpers the tests on the real filesystem share, on
//! Windows, Linux, and macOS: the snapshot of a directory, the NOT RUN line,
//! the one function that starts a child process, and the objects a test
//! makes with the machine's own tools. Where a platform has no such object
//! (a junction or an 8.3 short name on Linux and macOS), the helper says so,
//! and the row prints its NOT RUN line with that reason, which the crate's
//! platform table names. The tests of `vibra-fs-scope` declare this module;
//! those of `vibra-host` include it with `#[path]`.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The guard of child starts in this process: [`start_child`] holds it
/// while it starts a child, and a test that asserts a lock is free holds it
/// for as long as the assertion depends on it.
static STARTING: Mutex<()> = Mutex::new(());

/// [`STARTING`], held: no child process of this test binary is being started
/// while it lives. On Linux and macOS a child holds a copy of every
/// descriptor of its parent from its creation until it executes its
/// program, `O_CLOEXEC` or not, and with that copy the `flock(2)` lock of
/// the descriptor's open file description; a lock this process released
/// while it holds the guard is held by no such copy.
#[derive(Debug)]
pub(crate) struct NoChildStarting {
    _held: MutexGuard<'static, ()>,
}

impl NoChildStarting {
    /// Waits until no child is being started, then holds the guard.
    pub(crate) fn hold() -> Self {
        Self {
            _held: STARTING.lock().unwrap_or_else(PoisonError::into_inner),
        }
    }
}

/// Starts `command`: the one place the tests start a child process, which
/// `children::every_child_starts_through_start_child` checks. It holds
/// [`NoChildStarting`] until `spawn` returns, and the standard library's
/// `spawn` on Linux and macOS returns once the child has executed its
/// program or failed to. A caller that holds the guard passes it as `held`,
/// and the guard is not taken a second time.
pub(crate) fn start_child(
    command: &mut Command,
    held: Option<&NoChildStarting>,
) -> io::Result<Child> {
    let _starting = held.is_none().then(NoChildStarting::hold);
    command.spawn()
}

/// Runs `command` to its end through [`start_child`], with no standard input
/// and both outputs captured, as `Command::output` does.
pub(crate) fn output_of(
    command: &mut Command,
    held: Option<&NoChildStarting>,
) -> io::Result<Output> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    start_child(command, held)?.wait_with_output()
}

/// One entry of a snapshot.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Node {
    Directory,
    File(Vec<u8>),
    /// A symbolic link or junction, recorded and not followed.
    Link,
}

/// The recursive listing of `directory` and the bytes of every file, read
/// with `std::fs` and following no link.
pub(crate) fn snapshot(directory: &Path) -> BTreeMap<PathBuf, Node> {
    let mut found = BTreeMap::new();
    let mut pending = vec![directory.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_symlink() {
                found.insert(path, Node::Link);
            } else if kind.is_dir() {
                pending.push(path.clone());
                found.insert(path, Node::Directory);
            } else {
                found.insert(path.clone(), Node::File(fs::read(&path).unwrap()));
            }
        }
    }
    found
}

/// Prints the NOT RUN line of a case to the process's standard error, past
/// the test harness's capture, so that the line is in the log of every run.
pub(crate) fn not_run(case: &str, reason: &str) {
    let _ = writeln!(std::io::stderr(), "NOT RUN {case}: {reason}");
}

/// Creates a file symbolic link, or says why the machine cannot.
pub(crate) fn symlink_file(link: &Path, target: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(target, link);
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(target, link);
    made.map_err(|error| format!("cannot create a file symbolic link: {error}"))
}

/// Creates a junction with `cmd /c mklink /J`, or says why it failed.
#[cfg(windows)]
pub(crate) fn junction(link: &Path, target: &Path) -> Result<(), String> {
    let mut command = Command::new("cmd");
    command
        .raw_arg(format!(
            "/c mklink /J \"{}\" \"{}\"",
            link.display(),
            target.display()
        ))
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let status = start_child(&mut command, None)
        .and_then(|mut child| child.wait())
        .map_err(|error| format!("cannot run cmd: {error}"))?;
    if status.success() && link.exists() {
        Ok(())
    } else {
        Err(format!("mklink /J failed with {status}"))
    }
}

/// A junction is a Windows object: Linux and macOS have none.
#[cfg(unix)]
pub(crate) fn junction(_link: &Path, _target: &Path) -> Result<(), String> {
    Err("a junction is a Windows object; this platform has none".to_owned())
}

/// The 8.3 short name of `path`, or why it has none.
#[cfg(windows)]
pub(crate) fn short_name(path: &Path) -> Result<String, String> {
    let output = output_of(
        Command::new("cmd").raw_arg(format!(
            "/c for %I in (\"{}\") do @echo %~snxI",
            path.display()
        )),
        None,
    )
    .map_err(|error| format!("cannot run cmd: {error}"))?;
    let short = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let long = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    if !output.status.success() || short.is_empty() {
        Err("cmd did not report a short name".to_owned())
    } else if short.eq_ignore_ascii_case(long) {
        Err(format!(
            "the volume generated no 8.3 short name for {long:?} (8.3 creation is disabled)"
        ))
    } else {
        Ok(short)
    }
}

/// An 8.3 short name is a Windows alias: Linux and macOS have none.
#[cfg(unix)]
pub(crate) fn short_name(_path: &Path) -> Result<String, String> {
    Err("an 8.3 short name is a Windows alias; this platform has none".to_owned())
}

/// Whether names in `directory` match without regard to case: a probe file
/// is created under one case and looked up under another, then removed.
/// `Err` says why the case alias rows cannot run there.
pub(crate) fn case_insensitive(directory: &Path) -> Result<(), String> {
    let probe = directory.join("CaseProbe.tmp");
    fs::write(&probe, b"").map_err(|error| format!("cannot write a probe: {error}"))?;
    let alias = fs::symlink_metadata(directory.join("caseprobe.TMP")).is_ok();
    let _ = fs::remove_file(&probe);
    if alias {
        Ok(())
    } else {
        Err(
            "the volume is case-sensitive, so a case alias names another file"
                .to_owned(),
        )
    }
}

/// Makes the empty directory `directory` case-sensitive, or says why the
/// machine cannot.
#[cfg(windows)]
pub(crate) fn case_sensitive(directory: &Path) -> Result<(), String> {
    let mut command = Command::new("fsutil");
    command
        .args(["file", "setCaseSensitiveInfo"])
        .arg(directory)
        .arg("enable")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let status = start_child(&mut command, None)
        .and_then(|mut child| child.wait())
        .map_err(|error| format!("cannot run fsutil: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "fsutil file setCaseSensitiveInfo failed with {status}"
        ))
    }
}

/// Whether the empty directory `directory` is case-sensitive, which on
/// Linux and macOS is a property of the volume, not of a directory: `Err`
/// on a case-insensitive volume (APFS by default).
#[cfg(unix)]
pub(crate) fn case_sensitive(directory: &Path) -> Result<(), String> {
    match case_insensitive(directory) {
        Ok(()) => Err(
            "the volume is case-insensitive and no directory of it can be \
             made case-sensitive"
                .to_owned(),
        ),
        Err(_) => Ok(()),
    }
}

/// The file identity of `path` (its NTFS file ID), or why it cannot be read.
#[cfg(windows)]
pub(crate) fn file_id(path: &Path) -> Result<String, String> {
    let output = output_of(
        Command::new("fsutil")
            .args(["file", "queryFileID"])
            .arg(path),
        None,
    )
    .map_err(|error| format!("cannot run fsutil: {error}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    match text
        .split_whitespace()
        .find(|token| token.starts_with("0x"))
    {
        Some(id) if output.status.success() => Ok(id.to_owned()),
        _ => Err(format!(
            "fsutil file queryFileID failed with {}",
            output.status
        )),
    }
}

/// The file identity of `path`: its device and inode number.
#[cfg(unix)]
pub(crate) fn file_id(path: &Path) -> Result<String, String> {
    use std::os::unix::fs::MetadataExt;
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("cannot read the metadata: {error}"))?;
    Ok(format!("{}:{}", metadata.dev(), metadata.ino()))
}
