# Step 05: publish-primitive

Kind: infrastructure. The one way the engine will put bytes under a name,
on Windows: a new file created exclusively under a reserved name in the
held directory, written, flushed, then renamed over the destination
relative to the same held directory with replace-if-exists and POSIX
semantics, or into a name that must not exist; the removal of a regular
file; the creation of one directory; the flush of a directory; the shared
or exclusive lock on an opened file that Windows releases when the handle
closes or the process ends, with the check that the locked handle still is
the object its name refers to; the preflight of a destination for what is
known to make a move fail. The
crate keeps its rules: no link followed, every real name checked, the
hard-link limit decided by the caller from the link count the open reports.
Step 06 gives the same surface to Linux and macOS.
Depends on: 01.
Crates: `vibra-fs-scope`.

## Prerequisites

- Read: [03 Filesystem policies](../../../../spec/03-effects.md#filesystem-policies)
  rules 1 to 6 and "Two limits of this design";
  [05 Transactional edit plans](../../../../spec/05-tooling.md#transactional-edit-plans)
  as the batch leaves it (the publication, "a destination's name therefore
  never refers to a partial document"); [architecture](../architecture.md)
  section 3 and rows I8, I9, I30; [M0 file-scope feasibility](../../m0/file-scope-feasibility.md);
  [questions](../spec-questions.md) Q15, Q16, Q17, Q47, Q52, Q54.
- Microsoft's documentation of `FILE_RENAME_INFO` (`ReplaceIfExists` true
  and false), `FILE_RENAME_POSIX_SEMANTICS`, `SetFileInformationByHandle`,
  `FILE_DISPOSITION_INFO_EX`, `NtCreateFile` with `FILE_DIRECTORY_FILE`,
  `FlushFileBuffers`, `FILE_ID_INFO` (the volume serial and file index),
  and `LockFileEx` (`LOCKFILE_EXCLUSIVE_LOCK`, `LOCKFILE_FAIL_IMMEDIATELY`,
  the release at handle close or process end), as the architecture quotes
  them; [questions](../spec-questions.md) Q56.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-fs-scope/src/lib.rs:192` | `pub use windows::{` | the held root and its operations |
| `crates/vibra-fs-scope/src/lib.rs:438` | `pub fn replace_contents` | the truncate-and-write step the publisher no longer uses for a document |
| `crates/vibra-fs-scope/src/lib.rs:408` | `pub fn links` | the link count the caller checks |
| `crates/vibra-fs-scope/src/windows.rs:293` | `pub fn open_for_replace` | the destination is opened first for its real names and link count |
| `crates/vibra-fs-scope/src/windows.rs:331` | `pub fn open_parent` | the held directory a reserved file is created in |
| `crates/vibra-fs-scope/src/windows.rs:442` | `pub fn create_new` | exclusive creation relative to the held directory |
| `crates/vibra-fs-scope/src/name.rs:64` | `pub fn check_name` | every name of a request |
| `crates/vibra-fs-scope/tests/it/attacks.rs:1` | `//!` | the model of an attack row on a real filesystem |

Proposed: `ScopedFile::flush`, `ScopedFile::rename_into(parent, leaf,
mode)` with `RenameMode::{Replace, NoReplace}`, `ScopedFile::lock(mode)`,
`ScopedFile::is_still(parent, leaf)`, `ScopedParent::remove_file(leaf)`,
`ScopedParent::create_directory(leaf)`, `ScopedParent::flush()`,
`ScopedParent::preflight(leaf)`, `vibra_fs_scope::supported()`; on every
other platform each is `ScopeError::Unsupported` until step 06.

## Files owned

- `crates/vibra-fs-scope/src/lib.rs`
- `crates/vibra-fs-scope/src/windows.rs`
- `crates/vibra-fs-scope/src/other.rs`
- `crates/vibra-fs-scope/tests/it/main.rs`
- `crates/vibra-fs-scope/tests/it/publish.rs`

## Ordered tasks

1. `ScopedFile::flush`: `FlushFileBuffers` on the handle. Invariant: the
   data and the file's own metadata are written to the disk when it
   returns; nothing is said of the directory.
2. `ScopedFile::rename_into(self, parent, leaf, mode)`:
   `SetFileInformationByHandle` with `FileRenameInfoEx`, `RootDirectory`
   the held directory of `parent`, `FileName` the one name `leaf` after
   `check_name`, flags `FILE_RENAME_POSIX_SEMANTICS` and, for `Replace`,
   `FILE_RENAME_REPLACE_IF_EXISTS`; for `NoReplace` the flag is absent and
   an existing `leaf` fails the call, answered `AlreadyExists`, so a created
   document never overwrites an arrival (whether the check and the rename
   are one operation is unverified against the documentation; the crate's
   documentation says so). The handle stays open, so the caller asks
   `is_still(parent, leaf)` afterwards whether the destination names the
   object it staged; on Windows the rename is by handle, so the answer is
   always true, and the check is made all the same, one code path for the
   three platforms (Q47). Invariant: the request
   names one component relative to a held handle; no path is joined; a
   `NoReplace` rename is never a check followed by a `Replace` rename.
3. `ScopedParent::remove_file(leaf)`: open `leaf` relative to the held
   directory with `DELETE` access and no reparse following, require a
   regular file, then `FileDispositionInfoEx` with
   `FILE_DISPOSITION_DELETE | FILE_DISPOSITION_POSIX_SEMANTICS`.
   Invariant: a link, a directory, or another kind is refused and nothing
   is removed.
4. `ScopedParent::create_directory(leaf)`: `NtCreateFile` with
   `FILE_CREATE | FILE_DIRECTORY_FILE` relative to the held directory;
   an existing entry under any alias is `AlreadyExists`. `ScopedParent::flush`
   returns `Ok(())` and its documentation says that Windows documents no
   call that flushes a directory's entries, which the architecture records
   as the NTFS assumption. Invariant: nothing is created and then removed.
5. `ScopedFile::lock(mode)`: `LockFileEx` on one byte of the opened file
   (offset 0, length 1, which may lie past the end of an empty file),
   `LOCKFILE_EXCLUSIVE_LOCK` for `Exclusive` and none for `Shared`, always
   `LOCKFILE_FAIL_IMMEDIATELY`; `ERROR_LOCK_VIOLATION` is `Busy`. The lock
   ends with the handle or the process, as the page documents; the crate
   never unlocks explicitly except by closing; the handle is opened without
   inheritance, so a child process never holds it. `ScopedFile::is_still
   (parent, leaf)`: `FILE_ID_INFO` of the handle against that of `leaf`
   opened afresh through `parent` without following a reparse point, equal
   volume serial and file index, a regular file with one link. Invariant: a
   shared lock beside a shared lock succeeds; beside an exclusive one, or an
   exclusive beside anything, is `Busy` at once; a handle whose name was
   replaced answers `false`.
6. `ScopedParent::preflight(leaf)`: opens `leaf` without following a
   reparse point when it exists and refuses, typed, a directory
   (`NotAFile`), a link (`DeniedReparse`), a link count above one
   (`Denied`), an entry on another volume than the root (`DeniedReparse`),
   and the read-only attribute (`ReadOnly`); an absent leaf passes.
   Invariant: the preflight creates and changes nothing.
7. `supported()`: `true` on Windows; `other.rs` answers `false`.
8. The crate documentation: the publish sequence as its callers use it
   (open the destination for its real names and link count, preflight,
   open the parent, create the reserved file, write, flush, rename over or
   into, flush the directory; create a directory outermost first and flush
   its parent; remove a reserved file or a destination; lock a
   coordination file and check its identity), what holds by construction,
   what the platform documents, and what the release assumes, in the
   architecture's words, the platform table of the architecture with the
   Windows column filled, and the sentence that the crate decides no name
   and no policy.
9. `other.rs`: the functions return `Unsupported`, with the signatures
   step 06 implements.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| the destination's name never refers to a partial document | a failure before the write; after a partial write; after the flush and before the rename; against: after the rename (the new bytes) |
| a created document replaces nothing | a `NoReplace` rename into an absent name; against: into a name that exists (`AlreadyExists`, the existing file untouched) |
| the lock dies with its holder and is the object it names | two shared holders; a handle still its name's object; against: an exclusive beside a shared (busy at once); a holder killed (the next holder proceeds); a name replaced after the open (`is_still` false) |
| the preflight refuses what is known to fail | an absent leaf, a plain file; against: a directory, a link, two hard links, the read-only attribute |
| the rename is relative to the held directory | the plain destination; against: a link in the directory's place; an alias of the leaf; a destination with two names |
| nothing is created and then removed | a directory created once; against: a directory that exists, under any alias |

## Test matrix

Host tests on Windows in `tests/it/publish.rs`; on another platform each
row prints `NOT RUN: no scoped directory adapter` until step 06 lands and
then runs. `D` is a temporary directory holding `src/app/main.vib` with
known bytes.

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| publish replaces | positive | create `.main.vib.vibra-publish` in `src/app`, write new bytes, flush, rename over `main.vib`, then `is_still(parent, "main.vib")` on the kept handle | `main.vib` holds the new bytes; `is_still` answers `true`; no reserved file remains; the directory listing has the one entry it had | 05: the publication |
| publish creates | positive | the same with no `main.vib` present | `main.vib` exists with the bytes | 05: a created document; Q7b |
| `ATK-publish-failure-before-rename` | negative | a hook fails the write after half the bytes, and separately fails the flush | `main.vib` holds the old bytes; the reserved file holds a prefix or all of the new bytes; nothing else changed | 05: "An interrupted application is never reported as applied" |
| `ATK-publish-reader-keeps-old-bytes` | positive | a second handle holds `main.vib` open for reading across the publish | that handle reads the old bytes to its end; a new open of `main.vib` reads the new bytes | the architecture's quote of `FILE_RENAME_POSIX_SEMANTICS`: "Existing handles to the replaced file continue to be valid… Any subsequent opens of the target name will open the renamed file" |
| `ATK-publish-read-only-destination` | negative | `main.vib` has the read-only attribute | the rename fails with `ScopeError::Io`; `main.vib` is unchanged; the caller's test shows the reserved file removed | the architecture's platform table: a read-only target fails even with replace |
| `ATK-publish-rename-no-replace` | negative | `rename_into(…, NoReplace)` of a reserved file into `new.vib` while `new.vib` is absent, then while a file of that name exists | the first creates `new.vib`; the second is `AlreadyExists`, the existing file and the reserved file unchanged; a hook that implements `NoReplace` as a check followed by a `Replace` rename fails the test | Q54: "a created document's rename replaces nothing"; `FILE_RENAME_INFO`: `ReplaceIfExists` |
| `ATK-publish-lock-identity` | negative | a handle locked on `.vibra-lock`; a hook replaces the name by another file | `is_still` answers `false`; with the name untouched it answers `true`; a link or a directory in the name's place answers `false` | Q56: "the holder checks that the name still names the object it locked" |
| `ATK-publish-symlink-refused` | negative | `src/app` replaced by a symbolic link to a directory outside `D` | `open_parent` is `DeniedReparse`; nothing is created anywhere | 03 rule 1: "without following symbolic links, junctions, or other reparse points" |
| `ATK-publish-alias-refused` | negative | the request names `MAIN~1.VIB` or `Main.vib` while the real name is `main.vib` | the real names differ from the request and the caller refuses before creating | 03 rule 2: "A different-case or short-name alias MUST NOT satisfy a name test the real name fails" |
| `ATK-publish-hard-link-refused` | negative | `main.vib` has a second hard link elsewhere in `D` | `open_for_replace` reports `links() == 2`; the caller refuses before creating; both names unchanged | 03: "Replacing it MUST be refused with `denied` when the platform reports a link count above one" |
| reserved name exists | negative | a leftover `.main.vib.vibra-publish` is present | `create_for_publish` is `AlreadyExists`; after `remove_file` of the leftover the sequence completes | architecture, section 3, "The write path" item 8 |
| `ATK-publish-rename-needs-publish-creation` | negative | `rename_into` of a file made by `create_new`, by `open_read`, and by `open_for_replace` | `renamable()` is false and each rename is `Denied` before any call; the directory is unchanged; against: a file made by `create_for_publish` is renamable and its rename succeeds | 03 rule 4: least authority of a created handle; architecture, section 3, "The write path" item 8 |
| `ATK-publish-remove-follows-no-link` | negative | `.main.vib.vibra-publish` is a symbolic link to a file outside `D`; separately a directory | `remove_file` is `DeniedReparse`, then `NotAFile`; the outside file, the link, and the directory are unchanged | 03 rule 1; 03 rule 4: "Never truncate or create before authorization" |
| `ATK-publish-directory-created-once` | positive | `create_directory("deep")` in `src/app`, then again, then with `Deep` present | created; `AlreadyExists`; `AlreadyExists` | 03 rule 4: "an existing entry, under any alias, is not replaced" |
| rename into another directory refused | negative | `rename_into` given a `leaf` containing `\` or `..` | `DeniedName`; nothing moved | 03 rule 3: the name profile |
| directory flush | positive | `ScopedParent::flush` after a rename | `Ok(())`; the documentation states what it promises on Windows | the architecture's platform table |
| `ATK-publish-lock-shared-exclusive` | positive | two handles of one empty file in `D`: `lock(Shared)` on both; then `lock(Exclusive)` on a third; then a child process holding `Exclusive` is killed and the parent locks; then a child process spawned by a holder outlives it | both shared succeed; the exclusive is `Busy` at once; after the child dies the parent's exclusive succeeds without any file removed; the spawned child holds no handle on the file, so a writer that follows the holder's death locks at once | `LockFileEx`: "requests an exclusive lock. Otherwise, it requests a shared lock"; "returns immediately if it is unable to acquire the requested lock"; "If a process terminates with a portion of a file locked … the locks are unlocked by the operating system"; Q56: the handle is not inherited |
| `ATK-publish-preflight-refusals` | negative | `preflight("main.vib")` with the leaf a directory, a symbolic link, a file with two hard links, a file with the read-only attribute, and absent | `NotAFile`, `DeniedReparse`, `Denied`, `ReadOnly`, `Ok`; nothing created or changed | the architecture, section 3: the preflight; the platform table's read-only row |
| capability | positive | `vibra_fs_scope::supported()` on Windows | `true`; a `cfg!(windows)` in a test of the crate fails the architecture scan of step 06 | Q54 |

## Diagnostics and schema changes

None: the crate reports `ScopeError`; the engine maps it in step 19.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-fs-scope -p vibra-host -p vibra-workspace -p vibra-cli --all-features -- --nocapture
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0; on Windows no row prints `NOT RUN`. The M2 driver tests
of `vibra-host` pass unchanged: nothing the drivers call changes.

## Stays unavailable

Everything observable: no command uses the primitive until step 19. Linux
and macOS until step 06.

## Excluded

A rename across directories; any name or policy decision, which stays with
the caller; the POSIX adapter (06).

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed, and the report says how.
- [ ] The report quotes what holds by construction, what Windows documents,
      and what the release assumes, and the Windows column of the platform
      table, from the crate documentation; states that the rename names one
      component relative to a held handle and that `NoReplace` is one call;
      and quotes the `LockFileEx` flags used.
- [ ] The validation commands exit 0.
