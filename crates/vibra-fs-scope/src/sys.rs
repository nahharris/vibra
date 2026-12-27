//! The system-call seam of the POSIX adapter.
//!
//! Every system call the POSIX adapter makes goes through the one trait
//! `Calls`, with one method per call: `open` and `openat`, `lstat`, `fstat`
//! and `fstatat`, `statx`, `fstatfs`, `fdopendir`, `readdir`, and `closedir`,
//! `renameat` and the no-replace rename, `unlinkat` of a file and of an empty
//! directory, `mkdirat`, `fchmod`, `fsync`, the `fcntl` of `F_FULLFSYNC`,
//! `flock`, and `close`. Its real implementation is
//! the only code of the adapter that calls `libc`, and it exists on Linux and
//! macOS only. Every method takes a descriptor and at most one name, never a
//! path with a separator, except `open`, which acquires the root once, and
//! `lstat`, which tells why that open failed.
//!
//! The scripted implementation, [`Script`], lies between the adapter and the
//! real calls of the thread that installs it. It records every call, and for
//! the calls a test selects it fails the call with a chosen [`Errno`], runs a
//! hook just before the call (which can exchange an entry on the real
//! filesystem, or start another operation), or answers a different inode.
//! So every refusal branch of the adapter runs on Linux and on macOS without
//! a prepared volume. The types compile on every platform; on a platform
//! whose adapter makes no POSIX call, [`Script::install`] answers `None`.

#![cfg_attr(not(any(target_os = "linux", target_os = "macos")), allow(dead_code))]

use std::any::Any;
use std::cell::RefCell;
use std::fmt;
use std::fs::File;
use std::io;
use std::path::Path;
use std::rc::Rc;

use crate::LockMode;

/// A descriptor number, as the system gives it.
pub(crate) type RawFd = i32;

/// Whether the adapter of this build calls the system through this seam:
/// on Linux and macOS it does.
const SEAM: bool = cfg!(any(target_os = "linux", target_os = "macos"));

/// Whether the adapter asks `statx` for the mount identifier of every
/// opened entry: Linux. On macOS the device alone identifies a mount.
pub(crate) const MOUNT_IDS: bool = cfg!(target_os = "linux");

/// Whether a flush adds `fcntl(F_FULLFSYNC)` after `fsync`: macOS.
pub(crate) const FULL_FSYNC: bool = cfg!(target_os = "macos");

/// The failures of a system call the adapter tells apart, by the name of
/// the `errno` value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Errno {
    /// `ENOENT`: no entry of that name.
    NoEntry,
    /// `EEXIST`: an entry of that name exists.
    Exists,
    /// `ELOOP`: the name is a symbolic link and the call follows none.
    Loop,
    /// `ENOTDIR`: a directory was required.
    NotDirectory,
    /// `EISDIR`: the entry is a directory.
    IsDirectory,
    /// `EXDEV`: the two names are not on the same mounted filesystem.
    CrossDevice,
    /// `EWOULDBLOCK`: the lock is held and the call does not wait.
    WouldBlock,
    /// `EACCES`: permission denied.
    Access,
    /// `EINVAL`: the call or a flag is not valid here.
    Invalid,
    /// `ENOTSUP`, `EOPNOTSUPP`, or `ENOSYS`: the kernel or the volume does
    /// not support the call or the flag.
    NotSupported,
    /// `ENAMETOOLONG`: the name is too long.
    NameTooLong,
    /// `ENOTEMPTY`: the directory holds entries.
    NotEmpty,
    /// Any other value.
    Other(i32),
}

impl Errno {
    /// The I/O error that reports this failure.
    pub(crate) fn into_io(self) -> io::Error {
        let kind = match self {
            Self::Other(raw) => return io::Error::from_raw_os_error(raw),
            Self::NoEntry => io::ErrorKind::NotFound,
            Self::Exists => io::ErrorKind::AlreadyExists,
            Self::Access => io::ErrorKind::PermissionDenied,
            Self::WouldBlock => io::ErrorKind::WouldBlock,
            Self::Invalid => io::ErrorKind::InvalidInput,
            Self::NotSupported => io::ErrorKind::Unsupported,
            Self::NotEmpty => io::ErrorKind::DirectoryNotEmpty,
            Self::Loop
            | Self::NotDirectory
            | Self::IsDirectory
            | Self::CrossDevice
            | Self::NameTooLong => io::ErrorKind::Other,
        };
        io::Error::new(kind, format!("{self:?}"))
    }
}

/// One system call of the seam, as the call log names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    /// `open(2)` of the root's path.
    Open,
    /// `lstat(2)` of the root's path, after its `open` failed.
    Lstat,
    /// `openat(2)` of one name relative to a descriptor.
    Openat,
    /// `fstat(2)` of a descriptor.
    Fstat,
    /// `fstatat(2)` of one name, `AT_SYMLINK_NOFOLLOW`.
    Fstatat,
    /// `statx(2)` for `STATX_MNT_ID`.
    Statx,
    /// `fstatfs(2)` of a descriptor.
    Fstatfs,
    /// `fdopendir(3)` of a fresh descriptor.
    Fdopendir,
    /// `readdir(3)` of one stream.
    Readdir,
    /// `closedir(3)` of one stream.
    Closedir,
    /// `renameat(2)`, which replaces.
    Renameat,
    /// `renameat2(2)` with `RENAME_NOREPLACE` (Linux) or `renameatx_np(2)`
    /// with `RENAME_EXCL` (macOS), which replaces nothing.
    RenameExclusive,
    /// `unlinkat(2)` of one name, without `AT_REMOVEDIR`.
    Unlinkat,
    /// `unlinkat(2)` of one name with `AT_REMOVEDIR`, which removes an empty
    /// directory and nothing else.
    RemoveDirectory,
    /// `mkdirat(2)` of one name.
    Mkdirat,
    /// `fchmod(2)` of a descriptor.
    Fchmod,
    /// `fsync(2)` of a descriptor.
    Fsync,
    /// `fcntl(2)` with `F_FULLFSYNC` (macOS).
    FullFsync,
    /// `flock(2)` with `LOCK_NB`.
    Flock,
    /// `close(2)` of a descriptor.
    Close,
}

/// One call the scripted seam recorded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Logged {
    /// The call.
    pub call: Call,
    /// The descriptor the call acted on, or relative to: for a rename, the
    /// held directory. `-1` for `open`, which takes a path.
    pub fd: i32,
    /// The one name the call took; empty when it took none.
    pub name: String,
    /// The failure the call answered, `None` for a success.
    pub failed: Option<Errno>,
}

