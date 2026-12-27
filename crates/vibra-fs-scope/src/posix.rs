//! The POSIX adapter, on Linux and macOS: `openat` relative to a held
//! directory descriptor.
//!
//! Each component of a request is opened by itself relative to the previous
//! directory's descriptor, with `O_NOFOLLOW`, so a symbolic link is refused
//! (`ELOOP`) or opened as the link and refused, and never followed. The
//! opened entry is checked on its own descriptor with `fstat`: it must have
//! the kind the operation needs and the root's device, and on Linux the
//! root's mount identifier from `statx`, else the walk crossed a mount. Its
//! real name is the name of the one entry of its parent whose inode is the
//! opened entry's, read through a directory stream of its own. Intermediate
//! descriptors live only for one operation; the next one walks from the root
//! again. Every descriptor carries `O_CLOEXEC`, so a child process keeps
//! none once it executes its program.
//!
//! POSIX has no rename and no removal by descriptor: `renameat` and
//! `unlinkat` act on a name in the held directory, which is the platform's
//! difference the crate documentation records. Every system call goes
//! through the seam of [`crate::sys`]; this module calls `libc` nowhere.

use std::fs::File;
use std::io;
use std::path::Path;

use crate::sys::{self, Calls, Errno, How, Kind, Owned, RawFd, Remove, Stat, Volume};
use crate::{
    EntryKind, LockMode, Metadata, Origin, RenameMode, ScopeError, ScopedFile,
    WalkError, name,
};

/// Whether this build has a scoped directory adapter: on Linux and macOS it
/// has. The one capability decision of the crate.
pub const fn supported() -> bool {
    true
}

/// A held root directory. Every operation walks from this descriptor.
///
/// The directory can be renamed while it is held; the root keeps referring
/// to the renamed directory, and a new directory at the old path is not the
/// root.
#[derive(Debug)]
pub struct ScopedDir {
    root: Owned,
    /// The root's `st_dev`; an entry on another device is across a mount.
    device: i128,
    /// The root's mount identifier (Linux); `None` where the platform has
    /// none to compare (macOS).
    mount: Option<u64>,
}

/// A directory held for the operations on its entries, whose checks passed.
///
/// It holds the directory's descriptor, so the entries
/// [`ScopedParent::create_new`] and [`ScopedParent::create_for_publish`]
/// make, and the names [`ScopedParent::remove_file`] and
/// [`ScopedFile::rename_into`] act on, are in this directory object, whatever
/// its path names by then. Holding it changes nothing.
#[derive(Debug)]
pub struct ScopedParent<'r> {
    root: &'r ScopedDir,
    held: Option<Owned>,
    real_names: Vec<String>,
}

/// A directory opened for listing, whose checks passed. No entry has been
/// read when it is returned; [`ScopedListing::entries`] reads them.
#[derive(Debug)]
pub struct ScopedListing {
    fd: Owned,
    real_names: Vec<String>,
}

/// The kind an operation needs of the entry it opens.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Need {
    Directory,
    File,
    Any,
}

/// One opened and checked entry.
struct Opened {
    fd: Owned,
    stat: Stat,
}

/// The failure of a call, as the closed error enum: the cases every call
/// shares.
fn mapped(errno: Errno) -> ScopeError {
    match errno {
        Errno::NoEntry => ScopeError::NotFound,
        Errno::Exists => ScopeError::AlreadyExists,
        Errno::Loop => ScopeError::DeniedReparse,
        Errno::NotDirectory => ScopeError::NotADirectory,
        Errno::IsDirectory => ScopeError::NotAFile,
        Errno::NameTooLong => ScopeError::DeniedName,
        other => ScopeError::Io(other.into_io()),
    }
}

/// The failure of a call that reports only an I/O error.
fn io_error(errno: Errno) -> ScopeError {
    ScopeError::Io(errno.into_io())
}

/// The failure of a rename: `EXDEV` is a move across a mount, refused as
/// a crossing is, and never retried another way.
fn rename_error(errno: Errno) -> ScopeError {
    match errno {
        Errno::CrossDevice => ScopeError::DeniedReparse,
        other => mapped(other),
    }
}

/// The failure of the removal of a directory. POSIX lets a system answer
/// `EEXIST` for `ENOTEMPTY`, and nothing was to be created here.
fn remove_directory_error(errno: Errno) -> ScopeError {
    match errno {
        Errno::Exists => io_error(Errno::NotEmpty),
        other => mapped(other),
    }
}

/// Whether two looks saw one object. The numbers identify it while one of
/// the two is held open: the system gives them to no other object meanwhile.
fn same_object(one: &Stat, other: &Stat) -> bool {
    one.dev == other.dev && one.ino == other.ino
}

