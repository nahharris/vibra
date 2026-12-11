# Step 06: posix-adapter

Kind: infrastructure. The scoped directory adapter on Linux and macOS, with
the surface of the Windows one: a held directory descriptor,
name-at-a-time traversal that follows no link and crosses no mount, the
real name of every opened entry, exclusive creation, the publish primitive
of step 05 (flush, rename over, remove, create a directory, flush a
directory, lock shared or exclusive, preflight), and `Unsupported` where the
platform cannot give a guarantee. The adapter is selected for Linux and for
macOS explicitly, never for every Unix; every system call goes through one
seam so that every refusal branch runs on every platform of the workflow;
one capability function decides, for the host driver and for every test,
whether this build has an adapter. The crate's `Cargo.lock` edge is this
step's. Builders work on Windows; the pull request's checks on
`ubuntu-latest` and `macos-latest` are the validation of this step's
platform code, and they are evidence of call order and refusals, not of
crash durability.
Depends on: 02, 05.
Crates: `vibra-fs-scope`, `vibra-host`, `vibra-workspace`, `vibra-cli`,
`vibra-conformance`.

## Prerequisites

- Read: [03 Filesystem policies](../../../../spec/03-effects.md#filesystem-policies)
  rules 1 to 6 and "Two limits of this design";
  [04 Startup order](../../../../spec/04-programs-and-packages.md#startup-order);
  [architecture](../architecture.md) section 3 ("The contract, in three
  parts", "Platform differences" with the by-name rows), "Boundary types"
  (the adapter and the `sys::Calls` seam), rows I9, I29, I30;
  [M0 file-scope feasibility](../../m0/file-scope-feasibility.md);
  [M2 architecture](../../m2/architecture.md#3-fake-and-real-drivers);
  [questions](../spec-questions.md) Q16, Q53, Q54, Q56.
- The POSIX pages, each named in the crate's documentation beside the call
  it specifies, with the sentence the architecture quotes from it: Linux
  `open(2)` (`O_DIRECTORY`, `O_NOFOLLOW`, `O_CLOEXEC`, `O_CREAT | O_EXCL`,
  `O_PATH`), `openat(2)`, `fstat(2)` and `fstatat(2)` (`AT_SYMLINK_NOFOLLOW`,
  `st_mode`, `st_nlink`, `st_dev`, `st_ino`), `statx(2)` (`STATX_MNT_ID`,
  since Linux 5.8), `fstatfs(2)` (`f_type`), `fdopendir(3)` and
  `readdir(3)`, `renameat(2)`, `renameat2(2)` (`RENAME_NOREPLACE`, since
  Linux 3.15), `unlinkat(2)`, `mkdirat(2)`, `fsync(2)`, `flock(2)`; macOS
  `rename(2)`, `renamex_np(2)` (`RENAME_EXCL`), `open(2)`, `flock(2)`,
  `fsync(2)`, `fcntl(2)` (`F_FULLFSYNC`), `statfs(2)` (`f_fstypename`). The
  architecture marks what the pages were not seen to state: on Linux
  `renameat2` with `RENAME_NOREPLACE`; on macOS `renameat`, `unlinkat`,
  `openat`, `fstatat`, the atomicity of `rename` and `O_EXCL`, `renamex_np`
  with `RENAME_EXCL`, `F_FULLFSYNC` on a directory, the description of
  `f_fstypename`: **unverified against the documentation**. The builder
  verifies each against the manual page of the platform the checks run on
  (`man 2 renameat2` on `ubuntu-latest`, `man 2 rename` on `macos-latest`,
  pasted into the report) before relying on it, and marks in the crate's
  documentation any that stays unverified.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-fs-scope/src/lib.rs:196` | `#[cfg(not(windows))]` | the gate that selects `other`; becomes `cfg(any(target_os = "linux", target_os = "macos"))` for `posix` and the rest for `other` |
| `crates/vibra-fs-scope/src/other.rs:1` | `//! Every platform other than Windows: no root can be acquired, so` | the surface every platform module must offer, as signatures |
| `crates/vibra-fs-scope/src/windows.rs:244` | `pub fn open_root` | the root's checks the POSIX root repeats: not a link, a directory, a local volume, names reportable |
| `crates/vibra-fs-scope/src/windows.rs:331` | `pub fn open_parent` | the held parent a creation is relative to |
| `crates/vibra-fs-scope/src/name.rs:64` | `pub fn check_name` | every name of a request, on every platform |
| `crates/vibra-fs-scope/Cargo.toml:11` | `[target.'cfg(windows)'.dependencies]` | a `cfg(any(target_os = "linux", target_os = "macos"))` table for `libc` beside it |
| `crates/vibra-host/src/system/fs.rs:50` | `pub(super) const SUPPORTED: bool = cfg!(windows);` | becomes a read of `vibra_fs_scope::supported()` |
| `crates/vibra-cli/tests/it/gate.rs:207` | `if cfg!(windows) {` | the gate rows' platform decision, which becomes a read of the capability function |
| `crates/vibra-cli/tests/it/run_command.rs:249` | `if !cfg!(windows) {` | the run rows' platform decision, likewise (three sites) |
| `crates/vibra-fs-scope/tests/it/main.rs:12` | `#![cfg(windows)]` | the adapter's host tests, compiled on three platforms afterwards |
| `crates/vibra-host/tests/it/system.rs:21` | `#[cfg(not(windows))]` | the driver tests that model "no driver here"; the gates become reads of the capability function |
| `crates/vibra-workspace/tests/it/attacks_run.rs:15` | `#[cfg(windows)]` | the twelve `ATK-run-*` rows, compiled on three platforms afterwards |
| `crates/vibra-conformance/tests/it/architecture_boundary.rs:850` | `const FS_SCOPE_UNSAFE_SOURCE: &str = "src/windows.rs";` | the one file that may hold `unsafe`; becomes the platform modules and the seam's real implementation |

Proposed: `crates/vibra-fs-scope/src/posix.rs` with `ScopedDir`,
`ScopedParent`, `ScopedListing`, `close`, `is_regular_file`, and the
primitives of step 05, over the seam `crates/vibra-fs-scope/src/sys.rs`
(`trait Calls` with the real `libc` implementation and a scripted one for
tests); `vibra_fs_scope::supported()`.

## Files owned

- `Cargo.lock`
- `crates/vibra-fs-scope/Cargo.toml`
- `crates/vibra-fs-scope/src/lib.rs`
- `crates/vibra-fs-scope/src/posix.rs`
- `crates/vibra-fs-scope/src/sys.rs`
- `crates/vibra-fs-scope/src/other.rs`
- `crates/vibra-fs-scope/tests/it/main.rs`
- `crates/vibra-fs-scope/tests/it/posix.rs`
- `crates/vibra-fs-scope/tests/it/seam.rs`
- `crates/vibra-fs-scope/tests/it/attacks.rs`
- `crates/vibra-fs-scope/tests/it/controls.rs`
- `crates/vibra-fs-scope/tests/it/windows.rs`
- `crates/vibra-host/src/system/fs.rs`
- `crates/vibra-host/tests/it/fs.rs`
- `crates/vibra-host/tests/it/system.rs`
- `crates/vibra-workspace/tests/it/attacks_run.rs`
- `crates/vibra-workspace/tests/it/dual_run.rs`
- `crates/vibra-workspace/tests/it/support.rs`
- `crates/vibra-cli/tests/it/gate.rs`
- `crates/vibra-cli/tests/it/run_command.rs`
- `crates/vibra-conformance/tests/it/architecture_boundary.rs`
- `.github/workflows/ci.yml`

## Ordered tasks

1. `Cargo.toml`: `libc` under `[target.'cfg(any(target_os = "linux",
   target_os = "macos"))'.dependencies]` from the workspace's version,
   which the lock already holds (Q53); regenerate `Cargo.lock` offline once
   (`cargo metadata --offline`), whose only change is the `libc` edge in
   the `vibra-fs-scope` package entry. Invariant: `cargo build --locked
   --offline` passes afterwards on every platform; a diff of the lock shows
   the one edge.
2. `supported()`: a `pub const fn` that is `true` under
   `cfg(any(windows, target_os = "linux", target_os = "macos"))` and
   `false` otherwise; `lib.rs` selects `windows`, `posix`, or `other` by the
   same `cfg`s. `vibra-host`'s `SUPPORTED` reads it; every test that
   decides by platform (`gate.rs`, `run_command.rs`, `system.rs`, `fs.rs`,
   `attacks_run.rs`, `support.rs`, the adapter's own) reads it and never
   `cfg!(windows)` or `cfg!(unix)`. Invariant: one decision; `git grep
   "cfg!(windows)"` under the tests named prints nothing.
3. `sys.rs`: `trait Calls` with one method per system call the adapter
   makes (`openat`, `fstat`, `fstatat`, `statx` or `fstatfs`, `fdopendir`,
   `readdir`, `renameat`, `unlinkat`, `mkdirat`, `fsync`, `fcntl`, `flock`,
   `close`), a real implementation over `libc` that is the only `unsafe` of
   `posix.rs` beside the struct layouts, and a scripted implementation for
   tests that returns, per call, a chosen result or error (`EXDEV`,
   `EISDIR`, `EEXIST`, `ELOOP`, `ENOTDIR`, `EWOULDBLOCK`, `EACCES`, a
   different inode on the second `fstat`, an entry that disappears between
   two calls). The scripted implementation compiles on every platform of
   the workflow, so every refusal branch of `posix.rs` runs on Linux and
   macOS without a prepared volume; the real-host probes (a bind mount, a
   remote volume, a case-insensitive directory) are named as such and may
   print `NOT RUN`. Invariant: `posix.rs` calls `libc` only through the
   seam.
4. `posix.rs`, the root: `open(2)` of the path with `O_RDONLY | O_DIRECTORY
   | O_NOFOLLOW | O_CLOEXEC`; a symbolic link is `ELOOP`, answered
   `DeniedReparse`; `fstat` must say a directory, else `NotADirectory`;
   `fstatfs` on a remote filesystem (Linux `f_type` of NFS, SMB, CIFS, FUSE;
   macOS `f_fstypename` of `nfs`, `smbfs`, `afpfs`, `webdav`) is
   `Unsupported`, as a remote volume is on Windows; the root's device (and
   on Linux its mount identifier from `statx`, `Unsupported` when the kernel
   does not give `STATX_MNT_ID`) is kept for the crossing check. Invariant:
   the root's descriptor is the only one held between operations; a mount
   identity that cannot be established fails closed.
5. The walk: each component is opened by `openat(parent, name, O_NOFOLLOW |
   O_CLOEXEC | O_DIRECTORY)` for a directory component and `O_NOFOLLOW |
   O_CLOEXEC | O_RDONLY` (or `O_PATH` on Linux where the entry is only
   inspected) for the last; `ELOOP` and `ENOTDIR` are `DeniedReparse` and
   `NotADirectory`; `fstat` of the opened entry must agree with the kind the
   operation needs, and its device (and mount identifier) must equal the
   root's, else `DeniedReparse`, since a crossing is a mount; every
   intermediate descriptor is closed before the operation returns.
   Invariant: no call takes a path with a separator; every call takes a
   descriptor and one name.
6. The real name: after `openat`, the parent is listed through an
   independent directory stream per scan (`fdopendir` of a fresh
   descriptor, never a shared cursor) and `readdir`, and the entry whose
   `d_ino` and device equal the opened entry's gives the name the
   filesystem stores, which is reported in `real_names`; a parent with two
   such entries (a hard link within one directory) or with none (an entry
   exchanged during the scan) fails closed as `DeniedName`. Invariant: on a
   case-insensitive volume (APFS by default, a casefolded ext4 directory) a
   request in another case reports the stored case, so the caller's name
   test fails as on Windows; an uncertain name is never reported.
7. The primitives of step 05: `create_new` and `create_for_publish` (the
   one creation whose file `renamable()` reports true, and the only file
   `rename_into` accepts; any other is `Denied` before any call, as on
   Windows, although POSIX renames by name) by `openat(parent, leaf, O_CREAT
   | O_EXCL | O_NOFOLLOW | O_WRONLY | O_CLOEXEC, 0o644)`, `EEXIST` as
   `AlreadyExists` and nothing replaced; `flush` by `fsync` (Linux) or
   `fsync` then `fcntl(F_FULLFSYNC)` (macOS); `preflight` by `fstatat(…,
   AT_SYMLINK_NOFOLLOW)` of the destination when present (a directory, a
   link, `st_nlink` above one, another device: a typed refusal) with no
   fallback of any kind; `rename_into` with `Replace` by
   `renameat(parent, reserved, parent, leaf)` after the preflight, `EXDEV`
   and `EISDIR` refused as the pages name them and never retried another
   way; `rename_into` with `NoReplace` by `renameat2(parent, reserved,
   parent, leaf, RENAME_NOREPLACE)` on Linux and `renamex_np(…,
   RENAME_EXCL)` on macOS, `EEXIST` as `AlreadyExists`, `Unsupported` where
   the kernel or the volume lacks the flag (`EINVAL`, `ENOTSUP`), never a
   check followed by a plain rename; the descriptor of the staged file stays
   open across either rename, so the caller's `is_still(parent, leaf)`
   afterwards compares it with the destination name (Q47); `remove_file` by
   `fstatat(parent, leaf, AT_SYMLINK_NOFOLLOW)` requiring a regular file,
   then `unlinkat(parent, leaf, 0)`; `create_directory` by `mkdirat(parent,
   leaf, 0o755)` with
   `EEXIST` as `AlreadyExists`; `ScopedParent::flush` by `fsync` of the
   directory descriptor (and `F_FULLFSYNC` on macOS); `lock` by `flock(fd,
   LOCK_SH | LOCK_NB)` or `LOCK_EX | LOCK_NB` on a descriptor opened with
   `O_CLOEXEC`, `EWOULDBLOCK` as `Busy`, the lock ending with the
   descriptor; `is_still` by `fstat` of the descriptor against `fstatat
   (parent, leaf, AT_SYMLINK_NOFOLLOW)`, equal `st_dev` and `st_ino`, a
   regular file with `st_nlink` one. `read_at_most`, `write_all`, `links`,
   `size`, `kind`, `list`, `stat` as the Windows module answers them.
   Invariant: the surface of `posix.rs` is the surface of `windows.rs`,
   item for item, so no caller has a `cfg`.
8. The by-name window, recorded: `renameat` and `unlinkat` act on a name,
   so an entry exchanged between the check and the call is what the call
   acts on. The crate's documentation records in the platform table, as the
   platform's difference from the chapter 03 runtime contract, exactly the
   three exchanges the adapter cannot detect: a destination exchanged and
   then overwritten by the staged bytes, a removed name whose object was
   exchanged, a name moved inside the held directory after its scan; and it
   claims to detect none of them. The exchange of the reserved source (the
   reserved name exchanged for another file between the flush and
   `renameat`) is not in that list: the adapter does not see it, and the
   writer of step 19 detects it after the rename by `is_still` of its
   staged descriptor against the destination name; the documentation says
   that the detection is the writer's. What is closed is the one exchange
   the no-replace rename closes: a created document never overwrites an
   arrival. Invariant: confinement holds whatever is exchanged, since every
   operation is relative to a held descriptor; no sentence of the
   documentation says the adapter detects an exchange.
9. `other.rs` stays for any platform that is neither Windows nor Linux nor
   macOS and answers `Unsupported` as before; `lib.rs`'s documentation
   gains the platform table of the architecture, with the page and the
   quoted sentence beside each call and the unverified ones marked.
10. `vibra-host`: `SUPPORTED` reads `supported()`; the tests of
    `system.rs` and `fs.rs` that model "no driver here" run where
    `supported()` is false; the gates of the driver tests, of
    `attacks_run.rs`, of `support.rs`, and of the adapter's own tests
    become reads of `supported()` so the rows run where the platform can
    make their objects and print `NOT RUN` with the reason where it cannot
    (a short-name alias, a junction, a case alias on a case-sensitive
    volume). `gate.rs` and `run_command.rs` decide by `supported()` and
    their messages are read again. Invariant: no row passes by assuming
    another platform's outcome; a row whose outcome differs by platform
    asserts the platform table's entry for the one it runs on.
11. `architecture_boundary.rs`: `FS_SCOPE_UNSAFE_SOURCE` becomes the files
    `src/windows.rs`, `src/posix.rs`, and `src/sys.rs`, and no other file of
    the crate may hold `unsafe`. `ci.yml`: the lints step runs on macOS as
    well, since `cfg(target_os = "macos")` code now exists, and its comment
    says so.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| no link followed, no mount crossed | a plain path; against: a symbolic link as a directory component, as the last component, as the root; a bind mount or a mount point below the root; a mount identity the kernel cannot give |
| the real name decides, from an independent scan | the stored name; against: another case on a case-insensitive volume (`NOT RUN` on a case-sensitive one); two entries of one inode; an entry gone during the scan |
| one rename replaces, with no fallback | a replace with a reader holding the destination; a create by a no-replace rename; against: a destination that is a directory, a link, a file with two names, on another device; an occupied name on exclusive create or on no-replace rename |
| the by-name window is recorded, not detected | each of the three exchanges, performed through the seam, acting on the exchanged entry inside the scope; against: the Windows removal by handle (no window); a documentation sentence that claims detection (none exists) |
| every branch runs everywhere | each refusal through the scripted seam on each platform; against: a branch only a prepared volume reaches (named a real-host probe) |
| the lock dies with its holder | a holder killed; against: a lock that outlives its process |
| the platform table holds | a read-only destination (replaced on POSIX, the row asserting so); durability calls made; against: a remote volume (refused) |

## Test matrix

Host tests in `tests/it/posix.rs` (real calls, compiled on Linux and macOS)
and `tests/it/seam.rs` (the scripted seam, compiled on the three
platforms), each real-host row printing `NOT RUN <row>: <reason>` when the
machine cannot make the object. On Windows the Windows rows of step 05
hold. `D` is a temporary directory holding `src/app/main.vib` with known
bytes.

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-posix-no-follow` | negative | `src/app` replaced by a symbolic link to a directory outside `D`; separately `main.vib` a symbolic link to a file outside | `DeniedReparse` at the link; nothing outside is read, created, or changed | 03 rule 1: "without following symbolic links, junctions, or other reparse points"; `open(2)`: "If the trailing component (i.e., basename) of path is a symbolic link, then the open fails, with the error ELOOP" |
| `ATK-posix-root-is-link` | negative | the root path is a symbolic link | `open_root` is `DeniedReparse` | 04 Startup order: a directory "that is itself a symbolic link" fails |
| `ATK-posix-mount-crossing-refused` | negative, real host | a bind mount (Linux) or a mounted image (macOS) below the root; `NOT RUN` without the permission to make one | the walk is `DeniedReparse` at the mount; the root's device or mount identifier differs | 03 rule 1: "without crossing a mount point"; `statx(2)`: "the mount ID of the mount containing the file" |
| `ATK-posix-uncertain-name-fails-closed` | negative, seam | `statx` without `STATX_MNT_ID` in its result mask (Linux); a real-name scan that finds two entries of one inode; one that finds none | `Unsupported`, `DeniedName`, `DeniedName`; nothing created or changed | Q54: "a real name or a mount identity that cannot be established fails closed" |
| `ATK-posix-remote-volume-refused` | negative, real host | a root on an NFS or SMB mount; `NOT RUN` when none is reachable | `open_root` is `Unsupported` | 04 Startup order: "one on a remote volume" fails; 03 rule 6 |
| `ATK-posix-real-name` | negative | the request `Main.vib` while the stored name is `main.vib`, on a case-insensitive volume; `NOT RUN` on a case-sensitive one | `real_names` reports `main.vib`, so the caller's name test fails | 03 rule 2: "A different-case or short-name alias MUST NOT satisfy a name test the real name fails" |
| `ATK-posix-independent-scan` | positive, seam | two real-name scans of one parent, the first paused by the seam at its third entry while the second runs to the end | each scan has its own stream (`fdopendir` of a fresh descriptor); the second's result is unaffected; a hook that shares one cursor fails the test | `fdopendir(3)`: "fd is used internally by the implementation, and should not otherwise be used by the application" |
| `ATK-posix-exclusive-create` | negative | `create_new` of a leaf that exists, as a file, as a link, and as a directory | `AlreadyExists` each time; nothing truncated or replaced | 03 rule 4: "Creating a new file is exclusive: an existing entry, under any alias, is not replaced"; `open(2)` `O_EXCL`: "if this flag is specified in conjunction with O_CREAT, and path already exists, then open() fails with the error EEXIST" |
| `ATK-posix-rename-replaces` | positive | the publish sequence with a second descriptor holding `main.vib` open | the old descriptor reads the old bytes; a new open reads the new bytes; no reserved file remains | `rename(2)`: "If newpath already exists, it will be atomically replaced, so that there is no point at which another process attempting to access newpath will find it missing" |
| `ATK-posix-rename-target-not-a-file` | negative | the destination is a directory, then a symbolic link | refused by the preflight before the rename; both unchanged; no copy or second attempt | 03 rule 1; `rename(2)` `EISDIR`: "newpath is an existing directory, but oldpath is not a directory" |
| `ATK-posix-cross-device-refused` | negative, seam and real host | the destination on another device (the seam answers `EXDEV`; a real `tmpfs` where available) | refused with no copy fallback; nothing changed | `rename(2)` `EXDEV`: "oldpath and newpath are not on the same mounted filesystem"; Q54 |
| `ATK-posix-hard-link-refused` | negative | `main.vib` has a second hard link elsewhere in `D` | `links()` is 2; the caller refuses before creating | 03: "Replacing it MUST be refused with `denied` when the platform reports a link count above one" |
| `ATK-posix-read-only-destination` | positive | `main.vib` has mode `0444` in a writable directory | the rename succeeds and the destination holds the new bytes: on POSIX the file's mode does not protect its name; the row asserts the platform table's entry | the architecture's platform table (Q54) |
| `ATK-posix-exchange-undetected-recorded` | negative, seam | the seam performs each of the three exchanges: the destination exchanged for another regular file and then overwritten by the `Replace` rename; a removed name whose object was exchanged for another regular file before `unlinkat`; a name moved inside the held directory after the real-name scan | each call acts on the exchanged entry inside the scope and returns success; the adapter reports nothing, as its documentation says; nothing outside the scope changes; the row asserts the three sentences of the platform table and fails if a fourth claims detection | the architecture's platform table: "what the by-name window cannot detect" |
| `ATK-posix-reserved-source-exchanged-identity` | negative, seam | the seam exchanges the reserved name's entry for another regular file between the flush and `renameat`, the staged descriptor kept open; separately the destination is exchanged and then overwritten by the rename | in the first case the rename succeeds and `is_still(parent, leaf)` on the staged descriptor answers `false` (the destination's inode is the other file's); in the second it answers `true` (the staged object is installed), so the two exchanges are told apart at the seam; the adapter itself reports nothing in either | Q54: "the exchange of the reserved source … is detected after the fact by the writer"; Q47 |
| `ATK-posix-create-no-replace` | negative, seam and real host | `rename_into(…, NoReplace)` into an absent name; into a name that exists; and the seam answering `EINVAL` for `RENAME_NOREPLACE` | the first creates the name; the second is `AlreadyExists` with both files untouched; the third is `Unsupported`, and no plain `renameat` follows (the seam's call log shows none) | Q54: "never a check followed by a rename"; `renameat2(2)` `RENAME_NOREPLACE` (unverified against the documentation until the builder quotes the page) |
| `ATK-posix-remove-swapped-entry` | negative, seam | between `fstatat` and `unlinkat` the seam replaces the reserved file by a symbolic link to a file outside, then by a directory | the link is removed and its target untouched; the directory is not removed and `remove_file` is an error; nothing outside changes | the architecture's platform table: the removal window changes nothing outside the scope |
| `ATK-posix-lock-dies-with-process` | positive | a child process takes the exclusive lock and is killed; the parent then takes it; a holder spawns a child that outlives it; a holder's name is replaced by another file after the lock | the parent's `flock(LOCK_EX \| LOCK_NB)` succeeds at once; while the child lived it was `EWOULDBLOCK`; a shared lock beside a shared lock succeeds, beside an exclusive one is `Busy`; the spawned child holds no descriptor once it executes (`O_CLOEXEC`), so a writer after the holder's death locks at once; `is_still` answers `false` on the replaced name | `flock(2)`: "the lock is released … when all such file descriptors have been closed"; "Only one process may hold an exclusive lock for a given file at a given time"; the release at process death is derived, and the row shows it; Q56 |
| `ATK-posix-durability-calls` | positive, seam | the publish sequence under the seam recording the calls | `fsync` of the file before `renameat`, and `fsync` of the directory after; on macOS `F_FULLFSYNC` beside each `fsync`; the row shows the order of calls and the report says it is not evidence of durability across a power loss | `fsync(2)`: "an explicit fsync() on a file descriptor for the directory is also needed"; `fcntl(2)` `F_FULLFSYNC`: "asks the drive to flush all buffered data to the permanent storage device" |
| `ATK-posix-seam-every-branch` | positive, seam | the scripted seam drives every error the adapter maps (`ELOOP`, `ENOTDIR`, `EEXIST`, `EXDEV`, `EISDIR`, `EWOULDBLOCK`, `EACCES`, a missing `STATX_MNT_ID`) through every primitive, on each platform of the workflow | every refusal branch of `posix.rs` is reached (a coverage listing of the branches in the report); each gives the typed `ScopeError` the table names | Q54: decision coverage from a deterministic seam |
| `ATK-posix-directory-leaf-admitted` | positive | the gate program's `@notes.reader` leaf admitted through `vibra-host` on Linux and macOS | the driver exists; admission accepts; the M2 row `run_command::directory_target_other_platforms` now prints its "this platform has a driver" line | 04 Startup order: a driver on the three platforms |
| `ATK-capability-one-function` | negative | `git grep -n "cfg!(windows)\|cfg!(unix)" crates/vibra-host/tests crates/vibra-workspace/tests crates/vibra-fs-scope/tests crates/vibra-cli/tests` | prints nothing; every platform decision of a test reads `vibra_fs_scope::supported()`; a `cfg!(windows)` added to `gate.rs` fails the architecture test that scans for it | Q54; architecture, "Boundary types" |
| M2 rows run | positive | `ATK-fs-*` of `vibra-host` and the twelve `ATK-run-*` of `vibra-workspace` on Linux and macOS | each runs or prints `NOT RUN` with a reason the platform table names (a short-name alias, a junction, a case alias on a case-sensitive volume); none is compiled out | M2 architecture, section 3; Q16 |
| unsafe confined | negative | `architecture_boundary::only_the_bridge_and_the_file_scope_adapter_contain_unsafe` with `unsafe` added to `lib.rs` | fails; with it only in `windows.rs`, `posix.rs`, and `sys.rs`, passes | the architecture boundary |
| lock edge | positive | `git diff Cargo.lock` | the `vibra-fs-scope` package entry gains `"libc"` and nothing else changes | Q53 |
| Windows unchanged | positive | the rows of step 05 and the M2 driver tests on Windows | pass unchanged | nothing the Windows module calls changes |

## Diagnostics and schema changes

None: the crate reports `ScopeError`; the engine maps it in step 19. The
host driver's `@tool.unavailable` at admission is no longer produced on
Linux and macOS.

## Validation

What the builder can verify locally, on Windows: the shared surface
compiles (`cargo check` of the crate on the host), the Windows rows pass
unchanged, the seam rows of `seam.rs` pass (they compile on Windows too),
the documentation builds, the formatting and the lints of the host target
pass, the lock's one-edge diff. What only the pull request's checks verify:
that `posix.rs` compiles, that every POSIX row passes or prints `NOT RUN`
with its reason on `ubuntu-latest` and `macos-latest`, and that the M2 rows
run there. The builder pushes the step's branch, reads the three platforms'
logs, pastes the macOS manual-page sentences for the unverified claims into
the report, and iterates until the Linux and macOS rows pass; the report
pastes the `NOT RUN` lines of each platform. Green checks are evidence of
the call order and the refusals, not of crash durability.

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-fs-scope -p vibra-host -p vibra-workspace -p vibra-cli -p vibra-conformance --all-features -- --nocapture
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
gh pr checks --watch
```

Read: all exit 0 locally; the three `check` rows and the three `conformance
corpus` rows of the pull request green; the `NOT RUN` lines of
`ubuntu-latest` and `macos-latest` are those the platform table predicts
and no other.

## Stays unavailable

Any platform that is neither Windows nor Linux nor macOS.

## Excluded

The engine's use of the adapter (19); a change to any guarantee the Windows
module gives; any name or policy decision, which stays with the caller.

## Completion evidence

- [ ] Each row is a test, named in the report, with the platform it ran
      on and its result or `NOT RUN` reason from the checks' logs, and the
      seam rows' branch listing.
- [ ] The report quotes the crate documentation's platform table, names
      the POSIX page and the quoted sentence beside each call, and lists
      the claims that stay unverified.
- [ ] `git grep -n "cfg!(windows)\|cfg!(unix)" crates/vibra-host/tests
      crates/vibra-workspace/tests crates/vibra-fs-scope/tests
      crates/vibra-cli/tests` prints nothing.
- [ ] The validation commands exit 0 and the pull request's checks are
      green on the three platforms.
