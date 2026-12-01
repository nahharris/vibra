//! The Windows file-scope adapter.
//!
//! A [`ScopedDir`] holds one directory handle, acquired once. Every operation
//! walks from that handle one name at a time with `NtCreateFile` and a
//! `RootDirectory`, never by joining strings into an absolute path, and closes
//! every intermediate handle before it returns. No name is followed if it is a
//! symbolic link, junction, mount point, or other reparse point.
//!
//! The crate decides no name and no policy. Every open reports the names the
//! filesystem gives each opened component (`real_names`: the long name, in the
//! case stored on disk), the entry's kind, and a file's link count, so that
//! the caller can check them before anything is read, created, or changed:
//!
//! - [`ScopedDir::open_read`] and [`ScopedDir::open_for_replace`] return a
//!   [`ScopedFile`] with its real names, its size, and its link count; the
//!   read, or [`ScopedFile::replace_contents`], is the caller's later step. A
//!   replace open does not truncate.
//! - [`ScopedDir::list`] returns a [`ScopedListing`]; its entries are read by
//!   the later [`ScopedListing::entries`].
//! - [`ScopedDir::stat`] returns the entry's [`Metadata`].
//! - Creation is [`ScopedDir::open_parent`], which holds the parent directory
//!   and reports its real names, then [`ScopedParent::create_new`], which
//!   creates the leaf exclusively relative to that held directory. Nothing is
//!   created and then removed.
//!
//! An operation that walks and fails answers a [`WalkError`]: the failure,
//! and the real names of the directories it had opened by then.
//!
//! Every name of a request passes [`check_name`] first. The crate has no
//! append. [`supported`] says whether this build has an adapter: on every
//! platform without one, [`ScopedDir::open_root`] returns
//! [`ScopeError::Unsupported`] and so does every other operation.
//!
//! [`is_regular_file`] tells a standard stream that is a regular file from a
//! pipe or a device, which on Windows needs the handle's file type, and
//! [`close`] closes a file reporting what the system answers.
//!
//! # The publish primitive
//!
//! The one way a caller puts bytes under a name:
//! [`ScopedParent::create_for_publish`], [`ScopedFile::flush`],
//! [`ScopedFile::rename_into`], [`ScopedFile::lock`], [`ScopedFile::is_still`],
//! [`ScopedParent::remove_file`], [`ScopedParent::create_directory`],
//! [`ScopedParent::flush`], and [`ScopedParent::preflight`]. The caller
//! decides every name (the reserved name of a staged file included) and
//! every policy (which real names are acceptable, which link count, which
//! refusal ends a write); the crate performs one operation on one component
//! relative to a held directory and reports what the filesystem answered.
//!
//! ## The sequence, as its callers use it
//!
//! A document is published in this order:
//!
//! 1. The destination, when it exists, is opened with
//!    [`ScopedDir::open_for_replace`] for its real names and its link count.
//!    The caller compares the real names with its request and refuses a link
//!    count above one before anything is created, then closes the handle: a
//!    replace handle shares read access only, and a rename over a name that
//!    another handle holds without delete sharing fails.
//! 2. [`ScopedParent::preflight`] of the destination's leaf refuses what is
//!    known to make the move fail: a directory or a link in its place, a
//!    second hard link, another volume than the root's, the read-only
//!    attribute. An absent leaf passes.
//! 3. [`ScopedDir::open_parent`] holds the destination's directory.
//! 4. [`ScopedParent::create_for_publish`] creates the reserved file in that
//!    held directory, with the delete access its rename needs. A leftover of
//!    the same name is [`ScopeError::AlreadyExists`]; the caller removes it
//!    with [`ScopedParent::remove_file`] and creates it once more.
//! 5. [`ScopedFile::write_all`] writes the new bytes, and
//!    [`ScopedFile::flush`] makes them durable under the reserved name.
//! 6. [`ScopedFile::rename_into`] moves the reserved file over the
//!    destination ([`RenameMode::Replace`]) or into a name that must not
//!    exist ([`RenameMode::NoReplace`]). The handle stays open, and the
//!    caller asks [`ScopedFile::is_still`] whether the destination names the
//!    object it staged.
//! 7. [`ScopedParent::flush`] of the directory.
//!
//! A directory a created document needs is created with
//! [`ScopedParent::create_directory`], outermost first, each in the parent
//! held for it, and that parent is flushed. A reserved file that is not
//! moved, and a destination the caller removes, is removed with
//! [`ScopedParent::remove_file`]; the reserved file's handle is closed first,
//! since the handle that created it shares read access only. A coordination
//! file is opened ([`ScopedDir::open_read`], or [`ScopedParent::create_new`]
//! when it is absent), locked with [`ScopedFile::lock`], and checked with
//! [`ScopedFile::is_still`].
//!
//! ## What holds by construction
//!
//! - Every operation names one component relative to a held directory
//!   handle, after [`check_name`]; no path is joined, so no operation reaches
//!   an entry outside the held directory, and a rename never moves a file
//!   into another directory than the one the caller holds.
//! - No link is followed: every open carries `FILE_OPEN_REPARSE_POINT` and
//!   `OBJ_DONT_REPARSE`, and every opened entry with the reparse attribute is
//!   refused.
//! - The rename and the removal act on a handle: the object that was flushed
//!   is the object renamed, and the object checked is the object removed.
//! - Least authority: a handle carries only the access its operation needs.
//!   No handle a caller receives carries delete access except a file
//!   [`ScopedParent::create_for_publish`] created, so a file from
//!   [`ScopedParent::create_new`], [`ScopedDir::open_read`], or
//!   [`ScopedDir::open_for_replace`] can be neither renamed nor removed
//!   through its handle; [`ScopedFile::rename_into`] of it is
//!   [`ScopeError::Denied`] before any call. [`ScopedParent::remove_file`]
//!   opens its own handle with delete access and closes it before it
//!   returns.
//! - A [`RenameMode::NoReplace`] rename is one call without the replace flag,
//!   never a check followed by a replacing rename.
//! - Creation is exclusive, for a file and for a directory: an existing entry
//!   under any alias is [`ScopeError::AlreadyExists`] and nothing changes.
//!   Nothing is created and then removed.
//! - No handle the crate opens is inheritable, so a child process never
//!   holds one, nor its lock. A lock is never released except by closing its
//!   handle.
//!
//! ## What Windows documents
//!
//! Each sentence is quoted from its page. `FILE_RENAME_INFO.RootDirectory` is
//! "a handle for the root directory under which the file will reside after
//! it is renamed". `FILE_RENAME_POSIX_SEMANTICS` with
//! `FILE_RENAME_REPLACE_IF_EXISTS` allows "replacing a file even if there are
//! existing handles to it. Existing handles to the replaced file continue to
//! be valid for operations such as read and write. Any subsequent opens of
//! the target name will open the renamed file, not the replaced file".
//! `LockFileEx` with `LOCKFILE_EXCLUSIVE_LOCK` "requests an exclusive lock.
//! Otherwise, it requests a shared lock", with `LOCKFILE_FAIL_IMMEDIATELY`
//! "returns immediately if it is unable to acquire the requested lock",
//! "Locking a portion of a file for exclusive access denies all other
//! processes both read and write access to the specified region of the
//! file", and "If a process terminates with a portion of a file locked or
//! closes a file that has outstanding locks, the locks are unlocked by the
//! operating system". No page calls any replacement by rename atomic, and
//! `FlushFileBuffers` says nothing about a directory handle or metadata.
//! That a rename without `ReplaceIfExists` fails when the name exists is the
//! flag's documented meaning; that the failure is atomic with the check is
//! unverified against the documentation. The crate makes the rename with
//! `NtSetInformationFile` and `FileRenameInformationEx`, whose
//! `FILE_RENAME_INFORMATION` has the same fields, because
//! `SetFileInformationByHandle` answers `ERROR_INVALID_PARAMETER` for a
//! relative name under a `RootDirectory`.
//!
//! ## What the release assumes
//!
//! NTFS logs a rename and a directory entry as metadata transactions, so
//! after a crash a destination's name refers to the old document or to the
//! new one and never to neither, and a created reserved file is either in its
//! directory or absent. Windows documents no call that flushes a directory's
//! entries, so [`ScopedParent::flush`] returns at once and the durability of
//! an entry rests on that assumption. It is an assumption, not a guarantee
//! the documentation gives. Green checks are evidence of the call order and
//! of the refusals, never of crash durability.
//!
//! ## The platform table
//!
//! | Guarantee | Windows | Linux, macOS |
//! | --- | --- | --- |
//! | no link followed on the way to an entry | `FILE_OPEN_REPARSE_POINT` and `OBJ_DONT_REPARSE` per component: symbolic links, junctions, mount points | no adapter: `Unsupported` |
//! | the real name of an opened entry | `FileNormalizedNameInformation` on the handle; NTFS is case-insensitive by default and keeps 8.3 aliases | `Unsupported` |
//! | a mount identity that cannot be established | `FILE_REMOTE_DEVICE` and the volume serial of the root | `Unsupported` |
//! | exclusive creation | `FILE_CREATE` relative to the held directory | `Unsupported` |
//! | the access of a created file | `create_new`: write access, no `DELETE`; `create_for_publish`: write access and `DELETE`, the one handle a caller receives that can be renamed | `Unsupported` |
//! | replacement by rename with open handles | `FILE_RENAME_POSIX_SEMANTICS`, needed and used | `Unsupported` |
//! | creation of a destination by rename, replacing nothing | `FILE_RENAME_INFORMATION` with `ReplaceIfExists` false and `FILE_RENAME_POSIX_SEMANTICS`: the rename fails when the name exists (the flag's meaning is documented; that the failure is atomic with the check is unverified against the documentation) | `Unsupported` |
//! | a destination that is a directory, a cross-device move | refused by the preflight; the rename is never attempted | `Unsupported` |
//! | an occupied name on exclusive create | `AlreadyExists`; nothing replaced | `Unsupported` |
//! | a read-only destination | the preflight refuses before any file is staged; a read-only attribute set after the preflight makes the move fail | `Unsupported` |
//! | the hard-link limit | the link count of `FileStandardInformation` | `Unsupported` |
//! | removal of a regular file | by handle, `FileDispositionInfoEx` with POSIX semantics: the object that was checked is the object removed | `Unsupported` |
//! | rename of the reserved file | by handle, `NtSetInformationFile` with `FileRenameInformationEx`, of a file `create_for_publish` created (any other handle is `Denied` before any call): the object that was flushed is the object renamed; the writer's `is_still` check after the rename always answers true | `Unsupported` |
//! | what the by-name window cannot detect | no window | `Unsupported` |
//! | the coordination lock | `LockFileEx` on one byte, shared or exclusive, `LOCKFILE_FAIL_IMMEDIATELY`; mandatory for other handles' reads and writes of that byte; released at handle close or process end (documented); the handle is not inheritable; the identity check compares the volume serial and file index of the handle with those of the name | `Unsupported` |
//! | durability of a file's bytes | `FlushFileBuffers` on the handle | `Unsupported` |
//! | durability of a directory's entries | nothing documented; the NTFS journal is the assumption | `Unsupported` |
//! | a remote volume | `FILE_REMOTE_DEVICE` of the volume: refused | `Unsupported` |
//! | `unsafe` code | `src/windows.rs` | none |
//!
//! The adapter's feasibility record is
//! `docs/roadmap/v0.0.2/m0/file-scope-feasibility.md`.

