//! The Windows adapter: `NtCreateFile` relative to a held directory handle.
//!
//! Each component of a request is opened by itself, with the previous
//! directory as `RootDirectory` and with `FILE_OPEN_REPARSE_POINT`, so a link
//! is opened as the link and never as its target. `OBJ_DONT_REPARSE` also
//! makes the I/O manager refuse any reparse it would otherwise follow. Each
//! opened entry is then checked on its own handle: its attributes must carry
//! no reparse point and it must have the kind the operation needs. The last
//! component of its normalized name is reported as its real name; the data
//! access is performed on that same handle, by the caller's later step.
//! Intermediate handles live only for one operation; the next one walks from
//! the root again. No open sets `OBJ_INHERIT`, so no handle is inherited by a
//! child process.
//!
//! The publish primitive acts on handles too: a rename is
//! `NtSetInformationFile(FileRenameInformationEx)` on the staged file's
//! handle with the held directory as `RootDirectory`, a removal is
//! `SetFileInformationByHandle(FileDispositionInfoEx)` on the handle that was
//! opened and checked, against the handle the caller verified where it gives
//! one, and a lock is `LockFileEx` on the opened file's handle.

use std::fs::{File, OpenOptions};
use std::io;
use std::mem::offset_of;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{
    AsHandle, AsRawHandle, BorrowedHandle, FromRawHandle, IntoRawHandle, OwnedHandle,
};
use std::path::Path;
use std::ptr;

use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows_sys::Wdk::Storage::FileSystem::{
    FILE_CREATE, FILE_DIRECTORY_FILE, FILE_OPEN, FILE_OPEN_REPARSE_POINT,
    FILE_RENAME_INFORMATION, FILE_RENAME_POSIX_SEMANTICS,
    FILE_RENAME_REPLACE_IF_EXISTS, FILE_STANDARD_INFORMATION,
    FILE_SYNCHRONOUS_IO_NONALERT, FileAttributeTagInformation, FileFsDeviceInformation,
    FileNamesInformation, FileNormalizedNameInformation, FileRenameInformationEx,
    FileStandardInformation, NtCreateFile, NtQueryDirectoryFile,
    NtQueryInformationFile, NtQueryVolumeInformationFile, NtSetInformationFile,
};
use windows_sys::Wdk::System::SystemServices::{
    FILE_FS_DEVICE_INFORMATION, FILE_REMOTE_DEVICE,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_LOCK_VIOLATION, ERROR_NOT_SUPPORTED, HANDLE, NTSTATUS,
    OBJ_DONT_REPARSE, STATUS_ACCESS_DENIED, STATUS_FILE_IS_A_DIRECTORY,
    STATUS_INVALID_INFO_CLASS, STATUS_NO_MORE_FILES, STATUS_NO_SUCH_FILE,
    STATUS_NOT_A_DIRECTORY, STATUS_NOT_IMPLEMENTED, STATUS_NOT_SUPPORTED,
    STATUS_OBJECT_NAME_COLLISION, STATUS_OBJECT_NAME_INVALID,
    STATUS_OBJECT_NAME_NOT_FOUND, STATUS_OBJECT_PATH_NOT_FOUND,
    STATUS_REPARSE_POINT_ENCOUNTERED, STATUS_STOPPED_ON_SYMLINK, UNICODE_STRING,
};
use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_ATTRIBUTE_DEVICE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL,
    FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_TAG_INFO,
    FILE_DISPOSITION_FLAG_DELETE, FILE_DISPOSITION_FLAG_POSIX_SEMANTICS,
    FILE_DISPOSITION_INFO_EX, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_ID_INFO, FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_READ_DATA,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TRAVERSE,
    FILE_TYPE_DISK, FILE_WRITE_DATA, FileDispositionInfoEx, FileIdInfo,
    FlushFileBuffers, GetFileInformationByHandleEx, GetFileType,
    LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY, LockFileEx, SYNCHRONIZE,
    SetFileInformationByHandle,
};
use windows_sys::Win32::System::IO::{IO_STATUS_BLOCK, OVERLAPPED};

use crate::{
    EntryKind, LockMode, Metadata, Origin, RenameMode, ScopeError, ScopedFile,
    WalkError, name,
};

/// Whether this build has a scoped directory adapter: on Windows it has.
/// The one capability decision of the crate.
pub const fn supported() -> bool {
    true
}

/// A held root directory. Every operation walks from this handle.
///
/// The handle shares delete access, so the directory can be renamed while it
/// is held; the root keeps referring to the renamed directory, and a new
/// directory at the old path is not the root.
#[derive(Debug)]
pub struct ScopedDir {
    root: File,
}

/// A directory held for the operations on its entries, whose checks passed.
///
/// It holds the directory's handle, so the entries
/// [`ScopedParent::create_new`] and [`ScopedParent::create_for_publish`]
/// make, the entry [`ScopedParent::remove_file`] removes, and the name
/// [`ScopedFile::rename_into`] moves a file to are in this directory object,
/// whatever its path names by then. Holding it changes nothing.
#[derive(Debug)]
pub struct ScopedParent<'r> {
    root: BorrowedHandle<'r>,
    held: Option<OwnedHandle>,
    real_names: Vec<String>,
}

/// A directory opened for listing, whose checks passed. No entry has been
/// read when it is returned; [`ScopedListing::entries`] reads them.
#[derive(Debug)]
pub struct ScopedListing {
    handle: OwnedHandle,
    real_names: Vec<String>,
}

/// What one open asks of `NtCreateFile`. `FILE_OPEN_REPARSE_POINT` and
/// `FILE_SYNCHRONOUS_IO_NONALERT` are added to every open's `options`.
struct Open {
    access: u32,
    share: u32,
    disposition: u32,
    options: u32,
}

const SHARE_ALL: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;

/// A directory to walk through, or to hold for a creation: enough to check it
/// and to open below it.
const TRAVERSE: Open = Open {
    access: FILE_TRAVERSE | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
    share: SHARE_ALL,
    disposition: FILE_OPEN,
    options: 0,
};

/// A directory whose entries will be read.
const LIST: Open = Open {
    access: FILE_LIST_DIRECTORY | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
    share: SHARE_ALL,
    disposition: FILE_OPEN,
    options: 0,
};

/// An entry whose metadata is reported.
const STAT: Open = Open {
    access: FILE_READ_ATTRIBUTES | SYNCHRONIZE,
    share: SHARE_ALL,
    disposition: FILE_OPEN,
    options: 0,
};

/// An existing file, for reading.
const READ: Open = Open {
    access: FILE_READ_DATA | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
    share: SHARE_ALL,
    disposition: FILE_OPEN,
    options: 0,
};

/// An existing file, for a later replacement. `FILE_OPEN` never truncates;
/// `FILE_OVERWRITE` and `FILE_SUPERSEDE` are never used.
const REPLACE: Open = Open {
    access: FILE_WRITE_DATA | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
    share: FILE_SHARE_READ,
    disposition: FILE_OPEN,
    options: 0,
};

/// The access of a new file a caller writes: no `DELETE`, so its handle can
/// neither rename nor remove it ([`ScopedParent::create_new`]).
const CREATE_ACCESS: u32 = FILE_WRITE_DATA | FILE_READ_ATTRIBUTES | SYNCHRONIZE;