/// The kind of an entry, from its `st_mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `S_IFREG`.
    File,
    /// `S_IFDIR`.
    Directory,
    /// `S_IFLNK`.
    Link,
    /// Any other type: a device, a pipe, a socket.
    Other,
}

/// What `fstat` and `fstatat` report of an entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stat {
    /// The type of the entry.
    pub(crate) kind: Kind,
    /// `st_dev`, the device the entry is on.
    pub(crate) dev: i128,
    /// `st_ino`, the entry's inode number on that device.
    pub(crate) ino: u64,
    /// `st_nlink`, the number of names the entry has.
    pub(crate) nlink: u64,
    /// `st_size`, the byte length of a regular file.
    pub(crate) size: u64,
    /// The nine permission bits of `st_mode`.
    pub(crate) permissions: u32,
}

/// What `fstatfs` says of the volume a descriptor is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Volume {
    /// A filesystem of this machine.
    Local,
    /// A remote or user-space filesystem, by the name of its type.
    Remote(String),
}

/// One entry a directory stream reported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    /// `d_name`, the name the filesystem stores, as bytes.
    pub(crate) name: Vec<u8>,
    /// `d_ino`, the inode number the entry names.
    pub(crate) ino: u64,
}

/// An open directory stream, which owns the descriptor it was opened on.
pub(crate) struct Stream {
    /// The implementation's own state of the stream.
    inner: Box<dyn Any>,
    /// The descriptor the stream was opened on, for the call log.
    fd: RawFd,
}

impl fmt::Debug for Stream {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Stream")
            .field("fd", &self.fd)
            .finish()
    }
}

/// How `openat` opens one name. Every open adds `O_NOFOLLOW` and
/// `O_CLOEXEC`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum How {
    /// A directory to walk through, hold, list, or scan: `O_RDONLY |
    /// O_DIRECTORY`.
    Directory,
    /// An entry whose metadata alone is read: `O_PATH` on Linux, `O_RDONLY
    /// | O_NONBLOCK | O_NOCTTY` on macOS.
    Inspect,
    /// An existing file to read: `O_RDONLY | O_NONBLOCK | O_NOCTTY`.
    Read,
    /// An existing file to replace later: `O_WRONLY | O_NONBLOCK |
    /// O_NOCTTY`, never `O_TRUNC`.
    Write,
    /// A new file: `O_WRONLY | O_CREAT | O_EXCL`, mode `0o644`.
    Create,
}

/// What `unlinkat` removes. The other kind in the name's place fails the
/// call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Remove {
    /// An entry that is no directory: flags 0.
    File,
    /// An empty directory: `AT_REMOVEDIR`.
    Directory,
}

/// The system calls of the POSIX adapter, one method each.
pub(crate) trait Calls {
    /// `open(2)` of the root's `path` with `O_RDONLY | O_DIRECTORY |
    /// O_NOFOLLOW | O_CLOEXEC`. The descriptor is above those of the standard
    /// streams, also in a process that has one of them closed.
    fn open(&self, path: &Path) -> Result<RawFd, Errno>;
    /// `lstat(2)` of the root's `path`, not following a link.
    fn lstat(&self, path: &Path) -> Result<Stat, Errno>;
    /// `openat(2)` of the one name `name` relative to `dir`. The descriptor is
    /// above those of the standard streams, as that of `open`.
    fn openat(&self, dir: RawFd, name: &str, how: How) -> Result<RawFd, Errno>;
    /// `fstat(2)` of `fd`.
    fn fstat(&self, fd: RawFd) -> Result<Stat, Errno>;
    /// `fstatat(2)` of `name` relative to `dir`, `AT_SYMLINK_NOFOLLOW`.
    fn fstatat(&self, dir: RawFd, name: &str) -> Result<Stat, Errno>;
    /// `statx(2)` of `name` relative to `dir` (of `dir` itself when `name`
    /// is empty), not following a link, asking for `STATX_MNT_ID`: the mount
    /// identifier, or `None` when the result mask lacks it.
    fn statx(&self, dir: RawFd, name: &str) -> Result<Option<u64>, Errno>;
    /// `fstatfs(2)` of `fd`: whether its volume is remote.
    fn fstatfs(&self, fd: RawFd) -> Result<Volume, Errno>;
    /// `fdopendir(3)` of `fd`, which the stream owns on success.
    fn fdopendir(&self, fd: RawFd) -> Result<Stream, Errno>;
    /// `readdir(3)`: the next entry, `None` at the end.
    fn readdir(&self, stream: &mut Stream) -> Result<Option<Entry>, Errno>;
    /// `closedir(3)`, which closes the stream's descriptor.
    fn closedir(&self, stream: Stream) -> Result<(), Errno>;
    /// `renameat(2)` of `from` to `to`, both relative to `dir`.
    fn renameat(&self, dir: RawFd, from: &str, to: &str) -> Result<(), Errno>;
    /// The rename of `from` to `to`, both relative to `dir`, that replaces
    /// nothing: `renameat2(2)` with `RENAME_NOREPLACE` on Linux,
    /// `renameatx_np(2)` with `RENAME_EXCL` on macOS.
    fn rename_exclusive(&self, dir: RawFd, from: &str, to: &str) -> Result<(), Errno>;
    /// `unlinkat(2)` of `name` relative to `dir`, with the flags of `what`.
    fn unlinkat(&self, dir: RawFd, name: &str, what: Remove) -> Result<(), Errno>;
    /// `mkdirat(2)` of `name` relative to `dir`, mode `0o755`.
    fn mkdirat(&self, dir: RawFd, name: &str) -> Result<(), Errno>;
    /// `fchmod(2)` of the descriptor of `file` to `permissions`. It takes the
    /// file, not its number, so that the real call is the standard library's.
    fn fchmod(&self, file: &File, permissions: u32) -> Result<(), Errno>;
    /// `fsync(2)` of `fd`.
    fn fsync(&self, fd: RawFd) -> Result<(), Errno>;
    /// `fcntl(2)` of `fd` with `F_FULLFSYNC` (macOS).
    fn full_fsync(&self, fd: RawFd) -> Result<(), Errno>;
    /// `flock(2)` of `fd` with `LOCK_SH` or `LOCK_EX`, and `LOCK_NB`.
    fn flock(&self, fd: RawFd, mode: LockMode) -> Result<(), Errno>;
    /// `close(2)` of `fd`.
    fn close(&self, fd: RawFd) -> Result<(), Errno>;
}

thread_local! {
    /// The scripted seam this thread installed, if any.
    static SCRIPTED: RefCell<Option<Rc<dyn Calls>>> = const { RefCell::new(None) };
}

