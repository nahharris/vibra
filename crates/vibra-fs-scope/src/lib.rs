//! The scoped directory adapter, on Windows, Linux, and macOS.
//!
//! A [`ScopedDir`] holds one directory handle (a descriptor on Linux and
//! macOS), acquired once. Every operation walks from that handle one name at
//! a time, never by joining strings into an absolute path, and closes every
//! intermediate handle before it returns: on Windows with `NtCreateFile` and
//! a `RootDirectory`, on Linux and macOS with `openat` relative to the
//! previous directory's descriptor. No name is followed if it is a symbolic
//! link, junction, mount point, or other reparse point, and no mount is
//! crossed.
//!
//! The crate decides no name and no policy. Every open reports the names the
//! filesystem gives each opened component (`real_names`: the name stored on
//! disk, in its case, and on Windows the long name), the entry's kind, and a
//! file's link count, so that the caller can check them before anything is
//! read, created, or changed:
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
//! append. [`supported`] is the one decision whether this build has an
//! adapter: on Windows, Linux, and macOS it has; on every other platform
//! [`ScopedDir::open_root`] returns [`ScopeError::Unsupported`] and so does
//! every other operation. The host driver and every test read it, and none
//! decides by platform otherwise.
//!
//! [`is_regular_file`] tells a standard stream that is a regular file from a
//! pipe or a device, by the handle's file type, and [`close`] closes a file
//! reporting what the system answers.
//!
//! On Linux and macOS every system call goes through the seam of [`sys`],
//! whose real implementation is the only code that calls the system and
//! whose scripted one lets a test fail any call, run a hook before it, or
//! answer another inode, so that every refusal branch runs on every platform
//! of the workflow.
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
//!    count above one before anything is created, then closes the handle: on
//!    Windows a replace handle shares read access only, and a rename over a
//!    name that another handle holds without delete sharing fails.
//! 2. [`ScopedParent::preflight`] of the destination's leaf refuses what is
//!    known to make the move fail: a directory or a link in its place, a
//!    second hard link, another volume or mount than the root's, and on
//!    Windows the read-only attribute. An absent leaf passes.
//! 3. [`ScopedDir::open_parent`] holds the destination's directory.
//! 4. [`ScopedParent::create_for_publish`] creates the reserved file in that
//!    held directory, the one file [`ScopedFile::rename_into`] accepts. A
//!    leftover of the same name is [`ScopeError::AlreadyExists`]; the caller
//!    removes it with [`ScopedParent::remove_file`] and creates it once more.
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
//! since on Windows the handle that created it shares read access only. A
//! coordination file is opened ([`ScopedDir::open_read`], or
//! [`ScopedParent::create_new`] when it is absent), locked with
//! [`ScopedFile::lock`], and checked with [`ScopedFile::is_still`].
//!
//! ## A directory of files, published and retired
//!
//! A caller that publishes a whole directory and later removes it uses four
//! more operations. The names, the order, and the proof that a directory may
//! go are the caller's:
//!
//! - [`ScopedFile::make_executable`] of a file the crate just created, before
//!   its flush, and [`ScopedFile::owner_executable`] of any opened file. No
//!   creation grants the permission.
//! - [`ScopedParent::same_directory`] of a directory held since earlier and of
//!   the same path walked afresh from the held root: whether the path still
//!   leads to the held object.
//! - [`ScopedFile::remove_held`] of a file opened with
//!   [`ScopedDir::open_read`] and verified through that handle.
//! - [`ScopedParent::remove_empty`] of the directory, held by the caller,
//!   once its files are gone. Nothing is removed recursively.
//!
//! A reader holds a file with [`LockMode::Shared`] on its
//! [`ScopedDir::open_read`] handle. A remover opens the file afresh with
//! [`ScopedDir::open_read`] and asks for [`LockMode::Exclusive`] **before** it
//! reads, then verifies and removes through that handle, which keeps the lock
//! to the end of the removal. On Windows the lock is mandatory for its one
//! byte, the file's first: beside an exclusive holder another handle's read is
//! an [`ScopeError::Io`], not [`ScopeError::Busy`], so a reader locks before it
//! reads too. A shared lock is not raised to an exclusive one on the same handle:
//! Windows answers `Busy` to the holder itself, and `flock(2)` converts it by
//! releasing the first lock before it takes the second. A lock says nothing of
//! a process that opens the name without asking for one; the caller excludes
//! a new reader another way, as by a lock of the directory above.
//!
//! ## What holds by construction
//!
//! - Every operation names one component relative to a held directory
//!   handle, after [`check_name`]; no path is joined, so no operation reaches
//!   an entry outside the held directory, and a rename never moves a file
//!   into another directory than the one the caller holds.
//! - No link is followed: on Windows every open carries
//!   `FILE_OPEN_REPARSE_POINT` and `OBJ_DONT_REPARSE`, and every opened entry
//!   with the reparse attribute is refused; on Linux and macOS every open
//!   carries `O_NOFOLLOW`, and every opened entry `fstat` reports as a link
//!   is refused.
//! - No mount is crossed: every opened entry must be on the root's volume
//!   (Windows: the volume serial), on its device (`st_dev`), and on Linux in
//!   its mount (`statx` `STATX_MNT_ID`), else it is
//!   [`ScopeError::DeniedReparse`].
//! - On Windows the rename and the removal act on a handle: the object that
//!   was flushed is the object renamed, and the object checked is the object
//!   removed. On Linux and macOS they act on a name; the by-name window below
//!   records what that leaves.
//! - Least authority: a handle carries only the access its operation needs.
//!   Only a file [`ScopedParent::create_for_publish`] created can be renamed
//!   ([`ScopedFile::renamable`]): [`ScopedFile::rename_into`] of a file from
//!   [`ScopedParent::create_new`], [`ScopedDir::open_read`], or
//!   [`ScopedDir::open_for_replace`] is [`ScopeError::Denied`] before any
//!   call, on every platform. On Windows that file's handle is the one a
//!   caller receives with delete access, and [`ScopedParent::remove_file`]
//!   opens its own handle with delete access and closes it before it
//!   returns, as [`ScopedFile::remove_held`] and
//!   [`ScopedParent::remove_empty`] do. Only a file the crate created can be
//!   made executable, and only one [`ScopedDir::open_read`] opened can be
//!   removed as held: another is [`ScopeError::Denied`] before any call.
//! - A removal by [`ScopedFile::remove_held`] or
//!   [`ScopedParent::remove_empty`] needs the exact stored name and the
//!   object the caller holds, compared while both are open, so that no
//!   recycled inode or file index passes for it.
//! - A [`RenameMode::NoReplace`] rename is one call that replaces nothing,
//!   never a check followed by a replacing rename, and a platform or volume
//!   without that call is [`ScopeError::Unsupported`].
//! - Creation is exclusive, for a file and for a directory: an existing entry
//!   under any alias is [`ScopeError::AlreadyExists`] and nothing changes.
//!   Nothing is created and then removed.
//! - No handle the crate opens is inheritable. On Windows a child process
//!   never holds one, nor its lock. On Linux and macOS every descriptor
//!   carries `O_CLOEXEC`, so a child keeps none once it executes its
//!   program; until then it holds a copy, as the next section states. A
//!   lock is never released except by closing its handle.
//!
//! ## The by-name window on Linux and macOS
//!
//! POSIX has no rename and no removal by descriptor: `renameat` and
//! `unlinkat` act on a name in the held directory, so an entry exchanged
//! between the check and the call is what the call acts on. That is the
//! platform's difference from the runtime contract of chapter 03, which says
//! an operation acts on the object that was checked. The adapter cannot
//! detect exactly three exchanges, and detects none of them:
//!
//! - a destination exchanged and then overwritten by the staged bytes;
//! - a removed name whose object was exchanged;
//! - a name moved inside the held directory after its scan.
//!
//! The exchange of the reserved source, the reserved name exchanged for
//! another file between the flush and the rename, is not among them: the
//! adapter does not see it, and the detection is the writer's, after the
//! rename, by [`ScopedFile::is_still`] of its staged handle against the
//! destination name. Confinement holds whatever is exchanged, since every
//! operation is relative to a held descriptor and the exchanged entry lies
//! in the same held directory. What is closed is the one exchange the
//! no-replace rename closes: a created document never overwrites an arrival.
//!
//! The second exchange is that of every removal: [`ScopedParent::remove_file`],
//! [`ScopedFile::remove_held`], and [`ScopedParent::remove_empty`]. The last
//! two compare the name with the held object immediately before `unlinkat`,
//! which narrows the window and does not close it. A removal of a directory
//! takes an empty one only, whatever was exchanged. Callers that share a lock
//! exclude each other from the window; a process that ignores the lock is not
//! excluded.
//!
//! ## A lock and a child being started, on Linux and macOS
//!
//! A `flock(2)` lock belongs to the open file description of the descriptor
//! that took it, and is released when the last descriptor of that open file
//! description closes. A child process holds a copy of every descriptor of
//! its parent from its creation until it executes its program, when
//! `O_CLOEXEC` closes the copy. So a child that another thread of the
//! holder's process is starting holds the lock's open file description
//! until it executes: a handle closed in that window leaves the lock held
//! until the child executes, and a lock requested meanwhile is
//! [`ScopeError::Busy`]. `Busy` is the true answer in that window; the
//! adapter retries nothing. On macOS this follows from the release at close,
//! which Apple's page does not state (derived as on Linux).
//!
//! ## What the platforms document
//!
//! Each sentence is quoted from its page.
//!
//! Windows: `FILE_RENAME_INFO.RootDirectory` is "a handle for the root
//! directory under which the file will reside after it is renamed".
//! `FILE_RENAME_POSIX_SEMANTICS` with `FILE_RENAME_REPLACE_IF_EXISTS` allows
//! "replacing a file even if there are existing handles to it. Existing
//! handles to the replaced file continue to be valid for operations such as
//! read and write. Any subsequent opens of the target name will open the
//! renamed file, not the replaced file". `LockFileEx` with
//! `LOCKFILE_EXCLUSIVE_LOCK` "requests an exclusive lock. Otherwise, it
//! requests a shared lock", with `LOCKFILE_FAIL_IMMEDIATELY` "returns
//! immediately if it is unable to acquire the requested lock", "Locking a
//! portion of a file for exclusive access denies all other processes both
//! read and write access to the specified region of the file", and "If a
//! process terminates with a portion of a file locked or closes a file that
//! has outstanding locks, the locks are unlocked by the operating system".
//! No page calls any replacement by rename atomic, and `FlushFileBuffers`
//! says nothing about a directory handle or metadata. That a rename without
//! `ReplaceIfExists` fails when the name exists is the flag's documented
//! meaning; that the failure is atomic with the check is unverified against
//! the documentation. The crate makes the rename with `NtSetInformationFile`
//! and `FileRenameInformationEx`, whose `FILE_RENAME_INFORMATION` has the
//! same fields, because `SetFileInformationByHandle` answers
//! `ERROR_INVALID_PARAMETER` for a relative name under a `RootDirectory`.
//!
//! Linux, from the pages of man7.org:
//!
//! - `open(2)`, the root's open and every `openat`: `O_NOFOLLOW` "If the
//!   trailing component (i.e., basename) of path is a symbolic link, then
//!   the open fails, with the error ELOOP"; `O_EXCL` "Ensure that this call
//!   creates the file: if this flag is specified in conjunction with
//!   O_CREAT, and path already exists, then open() fails with the error
//!   EEXIST"; `O_CLOEXEC` "Enable the close-on-exec flag for the new file
//!   descriptor"; `O_PATH` "Obtain a file descriptor that can be used for
//!   two purposes: to indicate a location in the filesystem tree and to
//!   perform operations that act purely at the file descriptor level".
//! - `fcntl(2)`, a descriptor to which `open` or `openat` gave the number of a
//!   closed standard stream: `F_DUPFD_CLOEXEC`, as `F_DUPFD`, "Duplicate the file
//!   descriptor fd using the lowest-numbered available file descriptor greater
//!   than or equal to arg". macOS has the same command; Apple's page was not
//!   checked for it.
//! - `stat(2)`, `fstatat` with `AT_SYMLINK_NOFOLLOW` in the preflight, the
//!   removal, and `is_still`: "If path is a symbolic link, do not
//!   dereference it: instead return information about the link itself".
//! - `statx(2)`, the mount check: `STATX_MNT_ID` "If using STATX_MNT_ID,
//!   this is the mount ID of the mount containing the file" (since Linux
//!   5.8).
//! - `statfs(2)`, the remote-volume check: `f_type`, the "Type of
//!   filesystem", against `NFS_SUPER_MAGIC` (0x6969), `SMB_SUPER_MAGIC`,
//!   CIFS, SMB2, and FUSE.
//! - `opendir(3)`, the real-name scan: "After a successful call to
//!   fdopendir(), fd is used internally by the implementation, and should
//!   not otherwise be used by the application".
//! - `rename(2)`, `renameat` for [`RenameMode::Replace`]: "If newpath already
//!   exists, it will be atomically replaced, so that there is no point at
//!   which another process attempting to access newpath will find it
//!   missing"; `EXDEV` "oldpath and newpath are not on the same mounted
//!   filesystem"; `EISDIR` "newpath is an existing directory, but oldpath is
//!   not a directory". `renameat2` with `RENAME_NOREPLACE` for
//!   [`RenameMode::NoReplace`]: "Don't overwrite newpath of the rename.
//!   Return an error if newpath already exists"; `EEXIST` "flags contains
//!   RENAME_NOREPLACE and newpath already exists"; `EINVAL` "The filesystem
//!   does not support one of the flags in flags".
//! - `unlink(2)`, `unlinkat` of the removal: "If path is relative, then it
//!   is interpreted relative to the directory referred to by the file
//!   descriptor dirfd". `mkdir(2)`, `mkdirat` likewise. With `AT_REMOVEDIR`
//!   the call does what `rmdir(2)` does, which removes an empty directory
//!   only.
//! - `fsync(2)`, both flushes: "Calling fsync() does not necessarily ensure
//!   that the entry in the directory containing the file has also reached
//!   disk. For that an explicit fsync() on a file descriptor for the
//!   directory is also needed".
//! - `flock(2)`, the lock: `LOCK_EX` "Only one process may hold an exclusive
//!   lock for a given file at a given time"; "Locks created by flock() are
//!   associated with an open file description (see open(2)). This means
//!   that duplicate file descriptors (created by, for example, fork(2) or
//!   dup(2)) refer to the same lock"; and "the lock is released either by an
//!   explicit LOCK_UN operation on any of these duplicate file descriptors,
//!   or when all such file descriptors have been closed". The release at the
//!   holder's death follows from that sentence and the closing of every
//!   descriptor at exit: derived, not quoted.
//! - `fork(2)`, a child being started: "The child inherits copies of the
//!   parent's set of open file descriptors. Each file descriptor in the
//!   child refers to the same open file description (see open(2)) as the
//!   corresponding file descriptor in the parent". `execve(2)`, the end of
//!   the copy: "File descriptors that are marked close-on-exec are closed".
//!
//! macOS, from Apple's published manual pages of `xnu`:
//!
//! - `open(2)`: `openat` "is equivalent to the open function except in the
//!   case where the path specifies a relative path. In this case the file to
//!   be opened is determined relative to the directory associated with the
//!   file descriptor fd"; "If O_EXCL is set with O_CREAT and the file
//!   already exists, open returns an error. This may be used to implement a
//!   simple exclusive-access locking mechanism. If O_EXCL is set with
//!   O_CREAT and the last component of the pathname is a symbolic link, open
//!   will fail even if the symbolic link points to a non-existent name".
//! - `stat(2)`: in `fstatat`, for a relative path, "the status is retrieved
//!   from a file relative to the directory associated with the file
//!   descriptor fd"; `AT_SYMLINK_NOFOLLOW` "If path names a symbolic link,
//!   the status of the symbolic link is returned".
//! - `unlink(2)`: in `unlinkat`, "the directory entry to be removed is
//!   determined relative to the directory associated with the file
//!   descriptor fd".
//! - `rename(2)`: in `renameat`, "the file to be renamed is located relative
//!   to the directory associated with the file descriptor fromfd"; "The
//!   rename() system call guarantees that an instance of new will always
//!   exist, even if the system should crash in the middle of the
//!   operation"; `EXDEV` when the two names "are on different logical
//!   devices (file systems)". `renameatx_np` with `RENAME_EXCL` for
//!   [`RenameMode::NoReplace`]: "On file systems that support it (see
//!   getattrlist(2) VOL_CAP_INT_RENAME_EXCL), it will cause EEXIST to be
//!   returned if the destination already exists"; `ENOTSUP` "flags has a
//!   value that is not supported by the file system".
//! - `fsync(2)`: "The F_FULLFSYNC fcntl asks the drive to flush all buffered
//!   data to permanent storage". `fcntl(2)`: `F_FULLFSYNC` "Does the same
//!   thing as fsync(2) then asks the drive to flush all buffered data to the
//!   permanent storage device".
//! - `flock(2)`: "At any time multiple shared locks may be applied to a
//!   file, but at no time are multiple exclusive, or both shared and
//!   exclusive, locks allowed simultaneously on a file"; with `LOCK_NB` "the
//!   call will fail and the error EWOULDBLOCK will be returned".
//! - `statfs(2)`: `f_fstypename`, the "fs type name", against `nfs`,
//!   `smbfs`, `afpfs`, and `webdav`.
//!
//! Unverified against the documentation: on Windows, that the failure of a
//! rename without `ReplaceIfExists` is atomic with the check, and that a
//! mapped image makes a removal with POSIX semantics fail; on macOS, that
//! `rename` replaces atomically for another process's access (the page
//! speaks of a crash only), that `O_EXCL` is atomic (the page implies it by
//! the locking mechanism, and does not state it), the effect of
//! `F_FULLFSYNC` on a directory descriptor, the values `f_fstypename` takes
//! beyond its struct field, that a lock is released when its descriptors
//! close (derived as on Linux), and that a firmlink is seen as a mount
//! crossing.
//!
//! ## What the release assumes
//!
//! NTFS logs a rename and a directory entry as metadata transactions, so
//! after a crash a destination's name refers to the old document or to the
//! new one and never to neither, and a created reserved file is either in its
//! directory or absent. Windows documents no call that flushes a directory's
//! entries, so [`ScopedParent::flush`] returns at once there and the
//! durability of an entry rests on that assumption. On Linux and macOS the
//! same follows from `rename(2)` as quoted, and the durability of an entry
//! from the directory's `fsync` (and `F_FULLFSYNC` on macOS). These are
//! assumptions, not guarantees the documentation gives. Green checks are
//! evidence of the call order and of the refusals, never of crash
//! durability.
//!
//! ## The platform table
//!
//! | Guarantee | Windows | Linux | macOS |
//! | --- | --- | --- | --- |
//! | no link followed on the way to an entry | `FILE_OPEN_REPARSE_POINT` and `OBJ_DONT_REPARSE` per component: symbolic links, junctions, mount points | `openat` with `O_NOFOLLOW` per component, `O_PATH` where the entry is only inspected; `statx` `STATX_MNT_ID` against the root's for a mount or bind-mount crossing | `openat` with `O_NOFOLLOW` per component; `st_dev` against the root's for a mount crossing; a firmlink is a mount crossing (unverified against the documentation) |
//! | the real name of an opened entry | `FileNormalizedNameInformation` on the handle; NTFS is case-insensitive by default and keeps 8.3 aliases, so the alias rows run | the entry of the parent directory, read through an independent `fdopendir` stream per scan, whose inode is the opened entry's; two such entries, or none, fail closed as `DeniedName`; ext4 is case-sensitive, so a case alias names another file and the alias rows print `NOT RUN` unless the directory is casefolded; there are no short names or junctions, so those rows print `NOT RUN` | the same scan; APFS is case-insensitive by default, so the case alias rows run; there are no short names or junctions, so those rows print `NOT RUN` |
//! | a mount identity that cannot be established | `FILE_REMOTE_DEVICE` and the volume serial of the root | `statx` without `STATX_MNT_ID` (a kernel before 5.8): `Unsupported`, never assumed local | `st_dev` alone; a device that cannot be read: refused |
//! | exclusive creation | `FILE_CREATE` relative to the held directory | `openat` with `O_CREAT \| O_EXCL \| O_NOFOLLOW`, mode `0o644` | the same; the atomicity of `O_EXCL` is not stated by Apple's page |
//! | the access of a created file | `create_new`: write access, no `DELETE`; `create_for_publish`: write access and `DELETE`, the one handle a caller receives that can be renamed | `O_WRONLY` for both; the file `create_for_publish` returns is the one `rename_into` accepts, recorded in the file, since a rename by name needs no access on the descriptor | the same |
//! | replacement by rename with open handles | `FILE_RENAME_POSIX_SEMANTICS`, needed and used | `renameat(2)`: always POSIX semantics | the same |
//! | creation of a destination by rename, replacing nothing | `FILE_RENAME_INFORMATION` with `ReplaceIfExists` false and `FILE_RENAME_POSIX_SEMANTICS`: the rename fails when the name exists (the flag's meaning is documented; that the failure is atomic with the check is unverified against the documentation) | `renameat2(2)` with `RENAME_NOREPLACE`, Linux 3.15 and later: an existing `newpath` is `EEXIST`, `AlreadyExists`; a kernel or a filesystem without the flag (`EINVAL`, `ENOTSUP`) is `Unsupported`, never a check followed by a rename | `renameatx_np(2)` with `RENAME_EXCL`: an existing destination is `EEXIST` on a volume that supports it, `AlreadyExists`; a volume without it (`ENOTSUP`, `EINVAL`) is `Unsupported` |
//! | a destination that is a directory, a cross-device move | refused by the preflight; the rename is never attempted | refused by the preflight; a rename answering `EISDIR` or `EXDEV` is `NotAFile` or `DeniedReparse`, never retried, no copy fallback | the same |
//! | an occupied name on exclusive create | `AlreadyExists`; nothing replaced | `EEXIST`, `AlreadyExists`; nothing replaced | the same |
//! | a read-only destination | the preflight refuses before any file is staged; a read-only attribute set after the preflight makes the move fail | the rename succeeds when the directory is writable: the file's mode does not protect its name; the preflight passes and the row expects the replacement | the same as Linux |
//! | the hard-link limit | the link count of `FileStandardInformation` | `st_nlink` of `fstat`; the preflight refuses a count above one as `Denied` | the same |
//! | removal of a regular file | by handle, `FileDispositionInfoEx` with POSIX semantics: the object that was checked is the object removed | `fstatat(AT_SYMLINK_NOFOLLOW)` then `unlinkat(2)` **by name**: an entry exchanged between the two calls is what `unlinkat` removes | the same |
//! | removal of a verified, held file | by a second handle with delete access, compared with the held one while both are open: the object that was verified is the object removed; the held handle and its lock stay until it is; a running program's image, a handle without delete sharing, or the read-only attribute makes it fail | the held descriptor compared with `fstatat(AT_SYMLINK_NOFOLLOW)`, then `unlinkat(2)` **by name**, in the window of the row above; a running program is no obstacle | the same |
//! | removal of an empty, held directory | by handle, as a file; the system refuses one that holds entries | compared as a file, then `unlinkat(2)` with `AT_REMOVEDIR` **by name**; the system refuses one that holds entries | the same |
//! | whether two held directories are one | the volume serial and file index | `st_dev` and `st_ino`, and the root's mount identifier | `st_dev` and `st_ino` |
//! | the owner's execute permission | none exists: granting it does nothing, and every file has it | `fchmod(2)` on the descriptor of a created file, within the process mask; read with `fstat` | the same |
//! | rename of the reserved file | by handle, `NtSetInformationFile` with `FileRenameInformationEx`, of a file `create_for_publish` created (any other handle is `Denied` before any call): the object that was flushed is the object renamed; the writer's `is_still` check after the rename always answers true | `renameat(2)` **by name**, of a file `create_for_publish` created (any other is `Denied` before any call), whose name in the held directory must be its descriptor's object (`Denied` otherwise): a reserved name exchanged for another file between that check and the call renames the other file; the adapter does not see it, and the writer detects it after the rename by `is_still` of its staged descriptor against the destination name | the same |
//! | what the by-name window cannot detect | no window | exactly three exchanges inside the held directory, none detected by the adapter: a destination exchanged and then overwritten by the staged bytes; a removed name whose object was exchanged; a name moved inside the held directory after its scan | the same |
//! | the coordination lock | `LockFileEx` on one byte, shared or exclusive, `LOCKFILE_FAIL_IMMEDIATELY`; mandatory for other handles' reads and writes of that byte; released at handle close or process end (documented); the handle is not inheritable; the identity check compares the volume serial and file index of the handle with those of the name | `flock(2)` `LOCK_SH` or `LOCK_EX` with `LOCK_NB`, `EWOULDBLOCK` as `Busy`; advisory, which every vibra command honours; released when every descriptor closes (documented), hence at process death (derived); `O_CLOEXEC`, so a child keeps no descriptor once it executes its program, and a child that another thread of the holder's process is starting holds a copy of the descriptor, and the lock with it, until then; the identity check compares `st_dev` and `st_ino` of the descriptor with those of the name, a regular file with one link | the same (`LOCK_SH`, `LOCK_EX`, `LOCK_NB` documented; the release at close is not stated on Apple's page: derived) |
//! | durability of a file's bytes | `FlushFileBuffers` on the handle | `fsync(2)` on the descriptor | `fsync(2)` then `fcntl(F_FULLFSYNC)` |
//! | durability of a directory's entries | nothing documented; the NTFS journal is the assumption | `fsync(2)` on the directory descriptor | `fsync` and `F_FULLFSYNC` on the directory descriptor (the effect of `F_FULLFSYNC` on a directory is unverified against the documentation) |
//! | a remote volume | `FILE_REMOTE_DEVICE` of the volume: refused | `fstatfs(2)` `f_type` of NFS, SMB, CIFS, SMB2, FUSE: `Unsupported` | `fstatfs(2)` `f_fstypename` of `nfs`, `smbfs`, `afpfs`, `webdav`: `Unsupported` |
//! | `unsafe` code | `src/windows.rs` | the real calls of `src/sys.rs`; `src/posix.rs` has none | the same |
//!
//! Every other platform has no adapter: [`supported`] is false and every
//! operation is [`ScopeError::Unsupported`].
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
    /// ([`ScopedParent::create_for_publish`]) and so lacks the access, another
    /// operation on a file that was not opened for it, and a removal whose
    /// name is not of the object the caller holds.
    Denied,
    /// A destination that carries the read-only attribute (Windows; on Linux
    /// and macOS a file's mode does not protect its name, so the preflight
    /// never answers it).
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

/// How a [`ScopedFile`] came to be open, which decides what may be done with
/// it besides reading or writing its data.
#[cfg_attr(
    not(any(windows, target_os = "linux", target_os = "macos")),
    allow(dead_code)
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    /// [`ScopedDir::open_read`]: removable as held.
    Read,
    /// [`ScopedDir::open_for_replace`].
    Replace,
    /// [`ScopedParent::create_new`]: may be made executable.
    Created,
    /// [`ScopedParent::create_for_publish`]: may be made executable and
    /// renamed.
    Staged,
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
    origin: Origin,
}

impl ScopedFile {
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    fn new(
        file: File,
        real_names: Vec<String>,
        size: u64,
        links: u32,
        origin: Origin,
    ) -> Self {
        Self {
            file,
            real_names,
            size,
            links,
            origin,
        }
    }

    /// Whether [`ScopedFile::rename_into`] accepts this file: true only for a
    /// file [`ScopedParent::create_for_publish`] created, whose handle on
    /// Windows carries the delete access a rename needs.
    pub fn renamable(&self) -> bool {
        self.origin == Origin::Staged
    }

    /// The name the filesystem reports for each component of the request,
    /// the leaf last: the name stored on disk, in its case (on Windows the
    /// long name).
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