/// The access of a staged file of the publish primitive: that of
/// [`CREATE_ACCESS`] and the `DELETE` a rename by handle needs
/// ([`ScopedParent::create_for_publish`]). No operation of the crate disposes
/// of a created file through its handle.
const PUBLISH_ACCESS: u32 = CREATE_ACCESS | DELETE;

/// A new file with `access`. `FILE_CREATE` fails on any existing entry the
/// filesystem matches, whatever alias matched it and whatever its kind.
/// Without `FILE_DIRECTORY_FILE` it creates a file; `FILE_NON_DIRECTORY_FILE`
/// is left out because it would report an existing directory as a wrong kind
/// instead of a collision.
const fn create(access: u32) -> Open {
    Open {
        access,
        share: FILE_SHARE_READ,
        disposition: FILE_CREATE,
        options: 0,
    }
}

/// An existing entry to remove: delete access and no data access. Sharing
/// every access lets the open succeed beside a reader; the removal itself
/// still needs every other handle to share delete.
const REMOVE: Open = Open {
    access: DELETE | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
    share: SHARE_ALL,
    disposition: FILE_OPEN,
    options: 0,
};

/// A new directory. `FILE_CREATE` with `FILE_DIRECTORY_FILE` fails on any
/// existing entry of the name, under any alias and of any kind.
const MAKE_DIRECTORY: Open = Open {
    access: FILE_READ_ATTRIBUTES | SYNCHRONIZE,
    share: SHARE_ALL,
    disposition: FILE_CREATE,
    options: FILE_DIRECTORY_FILE,
};

const TAG_INFO_SIZE: u32 = size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32;
const ID_INFO_SIZE: u32 = size_of::<FILE_ID_INFO>() as u32;
const DISPOSITION_INFO_SIZE: u32 = size_of::<FILE_DISPOSITION_INFO_EX>() as u32;
const DEVICE_INFO_SIZE: u32 = size_of::<FILE_FS_DEVICE_INFORMATION>() as u32;
const STANDARD_INFO_SIZE: u32 = size_of::<FILE_STANDARD_INFORMATION>() as u32;
const OBJECT_ATTRIBUTES_SIZE: u32 = size_of::<OBJECT_ATTRIBUTES>() as u32;

/// The name buffer, in 32-bit words: the byte length, then room for a name of
/// 32,768 UTF-16 units, the longest path Windows accepts.
const NAME_BUFFER_WORDS: usize = 1 + 16_384;
const NAME_BUFFER_BYTES: u32 = (NAME_BUFFER_WORDS * 4) as u32;

/// The listing buffer, in 64-bit words: 64 KiB of `FILE_NAMES_INFORMATION`
/// records per call.
const LIST_BUFFER_WORDS: usize = 8_192;
const LIST_BUFFER_BYTES: u32 = (LIST_BUFFER_WORDS * 8) as u32;

/// The kind an operation needs of the entry it opens.
#[derive(Clone, Copy)]
enum Need {
    Directory,
    File,
    Any,
}

/// One opened and checked entry.
struct Opened {
    handle: OwnedHandle,
    kind: EntryKind,
}

impl ScopedDir {
    /// Acquires `path` as a root. The path itself is opened through the
    /// ordinary Win32 path rules, once; the directory it names must not be a
    /// reparse point. A remote volume, and a volume that does not report the
    /// root's normalized name or its link count, is
    /// [`ScopeError::Unsupported`]: an SMB server resolves its own links,
    /// which the client does not see as reparse points, and without the
    /// names no entry below the root could be checked.
    pub fn open_root(path: &Path) -> Result<Self, ScopeError> {
        let root = OpenOptions::new()
            .access_mode(
                FILE_LIST_DIRECTORY
                    | FILE_TRAVERSE
                    | FILE_READ_ATTRIBUTES
                    | SYNCHRONIZE,
            )
            .share_mode(SHARE_ALL)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)
            .map_err(|error| match error.kind() {
                io::ErrorKind::NotFound => ScopeError::NotFound,
                _ => ScopeError::Io(error),
            })?;
        let info = attributes(root.as_handle())?;
        if info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(ScopeError::DeniedReparse);
        }
        if kind_of(info) != EntryKind::Directory {
            return Err(ScopeError::NotADirectory);
        }
        root_guarantees(
            device_characteristics(root.as_handle()),
            real_name(root.as_handle()),
        )?;
        standard(root.as_handle())?;
        Ok(Self { root })
    }

    /// Closes the root handle, reporting what the system answers.
    ///
    /// # Errors
    ///
    /// The system reported the close as failed; the handle is closed all the
    /// same.
    pub fn close(self) -> io::Result<()> {
        close(self.root)
    }

    /// Opens an existing file below the root for reading. Nothing is read.
    /// The empty path names the root, so it is [`ScopeError::NotAFile`].
    pub fn open_read(&self, names: &[&str]) -> Result<ScopedFile, WalkError> {
        self.open_file(names, &READ, Origin::Read)
    }

    /// Opens an existing file below the root for a later replacement. The
    /// open does not change the file; [`ScopedFile::replace_contents`] does.
    /// The empty path names the root, so it is [`ScopeError::NotAFile`].
    pub fn open_for_replace(&self, names: &[&str]) -> Result<ScopedFile, WalkError> {
        self.open_file(names, &REPLACE, Origin::Replace)
    }

    /// Opens the directory `names` for listing; no names is the root. No
    /// entry is read until [`ScopedListing::entries`].
    pub fn list(&self, names: &[&str]) -> Result<ScopedListing, WalkError> {
        name::check_each(names)?;
        let (opened, real_names) = self.walk_to(names, &LIST, Need::Directory)?;
        Ok(ScopedListing {
            handle: opened.handle,
            real_names,
        })
    }

    /// Reports the kind and size of the entry `names`, without following it
    /// if it is a link; no names is the root.
    pub fn stat(&self, names: &[&str]) -> Result<Metadata, WalkError> {
        name::check_each(names)?;
        let (opened, real_names) = self.walk_to(names, &STAT, Need::Any)?;
        let size = match opened.kind {
            EntryKind::File => {
                standard(opened.handle.as_handle())
                    .map_err(|error| below(error, &real_names))?
                    .size
            }
            EntryKind::Directory | EntryKind::Other => 0,
        };
        Ok(Metadata {
            real_names,
            kind: opened.kind,
            size,
        })
    }

    /// Opens the directory `names` and holds it for the operations on its
    /// entries; no names is the root. Every component is refused if it is a
    /// reparse point. Nothing is created.
    pub fn open_parent(&self, names: &[&str]) -> Result<ScopedParent<'_>, WalkError> {
        name::check_each(names)?;
        let (held, real_names) = self.walk(names)?;
        Ok(ScopedParent {
            root: self.root.as_handle(),
            held,
            real_names,
        })
    }

    /// Opens the file `names` with `open`. The empty path names the root, a
    /// directory, so it is [`ScopeError::NotAFile`] as any directory is; the
    /// root is reopened only to read its attributes, with no data access.
    fn open_file(
        &self,
        names: &[&str],
        open: &Open,
        origin: Origin,
    ) -> Result<ScopedFile, WalkError> {
        name::check_each(names)?;
        let open = if names.is_empty() { &STAT } else { open };
        let (opened, real_names) = self.walk_to(names, open, Need::File)?;
        let info = standard(opened.handle.as_handle())
            .map_err(|error| below(error, &real_names))?;
        Ok(ScopedFile::new(
            File::from(opened.handle),
            real_names,
            info.size,
            info.links,
            origin,
        ))
    }

    /// Walks every name as a directory. Returns the last directory's handle,
    /// `None` for the root, and the real names; every other handle is closed.
    /// A failure carries the real names of the directories opened before it.
    fn walk(
        &self,
        names: &[&str],
    ) -> Result<(Option<OwnedHandle>, Vec<String>), WalkError> {
        let mut held: Option<OwnedHandle> = None;
        let mut real_names = Vec::with_capacity(names.len());
        for component in names {
            let base = held
                .as_ref()
                .map_or(self.root.as_handle(), AsHandle::as_handle);
            let opened = open_checked(base, component, &TRAVERSE, Need::Directory)
                .map_err(|error| below(error, &real_names))?;
            let name = real_name(opened.handle.as_handle())
                .map_err(|error| below(error, &real_names))?;
            real_names.push(name);
            // The previous directory's handle is closed here.
            held = Some(opened.handle);
        }
        Ok((held, real_names))
    }

    /// Walks to the last name and opens it with `open`; no names reopens the
    /// root itself. A failure carries the real names of the directories
    /// opened before it, the leaf's excluded.
    fn walk_to(
        &self,
        names: &[&str],
        open: &Open,
        need: Need,
    ) -> Result<(Opened, Vec<String>), WalkError> {
        let Some((leaf, directories)) = names.split_last() else {
            let opened = open_checked(self.root.as_handle(), "", open, need)?;
            return Ok((opened, Vec::new()));
        };
        let (parent, mut real_names) = self.walk(directories)?;
        let base = parent
            .as_ref()
            .map_or(self.root.as_handle(), AsHandle::as_handle);
        let opened = open_checked(base, leaf, open, need)
            .map_err(|error| below(error, &real_names))?;
        let name = real_name(opened.handle.as_handle())
            .map_err(|error| below(error, &real_names))?;
        real_names.push(name);
        Ok((opened, real_names))
    }
}