/// The calls of this thread: its scripted seam when one is installed, the
/// real calls otherwise.
pub(crate) fn active() -> Rc<dyn Calls> {
    SCRIPTED
        .try_with(|scripted| scripted.borrow().clone())
        .ok()
        .flatten()
        .unwrap_or_else(real)
}

/// A descriptor the adapter owns. Dropping it closes it, through the seam;
/// [`Owned::close`] reports the close.
#[derive(Debug)]
pub(crate) struct Owned(RawFd);

impl Owned {
    /// Takes ownership of `fd`, which a successful call returned.
    pub(crate) fn new(fd: RawFd) -> Self {
        Self(fd)
    }

    /// The descriptor number.
    pub(crate) fn fd(&self) -> RawFd {
        self.0
    }

    /// Gives up ownership without closing.
    pub(crate) fn into_raw(self) -> RawFd {
        let fd = self.0;
        std::mem::forget(self);
        fd
    }

    /// Closes the descriptor, reporting what `close` answers.
    pub(crate) fn close(self) -> Result<(), Errno> {
        active().close(self.into_raw())
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        let _ = active().close(self.0);
    }
}

// --- The scripted seam -----------------------------------------------------

/// Which call a step of a [`Script`] applies to: the `nth` call of the kind
/// `call` (the first by default) after the script is installed, counting
/// only the calls that take the name `named` when one is given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct When {
    call: Call,
    name: Option<String>,
    nth: usize,
}

impl When {
    /// The first call of the kind `call`.
    pub fn call(call: Call) -> Self {
        Self {
            call,
            name: None,
            nth: 1,
        }
    }

    /// Only the calls that take the one name `name`.
    #[must_use]
    pub fn named(mut self, name: &str) -> Self {
        self.name = Some(name.to_owned());
        self
    }

    /// The `nth` matching call, counting from one.
    #[must_use]
    pub fn nth(mut self, nth: usize) -> Self {
        self.nth = nth;
        self
    }

    fn matches(&self, call: Call, name: &str) -> bool {
        self.call == call && self.name.as_deref().is_none_or(|wanted| wanted == name)
    }
}

/// What a step does at its call.
enum Action {
    /// The call is not made; it answers this failure.
    Fail(Errno),
    /// The hook runs just before the call is made.
    Before(Box<dyn FnMut()>),
    /// The call is made and answers another inode number.
    OtherInode,
    /// The call is made and answers another device.
    OtherDevice,
    /// The call is made and answers another mount identifier.
    OtherMount,
}

impl fmt::Debug for Action {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fail(errno) => write!(formatter, "Fail({errno:?})"),
            Self::Before(_) => formatter.write_str("Before"),
            Self::OtherInode => formatter.write_str("OtherInode"),
            Self::OtherDevice => formatter.write_str("OtherDevice"),
            Self::OtherMount => formatter.write_str("OtherMount"),
        }
    }
}

/// One step of a script, which acts once.
#[derive(Debug)]
struct Step {
    when: When,
    seen: usize,
    action: Option<Action>,
}

/// A script for the seam: the steps a test chooses, each acting once at its
/// call. Install it with [`Script::install`]; every other call goes to the
/// real system unchanged, and every call is recorded.
#[derive(Debug, Default)]
pub struct Script {
    steps: Vec<Step>,
    without_mount_id: bool,
    remote_volume: bool,
}

impl Script {
    /// A script with no step.
    pub fn new() -> Self {
        Self::default()
    }

    fn step(mut self, when: When, action: Action) -> Self {
        self.steps.push(Step {
            when,
            seen: 0,
            action: Some(action),
        });
        self
    }

    /// The call `when` is not made and answers `errno`.
    #[must_use]
    pub fn fail(self, when: When, errno: Errno) -> Self {
        self.step(when, Action::Fail(errno))
    }

    /// `hook` runs just before the call `when` is made. The hook may use
    /// the real filesystem and the adapter; its own calls go through this
    /// script too.
    #[must_use]
    pub fn before(self, when: When, hook: impl FnMut() + 'static) -> Self {
        self.step(when, Action::Before(Box::new(hook)))
    }

    /// The call `when`, an `fstat` or an `fstatat`, answers an inode number
    /// that is not the entry's.
    #[must_use]
    pub fn other_inode(self, when: When) -> Self {
        self.step(when, Action::OtherInode)
    }

    /// The call `when`, an `fstat` or an `fstatat`, answers a device that is
    /// not the entry's, as an entry across a mount has.
    #[must_use]
    pub fn other_device(self, when: When) -> Self {
        self.step(when, Action::OtherDevice)
    }

    /// The call `when`, a `statx`, answers a mount identifier that is not
    /// the entry's, as an entry below a bind mount has.
    #[must_use]
    pub fn other_mount(self, when: When) -> Self {
        self.step(when, Action::OtherMount)
    }

    /// Every `statx` answers a result whose mask lacks `STATX_MNT_ID`, as a
    /// kernel before Linux 5.8 does.
    #[must_use]
    pub fn without_mount_id(mut self) -> Self {
        self.without_mount_id = true;
        self
    }

    /// Every `fstatfs` answers a remote filesystem, as on an NFS mount.
    #[must_use]
    pub fn remote_volume(mut self) -> Self {
        self.remote_volume = true;
        self
    }

    /// Installs the script for this thread until the returned guard drops.
    /// `None` on a platform whose adapter makes no POSIX call.
    pub fn install(self) -> Option<Installed> {
        if !SEAM {
            return None;
        }
        let scripted = Rc::new(Scripted {
            inner: active(),
            state: RefCell::new(State {
                steps: self.steps,
                without_mount_id: self.without_mount_id,
                remote_volume: self.remote_volume,
                log: Vec::new(),
            }),
        });
        let calls: Rc<dyn Calls> = scripted.clone();
        SCRIPTED.with(|slot| *slot.borrow_mut() = Some(calls));
        Some(Installed { scripted })
    }
}

/// An installed [`Script`]. Dropping it uninstalls the script.
#[derive(Debug)]
pub struct Installed {
    scripted: Rc<Scripted>,
}

impl Installed {
    /// Every call made through the script so far, in order.
    pub fn log(&self) -> Vec<Logged> {
        self.scripted.state.borrow().log.clone()
    }

    /// The calls of the log, without their arguments.
    pub fn calls(&self) -> Vec<Call> {
        self.log().into_iter().map(|logged| logged.call).collect()
    }
}

impl Drop for Installed {
    fn drop(&mut self) {
        let _ = SCRIPTED.try_with(|slot| slot.borrow_mut().take());
    }
}