/// The failure `error`, decided below the directories whose real names
/// begin `real_names`.
fn below(error: ScopeError, real_names: &[String]) -> WalkError {
    WalkError {
        error,
        opened: real_names.to_vec(),
    }
}

impl ScopedDir {
    /// Acquires `path` as a root: `open(2)` of the path with `O_RDONLY |
    /// O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC`, once. A path whose last
    /// component is a symbolic link is [`ScopeError::DeniedReparse`], whether
    /// the open answers `ELOOP` or `ENOTDIR`, which `lstat` then tells apart
    /// as the walk's `fstatat` does; one
    /// that `fstat` does not report as a directory is
    /// [`ScopeError::NotADirectory`]. A root on a remote volume (`fstatfs`),
    /// one whose mount identifier the kernel does not give (Linux `statx`
    /// without `STATX_MNT_ID`), and one whose entries cannot be read is
    /// [`ScopeError::Unsupported`]: without them no entry below the root
    /// could be checked.
    pub fn open_root(path: &Path) -> Result<Self, ScopeError> {
        let calls = sys::active();
        let root = match calls.open(path) {
            Ok(fd) => Owned::new(fd),
            Err(Errno::NotDirectory) => return Err(not_a_directory(calls.lstat(path))),
            Err(errno) => return Err(mapped(errno)),
        };
        let stat = calls.fstat(root.fd()).map_err(io_error)?;
        match stat.kind {
            Kind::Directory => {}
            Kind::Link => return Err(ScopeError::DeniedReparse),
            Kind::File | Kind::Other => return Err(ScopeError::NotADirectory),
        }
        match calls.fstatfs(root.fd()) {
            Ok(Volume::Local) => {}
            Ok(Volume::Remote(_)) | Err(_) => return Err(ScopeError::Unsupported),
        }
        let mount = if sys::MOUNT_IDS {
            let id = calls
                .statx(root.fd(), "")
                .map_err(|_| ScopeError::Unsupported)?;
            Some(id.ok_or(ScopeError::Unsupported)?)
        } else {
            None
        };
        let held = Self {
            root,
            device: stat.dev,
            mount,
        };
        held.scan(&*calls, held.root.fd(), |_| true)
            .map_err(|_| ScopeError::Unsupported)?;
        Ok(held)
    }

    /// Closes the root descriptor, reporting what the system answers.
    ///
    /// # Errors
    ///
    /// The system reported the close as failed; the descriptor is closed all
    /// the same.
    pub fn close(self) -> io::Result<()> {
        self.root.close().map_err(Errno::into_io)
    }

    /// Opens an existing file below the root for reading. Nothing is read.
    /// The empty path names the root, so it is [`ScopeError::NotAFile`].
    pub fn open_read(&self, names: &[&str]) -> Result<ScopedFile, WalkError> {
        self.open_file(names, How::Read, Origin::Read)
    }

    /// Opens an existing file below the root for a later replacement. The
    /// open does not change the file; [`ScopedFile::replace_contents`] does.
    /// The empty path names the root, so it is [`ScopeError::NotAFile`].
    pub fn open_for_replace(&self, names: &[&str]) -> Result<ScopedFile, WalkError> {
        self.open_file(names, How::Write, Origin::Replace)
    }

    /// Opens the directory `names` for listing; no names is the root. No
    /// entry is read until [`ScopedListing::entries`].
    pub fn list(&self, names: &[&str]) -> Result<ScopedListing, WalkError> {
        name::check_each(names)?;
        let calls = sys::active();
        let (opened, real_names) =
            self.walk_to(&*calls, names, How::Directory, Need::Directory)?;
        Ok(ScopedListing {
            fd: opened.fd,
            real_names,
        })
    }

    /// Reports the kind and size of the entry `names`, without following it
    /// if it is a link; no names is the root.
    pub fn stat(&self, names: &[&str]) -> Result<Metadata, WalkError> {
        name::check_each(names)?;
        let calls = sys::active();
        let (opened, real_names) =
            self.walk_to(&*calls, names, How::Inspect, Need::Any)?;
        let kind = entry_kind(opened.stat.kind);
        let size = if kind == EntryKind::File {
            opened.stat.size
        } else {
            0
        };
        Ok(Metadata {
            real_names,
            kind,
            size,
        })
    }