/// The failure `error`, decided below the directories whose real names begin
/// `real_names`: a failure after the leaf opened carries the leaf's name
/// too, since it is decided on the opened object.
fn below(error: ScopeError, real_names: &[String]) -> WalkError {
    WalkError {
        error,
        opened: real_names.to_vec(),
    }
}

impl ScopedParent<'_> {
    /// The name the filesystem reports for each component of the directory,
    /// empty for the root.
    pub fn real_names(&self) -> &[String] {
        &self.real_names
    }

    /// The held directory's handle; the root's when the directory is the
    /// root.
    fn base(&self) -> BorrowedHandle<'_> {
        self.held.as_ref().map_or(self.root, AsHandle::as_handle)
    }

    /// Creates the file `leaf` in the held directory, exclusively, in one
    /// system call relative to the held handle. An existing entry of that
    /// name under any alias, a link included, is
    /// [`ScopeError::AlreadyExists`], and nothing changes. The new file is
    /// empty and its real names are the directory's followed by `leaf`. An
    /// empty `leaf` names nothing to create: [`ScopeError::DeniedName`].
    ///
    /// The handle carries write access and no delete access, so it can
    /// neither rename nor remove the file: [`ScopedFile::rename_into`] of it
    /// is [`ScopeError::Denied`]. It shares read access only: until it is
    /// closed no other handle can write, rename, or remove the file.
    pub fn create_new(&self, leaf: &str) -> Result<ScopedFile, ScopeError> {
        self.create(leaf, CREATE_ACCESS, Origin::Created)
    }

    /// Creates the staged file of a publication, `leaf` in the held
    /// directory, exactly as [`ScopedParent::create_new`] does, with one
    /// difference: the handle also carries the delete access a rename by
    /// handle needs, so [`ScopedFile::rename_into`] accepts it. The caller
    /// names the file (its reserved name); the crate decides no name.
    pub fn create_for_publish(&self, leaf: &str) -> Result<ScopedFile, ScopeError> {
        self.create(leaf, PUBLISH_ACCESS, Origin::Staged)
    }

    /// The one creation of a file: `leaf` exclusively in the held directory,
    /// with `access`, recorded as `origin`: [`Origin::Staged`] goes with
    /// `DELETE` in `access`, which `NtCreateFile` grants whole or not at all.
    fn create(
        &self,
        leaf: &str,
        access: u32,
        origin: Origin,
    ) -> Result<ScopedFile, ScopeError> {
        name::check_name(leaf)?;
        let handle = nt_open(self.base(), leaf, &create(access))?;
        let mut real_names = self.real_names.clone();
        real_names.push(leaf.to_owned());
        let file = File::from(handle);
        Ok(ScopedFile::new(file, real_names, 0, 1, origin))
    }

    /// Removes the regular file `leaf` of the held directory: `leaf` is
    /// opened relative to the held handle with delete access and without
    /// following a reparse point, checked, and then marked for deletion on
    /// that handle with `FileDispositionInfoEx`
    /// (`FILE_DISPOSITION_DELETE | FILE_DISPOSITION_POSIX_SEMANTICS`); the
    /// name is gone when the handle closes, before this returns. The object
    /// that was checked is the object removed. A link is
    /// [`ScopeError::DeniedReparse`], a directory or another kind
    /// [`ScopeError::NotAFile`], and neither is removed. A file another
    /// handle holds without delete sharing (a handle of
    /// [`ScopedParent::create_new`] or [`ScopedParent::create_for_publish`]
    /// still open) is not removed:
    /// [`ScopeError::Io`].
    pub fn remove_file(&self, leaf: &str) -> Result<(), ScopeError> {
        name::check_name(leaf)?;
        dispose(open_checked(self.base(), leaf, &REMOVE, Need::File)?)
    }

    /// Whether this and `other` hold one directory object: their
    /// `FILE_ID_INFO` (the volume serial and the file index) is equal. The
    /// caller walks the path afresh with [`ScopedDir::open_parent`] and asks
    /// whether it still leads to the directory it holds. The answer is of the
    /// objects only: the names on the way are in
    /// [`ScopedParent::real_names`] of the fresh walk, which the caller
    /// compares itself.
    pub fn same_directory(&self, other: &ScopedParent<'_>) -> Result<bool, ScopeError> {
        Ok(file_id(self.base())? == file_id(other.base())?)
    }

    /// Removes the empty directory `leaf` of the held directory, which must
    /// be the one `expected` holds. `leaf` is opened as
    /// [`ScopedParent::remove_file`] opens it, checked on that handle, and
    /// removed by it, so the directory that was checked is the one removed.
    /// An absent `leaf` is [`ScopeError::NotFound`], a link
    /// [`ScopeError::DeniedReparse`], another kind
    /// [`ScopeError::NotADirectory`], another directory
    /// [`ScopeError::Denied`], and a `leaf` that is not the name the
    /// filesystem stores [`ScopeError::DeniedName`]. A directory that holds
    /// entries is [`ScopeError::Io`] of kind
    /// [`std::io::ErrorKind::DirectoryNotEmpty`], which the system decides in
    /// the removal itself. None of these removes anything, and no entry is
    /// ever removed to make a directory empty.
    ///
    /// `expected` is closed once the two handles are known to be of one
    /// directory, before the removal, which the deletion handle keeps on that
    /// directory. Any other handle on it must share delete access, as every
    /// directory handle of the crate does.
    pub fn remove_empty(
        &self,
        leaf: &str,
        expected: ScopedParent<'_>,
    ) -> Result<(), ScopeError> {
        name::check_name(leaf)?;
        let opened = open_checked(self.base(), leaf, &REMOVE, Need::Directory)?;
        names_held(&opened, leaf, expected.base())?;
        drop(expected);
        dispose(opened)
    }

    /// Creates the directory `leaf` in the held directory, exclusively:
    /// `NtCreateFile` with `FILE_CREATE` and `FILE_DIRECTORY_FILE` relative
    /// to the held handle. An existing entry of that name under any alias and
    /// of any kind is [`ScopeError::AlreadyExists`], and nothing changes.
    /// Nothing is created and then removed.
    pub fn create_directory(&self, leaf: &str) -> Result<(), ScopeError> {
        name::check_name(leaf)?;
        let handle = nt_open(self.base(), leaf, &MAKE_DIRECTORY)?;
        close(File::from(handle)).map_err(ScopeError::Io)
    }

    /// Returns `Ok(())` at once. Windows documents no call that flushes a
    /// directory's entries (`FlushFileBuffers` says nothing about a directory
    /// handle), so after a rename the durability of the entry rests on the
    /// assumption the crate documentation states: NTFS logs a rename as a
    /// metadata transaction. The call exists so that a caller flushes a
    /// directory after every move on every platform.
    pub fn flush(&self) -> Result<(), ScopeError> {
        Ok(())
    }

    /// Refuses what is known to make a move to `leaf` fail, before any file
    /// is staged. `leaf` is opened relative to the held handle without
    /// following a reparse point, for its attributes only. An absent `leaf`
    /// passes. A link is [`ScopeError::DeniedReparse`]; a directory or
    /// another kind [`ScopeError::NotAFile`]; an entry on another volume than
    /// the root's [`ScopeError::DeniedReparse`]; a link count above one
    /// [`ScopeError::Denied`]; the read-only attribute
    /// [`ScopeError::ReadOnly`]. The preflight creates and changes nothing.
    pub fn preflight(&self, leaf: &str) -> Result<(), ScopeError> {
        name::check_name(leaf)?;
        let handle = match nt_open(self.base(), leaf, &STAT) {
            Err(ScopeError::NotFound) => return Ok(()),
            opened => opened?,
        };
        let info = attributes(handle.as_handle())?;
        if info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(ScopeError::DeniedReparse);
        }
        if kind_of(info) != EntryKind::File {
            return Err(ScopeError::NotAFile);
        }
        if file_id(handle.as_handle())?.volume != file_id(self.root)?.volume {
            return Err(ScopeError::DeniedReparse);
        }
        if standard(handle.as_handle())?.links > 1 {
            return Err(ScopeError::Denied);
        }
        if info.FileAttributes & FILE_ATTRIBUTE_READONLY != 0 {
            return Err(ScopeError::ReadOnly);
        }
        Ok(())
    }
}