/// The steps, the log, and the switches of a script.
#[derive(Debug)]
struct State {
    steps: Vec<Step>,
    without_mount_id: bool,
    remote_volume: bool,
    log: Vec<Logged>,
}

/// What a call answers in place of the real values.
#[derive(Clone, Copy, Debug, Default)]
struct Changes {
    other_inode: bool,
    other_device: bool,
    other_mount: bool,
}

/// What the steps of one call decided.
#[derive(Default)]
struct Fired {
    hooks: Vec<Box<dyn FnMut()>>,
    fail: Option<Errno>,
    changes: Changes,
}

/// The scripted implementation: the steps of a script over the calls that
/// were active when it was installed.
struct Scripted {
    inner: Rc<dyn Calls>,
    state: RefCell<State>,
}

impl fmt::Debug for Scripted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Scripted")
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl Scripted {
    /// Counts the call against every step and takes the actions due.
    fn fire(&self, call: Call, name: &str) -> Fired {
        let mut fired = Fired::default();
        let mut state = self.state.borrow_mut();
        for step in &mut state.steps {
            if step.action.is_none() || !step.when.matches(call, name) {
                continue;
            }
            step.seen += 1;
            if step.seen != step.when.nth {
                continue;
            }
            match step.action.take() {
                Some(Action::Fail(errno)) => fired.fail = Some(errno),
                Some(Action::Before(hook)) => fired.hooks.push(hook),
                Some(Action::OtherInode) => fired.changes.other_inode = true,
                Some(Action::OtherDevice) => fired.changes.other_device = true,
                Some(Action::OtherMount) => fired.changes.other_mount = true,
                None => {}
            }
        }
        fired
    }

    fn record(&self, call: Call, fd: RawFd, name: &str, failed: Option<Errno>) {
        self.state.borrow_mut().log.push(Logged {
            call,
            fd,
            name: name.to_owned(),
            failed,
        });
    }

    /// Makes one call: the hooks due run first, with no state borrowed; a
    /// failure due answers instead of the call; the call is recorded.
    fn run<T>(
        &self,
        call: Call,
        fd: RawFd,
        name: &str,
        real: impl FnOnce() -> Result<T, Errno>,
    ) -> (Result<T, Errno>, Changes) {
        let fired = self.fire(call, name);
        for mut hook in fired.hooks {
            hook();
        }
        let result = match fired.fail {
            Some(errno) => Err(errno),
            None => real(),
        };
        self.record(call, fd, name, result.as_ref().err().copied());
        (result, fired.changes)
    }

    fn plain<T>(
        &self,
        call: Call,
        fd: RawFd,
        name: &str,
        real: impl FnOnce() -> Result<T, Errno>,
    ) -> Result<T, Errno> {
        self.run(call, fd, name, real).0
    }

    fn stat(
        &self,
        call: Call,
        fd: RawFd,
        name: &str,
        real: impl FnOnce() -> Result<Stat, Errno>,
    ) -> Result<Stat, Errno> {
        let (result, changes) = self.run(call, fd, name, real);
        result.map(|stat| Stat {
            ino: if changes.other_inode {
                stat.ino ^ (1 << 40)
            } else {
                stat.ino
            },
            dev: if changes.other_device {
                stat.dev ^ 1
            } else {
                stat.dev
            },
            ..stat
        })
    }
}

impl Calls for Scripted {
    fn open(&self, path: &Path) -> Result<RawFd, Errno> {
        self.plain(Call::Open, -1, "", || self.inner.open(path))
    }

    fn lstat(&self, path: &Path) -> Result<Stat, Errno> {
        self.stat(Call::Lstat, -1, "", || self.inner.lstat(path))
    }

    fn openat(&self, dir: RawFd, name: &str, how: How) -> Result<RawFd, Errno> {
        self.plain(Call::Openat, dir, name, || {
            self.inner.openat(dir, name, how)
        })
    }

    fn fstat(&self, fd: RawFd) -> Result<Stat, Errno> {
        self.stat(Call::Fstat, fd, "", || self.inner.fstat(fd))
    }

    fn fstatat(&self, dir: RawFd, name: &str) -> Result<Stat, Errno> {
        self.stat(Call::Fstatat, dir, name, || self.inner.fstatat(dir, name))
    }

    fn statx(&self, dir: RawFd, name: &str) -> Result<Option<u64>, Errno> {
        let without = self.state.borrow().without_mount_id;
        let (result, changes) = self.run(Call::Statx, dir, name, || {
            self.inner
                .statx(dir, name)
                .map(|mount| mount.filter(|_| !without))
        });
        result
            .map(|mount| mount.map(|id| if changes.other_mount { id ^ 1 } else { id }))
    }

    fn fstatfs(&self, fd: RawFd) -> Result<Volume, Errno> {
        let remote = self.state.borrow().remote_volume;
        self.plain(Call::Fstatfs, fd, "", || {
            self.inner.fstatfs(fd).map(|volume| {
                if remote {
                    Volume::Remote("nfs".to_owned())
                } else {
                    volume
                }
            })
        })
    }

    fn fdopendir(&self, fd: RawFd) -> Result<Stream, Errno> {
        self.plain(Call::Fdopendir, fd, "", || self.inner.fdopendir(fd))
    }

    fn readdir(&self, stream: &mut Stream) -> Result<Option<Entry>, Errno> {
        let fd = stream.fd;
        self.plain(Call::Readdir, fd, "", || self.inner.readdir(stream))
    }

    fn closedir(&self, stream: Stream) -> Result<(), Errno> {
        let fd = stream.fd;
        self.plain(Call::Closedir, fd, "", || self.inner.closedir(stream))
    }

    fn renameat(&self, dir: RawFd, from: &str, to: &str) -> Result<(), Errno> {
        self.plain(Call::Renameat, dir, to, || {
            self.inner.renameat(dir, from, to)
        })
    }

    fn rename_exclusive(&self, dir: RawFd, from: &str, to: &str) -> Result<(), Errno> {
        self.plain(Call::RenameExclusive, dir, to, || {
            self.inner.rename_exclusive(dir, from, to)
        })
    }

    fn unlinkat(&self, dir: RawFd, name: &str, what: Remove) -> Result<(), Errno> {
        let call = match what {
            Remove::File => Call::Unlinkat,
            Remove::Directory => Call::RemoveDirectory,
        };
        self.plain(call, dir, name, || self.inner.unlinkat(dir, name, what))
    }

