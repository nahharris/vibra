# The fixes of the review of identity

This document is the evidence of [step 24](../steps/24-fix-identity.md). It
maps each finding of the [review of identity](review-identity.md) to the
integrator's ruling, the rows that show the fix, how each row was seen
failing, and the commit that holds the fix. Each sentence a ruling adds to
chapter 05 has a row of the [specification batch](../spec-batch.md) citing
"step 23 review".

Two packages build the step. Package 24b builds RI-02 to RI-09 and RI-14;
it starts from `0007c88c`, and a row of its sections seen failing on "the
start head" was run on that commit with the tests of the package. Its host
tests are in `crates/vibra-cli/tests/it/approval.rs` unless the row says
otherwise. Package 24a builds RI-01 and RI-10 to RI-13.

Three rules decide most of these findings. **A claim tells apart what a
client can tell apart.** **A name is stated exactly where the thing named
exists**, and is `null` elsewhere. **A refusal states every reason decided
where it refuses**: preconditions commute, so none is first by a rule of
its own.

### RI-02

**Ruling.** A capture that failed has no snapshot, so it states no
revision: `workspaceRevision` is `null` and `approvals` is `[]`, and an
expected revision given against such a tree matches nothing.

**Fix.** `WorkspaceCapture` in `crates/vibra-workspace/src/format_plan.rs`
no longer computes a revision of the project and toolchain records alone
when the walk fails. The chapter's `workspaceRevision` bullet names a
capture that failed among the cases with no snapshot.

**Rows.**

- `atk_fix_identity_failed_capture_no_revision`
  (`V2-TOOL-fix-identity-failed-capture-no-revision`): the review's four
  trees (a file beside a directory of its name, an approval renamed
  `approvals/Gate.vibon`, an approval with no target file, and the first
  tree with comments appended to three pinned files), each under `check`,
  `test`, `run`, `approve @gate`, `fmt src/gate/main.vib`, and
  `query @gate.main.main`: each `null` and `[]`. Seen failing on the start
  head: the collision tree under `check` stated
  `sha256:f153cd88430e33e2b2835afe2392a8bcaa3856ca45fe40f9476d7f95de0fc105`
  where `null` was expected.
- `atk_fix_identity_failed_capture_expected_revision`
  (`V2-TOOL-fix-identity-failed-capture-expected-revision`): on the
  collision tree with `tests/main.vib` unformatted,
  `fmt tests/main.vib --write --expect-revision` with the partial value the
  start head stated is `@tool.stalePlan`, nothing written; `fmt --write`
  alone writes, its revision `null`. Seen failing on the start head: the
  first line answered exit 0, `written: true`.

**Commit.** `9c41fa1c`.

### RI-03

**Ruling.** Totality: no refusal answers `@command.trap`. A related
location in a document the response holds no text of is rendered from the
text the command read; in a file that does not exist, a location at offset
0 is line 1, column 1 of an empty text.

**Fix.** The envelope renderer in `crates/vibra-cli/src/render.rs` indexes
every source a diagnostic names: the response's text, the embedded
library's, or the empty text.

**Rows.**

- `atk_fix_identity_pinned_file_gone`
  (`V2-TOOL-fix-identity-pinned-file-gone`): the review's probe A,
  `tests/helper.vib` approved and then deleted, and `tests/main.vib`
  renamed `tests/Main.vib`; `check`, `test`, `run`, `fmt`, and `approve`
  under the pin each answer `@project.staleApproval`, exit 1, related at
  line 1, column 1 of the file that is gone, and state the approval
  `@stale` with its `@file` cause. Seen failing on the start head: `check`
  answered exit 5.
- `atk_fix_identity_refusal_one_position`
  (`V2-TOOL-fix-identity-refusal-one-position`): the review's probe B, a
  comment appended to `tests/main.vib` and a changed binding; `fmt` without
  `--write` and `check` answer the refusal in JSON with the one position of
  the human line, the same for both. It passes on the start head: step 26
  (RE-05) gathered the line indexes of `fmt`'s response.