/// Removes the object `opened` holds with delete access, by its handle: marks
/// it for deletion with `FileDispositionInfoEx`
/// (`FILE_DISPOSITION_DELETE | FILE_DISPOSITION_POSIX_SEMANTICS`) and closes
/// the handle, when its name goes, whatever other handles are open on it.
fn dispose(opened: Opened) -> Result<(), ScopeError> {
    let info = FILE_DISPOSITION_INFO_EX {
        Flags: FILE_DISPOSITION_FLAG_DELETE | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS,
    };
    // SAFETY: the handle is owned by `opened`, so it is open for the call,
    // and the callers opened it with DELETE access; a missing access would
    // only fail the call. `info` is a fully initialized
    // FILE_DISPOSITION_INFO_EX, the structure the FileDispositionInfoEx class
    // reads, and `DISPOSITION_INFO_SIZE` is its size. The callee only reads
    // it.
    let done = unsafe {
        SetFileInformationByHandle(
            opened.handle.as_raw_handle(),
            FileDispositionInfoEx,
            (&raw const info).cast(),
            DISPOSITION_INFO_SIZE,
        )
    };
    if done == 0 {
        return Err(win32_error(io::Error::last_os_error()));
    }
    close(File::from(opened.handle)).map_err(ScopeError::Io)
}

/// Refuses unless `opened`, the handle a removal will use, is the object
/// `held` is open on, `leaf` is the name the filesystem stores for it, and a
/// file has no other link. Both handles are open for the comparison, so the
/// system has given the identity of one to no other object.
fn names_held(
    opened: &Opened,
    leaf: &str,
    held: BorrowedHandle<'_>,
) -> Result<(), ScopeError> {
    let handle = opened.handle.as_handle();
    if file_id(handle)? != file_id(held)? {
        return Err(ScopeError::Denied);
    }
    if opened.kind == EntryKind::File && standard(handle)?.links != 1 {
        return Err(ScopeError::Denied);
    }
    if real_name(handle)? != leaf {
        return Err(ScopeError::DeniedName);
    }
    Ok(())
}

impl ScopedFile {
    /// Writes the file's data and its own metadata to the disk:
    /// `FlushFileBuffers` on the handle. Nothing is said of the directory
    /// that holds it; [`ScopedParent::flush`] is the caller's next step after
    /// a move.
    pub fn flush(&mut self) -> Result<(), ScopeError> {
        // SAFETY: the handle is owned by `self.file`, so it is open for the
        // call, and FlushFileBuffers takes no pointer.
        if unsafe { FlushFileBuffers(self.file.as_raw_handle()) } == 0 {
            Err(ScopeError::Io(io::Error::last_os_error()))
        } else {
            Ok(())
        }
    }