    fn mkdirat(&self, dir: RawFd, name: &str) -> Result<(), Errno> {
        self.plain(Call::Mkdirat, dir, name, || self.inner.mkdirat(dir, name))
    }

    fn fchmod(&self, file: &File, permissions: u32) -> Result<(), Errno> {
        self.plain(Call::Fchmod, fd_of(file), "", || {
            self.inner.fchmod(file, permissions)
        })
    }

    fn fsync(&self, fd: RawFd) -> Result<(), Errno> {
        self.plain(Call::Fsync, fd, "", || self.inner.fsync(fd))
    }

    fn full_fsync(&self, fd: RawFd) -> Result<(), Errno> {
        self.plain(Call::FullFsync, fd, "", || self.inner.full_fsync(fd))
    }

    fn flock(&self, fd: RawFd, mode: LockMode) -> Result<(), Errno> {
        self.plain(Call::Flock, fd, "", || self.inner.flock(fd, mode))
    }

    fn close(&self, fd: RawFd) -> Result<(), Errno> {
        self.plain(Call::Close, fd, "", || self.inner.close(fd))
    }
}

// --- The real calls ----------------------------------------------------------

/// The real calls of this platform.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn real() -> Rc<dyn Calls> {
    Rc::new(real::Real)
}

/// No platform call exists here: every call answers `NotSupported`. Nothing
/// on this platform reaches it, since its adapter makes no POSIX call.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn real() -> Rc<dyn Calls> {
    Rc::new(Absent)
}

/// The calls of a platform without them.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
#[derive(Debug)]
struct Absent;

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
impl Calls for Absent {
    fn open(&self, _: &Path) -> Result<RawFd, Errno> {
        Err(Errno::NotSupported)
    }
    fn lstat(&self, _: &Path) -> Result<Stat, Errno> {
        Err(Errno::NotSupported)
    }
    fn openat(&self, _: RawFd, _: &str, _: How) -> Result<RawFd, Errno> {
        Err(Errno::NotSupported)
    }
    fn fstat(&self, _: RawFd) -> Result<Stat, Errno> {
        Err(Errno::NotSupported)
    }
    fn fstatat(&self, _: RawFd, _: &str) -> Result<Stat, Errno> {
        Err(Errno::NotSupported)
    }
    fn statx(&self, _: RawFd, _: &str) -> Result<Option<u64>, Errno> {
        Err(Errno::NotSupported)
    }
    fn fstatfs(&self, _: RawFd) -> Result<Volume, Errno> {
        Err(Errno::NotSupported)
    }
    fn fdopendir(&self, _: RawFd) -> Result<Stream, Errno> {
        Err(Errno::NotSupported)
    }
    fn readdir(&self, _: &mut Stream) -> Result<Option<Entry>, Errno> {
        Err(Errno::NotSupported)
    }
    fn closedir(&self, _: Stream) -> Result<(), Errno> {
        Err(Errno::NotSupported)
    }
    fn renameat(&self, _: RawFd, _: &str, _: &str) -> Result<(), Errno> {
        Err(Errno::NotSupported)
    }
    fn rename_exclusive(&self, _: RawFd, _: &str, _: &str) -> Result<(), Errno> {
        Err(Errno::NotSupported)
    }
    fn unlinkat(&self, _: RawFd, _: &str, _: Remove) -> Result<(), Errno> {
        Err(Errno::NotSupported)
    }
    fn mkdirat(&self, _: RawFd, _: &str) -> Result<(), Errno> {
        Err(Errno::NotSupported)
    }
    fn fchmod(&self, _: &File, _: u32) -> Result<(), Errno> {
        Err(Errno::NotSupported)
    }
    fn fsync(&self, _: RawFd) -> Result<(), Errno> {
        Err(Errno::NotSupported)
    }
    fn full_fsync(&self, _: RawFd) -> Result<(), Errno> {
        Err(Errno::NotSupported)
    }
    fn flock(&self, _: RawFd, _: LockMode) -> Result<(), Errno> {
        Err(Errno::NotSupported)
    }
    fn close(&self, _: RawFd) -> Result<(), Errno> {
        Err(Errno::NotSupported)
    }
}

/// A file that owns the descriptor `fd` from now on.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) fn into_file(fd: Owned) -> std::fs::File {
    use std::os::fd::FromRawFd;
    let raw = fd.into_raw();
    // SAFETY: `raw` was owned by `fd`, which gave up ownership without
    // closing it, so it is an open descriptor that nothing else owns; the
    // file closes it exactly once.
    unsafe { std::fs::File::from_raw_fd(raw) }
}

/// The descriptor of `file`, which the file keeps owning.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) fn fd_of(file: &std::fs::File) -> RawFd {
    use std::os::fd::AsRawFd;
    file.as_raw_fd()
}

/// No file has a descriptor here, and no script is installed to log one.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn fd_of(_file: &File) -> RawFd {
    -1
}

