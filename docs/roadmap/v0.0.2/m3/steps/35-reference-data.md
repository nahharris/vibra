# Step 35: reference-data

Kind: vertical. `vibra reference KIND` for the four data kinds: the
grammar tables, the diagnostic registry, the command inventory, and the
published schemas, each rendered from the implementation's own tables at
the moment of the call and returned in the envelope; nothing generated is
committed, and `docs/reference/README.md` says what each kind is and how to
read it.
Depends on: 02.
Crates: `vibra-cli`, `vibra-schema`, `docs/reference`.

## Prerequisites

- Read: [M3 README](../README.md) "Reference documents";
  [05 Command surface](../../../../spec/05-tooling.md#command-surface)
  (`reference KIND`); [05 Command payloads](../../../../spec/05-tooling.md#command-payloads)
  (`reference`); [05 Schemas, delivery and exclusions](../../../../spec/05-tooling.md#schemas-delivery-and-exclusions);
  [07 Required coverage](../../../../spec/07-diagnostics-and-conformance.md#required-coverage) 2;
  [questions](../spec-questions.md) Q38, Q55.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-syntax/src/source/keyword.rs:21` | `pub const CONSTRUCTS` | constructs and closers |
| `crates/vibra-syntax/src/source/keyword.rs:86` | `pub const ADMISSIBLE_SECTIONS` | sections per construct |
| `crates/vibra-syntax/src/source/keyword.rs:158` | `pub const TAG_SETS` | tag sets |
| `crates/vibra-syntax/src/source/keyword.rs:76` | `pub const TYPE_HEADS` | type heads |
| `crates/vibra-diagnostics/src/registry.rs:185` | `pub enum DiagnosticCode` | the registry |
| `crates/vibra-cli/src/inventory.rs:386` | `pub fn capabilities` | the command inventory |
| `crates/vibra-schema/src/lib.rs:85` | `pub const COMMAND_RESULT_SCHEMA:` | the published schemas |

From step 02: `reference/mod.rs` with `SUPPORTED = false`, the `Reference`
payload variant. Proposed: `reference::{run, Kind}`, `reference::data`;
`vibra-schema::reference_payload::ReferencePayload`.

## Files owned

- `crates/vibra-cli/src/reference/mod.rs`
- `crates/vibra-cli/src/reference/data.rs`
- `crates/vibra-cli/tests/it/reference.rs`
- `crates/vibra-schema/src/reference_payload.rs`
- `crates/vibra-schema/schemas/v2/payloads/reference.json`
- `crates/vibra-schema/tests/it/reference_payload.rs`
- `docs/reference/README.md`

## Ordered tasks

1. `Kind`: `grammar`, `diagnostics`, `commands`, `schemas`, `card`,
   `examples`; any other operand is invalid input; `card` and `examples`
   answer `@command.unavailable` until step 36. The command takes no
   snapshot and reads no file of the workspace: `workspaceRevision` is
   `null`.
2. `data::grammar()`: a VIBON document with the reserved words, the
   constructs with their closers, the admissible sections per construct in
   canonical order, the tag sets, the type heads, and the expression words,
   laid out by the formatter's rules; `data::diagnostics()`: every code
   with level, domain, summary, and fix capability, in registry order;
   `data::commands()`: every capability of `help`; `data::schemas()`: a
   JSON object from each published schema id to the schema as embedded.
   Invariant: each is read from the table the entry points name, never
   from a copy.
3. `ReferencePayload {kind, format, text}` with `format` one of `vibon`,
   `json`, `markdown`; its schema; the exhausted form (`text: null`); the
   human format prints `text` alone, so `vibra reference grammar >
   grammar.vibon` writes the document.
4. `docs/reference/README.md`: one paragraph per kind, the command that
   produces it, and the sentence that nothing generated is committed
   (Q55). The test `reference::readme_names_every_kind` reads the file and
   finds each `Kind` named with its command line.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-reference-readme-kinds` | negative | one kind's paragraph removed from the README | `reference::readme_names_every_kind` fails naming the kind | README: every kind is documented |
| grammar complete | positive | `vibra --format json reference grammar` | every construct of `CONSTRUCTS` and every section of `SECTIONS` appears once; the text decodes and re-serializes to the same bytes | 07 Required coverage 2; 04 Decoded values and canonical bytes |
| registry complete | positive | `reference diagnostics` | one entry per code of the registry, in registry order, each with the capability the registry holds at this step; that the two `@safe` capabilities of step 32 appear is a row of step 38, which depends on both | 07: "Every code is produced by a focused case and has exactly one entry" |
| commands complete | positive | `reference commands` | one entry per line of the command surface, equal to `help`'s | 05 `CommandCapability`: "one per line of the command surface, in its order" |
| schemas complete | positive | `reference schemas` | one member per `schemaIds` entry of every supported command, each equal to the embedded schema | 05: "The toolchain MUST publish … JSON Schemas" |
| no snapshot | positive | `reference grammar` in a directory with no project, and with a tree whose `project.vibon` is malformed | the same text; `workspaceRevision: null` | 05: "a `reference` document is read from the toolchain's tables and from no workspace" |
| unknown kind | negative | `reference tables` | `@command.invalidInput` | 05 Command surface |
| card pending | positive | `reference card` before step 36 | `@command.unavailable` | 05 Command surface: a form not yet supported |
| JSON validates | positive | every envelope | validates against the `reference` payload | 05 |

## Diagnostics and schema changes

Codes: none. Schema: the `reference` payload (new).

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-schema -p vibra-cli --all-features
cargo run --locked --offline -p vibra-cli -- --format json reference grammar
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0; `git status --short docs/reference` prints nothing after
every command of the step has run.

## Stays unavailable

`reference card`, `reference examples` (36).

## Excluded

The card and the examples (36).

## Completion evidence

- [ ] `docs/reference/` holds `README.md` and nothing else.
- [ ] The README row was seen to fail on the removed paragraph.
- [ ] The validation commands exit 0.