    /// Renames this file to the one name `leaf` in `parent`'s held
    /// directory, by its handle: `NtSetInformationFile` with
    /// `FileRenameInformationEx`, the call `SetFileInformationByHandle` with
    /// `FileRenameInfoEx` makes, given directly because that wrapper refuses a
    /// relative name under a `RootDirectory` (`ERROR_INVALID_PARAMETER`).
    /// `RootDirectory` is the held directory's handle, `FileName` the one
    /// component `leaf` after [`check_name`], and the flag
    /// `FILE_RENAME_POSIX_SEMANTICS` is set, with
    /// `FILE_RENAME_REPLACE_IF_EXISTS` for [`RenameMode::Replace`]. A volume
    /// that does not support the call is [`ScopeError::Unsupported`].
    ///
    /// Only a file [`ScopedParent::create_for_publish`] created can be
    /// renamed: any other handle lacks the delete access, and its rename is
    /// [`ScopeError::Denied`] before any call is made.
    ///
    /// For [`RenameMode::NoReplace`] the replace flag
    /// is absent, so an existing entry of that name fails the call as
    /// [`ScopeError::AlreadyExists`] and both files are unchanged; that is the
    /// flag's documented meaning, and whether the check and the rename are one
    /// operation is unverified against the documentation. The rename is one
    /// call either way, never a check followed by a replacing rename.
    ///
    /// The object that was flushed is the object renamed. The handle stays
    /// open, so the caller asks [`ScopedFile::is_still`] afterwards whether
    /// the destination names the object it staged; on Windows it does. A
    /// read-only destination fails the call ([`ScopeError::Io`]): the flag
    /// that would ignore the attribute is never passed. On success the real
    /// names become `parent`'s followed by `leaf`.
    ///
    /// [`check_name`]: crate::check_name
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
        let flags = match mode {
            RenameMode::Replace => {
                FILE_RENAME_POSIX_SEMANTICS | FILE_RENAME_REPLACE_IF_EXISTS
            }
            RenameMode::NoReplace => FILE_RENAME_POSIX_SEMANTICS,
        };
        let (buffer, size) = rename_info(flags, parent.base(), leaf)?;
        let mut status_block = IO_STATUS_BLOCK::default();
        // SAFETY: the handle is owned by `self.file`, so it is open for the
        // call; `renamable` says it was created with DELETE access, and a
        // missing access would only fail the call. `buffer` holds a
        // FILE_RENAME_INFORMATION of `size` bytes, aligned to eight bytes,
        // whose RootDirectory is the borrowed held directory, open for the
        // call, and whose FileName is the UTF-16 `leaf` of FileNameLength
        // bytes. The callee only reads it. `status_block` is a writable local.
        let status = unsafe {
            NtSetInformationFile(
                self.file.as_raw_handle(),
                &mut status_block,
                buffer.as_ptr().cast(),
                size,
                FileRenameInformationEx,
            )
        };
        match status {
            STATUS_NOT_SUPPORTED => return Err(ScopeError::Unsupported),
            failure if failure < 0 => return Err(status_error(failure)),
            _ => {}
        }
        let mut real_names = parent.real_names.clone();
        real_names.push(leaf.to_owned());
        self.real_names = real_names;
        Ok(())
    }

    /// Takes a lock the operating system holds for this handle: `LockFileEx`
    /// on one byte of the file (offset 0, length 1, which may lie past the
    /// end of an empty file), with `LOCKFILE_EXCLUSIVE_LOCK` for
    /// [`LockMode::Exclusive`] and without it for [`LockMode::Shared`], and
    /// always `LOCKFILE_FAIL_IMMEDIATELY`. Another handle's lock in the way
    /// (`ERROR_LOCK_VIOLATION`) is [`ScopeError::Busy`], at once; the caller
    /// retries within its bound. The lock ends when the handle closes or the
    /// process ends, as `LockFileEx` documents; the crate never unlocks it
    /// otherwise, and the handle is not inheritable, so no child process
    /// keeps it.
    pub fn lock(&self, mode: LockMode) -> Result<(), ScopeError> {
        let flags = LOCKFILE_FAIL_IMMEDIATELY
            | match mode {
                LockMode::Exclusive => LOCKFILE_EXCLUSIVE_LOCK,
                LockMode::Shared => 0,
            };
        // Offset 0: the OVERLAPPED's offset words and event are zero.
        let mut overlapped = OVERLAPPED::default();
        // SAFETY: the handle is owned by `self.file`, so it is open for the
        // call, and it was opened for synchronous I/O, so the call completes
        // before it returns and `overlapped` is not used afterwards.
        // `overlapped` is a writable, fully initialized local.
        let done = unsafe {
            LockFileEx(self.file.as_raw_handle(), flags, 0, 1, 0, &mut overlapped)
        };
        if done != 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        if code(&error) == Some(ERROR_LOCK_VIOLATION) {
            Err(ScopeError::Busy)
        } else {
            Err(ScopeError::Io(error))
        }
    }

    /// Does nothing to a file the crate just created: Windows has no execute
    /// bit, and an executable is known by its name. A file the crate opened
    /// and did not create is [`ScopeError::Denied`], as on every platform.
    pub fn make_executable(&self) -> Result<(), ScopeError> {
        match self.origin {
            Origin::Created | Origin::Staged => Ok(()),
            Origin::Read | Origin::Replace => Err(ScopeError::Denied),
        }
    }

    /// Returns `Ok(true)`: Windows has no execute bit that a copy could lack.
    /// The file's access control list is not looked at.
    pub fn owner_executable(&self) -> Result<bool, ScopeError> {
        Ok(true)
    }

    /// Removes `leaf` of `parent`, which must be this file: the one the caller
    /// opened with [`ScopedDir::open_read`] and verified through this handle.
    /// A read handle has no delete access, so `leaf` is opened as
    /// [`ScopedParent::remove_file`] opens it, and that handle is checked
    /// against this one and removes the file: the object that was verified is
    /// the object removed. A file opened or created another way is
    /// [`ScopeError::Denied`] before any call. An absent `leaf` is
    /// [`ScopeError::NotFound`], a link [`ScopeError::DeniedReparse`], another
    /// kind [`ScopeError::NotAFile`], another file or one with a second link
    /// [`ScopeError::Denied`], and a `leaf` that is not the name the
    /// filesystem stores [`ScopeError::DeniedName`]. None of these removes
    /// anything.
    ///
    /// This handle stays open through the removal, and with it a lock taken
    /// on it: a read handle shares delete access, a byte-range lock stands in
    /// the way of reads and writes only, and a removal with POSIX semantics
    /// takes the name while handles are open. Both close when this returns,
    /// whether it removed the file or not. Another reader's handle keeps the
    /// file's bytes. A handle that does not share delete access, a mapped
    /// image (a program still running from the file), and the read-only
    /// attribute each make it fail as [`ScopeError::Io`], with the file in
    /// place.
    pub fn remove_held(
        self,
        parent: &ScopedParent<'_>,
        leaf: &str,
    ) -> Result<(), ScopeError> {
        if self.origin != Origin::Read {
            return Err(ScopeError::Denied);
        }
        name::check_name(leaf)?;
        let opened = open_checked(parent.base(), leaf, &REMOVE, Need::File)?;
        names_held(&opened, leaf, self.file.as_handle())?;
        dispose(opened)
    }

    /// Whether this handle still is the object the name `leaf` of `parent`
    /// refers to: `leaf` is opened afresh relative to the held directory
    /// without following a reparse point, and it must be a regular file with
    /// one link whose `FILE_ID_INFO` (the volume serial and the file index)
    /// equals this handle's. A link, a directory, another kind, or no entry
    /// in the name's place answers `false`.
    pub fn is_still(
        &self,
        parent: &ScopedParent<'_>,
        leaf: &str,
    ) -> Result<bool, ScopeError> {
        name::check_name(leaf)?;
        let mine = file_id(self.file.as_handle())?;
        let opened = match open_checked(parent.base(), leaf, &STAT, Need::File) {
            Ok(opened) => opened,
            Err(
                ScopeError::DeniedReparse | ScopeError::NotAFile | ScopeError::NotFound,
            ) => {
                return Ok(false);
            }
            Err(error) => return Err(error),
        };
        let theirs = file_id(opened.handle.as_handle())?;
        let links = standard(opened.handle.as_handle())?.links;
        Ok(links == 1 && mine == theirs)
    }
}