**Commit.** `276fa044`.

### RI-04

**Ruling.** Closed by step 26: an `edit` preview decides the pin (RE-06).

**Rows.** Every line of the finding was re-run on the start head: the
previews of `edit remove`, `edit plan`, and `edit replace` under a pin no
approval has, and `edit plan` under the stale pin, as a preview and with
`--write`, each answer `@project.staleApproval`, exit 1. Step 26 holds them
in `atk_fix_edit_preview_decides_the_pin`
(`crates/vibra-cli/tests/it/edit_apply.rs`). No row is added.

**Commit.** None: no change.

### RI-05

**Ruling.** A plan made where the state before had no snapshot is marked
`complete: false`; the `fmt` payload gains the same mark, set by the same
code, `false` exactly when a plan's would be.

**Fix.** `complete` in `payloads/fmt.json` and in `FmtPayload`, set from the
plan's own `complete` in `crates/vibra-cli/src/fmt.rs`, and where no plan
was made from whether the capture took a snapshot. The chapter's
formatting table, its bullet on the pinned set, and its payload row name
the field.

**Rows.**

- `atk_fix_identity_fmt_incomplete`
  (`V2-TOOL-fix-identity-fmt-incomplete`): on the review's two trees
  (the collision tree and the tree with an approval that names no target
  file), `fmt tests/main.vib --write` of the pinned module is written,
  `voids: []`, `complete: false`; on the base tree, its approval renewed
  over the unformatted bytes so that it is current before the write, the
  same write names the approval in `voids` with the cause
  `@file tests/main.vib`, `complete: true`. Seen failing on the start head:
  the payload had no `complete`.

**Commit.** `b70205b6`.

### RI-06

**Ruling.** A capture that failed has no snapshot: a pin does not hold on
it, and the refusal states the stale approval and the capture's faults
where the command reports them (`check`, `test`, `run`, `approve`,
`lint`); a syntax-only `fmt` states the stale approval alone.

**Fix.** With RI-08, below. `check`, `test`, and `run` report the
preconditions beside the capture's faults through `capture_faults` in
`crates/vibra-cli/src/check.rs`; `approve` through the refusal of the gate
and `WorkspaceCapture::faults_with`.

**Rows.**

- `atk_fix_identity_pin_beside_capture_fault`
  (`V2-TOOL-fix-identity-pin-beside-capture-fault`): the four trees of
  RI-02, under a pin no approval has and under the pin of the tree's
  approval: `check`, `test`, `run`, and `approve @gate` (as a preview and
  with `--write`, tree equal) answer `@project.staleApproval` and then the
  capture's faults, in the envelope's order; `fmt src/gate/main.vib`
  answers `@project.staleApproval` alone. Seen failing on the start head:
  `check` answered `@module.fileDirectoryCollision` alone.
- `atk_fix_identity_lint_failed_capture`
  (`V2-TOOL-fix-identity-lint-failed-capture`): `lint`, which reports the
  capture's faults as `check` does, on the same four trees: no revision and
  no approval; under a pin the stale approval and then the capture's faults,
  as a preview and with `--write`, tree equal. Seen failing on the merge of
  `34be291f`: `lint` stated the stale approval alone.

**Commit.** `79bef250`; `lint` in the last commit of the package, `M3
step 24: fix-identity (b)`.

### RI-07

**Ruling.** Closed by step 26: an edit that staged its plan states each
claim as its check decided it, and a write under the pin states the state
`admit_result` decided (RE-15).

**Rows.** Every line of the finding was re-run on the start head: the
envelope of `edit plan OPS --write` states the approval of the tree it
read, `@current`, beside the plan's voids of causes `@file`, `@binding`,
and `@claim`, and `check` after it states the approval `@stale` with the
same three; each preview states what `check` states, the claim-stale tree
included. Step 26 holds them in `atk_fix_edit_envelope_one_snapshot`
(`crates/vibra-cli/tests/it/edit_apply.rs`). No row is added.

**Commit.** None: no change.

