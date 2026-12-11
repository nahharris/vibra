# Step 04: test-selector

Kind: vertical. The test selector is the atom of Q48 and Q59,
`@tests.math."adds one"`, in `vibra test`, in the `test` payload, in the
`@testRun.v2` observations, and in every document that prints a selector.
Nothing keeps the old form `@tests.math::"adds one"`. The 118 case files
holding 139 selectors are rewritten by a script and counted.
Depends on: 03.
Crates: `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`,
`conformance/cases`, `conformance/tools`.

## Prerequisites

- Read: [05 Tests and selection](../../../../spec/05-tooling.md#tests-and-selection)
  as the batch leaves it; [05 Command payloads](../../../../spec/05-tooling.md#command-payloads)
  (`TestItem.name`); [07 Persistent observations](../../../../spec/07-diagnostics-and-conformance.md#persistent-observations)
  (`@testRun.v2`); [questions](../spec-questions.md) Q48, Q59.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-workspace/src/test_runner.rs:62` | `pub struct TestSelector {` | the selector type |
| `crates/vibra-workspace/src/test_runner.rs:75` | `pub fn parse(text: &str) -> Result<Self, InvalidSelection> {` | the parser of the old form, replaced |
| `crates/vibra-workspace/src/test_runner.rs:108` | `impl fmt::Display for TestSelector {` | the printer of the old form, replaced |
| `crates/vibra-cli/src/test.rs:57` | `Some(operand) => match operand.to_str().map(TestSelector::parse) {` | where the command line's operand is read |
| `crates/vibra-schema/src/test_payload.rs:130` | `pub struct TestItem {` | the `name` field, which becomes an atom |
| `conformance/cases/CONTRACT/V2-CONTRACT-unused-effect-test/test-run.vibon:5` | `@tests.run` | one of the 118 observations the script rewrites: its `name` field spells the old selector |
| `conformance/tools/revisions.ps1:1` | `<#` | the model of a corpus-wide rewriting script |

Proposed: `TestSelector::parse` reads one atom whose parts before the last
are words, the first `tests`, and whose last part is a string;
`Display` prints the atom's canonical text; `conformance/tools/selectors.ps1`
rewrites the observations once and is then deleted in the same step (the
report keeps its text).

## Files owned

- `crates/vibra-workspace/src/test_runner.rs`
- `crates/vibra-workspace/tests/it/test_runner.rs`
- `crates/vibra-cli/src/test.rs`
- `crates/vibra-cli/src/test/tests.rs`
- `crates/vibra-cli/tests/it/test_command.rs`
- `crates/vibra-schema/src/test_payload.rs`
- `crates/vibra-schema/tests/it/test_payload.rs`
- `crates/vibra-schema/schemas/v2/payloads/test.json`
- the `test-run.vibon` observations under `conformance/cases/`
- the case directories of the matrix below

## Ordered tasks

1. `TestSelector::parse`: the operand is lexed as one atom by the reader of
   step 03; its parts before the last must be words, the first `tests`, and
   its last part a string; anything else is invalid input (exit 2, no
   diagnostic), the old form included. `Display` prints the canonical text,
   so the selector round-trips. Invariant: one parser, the reader's; no
   string splitting.
2. The `test` payload's `TestItem.name` is an `Atom` (the canonical text in
   JSON, as every atom is rendered); the schema says so; the `approvals`
   list of the payload and the approval document's `selection` (step 14)
   use the same atom.
3. The observations: a script rewrites every `name: "@tests.m::\"n\""`
   field of a `test-run.vibon` under `conformance/cases/` to
   `name: @tests.m."n"`, counts the files and the fields it changed, and the
   counts (118 files, 139 fields on the tree this plan was written against)
   are in the report; `revisions.ps1 -Check` passes afterwards, since the
   `revision` fields do not change. Invariant: the script changes the one
   field and nothing else; a `git diff --stat` shows the 118 files.
4. The chapter's sentence and the `@testRun.v2` example are those step 01
   wrote; the host tests of `vibra-cli` and `vibra-workspace` that spell a
   selector are rewritten.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| one selector everywhere | the command line; the payload's `name`; an observation; against: the old form, a selector whose last part is a word, one whose first part is not `tests` |

## Test matrix

| Case id | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-TOOL-selector-atom-accepted` | positive, `workspaceTest` | `test '@tests.main."counts"'` (PowerShell quoting) | one item, `name: @tests.main."counts"` in the observation | 05: "A test selector is one atom" |
| `V2-TOOL-selector-atom-old-form-invalid` | negative, host test of `vibra-cli` | `test '@tests.main::"counts"'` | `@command.invalidInput`, exit 2 | 05: "A malformed selector is invalid input" |
| `V2-TOOL-selector-atom-word-last-invalid` | negative, host test of `vibra-cli` | `test @tests.main.counts` | `@command.invalidInput` | 05: "the test's name as a string part" |
| `V2-TOOL-selector-atom-not-tests-invalid` | negative, host test of `vibra-cli` | `test '@app.main."counts"'` | `@command.invalidInput` | 05: "the first is `tests`" |
| `V2-TOOL-selector-atom-round-trip` | positive, host test of `vibra-workspace` | the selector parsed and printed | the canonical text | 05 |
| observations rewritten | positive | `git grep -c '::\"' conformance/cases` | prints nothing; 118 files changed in the diff | Q59 |
| payload schema | positive | a `test` envelope | `tests[].name` validates as an atom string beginning `@tests.` and holding a string part | 05 Command payloads |
| JSON validates | positive | every envelope of the rows above | validates | 05 |

## Diagnostics and schema changes

Codes: none. Schema: the `test` payload's `TestItem.name` becomes an atom;
`@testRun.v2`'s `name` likewise.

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

Read: all exit 0; the corpus counts are unchanged but for the rows above.

## Stays unavailable

Nothing of this step.

## Excluded

Every other subject form (09); the approval document (14).

## Completion evidence

- [ ] `conformance/rules.tsv` has one `active` row per case id of this
      step.
- [ ] The report holds the rewriting script's text and the counts of files
      and fields it changed.
- [ ] `git grep -n '::\"'` under `conformance/cases`, `crates`, and
      `examples` prints nothing.
- [ ] The validation commands exit 0.
