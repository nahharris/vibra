# Step 20: approve-write

Kind: vertical. `vibra approve TARGET --write`: the approval document of
step 18 written through the publisher of step 19 as an `@approval`
transaction to the one destination the target's name derives, the
`approvals/` directory created when it is absent, after a check in which
every error refuses; refused under the pin of the target it would renew; a
separate operation that no plan's `--write` implies; recoverable when
interrupted.
Depends on: 18, 19.
Crates: `vibra-workspace`, `vibra-cli`.

## Prerequisites

- Read: [05 Snapshot, claim and witness identity](../../../../spec/05-tooling.md#snapshot-claim-and-witness-identity)
  (the approval paragraph as the batch leaves it); [05 Command surface](../../../../spec/05-tooling.md#command-surface)
  (the `--expect-approval` bullet: "`approve --write` is refused under the
  pin of the target it would renew"); [05 MCP server](../../../../spec/05-tooling.md#mcp-server)
  ("A permission makes no grant, widens no resource scope, and replaces no
  target approval"); [architecture](../architecture.md) section 3 (the
  `@approval` transaction, the crash table), rows I9, I10, I14, I26, I30;
  [questions](../spec-questions.md) Q7, Q8, Q9, Q40, Q47, Q52, Q61.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-workspace/src/semantic.rs:85` | `pub fn check_snapshot` | the check the renewal runs |
| `crates/vibra-workspace/src/binding.rs:264` | `pub fn check` | the binding check whose recipes the written document names |

From step 18: `present::approval_document`; from 19:
`edit::apply::publish_approval`, the journal's `@approval` transaction, the
coordination holds, `recover`. Proposed: `approve_write::write_approval`;
`vibra-cli::approve::write::run`.

## Files owned

- `crates/vibra-workspace/src/approve_write.rs`
- `crates/vibra-workspace/tests/it/approve_write.rs`
- `crates/vibra-cli/src/approve/write.rs`
- `crates/vibra-cli/tests/it/approve_write.rs`

## Ordered tasks

1. `write_approval(workspace, target, expectations)`: the check runs
   `check_snapshot`; a stale approval is a fact and no error (Q61), so
   nothing is set aside, and every error refuses as `@command.diagnostics`;
   with `expectations.approval` set, `pin::admit` runs first and the write
   is then refused as `@tool.actionDenied` when the pin is the approval of
   `target` itself, since the write would replace it (Q40); a pin of another
   target is admitted and must stay current in the result; then the
   document of step 18 is computed from the checked snapshot and published
   through `publish_approval` under the exclusive hold of the root package,
   as an `@approval` transaction of step 19's publisher: the directory
   `approvals/` created through the scoped adapter when absent and its
   parent flushed, the reserved file, the journal with `transaction:
   {kind: @approval target}`, the move with its read-back; the commit
   point's second capture must equal the checked one, else
   `@tool.stalePlan`. Invariant: the destination is derived from the
   target's name; no edit plan is involved; the hold is taken; the
   directory is created before the journal and stays when the write fails
   (Q52).
2. `vibra-cli::approve::write`: `--write` answers the payload with
   `written: true`, `path: "approvals/<target>.vibon"`, `previous` the state
   and identity of the approval found before the write (or `null`), and
   `approval` the new document's `{state: @current, identity}`, as two
   fields (Q61); `SUPPORTED` of the write arm flips. The human format
   prints the path and both identities.
3. The sentence of the architecture: creating or replacing an approval is
   its own operation; `edit … --write`, `fmt --write`, and `lint --write`
   never write an approval, which `engine_writes.rs` of step 19 shows by
   the one call site of `publish_approval`.

## Test matrix

Host tests over a copy of `examples/gate` on every platform of the
workflow.

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-approve-write-creates-document` | positive | `approve @gate --write` on a copy with an empty `approvals/` | `approvals/gate.vibon` decodes to the presentation's bindings and the digests of the pinned set; a following `check` states it `@current`; `written: true`; `previous: null` | Q7, Q40, Q61 |
| `ATK-approve-write-creates-directory-once` | positive | `approve @gate --write` on a copy with no `approvals/` | the directory is created and the document written; a second `--write` creates nothing and replaces the document; a hook that fails the publish after the directory exists leaves the empty directory | 05: "`approve --write` creates the directory when it is absent"; Q52 |
| `ATK-approve-write-pins-by-kind` | positive | the copy with its `@path` dependency `gate-pure` | `files` lists `project.vibon`, every module under `tests/`, `gate-pure/project.vibon`, and every module of `gate-pure`, and no module under `src/gate/`, no approval, no lock | 05: the pinned set by source kind |
| `ATK-approve-write-then-stale` | positive | after the write, one test module byte changed, then one dependency module byte changed; `check` after each | `approvals` states `@stale` with the changed file as cause each time; no diagnostic | Q9, Q61 |
| `ATK-approve-write-refused-on-error` | negative | `--write` on a project with a type error | `@command.diagnostics`, nothing written, no hold remains | Q8 |
| `ATK-approve-write-renewal` | positive | after a binding's policy changed, so that `check` states the approval `@stale` with cause `@binding`, `approve @gate --write` | the write proceeds (a stale approval is no error); the payload's `previous` is `{state: @stale, identity: <old>}` and `approval` is `{state: @current, identity: <new>}`; a following `check` states `@current` | Q8; Q61: "`approve --write` carries the previous state and the new identity as separate fields" |
| `ATK-approve-write-renewal-keeps-other-errors` | negative | the same with a type error in a module as well | `@command.diagnostics` with the type error; nothing written | Q8 |
| `ATK-approve-write-pinned-renewal-refused` | negative | `approve @gate --write --expect-approval <@gate's current identity>` | `@tool.actionDenied`: the write would replace the pin; the file unchanged; the same command with the identity of `@other`'s approval (a second target, current) writes `gate.vibon` and leaves `other.vibon` current | Q40: "a renewal is done without the pin, by whoever then moves the pin" |
| `ATK-approve-write-expected-mismatch` | negative | `approve @gate --write --expect-approval <a digest no approval has>` | `@project.staleApproval`; the file unchanged | Q40 |
| `ATK-approve-write-interrupted-recovered` | negative | `approve @gate --write` killed after the journal's rename and before the move; then `check`; then `edit recover --write` | `check` answers `@project.pendingPublication`; the recovery reads `transaction: {kind: @approval target: @gate}`, derives the one destination `approvals/gate.vibon` and its reserved name, completes the move, and answers `applied: true` with the computed revision; a hand-edited `@approval` journal naming `approvals/other.vibon` for a target that does not exist, or two moves, is refused | Q47: an approval transaction's one destination is derived from its target's name; the crash table |
| `ATK-approve-write-creates-no-grant` | negative | the write with the broker hook | zero `Context::new` calls; the written document holds digests and identities only | 06: decoding a document "MUST NOT restore a live grant" |
| `ATK-approve-write-through-publisher` | positive | the write with the write-site test of step 19 | `publish_approval` is the one call site; the exclusive hold was taken and released; the journal was written and removed; a package held by another process is `@project.busy` and nothing is written | architecture, I9; Q17, Q56 |
| `ATK-approve-write-not-by-plan` | negative | `edit replace @gate.tally.count.do … --write`, `fmt --write`, and `lint --write` on the copy after a pinned file changed and `check` states the approval stale | no approval is written or changed by any of them; each states the stale approval in its `approvals` and names it in `voids` where it voids one | Q8: "Creating or replacing an approval is its own operation" |
| `ATK-approve-write-two-targets` | positive | a copy with a second binary target; `approve @other --write` | `approvals/other.vibon` written; `approvals/gate.vibon` unchanged | Q7: "One `@approval.v2` record per approved target" |
| JSON validates | positive | every envelope | validates | 05 |

## Diagnostics and schema changes

Codes: `@project.staleApproval` and `@tool.actionDenied` (under a pin),
`@tool.stalePlan`, `@project.busy`, `@project.pendingPublication`. Schema:
none new; `written`, `path`, and `previous` of the `approve` payload are
produced for the first time.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-workspace -p vibra-schema -p vibra-cli -p vibra-conformance --all-features -- --nocapture
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0 on Windows, Linux, and macOS; `help` lists `approve`
with `--write` supported.

## Stays unavailable

Nothing new.

## Excluded

MCP and its permissions; a signature on the document.

## Completion evidence

- [ ] `git grep -n "publish_approval" crates/vibra-workspace/src` shows the
      definition and one call site, in `approve_write.rs`.
- [ ] The report shows the directory row and the interrupted-write row on
      each platform of the workflow.
- [ ] The validation commands exit 0.
