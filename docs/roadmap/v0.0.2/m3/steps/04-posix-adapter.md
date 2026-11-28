# Step 04: posix-adapter

Kind: infrastructure. The scoped directory adapter on Linux and macOS, with
the surface of the Windows one: a held directory descriptor,
name-at-a-time traversal that follows no link and crosses no mount, the
real name of every opened entry, exclusive creation, the publish primitive
of step 03 (flush, rename over, remove, create a directory, flush a
directory), and `Unsupported` where the platform cannot give a guarantee.
The directory driver of `vibra-host` and the host tests that were compiled
out off Windows run on the three platforms. Builders work on Windows; the
pull request's checks on `ubuntu-latest` and `macos-latest` are the
validation of this step's platform code.
Depends on: 02, 03.
Crates: `vibra-fs-scope`, `vibra-host`, `vibra-workspace`, `vibra-cli`,
`vibra-conformance`.

## Prerequisites

- Read: [03 Filesystem policies](../../../../spec/03-effects.md#filesystem-policies)
  rules 1 to 6 and "Two limits of this design";
  [04 Startup order](../../../../spec/04-programs-and-packages.md#startup-order);
  [architecture](../architecture.md) section 3, "Platform differences",
  rows I9, I29; [M0 file-scope feasibility](../../m0/file-scope-feasibility.md);
  [M2 architecture](../../m2/architecture.md#3-fake-and-real-drivers);
  [questions](../spec-questions.md) Q16, Q53, Q54.
- The POSIX pages, each named in the crate's documentation beside the call
  it specifies: `open(2)` (`O_DIRECTORY`, `O_NOFOLLOW`, `O_CLOEXEC`,
  `O_CREAT | O_EXCL`, and on Linux `O_PATH`), `openat(2)`, `fstat(2)` and
  `fstatat(2)` (`AT_SYMLINK_NOFOLLOW`, `st_mode`, `st_nlink`, `st_dev`,
  `st_ino`), `statx(2)` (`STATX_MNT_ID`, Linux), `fstatfs(2)` and
  `statfs(2)` (`f_type` on Linux, `f_fstypename` on macOS),
  `fdopendir(3)` and `readdir(3)`, `renameat(2)`, `unlinkat(2)`,
  `mkdirat(2)`, `fsync(2)`, `fcntl(2)` (`F_FULLFSYNC`, macOS),
  `rename(2)` ("If `newpath` already exists, it will be atomically
  replaced, so that there is no point at which another process attempting
  to access `newpath` will find it missing").

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-fs-scope/src/lib.rs:53` | `#[cfg(not(windows))]` | the gate that selects `other`; becomes `cfg(unix)` for `posix` and the rest for `other` |
| `crates/vibra-fs-scope/src/other.rs:1` | `//! Every platform other than Windows: no root can be acquired, so` | the surface every platform module must offer, as signatures |
| `crates/vibra-fs-scope/src/windows.rs:179` | `pub fn open_root` | the root's checks the POSIX root repeats: not a link, a directory, a local volume, names reportable |
| `crates/vibra-fs-scope/src/windows.rs:266` | `pub fn open_parent` | the held parent a creation is relative to |
| `crates/vibra-fs-scope/src/name.rs:64` | `pub fn check_name` | every name of a request, on every platform |
| `crates/vibra-fs-scope/Cargo.toml:11` | `[target.'cfg(windows)'.dependencies]` | a `cfg(unix)` table for `libc` beside it |
| `crates/vibra-host/src/system/fs.rs:50` | `pub(super) const SUPPORTED: bool = cfg!(windows);` | becomes true wherever the adapter acquires a root |
| `crates/vibra-fs-scope/tests/it/main.rs:12` | `#![cfg(windows)]` | the adapter's host tests, compiled on three platforms afterwards |
| `crates/vibra-host/tests/it/system.rs:21` | `#[cfg(not(windows))]` | the driver tests that model "no driver here"; the gates lifted |
| `crates/vibra-workspace/tests/it/attacks_run.rs:15` | `#[cfg(windows)]` | the twelve `ATK-run-*` rows, compiled on three platforms afterwards |
| `crates/vibra-conformance/tests/it/architecture_boundary.rs:847` | `const FS_SCOPE_UNSAFE_SOURCE: &str = "src/windows.rs";` | the one file that may hold `unsafe`; becomes the two platform modules |

Proposed: `crates/vibra-fs-scope/src/posix.rs` with `ScopedDir`,
`ScopedParent`, `ScopedListing`, `close`, `is_regular_file`, and the
primitives of step 03, over `libc`.

## Files owned

- `crates/vibra-fs-scope/Cargo.toml`
- `crates/vibra-fs-scope/src/lib.rs`
- `crates/vibra-fs-scope/src/posix.rs`
- `crates/vibra-fs-scope/src/other.rs`
- `crates/vibra-fs-scope/tests/it/main.rs`
- `crates/vibra-fs-scope/tests/it/posix.rs`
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

1. `Cargo.toml`: `libc` under `[target.'cfg(unix)'.dependencies]` from the
   workspace's version, which the lock already holds (Q53); regenerate the
   lock offline once (`cargo metadata --offline`), and nothing else in it
   changes. Invariant: `cargo build --locked --offline` passes afterwards
   on every platform.
2. `posix.rs`, the root: `open(2)` of the path with
   `O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC`; a symbolic link is
   `ELOOP`, answered `DeniedReparse`; `fstat` must say a directory, else
   `NotADirectory`; `fstatfs` on a remote filesystem (Linux `f_type` of
   NFS, SMB, CIFS, FUSE; macOS `f_fstypename` of `nfs`, `smbfs`, `afpfs`,
   `webdav`) is `Unsupported`, as a remote volume is on Windows; the root's
   device (and on Linux its mount identifier from `statx`) is kept for the
   crossing check. Invariant: the root's descriptor is the only one held
   between operations.
3. The walk: each component is opened by `openat(parent, name, O_NOFOLLOW |
   O_CLOEXEC | O_DIRECTORY)` for a directory component and `O_NOFOLLOW |
   O_CLOEXEC | O_RDONLY` (or `O_PATH` on Linux where the entry is only
   inspected) for the last; `ELOOP` and `ENOTDIR` are `DeniedReparse` and
   `NotADirectory`; `fstat` of the opened entry must agree with the kind the
   operation needs, and its device (and mount identifier) must equal the
   root's, else `DeniedReparse`, since a crossing is a mount; every
   intermediate descriptor is closed before the operation returns.
   Invariant: no call takes a path with a separator; every call takes a
   descriptor and one name.
4. The real name: after `openat`, the parent is listed through
   `fdopendir(dup(parent))` and `readdir`, and the entry whose `d_ino` and
   device equal the opened entry's gives the name the filesystem stores,
   which is reported in `real_names`; a parent with two such entries (a
   hard link within one directory) reports the name that equals the
   request when one does. Invariant: on a case-insensitive volume (APFS by
   default, a casefolded ext4 directory) a request in another case reports
   the stored case, so the caller's name test fails as on Windows.
5. The primitives of step 03: `create_new` by `openat(parent, leaf, O_CREAT
   | O_EXCL | O_NOFOLLOW | O_WRONLY | O_CLOEXEC, 0o644)`; `flush` by
   `fsync` (Linux) or `fsync` then `fcntl(F_FULLFSYNC)` (macOS);
   `rename_into` by `renameat(parent, reserved, parent, leaf)` after the
   destination, if present, was opened with `O_NOFOLLOW` and found a
   regular file; `remove_file` by `fstatat(parent, leaf,
   AT_SYMLINK_NOFOLLOW)` requiring a regular file, then `unlinkat(parent,
   leaf, 0)`; `create_directory` by `mkdirat(parent, leaf, 0o755)` with
   `EEXIST` as `AlreadyExists`; `ScopedParent::flush` by `fsync` of the
   directory descriptor (and `F_FULLFSYNC` on macOS). `read_at_most`,
   `write_all`, `links`, `size`, `kind`, `list`, `stat` as the Windows
   module answers them. Invariant: the surface of `posix.rs` is the surface
   of `windows.rs`, item for item, so no caller has a `cfg`.
6. `other.rs` stays for any platform that is neither Windows nor Unix and
   answers `Unsupported` as before. `lib.rs` selects `windows`, `posix`, or
   `other` by `cfg`, and its documentation gains the platform table of the
   architecture, with the POSIX page beside each call.
7. `vibra-host`: `SUPPORTED` becomes `cfg!(any(windows, unix))`; the
   `cfg(not(windows))` tests of `system.rs` and `fs.rs` that model "no
   driver here" become `cfg(not(any(windows, unix)))`, and the
   `cfg(windows)` gates of the driver tests, of `attacks_run.rs`, of
   `support.rs`, and of the adapter's own tests are lifted so the rows run
   where the platform can make their objects and print `NOT RUN` with the
   reason where it cannot (a short-name alias, a junction, a case alias on
   a case-sensitive volume). `gate.rs` and `run_command.rs` already decide
   at run time whether the driver exists and need only their messages
   read again. Invariant: no row passes by assuming another platform's
   outcome; a row whose outcome differs by platform asserts the platform
   table's entry for the one it runs on.
8. `architecture_boundary.rs`: `FS_SCOPE_UNSAFE_SOURCE` becomes the two
   files `src/windows.rs` and `src/posix.rs`, and no other file of the
   crate may hold `unsafe`. `ci.yml`: the lints step runs on macOS as
   well, since `cfg(target_os = "macos")` code now exists, and its comment
   says so.
9. The crate's documentation records, per call, which page specifies it and
   which guarantee each platform gives, in the table of the architecture.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| no link followed, no mount crossed | a plain path; against: a symbolic link as a directory component, as the last component, as the root; a bind mount or a mount point below the root |
| the real name decides | the stored name; against: another case on a case-insensitive volume (`NOT RUN` on a case-sensitive one) |
| one rename replaces | a replace with a reader holding the destination; a create; against: a destination that is a directory, a link, a file with two names |
| the platform table holds | a read-only destination (replaced on POSIX, the row asserting so); durability calls made; against: a remote volume (refused) |

## Test matrix

Host tests in `tests/it/posix.rs`, compiled on Linux and macOS, each
printing `NOT RUN <row>: <reason>` when the machine cannot make the object
(no permission for a mount, a case-sensitive volume for a case alias). On
Windows the file is compiled out and the Windows rows of step 03 hold. `D`
is a temporary directory holding `src/app/main.vib` with known bytes.

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-posix-no-follow` | negative | `src/app` replaced by a symbolic link to a directory outside `D`; separately `main.vib` a symbolic link to a file outside | `DeniedReparse` at the link; nothing outside is read, created, or changed | 03 rule 1: "without following symbolic links, junctions, or other reparse points" |
| `ATK-posix-root-is-link` | negative | the root path is a symbolic link | `open_root` is `DeniedReparse` | 04 Startup order: a directory "that is itself a symbolic link" fails |
| `ATK-posix-mount-crossing-refused` | negative | a bind mount (Linux) or a mounted image (macOS) below the root; `NOT RUN` without the permission to make one | the walk is `DeniedReparse` at the mount; the root's device or mount identifier differs | 03 rule 1: "without crossing a mount point" |
| `ATK-posix-remote-volume-refused` | negative | a root on an NFS or SMB mount; `NOT RUN` when none is reachable | `open_root` is `Unsupported` | 04 Startup order: "one on a remote volume" fails; 03 rule 6 |
| `ATK-posix-real-name` | negative | the request `Main.vib` while the stored name is `main.vib`, on a case-insensitive volume; `NOT RUN` on a case-sensitive one | `real_names` reports `main.vib`, so the caller's name test fails | 03 rule 2: "A different-case or short-name alias MUST NOT satisfy a name test the real name fails" |
| `ATK-posix-exclusive-create` | negative | `create_new` of a leaf that exists, as a file, as a link, and as a directory | `AlreadyExists` each time; nothing truncated or replaced | 03 rule 4: "Creating a new file is exclusive: an existing entry, under any alias, is not replaced" |
| `ATK-posix-rename-replaces` | positive | the publish sequence with a second descriptor holding `main.vib` open | the old descriptor reads the old bytes; a new open reads the new bytes; no reserved file remains | `rename(2)`: "atomically replaced"; the architecture's platform table |
| `ATK-posix-rename-target-not-a-file` | negative | the destination is a directory, then a symbolic link | refused before the rename; both unchanged | 03 rule 1; the publish contract |
| `ATK-posix-hard-link-refused` | negative | `main.vib` has a second hard link elsewhere in `D` | `links()` is 2; the caller refuses before creating | 03: "Replacing it MUST be refused with `denied` when the platform reports a link count above one" |
| `ATK-posix-read-only-destination` | positive | `main.vib` has mode `0444` in a writable directory | the rename succeeds and the destination holds the new bytes: on POSIX the file's mode does not protect its name; the row asserts the platform table's entry | the architecture's platform table (Q54) |
| `ATK-posix-remove-swapped-entry` | negative | between `fstatat` and `unlinkat` a hook replaces the reserved file by a symbolic link to a file outside, then by a directory | the link is removed and its target untouched; the directory is not removed and `remove_file` is an error; nothing outside changes | the architecture's platform table: the removal window changes nothing outside the scope |
| `ATK-posix-durability-calls` | positive | the publish sequence under a hook that records the system calls | `fsync` of the file before `renameat`, and `fsync` of the directory after; on macOS `F_FULLFSYNC` beside each `fsync` | `fsync(2)`: "an explicit fsync() on a file descriptor for the directory is also needed"; `fcntl(2)` `F_FULLFSYNC` |
| `ATK-posix-directory-leaf-admitted` | positive | the gate program's `@notes.reader` leaf admitted through `vibra-host` on Linux and macOS | the driver exists; admission accepts; the M2 row `run_command::directory_target_other_platforms` now prints its "this platform has a driver" line | 04 Startup order: a driver on the three platforms |
| M2 rows run | positive | `ATK-fs-*` of `vibra-host` and the twelve `ATK-run-*` of `vibra-workspace` on Linux and macOS | each runs or prints `NOT RUN` with a reason the platform table names (a short-name alias, a junction, a case alias on a case-sensitive volume); none is compiled out | M2 architecture, section 3; Q16 |
| unsafe confined | negative | `architecture_boundary::only_the_bridge_and_the_file_scope_adapter_contain_unsafe` with `unsafe` added to `lib.rs` | fails; with it only in `windows.rs` and `posix.rs`, passes | the architecture boundary |
| Windows unchanged | positive | the rows of step 03 and the M2 driver tests on Windows | pass unchanged | nothing the Windows module calls changes |

## Diagnostics and schema changes

None: the crate reports `ScopeError`; the engine maps it in step 17. The
host driver's `@tool.unavailable` at admission is no longer produced on
Linux and macOS.

## Validation

What the builder can verify locally, on Windows: the shared surface
compiles (`cargo check` of the crate on the host), the Windows rows pass
unchanged, the documentation builds, the formatting and the lints of the
host target pass. What only the pull request's checks verify: that
`posix.rs` compiles, that every POSIX row passes or prints `NOT RUN` with
its reason on `ubuntu-latest` and `macos-latest`, and that the M2 rows run
there. The builder pushes the step's branch, reads the three platforms'
logs, and iterates until the Linux and macOS rows pass; the report pastes
the `NOT RUN` lines of each platform.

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

Any platform that is neither Windows nor Unix.

## Excluded

The engine's use of the adapter (17); a change to any guarantee the Windows
module gives; any name or policy decision, which stays with the caller.

## Completion evidence

- [ ] Each row is a test, named in the report, with the platform it ran
      on and its result or `NOT RUN` reason from the checks' logs.
- [ ] The report quotes the crate documentation's platform table and names
      the POSIX page beside each call.
- [ ] `git grep -n "cfg(windows)" crates/vibra-host/tests
      crates/vibra-workspace/tests crates/vibra-fs-scope/tests` prints only
      lines whose row needs a Windows-only object, each with a `NOT RUN`
      counterpart elsewhere.
- [ ] The validation commands exit 0 and the pull request's checks are
      green on the three platforms.
