# Step 30: edit-rename

Kind: vertical. `vibra edit rename SUBJECT NEWNAME [--write]`: one
resolved renameable identity, every token resolution binds to it edited,
collisions and shadowing reported, the nominal and claim changes and the
approvals voided listed; a rename over several documents is written
document by document under one exclusive hold, with a true result.
Depends on: 19, 29.
Crates: `vibra-workspace`, `vibra-cli`, `conformance/cases`.

## Prerequisites

- Read: [05 Transactional edit plans](../../../../spec/05-tooling.md#transactional-edit-plans)
  ("Rename rejects…"); [05 Command surface](../../../../spec/05-tooling.md#command-surface)
  (`edit rename`, `NEWNAME`); [01 Declarations](../../../../spec/01-source-language.md#declarations)
  (shadowing); [02 Declared types](../../../../spec/02-type-system.md#declared-types);
  [architecture](../architecture.md) "The principle";
  [questions](../spec-questions.md) Q10, Q15, Q19, Q49.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-resolve/src/snapshot.rs:151` | `pub struct ResolvedReference` | every token bound to the subject |
| `crates/vibra-resolve/src/identity.rs:192` | `pub struct DeclarationId` | the identities before and after |
| `crates/vibra-syntax/src/source/keyword.rs:37` | `pub const TOP_LEVEL` | reserved words `NEWNAME` may not be |
| `crates/vibra-types/src/stdlib/roles.rs:19` | `pub enum Role` | the prelude names `NEWNAME` may not be |

From 11, 17, 19, 29: the builder, the staging and report of the operations,
`apply`, the reference records. Proposed: `edit::rename::plan_rename`,
filled into the operation table of step 02; `vibra-cli::edit::rename::run`.

## Files owned

- `crates/vibra-workspace/src/edit/rename.rs`
- `crates/vibra-workspace/tests/it/edit_rename.rs`
- `crates/vibra-cli/src/edit/rename.rs`
- `crates/vibra-cli/tests/it/edit_rename.rs`
- the case directories of the matrix below

## Ordered tasks

1. Subject: an atom that names a declaration with an identity in a local
   unit (Q17, Q19): a target of the root project, `@tests`, or the library
   target of a `@path` dependency beneath the root; a top-level
   declaration, a member, a case, an associated type, a choice of an `impl`
   block. A subject that names no identity (a section slot, a name that is
   a field), a module, `_`, a `@std` or vendored entity, a recovered node:
   invalid input. `NEWNAME`: one
   valid identifier that is not a reserved word or a prelude name, else
   invalid input; the casing convention is `@style.casing` in
   `resultingDiagnostics`, never a refusal.
2. The edits: the declaration's name token and every reference token
   resolution binds to the identity, in every local module (`@tests`
   included), each a one-token edit; an atom or string equal to the name
   is untouched.
3. The staged snapshot is checked and reported as step 17 reports every
   operation: a collision or a shadowing the new name causes appears as
   `@name.redeclaration` (or the applicable name code) in
   `resultingDiagnostics`, result `@command.diagnostics`, the plan
   returned; with `--write` it is written with `applied: true` (Q45). The
   binding map of every local module is compared before and after: every
   reference bound to a declaration before is bound to the same
   declaration (by identity, with the renamed anchor substituted) after,
   unless a resulting `@name.redeclaration` or `@name.reservedDeclaration`
   names the declaring names of the declarations it was and is bound to;
   any other change of a binding makes the plan ill-formed,
   `@tool.invalidPlan` (Q42), whatever another module holds.
4. `postconditions`: `@nominal` for the renamed declaration and each
   member and `impl` block whose owner path changes; `@claim` for every
   declaration whose signature names it; `@witness` for every dependent;
   `voids` for every approval the staged snapshot voids (a rename reaching
   a pinned module, or changing the entry's claim).
5. `--write` through `apply` of step 19: every document of the plan is
   staged and moved in path order under one hold, each reported `written`;
   under `--expect-approval` a plan with a `voids` entry is
   `@tool.actionDenied` and nothing is written.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| every bound token is renamed | a use in the same module; in another module; in `@tests`; a member through its type; a case in a constructor and a pattern; an associated type with its choices and its label through a bound; against: an equal atom, an equal string, a name in a comment, a same-spelled local in another scope |
| every binding survives | the good rename; against: a rename that would rebind a reference (caught as a collision or by the binding-map comparison) |
| the report lists every void | a rename into `tests/`; against: a rename whose documents are all under `src/` |

## Test matrix

Cases are `edit` under `toolingV2` with an operation of kind `@rename`.

| Case id | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-TOOL-edit-rename-fn` | positive | `@app.math.double twice` with uses in two modules and a test | one edit per token: the declaration and each use; `documents` lists three files, each `@changed` | 05: "`edit rename` needs a subject atom that names a declaration with an identity" |
| `V2-TOOL-edit-rename-postconditions-nominal` | positive | the same | `postconditions` has two `@nominal` entries for `double`, the old identity ending and the new one beginning, `@witness` for each caller | 05: "A rename records any change of nominal or claim identity in `postconditions`" |
| `V2-TOOL-edit-rename-type-members` | positive | `@app.model.User Person` with members and an `impl` | `@nominal` entries for the type, each member, and the `impl` block's members | 02: "its anchor has … the type or interface it is nested in as owner path" |
| `V2-TOOL-edit-rename-claim-of-callers` | positive | the same | `@claim` for every declaration whose signature names `User` | 05: "A rename or move changes it, and the edit preview says so" |
| `V2-TOOL-edit-rename-interface-member` | positive | `@app.shape.Shape.area size`: two `impl` blocks in two modules, a call through a bound, a call on a concrete type, a default member no `impl` supplies | the interface member, each `impl` member the checker paired with it (`Facts::implementers`), and every token bound to them renamed; the default member untouched; result clean; bindings preserved | Q19 |
| `V2-TOOL-edit-rename-impl-member` | negative | one `impl` member renamed alone | that member's own tokens only; `@type.missingAbstractMember` and `@name.unknownSymbol` in `resultingDiagnostics` | 02: an implementation MUST supply every abstract member |
| `V2-TOOL-edit-rename-associated-type` | positive | `@app.source.Source.Item Element`: two `impl` blocks in two modules, a use inside each, a use through a bound (`Source(Item: I32)`) | the associated type, each choice resolution paired with it (`Facts::implementers`), and every token bound to them renamed; result clean; bindings preserved | Q19, Q65 |
| `V2-TOOL-edit-rename-associated-choice` | negative | one choice of an `impl` renamed alone | that choice's own name only; `@type.missingAbstractMember` and `@name.unknownSymbol` in `resultingDiagnostics` | 02: an implementation chooses every associated type; Q65 |
| `V2-TOOL-edit-rename-case` | positive | `Shape.circle` to `round` | the case and every constructor and pattern | Q19 |
| `V2-TOOL-edit-rename-bindings-preserved` | positive | the tree of `V2-TOOL-edit-rename-fn` | the host test compares the binding map before and after: every reference bound to the same declaration, the renamed anchor substituted | 05: "A rename edits the renamed declaration's name and every token bound to its identity, and no other" |
| `V2-TOOL-edit-rename-collision` | negative | to a name the module declares | `resultingDiagnostics` holds `@name.redeclaration`; `@command.diagnostics`; `applied: false` without `--write` | 05: "collisions" |
| `V2-TOOL-edit-rename-shadowing` | negative | a function to the name of a local binder of a body that calls it | `@name.redeclaration` in the plan | 05: "shadowing"; 01: "No declaration or binder may shadow a visible name" |
| `V2-TOOL-edit-rename-keyword` | negative | `NEWNAME` `endfn` | `@command.invalidInput` | 05: "keywords" |
| `V2-TOOL-edit-rename-prelude` | negative | `NEWNAME` `Option` | `@command.invalidInput` | 05: `NEWNAME` is "one valid identifier"; 01: a prelude name is `@name.reservedDeclaration` |
| `V2-TOOL-edit-rename-discard` | negative | subject `_` | `@command.invalidInput` | 05: "Rename rejects discards" |
| `V2-TOOL-edit-rename-recovered` | negative | a declaration inside an `@error` node | `@command.invalidInput` | 05: "generated nodes" |
| `V2-TOOL-edit-rename-private-access` | negative | a rename after which a path in another module resolves to a private declaration | `@name.privateAccess` in `resultingDiagnostics` | 05: "private-access violations" |
| `V2-TOOL-edit-rename-casing` | positive | `double` to `Double` | the plan with `@style.casing` as a warning in `resultingDiagnostics`; result `@command.ok` | 01: casing "by convention that `check` reports and no rule depends on" |
| `V2-TOOL-edit-rename-several-documents` | positive | a public declaration used in two other modules | three documents in the plan, `voids: []` | Q15 |
| `V2-TOOL-edit-rename-into-tests-voids` | positive | a declaration used in `tests/` under a current approval | the plan lists the test module among `documents` and the approval under `voids` with `kind: @file`; `@command.ok` | Q10: "the tool computes and states what changed"; Q49 |
| `V2-TOOL-edit-plan-rename-and-replace` | positive | `plan` with `{kind: @rename subject: @app.math.double name: "twice"}` and a `replace` of a caller's body | both composed in one plan; the rename's `@nominal` entries beside the body's `@witness`; the plan's `uses` show the callers' tokens bound to the renamed identity | Q1: the derived operations in a plan; this step owns the first executable rename |
| `V2-TOOL-edit-rename-no-identity` | negative | a subject that names no identity: the section slot `@app.math.double.do`, and a name that is a field | `@command.invalidInput` | Q19 |
| `V2-TOOL-edit-rename-std-invalid` | negative | `@std.str.length` | `@command.invalidInput` | 05: "no edit reaches a vendored tree"; Q19 |
| `V2-TOOL-edit-rename-path-dependency-under-dep` | positive | `@money.cents.cents` to `base`, `money` declared at `dep/money` | the declaration and its reference in that module, and the reference in the root package, rewritten | 05: "a module of a unit of the snapshot is local wherever it lies, for every command"; Q64 |
| `V2-TOOL-edit-rename-module-invalid` | negative | `@app.math` | `@command.invalidInput` | Q19 |
| `ATK-edit-rename-apply-one-module` | positive | `--write` of a rename whose uses are all in the declaring module | the one document replaced through the publisher; `applied: true`, `written: true` | 05: "replaced by one rename of its reserved file" |
| `ATK-edit-rename-apply-several` | positive | `--write` of the three-document plan; in a second run a hook fails the third move | the three documents replaced in path order; `applied: true`, every `written: true`; under the hook the first two are `written: true`, the third `false`, `applied: false`, `@command.operationalFailure` related to the third, and `resultingRevision` names the tree as it is | Q15; Q47 |
| `ATK-edit-rename-pinned-denied` | negative | `--write --expect-approval <pin>` of the rename into `tests/` | `@tool.actionDenied`, nothing written; the same line without the pin writes and reports the void | Q10, Q40 |
| `ATK-edit-rename-binding-guard` | negative | the host test: the collision check bypassed by a hook for a rename that rebinds a reference | the binding-map comparison reports the plan as `@tool.invalidPlan` and nothing is written | Q42 |
| JSON validates | positive | every envelope | validates | 05 |

## Diagnostics and schema changes

Codes: `@name.redeclaration`, `@name.privateAccess`, `@style.casing`,
`@tool.invalidPlan`; `@tool.actionDenied` through `apply` under a pin.
Schema: none new.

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

Read: all exit 0; `help` lists `edit rename` as supported.

## Stays unavailable

A rename that keeps a nominal identity (excluded by 05).

## Excluded

Imports (31); fixes (32).

## Completion evidence

- [ ] `conformance/rules.tsv` has one `active` row per case id.
- [ ] Every row of "Positions" has its case; the report maps each.
- [ ] The validation commands exit 0.
