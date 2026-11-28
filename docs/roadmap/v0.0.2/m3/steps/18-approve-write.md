# Step 18: approve-write

Kind: vertical. `vibra approve TARGET --write`: the approval document of
step 16 written through the publisher of step 17 to the one destination the
target's name derives, the `approvals/` directory created when it is
absent, after a renewal check in which this target's approval diagnostics
are set aside and every other error refuses; a separate operation that no
plan's `--write` implies.
Depends on: 16, 17.
Crates: `vibra-workspace`, `vibra-cli`.

## Prerequisites

- Read: [05 Snapshot, claim and witness identity](../../../../spec/05-tooling.md#snapshot-claim-and-witness-identity)
  (the approval paragraphs as the batch leaves them: "`approve --write`
  creates the directory when it is absent"); [05 MCP server](../../../../spec/05-tooling.md#mcp-server)
  ("A permission makes no grant, widens no resource scope, and replaces no
  target approval"); [architecture](../architecture.md) section 3, rows
  I9, I10, I14; [questions](../spec-questions.md) Q7, Q8, Q9, Q40, Q52.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-workspace/src/semantic.rs:85` | `pub fn check_snapshot` | the check the renewal runs, with this target's approval set aside |
| `crates/vibra-workspace/src/binding.rs:264` | `pub fn check` | the binding check whose recipes the written document names |

From step 16: `present::approval_document`; from 17:
`edit::apply::publish_approval`, the journal, the lock. Proposed:
`approve_write::write_approval`; `vibra-cli::approve::write::run`.

## Files owned

- `crates/vibra-workspace/src/approve_write.rs`
- `crates/vibra-workspace/tests/it/approve_write.rs`
- `crates/vibra-cli/src/approve/write.rs`
- `crates/vibra-cli/tests/it/approve_write.rs`

## Ordered tasks

1. `write_approval(workspace, target, expectations)`: the renewal check
   runs `check_snapshot` with the approval diagnostics of this target set
   aside (`@project.staleApproval` of its document, `@grant.invalidBinding`
   reported against its bindings) and every other error refusing as
   `@command.diagnostics`; with `expectations.approval` set, the existing
   approval's identity must equal it, else `@project.staleApproval` and
   nothing written; then the document of step 16 is computed from the
   checked snapshot and published through `publish_approval` under the
   write lock, as a one-document plan of step 17's publisher: the
   directory `approvals/` created through the scoped adapter when absent,
   the reserved file, the journal, the move; the commit point's second
   capture must equal the checked one, else `@tool.stalePlan`. Invariant:
   the destination is derived from the target's name; no edit plan is
   involved; the lock is taken; the directory is created before the
   journal and stays when the write fails (Q52).
2. `vibra-cli::approve::write`: `--write` answers the payload with
   `written: true`, `path: "approvals/<target>.vibon"`, and `approval`
   showing the previous state and the new identity; `SUPPORTED` of the
   write arm flips. The human format prints the path and the identity.
3. The sentence of the architecture: creating or replacing an approval is
   its own operation; `edit … --write`, `fmt --write`, and `lint --write`
   never write an approval, which `engine_writes.rs` of step 17 shows by
   the one call site of `publish_approval`.

## Test matrix

Host tests over a copy of `examples/gate` on every platform of the
workflow.

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-approve-write-creates-document` | positive | `approve @gate --write` on a copy with an empty `approvals/` | `approvals/gate.vibon` decodes to the presentation's bindings and the digests of every pinned file; a following `check` is accepted and names its identity; `written: true` | Q7, Q40 |
| `ATK-approve-write-creates-directory-once` | positive | `approve @gate --write` on a copy with no `approvals/` | the directory is created and the document written; a second `--write` creates nothing and replaces the document; a hook that fails the publish after the directory exists leaves the empty directory | 05: "`approve --write` creates the directory when it is absent"; Q52 |
| `ATK-approve-write-pins-dependency-files` | positive | the copy with its `@path` dependency `gate-pure` | `files` lists `project.vibon`, every module under `tests/`, `gate-pure/project.vibon`, and every module of `gate-pure`, and no module under `src/gate/` | 05: "every file the snapshot captures except the modules of the project's own targets" |
| `ATK-approve-write-then-stale` | positive | after the write, one test module byte changed, then one dependency module byte changed; `check` after each | `@project.staleApproval` related to the changed file each time | Q9 |
| `ATK-approve-write-refused-on-error` | negative | `--write` on a project with a type error | `@command.diagnostics`, nothing written, no lock remains | Q8 |
| `ATK-approve-write-renewal` | positive | after a binding's policy changed, so that `check` reports `@grant.invalidBinding`, `approve @gate --write` | the renewal sets that diagnostic aside, writes the new document, and a following `check` is accepted; the payload's `approval` shows the previous state `@stale` and the new identity | Q8: "a check in which every error but the approval diagnostics of this target refuses" |
| `ATK-approve-write-renewal-keeps-other-errors` | negative | the same with a type error in a module as well | `@command.diagnostics` with the type error; nothing written | the same |
| `ATK-approve-write-expected-mismatch` | negative | `approve @gate --write --expect-approval <another digest>` with a current approval | `@project.staleApproval`; the file unchanged | Q40 |
| `ATK-approve-write-expected-matches` | positive | the same option with the current approval's identity, after a binding change | written | Q40 |
| `ATK-approve-write-creates-no-grant` | negative | the write with the broker hook | zero `Context::new` calls; the written document holds digests and identities only | 06: decoding a document "MUST NOT restore a live grant" |
| `ATK-approve-write-through-publisher` | positive | the write with the write-site test of step 17 | `publish_approval` is the one call site; the lock was taken and released; the journal was written and removed; a leftover lock is `@project.ioError` and nothing is written | architecture, I9; Q17 |
| `ATK-approve-write-not-by-plan` | negative | `edit replace @gate.tally.count#do … --write`, `fmt --write`, and `lint --write` on the copy after a pinned file changed and `check` reports the approval stale | no approval is written or changed by any of them; each reports the stale approval in `voids` or `diagnostics` | Q8: "Creating or replacing an approval is its own operation" |
| `ATK-approve-write-two-targets` | positive | a copy with a second binary target; `approve @other --write` | `approvals/other.vibon` written; `approvals/gate.vibon` unchanged | Q7: "One `@approval.v2` record per approved target" |
| JSON validates | positive | every envelope | validates | 05 |

## Diagnostics and schema changes

Codes: `@project.staleApproval`, `@grant.invalidBinding`, `@tool.stalePlan`,
`@project.ioError`. Schema: none new; `written` and `path` of the `approve`
payload are produced for the first time.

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
- [ ] The report shows the directory row on each platform of the workflow.
- [ ] The validation commands exit 0.
