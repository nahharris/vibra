# Step 15: edit-operations

Kind: vertical. The written operations of Q1 as previews: `edit replace`,
`edit insert`, `edit remove`, and `edit plan`. A subject is resolved to a
slot, new text is parsed as exactly the kind of node the slot holds, the
staged snapshot is formatted and checked, every identity, row, admission
ceiling, and approval of the local units is recomputed, and the report is
written: postconditions, voids, documents, resulting diagnostics. An
ill-formed operation is invalid input; nesting slots are an invalid plan.
Applying is step 17.
Depends on: 06, 09, 11, 12.
Crates: `vibra-syntax`, `vibra-workspace`, `vibra-cli`, `vibra-conformance`,
`conformance/cases`.

## Prerequisites

- Read: [05 Transactional edit plans](../../../../spec/05-tooling.md#transactional-edit-plans)
  as the batch leaves it; [05 Command surface](../../../../spec/05-tooling.md#command-surface)
  (`SUBJECT`, `TEXT`, `OPERATIONS`); [05 Workspace queries](../../../../spec/05-tooling.md#workspace-queries)
  (the slot subjects); [01 Grammar](../../../../spec/01-source-language.md#grammar)
  (the section rules: order, at most once, `use` first, `do` last);
  [01 Declarations](../../../../spec/01-source-language.md#declarations);
  [01 Canonical format](../../../../spec/01-source-language.md#canonical-format)
  (the order of sections and groups the formatter writes);
  [04 Project file](../../../../spec/04-programs-and-packages.md#project-file);
  [architecture](../architecture.md) "The principle", section 3 "The
  preview", rows I10, I11, I13, I28; [questions](../spec-questions.md) Q1,
  Q10, Q17, Q18, Q19, Q31, Q42, Q44, Q45, Q48, Q49.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-syntax/src/document.rs:200` | `pub fn parse_source` | the reader the slot parser wraps |
| `crates/vibra-syntax/src/document.rs:145` | `pub fn parse_data` | the reader of a data slot's text |
| `crates/vibra-syntax/src/source/keyword.rs:21` | `pub const CONSTRUCTS` | the constructs and closers: the kinds a declaration slot holds |
| `crates/vibra-syntax/src/source/keyword.rs:86` | `pub const ADMISSIBLE_SECTIONS` | the sections each construct admits: the section slots that exist |
| `crates/vibra-syntax/src/source/section.rs:46` | `pub struct Construct` | a declaration's node, its sections, its nested items |
| `crates/vibra-syntax/src/source/section.rs:148` | `pub struct Section` | a section's keyword and operand spans |
| `crates/vibra-workspace/src/snapshot.rs:284` | `pub fn with_module_bytes` | staging a replacement, a creation, or a removal in memory |
| `crates/vibra-workspace/src/semantic.rs:85` | `pub fn check_snapshot` | the re-check of the staged snapshot |
| `crates/vibra-workspace/src/format_plan.rs:381` | `pub fn plan_format` | the formatting of a staged module |
| `crates/vibra-resolve/src/snapshot.rs:54` | `pub struct ResolvedDeclaration` | a declaration's identity and span |
| `crates/vibra-resolve/src/snapshot.rs:280` | `pub fn references` | the resolution a staged check gives |
| `crates/vibra-workspace/src/project.rs:568` | `pub fn project_schema` | the typed document a data slot is addressed in |

From steps 06, 11, 09, 12: `identity::identities`, `edit::plan::PlanBuilder`,
`approval::voided`. From step 02: the `mod slot;` seam of `vibra-syntax`,
the operation table of `edit::mod`, and the `edit replace`, `insert`,
`remove`, `plan` arms of the CLI. Proposed: `vibra_syntax::slot::{SlotKind,
parse}`; `edit::slot::{Slot, resolve}`; `edit::operations::plan`;
`vibra-cli::edit::{replace,insert,remove,plan}::run`;
`vibra-conformance::edit::EditHandler`.

## Files owned

- `crates/vibra-syntax/src/slot.rs`
- `crates/vibra-syntax/tests/it/slot.rs`
- `crates/vibra-workspace/src/edit/slot.rs`
- `crates/vibra-workspace/src/edit/operations.rs`
- `crates/vibra-workspace/tests/it/edit_slot.rs`
- `crates/vibra-workspace/tests/it/edit_operations.rs`
- `crates/vibra-cli/src/edit/replace.rs`
- `crates/vibra-cli/src/edit/insert.rs`
- `crates/vibra-cli/src/edit/remove.rs`
- `crates/vibra-cli/src/edit/plan.rs`
- `crates/vibra-cli/tests/it/edit_operations.rs`
- `crates/vibra-conformance/src/edit.rs`
- the case directories of the matrix below

## Ordered tasks

1. `vibra_syntax::slot::parse(kind, text)`: parses `text` as exactly one
   node of `kind`, or as the items of a container, consuming the whole
   text. The kinds and how each is parsed: a declaration kind of
   `CONSTRUCTS` (the text must be one construct of that kind and nothing
   after it); a section operand (the engine parses the keyword followed by
   the text as one section of the enclosing construct's kind, so a text
   that is two operands, that holds another section keyword, or that
   closes the construct is `Trailing`); a module fragment (zero or more
   top-level forms); the items of a `type`, an `interface`, or an `impl`
   (zero or more items the construct admits); a data value (`parse_data`,
   one value). A parse fault inside is `Syntax(diagnostics)` with spans
   into the text. Invariant: the result is the reader's own tree; nothing
   is tokenized a second way.
2. `edit::slot::resolve(capture, subject)`: a declaration subject to its
   construct's span; a test by its selector; an import by module and local
   name; an `impl` by owner and the anchor's spelling of its target, and
   its member or choice; a module to its file, existing or not (a unit
   root the module's atom maps into, else invalid input); a section to its
   operand span, or to an empty span at the canonical position when the
   section is absent and the construct admits it; a data slot by its field
   path into the decoded project document, a key in brackets selecting a
   target by `name`, a dependency by key, a grant by leaf, or a list entry
   by value. A subject in `@std` or under a vendored tree, a section the
   construct does not admit, a field that is no slot, a subject that
   resolves to nothing: `InvalidInput`; one that resolves to two slots:
   `Ambiguous`. Invariant: the slot's `kind` is the one `slot::parse` takes
   for it, so every text is parsed against the slot that holds it.
3. `edit::operations::plan(capture, operations)`: for each operation in
   order, resolve the slot and, for `replace` and `insert`, parse the text;
   stage: a replacement of the slot's span by the node's text; an insert at
   the end of the container's group (a `use` into the import block in
   sorted position; a section in canonical order; an item after the last
   of its group; a data item at the end of its list or dict) or the
   creation of a module file with the fragment as its text; a removal of
   the span, of the whole module, or of the data item. Two operations whose
   spans nest or overlap are `Planned::Invalid` with `@tool.invalidPlan`;
   two inserts into one container are staged in list order. The staged
   modules are formatted; the staged snapshot is checked;
   `resultingDiagnostics` holds the diagnostics of the affected modules
   and the project file; every identity of the local units, every
   declaration's complete row, every target's admission ceiling, and the
   approvals in force are recomputed on the staged snapshot, and the
   differences become `postconditions` (`@nominal`, `@claim`, `@witness`,
   `@effects`, `@admission`) and `voids`. `documents` lists each file with
   `change` and its exact-byte revision; `edits` one per staged change with
   its syntax identity and fingerprint; a created document's one edit has
   the identity `path#0-0` and the empty fingerprint. Invariant: every
   field of the report is derived from the two snapshots; no field reads
   the operation's text.
4. The CLI: `edit replace SUBJECT TEXT`, `edit insert SUBJECT TEXT`, `edit
   remove SUBJECT`, `edit plan OPERATIONS`, each a preview that answers
   the `edit` payload `{plan, applied: false, resultingRevision: null}`;
   `TEXT` and `OPERATIONS` are read as one canonical VIBON value each, else
   invalid input; a plan with a resulting error is `@command.diagnostics`
   and the plan is returned; one with warnings or none is `@command.ok`.
   The human format prints each edit as a unified diff of the document and
   the report as text. `SUPPORTED` flips for the four modules.
5. `EditHandler`: builds the operation list from the manifest's
   `operations` file and dispatches through the operation table of step
   02, so the handler serves every kind and no later step edits it;
   `expect.edit` is compared as the VIBON projection of the payload
   ([Q30](../spec-questions.md#q30-the-query-case-inputs-expectation-comparison)),
   `workspaceRevision` and `documents[].revision` rewritten by
   `revisions.ps1`.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| every slot is addressable | a `fn`, a `proc`, a member, a module value, a type, a case, an interface, an associated type, a test, an import, an `impl`, an `impl` member, a module, each section a construct admits, a target record, a grant, a dependency, an `effects` entry; against: a field of a record type, a local, a position, a section the construct does not admit, `@std`, a vendored module |
| the text is one node of the slot's kind, whole | a body, a section operand, a declaration, a fragment, items, a data value; against: a text that closes early, that is a section where a statement belongs, that is two declarations, that is two operands, that is a value of the wrong form |
| the report is computed | a body change (witness only); a signature change (claim and dependents); a row change (`@effects`); a ceiling change (`@admission`); a pinned file change (`voids`); a created and a removed document; against: nothing changed in a slot replaced by an equal text (an empty report, `edits: []`) |
| several operations are one unit | a signature with its call sites; a new module with a call into it; a rename beside a body change; against: two operations on nesting slots; two inserts into one container (ordered, not refused) |

## Test matrix

Cases are `edit` under `toolingV2`. `T` is a tree with `src/app/math.vib`
holding `fn double takes {n: I32} returns twice: I32 do return I32.add(n n)
endfn`, a model module with `type User`, a `proc` with a row, a test module,
a `@path` dependency `money`, and `approvals/app.vibon` in the rows that
say so.

| Case id | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-TOOL-edit-replace-body` | positive | `replace @app.math.double#do "return I32.mul(n 2i32)"` | one edit over the body section's operand; `resultingDiagnostics: []`; `applied: false` | 05: the written operation `replace` |
| `V2-TOOL-edit-replace-body-postconditions-witness-only` | positive | the same | `postconditions` holds `@witness` for `double` and each dependent and no `@nominal`, `@claim`, or `@effects` entry | 05: "Editing a body does not change it"; Q19 |
| `V2-TOOL-edit-replace-proc-body` | positive | a `proc` subject with an `await` in the new body within its row | the plan; no `@effects` entry | Q1 |
| `V2-TOOL-edit-replace-member-body` | positive | `@app.model.User.nameLength#do` | one edit over the member's body, laid out at the member's indentation | Q1 |
| `V2-TOOL-edit-replace-module-value` | positive | `@app.config.limit#be "10i32"` | one edit over the expression after `be` | Q1 |
| `V2-TOOL-edit-replace-returns` | positive | `@app.math.double#returns "twice: I64"` | one edit over the section's operand; `postconditions` holds `@claim` for `double` and `@witness` for it and its callers; `resultingDiagnostics` holds the callers' `@type.mismatch` where one results | Q1, Q19 |
| `V2-TOOL-edit-replace-takes-claim-postcondition` | positive | `#takes "{n: I64}"` | `@claim` for `double`; every caller's resulting diagnostic | 05 Claim: "public signatures with their binders and bounds" |
| `V2-TOOL-edit-replace-performs-postcondition-effects` | positive | `@app.io.copy#performs "{DirReadText DirWriteText}"` widening a row | `postconditions` holds `@effects` with `before` and `after` the canonical rows and `@claim` for the `proc` | Q19, Q49 |
| `V2-TOOL-edit-replace-requires-adds-section` | positive | `#requires "Ordered.greater(n 0i32)"` on a `fn` without one | the section is written in canonical order; `@claim` for the `fn` | Q1: "`replace` on an absent optional section writes it" |
| `V2-TOOL-edit-remove-requires` | positive | `remove @app.math.half#requires` | the section removed; `@claim` | Q1 |
| `V2-TOOL-edit-remove-returns-invalid` | negative | `remove @app.math.double#returns` | `@command.invalidInput` | Q1: "a required section removed" is ill-formed |
| `V2-TOOL-edit-replace-declaration-whole` | positive | `replace @app.math.double "fn double takes {n: I64} returns twice: I64 do return I64.mul(n 2i64) endfn"` | one edit over the whole construct; `@claim` and `@witness` for `double` | 05: "a whole declaration" |
| `V2-TOOL-edit-replace-declaration-renamed-nominal` | positive | the whole declaration replaced under a new name | `@nominal` with `before` for `double` and `after` for the new name; the callers' resulting `@name.unknownSymbol` | Q19 |
| `V2-TOOL-edit-replace-use` | positive | `replace @app.math::str "use @std.str as text enduse"` | the `use` replaced; the body references through `str` are resulting diagnostics | Q48 |
| `V2-TOOL-edit-replace-test` | positive | `replace @tests.math::"doubles" "test \"doubles\" do … endtest"` with no approval | the test replaced; `voids: []` | Q48 |
| `V2-TOOL-edit-replace-impl-member` | positive | `replace @app.model.User#impl(Printable).render#do "return value.name"` | the member's body replaced | Q48 |
| `V2-TOOL-edit-insert-declaration` | positive | `insert @app.math "fn triple takes {n: I32} returns t: I32 do return I32.mul(n 3i32) endfn"` | one edit appending after the last form; `@nominal` with `after` only | 05: `insert` |
| `V2-TOOL-edit-insert-use-sorted` | positive | `insert @app.math "use @std.str enduse"` | the `use` inserted into the import block in sorted position | Q1: "a `use` goes into the import block in sorted position" |
| `V2-TOOL-edit-insert-member` | positive | `insert @app.model.User "fn shout takes {user: Self} returns s: Str do … endfn"` | appended after the last member and before the `impl` blocks; `@claim` for `User` | 01 Canonical format: the groups; Q41 |
| `V2-TOOL-edit-insert-impl` | positive | `insert @app.model.User "impl Printable fn render … endfn endimpl"` | appended after the last `impl`; `@claim` for `User` | 05 Claim: "implementations with their choices" |
| `V2-TOOL-edit-insert-case-last` | positive | `insert @app.model.Shape "case square {side: F64}"` | appended as the last case; `@claim` for `Shape`; `@nominal` for the case | 02: the case order fixes discriminants; Q41 |
| `V2-TOOL-edit-insert-module-document-created` | positive | `insert @app.util "use @std.str enduse fn … endfn"` where no `src/app/util.vib` exists | `documents` holds `{path: "src/app/util.vib", change: @created}` with no `revision`; one edit `#0-0`; `@nominal` for the module and its declaration | Q12, Q13, Q49 |
| `V2-TOOL-edit-insert-module-nested-directory` | positive | `insert @app.deep.util "…"` where `src/app/deep/` does not exist | the created document's path under the new directory; the preview creates nothing | Q1: "created, with its directories" |
| `V2-TOOL-edit-remove-declaration` | positive | `remove @app.math.triple` | one edit removing the construct; `@nominal` with `before` only; a caller's resulting diagnostic | 05: `remove` |
| `V2-TOOL-edit-remove-module-document-removed` | positive | `remove @app.util` | `documents` holds `change: @removed`; `edits: []` for it; `@nominal` entries for its declarations | Q49 |
| `V2-TOOL-edit-remove-import` | positive | `remove @app.math::str` | the `use` removed; the resulting diagnostics of the references through it | Q48 |
| `V2-TOOL-edit-plan-signature-and-calls` | positive | `plan` with `#takes "{n: I64}"` on `double` and `#do` on its two callers | one plan over two documents, four edits, `resultingDiagnostics: []`, `@claim` for `double`, `@witness` for all three | Q1: "no well-typed intermediate state" |
| `V2-TOOL-edit-plan-new-module-and-call` | positive | `plan` with an `insert` of a new module and a `replace` of a body calling into it | `documents` with one `@created` and one `@changed`; no resulting error | Q1 |
| `V2-TOOL-edit-plan-rename-and-replace` | positive | `plan` with `{kind: @rename …}` and a `replace` | both applied in one plan; the rename's `@nominal` entries | Q1: the derived operations in a plan |
| `V2-TOOL-edit-plan-nested-slots-invalid` | negative | `plan` with `replace @app.math.double` and `replace @app.math.double#do` | `@tool.invalidPlan`, `@command.diagnostics`, plan returned, `applied: false` | Q18, Q42 |
| `V2-TOOL-edit-plan-two-inserts-ordered` | positive | `plan` with two inserts into `@app.math` | both appended in list order | Q18 |
| `V2-TOOL-edit-replace-text-closes-early-invalid` | negative | `#do "return 1i32 endfn fn evil returns n: I32 do return 2i32"` | `@command.invalidInput` | Q1: the parse consumes the whole text |
| `V2-TOOL-edit-replace-text-is-section-invalid` | negative | `#do "requires Ordered.greater(n 0i32) do return n"` | `@command.invalidInput` | the same: a section where a statement belongs |
| `V2-TOOL-edit-replace-text-two-declarations-invalid` | negative | `replace @app.math.double "fn a … endfn fn b … endfn"` | `@command.invalidInput` | the same: one declaration |
| `V2-TOOL-edit-replace-section-two-operands-invalid` | negative | `#returns "a: I32 b: I32"` | `@command.invalidInput` | the same: one operand |
| `V2-TOOL-edit-replace-parse-error` | negative | `#do "return (1i32"` | `@command.diagnostics` with `@syntax.unmatchedDelimiter` at the text's offset mapped into the source identity `<text>`, plan `null` | 07 Syntax diagnostics |
| `V2-TOOL-edit-replace-resulting-error` | negative | a body with a type error | the plan with `resultingDiagnostics` holding the `@type.mismatch`; result `@command.diagnostics`; `applied: false` | Q45: the plan is valid and reported |
| `V2-TOOL-edit-replace-resulting-warning` | positive | a body that leaves a ceiling entry unused | the plan with the `@contract.unusedEffect` warning; `@command.ok` | Q50 |
| `V2-TOOL-edit-replace-test-voids-approval` | positive | `#do` of a helper `fn` of `tests/math.vib` under an approval in force | the plan; `voids` holds `{target: @app, identity, kind: @file, subject: "tests/math.vib"}`; no denial | Q10, Q49 |
| `V2-TOOL-edit-replace-entry-performs-voids` | positive | `#performs` of the entry under an approval | `voids` with `kind: @claim`; `@effects` and `@claim` postconditions | Q10 |
| `V2-TOOL-edit-replace-under-approval-no-void` | positive | `@app.math.double#do` under an approval in force | the plan; `voids: []` | 05: the code under repair is not pinned |
| `V2-TOOL-edit-project-effects-insert` | positive | `insert "project.vibon#targets[@app].effects" "@std.fs.DirWriteText"` | one edit in `project.vibon`; `postconditions` holds `@admission` for the entry with `before` and `after` lists; `voids` names the approval when one is in force | Q44, Q19 |
| `V2-TOOL-edit-project-effects-remove` | positive | `remove "project.vibon#targets[@app].effects[@std.io.StdoutText]"` | the entry removed; `@admission`; the entry's resulting `@effect.outsideCeiling` when its row names it | Q44 |
| `V2-TOOL-edit-project-grant-replace` | positive | `replace "project.vibon#targets[@app].grants[@notes]" "{provider: … policy: {…}}"` | the binding replaced; `@claim` for the entry; `voids` with `kind: @binding` under an approval | Q44, Q10 |
| `V2-TOOL-edit-project-dependency-insert` | positive | `insert "project.vibon#dependencies" "\"money\": {kind: @path path: \"money\"}"` | the entry appended; a following module may import `@money` | Q44 |
| `V2-TOOL-edit-project-whole-replace` | positive | `replace project.vibon "{format: @project.v2 …}"` | the document replaced; the decoder's diagnostics are the resulting ones | Q44 |
| `V2-TOOL-edit-project-field-invalid` | negative | `replace "project.vibon#package.name" "\"x\""` | the field replaced and the decoder's `@data.invalidValue` as a resulting diagnostic; `insert` into a record is `@command.invalidInput` | 04 Schemas; Q1 |
| `V2-TOOL-edit-path-dependency-subject` | positive | `replace @money.cents.fromI64#do "…"` | the plan over `money/src/money/cents.vib`; `voids` when an approval pins it | Q17, Q44 |
| `V2-TOOL-edit-path-dependency-project` | positive | `insert "money/project.vibon#targets" "…"` | the dependency's project file edited | Q44 |
| `V2-TOOL-edit-std-subject-invalid` | negative | `@std.str.length#do` | `@command.invalidInput` | Q17 |
| `V2-TOOL-edit-vendored-subject-invalid` | negative | a module under `dep/` | `@command.invalidInput` | 05: "never a vendored tree" |
| `V2-TOOL-edit-subject-section-not-admitted` | negative | `@app.math.double#performs` | `@command.invalidInput` | 01: `performs` on a `fn` is `@syntax.invalidSection`; Q1 |
| `V2-TOOL-edit-subject-unknown-slot` | negative | `@app.math.nope#do`, `@app.math::nope`, `@app.model.User#impl(Nope)` | each `@command.invalidInput` | 05: "A subject that matches nothing … is invalid input" |
| `V2-TOOL-edit-subject-field-invalid` | negative | a record field as subject | `@command.invalidInput` | Q48: a field is no slot |
| `V2-TOOL-edit-subject-position-invalid` | negative | `src/app/math.vib:12` as an edit subject | `@command.invalidInput` | Q1: "A position subject is not a slot" |
| `V2-TOOL-edit-insert-into-fn-invalid` | negative | `insert @app.math.double "…"` | `@command.invalidInput` | Q1: "an insert into something that is not a container" |
| `V2-TOOL-edit-text-not-string-invalid` | negative | `TEXT` is `{body: "x"}` | `@command.invalidInput` | 05: `TEXT` is one canonical VIBON string |
| `V2-TOOL-edit-replace-formatted` | positive | a body on one line with odd spacing | the replacement is the formatter's layout | 05 Applying a plan, step 4: "format, without reordering operands" |
| `V2-TOOL-edit-replace-equal-text` | positive | a body replaced by its own text | `edits: []`, an empty report, `@command.ok` | Q1 |
| `V2-TOOL-edit-subject-impl` | positive | `remove @app.model.User#impl(Printable)` | the block removed; `@claim` for `User`; a caller's `@type.unsatisfiedBound` | Q48 |
| `V2-TOOL-edit-subject-test` | positive | `remove @tests.math::"doubles"` | the test removed; `voids` under an approval whose selection names it | Q48, Q10 |
| `ATK-edit-slot-parse-consumes-all` | negative | the host test over `slot::parse` for every kind with one trailing token appended | `Trailing` each time; with the check removed the text is spliced and the staged module has an `@error` node | I28 |
| `ATK-edit-slot-places-section` | negative | a section inserted by a hook at the end of a construct instead of in canonical order | the staged module's section order differs from the formatter's and the test fails; with placement in place the formatted candidate equals the reader's canonical order | 01 Grammar: the sections' constraints; 01 Canonical format |
| `ATK-edit-slot-every-construct` | positive | the host test enumerates `CONSTRUCTS` and `ADMISSIBLE_SECTIONS` and resolves one slot of each kind on a tree that holds one of each | every kind resolves and parses; a kind the tables do not list is `InvalidInput` | Q1: the slot kinds are the reader's tables |
| `ATK-edit-report-recomputed` | negative | the host test applies a plan's edits by hand to a copy, captures it, and compares `Identities`, rows, ceilings, and admission with the plan's `postconditions[].after` and `voids`; then a hook makes the planner copy a postcondition from the operation's text | equal; with the hook the test fails | I11 |
| JSON validates | positive | every envelope | validates | 05 |

## Diagnostics and schema changes

Codes: `@tool.invalidPlan` (Q42), the syntax, name, module, type, effect,
data, and project codes of the staged check as resulting diagnostics.
Schema: the `edit` payload and `urn:vibra:schema:v2:edit-plan` (09),
produced here for the first time.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-syntax -p vibra-fmt -p vibra-workspace -p vibra-schema -p vibra-cli -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
pwsh -NoProfile -File conformance/tools/revisions.ps1 -Root conformance/cases -Check
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0; `help` lists `edit replace`, `edit insert`, `edit
remove`, and `edit plan` as supported with `["edit"]`.

## Stays unavailable

`--write` on every edit (17); `edit rename`, `edit imports`, `edit fix`,
`edit recover`, `lint`.

## Excluded

Applying (17); the derived operations (28, 29, 30); a position as an edit
subject.

## Completion evidence

- [ ] `conformance/rules.tsv` has one `active` row per case id of this
      step.
- [ ] Every row of "Positions" has its case; the report maps each.
- [ ] `ATK-edit-slot-parse-consumes-all`, `ATK-edit-slot-places-section`,
      and `ATK-edit-report-recomputed` were seen to fail with their checks
      removed; the report says how.
- [ ] The report quotes `slot::parse`'s whole-text check and the planner's
      line that recomputes identities on the staged snapshot.
- [ ] The validation commands exit 0.