/// The identity of an opened object: the serial number of its volume and its
/// 128-bit file index.
#[derive(PartialEq, Eq)]
struct FileId {
    volume: u64,
    index: [u8; 16],
}

/// The `FILE_ID_INFO` of an opened object.
fn file_id(handle: BorrowedHandle<'_>) -> Result<FileId, ScopeError> {
    let mut info = FILE_ID_INFO::default();
    // SAFETY: `handle` is borrowed, so it is open for the call. `info` is a
    // writable FILE_ID_INFO and `ID_INFO_SIZE` is its size, the structure the
    // FileIdInfo class writes.
    let done = unsafe {
        GetFileInformationByHandleEx(
            handle.as_raw_handle(),
            FileIdInfo,
            (&raw mut info).cast(),
            ID_INFO_SIZE,
        )
    };
    if done == 0 {
        return Err(ScopeError::Io(io::Error::last_os_error()));
    }
    Ok(FileId {
        volume: info.VolumeSerialNumber,
        index: info.FileId.Identifier,
    })
}

/// The `FILE_RENAME_INFORMATION` that renames a file to the one name `leaf`
/// under `root`, with `flags`, in a buffer of 64-bit words, and its size in
/// bytes. The record is the 32-bit flags (the union's `Flags` member), the
/// root directory's handle, the 32-bit byte length of the name, and the
/// UTF-16 name, at the offsets the structure declares.
fn rename_info(
    flags: u32,
    root: BorrowedHandle<'_>,
    leaf: &str,
) -> Result<(Vec<u64>, u32), ScopeError> {
    let name = leaf
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect::<Vec<u8>>();
    let name_length = u32::try_from(name.len()).map_err(|_| ScopeError::DeniedName)?;
    let size = size_of::<FILE_RENAME_INFORMATION>()
        .checked_add(name.len())
        .ok_or(ScopeError::DeniedName)?;
    let words = size.div_ceil(8);
    let mut bytes = vec![0_u8; words * 8];
    let fields: [(usize, &[u8]); 4] = [
        (
            offset_of!(FILE_RENAME_INFORMATION, Anonymous),
            &flags.to_le_bytes(),
        ),
        (
            offset_of!(FILE_RENAME_INFORMATION, RootDirectory),
            &(root.as_raw_handle() as usize).to_le_bytes(),
        ),
        (
            offset_of!(FILE_RENAME_INFORMATION, FileNameLength),
            &name_length.to_le_bytes(),
        ),
        (offset_of!(FILE_RENAME_INFORMATION, FileName), &name),
    ];
    let overflow = || ScopeError::Io(io::Error::other("rename record overflow"));
    for (offset, field) in fields {
        let end = offset.checked_add(field.len()).ok_or_else(overflow)?;
        bytes
            .get_mut(offset..end)
            .ok_or_else(overflow)?
            .copy_from_slice(field);
    }
    let buffer = bytes
        .chunks_exact(8)
        .map(|chunk| <[u8; 8]>::try_from(chunk).map(u64::from_le_bytes))
        .collect::<Result<Vec<u64>, _>>()
        .map_err(|_| overflow())?;
    let size = u32::try_from(size).map_err(|_| ScopeError::DeniedName)?;
    Ok((buffer, size))
}

/// The Win32 error code of `error`, when it carries one.
fn code(error: &io::Error) -> Option<u32> {
    error.raw_os_error().and_then(|raw| u32::try_from(raw).ok())
}

/// Maps the error of a failed disposition to the closed error enum: a volume
/// that does not support POSIX semantics is [`ScopeError::Unsupported`].
fn win32_error(error: io::Error) -> ScopeError {
    match code(&error) {
        Some(ERROR_NOT_SUPPORTED) => ScopeError::Unsupported,
        _ => ScopeError::Io(error),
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
        let mut names = Vec::new();
        let mut buffer = vec![0_u64; LIST_BUFFER_WORDS];
        let mut restart = true;
        loop {
            let mut status_block = IO_STATUS_BLOCK::default();
            // SAFETY: `self.handle` is an open directory handle owned by this
            // value, opened for synchronous I/O with FILE_LIST_DIRECTORY.
            // `buffer` is a writable allocation of exactly
            // `LIST_BUFFER_BYTES` bytes, aligned to eight bytes, more than
            // FILE_NAMES_INFORMATION needs. No event, APC routine, context,
            // or file-name filter is passed, which the call permits.
            // `status_block` is a writable local.
            let status = unsafe {
                NtQueryDirectoryFile(
                    self.handle.as_raw_handle(),
                    ptr::null_mut(),
                    None,
                    ptr::null(),
                    &mut status_block,
                    buffer.as_mut_ptr().cast(),
                    LIST_BUFFER_BYTES,
                    FileNamesInformation,
                    false,
                    ptr::null(),
                    restart,
                )
            };
            restart = false;
            if status == STATUS_NO_MORE_FILES {
                break;
            }
            if status < 0 {
                return Err(status_error(status));
            }
            let written = status_block.Information.min(LIST_BUFFER_BYTES as usize);
            let bytes = buffer
                .iter()
                .flat_map(|word| word.to_le_bytes())
                .take(written)
                .collect::<Vec<u8>>();
            read_names(&bytes, &mut names)?;
        }
        names.sort_unstable();
        Ok(names)
    }
}

/// Appends the names of a buffer of `FILE_NAMES_INFORMATION` records, without
/// `.` and `..`. Each record is a 32-bit offset to the next record (zero for
/// the last), a 32-bit file index, a 32-bit name length in bytes, and the
/// UTF-16 name.
fn read_names(bytes: &[u8], names: &mut Vec<String>) -> Result<(), ScopeError> {
    let malformed = || ScopeError::Io(io::Error::other("malformed directory record"));
    let mut offset = 0_usize;
    while offset < bytes.len() {
        let record = bytes.get(offset..).ok_or_else(malformed)?;
        let next = word(record, 0).ok_or_else(malformed)?;
        let length = usize::try_from(word(record, 8).ok_or_else(malformed)?)
            .map_err(|_| malformed())?;
        let name = record
            .get(12..12_usize.checked_add(length).ok_or_else(malformed)?)
            .ok_or_else(malformed)?;
        let units = name
            .chunks_exact(2)
            .map(|pair| <[u8; 2]>::try_from(pair).map(u16::from_le_bytes))
            .collect::<Result<Vec<u16>, _>>()
            .map_err(|_| malformed())?;
        let text = String::from_utf16(&units).map_err(|_| ScopeError::NotUnicode)?;
        if text != "." && text != ".." {
            names.push(text);
        }
        if next == 0 {
            break;
        }
        offset = offset
            .checked_add(usize::try_from(next).map_err(|_| malformed())?)
            .ok_or_else(malformed)?;
    }
    Ok(())
}

/// The little-endian 32-bit word at `at` in `bytes`.
fn word(bytes: &[u8], at: usize) -> Option<u32> {
    let slice = bytes.get(at..at.checked_add(4)?)?;
    <[u8; 4]>::try_from(slice).ok().map(u32::from_le_bytes)
}