### RI-08

**Ruling.** The pin and the expected revision are preconditions on the
snapshot the command read first, decided together before it plans, runs,
or writes; every one that does not hold is stated in the one refusal, in
the envelope's order.

**Fix.** `approval::pin::preconditions` decides both; the gate of
`crates/vibra-workspace/src/edit/apply.rs` answers `Applied::Unmet` with
every unmet precondition, and `Stale` and `Denied` are the refusals after
the plan only. Chapter 05 (the command surface, the paragraph on the pin,
and items 2 and 3 of the steps of `--write`), Q40, and the architecture's
write path say the same.

**Rows.**

- `atk_fix_identity_preconditions_together`
  (`V2-TOOL-fix-identity-preconditions-together`): the review's three
  lines, each as a preview and with `--write`, tree equal: both
  expectations wrong answer `@tool.stalePlan` and `@project.staleApproval`;
  a text that does not parse and a wrong pin answer the pin alone, since a
  syntax rejection is the plan's; a wrong pin alone answers it alone. The
  same two wrong expectations on `fmt` and on `approve` answer both codes.
  Seen failing on the start head: the first line answered
  `@tool.stalePlan` alone.
- `atk_fix_identity_pin_beside_capture_fault`, above.
- `atk_fix_identity_lint_preconditions_together`
  (`V2-TOOL-fix-identity-lint-preconditions-together`): `lint` under a wrong
  pin and a wrong expected revision states both, as a preview and with
  `--write`, tree equal. It passes on the merge of `34be291f`: `lint`
  goes through the gate's refusal.

**Commit.** `79bef250`.

### RI-09

**Ruling.** An approval's identity is `sha256:` and the SHA-256 of its
file's bytes; `approve --write` writes the canonical bytes of the record,
so the two agree for a document the tool wrote, and a document whose bytes
are not canonical is an approval under its file's hash, and no fault.

**Fix.** The chapter's sentence after the `@approval.v2` table, Q7, Q40,
the architecture, and the doc comment of `Approval::identity` say so. The
tool already took the digest of the bytes as captured.

**Rows.**

- `atk_fix_identity_approval_file_hash`
  (`V2-TOOL-fix-identity-approval-file-hash`): the review's probe, one LF
  appended to the base tree's approval: `check` states it `@current` under
  the hash of the file, computed by the plan's digest; the pin by that hash
  is admitted, and the identity of the canonical bytes is
  `@project.staleApproval`. It passes on the start head: the finding is of
  the chapter's text.

**Commit.** `d7715854`.

### RI-14

**Ruling.** An operand of `--expect-approval` or `--expect-revision` that is
not `sha256:` and 64 lower-case hexadecimal digits can equal no identity:
it is `@command.invalidInput`, exit 2, with no diagnostic, decided from the
argument alone before anything is read, as a `TARGET` that is not an atom
is.

**Fix.** The command-line parser, `crates/vibra-cli/src/args.rs`, rejects
such a value on a supported line. A line the tool does not support stays
unavailable whatever its values hold, since chapter 05 does not validate
its typed operands.

**Rows.**

- `atk_fix_identity_digest_operand`
  (`V2-TOOL-fix-identity-digest-operand`): the review's three lines
  (`check --expect-approval 586a4b19`, `check --expect-approval ""`, and
  `fmt src/gate/main.vib --write --expect-revision 7a2f`), a digest in
  upper case, one without the prefix, and `approve @gate --write
  --expect-revision` without the prefix: each exit 2, `@command.invalidInput`,
  no diagnostic, no revision, tree equal. Seen failing on the start head:
  the first line answered exit 1.
- `atk_fix_identity_lint_digest_operand`
  (`V2-TOOL-fix-identity-lint-digest-operand`): `lint --expect-approval
  586a4b19` and `lint --write --expect-revision 7a2f`: each exit 2,
  `@command.invalidInput`, no diagnostic, tree equal. It passes on the merge
  of `34be291f`: the parser decides it.

**Commit.** `7d30a7d4`.
