# Step 20: approve-write

Kind: vertical. `vibra approve TARGET --write`: the approval document of
step 18 written through the publisher of step 19, inside one exclusive hold
of the package set, to the one destination the target's name derives, the
`approvals/` directory created when it is absent, after a check in which
every error refuses and after the result is rendered into the bounded sink;
refused under the pin of the target it would renew; a separate operation
that no plan's `--write` implies.
Depends on: 18, 19.
Crates: `vibra-workspace`, `vibra-cli`.

## Prerequisites

- Read: [05 Snapshot, claim and witness identity](../../../../spec/05-tooling.md#snapshot-claim-and-witness-identity)
  (the approval paragraph as the batch leaves it); [05 Command surface](../../../../spec/05-tooling.md#command-surface)
  (the `--expect-approval` bullet: "`approve --write` is refused under the
  pin of the target it would renew"); [05 MCP server](../../../../spec/05-tooling.md#mcp-server)
  ("A permission makes no grant, widens no resource scope, and replaces no
  target approval"); [architecture](../architecture.md) section 3 (the
  write path, confinement), rows I9, I10, I14, I26, I31;
  [questions](../spec-questions.md) Q7, Q8, Q9, Q40, Q47, Q52, Q56, Q58,
  Q61.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-workspace/src/semantic.rs:110` | `pub fn check_snapshot` | the check the renewal runs |
| `crates/vibra-workspace/src/binding.rs:264` | `pub fn check` | the binding check whose recipes the written document names |

From step 18: `present::approval_document`; from 19:
`edit::apply::publish_approval` and the coordination holds; from 02:
`render::fits`. Proposed: `approve_write::write_approval`;
`vibra-cli::approve::write::run`.

## Files owned

- `crates/vibra-workspace/src/approve_write.rs`
- `crates/vibra-workspace/tests/it/approve_write.rs`
- `crates/vibra-cli/src/approve/write.rs`
- `crates/vibra-cli/tests/it/approve_write.rs`

## Ordered tasks

1. `write_approval(workspace, target, expectations)`, inside one exclusive
   hold of the package set taken before the first read and owned by this
   function through the last move (Q56): the check runs `check_snapshot`
   under the hold; a stale approval is a fact and no error (Q61), so
   nothing is set aside, and every error refuses as `@command.diagnostics`;
   the document of step 18 is computed from the checked snapshot into a
   one-document plan (`approvals/<target>.vibon`, `@created` or
   `@changed`, its `revision` the digest of the approval found); then the
   one commit gate of `apply` (step 19, task 4), item for item:
   `expectations.revision` against the capture's revision, else
   `@tool.stalePlan` with the file unchanged (Q40); `pin::admit` on the
   pre-state, the write then refused as `@tool.actionDenied` when the pin is
   the approval of `target` itself, since the write would replace it, and a
   pin of another target admitted and required by `admit_result` to stay
   current in the result; the worst result rendered into the bounded sink
   (`render::fits` of the payload with `written: true`, `durable: false`,
   and one `@project.ioError` of bounded size), an oversized one being the
   exhausted envelope with `written: false` and nothing written (Q58); the
   replay of every observation the capture recorded, each approval document
   read through the recording view included, a difference being
   `@tool.stalePlan` (Q51); then the staging and the one move: the
   directory `approvals/` created through the scoped adapter when absent
   and its parent flushed, the reserved file written, flushed, and kept
   open, the move, the identity check of the destination, its directory's
   flush, `written` set after the move and `durable` after the flush (Q47).
   Invariant: the destination is derived from the target's name; the gate
   is `apply`'s and no second one; the hold is taken before the first read
   and released by this function after the move; the directory is created
   before the reserved file and stays when the write fails (Q52); no second
   capture exists.
2. `vibra-cli::approve::write`: `--write` answers the payload with
   `written: true`, `durable: true`, `path: "approvals/<target>.vibon"`,
   `previous` the state and identity of the approval found before the write
   (or `null`), and `approval` the new document's `{state: @current,
   identity}`, as two fields (Q61); `SUPPORTED` of the write arm flips. The
   human format prints the path and both identities.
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
| `ATK-approve-write-expect-revision` | negative | `approve @gate --write --expect-revision R` after a cooperating `edit … --write` advanced the tree to `R2`; then with `R2` | `@tool.stalePlan`, `written: false`, `approvals/gate.vibon` unchanged; with `R2` the approval is written | Q40: "`approve --write` is a writer like the others and goes through the one commit gate"; Q14 |
| `ATK-approve-write-approval-changed-before-replay` | negative | `approve @gate --write` with a hook that replaces `approvals/gate.vibon` (and, in a second run, `approvals/other.vibon`, which the pin does not name) between the capture and the replay | each is `@tool.stalePlan` with nothing written: the approval documents were read through the recording view and their digests are replayed; a hook that reads an approval beside the tree records no digest, the write proceeds, and the test fails | Q51: "the approval documents included"; Q40 |
| `ATK-approve-write-interrupted` | negative | `approve @gate --write` killed after the reserved file is flushed and before its move; then `check`; then `approve @gate --write` again; and separately a hook that fails the one move | after the kill `check` reads the tree as it is, states the old approval, and the leftover `approvals/.gate.vibon.vibra-publish` is no record; the second write removes the leftover and writes; under the failing hook the result is `@command.operationalFailure` with `@project.ioError` related to the document, `written: false`, `durable: false`, and the old approval stands | Q47; Q15: the stated limit; Q7: "every other entry is ignored" |
| `ATK-approve-write-oversized-refused` | negative | `approve @gate --write` with a hook that makes the result render to 17 MiB, then one that makes it render to 1 KiB under the bound while the one move fails | the exhausted envelope with `written: false` and `limits.reached: ["outputBytes"]`; no reserved file was created; `approvals/gate.vibon` unchanged; with the hook removed the same command writes; under the second hook the failure envelope is emitted whole, since the worst result was rendered before the move | Q58: "every writing command, `approve --write` included, renders the largest result the write can end with into the bounded sink before its first move" |
| `ATK-approve-write-creates-no-grant` | negative | the write with the broker hook | zero `Context::new` calls; the written document holds digests and identities only | 06: decoding a document "MUST NOT restore a live grant" |
| `ATK-approve-write-through-publisher` | positive | the write with the write-site test of step 19 and the lock-recording hook | `write_approval` is the one caller of `apply`'s approval destination; the exclusive hold over the package set was taken before the check's first read and released by `write_approval` after the move; a package held by another process is `@project.busy` and nothing is written | architecture, I9; Q17, Q56 |
| `ATK-approve-write-not-by-plan` | negative | `edit replace @gate.tally.count.do … --write` and `fmt --write` on the copy after a pinned file changed and `check` states the approval stale | no approval is written or changed by either; each states the stale approval in its `approvals` and names it in `voids` where it voids one (the `lint --write` arm is step 34's row `ATK-lint-write-writes-no-approval`) | Q8: "Creating or replacing an approval is its own operation" |
| `ATK-approve-write-two-targets` | positive | a copy with a second binary target; `approve @other --write` | `approvals/other.vibon` written; `approvals/gate.vibon` unchanged | Q7: "One `@approval.v2` record per approved target" |
| JSON validates | positive | every envelope | validates | 05 |

## Diagnostics and schema changes

Codes: `@project.staleApproval` and `@tool.actionDenied` (under a pin),
`@tool.stalePlan` (the expected revision, a replayed observation),
`@project.busy`, `@project.ioError` (a move or a flush that failed),
`@tool.limitExceeded` (the bound). Schema: none new; `written`, `durable`,
`path`, and `previous` of the `approve` payload are produced for the first
time.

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
      definition in `edit/apply.rs` and one call site, in
      `approve_write.rs`; the report quotes the gate items `write_approval`
      passes before its move.
- [ ] The report shows the directory row, the interrupted-write row, and
      the oversized row on each platform of the workflow.
- [ ] The validation commands exit 0.