    /// Opens the directory `names` and holds it for the operations on its
    /// entries; no names is the root. Every component is refused if it is a
    /// link or across a mount. Nothing is created.
    pub fn open_parent(&self, names: &[&str]) -> Result<ScopedParent<'_>, WalkError> {
        name::check_each(names)?;
        let calls = sys::active();
        let (held, real_names) = self.walk(&*calls, names)?;
        Ok(ScopedParent {
            root: self,
            held,
            real_names,
        })
    }

    /// Opens the file `names` as `how`. The empty path names the root, a
    /// directory, so it is [`ScopeError::NotAFile`]; the root is reopened
    /// only to read its metadata.
    fn open_file(
        &self,
        names: &[&str],
        how: How,
        origin: Origin,
    ) -> Result<ScopedFile, WalkError> {
        name::check_each(names)?;
        let calls = sys::active();
        let how = if names.is_empty() { How::Inspect } else { how };
        let (opened, real_names) = self.walk_to(&*calls, names, how, Need::File)?;
        let links = u32::try_from(opened.stat.nlink).unwrap_or(u32::MAX);
        Ok(ScopedFile::new(
            sys::into_file(opened.fd),
            real_names,
            opened.stat.size,
            links,
            origin,
        ))
    }

    /// Walks every name as a directory. Returns the last directory's
    /// descriptor, `None` for the root, and the real names; every other
    /// descriptor is closed. A failure carries the real names of the
    /// directories opened before it.
    fn walk(
        &self,
        calls: &dyn Calls,
        names: &[&str],
    ) -> Result<(Option<Owned>, Vec<String>), WalkError> {
        let mut held: Option<Owned> = None;
        let mut real_names = Vec::with_capacity(names.len());
        for component in names {
            let base = held.as_ref().map_or(self.root.fd(), Owned::fd);
            let opened = self
                .open_checked(calls, base, component, How::Directory, Need::Directory)
                .map_err(|error| below(error, &real_names))?;
            let name = self
                .real_name(calls, base, &opened.stat)
                .map_err(|error| below(error, &real_names))?;
            real_names.push(name);
            // The previous directory's descriptor is closed here.
            held = Some(opened.fd);
        }
        Ok((held, real_names))
    }

    /// Walks to the last name and opens it as `how`; no names reopens the
    /// root itself. A failure carries the real names of the directories
    /// opened before it, the leaf's excluded.
    fn walk_to(
        &self,
        calls: &dyn Calls,
        names: &[&str],
        how: How,
        need: Need,
    ) -> Result<(Opened, Vec<String>), WalkError> {
        let Some((leaf, directories)) = names.split_last() else {
            let opened = self.open_checked(calls, self.root.fd(), ".", how, need)?;
            return Ok((opened, Vec::new()));
        };
        let (parent, mut real_names) = self.walk(calls, directories)?;
        let base = parent.as_ref().map_or(self.root.fd(), Owned::fd);
        let opened = self
            .open_checked(calls, base, leaf, how, need)
            .map_err(|error| below(error, &real_names))?;
        let name = self
            .real_name(calls, base, &opened.stat)
            .map_err(|error| below(error, &real_names))?;
        real_names.push(name);
        Ok((opened, real_names))
    }

    /// Opens one name relative to `base` as `how` and checks it on its own
    /// descriptor: not a link, on the root's device and mount, and of the
    /// kind `need` asks for.
    fn open_checked(
        &self,
        calls: &dyn Calls,
        base: RawFd,
        component: &str,
        how: How,
        need: Need,
    ) -> Result<Opened, ScopeError> {
        let fd = calls
            .openat(base, component, how)
            .map_err(|errno| classify(calls, base, component, errno))?;
        let fd = Owned::new(fd);
        let stat = calls.fstat(fd.fd()).map_err(io_error)?;
        if stat.kind == Kind::Link {
            return Err(ScopeError::DeniedReparse);
        }
        self.same_mount(calls, fd.fd(), "", &stat)?;
        match (need, stat.kind) {
            (Need::Directory, Kind::File | Kind::Other) => {
                Err(ScopeError::NotADirectory)
            }
            (Need::File, Kind::Directory | Kind::Other) => Err(ScopeError::NotAFile),
            _ => Ok(Opened { fd, stat }),
        }
    }

    /// Refuses an entry across a mount from the root: another device, or on
    /// Linux another mount identifier (a bind mount keeps the device). A
    /// mount identifier the kernel does not give is
    /// [`ScopeError::Unsupported`].
    fn same_mount(
        &self,
        calls: &dyn Calls,
        dir: RawFd,
        name: &str,
        stat: &Stat,
    ) -> Result<(), ScopeError> {
        if stat.dev != self.device {
            return Err(ScopeError::DeniedReparse);
        }
        if let Some(root) = self.mount {
            let id = calls
                .statx(dir, name)
                .map_err(|_| ScopeError::Unsupported)?
                .ok_or(ScopeError::Unsupported)?;
            if id != root {
                return Err(ScopeError::DeniedReparse);
            }
        }
        Ok(())
    }

    /// The name the filesystem stores for the entry `stat` describes, which
    /// was opened relative to `base`: the one entry of `base` whose inode is
    /// the entry's, read through a stream of its own. Two such entries (a
    /// hard link in the same directory) or none (an entry exchanged during
    /// the scan) are [`ScopeError::DeniedName`]: an uncertain name is never
    /// reported. A name that is not UTF-8 is [`ScopeError::NotUnicode`].
    fn real_name(
        &self,
        calls: &dyn Calls,
        base: RawFd,
        stat: &Stat,
    ) -> Result<String, ScopeError> {
        let mut found = Vec::new();
        self.scan(calls, base, |entry| {
            if entry.ino == stat.ino {
                found.push(entry.name.clone());
            }
            false
        })
        .map_err(io_error)?;
        let mut found = found.into_iter();
        match (found.next(), found.next()) {
            (Some(name), None) => {
                String::from_utf8(name).map_err(|_| ScopeError::NotUnicode)
            }
            _ => Err(ScopeError::DeniedName),
        }
    }

    /// Reads the entries of the directory `base`, without `.` and `..`,
    /// through a stream of its own: `fdopendir` of a descriptor opened
    /// afresh for the scan, never a cursor another scan shares. `visit` sees
    /// each entry and stops the scan by answering `true`.
    fn scan(
        &self,
        calls: &dyn Calls,
        base: RawFd,
        visit: impl FnMut(&sys::Entry) -> bool,
    ) -> Result<(), Errno> {
        let fd = calls.openat(base, ".", How::Directory)?;
        read_stream(calls, Owned::new(fd), visit)
    }
}

