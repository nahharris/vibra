# Step 38: fix-breadth

Kind: evidence. The fixes the review of step 37 found, each seen failing
first; the rulings on the rest.
Depends on: 37.
Crates: `vibra-diagnostics`, `vibra-workspace`, `vibra-cli`, `vibra-schema`,
`vibra-conformance`, `conformance/cases`, `docs/reference`.

## Prerequisites

- Read: `docs/roadmap/v0.0.2/m3/evidence/review-breadth.md` (written by
  step 37) and the integrator's rulings; the guides of the nine steps.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-interp/src/evaluate.rs:461` | `pub fn evaluate` | the evaluator |

The files owned below are those the findings can touch.

## Files owned

- `crates/vibra-diagnostics/src/registry.rs`
- `crates/vibra-diagnostics/src/diagnostic.rs`
- `crates/vibra-workspace/src/eval.rs`
- `crates/vibra-workspace/src/query/expansions.rs`
- `crates/vibra-workspace/src/query/index.rs`
- `crates/vibra-workspace/src/edit/rename.rs`
- `crates/vibra-workspace/src/edit/imports.rs`
- `crates/vibra-workspace/src/edit/fix.rs`
- `crates/vibra-workspace/src/edit/lint.rs`
- `crates/vibra-workspace/tests/it/eval.rs`
- `crates/vibra-workspace/tests/it/query_expansions.rs`
- `crates/vibra-workspace/tests/it/index.rs`
- `crates/vibra-workspace/tests/it/edit_rename.rs`
- `crates/vibra-workspace/tests/it/edit_imports.rs`
- `crates/vibra-workspace/tests/it/edit_fix.rs`
- `crates/vibra-workspace/tests/it/lint.rs`
- `crates/vibra-cli/src/eval.rs`
- `crates/vibra-cli/src/edit/rename.rs`
- `crates/vibra-cli/src/edit/imports.rs`
- `crates/vibra-cli/src/edit/fix.rs`
- `crates/vibra-cli/src/lint.rs`
- `crates/vibra-cli/tests/it/eval.rs`
- `crates/vibra-cli/tests/it/round_trip.rs`
- `crates/vibra-cli/tests/it/query_expansions.rs`
- `crates/vibra-cli/tests/it/query_index.rs`
- `crates/vibra-cli/tests/it/edit_rename.rs`
- `crates/vibra-cli/tests/it/edit_imports.rs`
- `crates/vibra-cli/tests/it/edit_fix.rs`
- `crates/vibra-cli/tests/it/lint.rs`
- `crates/vibra-schema/src/eval_payload.rs`
- `crates/vibra-schema/src/index.rs`
- `crates/vibra-schema/src/lint_payload.rs`
- `crates/vibra-schema/schemas/v2/payloads/eval.json`
- `crates/vibra-schema/schemas/v2/payloads/lint.json`
- `crates/vibra-schema/schemas/v2/index.json`
- `crates/vibra-schema/schemas/v2/query/expansions.json`
- `crates/vibra-schema/schemas/v2/query/index.json`
- `crates/vibra-conformance/src/eval.rs`
- `crates/vibra-cli/src/reference/mod.rs`
- `crates/vibra-cli/src/reference/data.rs`
- `crates/vibra-cli/src/reference/card.rs`
- `crates/vibra-cli/src/reference/examples.rs`
- `crates/vibra-cli/src/reference/card-template.md`
- `crates/vibra-cli/reference/examples/`
- `crates/vibra-cli/tests/it/reference.rs`
- `crates/vibra-schema/src/reference_payload.rs`
- `crates/vibra-schema/schemas/v2/payloads/reference.json`
- `docs/reference/README.md`
- `docs/roadmap/v0.0.2/m3/evidence/fix-breadth.md`
- the case directories of the fixes

## Ordered tasks

1. For each finding ruled a defect: a test or case written from the
   chapter that fails on the reviewed commit, then the least fix.
2. For each finding ruled a limit or accepted: a sentence in the evidence
   file.
3. A finding whose fix needs a file outside this list stops with the file
   and owner named.

## Test matrix

