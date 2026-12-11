# Step 19: edit-apply

Kind: vertical. `--write`: the publisher. A command given `--write` does
everything inside one exclusive hold over its whole package set: the
capture, the plan on the staged tree, the rendering of the applied result
into the bounded sink, the expected revision, the pin on the pre-state and
on the result, the destination rule and the preflight, the replay of every
observation the captures recorded against the live tree, the staging of
every document under its reserved name, and the moves in path order, each
move followed by the identity check of its destination and by its
directory's flush. A reader holds every package of its set shared until its
capture is complete, so no vibra command reads between two moves. The
result is true: `written` per document once its move returned, `durable`
once its flush returned, `applied` when every document is written, and when
a move or a flush fails after another move succeeded exactly which
documents were written and durable and the revision of the tree as it is.
`--expect-revision` and `--expect-approval` on every writer; `fmt --write`,
`lint --write`, and `approve --write` go through the same path; a read-only
command writes nothing. On the three platforms.
Depends on: 05, 06, 17.
Crates: `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`.

## Prerequisites

- Read: [05 Transactional edit plans](../../../../spec/05-tooling.md#transactional-edit-plans)
  as the batch leaves it ("Applying a plan", "Coordination",
  "Publication"); [05 Formatting](../../../../spec/05-tooling.md#formatting)
  (the syntax-only destination, the pinned project file); [03 Filesystem policies](../../../../spec/03-effects.md#filesystem-policies)
  rules 1 to 6; [07 Runtime and tool failures](../../../../spec/07-diagnostics-and-conformance.md#runtime-and-tool-failures)
  (`@tool.stalePlan`, `@tool.actionDenied`, `@module.ioError`,
  `@project.ioError`); [07 Availability, discovery and resolution](../../../../spec/07-diagnostics-and-conformance.md#availability-discovery-and-resolution)
  (`@project.busy`, `@project.staleApproval`);
  [architecture](../architecture.md) "The principle" (the threat model),
  section 3 whole (coordination, the write path, durability, the stated
  limit, directories, confinement, the platform differences), rows I6 to
  I11, I13, I17, I26, I30, I31, "The theories";
  [M2 architecture](../../m2/architecture.md#the-host) "The order of a
  mutating call"; [questions](../spec-questions.md) Q10, Q12 to Q17, Q28,
  Q40, Q45, Q47, Q50 to Q52, Q54, Q56, Q58, Q61, Q63.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-fs-scope/src/lib.rs:363` | `pub use windows::{` | the held root and its operations; the same names from `posix` after step 06 |
| `crates/vibra-fs-scope/src/windows.rs:293` | `pub fn open_for_replace` | a destination's real names, link count, and bytes before the move |
| `crates/vibra-fs-scope/src/windows.rs:442` | `pub fn create_new` | the coordination file, created exclusively with no delete access |
| `crates/vibra-fs-scope/src/windows.rs:451` | `pub fn create_for_publish` | every reserved file, created exclusively with the delete access a rename by handle needs; a file made any other way is not renamable |
| `crates/vibra-fs-scope/src/windows.rs:331` | `pub fn open_parent` | the held directory of each destination |
| `crates/vibra-fs-scope/src/lib.rs:596` | `pub fn read_at_most` | the bytes read through a destination's handle for the replayed observations |
| `crates/vibra-fs-scope/src/lib.rs:572` | `pub fn real_names` | the real-name check |
| `crates/vibra-workspace/src/discovery.rs:169` | `let bytes = tree.read(&marker)` | where a package's `project.vibon` is read: inside the hold the seam of step 02 takes around discovery |
| `crates/vibra-workspace/src/dependencies.rs:376` | `self.tree.read(&marker)` | where a `@path` dependency's project file is read: the set grows here and the acquisition loop restarts |
| `crates/vibra-workspace/src/format_plan.rs:323` | `pub fn write` | the current writer of `fmt --write`, outside the scoped adapter, replaced by the publisher |
| `crates/vibra-workspace/src/format_plan.rs:77` | `pub fn capture_holding` | where a command takes its snapshot and receives the hold; a writer asks for `Mode::Exclusive` and keeps the hold until its last move |
| `crates/vibra-cli/src/render.rs:471` | `pub fn emit` | the counting sink; `fits` of step 02 renders the applied result before the first move |
| `crates/vibra-host/src/system/fs.rs:1` | `//! The directory driver: `@host.fs.directory` over the file-scope adapter of` | the model of a confined writer over the adapter |

From steps 05 and 06: `flush`, `rename_into` with `Replace` and
`NoReplace` (the handle kept), `remove_file`, `create_directory`, `lock`,
`is_still` (of the lock, and of the staged handle against the destination
after a rename), `preflight`, `ScopedParent::flush`; from 11: `EditPlan`
with `documents[].{written, durable}`; from 17: `edit::operations::plan`,
`edit::staged::StagedTree` with its observations; from 14:
`approval::{voided, state, pin::{admit, admit_result}}`; from 02: the
stubs `edit::apply::{apply, publish_source, publish_approval}`,
`coordination::{acquire, release}`, the acquisition loop of
`snapshot.rs::capture`, which returns the `Hold`, and
`vibra-cli::edit::write`. Proposed: their bodies, `Applied`,
`Expectations`, `COORDINATION`, `WAIT`, `ROUNDS`, `REASON_LIMIT`, `Mode`,
`reserved_name`, `coordination::Hold`.

## Files owned

- `crates/vibra-workspace/src/edit/coordination.rs`
- `crates/vibra-workspace/src/edit/apply.rs`
- `crates/vibra-workspace/src/format_plan.rs`
- `crates/vibra-workspace/tests/it/coordination.rs`
- `crates/vibra-workspace/tests/it/edit_apply.rs`
- `crates/vibra-cli/src/edit/write.rs`
- `crates/vibra-cli/src/fmt.rs`
- `crates/vibra-cli/tests/it/edit_apply.rs`
- `crates/vibra-cli/tests/it/read_only.rs`
- `crates/vibra-schema/schemas/v2/payloads/edit.json`
- `crates/vibra-schema/schemas/v2/payloads/fmt.json`
- `crates/vibra-conformance/tests/it/engine_writes.rs`

## Ordered tasks

1. `coordination`: `COORDINATION` is `.vibra-lock` beside a package's
   `project.vibon`. `acquire(root, packages, mode)`: for each package in
   the byte order of its real root path, open the file by its exact
   confined name through the held root, following no link; a file that is
   no regular file with one link is `@project.ioError` at the file; take
   the lock (`lock(Shared)` or `lock(Exclusive)`, non-blocking, up to
   twenty tries at 100 ms); after acquiring, `is_still` must say the name
   still refers to the locked object, else close and retry the package;
   a writer creates an absent file exclusively and, when another writer
   created it first (`AlreadyExists`), opens the winner's file; a reader
   takes no lock on an absent file and remembers the absence. `Busy` on
   any package releases every lock taken and is `@project.busy`,
   `@command.operationalFailure`, `workspaceRevision: null` for a reader
   and `applied: false` for a writer. `release(hold)`: closes every handle;
   for a reader, when a remembered absence has become a file, answers
   `Retry` and the capture is discarded and begun again, at most three
   times, then `Busy`. The seam of step 02 runs the loop in `capture`:
   acquire the known set (the invoked root), discover, and when discovery
   names a package not held (a `@path` dependency, or a package a staged
   project edit adds), release everything and acquire the larger set, at
   most `ROUNDS` times, then `Busy`. The hold has one owner: `capture`
   returns the `Hold` beside the snapshot and never releases it after its
   last read; a reading command releases it when its capture is complete,
   the staged capture of a preview included; `run` and `test` release it
   before the program or the first test item starts; `apply` and
   `write_approval` own it from the capture through the last move and
   release it after the last flush or at their refusal. A syntax-only path
   (task 5) is held through its own package, the nearest `project.vibon`
   above it, which must be in the set. Invariant: a reader creates no file;
   no lock is acquired after one is released within one command; nothing is
   held while a user's program runs; the lock is the operating system's and
   no code of the engine removes a coordination file; the handle is not
   inheritable.
2. `apply(workspace, operations, expectations)`, the write path, inside one
   exclusive hold of the set, in this order and stopping at the first
   refusal with nothing written: the holds of task 1 (`Busy`); the capture
   and the plan computed on it by `edit::operations::plan` of step 17
   (a syntax rejection or an invalid plan is answered as the preview
   answers it); the largest result the write can end with rendered into
   the counting sink (`render::fits` of the interrupted envelope: the plan
   with every document's `written` and `durable` bits, `resultingRevision`
   a digest, and one `@module.ioError` or `@project.ioError` whose location
   is the plan's longest document path and whose reason is cut to
   `REASON_LIMIT`, 1,024 bytes; the applied envelope never exceeds it), an
   oversized one being `Exhausted` (the exhausted envelope with
   `applied: false`), the one place the exhausted envelope is emitted by a
   writer, never after a move; `expectations.revision` against the
   capture's revision, else `Stale` with `@tool.stalePlan`; the pin
   admitted on the pre-state (`pin::admit`) and the staged result's
   approval states admitted (`pin::admit_result`), `Denied` with
   `@project.staleApproval` or `@tool.actionDenied` related to every cause;
   a plan with `complete: false` under a pin `Denied` related to the capture
   fault; every destination a module or a project file of a local unit of
   the captured snapshot, a module to create under one of its roots, or a
   syntax-only file (`publish_source`), reached from the root one real name
   at a time with `real_names` equal to the plan's path components;
   `preflight` of every destination, a refusal being `Failed` with
   `@module.ioError` at offset 0 of the module or `@project.ioError` for a
   project file, with the cause; every observation of the pre-state capture
   and of the staged capture replayed against the live tree (the digest of
   each file read, the approval documents included, each listing as the
   base answered it, a listing the overlay extends recorded as the base
   listing, each kind, each absence; those the overlay answered whole
   skipped), a difference being `Stale`; each destination's bytes
   read through the handle against the plan's document revision and each
   edit's fingerprint, else `Stale`; then the staging and the moves of task
   3; then the holds released. Invariant: nothing is created but directories
   the plan needs, the reserved files, and a coordination file; nothing
   removed but a reserved file and a destination the plan removes; nothing
   renamed but a reserved file over or into its destination; no set of
   paths is compared, only observations.
3. The staging and the moves: directories a created module needs,
   exclusively, outermost first, each parent flushed, a directory that
   already exists under the exact confined name reused (opened through the
   held root, its real name checked) and only the missing components
   created, so a write that died after creating `deep/` is completed by the
   same command (Q48, Q52); for every destination with new content the
   reserved file `.<leaf>.vibra-publish` in its directory, created
   exclusively, written, flushed, and kept open, with a leftover from a
   dead writer removed through the held directory and created once more; a
   failure of a write or a flush here removes the reserved files and is
   `Failed`, nothing written. Then the moves in path order: `rename_into`
   with `Replace` over a `@changed` destination, with `NoReplace` into a
   `@created` destination (an arrival after the preflight is `AlreadyExists`
   and fails the move, never an overwrite), `remove_file` of a `@removed`
   destination; a document's `written` set once its move returned; after a
   rename, `is_still(parent, leaf)` of the kept handle against the
   destination, which must say the destination names the staged object;
   then that directory's flush, before the next move, and `durable` set
   once it returned. Every document written and durable: `Applied` with
   `resultingRevision` the staged snapshot's revision. A move that fails:
   the write stops; `Interrupted` with the plan whose `documents[].written`
   says which documents were written, `resultingRevision` computed by
   capturing the tree as it is under the hold, and `@module.ioError` or
   `@project.ioError` related to the failed document and the system's
   reason; the CLI answers `@command.operationalFailure`, `applied: false`,
   and the human format says the report describes the plan and not the
   tree. A flush that fails after a move: the write stops; `Interrupted`
   with the moved document `written: true, durable: false`, the documents
   before it durable, the diagnostic related to the directory,
   `resultingRevision` the staged snapshot's when every document is written
   and the captured tree's otherwise, `applied` derived from `written`, and
   the human format saying the entry's durability is not established. A
   destination that does not name the staged object: `written: true`, the
   directory flushed, the write stopped, `Interrupted` with a typed
   `@module.ioError` or `@project.ioError` related to the document ("the
   destination does not hold the staged document"), `resultingRevision`
   from the tree as it is, and the plan's `postconditions` and `voids`
   emptied, `resultingDiagnostics` that capture's, `complete: false`
   (Q47). Invariant: `written` is reported once the move returned and
   `durable` once the flush returned, never the one for the other; the
   identity check runs on every platform; no move is retried and none
   undone; after the first move the exhausted envelope is never emitted.
4. The approval destination: `apply` admits, for `write_approval` of step
   20 alone, a one-document plan whose destination is
   `approvals/<target>.vibon`, the path derived from the target's name
   alone, through every item of task 2 (the capture under the hold, the
   render of the worst result, `expectations.revision`, the pin on the
   pre-state and on the result, the replay of every observation, the
   approval documents included) and the same staging and move, creating
   `approvals/` when absent (Q7b); `publish_approval` is that destination
   arm and no separate path.
5. `fmt --write` goes through `apply` with a one-document format plan,
   whose destination is a module, a project file, or a syntax-only file
   (Q63) whose package, the nearest `project.vibon` above it, is in the
   set, else invalid input; whether the write voids an approval is decided
   by the pinned set alone, so a formatted `project.vibon` voids and a
   standalone `.vibon` does not, and the pin's pre-state admission runs for
   both; `format_plan::write` is removed; `vibra-cli::fmt` reads the
   `Applied` outcome and the `fmt` payload gains `voids` (Q61) and
   `durable` beside its `written` and `path`, the one commit indicator and
   the one durability statement of Q47 for its one document.
   `vibra-cli::edit::write`: `--write` runs `apply`, whose plan is computed
   inside the hold; the result follows the matrix of Q50, with `applied`
   derived from `documents[].written` and `resultingRevision`; the
   exhausted form keeps them (Q28); `lint --write` of step 34 uses the same
   module.
6. `engine_writes.rs`: every call in `vibra-workspace/src` that creates,
   writes, renames, locks, or removes a file or a directory is in
   `edit/coordination.rs` or `edit/apply.rs`; the test reads the sources.
7. `read_only.rs`: a recursive listing and every file's bytes of a tree
   before and after `check`, `query`, `eval`, `test`, `reference`, `fmt`
   (preview), every `edit` preview, and `approve` (preview), with a leftover
   reserved file present, with and without a coordination file; equal.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| no vibra command reads between two moves | a reader suspended across a whole write over two packages; a writer that starts during a capture; a dependency-root command during a parent's write; a dependency-root writer during the parent's hold; against: a hook that releases a package before the capture ends (the reader hashes old A with new B and the test fails) |
| every observation is replayed | an edited document; an unedited imported module; the project file; an approval; a path the staged capture found absent; a file only the staged capture read; against: a plan that adds a dependency on an unchanged tree (applies) |
| exactly one writer commits | two writers from one revision, in sequence; against: a second writer while the hold is held (busy) |
| a destination's name never refers to a partial document, and the result is true | one document; several documents; a created and a removed document; a move that fails after another succeeded, in another directory and in the same one; a directory flush that fails, after the last move and after an earlier one; a destination exchanged for the staged object at the seam; a kill between two moves; against: a hook that reports `written` before the move returned; one that folds a flush failure into `written`; one that skips the identity check |
| the bound covers the worst result | a plan at the size boundary whose second move fails; against: a hook that checks the applied envelope alone (the exhausted fallback after a move, and the test fails) |
| the pin decides, before and after | an unpinned edit that voids an approval (applied, reported); against: the same edit pinned (refused); a missing pin; a stale pin; a pin of another target; a stale pin on a syntax-only `fmt` |
| no write without its report | a direct write; against: a report that does not fit (nothing written) |
| the result is honest | a written plan with warnings (`@command.ok`); against: a written plan with errors (`@command.diagnostics`, `applied: true`) |
| the lock is the object it names | the same file locked twice; against: the file replaced after it was opened (retried); a link or a directory in its place (refused); a child process holding a handle (not inherited) |

## Test matrix

Host tests on the three platforms; a row whose object the platform cannot
make prints `NOT RUN` with the reason. `P` is the plan of
`V2-TOOL-edit-replace-body` applied to a temporary copy of its tree; `S` is
the plan of `V2-TOOL-edit-plan-signature-and-calls`; `D` is a copy whose
root project has the `@path` dependency `gate-pure`. A "hook" is a test
seam of the engine; a "kill" ends the process at the named point.

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| apply one document | positive | `P --write` | the file holds the new bytes; `applied: true`; `documents[0].written: true` and `durable: true`; `resultingRevision` is the new tree's revision; no reserved file remains; the directory listing is as before but for the coordination file | 05: "a destination is then replaced by one rename of its reserved file" |
| `ATK-edit-apply-several-documents` | positive | `S --write` | both documents hold their new bytes, moved in path order; `applied: true`; every `written: true` and `durable: true`; `resultingRevision` is the new tree's | Q15 |
| `ATK-edit-apply-written-per-document` | positive | `S` as a preview, then `S --write`, then `S --write` with a hook that fails the second move | the preview's documents each `written: false, durable: false`; the write's each `written: true, durable: true` with `applied: true`; under the hook the first `written: true, durable: true`, the second `written: false, durable: false`, `applied: false` | Q47: "one common indicator of what was committed, per document" |
| `ATK-edit-apply-move-failed-after-another` | negative | `S --write`, its two documents in two directories, with a hook that makes the second destination's move fail after the first succeeded (the read-only attribute on Windows; `EACCES` through the seam elsewhere) | `@command.operationalFailure`, exit 3, status `unknown`, `@module.ioError` related to the second path and the reason; `documents[0].written: true, durable: true`, `documents[1].written: false`, `applied: false`; `resultingRevision` equals the revision a following `check` names for the tree as it is and differs from the plan's staged revision; the human format says the report describes the plan; nothing is retried or undone | Q47: "the result says exactly which documents were written and which were not" |
| `ATK-edit-apply-second-move-same-directory-failed` | negative | a two-document plan over `src/app/a.vib` and `src/app/b.vib`, one directory, with a hook that fails the second move | the first document is `written: true, durable: true`, since its directory was flushed before the second move; the second `written: false`; `applied: false`; `@command.operationalFailure`; the directory holds new `a.vib`, old `b.vib`, and no reserved file for `a.vib`; a hook that batches the directory's flush after both moves leaves the first `durable: false` and the test fails | Q47: "each move is followed by its directory's flush before the next move" |
| `ATK-edit-apply-directory-flush-failed` | negative | `P --write` with a hook that fails the directory flush after the one move; `S --write` with the flush after the first move failing; `fmt src/app/main.vib --write` and `approve @gate --write` with the flush after their one move failing | `@command.operationalFailure`, exit 3, with `@module.ioError` (or `@project.ioError` for the approval) related to the directory; the moved document holds the new bytes and is `written: true, durable: false`; for `P`, `fmt`, and `approve` every document is written, so `applied: true` (the `fmt` and `approve` payloads carry `written: true, durable: false`) and `resultingRevision` is the staged snapshot's; for `S` the second document is `written: false`, `applied: false`, and `resultingRevision` is the captured tree's; the human format says the entry's durability is not established | Q47: "durability is a separate statement"; Q50: the matrix row; architecture, "Durability" |
| `ATK-edit-apply-installed-object-checked` | negative | `P --write` on Linux and macOS with the seam exchanging the reserved name's entry for another regular file between the flush and the rename; on Windows the same row prints `NOT RUN` (the rename is by handle) | the rename succeeds; `is_still` of the kept handle answers `false`; `documents[0].written: true`; `@command.operationalFailure` with `@module.ioError` related to the document, "the destination does not hold the staged document"; `resultingRevision` equals the revision a following `check` names for the tree as it is, not the staged one; `postconditions: []`, `voids: []`, `complete: false`; with the destination exchanged and then overwritten instead, the check answers `true` and the write applies as usual; a hook that skips the check makes the result claim the staged revision and the test fails | Q47: "The installed object"; Q54: the reserved source |
| `ATK-edit-apply-killed-between-moves` | negative | `S --write` killed after the first of two moves | no envelope was issued; the next `check` reads the tree as it is, names its own revision, and reports the diagnostics the mixed tree has; `--expect-revision` of the plan's revision is `@tool.stalePlan`; under an approval that pinned the first document a pinned command is `@project.staleApproval` and an unpinned `check` states it `@stale`; no lock survives | Q15: the stated limit; architecture, "The stated limit" |
| `ATK-edit-apply-order-of-operations` | positive | `S --write` under a hook that records file operations in order | the locks precede the first read; the render of the worst result precedes the first move; every reserved file's create, write, and flush precede the first move; the moves are in path order, each followed by the identity check and by its directory's flush before the next move; the locks are released after the last flush | architecture, "The write path" |
| `ATK-edit-apply-created-module` | positive | the plan of `V2-TOOL-edit-insert-module-nested-directory` with `--write`, where neither `src/app/deep/` nor `src/app/deep.vib` exists | `src/app/deep/` and `src/app/deep/util.vib` exist with the fragment's formatted text; the file was created by a no-replace rename; a following `check` resolves `@app.deep.util` | Q1, Q48, Q52, Q54 |
| `ATK-edit-apply-created-module-directory-exists` | positive | the same plan killed after `src/app/deep/` is created and before the reserved file; then the same command again | the second run reuses the existing `deep/` (one `create_directory` call in the first run, none in the second, under the operation-recording hook), creates `util.vib`, and applies; a hook that creates every directory exclusively makes the second run `AlreadyExists` and the test fails | Q52: "a directory a write created and never filled changes no verdict"; architecture, "The write path" item 8 |
| `ATK-edit-apply-new-sibling-in-merged-listing` | negative | the plan of `V2-TOOL-edit-insert-module-document-created` (`src/app/util.vib` into the existing `src/app/`) with `--write` and a hook that creates `src/app/other.vib` between the capture and the first move | `@tool.stalePlan`, nothing written: the staged capture's listing of `src/app/` was recorded as the base listing and the replay sees the new entry; a hook that skips the merged listing as overlay-answered applies the plan beside the unseen sibling and the test fails | Q51: "a listing the overlay extends is recorded as the base listing" |
| `ATK-output-bound-interrupted-at-boundary` | negative | `S --write` with a hook that makes the applied result render to 1 KiB under the bound and a hook that fails the second move | the interrupted envelope is emitted whole: the plan with `documents[0].written: true`, `documents[1].written: false`, the `@module.ioError` with its path and reason, `resultingRevision`, under 16 MiB; with the render of the worst result replaced by the applied result's, the second-move failure exceeds the bound after a move and the test fails on the exhausted fallback; a reason longer than `REASON_LIMIT` is cut to it | Q58: "the bound covers the worst result"; Q28 |
| `ATK-edit-apply-project-record-restored` | positive | the written result of `V2-TOOL-edit-project-incomplete-capture` (a project record missing a required field), then `edit replace '@"project.vibon"' TEXT --write` with the valid record, then `check` | the first state's `check` answers the capture fault with `workspaceRevision: null`; the write is planned from the marker-only capture, replays the marker's digest, applies with `documents[0].written: true`, `applied: true`, `resultingRevision` the restored tree's revision, `complete: false`, `postconditions: []`, `voids: []`; the following `check` names that revision and states every approval from the restored bytes; the same write with `--expect-revision` of any digest is `@tool.stalePlan`, and with `--expect-approval D` is `@project.staleApproval` before anything else | Q45: "The route back" |
| `ATK-edit-apply-create-no-replace` | negative | the plan of `V2-TOOL-edit-insert-module-document-created` with `--write` and a hook that creates `src/app/util.vib` after the preflight and before the move | the move fails as `AlreadyExists`; the arrival is untouched; the result says the document is not written (`Interrupted` or `Failed` by whether an earlier move succeeded) | Q54: "a name that appeared after the preflight is never overwritten" |
| `ATK-edit-apply-empty-directory-no-collision` | positive | the created-module plan killed after the directory is created and before the reserved file; then `check`; then `insert @app.deep '"…"'` as a module file beside the empty `deep/` | `check` names the old revision with no `@module.fileDirectoryCollision`; the second plan creates `deep.vib` beside the empty directory and applies | Q52: "a directory that holds no captured file is no part of the layout" |
| `ATK-edit-apply-removed-module` | positive | the plan of `V2-TOOL-edit-remove-module-document-removed` with `--write` | the file is gone by one unlink; its directory stays; `documents[0]` is `@removed` and `written: true` | Q49 |
| `ATK-edit-apply-project-file` | positive | the plan of `V2-TOOL-edit-project-effects-insert` with `--write` | `project.vibon` holds the new entry laid out by the source-preserving formatter, comments kept | Q44; 04: "Project tooling preserves comments where it can" |
| `ATK-edit-apply-direct-write-carries-report` | positive | `P --write` with no preview before it | `applied: true` and the plan in the result equals the one a preview of the same operations gives, field for field but `written` | Q58: "the applied result always carries the full report" |
| `ATK-edit-apply-same-revision-different-operations` | positive | two previews from one revision; `--write --expect-revision` of that revision with the second's operations | applies: the option identifies the input, not the operations; the grader of step 40, not the tool, requires the same operations | Q14, Q58 |
| `ATK-edit-apply-expect-revision` | negative | `--expect-revision` of another revision | `@tool.stalePlan`, `applied: false`, bytes unchanged | 05: "A plan that is stale … fails with nothing written" |
| `ATK-edit-apply-stale-document` | negative | the edited module changed by another program between the capture and the first move (a hook) | `@tool.stalePlan`, unchanged | Q51: the replayed digest |
| `ATK-edit-apply-unedited-input-changed` | negative | a module the edited one imports, which the plan does not touch, changed by another program between the capture and the first move | `@tool.stalePlan`, unchanged | Q17, Q51 |
| `ATK-edit-apply-absent-input-appeared` | negative | a file the staged capture found absent (`src/app/util.vib`, which the plan creates; and a `project-lock.vibon`) appears between the capture and the first move | `@tool.stalePlan`, unchanged | 05: the replay of "every absence" |
| `ATK-edit-apply-observations-replayed` | negative | `S --write` under a hook that records the replay | every observation of both captures is replayed (one entry per digest, listing, kind, and absence, the overlay-answered ones excluded); a hook that replaces the replay by a comparison of path sets makes the two rows below fail | Q51 |
| `ATK-edit-apply-dependency-added-applies` | positive | on `D` with `money/` present and undeclared, `edit insert '@"project.vibon".dependencies' '"\"money\": {kind: @path path: \"money\"}"' --write` on an unchanged tree | applies: the staged capture read `money/` and the pre-state did not, which is no conflict | Q51: "nothing compares the pre-state's set with the staged set" |
| `ATK-edit-apply-overlay-input-changed` | negative | the same plan, with `money/src/money/cents.vib` (read only through the staged capture) changed by a hook between the capture and the first move | `@tool.stalePlan`, unchanged | Q51: a byte change in a file only the overlay's capture read |
| `ATK-edit-apply-two-writers-one-revision` | negative | two processes preview from one revision; the first applies; the second applies | the first `applied: true`; the second `@tool.stalePlan`, its documents unchanged by it; the tree holds the first's bytes | Q17: "of two writers planned from one revision exactly one applies" |
| `ATK-coordination-reader-holds-across-capture` | positive | on `D`, a `check` suspended by a hook after it read the root's modules and before it read `gate-pure/`, while a plan that replaces a module of the root and a module of `gate-pure/` runs `--write` in another process; then the check resumes | the writer is `@project.busy` within two seconds and writes nothing, or (with the hook released first) the check names the old revision and the write then applies; in no run does the check hash the old root with the new dependency, since it held both packages from its first read | I30; 05: "reads the tree before a write or the tree after it" |
| `ATK-coordination-dependency-writer-after-validation` | negative | on `D`, a parent-only writer paused by a hook after its capture validated `gate-pure/` and before its first move; `edit replace … --write` invoked on `gate-pure/`'s own directory in another process | the dependency-root writer is `@project.busy`: the parent holds `gate-pure/.vibra-lock` exclusively although it moves no file there; after the parent releases, the second write applies | I30: the whole set, not the packages written |
| `ATK-coordination-discovery-grows-set` | positive | on `D`, `check` under a hook that records lock operations | the root is locked first; discovery names `gate-pure`; both locks are released and the two acquired in byte order of their real root paths; the capture then reads everything under the two locks; a hook that makes discovery name a new package on every round makes the command `@project.busy` after three rounds | Q56: "One order" |
| `ATK-coordination-one-order` | positive | two writers on `D`, one invoked on the root and one on `gate-pure/`, each paused by a hook with one lock taken and then released to acquire the full set | both acquire in the same byte order; neither waits on the other while holding a lock the other wants; one applies and the other is busy or applies after it; the run is repeated with the hook orders swapped | Q56: the resource hierarchy |
| `ATK-coordination-writer-blocked-by-reader` | negative | a second process holds the package shared across its capture (a hook); `P --write` | `@project.busy`, `@command.operationalFailure`, `applied: false`, nothing written; after the reader releases, the same command applies | Q56: "neither waits more than two seconds" |
| `ATK-coordination-reader-blocked-by-writer-busy` | negative | a writer holds the package exclusively between its first move and its last (a hook); `check`, `query`, `fmt` (syntax-only preview) | each `@project.busy` with `workspaceRevision: null` and nothing read beyond the coordination file; after the writer finishes, each reads the new tree | Q56; Q17 |
| `ATK-coordination-first-write-race` | negative | a package with no coordination file; a `check` reads module A, a hook pauses it, `P --write` creates the file and writes, the check resumes and reads B | the check finds the file at its end, discards its capture, retries under the shared lock, and names the new revision; a hook that removes the end check makes the test see old A with new B and fail | Q56: "looks again after its last read" |
| `ATK-coordination-dependency-root` | positive | `check --workspace gate-pure` in one process while the parent's plan that moves a file in `gate-pure/` writes in another | the dependency-root check is busy or sees before or after the write, never between; the parent's writer held `gate-pure/.vibra-lock` | I30: "in every local package of its set" |
| `ATK-coordination-dies-with-process` | positive | a writer killed while holding the exclusive locks after its first move | the next `check` meets no lock: it reads the tree as it is at once; the next writer takes the hold at once and removes the leftover reserved files; no file was removed by hand | Q56: "no lock is ever stale" |
| `ATK-coordination-file-permanent` | positive | `P --write` on a package with no coordination file, then `edit remove` of the package's last extra module, then `check` | the file is created once, is empty, and is never removed; the directory listing shows it after every command | Q56: "permanent once it exists" |
| `ATK-coordination-reader-writes-nothing` | positive | `check`, `query`, `fmt` preview on a package with no coordination file | the listing and every byte unchanged; no coordination file created | I6 |
| `ATK-coordination-fmt-syntax-only-holds` | positive | `fmt notes.vibon` (a syntax-only file of the root) and `fmt gate-pure/notes.vibon` (one of the dependency) on `D`, each under a hook that records lock operations, while a writer writes; then `fmt nested/notes.vibon --write` where `nested/project.vibon` exists and `nested` is no package of the set | the shared hold is taken on the file's own package, the nearest marker above it, before the file is read and released after; each `fmt` result reads before or after the write; the third is `@command.invalidInput`: the file belongs to a package the command does not hold | I30: "syntax-only `fmt` included"; Q56: one lock per file; Q63 |
| `ATK-coordination-run-releases-before-program` | positive | `run @gate` on `D` under a hook that records lock operations and pauses the program at its first effect, while `P --write` is issued in another process | the shared locks of both packages are released after the capture is complete and before the program's first effect; the writer applies while the program is paused; `test` of the whole suite releases likewise before its first item | Q56: "One owner"; I30 |
| `ATK-coordination-lock-identity` | negative | a hook replaces `.vibra-lock` by another file between the open and the lock, then between the lock and the identity check | the holder's `is_still` fails and the package is retried on the new file; with the file removed and nothing in its place, a writer creates it and a reader records an absence | Q56: "the holder checks that the name still names the object it locked" |
| `ATK-coordination-lock-not-regular-refused` | negative | `.vibra-lock` a symbolic link, a directory, and a file with two hard links | each `@project.ioError` at the file before any read; nothing locked | Q56: "a regular file with one link" |
| `ATK-coordination-lock-not-inherited` | positive | a writer spawns a child process while holding its locks (a hook) and the child outlives it | the child holds no handle on the file once it executes; a writer that follows the parent's death acquires at once | Q56: "the handle is not inherited by a child" |
| `ATK-coordination-concurrent-first-creation` | positive | two writers on a package with no coordination file, started together | one creates the file, the other reopens the winner's file; one applies and the other is busy or applies after it; one file exists | Q56: "concurrent first creation reopens the winner's file" |
| `ATK-edit-apply-fingerprint-mismatch` | negative | a plan whose edit fingerprint is altered | refused before any write | Q13 |
| `ATK-edit-apply-pinned-approval-denied` | negative | the plan of `V2-TOOL-edit-replace-test-voids-approval` with `--write --expect-approval <the approval's identity>`; then the plan of `V2-TOOL-edit-subject-test` under the pin | `@tool.actionDenied` related to `tests/math.vib` at offset 0; `@command.diagnostics`; `applied: false`; every byte unchanged; for the second, related to the file at offset 0 and to the selector, the two causes of its `voids` entry in Q9's order | Q10: "a command whose result would void `D` is refused with nothing written"; Q9: one list of causes |
| `ATK-edit-apply-unpinned-approval-voided` | positive | the same plan with `--write` and no pin | `applied: true`; the result's `voids` names the approval with `causes: [{kind: @file subject: "tests/math.vib"}]`; a following `check` states the approval `@stale` with the same cause and raises no diagnostic | Q10, Q61 |
| `ATK-edit-apply-stale-approval-stated` | positive | `P --write` on a tree whose approval is already stale, no pin | applies; the envelope's `approvals` states `@stale` with its causes; no `@project.staleApproval` | Q61: "No diagnostic is raised for a stale approval when no pin was given" |
| `ATK-edit-apply-pin-missing-refused` | negative | `P --write --expect-approval <a digest no approval has>` | `@project.staleApproval` with no location before anything else; nothing written; an empty `voids` admits nothing | Q40: "an empty list of voided approvals is never read as admission" |
| `ATK-edit-apply-pin-stale-refused` | negative | `P --write --expect-approval D` where `D` is stale in the pre-state (a test byte changed by hand) | `@project.staleApproval` related to the file; nothing written | Q40: "be current for the pre-state" |
| `ATK-edit-apply-pin-changed-after-preview` | negative | a preview under current `D`; a hook replaces `D`'s file; `--write --expect-approval D` | the write's own admission refuses `@project.staleApproval`; nothing written | Q40: "again on its staged result" |
| `ATK-edit-apply-incomplete-capture-pinned-refused` | negative | the plan of `V2-TOOL-edit-project-incomplete-capture` with `--write --expect-approval D` | `@tool.actionDenied` related to the capture fault; nothing written; without the pin the same plan applies, its `voids` names the approval with cause `@file project.vibon`, and the next `check` reports the fault | Q45 |
| `ATK-fmt-write-pinned-denied` | negative | `fmt tests/main.vib --write --expect-approval …` under an approval, the module unformatted | `@tool.actionDenied`, unchanged | Q10 |
| `ATK-fmt-write-unpinned-voids` | positive | the same without the pin | written; the `fmt` payload's `written: true` and `voids` names the approval with cause `@file`; `check` states it `@stale` | Q7, Q10, Q61 |
| `ATK-fmt-write-project-file-voids` | negative | `fmt project.vibon --write` on an unformatted project file under a current approval, with the pin and without | with the pin `@tool.actionDenied` with cause `@file project.vibon`, unchanged; without it written with `voids` naming the approval and `check` stating it `@stale` | Q63: "`project.vibon` is a pinned record, so `fmt --write` that changes its bytes voids" |
| `ATK-fmt-write-standalone-vibon` | positive | `fmt notes.vibon --write` on a confined VIBON file that is no project file, under a current approval and with the pin | written through `apply` as a syntax-only destination; `voids: []`; the revision unchanged; the approval current; `fmt dep/x/notes.vibon --write` and `fmt approvals/app.vibon --write` refused | Q63 |
| `V2-TOOL-format-path-dependency-under-dep` | negative | `fmt` of the module of `money`, declared at `dep/money`, whose candidate names nothing | the formatted text and `@name.unknownSymbol`: a captured module, checked with its candidate text | 05 Formatting: "A captured module is formatted with a semantic check of the candidate text"; Q64 |
| `ATK-edit-apply-path-dependency-under-dep` | positive | `edit replace @money.cents.cents.do '"return 200i32"' --write`, `money` declared at `dep/money` | written, the one document that module; the tree after equal byte for byte to the tree before with the body replaced; a file under `dep/` no package holds unchanged | Q64 |
| `ATK-fmt-write-path-dependency-under-dep` | positive | `fmt dep/money/src/money/cents.vib --write`, unformatted, then with an unknown name | written canonical, the tree otherwise equal byte for byte; with the unknown name, not written, `@name.unknownSymbol`, the tree equal | Q64 |
| `ATK-fmt-write-path-dependency-under-dep-syntax-only` | positive | `fmt` of `dep/money/notes.vibon` and `dep/money/approvals/x.vibon`, previewed and with `--write` | planned and written as syntax-only destinations, the tree otherwise equal byte for byte | Q63, Q64 |
| `ATK-fmt-write-under-dep-closed` | negative | `fmt` of `dep/notes.vibon`, `dep/y/notes.vibon`, and a file of an undeclared package under `dep/`, previewed and with `--write`; an edit subject in that package's project file | `@command.invalidInput`, exit 2, the tree equal | Q63, Q64 |
| `ATK-fmt-write-standalone-stale-pin-refused` | negative | `fmt notes.vibon --write --expect-approval D` where `D` is stale in the pre-state | `@project.staleApproval` before anything else; nothing written; the same line without the pin writes | Q63: pre-state admission applies to every command given a pin |
| `ATK-edit-apply-with-resulting-error` | positive | the plan of `V2-TOOL-edit-replace-resulting-error` with `--write` | written; `@command.diagnostics`, exit 1, `applied: true`, `resultingRevision` set, the `@type.mismatch` in `diagnostics`; a following `check` reports it | Q45, Q50 |
| `ATK-edit-apply-with-warning` | positive | the plan of `V2-TOOL-edit-replace-resulting-warning` with `--write` | written; `@command.ok`, the warning in `diagnostics` | Q50 |
| `ATK-publish-failure-injected` | negative | a hook fails the write, then the flush, of a reserved file | each time every destination holds its old bytes, `applied: false`, every `written: false`, `@module.ioError`; no reserved file remains after the command | 05: "a destination's name therefore never refers to a partial document" |
| `ATK-publish-preflight-refused` | negative | a destination that is a directory; a symbolic link; with two hard links; on Windows with the read-only attribute | each refused before any reserved file is created, `@module.ioError` with the cause; nothing changed | Q15: "What is known to make a move fail … is refused before any file is written" |
| `ATK-edit-apply-leftover-reserved-file` | positive | a leftover `.math.vib.vibra-publish` with partial bytes before `P --write`; and `check` with it present | the write removes the leftover, stages, and completes; the destination holds the new bytes; the `check` read nothing from it | Q15: "A reserved file left by a dead writer is disposable" |
| `ATK-edit-apply-symlink-refused` | negative | the target module replaced by a symbolic link to a file outside | refused; the outside file unchanged | 03 rule 1 |
| `ATK-edit-apply-alias-refused` | negative | the module reached by a short-name alias (Windows) or another case (a case-insensitive volume) in the plan's path; `NOT RUN` where the volume has no such alias | refused | 03 rule 2 |
| `ATK-edit-apply-hard-link-refused` | negative | the destination has a second hard link | refused by the preflight before the reserved file is created; both names unchanged | 03: the hard-link limit |
| `ATK-edit-apply-dotdot-refused` | negative | a plan document `../x.vib` | refused before opening | 05: "Escapes through a parent … are rejected" |
| `ATK-edit-apply-vendored-refused` | negative | a plan document under `dep/`, built by a hook | refused before the first move | 05: "no edit reaches a vendored tree" |
| `ATK-edit-apply-destination-not-a-module` | negative | a plan whose document is `approvals/app.vibon`, then `project-lock.vibon`, then `src/app/notes.txt`, then `src/app/.x.vib.vibra-publish`, built by a hook | each refused before the first move: not a module, a module to create, a project file, or a syntax-only `.vib` or `.vibon` file of the captured snapshot's tree | Q17; Q63 |
| `ATK-edit-writers-enumerated` | negative | `engine_writes.rs` given a `query/index.rs` that calls `std::fs::write`, then a `slot.rs` that calls `File::create` | the test reports each | I6, I9 |
| `ATK-edit-apply-no-create-no-remove` | negative | the write path's sources | the only creations are directories a plan needs, the reserved files, and a coordination file; the only removals a reserved file and a destination a plan removes; the only renames a reserved file over or into its destination | 03 rule 4; the architecture, "Confinement" |
| `ATK-read-only-tree-unchanged` | positive | `read_only.rs` over a tree with a leftover reserved file, with and without a coordination file | the recursive listing and every byte equal after `check`, `query`, `eval`, `test`, `reference`, `fmt`, every `edit` preview, and `approve` | 05: "A mutating command previews unless `--write` is given"; Q17 |
| `ATK-output-bound-applied-edit` | negative | `P --write` with a hook that makes the applied result render to 17 MiB | the exhausted envelope with `applied: false` and `limits.reached: ["outputBytes"]`; the file holds the old bytes; no reserved file was created; with the hook removed the same command applies and its envelope carries the full plan | Q28, Q58 |
| `ATK-fmt-write-through-apply` | positive | `fmt src/app/main.vib --write` | written through `apply`; `format_plan::write` no longer exists; `git grep "fs::rename" crates/vibra-workspace/src` prints nothing | I9 |
| three platforms | positive | every row above on Windows, Linux, and macOS in the pull request's checks | each passes or prints `NOT RUN` with a reason the platform table names; a kill row proves the order of operations, not durability across a power loss, and the report says so | Q16, Q54 |
| JSON validates | positive | every envelope | validates | 05 |

## Diagnostics and schema changes

Codes: `@tool.stalePlan`, `@tool.actionDenied` (Q10), `@project.busy`
(Q56), `@project.staleApproval` (under a pin), `@module.ioError` and
`@project.ioError` (a preflight refusal, a staging failure, a move that
failed after another succeeded, a flush that failed after a move, a
destination that does not name the staged object). Schema: the `edit`
payload's `applied` and `resultingRevision` and the plan's
`documents[].written` and `durable` are produced for the first time; the
`fmt` payload gains `voids` and `durable`.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-fs-scope -p vibra-workspace -p vibra-schema -p vibra-cli -p vibra-conformance --all-features -- --nocapture
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
gh pr checks --watch
```

Read: exit 0. Count the `NOT RUN` lines per platform in the checks' logs;
each is one the platform table predicts. Green checks show the order of the
calls and the refusals; they are not evidence of crash durability, which
rests on the platform assumptions of the architecture.

## Stays unavailable

Nothing of this step: `--write` works on the three platforms and over
several documents.

## Excluded

Approval writing (20); the derived operations (30 to 34); MCP.

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed, and the report says how.
- [ ] The report quotes `apply` showing the order: holds over the whole
      set, capture and plan, render of the worst result, expected revision,
      pin before and after, destination rule and preflight, the replay of
      every observation, staging, moves in path order each with its
      identity check and its flush, `written` and `durable` per document,
      release by the owner.
- [ ] `git grep -n "std::fs::" crates/vibra-workspace/src` shows the
      `FileTree` implementation (`tree.rs`) only, and no `fs::rename`,
      `fs::write`, `fs::remove_file`, or `fs::create_dir`.
- [ ] The validation commands exit 0 and the pull request's checks are
      green on the three platforms.