/// Reads every entry of the directory `fd`, which the stream takes, without
/// `.` and `..`, until `visit` answers `true`, and closes the stream.
fn read_stream(
    calls: &dyn Calls,
    fd: Owned,
    mut visit: impl FnMut(&sys::Entry) -> bool,
) -> Result<(), Errno> {
    let raw = fd.into_raw();
    let mut stream = match calls.fdopendir(raw) {
        Ok(stream) => stream,
        Err(errno) => {
            drop(Owned::new(raw));
            return Err(errno);
        }
    };
    let read = loop {
        match calls.readdir(&mut stream) {
            Ok(Some(entry)) => {
                if entry.name == b"." || entry.name == b".." {
                    continue;
                }
                if visit(&entry) {
                    break Ok(());
                }
            }
            Ok(None) => break Ok(()),
            Err(errno) => break Err(errno),
        }
    };
    let closed = calls.closedir(stream);
    read.and(closed)
}

/// The failure of an `openat`, as the closed error enum. `ENOTDIR` of a
/// directory open is looked at once more, by [`not_a_directory`]. The look
/// opens nothing.
fn classify(
    calls: &dyn Calls,
    base: RawFd,
    component: &str,
    errno: Errno,
) -> ScopeError {
    if errno == Errno::NotDirectory {
        return not_a_directory(calls.fstatat(base, component));
    }
    mapped(errno)
}

/// What an `ENOTDIR` of a directory open means, from a second look at the
/// name that does not follow a link. Linux and macOS answer `ENOTDIR`, not
/// `ELOOP`, when `O_DIRECTORY | O_NOFOLLOW` meets a symbolic link, so the
/// name held a file or a link when it was opened. A file or another
/// non-directory in its place now is [`ScopeError::NotADirectory`]. Anything
/// else (a link, a directory, or no entry) means the entry is a link or was
/// exchanged between the two calls; the walk cannot tell which, so it fails
/// closed as [`ScopeError::DeniedReparse`].
fn not_a_directory(now: Result<Stat, Errno>) -> ScopeError {
    match now {
        Ok(Stat {
            kind: Kind::File | Kind::Other,
            ..
        }) => ScopeError::NotADirectory,
        _ => ScopeError::DeniedReparse,
    }
}

fn entry_kind(kind: Kind) -> EntryKind {
    match kind {
        Kind::File => EntryKind::File,
        Kind::Directory => EntryKind::Directory,
        Kind::Link | Kind::Other => EntryKind::Other,
    }
}