use std::fmt;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};

mod name;

pub use name::check_name;

pub mod sys;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{
    ScopedDir, ScopedListing, ScopedParent, close, is_regular_file, supported,
};

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod posix;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub use posix::{
    ScopedDir, ScopedListing, ScopedParent, close, is_regular_file, supported,
};

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod other;
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub use other::{
    ScopedDir, ScopedListing, ScopedParent, close, is_regular_file, supported,
};

/// Why a scoped operation did not happen.
///
/// The enum is closed. Every case except [`ScopeError::Io`] means that nothing
/// outside the checks was attempted: no data was read, created, or changed.
#[derive(Debug)]
pub enum ScopeError {
    /// A component of the request, or the root itself, is a symbolic link,
    /// junction, mount point, or other reparse point.
    DeniedReparse,
    /// A requested name breaks the name profile ([`check_name`]), or the
    /// filesystem refused it as invalid.
    DeniedName,
    /// The entry, or a directory it needs, does not exist.
    NotFound,
    /// Create-new found an existing entry, under any alias.
    AlreadyExists,
    /// A directory or another non-regular entry where a file is required.
    NotAFile,
    /// A non-directory where a directory is required.
    NotADirectory,
    /// A name the filesystem reports is not Unicode.
    NotUnicode,
    /// The platform or the volume cannot give the guarantees of this adapter.
    Unsupported,
    /// A lock that another handle's lock is in the way of, answered at once.
    Busy,
    /// A destination whose link count is above one: replacing it would be
    /// visible through a name the request did not give. Also the rename of a
    /// file whose handle was not created for a publication
    /// ([`ScopedParent::create_for_publish`]) and so lacks the access.
    Denied,
    /// A destination that carries the read-only attribute.
    ReadOnly,
    /// Any other operating-system failure, `PermissionDenied` included.
    Io(io::Error),
}