/// The descriptor of `file`, which the caller owns from now on.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) fn release(file: std::fs::File) -> Owned {
    use std::os::fd::IntoRawFd;
    Owned::new(file.into_raw_fd())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod real {
    //! The real calls, over `libc`: the only code of the POSIX adapter that
    //! calls the system, and with the struct layouts it reads, its only
    //! `unsafe`.

    use std::ffi::{CStr, CString};
    use std::fs::{File, Permissions};
    use std::mem::{ManuallyDrop, MaybeUninit};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::ptr::NonNull;

    use super::{Calls, Entry, Errno, How, Kind, RawFd, Remove, Stat, Stream, Volume};
    use crate::LockMode;

    /// The calls of the running system.
    #[derive(Debug)]
    pub(super) struct Real;

    /// The `errno` values the adapter tells apart, by name.
    const NAMED: &[(i32, Errno)] = &[
        (libc::ENOENT, Errno::NoEntry),
        (libc::EEXIST, Errno::Exists),
        (libc::ELOOP, Errno::Loop),
        (libc::ENOTDIR, Errno::NotDirectory),
        (libc::EISDIR, Errno::IsDirectory),
        (libc::EXDEV, Errno::CrossDevice),
        (libc::EWOULDBLOCK, Errno::WouldBlock),
        (libc::EAGAIN, Errno::WouldBlock),
        (libc::EACCES, Errno::Access),
        (libc::EINVAL, Errno::Invalid),
        (libc::ENOTSUP, Errno::NotSupported),
        (libc::EOPNOTSUPP, Errno::NotSupported),
        (libc::ENOSYS, Errno::NotSupported),
        (libc::ENAMETOOLONG, Errno::NameTooLong),
        (libc::ENOTEMPTY, Errno::NotEmpty),
    ];

    /// The failure `error` reports, by its `errno` value.
    fn named(error: &std::io::Error) -> Errno {
        let raw = error.raw_os_error().unwrap_or(0);
        NAMED
            .iter()
            .find(|(value, _)| *value == raw)
            .map_or(Errno::Other(raw), |(_, errno)| *errno)
    }

    /// The failure of the call that just failed.
    fn last() -> Errno {
        named(&std::io::Error::last_os_error())
    }

    /// The answer of a call that returns `-1` on failure.
    fn checked(answer: libc::c_int) -> Result<libc::c_int, Errno> {
        if answer == -1 {
            Err(last())
        } else {
            Ok(answer)
        }
    }

    /// `name` as a C string; a name with a NUL byte cannot be passed.
    fn c_name(name: &str) -> Result<CString, Errno> {
        CString::new(name).map_err(|_| Errno::Invalid)
    }

    fn wide<T: Into<u64>>(value: T) -> u64 {
        value.into()
    }

    fn mode<T: Into<u32>>(value: T) -> u32 {
        value.into()
    }

    fn device<T: Into<i128>>(value: T) -> i128 {
        value.into()
    }

    fn stat_of(stat: &libc::stat) -> Stat {
        let format = mode(stat.st_mode) & mode(libc::S_IFMT);
        let kind = if format == mode(libc::S_IFREG) {
            Kind::File
        } else if format == mode(libc::S_IFDIR) {
            Kind::Directory
        } else if format == mode(libc::S_IFLNK) {
            Kind::Link
        } else {
            Kind::Other
        };
        Stat {
            kind,
            dev: device(stat.st_dev),
            ino: wide(stat.st_ino),
            nlink: wide(stat.st_nlink),
            size: u64::try_from(stat.st_size).unwrap_or(0),
            permissions: mode(stat.st_mode) & 0o777,
        }
    }

    /// The flags of an `openat` that opens as `how`.
    fn flags(how: How) -> libc::c_int {
        let always = libc::O_NOFOLLOW | libc::O_CLOEXEC;
        always
            | match how {
                How::Directory => libc::O_RDONLY | libc::O_DIRECTORY,
                #[cfg(target_os = "linux")]
                How::Inspect => libc::O_PATH,
                #[cfg(target_os = "macos")]
                How::Inspect => libc::O_RDONLY | libc::O_NONBLOCK | libc::O_NOCTTY,
                How::Read => libc::O_RDONLY | libc::O_NONBLOCK | libc::O_NOCTTY,
                How::Write => libc::O_WRONLY | libc::O_NONBLOCK | libc::O_NOCTTY,
                How::Create => libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
            }
    }

    /// The state of a real directory stream. A stream dropped without
    /// `closedir` is closed by the drop.
    struct Dir(NonNull<libc::DIR>);

    impl Drop for Dir {
        fn drop(&mut self) {
            // SAFETY: the stream is open and owned by this value, which
            // closes it once; `closedir` forgets the value after taking the
            // stream, so the two never both close it.
            unsafe {
                libc::closedir(self.0.as_ptr());
            }
        }
    }

    /// Sets `errno` to zero, so that a null `readdir` tells the end of the
    /// stream from a failure.
    fn clear_errno() {
        // SAFETY: the function returns the address of this thread's `errno`,
        // which is valid for writes for the life of the thread.
        unsafe {
            #[cfg(target_os = "linux")]
            {
                *libc::__errno_location() = 0;
            }
            #[cfg(target_os = "macos")]
            {
                *libc::__error() = 0;
            }
        }
    }

    impl Real {
        /// `fd`, just opened, or a copy above the standard streams that takes
        /// its place. An open gives the lowest free number, so in a process
        /// started without a standard stream it gives the stream's. A root held
        /// there would be taken for the stream, and what the process writes to
        /// the stream would go into a file opened there.
        fn above_the_streams(&self, fd: RawFd) -> Result<RawFd, Errno> {
            if fd > libc::STDERR_FILENO {
                return Ok(fd);
            }
            // SAFETY: `fd` is the descriptor the caller has just opened, and
            // `F_DUPFD_CLOEXEC` takes the least number of the copy.
            let above = checked(unsafe {
                libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, libc::STDERR_FILENO + 1)
            });
            // The copy, or its failure, is the answer; nothing was written
            // through the original, so its close has nothing to report.
            let _ = self.close(fd);
            above
        }
    }

    impl Calls for Real {
        fn open(&self, path: &Path) -> Result<RawFd, Errno> {
            let path = CString::new(path.as_os_str().as_bytes())
                .map_err(|_| Errno::Invalid)?;
            let flags =
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
            // SAFETY: `path` is a NUL-terminated string that outlives the
            // call; no mode is passed, since the flags create nothing.
            let fd = checked(unsafe { libc::open(path.as_ptr(), flags) })?;
            self.above_the_streams(fd)
        }

        fn lstat(&self, path: &Path) -> Result<Stat, Errno> {
            let path = CString::new(path.as_os_str().as_bytes())
                .map_err(|_| Errno::Invalid)?;
            let mut stat = MaybeUninit::<libc::stat>::uninit();
            // SAFETY: `path` is a NUL-terminated string that outlives the
            // call, and `stat` is writable storage for one `struct stat`.
            checked(unsafe { libc::lstat(path.as_ptr(), stat.as_mut_ptr()) })?;
            // SAFETY: the call succeeded, so it wrote the whole structure.
            Ok(stat_of(unsafe { stat.assume_init_ref() }))
        }

        fn openat(&self, dir: RawFd, name: &str, how: How) -> Result<RawFd, Errno> {
            let name = c_name(name)?;
            let permissions: libc::c_uint = 0o644;
            // SAFETY: `name` is a NUL-terminated string that outlives the
            // call, and `dir` is a descriptor the caller holds open. The mode
            // is passed as the `unsigned int` the variadic argument expects;
            // the call reads it only with `O_CREAT`.
            let fd = checked(unsafe {
                libc::openat(dir, name.as_ptr(), flags(how), permissions)
            })?;
            self.above_the_streams(fd)
        }

        fn fstat(&self, fd: RawFd) -> Result<Stat, Errno> {
            let mut stat = MaybeUninit::<libc::stat>::uninit();
            // SAFETY: `stat` is writable storage for one `struct stat`, and
            // `fd` is a descriptor the caller holds open.
            checked(unsafe { libc::fstat(fd, stat.as_mut_ptr()) })?;
            // SAFETY: the call succeeded, so it wrote the whole structure.
            Ok(stat_of(unsafe { stat.assume_init_ref() }))
        }

        fn fstatat(&self, dir: RawFd, name: &str) -> Result<Stat, Errno> {
            let name = c_name(name)?;
            let mut stat = MaybeUninit::<libc::stat>::uninit();
            // SAFETY: `name` is a NUL-terminated string that outlives the
            // call, `stat` is writable storage for one `struct stat`, and
            // `dir` is a descriptor the caller holds open.
            checked(unsafe {
                libc::fstatat(
                    dir,
                    name.as_ptr(),
                    stat.as_mut_ptr(),
                    libc::AT_SYMLINK_NOFOLLOW,
                )
            })?;
            // SAFETY: the call succeeded, so it wrote the whole structure.
            Ok(stat_of(unsafe { stat.assume_init_ref() }))
        }

        #[cfg(target_os = "linux")]
        fn statx(&self, dir: RawFd, name: &str) -> Result<Option<u64>, Errno> {
            let empty = name.is_empty();
            let name = c_name(name)?;
            let flags = libc::AT_SYMLINK_NOFOLLOW
                | libc::AT_STATX_SYNC_AS_STAT
                | if empty { libc::AT_EMPTY_PATH } else { 0 };
            let mut buffer = MaybeUninit::<libc::statx>::zeroed();
            // SAFETY: `name` is a NUL-terminated string that outlives the
            // call (empty with `AT_EMPTY_PATH` names `dir` itself), `buffer`
            // is writable storage for one `struct statx`, and `dir` is a
            // descriptor the caller holds open.
            checked(unsafe {
                libc::statx(
                    dir,
                    name.as_ptr(),
                    flags,
                    libc::STATX_MNT_ID,
                    buffer.as_mut_ptr(),
                )
            })?;
            // SAFETY: the structure was zeroed, a valid value of it, and the
            // call wrote what it returns over it.
            let result = unsafe { buffer.assume_init_ref() };
            Ok(
                (result.stx_mask & libc::STATX_MNT_ID != 0)
                    .then_some(result.stx_mnt_id),
            )
        }

        #[cfg(target_os = "macos")]
        fn statx(&self, _dir: RawFd, _name: &str) -> Result<Option<u64>, Errno> {
            Err(Errno::NotSupported)
        }

        #[cfg(target_os = "linux")]
        fn fstatfs(&self, fd: RawFd) -> Result<Volume, Errno> {
            /// The `f_type` of NFS, SMB, CIFS, SMB2, and FUSE, by name.
            const REMOTE: &[(u64, &str)] = &[
                (0x6969, "nfs"),
                (0x517b, "smb"),
                (0xff53_4d42, "cifs"),
                (0xfe53_4d42, "smb2"),
                (0x6573_5546, "fuse"),
            ];
            let mut buffer = MaybeUninit::<libc::statfs>::zeroed();
            // SAFETY: `buffer` is writable storage for one `struct statfs`,
            // and `fd` is a descriptor the caller holds open.
            checked(unsafe { libc::fstatfs(fd, buffer.as_mut_ptr()) })?;
            // SAFETY: the structure was zeroed, a valid value of it, and the
            // call wrote what it returns over it.
            let kind = unsafe { buffer.assume_init_ref() }.f_type as u64;
            Ok(REMOTE
                .iter()
                .find(|(magic, _)| *magic == kind)
                .map_or(Volume::Local, |(_, name)| {
                    Volume::Remote((*name).to_owned())
                }))
        }

        #[cfg(target_os = "macos")]
        fn fstatfs(&self, fd: RawFd) -> Result<Volume, Errno> {
            /// The `f_fstypename` of a remote filesystem.
            const REMOTE: &[&str] = &["nfs", "smbfs", "afpfs", "webdav"];
            let mut buffer = MaybeUninit::<libc::statfs>::zeroed();
            // SAFETY: `buffer` is writable storage for one `struct statfs`,
            // and `fd` is a descriptor the caller holds open.
            checked(unsafe { libc::fstatfs(fd, buffer.as_mut_ptr()) })?;
            // SAFETY: the structure was zeroed, a valid value of it, and the
            // call wrote what it returns over it.
            let result = unsafe { buffer.assume_init_ref() };
            let name = result
                .f_fstypename
                .iter()
                .take_while(|&&byte| byte != 0)
                .map(|&byte| byte as u8)
                .collect::<Vec<u8>>();
            let name = String::from_utf8_lossy(&name).into_owned();
            Ok(if REMOTE.contains(&name.as_str()) {
                Volume::Remote(name)
            } else {
                Volume::Local
            })
        }

        fn fdopendir(&self, fd: RawFd) -> Result<Stream, Errno> {
            // SAFETY: `fd` is an open directory descriptor the caller owns
            // and gives to the stream; on success the stream owns it.
            let dir = unsafe { libc::fdopendir(fd) };
            let dir = NonNull::new(dir).ok_or_else(last)?;
            Ok(Stream {
                inner: Box::new(Dir(dir)),
                fd,
            })
        }

        fn readdir(&self, stream: &mut Stream) -> Result<Option<Entry>, Errno> {
            let dir = stream.inner.downcast_mut::<Dir>().ok_or(Errno::Invalid)?.0;
            clear_errno();
            // SAFETY: `dir` is the open stream this value owns; the entry the
            // call returns stays valid until the next call on the stream,
            // and it is copied before that.
            let entry = unsafe { libc::readdir(dir.as_ptr()) };
            let Some(entry) = NonNull::new(entry) else {
                let raw = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
                return if raw == 0 { Ok(None) } else { Err(last()) };
            };
            let entry = entry.as_ptr();
            // SAFETY: `entry` points at the record the call returned, whose
            // `d_name` is NUL-terminated. The record is as long as its name, and
            // may end before a whole `struct dirent` does, so the two fields are
            // read through the pointer and no reference to the structure is made.
            let (name, ino) = unsafe {
                let name = (&raw const (*entry).d_name).cast::<libc::c_char>();
                (
                    CStr::from_ptr(name).to_bytes().to_vec(),
                    wide((*entry).d_ino),
                )
            };
            Ok(Some(Entry { name, ino }))
        }

        fn closedir(&self, stream: Stream) -> Result<(), Errno> {
            let dir = stream.inner.downcast::<Dir>().map_err(|_| Errno::Invalid)?;
            // Moved out of its box, which is freed; its drop does not run.
            let dir = ManuallyDrop::new(*dir);
            // SAFETY: `dir` holds the open stream and is never dropped, so the
            // stream is closed once here, with the descriptor it owns.
            checked(unsafe { libc::closedir(dir.0.as_ptr()) }).map(drop)
        }

        fn renameat(&self, dir: RawFd, from: &str, to: &str) -> Result<(), Errno> {
            let (from, to) = (c_name(from)?, c_name(to)?);
            // SAFETY: both names are NUL-terminated strings that outlive the
            // call, and `dir` is a descriptor the caller holds open.
            checked(unsafe { libc::renameat(dir, from.as_ptr(), dir, to.as_ptr()) })
                .map(drop)
        }

        #[cfg(target_os = "linux")]
        fn rename_exclusive(
            &self,
            dir: RawFd,
            from: &str,
            to: &str,
        ) -> Result<(), Errno> {
            let (from, to) = (c_name(from)?, c_name(to)?);
            // SAFETY: both names are NUL-terminated strings that outlive the
            // call, and `dir` is a descriptor the caller holds open.
            checked(unsafe {
                libc::renameat2(
                    dir,
                    from.as_ptr(),
                    dir,
                    to.as_ptr(),
                    libc::RENAME_NOREPLACE,
                )
            })
            .map(drop)
        }

        #[cfg(target_os = "macos")]
        fn rename_exclusive(
            &self,
            dir: RawFd,
            from: &str,
            to: &str,
        ) -> Result<(), Errno> {
            let (from, to) = (c_name(from)?, c_name(to)?);
            // SAFETY: both names are NUL-terminated strings that outlive the
            // call, and `dir` is a descriptor the caller holds open.
            checked(unsafe {
                libc::renameatx_np(
                    dir,
                    from.as_ptr(),
                    dir,
                    to.as_ptr(),
                    libc::RENAME_EXCL,
                )
            })
            .map(drop)
        }

        fn unlinkat(&self, dir: RawFd, name: &str, what: Remove) -> Result<(), Errno> {
            let name = c_name(name)?;
            let flags = match what {
                Remove::File => 0,
                Remove::Directory => libc::AT_REMOVEDIR,
            };
            // SAFETY: `name` is a NUL-terminated string that outlives the
            // call, and `dir` is a descriptor the caller holds open.
            checked(unsafe { libc::unlinkat(dir, name.as_ptr(), flags) }).map(drop)
        }

        fn mkdirat(&self, dir: RawFd, name: &str) -> Result<(), Errno> {
            let name = c_name(name)?;
            let permissions: libc::mode_t = 0o755;
            // SAFETY: `name` is a NUL-terminated string that outlives the
            // call, and `dir` is a descriptor the caller holds open.
            checked(unsafe { libc::mkdirat(dir, name.as_ptr(), permissions) }).map(drop)
        }

        fn fchmod(&self, file: &File, permissions: u32) -> Result<(), Errno> {
            file.set_permissions(Permissions::from_mode(permissions))
                .map_err(|error| named(&error))
        }

        fn fsync(&self, fd: RawFd) -> Result<(), Errno> {
            // SAFETY: `fd` is a descriptor the caller holds open.
            checked(unsafe { libc::fsync(fd) }).map(drop)
        }

        #[cfg(target_os = "macos")]
        fn full_fsync(&self, fd: RawFd) -> Result<(), Errno> {
            // SAFETY: `fd` is a descriptor the caller holds open, and
            // `F_FULLFSYNC` takes no further argument.
            checked(unsafe { libc::fcntl(fd, libc::F_FULLFSYNC) }).map(drop)
        }

        #[cfg(target_os = "linux")]
        fn full_fsync(&self, _fd: RawFd) -> Result<(), Errno> {
            Err(Errno::NotSupported)
        }

        fn flock(&self, fd: RawFd, mode: LockMode) -> Result<(), Errno> {
            let operation = match mode {
                LockMode::Shared => libc::LOCK_SH,
                LockMode::Exclusive => libc::LOCK_EX,
            };
            // SAFETY: `fd` is a descriptor the caller holds open.
            checked(unsafe { libc::flock(fd, operation | libc::LOCK_NB) }).map(drop)
        }

        fn close(&self, fd: RawFd) -> Result<(), Errno> {
            // SAFETY: `fd` is a descriptor the caller owned and gives up
            // here; nothing uses it afterwards.
            checked(unsafe { libc::close(fd) }).map(drop)
        }
    }

    #[cfg(test)]
    mod tests {
        #![expect(
            clippy::unwrap_used,
            reason = "tests assert by panicking on the fixtures they build"
        )]

        use std::process::Command;

        use super::{Calls, How, Real, checked};

        /// The marker that makes the test below run as its own child.
        const CHILD: &str = "VIBRA_FS_SCOPE_CLOSED_STREAM_CHILD";

        /// What the process opens while it lacks a standard stream takes the
        /// number of none. The stream is closed in a child that runs this test
        /// alone, since no other test may lose it.
        #[test]
        fn an_open_never_takes_the_number_of_a_closed_stream() {
            const NAME: &str =
                "sys::real::tests::an_open_never_takes_the_number_of_a_closed_stream";
            if std::env::var_os(CHILD).is_none() {
                let output = Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", NAME])
                    .env(CHILD, "1")
                    .output()
                    .unwrap();
                let written = String::from_utf8_lossy(&output.stdout);
                assert!(output.status.success(), "{written}");
                assert!(written.contains("1 passed"), "{written}");
                return;
            }
            let directory = std::env::temp_dir()
                .join(format!("vibra-fs-scope-streams-{}", std::process::id()));
            std::fs::create_dir(&directory).unwrap();
            // SAFETY: nothing else in this process uses the standard input.
            checked(unsafe { libc::close(libc::STDIN_FILENO) }).unwrap();
            // The control: an open that does nothing about it takes the number.
            // SAFETY: the path is a NUL-terminated string.
            let lowest = unsafe { libc::open(c"/dev/null".as_ptr(), libc::O_RDONLY) };
            assert_eq!(lowest, libc::STDIN_FILENO);
            Real.close(lowest).unwrap();

            let root = Real.open(&directory).unwrap();
            assert!(root > libc::STDERR_FILENO, "{root}");
            for how in [How::Create, How::Write, How::Read, How::Inspect] {
                let file = Real.openat(root, "file", how).unwrap();
                assert!(file > libc::STDERR_FILENO, "{how:?}: {file}");
                Real.close(file).unwrap();
            }
            let walked = Real.openat(root, ".", How::Directory).unwrap();
            assert!(walked > libc::STDERR_FILENO, "{walked}");
            // Nothing is left at the number, so the stream is still absent.
            assert!(Real.fstat(libc::STDIN_FILENO).is_err());
            std::fs::remove_dir_all(&directory).unwrap();
        }
    }
}