impl ScopedParent<'_> {
    /// The name the filesystem reports for each component of the directory,
    /// empty for the root.
    pub fn real_names(&self) -> &[String] {
        &self.real_names
    }

    /// The held directory's descriptor; the root's when the directory is
    /// the root.
    fn base(&self) -> RawFd {
        self.held.as_ref().map_or(self.root.root.fd(), Owned::fd)
    }

    /// Creates the file `leaf` in the held directory, exclusively, in one
    /// system call relative to the held descriptor: `openat` with `O_CREAT |
    /// O_EXCL | O_NOFOLLOW | O_WRONLY | O_CLOEXEC`, mode `0o644`. An existing
    /// entry of that name under any alias the volume matches, a link
    /// included, is [`ScopeError::AlreadyExists`], and nothing changes. The
    /// new file is empty and its real names are the directory's followed by
    /// `leaf`. An empty `leaf` names nothing to create:
    /// [`ScopeError::DeniedName`].
    ///
    /// The crate never renames the file: [`ScopedFile::rename_into`] of it
    /// is [`ScopeError::Denied`].
    pub fn create_new(&self, leaf: &str) -> Result<ScopedFile, ScopeError> {
        self.create(leaf, Origin::Created)
    }

    /// Creates the staged file of a publication, `leaf` in the held
    /// directory, exactly as [`ScopedParent::create_new`] does, with one
    /// difference: [`ScopedFile::rename_into`] accepts it. POSIX renames by
    /// name and needs no access on a descriptor, so the crate records the
    /// difference in the file it returns. The caller names the file (its
    /// reserved name); the crate decides no name.
    pub fn create_for_publish(&self, leaf: &str) -> Result<ScopedFile, ScopeError> {
        self.create(leaf, Origin::Staged)
    }

    /// The one creation of a file: `leaf` exclusively in the held directory,
    /// recorded as `origin`.
    fn create(&self, leaf: &str, origin: Origin) -> Result<ScopedFile, ScopeError> {
        name::check_name(leaf)?;
        let calls = sys::active();
        let fd = calls
            .openat(self.base(), leaf, How::Create)
            .map_err(mapped)?;
        let mut real_names = self.real_names.clone();
        real_names.push(leaf.to_owned());
        let file = sys::into_file(Owned::new(fd));
        Ok(ScopedFile::new(file, real_names, 0, 1, origin))
    }

    /// Removes the regular file `leaf` of the held directory: `fstatat` of
    /// `leaf` with `AT_SYMLINK_NOFOLLOW` must report a regular file, and
    /// then `unlinkat(dir, leaf, 0)` removes the name. A link is
    /// [`ScopeError::DeniedReparse`], a directory or another kind
    /// [`ScopeError::NotAFile`], and neither is removed.
    ///
    /// `unlinkat` acts on the name, not on the object `fstatat` checked: an
    /// entry exchanged between the two calls is what it removes, inside the
    /// held directory. The crate does not detect that exchange. Flags 0
    /// never remove a directory.
    pub fn remove_file(&self, leaf: &str) -> Result<(), ScopeError> {
        name::check_name(leaf)?;
        let calls = sys::active();
        let stat = calls.fstatat(self.base(), leaf).map_err(mapped)?;
        match stat.kind {
            Kind::File => {}
            Kind::Link => return Err(ScopeError::DeniedReparse),
            Kind::Directory | Kind::Other => return Err(ScopeError::NotAFile),
        }
        calls
            .unlinkat(self.base(), leaf, Remove::File)
            .map_err(mapped)
    }

    /// Whether this and `other` hold one directory object: `fstat` of the two
    /// descriptors gives one `st_dev` and `st_ino`, and the roots they were
    /// walked from are on one mount. The caller walks the path afresh with
    /// [`ScopedDir::open_parent`] and asks whether it still leads to the
    /// directory it holds. The answer is of the objects only: the names on
    /// the way are in [`ScopedParent::real_names`] of the fresh walk, which
    /// the caller compares itself.
    pub fn same_directory(&self, other: &ScopedParent<'_>) -> Result<bool, ScopeError> {
        let calls = sys::active();
        let mine = calls.fstat(self.base()).map_err(io_error)?;
        let theirs = calls.fstat(other.base()).map_err(io_error)?;
        Ok(same_object(&mine, &theirs) && self.root.mount == other.root.mount)
    }

    /// Removes the empty directory `leaf` of the held directory, which must
    /// be the one `expected` holds: `unlinkat(dir, leaf, AT_REMOVEDIR)`, after
    /// a look at `leaf` that follows no link. An absent `leaf` is
    /// [`ScopeError::NotFound`], a link or an entry across a mount
    /// [`ScopeError::DeniedReparse`], another kind
    /// [`ScopeError::NotADirectory`], another directory
    /// [`ScopeError::Denied`], and a `leaf` that is not the name the
    /// filesystem stores [`ScopeError::DeniedName`]. A directory that holds
    /// entries is [`ScopeError::Io`] of kind
    /// [`std::io::ErrorKind::DirectoryNotEmpty`], which the system decides in
    /// the removal itself. None of these removes anything, and no entry is
    /// ever removed to make a directory empty.
    ///
    /// `unlinkat` acts on the name: a directory exchanged for another empty
    /// one between the look and the call is what it removes, inside the held
    /// directory, as [`ScopedParent::remove_file`] states of a file.
    /// `expected` is closed when this returns.
    pub fn remove_empty(
        &self,
        leaf: &str,
        expected: ScopedParent<'_>,
    ) -> Result<(), ScopeError> {
        name::check_name(leaf)?;
        let calls = sys::active();
        let held = calls.fstat(expected.base()).map_err(io_error)?;
        self.names_held(&*calls, leaf, &held)?;
        calls
            .unlinkat(self.base(), leaf, Remove::Directory)
            .map_err(remove_directory_error)
    }

    /// Refuses unless `leaf` is the exact name, in this directory, of the
    /// open object `held` describes, and a file's only name. The scan for the
    /// stored name comes first and the look at `leaf` after it, so that the
    /// caller's removal follows the look closely; the look's refusal is the
    /// one reported when both have one.
    fn names_held(
        &self,
        calls: &dyn Calls,
        leaf: &str,
        held: &Stat,
    ) -> Result<(), ScopeError> {
        let stored = self.root.real_name(calls, self.base(), held);
        let found = calls.fstatat(self.base(), leaf).map_err(mapped)?;
        if found.kind == Kind::Link {
            return Err(ScopeError::DeniedReparse);
        }
        if found.kind != held.kind {
            return Err(if held.kind == Kind::Directory {
                ScopeError::NotADirectory
            } else {
                ScopeError::NotAFile
            });
        }
        self.root.same_mount(calls, self.base(), leaf, &found)?;
        if !same_object(held, &found) || (found.kind == Kind::File && found.nlink != 1)
        {
            return Err(ScopeError::Denied);
        }
        if stored? != leaf {
            return Err(ScopeError::DeniedName);
        }
        Ok(())
    }

    /// Creates the directory `leaf` in the held directory, exclusively:
    /// `mkdirat` with mode `0o755` relative to the held descriptor. An
    /// existing entry of that name, a link included, is
    /// [`ScopeError::AlreadyExists`], and nothing changes. Nothing is created
    /// and then removed.
    pub fn create_directory(&self, leaf: &str) -> Result<(), ScopeError> {
        name::check_name(leaf)?;
        sys::active().mkdirat(self.base(), leaf).map_err(mapped)
    }

    /// Makes the directory's entries durable: `fsync` of the held
    /// descriptor, and on macOS `fcntl(F_FULLFSYNC)` after it. The call
    /// exists so that a caller flushes a directory after every move.
    pub fn flush(&self) -> Result<(), ScopeError> {
        flush_descriptor(&*sys::active(), self.base())
    }

    /// Refuses what is known to make a move to `leaf` fail, before any file
    /// is staged: `fstatat` of `leaf` with `AT_SYMLINK_NOFOLLOW`. An absent
    /// `leaf` passes. A link is [`ScopeError::DeniedReparse`]; a directory or
    /// another kind [`ScopeError::NotAFile`]; an entry on another device or
    /// mount than the root's [`ScopeError::DeniedReparse`]; a link count
    /// above one [`ScopeError::Denied`]. A read-only mode is no refusal: on
    /// POSIX the file's mode does not protect its name, and the rename
    /// replaces it. There is no fallback of any kind. The preflight creates
    /// and changes nothing.
    pub fn preflight(&self, leaf: &str) -> Result<(), ScopeError> {
        name::check_name(leaf)?;
        let calls = sys::active();
        let stat = match calls.fstatat(self.base(), leaf) {
            Err(Errno::NoEntry) => return Ok(()),
            answer => answer.map_err(mapped)?,
        };
        match stat.kind {
            Kind::File => {}
            Kind::Link => return Err(ScopeError::DeniedReparse),
            Kind::Directory | Kind::Other => return Err(ScopeError::NotAFile),
        }
        self.root.same_mount(&*calls, self.base(), leaf, &stat)?;
        if stat.nlink > 1 {
            return Err(ScopeError::Denied);
        }
        Ok(())
    }
}