impl fmt::Display for ScopeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeniedReparse => formatter.write_str("deniedReparse"),
            Self::DeniedName => formatter.write_str("deniedName"),
            Self::NotFound => formatter.write_str("notFound"),
            Self::AlreadyExists => formatter.write_str("alreadyExists"),
            Self::NotAFile => formatter.write_str("notAFile"),
            Self::NotADirectory => formatter.write_str("notADirectory"),
            Self::NotUnicode => formatter.write_str("notUnicode"),
            Self::Unsupported => formatter.write_str("unsupported"),
            Self::Busy => formatter.write_str("busy"),
            Self::Denied => formatter.write_str("denied"),
            Self::ReadOnly => formatter.write_str("readOnly"),
            Self::Io(error) => write!(formatter, "io: {error}"),
        }
    }
}

/// What [`ScopedFile::rename_into`] does when the name it moves the file to
/// exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenameMode {
    /// An existing regular file of that name is replaced. Handles others hold
    /// on it stay valid and read its old bytes; a later open of the name
    /// opens the renamed file.
    Replace,
    /// An existing entry of that name fails the rename as
    /// [`ScopeError::AlreadyExists`], and nothing changes: a created
    /// document never overwrites an arrival.
    NoReplace,
}

/// The kind of lock [`ScopedFile::lock`] asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockMode {
    /// Any number of shared locks hold at once; none beside an exclusive one.
    Shared,
    /// One exclusive lock, beside no other lock.
    Exclusive,
}

