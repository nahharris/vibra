# Step 31: edit-imports

Kind: vertical. `vibra edit imports PATH [--write]`: the `use`
declarations of one module sorted by path, `as` kept, comments kept with
their `use`, every import nothing in the module resolves through removed,
the required `@std.assert` import of a test module kept, resolution of
every remaining reference unchanged.
Depends on: 19.
Crates: `vibra-workspace`, `vibra-cli`, `conformance/cases`.

## Prerequisites

- Read: [05 Transactional edit plans](../../../../spec/05-tooling.md#transactional-edit-plans)
  ("Organizing imports changes the resolution of no remaining reference
  and no operand order"); [01 `use`](../../../../spec/01-source-language.md#use);
  [01 Canonical format](../../../../spec/01-source-language.md#canonical-format);
  [04 Tests](../../../../spec/04-programs-and-packages.md#tests) (the
  required import); [questions](../spec-questions.md) Q10, Q20, Q49.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-syntax/src/source/mod.rs:31` | `pub use declaration::{Atom, AtomPart, Declaration, Ident, Use}` | the typed view of a `use` |
| `crates/vibra-resolve/src/snapshot.rs:108` | `pub struct ResolvedImport` | the resolution the plan must keep |
| `crates/vibra-resolve/src/snapshot.rs:151` | `pub struct ResolvedReference` | which imports a reference resolves through |
| `crates/vibra-workspace/src/format_plan.rs:377` | `pub fn format_mode` | the path check of a module |

Proposed: `edit::imports::plan_imports`, filled into the operation table of
step 02; `vibra-cli::edit::imports::run`.

## Files owned

- `crates/vibra-workspace/src/edit/imports.rs`
- `crates/vibra-workspace/tests/it/edit_imports.rs`
- `crates/vibra-cli/src/edit/imports.rs`
- `crates/vibra-cli/tests/it/edit_imports.rs`
- the case directories of the matrix below

## Ordered tasks

1. `PATH`: a module of the root project's units, else invalid input.
2. The plan: the import block (the leading `use` declarations, each with
   the comments that belong to it, Q20) with every `use` no reference,
   pattern, row, `impl` target, or type of the module resolves through
   removed, except a test module's import of `@std.assert`, then
   reordered by the UTF-8 bytes of the paths; one edit over the block; a
   block already sorted with nothing unused gives an empty plan, `changed`
   false in the human format and `edits: []`. The resolver's references
   decide what is used: a name that appears in a comment or a string is
   not a use.
3. The staged check must give the same `references` as the capture's for
   every remaining reference, asserted by the step; `postconditions` is
   empty, since identities are per declaration, a module has no claim and
   no witness, and an imports edit changes no declaration's bindings;
   `voids` lists every approval the staged snapshot voids (a pinned module's
   block changed).
4. `--write` through `apply`: a one-document plan always; under
   `--expect-approval` a plan with a `voids` entry is `@tool.actionDenied`.

## Test matrix

Cases are `edit` with an operation of kind `@imports`.

| Case id | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-TOOL-edit-imports-sorted` | positive | `use @std.str enduse`, `use @app.model enduse`, `use @std.core.Ordering enduse`, each used | one edit; the block in the order `@app.model`, `@std.core.Ordering`, `@std.str` | Q20 |
| `V2-TOOL-edit-imports-keeps-as` | positive | `use @billing.cents as money enduse`, used | the `as` kept | 05: "The formatter and the import organizer keep a written `as`" |
| `V2-TOOL-edit-imports-keeps-comment` | positive | a comment line directly before the second `use` | the comment moves with its `use` | Q20 |
| `V2-TOOL-edit-imports-already-sorted` | positive | a sorted block, every import used | `edits: []`; `@command.ok` | Q20 |
| `V2-TOOL-edit-imports-resolution-unchanged` | positive | the first row's tree | `resultingDiagnostics: []`; the host test compares the resolution's references before and after | 05: "Organizing imports changes the resolution of no remaining reference" |
| `V2-TOOL-edit-imports-removes-unused` | positive | `use @std.str enduse` with no reference through it | the `use` and its comment removed; `postconditions: []`: a module has no identity and no declaration's bindings change | Q20: "an import nothing in the module resolves through is removed" |
| `V2-TOOL-edit-imports-keeps-row-use` | positive | an import used only in a `performs` row; one used only in a pattern; one used only as an `impl` target; one used only in a type | each kept | Q20: the resolver's references decide |
| `V2-TOOL-edit-imports-keeps-assert` | positive | `tests/main.vib` whose `@std.assert` import no reference uses | kept; an unused `@std.str` import beside it removed | 04 Tests: "MUST contain an import that resolves to the module `@std.assert`" |
| `V2-TOOL-edit-imports-comment-is-not-a-use` | positive | an import whose name appears in a comment and a string only | removed | Q20 |
| `V2-TOOL-edit-imports-not-a-module` | negative | `project.vibon` | `@command.invalidInput` | 05 Command surface: `PATH` |
| `V2-TOOL-edit-imports-dependency` | negative | a file under `dep/` that no unit holds | `@command.invalidInput` | 05: "never vendored dependencies" |
| `V2-TOOL-edit-imports-path-dependency-under-dep` | positive | the module of `money`, declared at `dep/money`, with an import nothing resolves through | the import removed, as in a local module | 05: "a module of a unit of the snapshot is local wherever it lies, for every command"; Q64 |
| `V2-TOOL-edit-imports-pinned-voids` | positive | `tests/main.vib` with an unused import under an approval in force | the plan with the approval under `voids`; `@command.ok` | Q10, Q49 |
| `ATK-edit-imports-apply` | positive | `--write` | written through `apply`; a following `check` is accepted | 17 |
| `ATK-edit-imports-pinned-denied` | negative | `--write --expect-approval <pin>` on the pinned module | `@tool.actionDenied`; nothing written | Q10, Q40 |
| JSON validates | positive | every envelope | validates | 05 |

## Diagnostics and schema changes

Codes: `@tool.actionDenied` through `apply` under a pin. Schema: none new.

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

Read: all exit 0; `help` lists `edit imports` as supported.

## Stays unavailable

Nothing new.

## Excluded

Adding an import (`edit insert` of an import slot, step 17).

## Completion evidence

- [ ] `conformance/rules.tsv` has one `active` row per case id.
- [ ] The report quotes the test that compares the references before and
      after.
- [ ] The validation commands exit 0.
