# Step 19: edit-apply

Kind: vertical. `--write`: the publisher. The applied result is rendered
into the bounded sink first; a plan over one document or several is applied
at a commit point that validates the whole read set under an exclusive hold
on every package it moves a file in (the coordination file's lock, a second
capture, the revision and consulted-set comparison, the preflight, every
destination's bytes through its handle, the pin on the pre-state and on the
result), then published through a journal in a durable order: every
reserved file made durable, the journal published complete, the moves with
their read-back, the journal removed. Every capture holds its packages
shared while it reads, so no vibra command reads between two moves or
through a pending journal; `edit recover` completes one, trusting nothing
it can derive. `--expect-revision` and `--expect-approval` on every writer;
`fmt --write` goes through the same path; a read-only command writes
nothing. On the three platforms.
Depends on: 05, 06, 17.
Crates: `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`.

## Prerequisites

- Read: [05 Transactional edit plans](../../../../spec/05-tooling.md#transactional-edit-plans)
  as the batch leaves it ("Applying a plan", "Coordination",
  "Publication"); [05 Formatting](../../../../spec/05-tooling.md#formatting)
  (the syntax-only destination); [03 Filesystem policies](../../../../spec/03-effects.md#filesystem-policies)
  rules 1 to 6; [07 Runtime and tool failures](../../../../spec/07-diagnostics-and-conformance.md#runtime-and-tool-failures)
  (`@tool.stalePlan`, `@tool.actionDenied`); [07 Availability, discovery and resolution](../../../../spec/07-diagnostics-and-conformance.md#availability-discovery-and-resolution)
  (`@project.pendingPublication`, `@project.busy`, `@project.staleApproval`);
  [architecture](../architecture.md) "The principle" (the threat model),
  section 3 whole (the crash table, the platform differences), rows I6 to
  I11, I13, I17, I26, I30 to I32, "The theories";
  [M2 architecture](../../m2/architecture.md#the-host) "The order of a
  mutating call"; [questions](../spec-questions.md) Q10, Q12 to Q17, Q28,
  Q40, Q45 to Q47, Q50 to Q52, Q54, Q56, Q58, Q61, Q63.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-fs-scope/src/lib.rs:51` | `pub use windows::{ScopedDir, ScopedListing, ScopedParent, close, is_regular_file}` | the held root and its operations; the same names from `posix` after step 06 |
| `crates/vibra-fs-scope/src/windows.rs:228` | `pub fn open_for_replace` | a destination's real names, link count, and bytes before the publish, and the read-back after a move |
| `crates/vibra-fs-scope/src/windows.rs:366` | `pub fn create_new` | the reserved files, the journal's reserved file, and the coordination file, created exclusively |
| `crates/vibra-fs-scope/src/windows.rs:266` | `pub fn open_parent` | the held directory of each destination |
| `crates/vibra-fs-scope/src/lib.rs:225` | `pub fn read_at_most` | the bytes read through a destination's handle |
| `crates/vibra-fs-scope/src/lib.rs:201` | `pub fn real_names` | the real-name check |
| `crates/vibra-workspace/src/discovery.rs:92` | `fs::read(marker)` | where a package's `project.vibon` is read: the shared hold is taken before it, through the seam of step 02 |
| `crates/vibra-workspace/src/dependencies.rs:367` | `fs::read(&marker)` | where a `@path` dependency's project file is read: its package's hold is taken before it |
| `crates/vibra-workspace/src/format_plan.rs:239` | `pub fn write` | the current writer of `fmt --write`, outside the scoped adapter, replaced by the publisher |
| `crates/vibra-workspace/src/format_plan.rs:67` | `pub fn capture` | where a command takes its snapshot; the second capture of the commit point is the same function under the exclusive hold; the journal probe of step 02 runs first in it |
| `crates/vibra-workspace/src/project.rs:568` | `pub fn project_schema` | the model of a document schema, for `@editJournal.v2` |
| `crates/vibra-syntax/src/schema.rs:510` | `pub fn decode` | the typed decoder of the journal |
| `crates/vibra-cli/src/render.rs:313` | `pub fn emit` | the counting sink; `fits` of step 02 renders the applied result before the commit |
| `crates/vibra-host/src/system/fs.rs:1` | `//! The directory driver: `@host.fs.directory` over the file-scope adapter of` | the model of a confined writer over the adapter |

From steps 05 and 06: `flush`, `rename_into`, `remove_file`,
`create_directory`, `lock`, `preflight`, `ScopedParent::flush`; from 11:
`EditPlan`; from 17: `edit::operations::plan`, `edit::staged::StagedTree`
(the completed tree of a recovery under a pin); from 14:
`approval::{voided, state, pin::{admit, admit_result}}`; from 02: the stubs
`edit::apply::{apply, publish_source, publish_approval}`,
`journal::pending`, `coordination::{hold_shared, release}`, and
`vibra-cli::edit::{write,recover}`. Proposed: their bodies, `Applied`,
`Expectations`, `COORDINATION`, `WAIT`, `JOURNAL`, `reserved_name`,
`coordination::hold_exclusive`, `journal::{Journal, Move, Transaction}`,
`recover::recover`.

## Files owned

- `crates/vibra-workspace/src/edit/coordination.rs`
- `crates/vibra-workspace/src/edit/apply.rs`
- `crates/vibra-workspace/src/edit/journal.rs`
- `crates/vibra-workspace/src/edit/recover.rs`
- `crates/vibra-workspace/src/format_plan.rs`
- `crates/vibra-workspace/tests/it/coordination.rs`
- `crates/vibra-workspace/tests/it/edit_apply.rs`
- `crates/vibra-workspace/tests/it/journal.rs`
- `crates/vibra-cli/src/edit/write.rs`
- `crates/vibra-cli/src/edit/recover.rs`
- `crates/vibra-cli/src/fmt.rs`
- `crates/vibra-cli/tests/it/edit_apply.rs`
- `crates/vibra-cli/tests/it/recover.rs`
- `crates/vibra-cli/tests/it/read_only.rs`
- `crates/vibra-schema/schemas/v2/payloads/edit.json`
- `crates/vibra-schema/schemas/v2/payloads/fmt.json`
- `crates/vibra-conformance/tests/it/engine_writes.rs`

## Ordered tasks

1. `coordination`: `COORDINATION` is `.vibra-lock` beside a package's
   `project.vibon`. `hold_shared(root, package)`: when the file exists,
   open it through the held root and take the shared lock (`lock(Shared)`,
   non-blocking, up to twenty tries at 100 ms); when it does not exist,
   take no lock, create nothing, and return a hold that remembers the
   absence. `release(hold)`: when the hold remembered an absence and the
   file exists now, the capture is discarded and begun again, at most
   three times, then `Busy`. The seam of step 02 calls `hold_shared` before
   a package's `project.vibon` is read (the root package in discovery, each
   `@path` dependency as the root's project file names it) and `release`
   after its last input. `hold_exclusive(root, packages)`: for each package
   in path order, create the file when absent (exclusively, through the
   held root) and take the exclusive lock, the same bound; `Busy` releases
   what was taken. `Busy` is `@project.busy`, `@command.operationalFailure`,
   `workspaceRevision: null` for a reader and `applied: false` for a
   writer. Invariant: a reader creates no file; the lock is the operating
   system's and no code of the engine removes a coordination file.
2. `journal::{Journal, Move, Transaction}` with the schema of
   `@editJournal.v2`, its decoder, canonical writer, and `pending(root)`:
   the probe every capture runs first; a journal that exists answers `Some`,
   and the command takes no snapshot and is `@command.operationalFailure`
   with `@project.pendingPublication` at the journal's `format` field,
   `workspaceRevision: null`; a journal that does not decode is the same
   code, related to the fault. No reserved name is stored; `reserved_name`
   derives it. Invariant: the probe opens the one path and reads nothing
   else.
3. `apply(workspace, plan, expectations)`, the commit point, in this order
   and stopping at the first refusal with nothing written: the applied
   result is rendered into the counting sink (`render::fits`) and an
   oversized one is `Exhausted` (the exhausted envelope with `applied:
   false`); `expectations.revision` against the plan's `workspaceRevision`,
   else `Stale` with `@tool.stalePlan`; the root is opened once as a held
   directory; a pending journal is `Pending`; the exclusive holds of every
   package the plan moves a file in, else `Busy`; the workspace is captured
   again under the holds and its revision must equal the plan's and its
   consulted set the staged capture's, the absent paths included, else
   `Stale`; every destination must be a module or a project file of a local
   unit of the second capture's snapshot, a module to create under one of
   its roots, or a syntax-only file (`publish_source`), reached from the
   root one real name at a time with `real_names` equal to the plan's path
   components; `preflight` of every destination, a refusal being `Failed`
   with `@module.ioError` at offset 0 of the module or `@project.ioError`
   for a project file, with the cause; its bytes read through the handle
   must equal the plan's document revision and each edit's fingerprint,
   else `Stale`; the pin is admitted again on the second capture
   (`pin::admit`) and the staged result's approval states are recomputed
   and admitted (`pin::admit_result`), `Denied` with `@project.staleApproval`
   or `@tool.actionDenied` related to the first cause; a plan with
   `complete: false` under a pin is `Denied` related to the capture fault;
   then the publication of task 4; then the holds are released; `Applied`
   with the new revision. Invariant: nothing is created but directories the
   plan needs, the reserved files, the journal, and a coordination file;
   nothing removed but a reserved file, a destination the plan removes, and
   the journal; nothing renamed but a reserved file over its destination
   and the journal's reserved file to its name.
4. The publication, every step durable before the next: directories a
   created module needs, exclusively, outermost first, each parent flushed;
   for every destination with new content the reserved file
   `.<leaf>.vibra-publish` in its directory, created exclusively, written,
   flushed, the directory flushed, with a leftover from an earlier crash
   removed through the held directory and created once more; the journal
   written and flushed under its reserved name at the root, renamed to
   `.vibra-journal.vibon`, the root flushed; the moves in path order, a
   rename over the destination with replace and POSIX semantics or a
   removal, the destination read back through the handle and its digest
   compared with `after`, each directory flushed after its moves; the
   journal removed and the root flushed. A failure of a write or a flush
   before the journal exists removes the reserved files and is `Failed`; a
   move that fails after the journal exists, or whose read-back differs,
   leaves the journal and is `Pending` with `@project.pendingPublication`
   related to the move's path and the reason. Invariant: `applied` is
   reported `true` only after the journal is removed.
5. `publish_approval(root, target, bytes)`: the same publication as an
   `@approval` transaction at `approvals/<target>.vibon`, the path derived
   from the target's name alone, creating `approvals/` when absent (Q7b);
   step 20 calls it.
6. `recover(workspace, write, expectations)`: reads the journal; refuses a
   journal whose paths are not unique or name a reserved name, `dep/`,
   `approvals/` (for a `@source` transaction), the lock, or `..`; decides
   each move's state from the tree by the exact create, replace, and delete
   rules of the architecture, deriving the reserved name, `@data.invalidValue`
   at a move that fits no state; applies the destination rule of the
   transaction's kind. Without `write`, the `edit` payload with the journal
   as a plan (`operations: [{kind: @recover transaction predictedRevision}]`,
   `documents` one per move with `change`, the digests, and the state,
   `applied: false`). With `write`: `--expect-revision` must equal the
   journal's `revision`; the exclusive holds of every package the moves
   touch; with `--expect-approval D`, the completed tree (the pending
   moves' reserved bytes over the tree, a `StagedTree`) is captured and `D`
   admitted on it, else `@project.staleApproval` or `@tool.actionDenied`
   with nothing moved; the pending moves made in path order with the
   read-back; the tree captured after the last move and its revision
   computed; the journal removed and the root flushed; the holds released;
   `applied: true` with `resultingRevision` the computed revision, which
   the human format compares with `predictedRevision`. A move that fails is
   reported with its reason and nothing further changes. Invariant: a
   recovery changes nothing when any move fails verification, and it
   returns no field of the journal as a fact it did not verify.
7. `fmt --write` goes through `apply` with a one-document format plan,
   whose destination is a module, a project file, or a syntax-only file
   (Q63); `format_plan::write` is removed; `vibra-cli::fmt` reads the
   `Applied` outcome and the `fmt` payload gains `voids` (Q61).
   `vibra-cli::edit::write`: `--write` applies after the preview with no
   invalid plan and no syntax rejection; the result follows the matrix of
   Q50, with `applied` and `resultingRevision`; the exhausted form keeps
   both (Q28). `vibra-cli::edit::recover`: the command of task 6;
   `SUPPORTED` flips.
8. `engine_writes.rs`: every call in `vibra-workspace/src` that creates,
   writes, renames, locks, or removes a file or a directory is in
   `edit/coordination.rs`, `edit/apply.rs`, or `edit/recover.rs`; the test
   reads the sources.
9. `read_only.rs`: a recursive listing and every file's bytes of a tree
   before and after `check`, `query`, `eval`, `test`, `reference`, `fmt`
   (preview), every `edit` preview, `approve` (preview), and `edit recover`
   (preview), with a leftover reserved file present, with and without a
   coordination file, and separately with a pending journal present; equal,
   and with the journal every command answers `@project.pendingPublication`.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| no vibra command reads between two moves or through a journal | a reader suspended across a whole commit; a writer that starts during a capture; a dependency-root command during a parent's publication; against: the journal of a dead writer (refused until recovered) |
| the whole read set is validated at the commit point | an edited document; an unedited imported module; the project file; an approval; a path the staged capture found absent; against: none changed |
| exactly one writer commits | two writers from one revision, in sequence; against: a second writer while the hold is held (busy) |
| all or nothing for every vibra command and across a crash | one document; several documents; a created and a removed document; each row of the crash table; against: a journal altered by hand (refused) |
| the pin decides, before and after | an unpinned edit that voids an approval (applied, reported); against: the same edit pinned (refused); a missing pin; a stale pin; a pin of another target |
| no write without its report | a direct write; against: a report that does not fit (nothing written) |
| the result is honest | a written plan with warnings (`@command.ok`); against: a written plan with errors (`@command.diagnostics`, `applied: true`) |

## Test matrix

Host tests on the three platforms; a row whose object the platform cannot
make prints `NOT RUN` with the reason. `P` is the plan of
`V2-TOOL-edit-replace-body` applied to a temporary copy of its tree; `S` is
the plan of `V2-TOOL-edit-plan-signature-and-calls`. A "hook" is a test
seam of the engine; a "kill" ends the process at the named point.

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| apply one document | positive | `P --write` | the file holds the new bytes; `applied: true`; `resultingRevision` is the new tree's revision; no reserved file or journal remains; the directory listing is as before but for the coordination file | 05: "publish every document, or none, as every vibra command observes it" |
| `ATK-edit-apply-several-documents` | positive | `S --write` | both documents hold their new bytes; one journal was written and removed; `resultingRevision` is the new tree's | Q15 |
| `ATK-edit-apply-created-module` | positive | the plan of `V2-TOOL-edit-insert-module-nested-directory` with `--write` | the directory and the file exist with the fragment's formatted text; a following `check` resolves `@app.deep.util` | Q1, Q52 |
| `ATK-edit-apply-removed-module` | positive | the plan of `V2-TOOL-edit-remove-module-document-removed` with `--write` | the file is gone; its directory stays; the journal recorded `@remove` | Q49 |
| `ATK-edit-apply-project-file` | positive | the plan of `V2-TOOL-edit-project-effects-insert` with `--write` | `project.vibon` holds the new entry laid out by the source-preserving formatter, comments kept | Q44; 04: "Project tooling preserves comments where it can" |
| `ATK-edit-apply-direct-write-carries-report` | positive | `P --write` with no preview before it | `applied: true` and the plan in the result equals the one a preview of the same operations gives, field for field | Q58: "the applied result always carries the full report" |
| `ATK-edit-apply-same-revision-different-operations` | positive | two previews from one revision; `--write --expect-revision` of that revision with the second's operations | applies: the option identifies the input, not the operations; the grader of step 40, not the tool, requires the same operations | Q14, Q58 |
| `ATK-edit-apply-expect-revision` | negative | `--expect-revision` of another revision | `@tool.stalePlan`, `applied: false`, bytes unchanged | 05: "A plan that is stale … fails with nothing written" |
| `ATK-edit-apply-stale-document` | negative | the module changed between the first capture and the hold (a hook between them) | `@tool.stalePlan`, unchanged | 05: "verify the workspace revision, every document revision" |
| `ATK-edit-apply-unedited-input-changed` | negative | a module the edited one imports, which the plan does not touch, changed between the first capture and the hold | `@tool.stalePlan`, unchanged | Q17 |
| `ATK-edit-apply-absent-input-appeared` | negative | a file the staged capture found absent (`src/app/util.vib`, which the plan creates; and a `project-lock.vibon`) appears between the first capture and the hold | `@tool.stalePlan`, unchanged | 05: "every input the staged capture consulted, the absence of what it found absent included" |
| `ATK-edit-apply-two-writers-one-revision` | negative | two processes preview from one revision; the first applies; the second applies | the first `applied: true`; the second `@tool.stalePlan`, its documents unchanged by it; the tree holds the first's bytes | Q17: "of two writers planned from one revision exactly one applies" |
| `ATK-coordination-reader-holds-across-capture` | positive | a `check` suspended by a hook after it read module A, while `S --write` runs in another process; then the check resumes | the writer is `@project.busy` within two seconds and writes nothing, or (with the hook released first) the check names the old revision and the write then applies; in no run does the check hash old A with new B | I31; 05: "reads the tree before a publication or the tree after it" |
| `ATK-coordination-writer-blocked-by-reader` | negative | a second process holds the package shared across its capture (a hook); `P --write` | `@project.busy`, `@command.operationalFailure`, `applied: false`, nothing written; after the reader releases, the same command applies | Q56: "neither waits more than two seconds" |
| `ATK-coordination-reader-blocked-by-writer-busy` | negative | a writer holds the package exclusively between its journal and its last move (a hook); `check`, `query`, `fmt` (syntax-only preview) | each `@project.busy` with `workspaceRevision: null` and nothing read beyond the coordination file; after the writer finishes, each reads the new tree | Q56; Q17 |
| `ATK-coordination-first-write-race` | negative | a package with no coordination file; a `check` reads module A, a hook pauses it, `P --write` creates the file and publishes, the check resumes and reads B | the check finds the file at its end, discards its capture, retries under the shared lock, and names the new revision; a hook that removes the end check makes the test see old A with new B and fail | Q56: "looks again after its last read" |
| `ATK-coordination-dependency-root` | positive | `check --workspace gate-pure` in one process while the parent's plan that moves a file in `gate-pure/` publishes in another | the dependency-root check is busy or sees before or after the publication, never between; the parent's writer held `gate-pure/.vibra-lock` | I31: "in the package it was invoked on and in every local package it reads" |
| `ATK-coordination-dies-with-process` | positive | a writer killed while holding the exclusive lock after its journal | the next `check` meets no lock: it answers `@project.pendingPublication` for the journal; `edit recover --write` takes the hold at once; no file was removed by hand | Q56: "no lock is ever stale" |
| `ATK-coordination-file-permanent` | positive | `P --write` on a package with no coordination file, then `edit remove` of the package's last extra module, then `check` | the file is created once, is empty, and is never removed; the directory listing shows it after every command | Q56: "permanent once it exists" |
| `ATK-coordination-reader-writes-nothing` | positive | `check`, `query`, `fmt` preview on a package with no coordination file | the listing and every byte unchanged; no coordination file created | I6 |
| `ATK-coordination-fmt-syntax-only-holds` | positive | `fmt notes.vibon` (a syntax-only file) under a hook that records lock operations, while a writer publishes | the shared hold is taken on the package before the file is read and released after; the `fmt` result reads before or after the publication | I31: "syntax-only `fmt` included" |
| `ATK-edit-apply-fingerprint-mismatch` | negative | a plan whose edit fingerprint is altered | refused before any write | Q13 |
| `ATK-edit-apply-pinned-approval-denied` | negative | the plan of `V2-TOOL-edit-replace-test-voids-approval` with `--write --expect-approval <the approval's identity>` | `@tool.actionDenied` related to `tests/math.vib` at offset 0; `@command.diagnostics`; `applied: false`; every byte unchanged | Q10: "a command whose result would void `D` is refused with nothing written" |
| `ATK-edit-apply-unpinned-approval-voided` | positive | the same plan with `--write` and no pin | `applied: true`; the result's `voids` names the approval; a following `check` states the approval `@stale` with cause `{kind: @file subject: "tests/math.vib"}` and raises no diagnostic | Q10, Q61 |
| `ATK-edit-apply-stale-approval-stated` | positive | `P --write` on a tree whose approval is already stale, no pin | applies; the envelope's `approvals` states `@stale` with its cause; no `@project.staleApproval` | Q61: "No diagnostic is raised for a stale approval when no pin was given" |
| `ATK-edit-apply-pin-missing-refused` | negative | `P --write --expect-approval <a digest no approval has>` | `@project.staleApproval` with no location before anything else; nothing written; an empty `voids` admits nothing | Q40: "an empty list of voided approvals is never read as admission" |
| `ATK-edit-apply-pin-stale-refused` | negative | `P --write --expect-approval D` where `D` is stale in the pre-state (a test byte changed by hand) | `@project.staleApproval` related to the file; nothing written | Q40: "be current for the pre-state" |
| `ATK-edit-apply-pin-changed-after-preview` | negative | a preview under current `D`; a hook replaces `D`'s file; `--write --expect-approval D` | the commit point's admission refuses `@project.staleApproval`; nothing written | Q40: "again at the commit point" |
| `ATK-edit-apply-incomplete-capture-pinned-refused` | negative | the plan of `V2-TOOL-edit-project-incomplete-capture` with `--write --expect-approval D` | `@tool.actionDenied` related to the capture fault; nothing written; without the pin the same plan applies and the next `check` reports the fault | Q45 |
| `ATK-fmt-write-pinned-denied` | negative | `fmt tests/main.vib --write --expect-approval …` under an approval, the module unformatted | `@tool.actionDenied`, unchanged | Q10 |
| `ATK-fmt-write-unpinned-voids` | positive | the same without the pin | written; the `fmt` payload's `voids` names the approval with `kind: @file`; `check` states it `@stale` | Q7, Q10, Q61 |
| `ATK-fmt-write-standalone-vibon` | positive | `fmt notes.vibon --write` on a confined VIBON file that is no project file, under a current approval and with the pin | written through `apply` as a syntax-only destination; `voids: []`; the revision unchanged; the approval current; `fmt dep/x/notes.vibon --write` and `fmt approvals/app.vibon --write` refused | Q63 |
| `ATK-edit-apply-with-resulting-error` | positive | the plan of `V2-TOOL-edit-replace-resulting-error` with `--write` | written; `@command.diagnostics`, exit 1, `applied: true`, `resultingRevision` set, the `@type.mismatch` in `diagnostics`; a following `check` reports it | Q45, Q50 |
| `ATK-edit-apply-with-warning` | positive | the plan of `V2-TOOL-edit-replace-resulting-warning` with `--write` | written; `@command.ok`, the warning in `diagnostics` | Q50 |
| `ATK-publish-failure-injected` | negative | a hook fails the write, then the flush, of a reserved file | each time every destination holds its old bytes, `applied: false`, `@module.ioError`; no reserved file and no journal remains after the command | 05: "An interrupted application is never reported as applied" |
| `ATK-publish-preflight-refused` | negative | a destination that is a directory; a symbolic link; with two hard links; on Windows with the read-only attribute | each refused before any reserved file is created, `@module.ioError` with the cause; nothing changed | Q15: "What is known to make a move fail … is refused before any file is written" |
| `ATK-publish-permanent-failure-after-journal` | negative | a hook sets the read-only attribute on the second destination of `S` after the preflight and before the moves (Windows; `NOT RUN` elsewhere) | the first move is made; the second fails; `@command.operationalFailure` with `@project.pendingPublication` related to the second path and the reason; the journal stays; `edit recover` reports the move as failed with the reason and changes nothing; after the attribute is cleared, `edit recover --write` completes it | Q46; architecture, the crash table |
| `ATK-journal-written-after-content` | positive | `S --write` under a hook that records file operations in order | every reserved file's create, write, flush, and directory flush precede the journal's reserved create; the journal's flush and rename and the root flush precede every move; each directory's flush follows its moves; the journal's removal and the root flush follow the last | architecture, section 3, "The publication" |
| `ATK-journal-visible-complete` | positive | a hook kills the process while the journal's reserved file is half written | no `.vibra-journal.vibon` exists; `check` runs and names the old revision; the next writer removes the reserved journal | Q15: "visible complete or not at all" |
| `ATK-journal-crash-before-journal-nothing-changed` | negative | killed after the reserved files are flushed and before the journal's reserved file is created | both destinations hold their old bytes; two reserved files remain; no journal; `check` runs and names the old revision; the next `S --write` removes the leftovers and applies | Q15: "nothing changed" |
| `ATK-journal-crash-during-journal-write` | negative | killed while the journal's reserved file is being written, then separately after its flush and before its rename | the destinations unchanged; no journal under its name; `check` runs; the next writer removes the reserved journal | the crash table |
| `ATK-journal-crash-after-journal-before-moves` | negative | killed after the journal's rename and before the first move | `check`, `query`, `test`, `fmt` each answer `@project.pendingPublication` and read nothing; `edit recover --write` completes both moves and answers `applied: true` with the computed revision | the crash table; Q47 |
| `ATK-journal-crash-after-first-move-rolled-forward` | negative | killed after the first of two moves | pending for every reader; `edit recover --write` completes the second move, removes the journal, and answers `applied: true` with `resultingRevision` equal to the recovered tree's revision and to `predictedRevision` | Q15; Q47 |
| `ATK-journal-crash-after-last-move` | negative | killed after the last move and before the journal's removal | pending; `edit recover --write` finds every move done, removes the journal, `applied: true` | the crash table |
| `ATK-journal-crash-after-journal-removed` | negative | killed after the journal's removal and before the holds are released | `check` runs at once and names the new revision; no lock survives | the crash table; Q56 |
| `ATK-journal-one-document-crash` | negative | `P --write` killed after its one move | pending; recovery removes the journal | Q51 |
| `ATK-journal-delete-only-crash` | negative | a plan removing two modules, killed after the first removal | pending; no reserved file was ever created; recovery removes the second and the journal | the crash table |
| `ATK-journal-blocks-every-command` | negative | a journal written by hand at the root (valid) | every command but `edit recover` and `help` answers `@command.operationalFailure`, `@project.pendingPublication` at the journal's `format` field, `workspaceRevision: null` | Q46 |
| `ATK-journal-blocks-read-only-command` | negative | the same tree under `read_only.rs` | every byte and the listing unchanged after each command; no command removed or completed the journal | I6; Q15 |
| `ATK-journal-one-document` | positive | `P --write` and `fmt --write` under the recording hook | each writes and removes one journal with one move | Q51 |
| `ATK-journal-created-directory-stays` | positive | `ATK-edit-apply-created-module` killed after the directory is created and before the reserved file | the empty directory remains; `check` runs and names the old revision; the next apply uses it | Q52 |
| `ATK-journal-round-trip` | positive | the journal of `S` decoded | round-trips to its canonical bytes; the chapter's example decodes; a journal with a `reserved` field is refused by the schema | 07 Required coverage 15 |
| `ATK-recover-preview` | positive | `edit recover` on the journal of the crash row | the `edit` payload with `operations: [{kind: @recover transaction: @source predictedRevision: …}]`, one document per move with `change`, digests, and state, `applied: false`; nothing changes | Q47 |
| `ATK-recover-completes-moves` | positive | `edit recover --write` on that journal | the pending move made; the journal removed; the tree's revision equals `resultingRevision` | Q47 |
| `ATK-recover-done-move-skipped` | positive | a journal whose first move is done and second pending | only the second is made | I30 |
| `ATK-recover-mismatched-digest-refused` | negative | the destination of a pending move altered by hand | `@data.invalidValue` at that move; nothing changed; the journal stays | Q47: "anything else refused" |
| `ATK-recover-foreign-destination-refused` | negative | a `@source` journal whose move names `approvals/app.vibon`, then `dep/x/src/x.vib`, then `../x.vib`, then `src/app/.main.vib.vibra-publish` | each refused before any move; nothing changed | I30; Q17; Q47 |
| `ATK-recover-reserved-name-derived` | negative | a hand-written journal beside a reserved file under a different name than the destination derives | the move is pending by no rule (no reserved file at the derived name) and refused; the stray file is untouched; the code never reads a name from the journal (the schema has no field for one) | Q47: "deriving each reserved name from its destination" |
| `ATK-recover-duplicate-path-refused` | negative | a journal with two moves of one path | refused before any move | Q47: "requiring unique paths" |
| `ATK-recover-computed-revision` | positive | a journal pending after the first of two moves; an untouched module altered by hand while pending; `edit recover --write` | the pending move is made; `resultingRevision` is the captured tree's revision and differs from `predictedRevision`; the human format says the two differ | Q47: "recovery never returns the journal's claim as the fact" |
| `ATK-recover-forged-consistent-journal` | positive | a journal and a reserved file written by hand, naming a legitimate module destination with matching `before` and `after` digests | recovery completes the move and reports exactly what it moved and the revision it computed: whoever can write the journal can write the tree, and nothing is hidden | architecture, "Threat model"; I30 |
| `ATK-recover-pinned-refused` | negative | a pending journal whose completion changes `tests/main.vib`; `edit recover --write --expect-approval D` | `@tool.actionDenied` related to the file; nothing moved; without the pin the recovery completes | Q47: "admits the pin on the completed tree first" |
| `ATK-recover-second-crash` | negative | `edit recover --write` killed after it made one of two pending moves | the journal stays; the next `edit recover --write` completes the rest | the crash table |
| `ATK-recover-failed-move-reported` | negative | a pending move whose destination a hook makes read-only (Windows) | `@command.operationalFailure` with `@project.pendingPublication` related to the move and the reason; the journal stays; the other moves are not made | Q47: "A move that fails is reported with its reason and nothing further changes" |
| `ATK-recover-busy` | negative | `edit recover --write` while another process holds the package | `@project.busy`; nothing changed; after the release the recovery completes | Q56 |
| `ATK-recover-nothing-pending` | positive | `edit recover` with no journal | `@command.ok` with `plan: null`, `applied: false` | Q47 |
| `ATK-edit-apply-leftover-reserved-file` | positive | a leftover `.math.vib.vibra-publish` with partial bytes before `P --write` | the publish completes; the leftover is gone; the destination holds the new bytes | Q15: "Staging before the journal is disposable" |
| `ATK-edit-apply-symlink-refused` | negative | the target module replaced by a symbolic link to a file outside | refused; the outside file unchanged | 03 rule 1 |
| `ATK-edit-apply-alias-refused` | negative | the module reached by a short-name alias (Windows) or another case (a case-insensitive volume) in the plan's path; `NOT RUN` where the volume has no such alias | refused | 03 rule 2 |
| `ATK-edit-apply-hard-link-refused` | negative | the destination has a second hard link | refused by the preflight before the reserved file is created; both names unchanged | 03: the hard-link limit |
| `ATK-edit-apply-dotdot-refused` | negative | a plan document `../x.vib` | refused before opening | 05: "Escapes through a parent … are rejected" |
| `ATK-edit-apply-vendored-refused` | negative | a plan document under `dep/`, built by a hook | refused at the commit point | 05: "no edit reaches a vendored tree" |
| `ATK-edit-apply-destination-not-a-module` | negative | a plan whose document is `approvals/app.vibon`, then `project-lock.vibon`, then `src/app/notes.txt`, then `src/app/.x.vib.vibra-publish`, built by a hook | each refused at the commit point: not a module, a module to create, a project file, or a syntax-only `.vib` or `.vibon` file of the recaptured snapshot's tree | Q17; Q63 |
| `ATK-edit-writers-enumerated` | negative | `engine_writes.rs` given a `query/index.rs` that calls `std::fs::write`, then a `slot.rs` that calls `File::create` | the test reports each | I6, I9 |
| `ATK-edit-apply-no-create-no-remove` | negative | the apply and recover paths' sources | the only creations are directories a plan needs, the reserved files, the journal, and a coordination file; the only removals theirs and a destination a plan removes; the only renames a reserved file over its destination and the journal's reserved file to its name | 03 rule 4; the architecture, "Confinement" |
| `ATK-read-only-tree-unchanged` | positive | `read_only.rs` over a tree with a leftover reserved file, with and without a coordination file | the recursive listing and every byte equal after `check`, `query`, `eval`, `test`, `reference`, `fmt`, every `edit` preview, `approve`, and `edit recover` without `--write` | 05: "A mutating command previews unless `--write` is given"; Q17 |
| `ATK-output-bound-applied-edit` | negative | `P --write` with a hook that makes the applied result render to 17 MiB | the exhausted envelope with `applied: false` and `limits.reached: ["outputBytes"]`; the file holds the old bytes; no journal was written; with the hook removed the same command applies and its envelope carries the full plan | Q28, Q58 |
| `ATK-fmt-write-through-apply` | positive | `fmt src/app/main.vib --write` | written through `apply`; `format_plan::write` no longer exists; `git grep "fs::rename" crates/vibra-workspace/src` prints nothing | I9 |
| three platforms | positive | every row above on Windows, Linux, and macOS in the pull request's checks | each passes or prints `NOT RUN` with a reason the platform table names; a kill row proves the order of operations, not durability across a power loss, and the report says so | Q16, Q54 |
| JSON validates | positive | every envelope | validates | 05 |

## Diagnostics and schema changes

Codes: `@tool.stalePlan`, `@tool.actionDenied` (Q10),
`@project.pendingPublication` (Q46), `@project.busy` (Q56),
`@project.staleApproval` (under a pin), `@module.ioError`,
`@project.ioError`, `@data.invalidValue`. Schema: `@editJournal.v2` (new,
VIBON, no JSON form: `transaction`, `revision`, `predictedRevision`,
`moves` without a reserved name); the `edit` payload's `applied` and
`resultingRevision` are produced for the first time, and the payload admits
the `@recover` operation; the `fmt` payload gains `voids`.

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
- [ ] The report quotes `apply` showing the order: render, holds, second
      capture, revision and consulted-set comparison, preflight,
      destination checks, pin before and after, directories, reserved
      files, journal under its reserved name and renamed, moves with
      read-back, journal removed, release.
- [ ] `git grep -n "std::fs::" crates/vibra-workspace/src` shows the
      `FileTree` implementation, the approval capture, and the journal
      probe only, and no `fs::rename`, `fs::write`, `fs::remove_file`, or
      `fs::create_dir`.
- [ ] The validation commands exit 0 and the pull request's checks are
      green on the three platforms.