/// `fsync` of `fd`, and on macOS `fcntl(F_FULLFSYNC)` after it.
fn flush_descriptor(calls: &dyn Calls, fd: RawFd) -> Result<(), ScopeError> {
    calls.fsync(fd).map_err(io_error)?;
    if sys::FULL_FSYNC {
        calls.full_fsync(fd).map_err(io_error)?;
    }
    Ok(())
}

impl ScopedFile {
    /// Writes the file's data and its own metadata to the disk: `fsync` of
    /// the descriptor, and on macOS `fcntl(F_FULLFSYNC)` after it. Nothing is
    /// said of the directory that holds it; [`ScopedParent::flush`] is the
    /// caller's next step after a move.
    pub fn flush(&mut self) -> Result<(), ScopeError> {
        flush_descriptor(&*sys::active(), sys::fd_of(&self.file))
    }

    /// Renames this file to the one name `leaf` in `parent`'s held
    /// directory. POSIX has no rename by descriptor, so the rename names the
    /// file by the name it has in `parent`, the last of its real names:
    /// `renameat(dir, name, dir, leaf)` for [`RenameMode::Replace`], and for
    /// [`RenameMode::NoReplace`] the rename that replaces nothing,
    /// `renameat2` with `RENAME_NOREPLACE` on Linux and `renameatx_np` with
    /// `RENAME_EXCL` on macOS, one call: an existing entry of that name is
    /// [`ScopeError::AlreadyExists`] and both files are unchanged; a kernel
    /// or a volume without the flag (`EINVAL`, `ENOTSUP`) is
    /// [`ScopeError::Unsupported`], and no other rename follows. A move
    /// across a mount (`EXDEV`) is [`ScopeError::DeniedReparse`] and a
    /// directory in the destination's place (`EISDIR`)
    /// [`ScopeError::NotAFile`]; neither is retried another way, and nothing
    /// is copied.
    ///
    /// Only a file [`ScopedParent::create_for_publish`] created can be
    /// renamed; any other is [`ScopeError::Denied`] before any call. The file
    /// must be in `parent` under its name: an `fstatat` of that name that
    /// does not report this descriptor's device and inode is
    /// [`ScopeError::Denied`], an absent name [`ScopeError::NotFound`]. That
    /// check is not a detection of an exchange: the name can be exchanged
    /// between it and the rename, which then renames the other entry, inside
    /// the held directory.
    ///
    /// The descriptor stays open, so the caller asks [`ScopedFile::is_still`]
    /// afterwards whether the destination names the object it staged. On
    /// success the real names become `parent`'s followed by `leaf`.
    pub fn rename_into(
        &mut self,
        parent: &ScopedParent<'_>,
        leaf: &str,
        mode: RenameMode,
    ) -> Result<(), ScopeError> {
        if !self.renamable() {
            return Err(ScopeError::Denied);
        }
        name::check_name(leaf)?;
        let source = self.real_names.last().cloned().ok_or(ScopeError::Denied)?;
        let calls = sys::active();
        let mine = calls.fstat(sys::fd_of(&self.file)).map_err(io_error)?;
        let staged = calls.fstatat(parent.base(), &source).map_err(mapped)?;
        if staged.kind != Kind::File || staged.dev != mine.dev || staged.ino != mine.ino
        {
            return Err(ScopeError::Denied);
        }
        match mode {
            RenameMode::Replace => calls
                .renameat(parent.base(), &source, leaf)
                .map_err(rename_error)?,
            RenameMode::NoReplace => calls
                .rename_exclusive(parent.base(), &source, leaf)
                .map_err(|errno| match errno {
                    Errno::Invalid | Errno::NotSupported => ScopeError::Unsupported,
                    other => rename_error(other),
                })?,
        }
        let mut real_names = parent.real_names.clone();
        real_names.push(leaf.to_owned());
        self.real_names = real_names;
        Ok(())
    }

