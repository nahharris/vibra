# Step 34: lint

Kind: vertical. `vibra lint [TARGET] [--write]`: the check and one plan
holding every safe fix of its diagnostics, applied with `--write` as one
publication over every document it touches.
Depends on: 32.
Crates: `vibra-workspace`, `vibra-cli`, `vibra-schema`, `conformance/cases`.

## Prerequisites

- Read: [05 Command surface](../../../../spec/05-tooling.md#command-surface)
  (`lint`, the coverage of `check` and `lint`); [05 Command payloads](../../../../spec/05-tooling.md#command-payloads)
  (`lint`, as the batch leaves it); [05 Versioned envelope and results](../../../../spec/05-tooling.md#versioned-envelope-and-results)
  (the matrix); [questions](../spec-questions.md) Q10, Q15, Q21, Q22, Q40,
  Q47, Q49, Q50.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-cli/src/check.rs:182` | `pub fn run` | the target coverage `lint` shares |
| `crates/vibra-cli/src/check.rs:39` | `pub fn outcome` | the verdict `accepted` follows |

From 32: `applicable_fixes`; from 11: the builder; from 19: `apply`.
Proposed: `edit::lint::plan_lint`; `vibra-cli::lint::run`;
`vibra-schema::lint_payload::LintPayload`.

## Files owned

- `crates/vibra-workspace/src/edit/lint.rs`
- `crates/vibra-workspace/tests/it/lint.rs`
- `crates/vibra-cli/src/lint.rs`
- `crates/vibra-cli/tests/it/lint.rs`
- `crates/vibra-schema/src/lint_payload.rs`
- `crates/vibra-schema/schemas/v2/payloads/lint.json`
- `crates/vibra-schema/tests/it/lint_payload.rs`
- the case directories of the matrix below

## Ordered tasks

1. `plan_lint(capture, target)`: the check over the targets `check` would
   cover; every diagnostic with a `@safe` fix becomes an edit of one plan,
   sorted; two fixes on one span keep the first and report the second in
   `resultingDiagnostics`; `null` with no fix. The plan's `postconditions`
   and `voids` are those step 17 computes for any plan: a fix in a pinned
   module or in the project file lists the approval it voids.
2. The payload `{accepted, plan, applied, resultingRevision}`, the shared
   commit fields of every writer beside `accepted` (Q47, Q50): `accepted`
   is the verdict of the result the command wrote, or previewed, the check
   of the staged snapshot, so a safe fix that clears the only error gives
   `accepted: true`; the result and the exit follow the matrix of Q50 from
   the common write path (`@command.ok` for a clean written result,
   `@command.diagnostics` for one with errors, `@command.operationalFailure`
   for a move or a flush that failed); the exhausted form is `{accepted,
   plan: null, applied, resultingRevision}`.
3. `--write` applies the plan through `apply` and `vibra-cli::edit::write`
   as every edit does: every document staged and moved in path order under
   one hold, each reported `written` and `durable`, `applied` derived from
   `written`; under `--expect-approval D` the common path's `admit_result`
   refuses as `@tool.actionDenied` when the result voids `D`, and nothing
   is written, while a plan that voids another approval applies and lists
   it in `voids` (Q40).

## Test matrix

Cases are `workspaceCheck` trees run by the CLI tests.

| Case id | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-TOOL-lint-clean` | positive | a project with no diagnostic | `@command.ok`, `accepted: true`, `plan: null` | Q22 |
| `V2-TOOL-lint-two-fixes` | positive | a duplicate root in `src/` and a missing import in `tests/` | `accepted: false`, one plan with two edits over two documents, `@command.diagnostics` | Q22 |
| `V2-TOOL-lint-target` | positive | `lint @app` with the missing import in `tests/` | the plan omits `tests/`; `@tests` is not covered | 05: "`check @app` covers that target only, not `@tests`" |
| `V2-TOOL-lint-unsafe-left` | positive | a `@type.mismatch` and a duplicate root | the plan has one edit; the mismatch stays in the envelope | Q21 |
| `V2-TOOL-lint-pinned-voids` | positive | the missing import under an approval in force | the plan holds the fix and lists the approval under `voids` | Q10, Q49 |
| `ATK-lint-write` | positive | `lint --write` with one fix in one document, the only diagnostic | the document written through `apply`; `accepted: true`, `@command.ok`, exit 0, `applied: true`, `resultingRevision` the new tree's; a following `lint` is clean | 05; Q50: "`accepted` is the verdict of the result the command wrote" |
| `ATK-lint-write-several` | positive | `lint --write` with fixes in two documents, then with a hook that fails the second move | both written in path order, each `written: true, durable: true`, `applied: true`; under the hook the first `written: true`, the second `false`, `applied: false`, `@command.operationalFailure`, exit 3, status `unknown`, `@module.ioError` related to the second document, `resultingRevision` the revision a following `check` names, and the envelope validates against the `lint` payload's schema | Q15; Q47; Q50: the matrix through this entry point |
| `ATK-lint-write-pinned-denied` | negative | `lint --write --expect-approval <pin>` with the fix in `tests/`; then with a second approved target whose approval the fix voids while the pinned one stays current | `@tool.actionDenied`; nothing written; the second applies, its `voids` naming the other approval | Q10, Q40: the pin, not any `voids` entry, decides |
| `ATK-lint-write-writes-no-approval` | negative | `lint --write` on a copy of `examples/gate` after a pinned file changed and `check` states the approval stale | no approval is written or changed; the result states the stale approval in `approvals` and names it in `voids` where the fix voids one | Q8: "Creating or replacing an approval is its own operation" |
| JSON validates | positive | every envelope | validates | 05 |

## Diagnostics and schema changes

Codes: `@tool.actionDenied` through `apply` under a pin, `@module.ioError`
through `apply` on a failed move. Schema: the `lint` payload (new), with
`applied` and `resultingRevision` beside `accepted` and `plan`.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-workspace -p vibra-schema -p vibra-cli -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
pwsh -NoProfile -File conformance/tools/revisions.ps1 -Root conformance/cases -Check
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0; `help` lists `lint` as supported.

## Stays unavailable

After this step every command of the surface but `project *`, `build`,
and `mcp` is available.

## Excluded

New fixes.

## Completion evidence

- [ ] `conformance/rules.tsv` has one `active` row per case id.
- [ ] The validation commands exit 0.