impl std::error::Error for ScopeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

/// Why an operation that walks from the root did not happen, with the names
/// the filesystem reported for the directories it had opened by then, from
/// the root down: the caller can decide whether the answer may tell anything
/// about what lies below them.
#[derive(Debug)]
pub struct WalkError {
    /// Why the operation did not happen.
    pub error: ScopeError,
    /// The real names of the directories opened before the failure, a prefix
    /// of the request's components; empty when it failed at the root's first
    /// component or before any open.
    pub opened: Vec<String>,
}

impl From<ScopeError> for WalkError {
    fn from(error: ScopeError) -> Self {
        Self {
            error,
            opened: Vec::new(),
        }
    }
}

impl From<WalkError> for ScopeError {
    fn from(error: WalkError) -> Self {
        error.error
    }
}

impl fmt::Display for WalkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.error.fmt(formatter)
    }
}

impl std::error::Error for WalkError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// The kind of an opened entry, as the filesystem reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    /// A regular file.
    File,
    /// A directory.
    Directory,
    /// Any other kind of entry.
    Other,
}

/// What [`ScopedDir::stat`] reports of one entry, which it does not follow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Metadata {
    /// The name the filesystem reports for each component of the request.
    pub real_names: Vec<String>,
    /// The entry's kind.
    pub kind: EntryKind,
    /// The byte length of a regular file; zero for any other kind.
    pub size: u64,
}