    /// Takes a lock the operating system holds for this descriptor's open
    /// file: `flock` with `LOCK_SH` for [`LockMode::Shared`] or `LOCK_EX`
    /// for [`LockMode::Exclusive`], and always `LOCK_NB`. Another holder in
    /// the way (`EWOULDBLOCK`) is [`ScopeError::Busy`], at once; the caller
    /// retries within its bound. The lock is advisory, and every vibra
    /// command honours it. It ends when every descriptor of the open file is
    /// closed, so when the process ends; the crate never unlocks it
    /// otherwise. The descriptor carries `O_CLOEXEC`, so a child process
    /// keeps no copy once it executes its program; a child that another
    /// thread is starting holds one until then, and with it the lock, which
    /// the crate documentation states.
    pub fn lock(&self, mode: LockMode) -> Result<(), ScopeError> {
        match sys::active().flock(sys::fd_of(&self.file), mode) {
            Ok(()) => Ok(()),
            Err(Errno::WouldBlock) => Err(ScopeError::Busy),
            Err(other) => Err(io_error(other)),
        }
    }

    /// Lets the owner execute this file, which the crate just created:
    /// `fchmod` of the descriptor to the mode it has, with the owner's execute
    /// bit, and that of the group and of others where they may read. So the
    /// process mask that limited the creation limits this too. A creation
    /// itself never grants the permission.
    ///
    /// A file the crate opened and did not create is [`ScopeError::Denied`]
    /// before any call. The mode is metadata that [`ScopedFile::flush`]
    /// writes, so the caller flushes after this.
    pub fn make_executable(&self) -> Result<(), ScopeError> {
        if !matches!(self.origin, Origin::Created | Origin::Staged) {
            return Err(ScopeError::Denied);
        }
        let calls = sys::active();
        let held = calls
            .fstat(sys::fd_of(&self.file))
            .map_err(io_error)?
            .permissions;
        let granted = held | 0o100 | ((held & 0o044) >> 2);
        calls.fchmod(&self.file, granted).map_err(io_error)
    }