/// Opens one name relative to `parent` and checks it: no reparse point, and
/// the kind `need` asks for. An empty name reopens `parent` itself.
fn open_checked(
    parent: BorrowedHandle<'_>,
    component: &str,
    open: &Open,
    need: Need,
) -> Result<Opened, ScopeError> {
    let handle = nt_open(parent, component, open)?;
    let info = attributes(handle.as_handle())?;
    if info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(ScopeError::DeniedReparse);
    }
    let kind = kind_of(info);
    match (need, kind) {
        (Need::Directory, EntryKind::File | EntryKind::Other) => {
            Err(ScopeError::NotADirectory)
        }
        (Need::File, EntryKind::Directory | EntryKind::Other) => {
            Err(ScopeError::NotAFile)
        }
        _ => Ok(Opened { handle, kind }),
    }
}

fn kind_of(info: FILE_ATTRIBUTE_TAG_INFO) -> EntryKind {
    if info.FileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0 {
        EntryKind::Directory
    } else if info.FileAttributes & FILE_ATTRIBUTE_DEVICE != 0 {
        EntryKind::Other
    } else {
        EntryKind::File
    }
}

/// Opens one name relative to `parent`, without following a reparse point.
fn nt_open(
    parent: BorrowedHandle<'_>,
    component: &str,
    open: &Open,
) -> Result<OwnedHandle, ScopeError> {
    let wide = component.encode_utf16().collect::<Vec<u16>>();
    let length = wide
        .len()
        .checked_mul(2)
        .and_then(|bytes| u16::try_from(bytes).ok())
        .ok_or(ScopeError::DeniedName)?;
    let object_name = UNICODE_STRING {
        Length: length,
        MaximumLength: length,
        Buffer: wide.as_ptr().cast_mut(),
    };
    let attributes = OBJECT_ATTRIBUTES {
        Length: OBJECT_ATTRIBUTES_SIZE,
        RootDirectory: parent.as_raw_handle(),
        ObjectName: &object_name,
        Attributes: OBJ_DONT_REPARSE,
        SecurityDescriptor: ptr::null(),
        SecurityQualityOfService: ptr::null(),
    };
    let mut handle: HANDLE = ptr::null_mut();
    let mut status_block = IO_STATUS_BLOCK::default();
    // SAFETY: `handle` and `status_block` are writable locals. `attributes`
    // is a fully initialized OBJECT_ATTRIBUTES of the stated length whose
    // `ObjectName` points at `object_name`, whose buffer `wide` holds exactly
    // `length` bytes and outlives the call; a zero length names `parent`
    // itself. `parent` is a borrowed handle, so it stays open for the call.
    // A null allocation size and a null extended attribute buffer of length
    // zero are documented as permitted. The buffer is never written by the
    // callee.
    let status = unsafe {
        NtCreateFile(
            &mut handle,
            open.access,
            &attributes,
            &mut status_block,
            ptr::null(),
            FILE_ATTRIBUTE_NORMAL,
            open.share,
            open.disposition,
            open.options | FILE_OPEN_REPARSE_POINT | FILE_SYNCHRONOUS_IO_NONALERT,
            ptr::null(),
            0,
        )
    };
    if status < 0 {
        return Err(status_error(status));
    }
    // SAFETY: NtCreateFile succeeded, so `handle` is a new open handle that
    // nothing else owns; the OwnedHandle closes it exactly once.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

/// The attributes and reparse tag of the opened object itself.
fn attributes(
    handle: BorrowedHandle<'_>,
) -> Result<FILE_ATTRIBUTE_TAG_INFO, ScopeError> {
    let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
    let mut status_block = IO_STATUS_BLOCK::default();
    // SAFETY: `handle` is borrowed, so it is open for the call. `info` is a
    // writable FILE_ATTRIBUTE_TAG_INFO and `TAG_INFO_SIZE` is its size; it
    // has the layout of FILE_ATTRIBUTE_TAG_INFORMATION, which this class
    // writes. `status_block` is a writable local.
    let status = unsafe {
        NtQueryInformationFile(
            handle.as_raw_handle(),
            &mut status_block,
            (&raw mut info).cast(),
            TAG_INFO_SIZE,
            FileAttributeTagInformation,
        )
    };
    if status < 0 {
        return Err(status_error(status));
    }
    Ok(info)
}

/// The size and link count of an opened object.
struct Standard {
    size: u64,
    links: u32,
}

/// The byte length and link count of the opened object itself.
fn standard(handle: BorrowedHandle<'_>) -> Result<Standard, ScopeError> {
    let mut info = FILE_STANDARD_INFORMATION::default();
    let mut status_block = IO_STATUS_BLOCK::default();
    // SAFETY: `handle` is borrowed, so it is open for the call. `info` is a
    // writable FILE_STANDARD_INFORMATION and `STANDARD_INFO_SIZE` is its
    // size, the structure this class writes. `status_block` is a writable
    // local.
    let status = unsafe {
        NtQueryInformationFile(
            handle.as_raw_handle(),
            &mut status_block,
            (&raw mut info).cast(),
            STANDARD_INFO_SIZE,
            FileStandardInformation,
        )
    };
    if status < 0 {
        return Err(status_error(status));
    }
    let size = u64::try_from(info.EndOfFile)
        .map_err(|_| ScopeError::Io(io::Error::other("negative end of file")))?;
    Ok(Standard {
        size,
        links: info.NumberOfLinks,
    })
}

/// The last component of the opened object's normalized name: its long name,
/// in the case stored on disk. A volume that does not answer the query is
/// [`ScopeError::Unsupported`].
fn real_name(handle: BorrowedHandle<'_>) -> Result<String, ScopeError> {
    let mut buffer = vec![0_u32; NAME_BUFFER_WORDS];
    let mut status_block = IO_STATUS_BLOCK::default();
    // SAFETY: `handle` is borrowed, so it is open for the call. `buffer` is a
    // writable allocation of exactly `NAME_BUFFER_BYTES` bytes, aligned to
    // four bytes, the alignment of FILE_NAME_INFORMATION, which this class
    // writes. `status_block` is a writable local.
    let status = unsafe {
        NtQueryInformationFile(
            handle.as_raw_handle(),
            &mut status_block,
            buffer.as_mut_ptr().cast(),
            NAME_BUFFER_BYTES,
            FileNormalizedNameInformation,
        )
    };
    match status {
        STATUS_INVALID_INFO_CLASS | STATUS_NOT_IMPLEMENTED | STATUS_NOT_SUPPORTED => {
            return Err(ScopeError::Unsupported);
        }
        failure if failure < 0 => return Err(status_error(failure)),
        _ => {}
    }
    // FILE_NAME_INFORMATION: a 32-bit byte length, then the UTF-16 name.
    // Windows is little-endian, so the low half of each word comes first.
    let Some((&byte_length, words)) = buffer.split_first() else {
        return Err(ScopeError::Unsupported);
    };
    let units =
        usize::try_from(byte_length / 2).map_err(|_| ScopeError::Unsupported)?;
    let full = words
        .iter()
        .flat_map(|&word| [word as u16, (word >> 16) as u16])
        .take(units)
        .collect::<Vec<u16>>();
    let start = full
        .iter()
        .rposition(|&unit| unit == u16::from(b'\\'))
        .map_or(0, |separator| separator + 1);
    String::from_utf16(full.get(start..).unwrap_or_default())
        .map_err(|_| ScopeError::NotUnicode)
}

/// Whether the adapter can give its guarantees on a root whose volume has
/// the device characteristics `device` and whose normalized name query
/// answered `name`: a local volume that reports the root's name. A remote
/// volume, a volume whose characteristics cannot be read, and any failure of
/// the name query are [`ScopeError::Unsupported`].
fn root_guarantees(
    device: Result<u32, ScopeError>,
    name: Result<String, ScopeError>,
) -> Result<(), ScopeError> {
    match device {
        Ok(characteristics) if characteristics & FILE_REMOTE_DEVICE == 0 => {}
        _ => return Err(ScopeError::Unsupported),
    }
    name.map(|_| ()).map_err(|_| ScopeError::Unsupported)
}

/// The device characteristics of the volume the opened object is on.
fn device_characteristics(handle: BorrowedHandle<'_>) -> Result<u32, ScopeError> {
    let mut info = FILE_FS_DEVICE_INFORMATION::default();
    let mut status_block = IO_STATUS_BLOCK::default();
    // SAFETY: `handle` is borrowed, so it is open for the call. `info` is a
    // writable FILE_FS_DEVICE_INFORMATION and `DEVICE_INFO_SIZE` is its size,
    // the structure this class writes. `status_block` is a writable local.
    let status = unsafe {
        NtQueryVolumeInformationFile(
            handle.as_raw_handle(),
            &mut status_block,
            (&raw mut info).cast(),
            DEVICE_INFO_SIZE,
            FileFsDeviceInformation,
        )
    };
    if status < 0 {
        return Err(status_error(status));
    }
    Ok(info.Characteristics)
}

/// Closes `file`, reporting what `CloseHandle` answers, which dropping a
/// file does not.
///
/// # Errors
///
/// The system reported the close as failed; the handle is not valid after
/// the call either way.
pub fn close(file: File) -> io::Result<()> {
    let handle = file.into_raw_handle();
    // SAFETY: `handle` was owned by `file`, which `into_raw_handle` consumed,
    // so it is open and nothing else closes it.
    if unsafe { CloseHandle(handle) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Whether the open `file` is a regular file of a disk volume: its handle's
/// type is `FILE_TYPE_DISK` and its metadata says it is a file. The metadata
/// alone does not tell: the standard library reports an anonymous pipe as a
/// file whose length is the bytes the pipe holds at that moment.
pub fn is_regular_file(file: &File) -> bool {
    // SAFETY: the handle is borrowed from `file`, so it is open for the
    // call, and GetFileType takes no pointer.
    let kind = unsafe { GetFileType(file.as_raw_handle()) };
    kind == FILE_TYPE_DISK && file.metadata().is_ok_and(|metadata| metadata.is_file())
}

/// Maps a failed NTSTATUS to the closed error enum.
fn status_error(status: NTSTATUS) -> ScopeError {
    match status {
        STATUS_OBJECT_NAME_NOT_FOUND
        | STATUS_OBJECT_PATH_NOT_FOUND
        | STATUS_NO_SUCH_FILE => ScopeError::NotFound,
        STATUS_OBJECT_NAME_COLLISION => ScopeError::AlreadyExists,
        STATUS_OBJECT_NAME_INVALID => ScopeError::DeniedName,
        STATUS_REPARSE_POINT_ENCOUNTERED | STATUS_STOPPED_ON_SYMLINK => {
            ScopeError::DeniedReparse
        }
        STATUS_NOT_A_DIRECTORY => ScopeError::NotADirectory,
        STATUS_FILE_IS_A_DIRECTORY => ScopeError::NotAFile,
        STATUS_ACCESS_DENIED => ScopeError::Io(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "NTSTATUS 0xc0000022",
        )),
        other => ScopeError::Io(io::Error::other(format!(
            "NTSTATUS {:#010x}",
            other.cast_unsigned()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use windows_sys::Win32::Foundation::{GetHandleInformation, HANDLE_FLAG_INHERIT};

    /// Whether the handle is marked for inheritance by a child process.
    fn inheritable(handle: BorrowedHandle<'_>) -> bool {
        let mut flags = 0_u32;
        // SAFETY: `handle` is borrowed, so it is open for the call, and
        // `flags` is a writable local.
        let done = unsafe { GetHandleInformation(handle.as_raw_handle(), &mut flags) };
        assert_ne!(done, 0, "{}", io::Error::last_os_error());
        flags & HANDLE_FLAG_INHERIT != 0
    }

    /// Row `ATK-publish-lock-shared-exclusive`, its last part: no handle the
    /// adapter opens is inheritable, so a child process a lock holder starts
    /// holds none. On Windows the outcome of a lock cannot show it: the
    /// system releases the byte-range locks a process took when that process
    /// ends, even while a child holds an inherited handle to the file.
    #[test]
    #[allow(clippy::unwrap_used, reason = "a failed setup step is a failed test")]
    fn no_handle_is_inheritable() {
        let base = std::env::temp_dir()
            .join(format!("vibra-fs-scope-inherit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("d")).unwrap();
        std::fs::write(base.join(".vibra-lock"), b"").unwrap();
        {
            let root = ScopedDir::open_root(&base).unwrap();
            let lock = root.open_read(&[".vibra-lock"]).unwrap();
            lock.lock(LockMode::Shared).unwrap();
            let replace = root.open_for_replace(&[".vibra-lock"]).unwrap();
            let parent = root.open_parent(&["d"]).unwrap();
            let created = parent.create_new("n.vib").unwrap();
            let staged = parent.create_for_publish(".n.vib.vibra-publish").unwrap();
            let listing = root.list(&["d"]).unwrap();
            let held = parent.held.as_ref().unwrap();
            for (what, handle) in [
                ("the root", root.root.as_handle()),
                ("a read", lock.file.as_handle()),
                ("a replace", replace.file.as_handle()),
                ("a held parent", held.as_handle()),
                ("a create", created.file.as_handle()),
                ("a publish create", staged.file.as_handle()),
                ("a listing", listing.handle.as_handle()),
            ] {
                assert!(!inheritable(handle), "{what} handle is inheritable");
            }
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    fn named() -> Result<String, ScopeError> {
        Ok("inside".to_owned())
    }

    /// F2 of the drivers review: the classification of a root's volume,
    /// apart from a machine that can reach a share.
    #[test]
    fn a_root_is_held_only_on_a_local_volume_that_reports_its_name() {
        assert!(root_guarantees(Ok(0), named()).is_ok());
        assert!(matches!(
            root_guarantees(Ok(FILE_REMOTE_DEVICE), named()),
            Err(ScopeError::Unsupported)
        ));
        assert!(matches!(
            root_guarantees(Err(ScopeError::Io(io::Error::other("x"))), named()),
            Err(ScopeError::Unsupported)
        ));
        // Over SMB the name query fails with STATUS_INVALID_PARAMETER for a
        // buffer of 65,540 bytes (probe 2): any failure is unsupported.
        for failure in [
            ScopeError::Unsupported,
            ScopeError::Io(io::Error::other("NTSTATUS 0xc000000d")),
            ScopeError::NotUnicode,
        ] {
            assert!(matches!(
                root_guarantees(Ok(0), Err(failure)),
                Err(ScopeError::Unsupported)
            ));
        }
    }
}
