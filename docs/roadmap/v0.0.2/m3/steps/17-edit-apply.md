# Step 17: edit-apply

Kind: vertical. `--write`: the publisher. A plan over one document or
several is applied at a commit point that validates the whole read set
(the write lock, a second capture, the revision comparison, every
destination's bytes through its handle, the pin), then published through a
journal: every reserved file written and flushed, the journal written and
flushed, the moves, the journal removed. No vibra command reads through a
pending journal; `edit recover` completes one. `--expect-revision` and
`--expect-approval` on every writer; `fmt --write` goes through the same
path; a read-only command writes nothing. On the three platforms.
Depends on: 03, 04, 15.
Crates: `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`.

## Prerequisites

- Read: [05 Transactional edit plans](../../../../spec/05-tooling.md#transactional-edit-plans)
  as the batch leaves it ("Applying a plan", the journal, the recovery
  sentences); [03 Filesystem policies](../../../../spec/03-effects.md#filesystem-policies)
  rules 1 to 6; [07 Runtime and tool failures](../../../../spec/07-diagnostics-and-conformance.md#runtime-and-tool-failures)
  (`@tool.stalePlan`, `@tool.actionDenied`); [07 Availability, discovery and resolution](../../../../spec/07-diagnostics-and-conformance.md#availability-discovery-and-resolution)
  (`@project.pendingPublication`, `@project.staleApproval`);
  [architecture](../architecture.md) section 3 whole, rows I6 to I11, I13,
  I17, I30, "The theories"; [M2 architecture](../../m2/architecture.md#the-host)
  "The order of a mutating call"; [questions](../spec-questions.md) Q10,
  Q12 to Q17, Q28, Q45 to Q47, Q50 to Q52, Q54.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-fs-scope/src/lib.rs:51` | `pub use windows::{ScopedDir, ScopedListing, ScopedParent, close, is_regular_file}` | the held root and its operations; the same names from `posix` after step 04 |
| `crates/vibra-fs-scope/src/windows.rs:228` | `pub fn open_for_replace` | a destination's real names, link count, and bytes before the publish |
| `crates/vibra-fs-scope/src/windows.rs:366` | `pub fn create_new` | the reserved files, the journal, and the lock, created exclusively |
| `crates/vibra-fs-scope/src/windows.rs:266` | `pub fn open_parent` | the held directory of each destination |
| `crates/vibra-fs-scope/src/lib.rs:225` | `pub fn read_at_most` | the bytes read through a destination's handle |
| `crates/vibra-fs-scope/src/lib.rs:201` | `pub fn real_names` | the real-name check |
| `crates/vibra-workspace/src/format_plan.rs:239` | `pub fn write` | the current writer of `fmt --write`, outside the scoped adapter, replaced by the publisher |
| `crates/vibra-workspace/src/format_plan.rs:67` | `pub fn capture` | where a command takes its snapshot; the second capture of the commit point is the same function; the journal probe of step 02 runs first in it |
| `crates/vibra-workspace/src/project.rs:568` | `pub fn project_schema` | the model of a document schema, for `@editJournal.v2` |
| `crates/vibra-syntax/src/schema.rs:510` | `pub fn decode` | the typed decoder of the journal |
| `crates/vibra-host/src/system/fs.rs:1` | `//! The directory driver: `@host.fs.directory` over the file-scope adapter of` | the model of a confined writer over the adapter |

From steps 03 and 04: `flush`, `rename_into`, `remove_file`,
`create_directory`, `ScopedParent::flush`; from 09: `EditPlan`; from 15:
`edit::operations::plan`; from 12: `approval::voided`; from 02: the stubs
`edit::apply::{apply, publish_source, publish_approval}`,
`journal::pending`, and `vibra-cli::edit::{write,recover}`. Proposed: their
bodies, `Applied`, `Expectations`, `WRITE_LOCK`, `JOURNAL`,
`reserved_name`, `journal::{Journal, Move}`, `recover::recover`.

## Files owned

- `crates/vibra-workspace/src/edit/apply.rs`
- `crates/vibra-workspace/src/edit/journal.rs`
- `crates/vibra-workspace/src/edit/recover.rs`
- `crates/vibra-workspace/src/format_plan.rs`
- `crates/vibra-workspace/tests/it/edit_apply.rs`
- `crates/vibra-workspace/tests/it/journal.rs`
- `crates/vibra-cli/src/edit/write.rs`
- `crates/vibra-cli/src/edit/recover.rs`
- `crates/vibra-cli/src/fmt.rs`
- `crates/vibra-cli/tests/it/edit_apply.rs`
- `crates/vibra-cli/tests/it/recover.rs`
- `crates/vibra-cli/tests/it/read_only.rs`
- `crates/vibra-schema/schemas/v2/payloads/edit.json`
- `crates/vibra-conformance/tests/it/engine_writes.rs`

## Ordered tasks

1. `journal::{Journal, Move}` with the schema of `@editJournal.v2`, its
   decoder, canonical writer, and `pending(root)`: the probe every capture
   runs first; a journal that exists answers `Some`, and the command takes
   no snapshot and is `@command.operationalFailure` with
   `@project.pendingPublication` at the journal's `format` field,
   `workspaceRevision: null`; a journal that does not decode is the same
   code, related to the fault. Invariant: the probe opens the one path and
   reads nothing else.
2. `apply(workspace, plan, expectations)`, the commit point, in this order
   and stopping at the first refusal with nothing written:
   `expectations.revision` against the plan's `workspaceRevision`, else
   `Stale` with `@tool.stalePlan`; the root is opened once as a held
   directory; a pending journal is `Pending`; the lock `.vibra-write-lock`
   is created exclusively under it with the process id and the command as
   its bytes, and a lock that exists is `Locked` with `@project.ioError`
   at the lock's path, never removed; the workspace is captured again and
   its revision must equal the plan's, else `Stale`; every destination
   must be a module or a project file of a local unit of the second
   capture's snapshot, or a module to create under one of its roots
   (`publish_source`), reached from the root one real name at a time with
   `real_names` equal to the plan's path components; its bytes read through
   the handle must equal the plan's document revision and each edit's
   fingerprint, else `Stale`; its link count must be one, else `Failed`;
   `voids` is recomputed on the second capture and, when
   `expectations.approval` names one of them, the command is `Denied` with
   `@tool.actionDenied` related to the first cause; then the publication of
   task 3; then the lock is removed; `Applied` with the new revision.
   Invariant: nothing is created but directories the plan needs, the
   reserved files, the journal, and the lock; nothing removed but a
   reserved file, a destination the plan removes, the journal, and the
   lock; nothing renamed but a reserved file over its destination.
3. The publication: directories a created module needs, exclusively,
   outermost first; for every destination with new content the reserved
   file `.<leaf>.vibra-publish` in its directory, created exclusively,
   written, flushed, with a leftover from an earlier crash removed through
   the held directory and created once more; the journal at the root,
   created exclusively, written as the canonical `@editJournal.v2` record
   with one move per destination and the expected `resultingRevision`,
   flushed with its directory; the moves in path order, a rename over the
   destination with replace and POSIX semantics or a removal, each
   directory flushed after its moves; the journal removed; the lock
   removed. A failure of a write or a flush before the journal exists
   removes the reserved files and is `Failed` with `@module.ioError` at
   offset 0 of the module, or `@project.ioError` for a project file; a
   failure after the journal exists leaves the journal for `edit recover`
   and is `Failed` with `@project.pendingPublication`. Invariant:
   `applied` is reported `true` only after the journal is removed.
4. `publish_approval(root, target, bytes)`: the same publication at
   `approvals/<target>.vibon`, the path derived from the target's name
   alone, creating `approvals/` when absent (Q7b); step 18 calls it.
5. `recover(workspace, write)`: reads the journal; without `write`, the
   `edit` payload with the journal as a plan (`operations: [{kind:
   @recover}]`, `documents` one per move with `change` and the digests,
   `applied: false`); with `write`, under the lock: every move verified
   before any is made (a destination holding the `before` bytes beside a
   reserved file holding the `after` bytes is pending; a destination
   holding the `after` bytes with no reserved file is done; a destination
   that `publish_source` would not admit, or any other state, is
   `@data.invalidValue` at that move with nothing changed), the pending
   moves made in path order, the journal removed, the lock released,
   `applied: true` with the journal's `resultingRevision`. Invariant: a
   recovery changes nothing when any move fails verification.
6. `fmt --write` goes through `apply` with a one-document format plan;
   `format_plan::write` is removed, and `vibra-cli::fmt` reads the
   `Applied` outcome. `vibra-cli::edit::write`: `--write` applies after a
   preview with no invalid plan; the result is the check's verdict on the
   staged snapshot, `@command.ok` or `@command.diagnostics`, with `applied`
   and `resultingRevision` (Q45, Q50); the exhausted form of the payload
   keeps both (Q28). `vibra-cli::edit::recover`: the command of task 5;
   `SUPPORTED` flips.
7. `engine_writes.rs`: every call in `vibra-workspace/src` that creates,
   writes, renames, or removes a file or a directory is in `edit/apply.rs`
   or `edit/recover.rs`; the test reads the sources.
8. `read_only.rs`: a recursive listing and every file's bytes of a tree
   before and after `check`, `query`, `eval`, `test`, `reference`, `fmt`
   (preview), every `edit` preview, `approve` (preview), and `edit recover`
   (preview), with a leftover reserved file, a stale lock, and separately a
   pending journal present in the tree; equal, and with the journal every
   command answers `@project.pendingPublication`.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| the whole read set is validated at the commit point | an edited document; an unedited imported module; the project file; an approval; against: none changed |
| exactly one writer commits | two writers from one revision, in sequence; against: a second writer while the lock is held |
| all or nothing for every vibra command and across a crash | one document; several documents; a created and a removed document; a crash before the journal; a crash after the first move, recovered; against: a journal altered by hand (refused) |
| the pin decides | an unpinned edit that voids an approval (applied, reported); against: the same edit pinned (refused, nothing written) |
| the result is honest | a written plan with warnings (`@command.ok`); against: a written plan with errors (`@command.diagnostics`, `applied: true`) |

## Test matrix

Host tests on the three platforms; a row whose object the platform cannot
make prints `NOT RUN` with the reason. `P` is the plan of
`V2-TOOL-edit-replace-body` applied to a temporary copy of its tree; `S` is
the plan of `V2-TOOL-edit-plan-signature-and-calls`.

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| apply one document | positive | `P --write` | the file holds the new bytes; `applied: true`; `resultingRevision` is the new tree's revision; no reserved file, journal, or lock remains; the directory listing is as before | 05: "publish every document, or none, as every vibra command observes it" |
| `ATK-edit-apply-several-documents` | positive | `S --write` | both documents hold their new bytes; one journal was written and removed; `resultingRevision` is the new tree's | Q15 |
| `ATK-edit-apply-created-module` | positive | the plan of `V2-TOOL-edit-insert-module-nested-directory` with `--write` | the directory and the file exist with the fragment's formatted text; a following `check` resolves `@app.deep.util` | Q1, Q52 |
| `ATK-edit-apply-removed-module` | positive | the plan of `V2-TOOL-edit-remove-module-document-removed` with `--write` | the file is gone; its directory stays; the journal recorded `@remove` | Q49 |
| `ATK-edit-apply-project-file` | positive | the plan of `V2-TOOL-edit-project-effects-insert` with `--write` | `project.vibon` holds the new entry laid out by the source-preserving formatter, comments kept | Q44; 04: "Project tooling preserves comments where it can" |
| `ATK-edit-apply-expect-revision` | negative | `--expect-revision` of another revision | `@tool.stalePlan`, `applied: false`, bytes unchanged | 05: "A plan that is stale … fails with nothing written" |
| `ATK-edit-apply-stale-document` | negative | the module changed between the first capture and the lock (a hook between them) | `@tool.stalePlan`, unchanged | 05 step 1: "verify the workspace revision and every document revision" |
| `ATK-edit-apply-unedited-input-changed` | negative | a module the edited one imports, which the plan does not touch, changed between the first capture and the lock | `@tool.stalePlan`, unchanged | Q17 |
| `ATK-edit-apply-two-writers-one-revision` | negative | two processes preview from one revision; the first applies; the second applies | the first `applied: true`; the second `@tool.stalePlan`, its documents unchanged by it; the tree holds the first's bytes | Q17: "of two writers planned from one revision exactly one applies" |
| `ATK-edit-apply-lock-present` | negative | a `.vibra-write-lock` exists when the writer arrives | `@command.operationalFailure` with `@project.ioError` at the lock's path; the lock and every file unchanged; the human format names the lock | Q17: "A lock that is present is never broken" |
| `ATK-edit-apply-fingerprint-mismatch` | negative | a plan whose edit fingerprint is altered | refused before any write | Q13 |
| `ATK-edit-apply-pinned-approval-denied` | negative | the plan of `V2-TOOL-edit-replace-test-voids-approval` with `--write --expect-approval <the approval's identity>` | `@tool.actionDenied` related to `tests/math.vib` at offset 0; `@command.diagnostics`; `applied: false`; every byte unchanged | Q10: "a command whose result would void `D` is refused with nothing written" |
| `ATK-edit-apply-unpinned-approval-voided` | positive | the same plan with `--write` and no pin | `applied: true`; the result's `voids` names the approval; a following `check` reports `@project.staleApproval` related to `tests/math.vib` | Q10: "an ordinary edit: its plan states … which approvals the result voids" |
| `ATK-fmt-write-pinned-denied` | negative | `fmt tests/main.vib --write --expect-approval …` under an approval, the module unformatted | `@tool.actionDenied`, unchanged | Q10 |
| `ATK-fmt-write-unpinned-voids` | positive | the same without the pin | written; `check` reports the approval stale, since it pins exact bytes | Q7, Q10 |
| `ATK-edit-apply-with-resulting-error` | positive | the plan of `V2-TOOL-edit-replace-resulting-error` with `--write` | written; `@command.diagnostics`, exit 1, `applied: true`, `resultingRevision` set, the `@type.mismatch` in `diagnostics`; a following `check` reports it | Q45, Q50 |
| `ATK-edit-apply-with-warning` | positive | the plan of `V2-TOOL-edit-replace-resulting-warning` with `--write` | written; `@command.ok`, the warning in `diagnostics` | Q50 |
| `ATK-publish-failure-injected` | negative | a hook fails the write, then the flush, of a reserved file | each time every destination holds its old bytes, `applied: false`, `@module.ioError`; no reserved file and no journal remains after the command | 05: "An interrupted application is never reported as applied" |
| `ATK-journal-written-after-content` | positive | `S --write` under a hook that records file operations in order | every reserved file's create, write, and flush precede the journal's create; every move follows the journal's flush | the architecture, section 3, "The publication" |
| `ATK-journal-crash-before-journal-nothing-changed` | negative | the process is killed by a hook after the reserved files are flushed and before the journal is created | both destinations hold their old bytes; two reserved files remain; no journal; `check` runs and names the old revision; the next `S --write` removes the leftovers and applies | Q15 item 4: "nothing changed" |
| `ATK-journal-crash-after-first-move-rolled-forward` | negative | the process is killed after the first of two moves | the journal exists; `check`, `query`, `test`, `fmt` each answer `@project.pendingPublication` and read nothing; `edit recover --write` completes the second move, removes the journal, and answers `applied: true` with the journal's `resultingRevision`, which equals the recovered tree's revision | Q15 items 4 and 5; Q47 |
| `ATK-journal-blocks-every-command` | negative | a journal written by hand at the root (valid) | every command but `edit recover` and `help` answers `@command.operationalFailure`, `@project.pendingPublication` at the journal's `format` field, `workspaceRevision: null` | Q46 |
| `ATK-journal-blocks-read-only-command` | negative | the same tree under `read_only.rs` | every byte and the listing unchanged after each command; no command removed or completed the journal | I6; Q15 item 5 |
| `ATK-journal-one-document` | positive | `P --write` and `fmt --write` under the recording hook | each writes and removes one journal with one move | Q51 |
| `ATK-journal-created-directory-stays` | positive | `ATK-edit-apply-created-module` killed after the directory is created and before the reserved file | the empty directory remains; `check` runs and names the old revision; the next apply uses it | Q52 |
| `ATK-journal-round-trip` | positive | the journal of `S` decoded | round-trips to its canonical bytes; the chapter's example decodes | 07 Required coverage 15 |
| `ATK-recover-preview` | positive | `edit recover` on the journal of the crash row | the `edit` payload with `operations: [{kind: @recover}]`, one document per move with `change` and digests, `applied: false`; nothing changes | Q47 |
| `ATK-recover-completes-moves` | positive | `edit recover --write` on that journal | the pending move made; the journal removed; the tree's revision equals `resultingRevision` | Q47 |
| `ATK-recover-done-move-skipped` | positive | a journal whose first move is done and second pending | only the second is made | I30 |
| `ATK-recover-mismatched-digest-refused` | negative | the destination of a pending move altered by hand | `@data.invalidValue` at that move; nothing changed; the journal stays | Q47: "anything else makes the journal one a person must look at" |
| `ATK-recover-foreign-destination-refused` | negative | a journal whose move names `approvals/app.vibon`, then `dep/x/src/x.vib`, then `../x.vib` | each refused before any move; nothing changed | I30; Q17 |
| `ATK-recover-lock-taken` | negative | `edit recover --write` while a lock exists | `@project.ioError` at the lock; nothing changed | Q17 |
| `ATK-recover-nothing-pending` | positive | `edit recover` with no journal | `@command.ok` with `plan: null`, `applied: false` | Q47 |
| `ATK-edit-apply-leftover-reserved-file` | positive | a leftover `.math.vib.vibra-publish` with partial bytes before `P --write` | the publish completes; the leftover is gone; the destination holds the new bytes | the architecture, section 3, "The publication" item 2 |
| `ATK-edit-apply-symlink-refused` | negative | the target module replaced by a symbolic link to a file outside | refused; the outside file unchanged | 03 rule 1 |
| `ATK-edit-apply-alias-refused` | negative | the module reached by a short-name alias (Windows) or another case (a case-insensitive volume) in the plan's path; `NOT RUN` where the volume has no such alias | refused | 03 rule 2 |
| `ATK-edit-apply-hard-link-refused` | negative | the destination has a second hard link | refused before the reserved file is created; both names unchanged | 03: the hard-link limit |
| `ATK-edit-apply-dotdot-refused` | negative | a plan document `../x.vib` | refused before opening | 05: "Escapes through a parent … are rejected" |
| `ATK-edit-apply-vendored-refused` | negative | a plan document under `dep/`, built by a hook | refused at the commit point | 05: "never a vendored tree" |
| `ATK-edit-apply-destination-not-a-module` | negative | a plan whose document is `approvals/app.vibon`, then `project-lock.vibon`, then `src/app/notes.txt`, built by a hook | each refused at the commit point: not a module, a module to create, or a project file of the recaptured snapshot's local units | Q17: "decided from the unit list of the snapshot captured at the commit point" |
| `ATK-edit-writers-enumerated` | negative | `engine_writes.rs` given a `query/index.rs` that calls `std::fs::write` | the test reports it | I6, I9 |
| `ATK-edit-apply-no-create-no-remove` | negative | the apply and recover paths' sources | the only creations are directories a plan needs, the reserved files, the journal, and the lock; the only removals theirs and a destination a plan removes; the only renames a reserved file over its destination | 03 rule 4; the architecture, "Confinement" |
| `ATK-read-only-tree-unchanged` | positive | `read_only.rs` over a tree with a leftover reserved file and a stale lock | the recursive listing and every byte equal after `check`, `query`, `eval`, `test`, `reference`, `fmt`, every `edit` preview, `approve`, and `edit recover` without `--write` | 05: "A mutating command previews unless `--write` is given"; Q17 |
| `ATK-output-bound-applied-edit` | positive | `P --write` with a hook that makes the plan render to 17 MiB | the exhausted envelope with `applied: true` and the new `resultingRevision`; the file holds the new bytes | Q28 |
| `ATK-fmt-write-through-apply` | positive | `fmt src/app/main.vib --write` | written through `apply`; `format_plan::write` no longer exists; `git grep "fs::rename" crates/vibra-workspace/src` prints nothing | I9 |
| three platforms | positive | every row above on Windows, Linux, and macOS in the pull request's checks | each passes or prints `NOT RUN` with a reason the platform table names | Q16, Q54 |
| JSON validates | positive | every envelope | validates | 05 |

## Diagnostics and schema changes

Codes: `@tool.stalePlan`, `@tool.actionDenied` (Q10),
`@project.pendingPublication` (Q46), `@project.staleApproval`,
`@module.ioError`, `@project.ioError`, `@data.invalidValue`. Schema:
`@editJournal.v2` (new, VIBON, no JSON form); the `edit` payload's
`applied` and `resultingRevision` are produced for the first time, and the
payload admits the `@recover` operation.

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
each is one the platform table predicts.

## Stays unavailable

Nothing of this step: `--write` works on the three platforms and over
several documents.

## Excluded

Approval writing (18); the derived operations (28 to 32); MCP.

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed, and the report says how.
- [ ] The report quotes `apply` showing the order: lock, second capture,
      revision comparison, destination checks, pin, directories, reserved
      files, journal, moves, journal removed, unlock.
- [ ] `git grep -n "std::fs::" crates/vibra-workspace/src` shows the
      allowed read sites and the journal probe only, and no `fs::rename`,
      `fs::write`, `fs::remove_file`, or `fs::create_dir`.
- [ ] The validation commands exit 0 and the pull request's checks are
      green on the three platforms.