    /// Whether the owner's execute bit of this file is set now, by `fstat` of
    /// the descriptor. Any opened file can be asked. Neither who the owner is
    /// nor whether the volume permits execution is looked at.
    pub fn owner_executable(&self) -> Result<bool, ScopeError> {
        let stat = sys::active()
            .fstat(sys::fd_of(&self.file))
            .map_err(io_error)?;
        Ok(stat.permissions & 0o100 != 0)
    }

    /// Removes `leaf` of `parent`, which must be this file: the one the caller
    /// opened with [`ScopedDir::open_read`] and verified through this
    /// descriptor. A file opened or created another way is
    /// [`ScopeError::Denied`] before any call. An absent `leaf` is
    /// [`ScopeError::NotFound`], a link or an entry across a mount
    /// [`ScopeError::DeniedReparse`], another kind [`ScopeError::NotAFile`],
    /// another file or one with a second link [`ScopeError::Denied`], and a
    /// `leaf` that is not the name the filesystem stores
    /// [`ScopeError::DeniedName`]. None of these removes anything.
    ///
    /// `unlinkat` acts on the name: a file exchanged for this one between the
    /// look and the call is what it removes, inside the held directory, as
    /// [`ScopedParent::remove_file`] states.
    ///
    /// The descriptor, and a lock taken on it, is held through the removal and
    /// closed when this returns, whether it removed the file or not.
    pub fn remove_held(
        self,
        parent: &ScopedParent<'_>,
        leaf: &str,
    ) -> Result<(), ScopeError> {
        if self.origin != Origin::Read {
            return Err(ScopeError::Denied);
        }
        name::check_name(leaf)?;
        let calls = sys::active();
        let held = calls.fstat(sys::fd_of(&self.file)).map_err(io_error)?;
        parent.names_held(&*calls, leaf, &held)?;
        calls
            .unlinkat(parent.base(), leaf, Remove::File)
            .map_err(mapped)
    }

    /// Whether this descriptor still is the object the name `leaf` of
    /// `parent` refers to: `fstat` of the descriptor against `fstatat` of
    /// `leaf` with `AT_SYMLINK_NOFOLLOW`, which must report a regular file
    /// with one link and the same `st_dev` and `st_ino`. A link, a
    /// directory, another kind, or no entry in the name's place answers
    /// `false`.
    pub fn is_still(
        &self,
        parent: &ScopedParent<'_>,
        leaf: &str,
    ) -> Result<bool, ScopeError> {
        name::check_name(leaf)?;
        let calls = sys::active();
        let mine = calls.fstat(sys::fd_of(&self.file)).map_err(io_error)?;
        let theirs = match calls.fstatat(parent.base(), leaf) {
            Ok(stat) => stat,
            Err(Errno::NoEntry) => return Ok(false),
            Err(other) => return Err(mapped(other)),
        };
        Ok(theirs.kind == Kind::File
            && theirs.nlink == 1
            && theirs.dev == mine.dev
            && theirs.ino == mine.ino)
    }
}

impl ScopedListing {
    /// The name the filesystem reports for each component of the directory,
    /// empty for the root.
    pub fn real_names(&self) -> &[String] {
        &self.real_names
    }

    /// The names of the directory's entries, without `.` and `..`, sorted by
    /// Unicode scalar. A name that is not Unicode is
    /// [`ScopeError::NotUnicode`].
    pub fn entries(self) -> Result<Vec<String>, ScopeError> {
        let calls = sys::active();
        let mut names = Vec::new();
        read_stream(&*calls, self.fd, |entry| {
            names.push(entry.name.clone());
            false
        })
        .map_err(io_error)?;
        let mut names = names
            .into_iter()
            .map(|name| String::from_utf8(name).map_err(|_| ScopeError::NotUnicode))
            .collect::<Result<Vec<String>, ScopeError>>()?;
        names.sort_unstable();
        Ok(names)
    }
}

/// Closes `file`, reporting what `close` answers, which dropping a file
/// does not.
///
/// # Errors
///
/// The system reported the close as failed; the descriptor is not valid
/// after the call either way.
pub fn close(file: File) -> io::Result<()> {
    sys::release(file).close().map_err(Errno::into_io)
}

/// Whether the open `file` is a regular file: `fstat` of its descriptor
/// says so. A pipe, a terminal, and a character device are not.
pub fn is_regular_file(file: &File) -> bool {
    sys::active()
        .fstat(sys::fd_of(file))
        .is_ok_and(|stat| stat.kind == Kind::File)
}
