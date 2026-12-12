# Step 01: spec-batch

Kind: infrastructure, a specification prerequisite. The sentences of the
[specification batch](../spec-batch.md) are written into chapters 01, 02,
03, 04, 05, and 07, except the two `vibon` fences that need the atom
reader, which step 03 writes with the reader, and the three code-side
tables that the host tests compare with the chapters follow: the three new
codes enter the registry of `vibra-diagnostics`, and the new lines of the
command surface enter the inventory of `vibra-cli` as unsupported. No
command's behaviour changes.
Depends on: —.
Crates: `vibra-diagnostics`, `vibra-cli`.

## Prerequisites

- Read: the whole [specification batch](../spec-batch.md); the
  [questions](../spec-questions.md) it cites, as they bear on the
  chapters; [AGENTS.md](../../../../../AGENTS.md) "Specification changes";
  [architecture](../architecture.md) "The principle".
- The six chapters as they stand: [01](../../../../spec/01-source-language.md),
  [02](../../../../spec/02-type-system.md),
  [03](../../../../spec/03-effects.md),
  [04](../../../../spec/04-programs-and-packages.md),
  [05](../../../../spec/05-tooling.md),
  [07](../../../../spec/07-diagnostics-and-conformance.md).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-diagnostics/src/registry.rs:185` | `pub enum DiagnosticCode` | the three new codes |
| `crates/vibra-diagnostics/src/registry.rs:403` | `ProjectStaleLock => "@project.staleLock"` | the model of a registry row with its domain, level, and fix capability |
| `crates/vibra-cli/src/inventory.rs:90` | `const UNSUPPORTED: Line` | the model of an unsupported line |
| `crates/vibra-cli/tests/it/inventory.rs:37` | `assert_eq!(specified.len(), 24);` | the count of surface lines the test pins |
| `crates/vibra-cli/tests/it/inventory.rs:151` | `assert_eq!(expected.len(), 12, "{expected:?}");` | the count of profile rows the test pins; `reference` is pushed beside `help` |
| `crates/vibra-conformance/tests/it/diagnostic_registry.rs:15` | `const CHAPTER` | the test that compares the chapter's table with the registry |
| `crates/vibra-conformance/tests/it/spec_examples.rs:1` | `//! Every fenced example of the specification is read by the reader.` | the test that reads every new `vibon` fence |

Proposed: nothing new; three enum variants, three registry rows, and the
inventory lines `approve TARGET [--write]`, `reference KIND`, `edit replace
SUBJECT TEXT [--write]`, `edit insert SUBJECT TEXT [--write]`, `edit remove
SUBJECT [--write]`, `edit plan OPERATIONS [--write]`, each
`supported: false`.

## Files owned

- `docs/spec/01-source-language.md`
- `docs/spec/02-type-system.md`
- `docs/spec/03-effects.md`
- `docs/spec/04-programs-and-packages.md`
- `docs/spec/05-tooling.md`
- `docs/spec/07-diagnostics-and-conformance.md`
- `crates/vibra-diagnostics/src/registry.rs`
- `crates/vibra-cli/src/inventory.rs`
- `crates/vibra-cli/src/args.rs`
- `crates/vibra-cli/tests/it/inventory.rs`

## Ordered tasks

1. Apply every row of the batch to its chapter, sentence for sentence, the
   blocks and tables included, at the place the row names, except the two
   rows the batch marks as step 03's (the `@approval.v2` example with its
   introducing sentence, the `@testRun.v2` example): their fences spell an
   atom with a string part, which the reader of this step cannot read, and
   `spec_examples` reads every fence of the chapters. Invariant: the
   chapter reads as current status; no sentence says what used to be true,
   and no sentence of the batch is left out or reworded.
2. `vibra-diagnostics`: the variants `ProjectStaleApproval`,
   `ProjectBusy`, `ToolInvalidPlan`, each `@error`, fix capability `@none`,
   with the summary the batch gives its registry row. Invariant:
   `DiagnosticCode::ALL` lists them, and the registry test of
   `vibra-conformance` passes against the chapter's table.
3. `vibra-cli`: the inventory lines of the new surface, each unsupported,
   in the chapter's order; the three old `edit` lines move to their new
   places; the parser accepts each new line's words so that
   `every_parsed_command_has_an_inventory_row` holds, and a well-formed
   line of an unsupported command is `@command.unavailable` whatever its
   operands. `OPERATION_PROFILES` gains `("reference", "toolingV2")`; the
   test pushes `reference` beside `help`. The inventory test's counts
   become 24 lines and 12 profile rows. Invariant: `help` lists every line
   of the chapter's block with its support, and every existing CLI test
   passes unchanged.
4. `spec_examples` passes unchanged: this step adds no fence the current
   reader cannot read.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| the chapters and the code agree | the registry table against `DiagnosticCode::ALL`; the command surface against `LINES`; the profile table against `OPERATION_PROFILES`; against: one row of the batch left out, which fails the matching test |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| every row applied | positive | each row of the batch but the two of step 03 | its replacement is in the chapter at the place named, verbatim; the current sentence is gone | the batch |
| registry agrees | positive | `diagnostic_registry::*` | passes with the three codes | 07: "Every other mention of a code or its level MUST agree with it" |
| surface agrees | positive | `inventory::the_inventory_has_one_row_per_line_of_the_command_surface` | 24 lines, the inventory's rows equal | 05 Command surface |
| new lines unavailable | positive | `vibra --format json edit replace @a.b "x"`, `approve @a`, `reference card` | each `@command.unavailable`, exit 4, no diagnostic | 05: "A known command the tool does not yet support is unavailable" |
| profiles agree | positive | `inventory::the_operation_table_is_the_profile_table_of_the_chapter_and_help` | 12 rows plus `help` and `reference` | 07 Conformance profiles |
| fences read | positive | `spec_examples` | every fence of the chapters reads as before; the two fences of step 03 are not in the chapters yet | 07: "every example of this specification" |
| nothing else changes | positive | `cargo test -p vibra-cli -p vibra-diagnostics -p vibra-conformance` and the corpus runner | pass; the corpus counts are unchanged | the standing rule |

## Diagnostics and schema changes

Codes: `@project.staleApproval`, `@project.busy`, `@tool.invalidPlan`
enter the registry (Q9, Q56, Q42). Schema: none in this step; the
chapters describe the documents later steps implement.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-diagnostics -p vibra-cli -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0; the corpus counts are unchanged.

## Stays unavailable

Every command the batch adds; nothing becomes available here.

## Excluded

Every behaviour; this step makes the chapters say what the plan builds.

## Completion evidence

- [ ] A diff of each chapter against the batch shows every row applied and
      nothing else changed; the report lists each row with its line.
- [ ] `git grep -n "staleApproval\|ProjectBusy\|invalidPlan"
      crates/vibra-diagnostics/src` shows the three registry rows.
- [ ] The validation commands exit 0.
