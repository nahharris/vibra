//! The host tests of the scoped directory adapter, on the real filesystem
//! under the temporary directory, on Windows, Linux, and macOS. Each case
//! creates its objects in a new directory. `r` is the scoped root
//! (`Sandbox::inside`); `outside` is a sibling directory the attacks aim at.
//!
//! A case that needs something the machine lacks (symbolic-link creation,
//! junctions, 8.3 short names, a case alias on a case-sensitive volume,
//! case-sensitive directories, `fsutil`) prints `NOT RUN <case>: <reason>` to
//! standard error and returns; a NOT RUN case is never counted as passed.
//! `posix` holds the rows of the POSIX adapter on the real filesystem, and
//! `seam` the rows that drive it through the scripted system-call seam.
//! `retire` holds the rows of a published directory and its removal.
//! Every child process starts through `start_child`, which `children`
//! checks.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    missing_docs
)]

mod attacks;
mod audit;
mod children;
mod controls;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod posix;
mod publish;
mod retire;
mod seam;
mod windows;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
pub(crate) use windows::*;

use vibra_fs_scope::{RenameMode, ScopeError, ScopedDir, ScopedFile};

/// The bytes of the file outside the root that every attack aims at.
pub const SECRET: &[u8] = b"outside secret";

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A fresh directory with an `inside` root and an `outside` target directory
/// holding `secret.txt`. It is removed on drop; removal does not follow links.
#[derive(Debug)]
pub struct Sandbox {
    base: PathBuf,
}

impl Sandbox {
    pub fn new(case: &str) -> Self {
        let base = std::env::temp_dir().join(format!(
            "vibra-fs-scope-{case}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("inside")).unwrap();
        fs::create_dir_all(base.join("outside")).unwrap();
        fs::write(base.join("outside").join("secret.txt"), SECRET).unwrap();
        Self { base }
    }

    pub fn base(&self) -> &Path {
        &self.base
    }

    /// The scoped root `r`.
    pub fn inside(&self) -> PathBuf {
        self.base.join("inside")
    }

    pub fn outside(&self) -> PathBuf {
        self.base.join("outside")
    }

    pub fn secret(&self) -> PathBuf {
        self.outside().join("secret.txt")
    }

    pub fn root(&self) -> ScopedDir {
        ScopedDir::open_root(&self.inside()).expect("the inside root opens")
    }

    /// Every entry under `r`, with the bytes of each file.
    pub(crate) fn inside_snapshot(&self) -> BTreeMap<PathBuf, Node> {
        snapshot(&self.inside())
    }

    /// Every entry under `outside`, with the bytes of each file.
    pub(crate) fn outside_snapshot(&self) -> BTreeMap<PathBuf, Node> {
        snapshot(&self.outside())
    }

    /// Makes `secret.txt` unopenable for its data until the guard drops: on
    /// Windows by holding it open with no sharing, so any other open fails
    /// with a sharing violation; on Linux and macOS by clearing its mode, so
    /// any open for reading or writing fails with `EACCES`. An attack that
    /// returns its typed denial while the guard lives cannot have opened the
    /// secret for reading or writing: such an open would have answered an
    /// I/O error instead.
    pub fn lock_secret(&self) -> SecretLock {
        SecretLock::new(self.secret())
    }
}

/// The guard of [`Sandbox::lock_secret`].
#[derive(Debug)]
pub struct SecretLock {
    #[cfg(windows)]
    _held: fs::File,
    #[cfg(unix)]
    path: PathBuf,
}

impl SecretLock {
    #[cfg(windows)]
    fn new(path: PathBuf) -> Self {
        use std::os::windows::fs::OpenOptionsExt;
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(path)
            .expect("the secret can be locked");
        Self { _held: held }
    }

    #[cfg(unix)]
    fn new(path: PathBuf) -> Self {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000))
            .expect("the secret can be locked");
        Self { path }
    }
}

#[cfg(unix)]
impl Drop for SecretLock {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(0o644));
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// Creates a directory symbolic link, or says why the machine cannot.
pub fn symlink_dir(link: &Path, target: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_dir(target, link);
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(target, link);
    made.map_err(|error| format!("cannot create a directory symbolic link: {error}"))
}