/// A file opened through a [`ScopedDir`], whose checks passed.
///
/// The handle carries only the access its operation asked for: a read handle
/// cannot write, a replace handle cannot read, and only a file
/// [`ScopedParent::create_for_publish`] created can be renamed. Opening it read
/// and changed nothing; the caller inspects [`ScopedFile::real_names`],
/// [`ScopedFile::size`], and [`ScopedFile::links`] before the data step.
#[derive(Debug)]
pub struct ScopedFile {
    file: File,
    real_names: Vec<String>,
    size: u64,
    links: u32,
    renamable: bool,
}

impl ScopedFile {
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    fn new(file: File, real_names: Vec<String>, size: u64, links: u32) -> Self {
        Self {
            file,
            real_names,
            size,
            links,
            renamable: false,
        }
    }

    /// Whether [`ScopedFile::rename_into`] accepts this file: true only for a
    /// file [`ScopedParent::create_for_publish`] created, whose handle carries
    /// the delete access a rename needs.
    pub fn renamable(&self) -> bool {
        self.renamable
    }

    /// The name the filesystem reports for each component of the request,
    /// the leaf last: the long name, in the case stored on disk.
    pub fn real_names(&self) -> &[String] {
        &self.real_names
    }

    /// The entry's kind, which is always [`EntryKind::File`]: an open that
    /// finds another kind is [`ScopeError::NotAFile`].
    pub fn kind(&self) -> EntryKind {
        EntryKind::File
    }

    /// The byte length of the file when it was opened.
    pub fn size(&self) -> u64 {
        self.size
    }

    /// The link count of the opened file when it was opened: the number of
    /// names the file has, inside the root or not.
    pub fn links(&self) -> u32 {
        self.links
    }

    /// Reads at most `max` bytes from the start of the file. The buffer is
    /// reserved fallibly: an allocation the operating system refuses is
    /// [`ScopeError::Io`] of kind [`std::io::ErrorKind::OutOfMemory`].
    pub fn read_at_most(&mut self, max: u64) -> Result<Vec<u8>, ScopeError> {
        let mut bytes = Vec::new();
        let expected = usize::try_from(max.min(self.size)).unwrap_or(usize::MAX);
        bytes
            .try_reserve_exact(expected)
            .map_err(|_| ScopeError::Io(std::io::ErrorKind::OutOfMemory.into()))?;
        self.file
            .seek(SeekFrom::Start(0))
            .and_then(|_| (&mut self.file).take(max).read_to_end(&mut bytes))
            .map_err(ScopeError::Io)?;
        Ok(bytes)
    }

    /// Writes `bytes` at the current position. A new file starts empty.
    pub fn write_all(&mut self, bytes: &[u8]) -> Result<(), ScopeError> {
        self.file.write_all(bytes).map_err(ScopeError::Io)
    }

    /// The deliberate replacement step: truncates the opened file to zero
    /// bytes, then writes `bytes` from its start, on the handle that was
    /// opened and checked. The file keeps its identity and every name it has.
    /// It is not transactional: a failure can leave the file empty or holding
    /// a prefix of `bytes`.
    pub fn replace_contents(&mut self, bytes: &[u8]) -> Result<(), ScopeError> {
        self.file
            .set_len(0)
            .and_then(|()| self.file.seek(SeekFrom::Start(0)))
            .and_then(|_| self.file.write_all(bytes))
            .map_err(ScopeError::Io)
    }
}
