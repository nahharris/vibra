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
| `V2-TOOL-fix-query-expansion-beside-name-error` | negative | the review's RB-07 tree: an interface member applied through `helper`, a test with an unresolved name | `references` at `helper` is `exact` and the index's one record; `calls` and `applications` hold the index's facts with the status of Q34; the same with the name error in a header of `@app` | Q34: "computed from the records the index reads by the builders the index uses" |
| `V2-TOOL-fix-query-expansion-equals-index` | negative | the RB-07 tree with a name error, and with a type error in another body | each of `references`, `members`, `calls`, `applications` at a function, an interface, its member, and the module is the index's records filtered by the subject | Q34: "`references`, `members`, and `declarations` are the index's records filtered by the subject"; "every fact both state is the same in both" |
| `V2-TOOL-fix-query-calls-interface-member` | negative | the review's RB-21 probe: `Source.first(7i32)` through the contract | `calls` and `applications` at `@app.m.Source.first` hold the one `@contract` fact; at the member of the `impl` block the static selection chose, `calls` and `applications` hold the same fact, `exact`, equal to the index's records filtered by the entry's `id`, its `dispatch.selected`, and `references` is the exact empty list | 05: "An application applies a declaration when its `callee` is that declaration, its `dispatch.member` is, or its `dispatch.selected` is"; Q34; Q66 |
| `V2-TOOL-fix-query-calls-from-impl-member` | positive | an `impl` member whose body calls the top-level `helper`, which nothing else calls | `calls` and `applications` at `helper` hold that one `@function` application, `exact`, equal to the index's records filtered by `helper`, which state it in the `facts` of the member's entry | 05: "They hold the applications of every body of the local package, the bodies of `impl` members included, which the index states in the `facts` of each member's entry"; Q34; Q66 |
| `V2-TOOL-fix-query-members-module` | negative | the review's RB-23 probe: `members` at a module | the declaration records of the module's top-level declarations, equal to the index filtered | Q34: "for a module its top-level declarations (the records whose `module` it is and that have no `owner`)" |
| `V2-TOOL-fix-index-no-body` | negative | the review's three records: an abstract member, an interface, a type with no `where` predicate; and a module value whose initializer applies a function | the three records' `effects` and `applications` are `null`; the module value states its application | 05: "the declaration has a body and its own body was checked to its end" |
| `V2-TOOL-fix-index-unparsed-module` | positive | the review's RB-08 probe: the RB-07 module beside `src/app/bad.vib`, which does not parse; then two positions in the sound module | the subject's identity and the revision stated; the index and every expansion `unavailable`; at `helper()` the role `@codeReference` and the identity of `helper`, `exact`; at its parenthesis the observed type `@i32` and the application, `exact` | 05: "A module that does not parse leaves no list over the package known"; Q67 |
| `V2-TOOL-fix-index-plan-unparsed-module` | positive | the review's RB-19 probe: `edit replace` of a body beside a module that does not parse | `complete: false`, `postconditions` and `voids` empty, the `resultingDiagnostics` the syntax diagnostics of that module | 05: "the state before or the staged one holds a module that does not parse"; Q67 |
| `V2-TOOL-fix-index-pin-unparsed-module` | positive | the same plan under `--expect-approval` of the target's current approval, as a preview and with `--write` | `@tool.actionDenied`, nothing written | 05: "a mutating command whose result would void it is refused as `@tool.actionDenied` with nothing written"; Q67 |
| `V2-TOOL-fix-index-claim-beside-unparsed-module` | positive | the RB-19 binary tree approved, then `src/app/bad.vib`, which does not parse and which no module imports | `approve` states the entry's claim and the approval `@current` | 05: "the entry's claim, where its closure holds no module that does not parse"; Q67 |
| `V2-TOOL-fix-index-claim-unparsed-closure` | negative | the binary tree approved, then its entry module importing a module that does not parse, directly and through `@app.mid` | `check`, `approve`, and `run` state the approval `@stale` with a `@claim` cause and no claim; `approve --write` writes no approval; an edit pinned to the approval is refused | 05: "An entry whose closure holds such a module has no claim"; Q67 |
| `V2-TOOL-fix-index-claim-unparsed-effects` | negative | a binary target with `effects: [@app.ops.Log]`, approved, then `src/app/ops.vib`, which no `use` names, made unparsable; and a library target beside the binary whose module is made unparsable | the first: no claim, `check`, `approve`, and `run` state the approval `@stale` with a `@claim` cause; the second: the approval stays `@current` and the claim is stated | 05: "the module of each interface the target's `effects` names"; Q67 |
| `V2-TOOL-fix-index-two-forms` | positive | a tree with an interface, an `impl`, a checked `fn`, and a `proc` | the `id` of each declaration record and the `from` and `to` of each reference record of the payload's `index` member are, in order, those the canonical `@index.v2` document writes | 05: "The canonical `@index.v2` VIBON document defines the index"; 05: "the records of each list in the same order" |
| `V2-TYPE-NAMES-parameter-member` | negative | the review's RB-11 module: `T.first(value)` under `given {T: Source}` | one `@name.unknownSymbol` at `first`, related to the type parameter `T`; no `@runtime.invalidCheckedProgram` | 02: "A member is called through its path"; 07: "a name that resolves to nothing: a path part" |
| `V2-TYPE-NAMES-parameter-unknown-member` | negative | the same with `T.second(value)`, a member `Source` does not have | one `@name.unknownSymbol` at `second`, related to `T` | the same |
| `V2-TYPE-NAMES-interface-member-through-path` | positive | the same with `Source.first(value)` | `check` accepts; the application at its parenthesis is `@contract` with dispatch `closed` | 02: "A member is called through its path"; 05: the dispatch fact, "`closed` when the receiver is a type parameter in scope" |
| `V2-EFFECT-row-duplicate-thrice` | negative | the review's RB-24 module: `performs {StdoutText StdoutText StdoutText}` | two `@effect.duplicateRoot`, at the second and the third entry, each related to the first | 03: "names one interface twice, under any spelling, is `@effect.duplicateRoot` at the later entry"; 07: "each later entry, related to the first" |
| `V2-EFFECT-target-effects-duplicate-thrice` | positive | a binary target whose `effects` list names `@std.io.StdoutText` three times | two `@effect.duplicateRoot` in `project.vibon`, at the second and the third entry, each related to the first | 07: "each later entry, related to the first" |
| `ATK-fix-breadth-lint-repeats-once` | negative | the trees of the two cases above under `lint`, then `lint --write` once | each diagnostic has its one fix; one plan edits the one document; after one write `applied: true`, `accepted: true`, `check` reports nothing, and the row or list names the interface once | Q22: "one plan that holds every safe fix of the check's diagnostics"; 07: "each later entry, related to the first" |
| `V2-SRC-FMT-trailing-comment-top-level` | negative | the review's RB-14 module: `fn one … endfn // tail` and `fn two …` on the next line | `endfn // tail`, one blank line, then `fn two`; formatting the result again changes nothing | 01: "one blank line between top-level forms, which keep their written order"; 01: "a comment on a construct's line stays at the end of that line" |
| `V2-SRC-FMT-trailing-comment-then-own-line` | negative | the same with `// about two` on its own line directly above `fn two` | `endfn // tail`, one blank line, `// about two`, `fn two`; idempotent | 01: "an own-line comment that follows a form is separated from it by one blank line" |
| `ATK-fix-breadth-fix-after-trailing-comment` | negative | a test module beginning `use @app.ok enduse // tail` that misses `use @std.assert enduse`, under `lint --write` | the import inserted after it with one blank line between the two; `accepted: true`; `fmt` of the result changes nothing | 01: "one blank line between top-level forms"; Q22 |
| `V2-TOOL-fix-eval-one-budget` | negative | the review's RB-16 module: `g0` to `g19`, `Slow17` whose invariant calls `g17`, and `one17`, `three17`, `four17` | `once18` accepted and `once19` limited; `three17` and `four17` `@tool.limitExceeded` with `limits.reached: ["evalReductions"]`, `complete: false`; `one17` with one argument accepted | 05: "`m1Default` allows an `eval` 10,000,000 reductions"; Q26 |
| `V2-TOOL-fix-query-preview-sizes-its-write` | positive | the review's RB-15 tree at `n` = 16,700,000 and at `n` = 16,774,000, `lint` and `lint --write` on two copies | at the first size both answer the plan of one document, `accepted: true`; at the second both answer the exhausted envelope, `limits.reached: ["outputBytes"]`, nothing written | 05: "the largest result the write can end with would exceed `outputBytes`, for a preview as for the write"; Q58 |
| `ATK-fix-breadth-card-await` | positive | the card template; the checked example `awaits.vib`; the review's RB-17 tree, a test module that awaits `m.work()` | the card says `await` is valid inside a `proc`, named or anonymous, or a `test`, and shows `awaits.vib`, which `check` accepts; `check` and `test` accept the test module, one test passed | 01: "`await expr` runs a plan. It is valid only inside a `proc`, named or anonymous, or a `test`" |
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