Written by the step from the findings; ids `V2-TOOL-fix-eval-*`,
`V2-TOOL-fix-rename-*`, `V2-TOOL-fix-index-*`, `ATK-fix-breadth-*`.

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| each defect | negative | the finding's probe | the chapter's behaviour; the test fails on the reviewed commit | the finding's sentence |
| no regression | positive | the suites of the nine steps | unchanged | execution model |
| eval and query round trip | positive | `query @app.temp.toF --include signature` then `eval` with the parameter's `typeInfo` copied from the signature record | the second command's argument decodes; the result is the value; this step is the first whose dependencies own both commands (15 and 16 through 29) | Q23: the two commands |
| reference and registry parity | positive | `reference diagnostics` after step 32 | the two `@safe` capabilities appear as the registry holds them; `reference commands` lists `edit fix` as supported | 07 Required coverage 2; Q38 |
| `ATK-fix-breadth-render-std-related` | negative | RB-01: `edit replace` of a body with `return I32.first(5i32)`, previewed and written | `@command.diagnostics` with the plan; its resulting diagnostic is the one `check` renders for the written tree, its related span in `@std.builtin` included; the write states `applied: true` | 05 Versioned envelope and results; Q45 |
| `ATK-fix-breadth-render-std-related-tree` | negative | RB-01: in a tree that holds that body, `edit rename`, `edit imports`, a `@format` plan, and `edit replace --write` of a sound body | each `@command.diagnostics` with the plan and the diagnostic `check` renders; the write writes and states `applied: true` | 05 Versioned envelope and results; Q45 |
| `ATK-fix-breadth-render-std-related-lint` | negative | RB-01: `lint` and `lint --write` beside a read of the private representation of a type of `@std.iter` | the plan of the repeated root's fix, with the diagnostic `check` renders for the result | 05 Versioned envelope and results; Q45 |
| `V2-TYPE-NAMES-type-parameter-shadows-type` | negative | RB-05: `fn keep(T)` in a module that declares a type `T` | `@name.redeclaration` at the parameter, related to the type's name | 01 Declarations; 07 Availability, discovery and resolution |
| `V2-TYPE-NAMES-type-parameter-shadows-import` | negative | RB-05: `fn keep(FsError)` in a module that imports `@std.fs.FsError` | `@name.redeclaration` at the parameter, related to the import's name | 01 Declarations |
| `V2-TYPE-NAMES-anonymous-type-parameter-shadows-type` | negative | RB-05, the same gap in a second binder: an anonymous `fn(T)` in a module that declares a type `T` | `@name.redeclaration` at the parameter, related to the type's name | 01 Declarations |
| `V2-TYPE-NAMES-anonymous-type-parameter-repeated` | negative | RB-05: an anonymous `fn(V V)` | `@name.genericRedeclaration` at the later parameter | 07 Availability, discovery and resolution |
| `V2-TYPE-NAMES-anonymous-type-parameter-inherited` | negative | RB-05: an anonymous `fn(U)` inside `fn keep(U)` | `@name.genericRedeclaration` at the parameter | 02 Generics |
| `V2-TYPE-NAMES-anonymous-type-parameter-prelude` | negative | RB-05: an anonymous `fn(Str)` | `@name.reservedDeclaration` at the parameter | 02 The prelude |
| `V2-TOOL-fix-rename-guard-beside-errors` | negative | RB-02: the host test renames `Thing` to `T` beside a `fn keep(T)`, with another module that holds nothing, a name error, a syntax error, or a type error | the same plan each time: the same edits, and `@name.redeclaration` at the parameter `T`, related to the renamed type's name | 05 Transactional edit plans; Q19 |
| `V2-TOOL-fix-rename-guard-shapes` | negative | RB-02: `edit rename` onto a type parameter beside a name error, onto a parameter the body calls, and onto a function of a `@tests` module | `@command.diagnostics` with the plan and the `@name.redeclaration` that states the changed binding | 05 Transactional edit plans; Q19 |
| `ATK-fix-breadth-rename-guard-seam` | negative | RB-02: the host test forces the rebind through the test seam, in each of those trees | `@tool.invalidPlan`, nothing written, whatever the other module holds | Q42 |
| `V2-TOOL-fix-rename-alias-and-bare` | negative | RB-03: a module that imports `@app.model.User` and `@app.model.User as U`; `User` renamed to `Person` | `User` in `takes` becomes `Person`, `U` stays, both locators change; the result is accepted | 05 Transactional edit plans |
| `V2-TOOL-fix-rename-alias-alone` | positive | RB-03: the alias alone | `U` stays, the locator changes; accepted | 05 Transactional edit plans |
| `V2-TOOL-fix-rename-two-aliases` | positive | RB-03: two aliases of one declaration | both aliases stay, both locators change; accepted | 05 Transactional edit plans |
| `V2-TOOL-fix-rename-alias-and-path` | positive | RB-03: an alias and a path reference `model.User` in one module | the alias stays; `model.Person` and the locator change; accepted | 05 Transactional edit plans |
| `V2-PROJECT-test-missing-assert-import-beside-unknown-assert` | negative | RB-13: a test that uses `assert.equal` in a module with no import of `@std.assert` | `@name.unknownSymbol` at `assert` and `@module.missingRequiredImport` at the test's name, with its safe fix | 07 Availability, discovery and resolution |
| `V2-PROJECT-test-missing-assert-import-beside-name-error` | negative | RB-13: a test module with no import of `@std.assert` beside a name error of another module | the name error and `@module.missingRequiredImport` with its safe fix | 07 Availability, discovery and resolution |
| `ATK-fix-breadth-missing-import-beside-errors` | negative | RB-13: that test module in a clean tree and beside a name, type, or syntax error of another module | `@module.missingRequiredImport` with one fix in each | 07 Availability, discovery and resolution |
| `ATK-fix-breadth-missing-import-lint` | negative | RB-13: `lint --write` on the test that uses `assert` with no import | the import inserted; `check` accepts | 05 Command surface (`lint`); Q21 |
| `V2-TOOL-fix-imports-beside-errors` | negative | RB-04: `edit imports tests/t.vib` of the review's test module in a clean tree and beside a name, type, or syntax error of another module | the same plan in each: the block sorted, `use @std.assert enduse` kept; each write leaves that block | 05 Transactional edit plans; Q20 |
| `V2-TOOL-fix-rename-path-dependency` | negative | RB-06: `edit rename @util.n.one uno --write` where `util` is a `@path` dependency beneath the root | `util/src/util/n.vib` and `src/app/m.vib` change; `check` accepts | 05 Transactional edit plans; Q17, Q19 |
| `V2-TOOL-fix-rename-path-dependency-chain` | negative | RB-06: a second `@path` dependency that imports the first | its module changes with the first's and the root's; `check` accepts | Q17, Q19 |
| `V2-TOOL-fix-rename-path-dependency-voids` | negative | RB-06: that rename beside an approval of a binary target | `voids` names the approval, cause `@file` `util/src/util/n.vib` | 05 Transactional edit plans |
| `V2-TOOL-fix-rename-entry` | negative | RB-18: `edit rename @app.main.main start` with a canonical project file | the plan holds `project.vibon` and `src/app/main.vib` with no resulting diagnostic; the write rewrites the `entry` atom; `check` accepts | 05 Transactional edit plans; Q19 |
| `V2-TOOL-fix-rename-entry-whole-document` | negative | RB-18: the same rename with the review's project file on one line | one edit of `project.vibon` from offset 0, its replacement the canonical file with `entry: @app.main.start` | 05 Transactional edit plans |
| `V2-TOOL-fix-rename-entry-voids` | negative | RB-18: the rename beside a current approval of the target | `voids` names the approval with the causes a fresh `check` states | 05 Transactional edit plans |
| `V2-TOOL-fix-rename-effects-entry` | negative | RB-18: `edit rename @app.main.Log Journal` where `effects` names the local operation interface `Log` | the `effects` atom becomes `@app.main.Journal`; `check` accepts | 05 Transactional edit plans; Q19 |
| `V2-TOOL-fix-imports-insert-composed` | negative | RB-20: `edit plan` of an insert of `fn four` into a module and `imports` of it, where the block changes and where it does not, in either order; an insert beside a `replace` of a body | each plan valid; the write holds the new function and the organized block | 05 Transactional edit plans; Q18 |
| `V2-TOOL-fix-imports-insert-use-invalid` | negative | RB-20: an insert of a `use` beside `imports` of the same module, in both trees and either order | `@tool.invalidPlan`, nothing written | 05 Transactional edit plans; Q42 |
| `ATK-fix-breadth-missing-import-assert-bound` | negative | RB-12: a test module that declares `fn assert` and has no import of `@std.assert` | `check` reports the diagnostic with `fixes` empty; `lint` answers `plan: null`; `lint --write` leaves the tree unchanged | 07 Diagnostics are a language surface |

## Diagnostics and schema changes

None unless a finding names one.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-diagnostics -p vibra-syntax -p vibra-fmt -p vibra-resolve -p vibra-ir -p vibra-interp -p vibra-types -p vibra-host -p vibra-workspace -p vibra-schema -p vibra-cli -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
pwsh -NoProfile -File conformance/tools/revisions.ps1 -Root conformance/cases -Check
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0.

## Stays unavailable

Unchanged.

## Excluded

Findings against identity, the focused edit lane, or the focused queries.

## Completion evidence

- [ ] `evidence/fix-breadth.md` maps every finding.
- [ ] Each fix's test was seen failing on the reviewed commit.
- [ ] The validation commands exit 0.