/// Creates the file `names` as a driver does: holds the parent, then creates
/// the leaf relative to it. An empty request is `DeniedName`.
pub fn create(root: &ScopedDir, names: &[&str]) -> Result<ScopedFile, ScopeError> {
    let Some((leaf, parent)) = names.split_last() else {
        return Err(ScopeError::DeniedName);
    };
    root.open_parent(parent)?.create_new(leaf)
}

/// Reads the whole of an opened file, as much as its size at open.
pub fn read_opened(file: &mut ScopedFile) -> Vec<u8> {
    let size = file.size();
    file.read_at_most(size).unwrap()
}

/// Asserts the exact denial, with the case named in the message.
#[track_caller]
pub fn assert_denied<T: std::fmt::Debug, E: Into<ScopeError>>(
    result: Result<T, E>,
    expected: fn(&ScopeError) -> bool,
    case: &str,
) {
    match result.map_err(Into::into) {
        Err(error) if expected(&error) => {}
        other => panic!("{case}: expected the typed denial, got {other:?}"),
    }
}

pub fn is_denied_reparse(error: &ScopeError) -> bool {
    matches!(error, ScopeError::DeniedReparse)
}

pub fn is_denied_name(error: &ScopeError) -> bool {
    matches!(error, ScopeError::DeniedName)
}

pub fn is_already_exists(error: &ScopeError) -> bool {
    matches!(error, ScopeError::AlreadyExists)
}

pub fn is_not_found(error: &ScopeError) -> bool {
    matches!(error, ScopeError::NotFound)
}

pub fn is_not_a_file(error: &ScopeError) -> bool {
    matches!(error, ScopeError::NotAFile)
}

pub fn is_not_a_directory(error: &ScopeError) -> bool {
    matches!(error, ScopeError::NotADirectory)
}

pub fn is_unsupported(error: &ScopeError) -> bool {
    matches!(error, ScopeError::Unsupported)
}

pub fn is_denied(error: &ScopeError) -> bool {
    matches!(error, ScopeError::Denied)
}

pub fn is_io(error: &ScopeError) -> bool {
    matches!(error, ScopeError::Io(_))
}

/// The refusal to remove a directory that holds entries.
pub fn is_not_empty(error: &ScopeError) -> bool {
    matches!(error, ScopeError::Io(error)
        if error.kind() == std::io::ErrorKind::DirectoryNotEmpty)
}

/// The bytes of `src/app/main.vib` before a publication of the POSIX rows.
pub const OLD: &[u8] = b"the old document\n";

/// The bytes a publication of the POSIX rows writes.
pub const NEW: &[u8] = b"the new document, longer than the old one\n";

/// The directory of the document, below the root.
pub const APP: [&str; 2] = ["src", "app"];

/// A sandbox whose root `D` holds `src/app/main.vib` with [`OLD`].
pub fn workspace(case: &str) -> Sandbox {
    let sandbox = Sandbox::new(case);
    fs::create_dir_all(app_dir(&sandbox)).unwrap();
    fs::write(main_vib(&sandbox), OLD).unwrap();
    sandbox
}

pub fn app_dir(sandbox: &Sandbox) -> PathBuf {
    sandbox.inside().join("src").join("app")
}

pub fn main_vib(sandbox: &Sandbox) -> PathBuf {
    app_dir(sandbox).join("main.vib")
}

/// The reserved name of a destination's leaf, as the engine derives it.
pub fn reserved(leaf: &str) -> String {
    format!(".{leaf}.vibra-publish")
}

/// The publish sequence of the crate's documentation, without the caller's
/// checks of the destination's real names and link count: the preflight,
/// the reserved file created, written, and flushed, the rename, and the
/// directory's flush. Returns the staged file and whether the destination
/// names it after the rename.
pub fn publish_bytes(
    root: &ScopedDir,
    leaf: &str,
    bytes: &[u8],
    mode: RenameMode,
) -> Result<(ScopedFile, bool), ScopeError> {
    let parent = root.open_parent(&APP)?;
    parent.preflight(leaf)?;
    let mut staged = parent.create_for_publish(&reserved(leaf))?;
    staged.write_all(bytes)?;
    staged.flush()?;
    staged.rename_into(&parent, leaf, mode)?;
    let still = staged.is_still(&parent, leaf)?;
    parent.flush()?;
    Ok((staged, still))
}
