# Step 17: edit-operations

Kind: vertical. The written operations of Q1 as previews: `edit replace`,
`edit insert`, `edit remove`, and `edit plan`. A subject is resolved to a
slot by the resolver of step 09; new text is parsed as exactly the kind of
node the slot holds; the node is placed in the document's tree, the tree is
printed, and the print is parsed again and must have the intended shape,
compared in the formatter's canonical form; the proposed workspace is
captured through a staged file tree, which records every observation the
base answered, and checked whole; every identity, written ceiling,
performed row, admission ceiling, approval, and per-use fact of the local
units is recomputed; and the report is written: postconditions, voids with
every known cause, documents, resulting diagnostics. A fragment error is a
syntax rejection; an ill-formed operand is invalid input; nesting slots and
an ambiguous subject are an invalid plan. Applying is step 19.
Depends on: 08, 09, 11, 13, 14.
Crates: `vibra-syntax`, `vibra-workspace`, `vibra-cli`, `vibra-conformance`,
`conformance/cases`.

## Prerequisites

- Read: [05 Transactional edit plans](../../../../spec/05-tooling.md#transactional-edit-plans)
  as the batch leaves it; [05 Command surface](../../../../spec/05-tooling.md#command-surface)
  (`SUBJECT`, `TEXT`, `OPERATIONS`); [05 Workspace queries](../../../../spec/05-tooling.md#workspace-queries)
  (the atom that names a slot); [01 Grammar](../../../../spec/01-source-language.md#grammar)
  (the section rules: order, at most once, `use` first, `do` last; a
  `type` has `of` or cases); [01 Declarations](../../../../spec/01-source-language.md#declarations);
  [01 Canonical format](../../../../spec/01-source-language.md#canonical-format)
  (the order of sections and groups the formatter writes; idempotence);
  [04 Project file](../../../../spec/04-programs-and-packages.md#project-file);
  [04 Discovery and the source snapshot](../../../../spec/04-programs-and-packages.md#discovery-and-the-source-snapshot)
  (`@module.fileDirectoryCollision`, the roots); [architecture](../architecture.md)
  "The principle", section 3 "The preview", rows I10, I11, I13, I28;
  [questions](../spec-questions.md) Q1, Q2, Q10, Q17, Q18, Q19, Q31, Q42,
  Q44, Q45, Q46, Q47, Q48, Q49, Q51, Q52, Q57.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-syntax/src/document.rs:201` | `pub fn parse_source` | the reader the fragment parser wraps, and the reparse of the printed document |
| `crates/vibra-syntax/src/document.rs:145` | `pub fn parse_data` | the reader of a data slot's text |
| `crates/vibra-syntax/src/source/keyword.rs:21` | `pub const CONSTRUCTS` | the constructs and closers: the kinds a declaration slot holds |
| `crates/vibra-syntax/src/source/keyword.rs:88` | `pub const ADMISSIBLE_SECTIONS` | the sections each construct admits: the section slots that exist |
| `crates/vibra-syntax/src/source/section.rs:46` | `pub struct Construct` | a declaration's node, its sections, its nested items |
| `crates/vibra-syntax/src/source/section.rs:148` | `pub struct Section` | a section's keyword and operand spans |
| `crates/vibra-fmt/src/lib.rs:43` | `pub fn format_document(document: &Document) -> Option<String> {` | the printer of a composed tree |
| `crates/vibra-workspace/src/snapshot.rs:249` | `pub fn capture(` | the capture, which reads through the `FileTree` of step 02 and so captures a staged tree as it captures a real one |
| `crates/vibra-workspace/src/snapshot.rs:493` | `pub fn with_module_bytes(&self, source_id: &str, bytes: &[u8]) -> Option<Self> {` | the byte swap this step retires: it cannot add a unit, a module, or a dependency |
| `crates/vibra-workspace/src/semantic.rs:133` | `pub fn check_snapshot` | the re-check of the staged snapshot, whole |
| `crates/vibra-workspace/src/format_plan.rs:428` | `pub fn plan_format` | the formatting of a staged module |
| `crates/vibra-resolve/src/snapshot.rs:54` | `pub struct ResolvedDeclaration` | a declaration's identity and span |
| `crates/vibra-resolve/src/snapshot.rs:299` | `pub fn references` | the resolution a staged check gives |
| `crates/vibra-workspace/src/project.rs:571` | `pub fn project_schema` | the typed document a data slot is addressed in |

From steps 08, 13, 11, 14: `identity::identities`, `edit::plan::PlanBuilder`,
`approval::voided`, the per-use facts of the witness record. From step 09:
`slot::resolve`. From step 02: the `mod slot;` seam of `vibra-syntax`, the
`FileTree` the capture reads through, the operation table of `edit::mod`,
and the `edit replace`, `insert`, `remove`, `plan` arms of the CLI.
Proposed: `vibra_syntax::slot::{SlotKind, parse, compose, same_shape}`;
`edit::staged::StagedTree`; `edit::operations::plan`;
`vibra-cli::edit::{replace,insert,remove,plan}::run`;
`vibra-conformance::edit::EditHandler`.

## Files owned

- `crates/vibra-syntax/src/slot.rs`
- `crates/vibra-syntax/tests/it/slot.rs`
- `crates/vibra-workspace/src/edit/staged.rs`
- `crates/vibra-workspace/src/edit/operations.rs`
- `crates/vibra-workspace/tests/it/edit_staged.rs`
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
   `CONSTRUCTS` (one construct of that kind and nothing after it); a
   section operand (the engine parses the keyword followed by the text as
   one section of the enclosing construct's kind); a module fragment (zero
   or more top-level forms; the empty text is a valid empty module); the
   items of a `type`, an `interface`, or an `impl` (zero or more items the
   construct admits); a data value (`parse_data`, one value). Every fault
   is `Syntax(diagnostics)` with spans into the text: a parse fault, an
   unterminated string or doc string (`@syntax.unmatchedDelimiter`), a
   token after the node (`@syntax.invalidForm` at the token: a closer, a
   section keyword, a second declaration or operand). Invariant: the result
   is the reader's own tree; nothing is tokenized a second way; no fault is
   invalid input.
2. `slot::compose(document, slot, nodes)` and `slot::same_shape`: the
   parsed node replaces the slot's node in the tree, or is appended to the
   container's group (a `use` into the import block in sorted position; a
   section in canonical order; an item after the last of its group; a data
   item at the end of its list or dict), or becomes the whole module;
   trivia is kept with the node it belonged to. The composed tree is
   printed by `format_document` and the print is parsed again;
   `same_shape` is **canonical shape equality** of the printed tree with
   the composed tree: the edited slot must hold a node whose canonical text
   (`fragment::canonical_text` of step 07) equals the fragment's, every
   subtree the composition did not touch (every node off the path from the
   root to the slot) must have the canonical text it has in the composed
   tree, the nodes on that path differing by the edited slot alone (editing
   `double.do` changes the canonical text of `double` and of its module,
   which is no finding), and every comment of the composed tree must stand
   in the print before the form it preceded; tokens are not compared, since
   the formatter drops an empty `performs {}` and respells an atom's part,
   and neither is a change of shape. A print the reader
   rejects (a `type` left with neither `of` nor a case; an `impl` left with
   a stray choice) is a syntax rejection of the whole plan with the reader's
   diagnostics. Invariant: no text is spliced into text at any point; the
   row `ATK-edit-compose-no-splice` reads the source for a string
   concatenation into a document and finds none; `same_shape` compares
   canonical texts of untouched subtrees and comment attachment and nothing
   else.
3. `edit::staged::StagedTree`: the capture's `FileTree` with the plan's
   additions, replacements, and removals laid over it (a path to new bytes,
   or to absence, a created module's missing directories as virtual
   directories), `list` and `kind` answering as the overlay says, and
   `observations()` recording every observation the base tree answered (the
   digest of a file read, a listing, a kind, an absence) for the replay of
   Q51: a listing the overlay extends (a base directory into which the plan
   adds, replaces, or removes an entry) is answered merged and recorded as
   the base listing before the overlay is applied, so a sibling that
   arrives in that directory is a difference at the replay; an observation
   the overlay answered whole (a document the plan supplies, a listing of a
   virtual directory) is not recorded.
   `SourceSnapshot::capture` over it discovers, lays out, and checks the
   proposed workspace exactly as it does a real one, so a directory that
   holds no module is no part of its layout (Q52). Invariant: no second
   discovery or layout code; a change to `project.vibon` in the overlay
   changes the roots and dependencies the capture walks, and the
   acquisition loop of step 02 then grows the command's package set.
4. `edit::operations::plan(capture, operations)`: for each operation in
   order, resolve the slot (step 09) and, for `replace` and `insert`, parse
   the text; two operations whose slots nest or overlap are
   `Planned::Invalid` with `@tool.invalidPlan`; two inserts into one
   container are composed in list order; an ambiguous subject is `Invalid`
   with the candidates related; compose and print each document; lay the
   printed documents, the created modules, and the removals over the base
   tree; capture the staged tree; when the staged capture fails (a project
   file that does not decode, overlapping roots, a reserved unit name), the
   plan carries the capture's diagnostics as `resultingDiagnostics` with
   `postconditions` empty, `voids` holding every void the bytes alone
   decide (`approval::voided` with no check: an approval whose pinned file
   the plan changes, the project file included, cause `@file`), and
   `complete: false`; otherwise check the staged snapshot whole, so
   `resultingDiagnostics` holds every diagnostic of the staged workspace,
   an untouched module's included; recompute every identity of the local
   units with its per-use facts, every procedure's written ceiling and
   checked performed row, every target's admission ceiling and recipe
   identities, and the state of every approval on the staged snapshot, and
   the differences become `postconditions` (`@nominal`, `@claim`, `@witness`
   with `uses`, `@ceiling`, `@effects`, `@admission`, `@recipe`) and `voids`
   with every known cause in Q9's order. `documents` lists each file with
   `change`, its exact-byte revision, and `written: false`; `edits` one per
   changed document with its syntax identity and fingerprint; a created
   document's one edit has the identity `path#0-0` and the empty
   fingerprint. When the capture of the tree as it is failed at the root's
   `project.vibon` (a record that does not decode), the marker-only capture
   it leaves is the base: the resolver of step 09 admits the subject
   `@"project.vibon"` alone against it, the plan replaces the whole
   document, the staged tree is captured and checked by the same path, and
   the report says what it can: `workspaceRevision: null`, the one
   document's `revision` the digest of the marker's bytes, `postconditions`
   and `voids` empty, `complete: false`, `resultingDiagnostics` the staged
   workspace's (Q45, "The route back"). Invariant: every field of the
   report is derived from the two snapshots; no field reads the
   operation's text; the plan carries the observations of both captures
   for the replay of step 19.
5. The CLI: `edit replace SUBJECT TEXT`, `edit insert SUBJECT TEXT`, `edit
   remove SUBJECT`, `edit plan OPERATIONS`, each a preview that answers
   the `edit` payload `{plan, applied, resultingRevision}`, `applied` true
   exactly when every document of the plan is written: `false` with
   `null` for a plan with a document, `true` with the snapshot's revision
   for one with none;
   `SUBJECT` is one atom (or a position, which is invalid as an edit
   subject); `TEXT` is one canonical VIBON string and `OPERATIONS` one
   canonical VIBON list, else invalid input; a syntax rejection is
   `@command.diagnostics` with `plan: null`; a plan with a resulting error
   is `@command.diagnostics` and the plan is returned; one with warnings or
   none is `@command.ok`. The human format prints each edit as a unified
   diff of the document and the report as text. `SUPPORTED` flips for the
   four modules.
6. `EditHandler`: builds the operation list from the manifest's
   `operations` file and dispatches through the operation table of step
   02, so the handler serves every kind and no later step edits it;
   `expect.edit` is compared as the VIBON projection of the payload
   ([Q30](../spec-questions.md#q30-the-query-case-inputs-expectation-comparison)),
   `workspaceRevision` and `resultingRevision` rewritten by
   `revisions.ps1` to the case's workspace revision, and each
   `documents[].revision` to the digest of the bytes of the document its
   `path` names in the case's tree.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| every slot is addressable | a `fn`, a `proc`, a member, a module value, a type, a case, an interface, an associated type, a test, an import, an `impl`, an `impl` member, an `impl` choice, a module, each section a construct admits, a target record, a grant, a dependency, an `effects` entry; against: a field of a record type, a local, a position, a section the construct does not admit, `@std`, a vendored module |
| the text is one node of the slot's kind, whole, and the composed print keeps its canonical shape | a body, a section operand, a declaration, a fragment, items, a data value, a body ending in a line comment, a `use` under a leading comment, an empty module, a `performs {}` the formatter drops, an atom part the formatter respells; against: a text that closes early, that is a section where a statement belongs, that is two declarations, that is two operands, that holds an unterminated string, that is a value of the wrong form; a composed `type` with neither `of` nor a case |
| the report is computed on the staged capture | a body change (witness only, with its `uses`); a signature change (claim and dependents); a written ceiling widened with the body unchanged (`@ceiling`, no `@effects`); a body that performs more (`@effects`, no `@ceiling`); a target ceiling change (`@admission`); a binding change (`@recipe`, with `voids` causes `@file` and `@binding`); a pinned file change (`voids`); a created and a removed document; a new dependency and a new root brought into the capture; an untouched module's new diagnostic; against: nothing changed in a slot replaced by an equal text (an empty report, `edits: []`); a project edit the capture cannot finish (`complete: false`, the byte causes kept) |
| several operations are one unit | a signature with its call sites; a new module with a call into it; a representation switch; against: two operations on nesting slots; two inserts into one container (ordered, not refused) |

## Test matrix

Cases are `edit` under `toolingV2`. `T` is a tree with `src/app/math.vib`
holding `fn double takes {n: I32} returns twice: I32 do return I32.add(n n)
endfn`, a model module with `type User`, a `proc` with a row, a test module,
a `@path` dependency `money`, and `approvals/app.vibon` in the rows that
say so. Subjects are written as PowerShell passes them; `replace S T` is
`vibra --format json edit replace S T`.

| Case id | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-TOOL-edit-replace-body` | positive | `replace @app.math.double.do '"return I32.mul(n 2i32)"'` | one edit over the body section's operand; `resultingDiagnostics: []`; `applied: false` | 05: the written operation `replace` |
| `V2-TOOL-edit-replace-body-postconditions-witness-only` | positive | the same | `postconditions` holds `@witness` for `double` and each dependent and no `@nominal`, `@claim`, or `@effects` entry; `double`'s `uses` lists the `I32.mul` token's new target | 05: "Editing a body does not change it"; Q19, Q49 |
| `V2-TOOL-edit-replace-proc-body` | positive | a `proc` subject with an `await` in the new body within its row | the plan; no `@effects` entry | Q1 |
| `V2-TOOL-edit-replace-member-body` | positive | `@app.model.User.nameLength.do` | one edit over the member's body, laid out at the member's indentation | Q1 |
| `V2-TOOL-edit-replace-module-value` | positive | `@app.config.limit.be '"10i32"'` | one edit over the expression after `be` | Q1 |
| `V2-TOOL-edit-replace-returns` | positive | `@app.math.double.returns '"twice: I64"'` | one edit over the section's operand; `postconditions` holds `@claim` for `double` and `@witness` for it and its callers; `resultingDiagnostics` holds the callers' `@type.mismatch` where one results | Q1, Q19 |
| `V2-TOOL-edit-replace-takes-claim-postcondition` | positive | `.takes '"{n: I64}"'` | `@claim` for `double`; every caller's resulting diagnostic | 05 Claim: "public signatures with their binders and bounds" |
| `V2-TOOL-edit-replace-performs-postcondition-ceiling` | positive | `@app.io.copy.performs '"{DirReadText DirWriteText}"'` widening the written row while the body performs `DirReadText` alone | `postconditions` holds `@ceiling` with `before` and `after` the canonical rows (`{@std.fs.DirReadText}`, then `{@std.fs.DirReadText @std.fs.DirWriteText}`) and `@claim` for the `proc`, and no `@effects`: the performed row is unchanged | Q19, Q49: "widening an unused `performs` changes `@ceiling` and the claim and no `@effects`" |
| `V2-TOOL-edit-replace-performs-respelled-no-ceiling` | positive | `@app.io.copy.performs '"{fs.DirReadText}"'` in a module that imports `@std.fs` and `@std.fs.DirReadText`, respelling the written row through the module's import | no `@ceiling` and no `@effects`: a row's canonical text is its resolved roots, `{@std.fs.DirReadText}` on both sides | 05 Transactional edit plans: "a respelling that binds the same interfaces changes no row" |
| `V2-TOOL-edit-replace-body-postcondition-effects` | positive | `@app.io.copy.do` replaced by a body that also writes, under a ceiling that already admits it | `postconditions` holds `@effects` with the two performed rows and `@witness`, and no `@ceiling` and no `@claim` | Q49: "a body that performs more changes `@effects` and no `@ceiling`" |
| `V2-TOOL-edit-replace-empty-performs-shape` | positive | `@app.io.copy.performs '"{}"'` on a `proc` whose body performs nothing | the print drops the empty section, as the formatter does; `same_shape` passes, since the slot's canonical text is the empty row either way; `edits` holds the removal of the written section | Q1: "a `performs {}` written in the text is dropped by the print … and neither is a change of shape"; 01 Grammar |
| `V2-TOOL-edit-replace-atom-respelled-shape` | positive | `@app.config.mode.be '"@k.( 1 )"'` | the print spells `@k.(1)`; `same_shape` passes; the replacement text is the formatter's | Q1; Q62 |
| `V2-TOOL-edit-replace-requires-adds-section` | positive | `.requires '"Ordered.greater(n 0i32)"'` on a `fn` without one | the section is written in canonical order; `@claim` for the `fn` | Q1: "`replace` on an absent optional section writes it" |
| `V2-TOOL-edit-replace-requires-else` | positive | `.requires '"Ordered.greater(n 0i32) else n"'` | the guard and its `else` are one operand; both written | Q1: a guard's `else` is part of the section's operand |
| `V2-TOOL-edit-remove-requires` | positive | `remove @app.math.half.requires` | the section removed, its `else` with it; `@claim` | Q1 |
| `V2-TOOL-edit-remove-returns-invalid` | negative | `remove @app.math.double.returns` | `@command.invalidInput` | Q1: "a required section removed" is ill-formed |
| `V2-TOOL-edit-replace-declaration-whole` | positive | `replace @app.math.double '"fn double takes {n: I64} returns twice: I64 do return I64.mul(n 2i64) endfn"'` | one edit over the whole construct; `@claim` and `@witness` for `double` | 05: "a whole declaration" |
| `V2-TOOL-edit-replace-declaration-renamed-nominal` | positive | the whole declaration replaced under a new name | `@nominal` with `before` for `double` and `after` for the new name; the callers' resulting `@name.unknownSymbol` | Q19 |
| `V2-TOOL-edit-replace-use` | positive | `replace @app.math.str '"use @std.str as text enduse"'` | the `use` replaced; the body references through `str` are resulting diagnostics | Q48 |
| `V2-TOOL-edit-replace-use-swap-reports-uses` | positive | `plan` swapping the local names of two imports of functions with one signature | every caller's text and `claim` unchanged; `@witness` for each caller with `uses` naming the tokens whose target changed | Q57; Q49: the per-use facts, "in unchanged documents too" |
| `V2-TOOL-edit-replace-test` | positive | `replace '@tests.math."doubles"' '"test \"doubles\" do … endtest"'` with no approval | the test replaced; `voids: []` | Q48 |
| `V2-TOOL-edit-replace-impl-member` | positive | `replace '@app.model.User.impl."Printable".render.do' '"return value.name"'` | the member's body replaced | Q48 |
| `V2-TOOL-edit-replace-impl-choice` | positive | `replace '@app.list.List.impl."Iter(U8)".Item' '"type Item of U16 endtype"'` | the choice replaced; `@claim` for `List` | 05 Claim: "implementations with their choices"; Q48 |
| `V2-TOOL-edit-insert-declaration` | positive | `insert @app.math '"fn triple takes {n: I32} returns t: I32 do return I32.mul(n 3i32) endfn"'` | one edit appending after the last form; `@nominal` with `after` only | 05: `insert` |
| `V2-TOOL-edit-insert-use-sorted` | positive | `insert @app.math '"use @std.str enduse"'` | the `use` inserted into the import block in sorted position | Q1: "a `use` goes into the import block in sorted position" |
| `V2-TOOL-edit-insert-use-under-comment-shape` | positive | the same on a module whose import block begins with an own-line comment | the comment stays before the form it preceded; the reparse holds the new `use` and every other slot as before | Q1: "a `use` inserted under a leading comment leaves the comment with the form it preceded" |
| `V2-TOOL-edit-replace-body-line-comment-shape` | positive | `.do '"return n // done"'` | the print puts `endfn` on its own line; the reparse holds the body with its comment and the closer | Q1: "a body ending in a line comment does not comment out `endfn`" |
| `V2-TOOL-edit-insert-member` | positive | `insert @app.model.User '"fn shout takes {user: Self} returns s: Str do … endfn"'` | appended after the last member and before the `impl` blocks; `@claim` for `User` | 01 Canonical format: the groups; Q41 |
| `V2-TOOL-edit-insert-impl` | positive | `insert @app.model.User '"impl Printable fn render … endfn endimpl"'` | appended after the last `impl`; `@claim` for `User` | 05 Claim: "implementations with their choices" |
| `V2-TOOL-edit-insert-case-last` | positive | `insert @app.model.Shape '"case square {side: F64}"'` | appended as the last case; `@claim` for `Shape`; `@nominal` for the case | 02: the case order fixes discriminants; Q41 |
| `V2-TOOL-edit-insert-case-untouched-match-incomplete` | positive | the same where an untouched module matches `Shape` exhaustively | the plan with the untouched module's `@pattern.nonExhaustive` in `resultingDiagnostics` | Q45: "the whole staged workspace is checked" |
| `V2-TOOL-edit-remove-only-case-syntax` | negative | `remove @app.model.Single.only` where `only` is the one case | `@command.diagnostics` with the reader's `@syntax.invalidForm` over the composed `type`; `plan: null` | Q1: "a composed document the reader rejects is a syntax rejection of the plan"; 01 Grammar: `type-decl` |
| `V2-TOOL-edit-plan-representation-switch` | positive | `plan` removing every case of `Shape` and replacing `.of` with `"F64"`, on a `Shape` that writes `visibility` after its cases, as the formatter orders them (the host test runs it on one that writes `visibility` first too) | one plan, valid as a unit; `.of` written after the head, where the grammar's first alternative stands; `@claim` for `Shape`; `@nominal` for each case removed | Q1: "a representation switch is the plan that removes every case and replaces `.of`"; 01 Grammar: `( "of", type-body \| case, { case } )` |
| `V2-TOOL-edit-plan-representation-switch-to-cases` | positive | `plan` removing `.of` of `Reading` and inserting two cases | one plan, valid as a unit; `@claim` for `Reading`; `@nominal` for each case added | Q1; 01 Grammar: `type-decl` |
| `V2-TOOL-edit-replace-of-beside-cases-syntax` | negative | `replace @app.model.Shape.of '"F64"'` while the cases remain | `@command.diagnostics` with the reader's `@syntax.invalidForm` over the composed `type`; `plan: null` | Q1: "replacing `of` while cases remain, leaves a `type` with neither alternative of the grammar" |
| `V2-TOOL-edit-plan-remove-every-case-syntax` | negative | `plan` removing every case of `Shape` with no `.of` | `@command.diagnostics` with the reader's `@syntax.invalidForm` over the composed `type`; `plan: null` | Q1: "a composed document the reader rejects is a syntax rejection of the plan"; 01 Grammar: `type-decl` |
| `V2-TOOL-edit-insert-module-document-created` | positive | `insert @app.util '"use @std.str enduse fn … endfn"'` where no `src/app/util.vib` exists | `documents` holds `{path: "src/app/util.vib", change: @created}` with no `revision`; one edit `#0-0`; `@nominal` for the module and its declaration | Q12, Q13, Q49 |
| `V2-TOOL-edit-insert-module-nested-directory` | positive | `insert @app.deep.util '"…"'` where neither `src/app/deep/` nor `src/app/deep.vib` exists; then the same line where `src/app/deep/` exists and is empty | both previews plan `documents: [{path: "src/app/deep/util.vib", change: @created}]`, `deep` a virtual directory in the staged tree, and a `check` of the staged tree resolves `@app.deep.util`; the preview creates nothing | Q1: "created, with its directories"; Q48: the parts after the last existing container |
| `V2-TOOL-edit-insert-module-unknown-unit` | negative | `insert @nope.util '"…"'` | `@command.invalidInput`: the first part names no unit | Q1: "an atom whose first part names no unit selects nothing" |
| `V2-TOOL-edit-insert-into-module-directory-invalid` | negative | `insert @app.text '"…"'` where `src/app/text/child.vib` exists and no `text.vib` | `@command.invalidInput`: the word selects the directory of modules, which is no container of items; with the directory empty the same line creates `text.vib` | Q48: "the directory of modules of that name when one holds a module, else the module file"; Q52 |
| `V2-TOOL-edit-insert-file-directory-collision` | negative | `insert '@"project.vibon".targets' '"{name: @tool kind: @bin root: \"src/tool\" entry: @tool.main.main effects: []}"'` where `src/tool/` holds `text.vib` beside `text/child.vib` | the staged capture of the new root reports `@module.fileDirectoryCollision` in `resultingDiagnostics`; `complete: false`; `voids` keeps the approval the project file's change voids, cause `@file` | 04 Discovery: "beside a directory `text/` that holds a module"; Q45 |
| `V2-TOOL-edit-replace-module-empty` | positive | `replace @app.util '""'` | the document becomes the empty text, a valid module; `@nominal` with `before` for each of its declarations | 01 Canonical format: "a document with no form and no comment as the empty text"; Q1 |
| `V2-TOOL-edit-remove-declaration` | positive | `remove @app.math.triple` | one edit removing the construct; `@nominal` with `before` only; a caller's resulting diagnostic | 05: `remove` |
| `V2-TOOL-edit-remove-module-document-removed` | positive | `remove @app.util` | `documents` holds `change: @removed`; `edits: []` for it; `@nominal` entries for its declarations; a caller's resulting `@module.unknownPath` | Q49; Q45 |
| `V2-TOOL-edit-remove-import` | positive | `remove @app.math.str` | the `use` removed; the resulting diagnostics of the references through it | Q48 |
| `V2-TOOL-edit-plan-signature-and-calls` | positive | `plan` with `.takes "{n: I64}"` on `double` and `.do` on its two callers | one plan over two documents, four edits, `resultingDiagnostics: []`, `@claim` for `double`, `@witness` for all three | Q1: "no well-typed intermediate state" |
| `V2-TOOL-edit-plan-new-module-and-call` | positive | `plan` with an `insert` of a new module and a `replace` of a body calling into it | `documents` with one `@created` and one `@changed`; no resulting error | Q1 |
| `V2-TOOL-edit-plan-nested-slots-invalid` | negative | `plan` with `replace @app.math.double` and `replace @app.math.double.do` | `@tool.invalidPlan`, `@command.diagnostics`, plan returned, `applied: false` | Q18, Q42 |
| `V2-TOOL-edit-plan-two-inserts-ordered` | positive | `plan` with two inserts into `@app.math` | both appended in list order | Q18 |
| `V2-TOOL-edit-subject-ambiguous-candidates` | negative | `remove @app.math.str` on a tree where a written plan left an import `str` and a declaration `str` | `@command.diagnostics` with one `@tool.invalidPlan`, two related spans in source order, `plan: null` | Q18, Q42; Q48 |
| `V2-TOOL-edit-subject-ordinal-settles` | positive | `remove @app.math.str.(1)` on the same tree | the second candidate removed | Q48: "the candidate at that position in source order" |
| `V2-TOOL-edit-replace-text-closes-early-syntax` | negative | `.do '"return 1i32 endfn fn evil returns n: I32 do return 2i32"'` | `@command.diagnostics` with `@syntax.invalidForm` at `endfn` in `<text>`; `plan: null` | Q1: "a token after the node … is a syntax rejection" |
| `V2-TOOL-edit-replace-text-is-section-syntax` | negative | `.do '"requires Ordered.greater(n 0i32) do return n"'` | `@command.diagnostics` with `@syntax.invalidForm` at `requires`; `plan: null` | the same: a section where a statement belongs |
| `V2-TOOL-edit-replace-text-two-declarations-syntax` | negative | `replace @app.math.double '"fn a … endfn fn b … endfn"'` | `@command.diagnostics` with `@syntax.invalidForm` at the second `fn`; `plan: null` | the same: one declaration |
| `V2-TOOL-edit-replace-section-two-operands-syntax` | negative | `.returns '"a: I32 b: I32"'` | `@command.diagnostics` with `@syntax.invalidForm` at `b`; `plan: null` | the same: one operand |
| `V2-TOOL-edit-replace-text-unterminated-string-syntax` | negative | `.do '"return \"abc"'` and a `doc` operand with an unterminated `"""` | `@command.diagnostics` with `@syntax.unmatchedDelimiter` in `<text>`; `plan: null` | Q1: "an unterminated string or doc string" |
| `V2-TOOL-edit-replace-parse-error` | negative | `.do '"return (1i32"'` | `@command.diagnostics` with `@syntax.unmatchedDelimiter` at the text's offset in the source identity `<text>`, `plan: null` | 07 Syntax diagnostics; Q1 |
| `V2-TOOL-edit-replace-resulting-error` | negative | a body with a type error | the plan with `resultingDiagnostics` holding the `@type.mismatch`; result `@command.diagnostics`; `applied: false` | Q45: the plan is valid and reported |
| `V2-TOOL-edit-replace-resulting-warning` | positive | a body that leaves a ceiling entry unused | the plan with the `@contract.unusedEffect` warning; `@command.ok` | Q50 |
| `V2-TOOL-edit-replace-test-voids-approval` | positive | `.do` of a helper `fn` of `tests/math.vib` under a current approval | the plan; `voids` holds `{target: @app, identity, causes: [{kind: @file subject: "tests/math.vib"}]}`; no denial | Q10, Q49 |
| `V2-TOOL-edit-replace-entry-performs-voids` | positive | `.performs` of the entry under an approval | `voids` with the one cause `@claim`; `@ceiling` and `@claim` postconditions | Q10, Q49 |
| `V2-TOOL-edit-replace-under-approval-no-void` | positive | `@app.math.double.do` under a current approval | the plan; `voids: []` | 05: the code under repair is not pinned |
| `V2-TOOL-edit-project-effects-insert` | positive | `insert '@"project.vibon".targets.(@app).effects' '"@std.fs.DirWriteText"'` | one edit in `project.vibon`; `postconditions` holds `@admission` for the entry with `before` and `after` lists; `voids` names the approval when one is current | Q44, Q19 |
| `V2-TOOL-edit-project-effects-remove` | positive | `remove '@"project.vibon".targets.(@app).effects.(@std.io.StdoutText)'` | the entry removed; `@admission`; the entry's resulting `@effect.outsideCeiling` when its row names it | Q44 |
| `V2-TOOL-edit-project-grant-replace` | positive | `replace '@"project.vibon".targets.(@app).grants.(@notes)' '"{provider: … policy: {…}}"'` | the binding replaced; `@recipe` for the leaf with both identities; `@claim` for the entry; under an approval `voids` with `causes: [{kind: @file subject: "project.vibon"}, {kind: @binding subject: "@notes"}]`, both known, in Q9's order | Q44, Q49, Q10, Q61 |
| `V2-TOOL-edit-project-dependency-insert-captured` | positive | `insert '@"project.vibon".dependencies' '"\"money\": {kind: @path path: \"money\"}"'` with `money/` present and not yet declared | the staged capture includes `money`'s project file and modules; `documents` lists `project.vibon` alone; a `replace` in the same plan of a body importing `@money` has no resulting error | Q45: "a project edit that adds a target root or a dependency" |
| `V2-TOOL-edit-project-root-added-captured` | positive | `insert '@"project.vibon".targets' '"{name: @tool kind: @bin root: \"src/tool\" entry: @tool.main.main effects: []}"'` with `src/tool/main.vib` present | the new unit's modules are captured and checked; their diagnostics are in the plan | Q45 |
| `V2-TOOL-edit-project-incomplete-capture` | positive | `replace '@"project.vibon".package.name' '"\"x\""'` making the document fail to decode, under a current approval | `resultingDiagnostics` holds the decoder's `@data.invalidValue`; `postconditions: []`; `voids` names the approval with the one cause `{kind: @file subject: "project.vibon"}`, known from the bytes; `complete: false`; `@command.diagnostics` | Q45: "`voids` keeps every void the captured bytes alone decide" |
| `V2-TOOL-edit-project-whole-replace` | positive | `replace '@"project.vibon"' '"{format: @project.v2 …}"'` | the document replaced; the staged capture's diagnostics are the resulting ones | Q44 |
| `V2-TOOL-edit-project-record-restored` | positive | on a tree whose `project.vibon` lacks a required field (the result of `V2-TOOL-edit-project-incomplete-capture` applied), `replace '@"project.vibon"' TEXT` with the valid record; then `replace '@"project.vibon".package.name' …` on the same tree | the first is planned from the marker-only capture: `workspaceRevision: null`, one document `@changed` with the marker's digest as `revision`, `postconditions: []`, `voids: []`, `complete: false`, `resultingDiagnostics` those of the staged workspace (none), `@command.ok`; the second is `@command.invalidInput`, since only the whole document resolves against a marker-only capture | Q45: "The route back" |
| `V2-TOOL-edit-project-field-invalid` | negative | `insert '@"project.vibon".package' '"x: 1"'` | `@command.invalidInput`: a record is not a container | 04 Schemas; Q1 |
| `V2-TOOL-edit-path-dependency-subject` | positive | `replace @money.cents.fromI64.do '"…"'` | the plan over `money/src/money/cents.vib`; `voids` when an approval pins it | Q17, Q44 |
| `V2-TOOL-edit-path-dependency-project` | positive | `insert '@"money/project.vibon".targets' '"…"'` | the dependency's project file edited | Q44 |
| `V2-TOOL-edit-std-subject-invalid` | negative | `@std.str.length.do` | `@command.invalidInput` | Q17 |
| `V2-TOOL-edit-vendored-subject-invalid` | negative | a module of a vendored tree under `dep/` | `@command.invalidInput` | 05: "never a vendored tree" |
| `V2-TOOL-edit-path-dependency-under-dep` | positive | `replace @money.cents.cents.do '"return 200i32"'`, the project declaring `money` at `dep/money` | the plan over `dep/money/src/money/cents.vib` | 05: "a `@path` dependency beneath the root included wherever its directory lies"; Q64 |
| `V2-TOOL-edit-path-dependency-under-dep-voids` | positive | the same replace under an approval of `@app` that pins the dependency's module | `voids` names `@app`, cause `@file` `dep/money/src/money/cents.vib` | 05: "its plan states which approvals the result voids"; Q64 |
| `V2-TOOL-edit-path-dependency-under-dep-undeclared-subject` | negative | a subject in the project file of a package under `dep/` that no project declares | `@command.invalidInput` | 05: "any other file under it is closed as a vendored tree is"; Q64 |
| `V2-TOOL-edit-format-path-dependency-under-dep-undeclared` | negative | `{kind: @format}` of a module of a package under `dep/` that no project declares | `@command.invalidInput` | 05: "any other file under it is closed as a vendored tree is"; Q64 |
| `V2-TOOL-edit-subject-section-not-admitted` | negative | `@app.math.double.performs` | `@command.invalidInput` | 01: `performs` on a `fn` is `@syntax.invalidSection`; Q1 |
| `V2-TOOL-edit-subject-unknown-slot` | negative | `@app.math.nope.do`, `@app.math.nope`, `'@app.model.User.impl."Nope"'` | each `@command.invalidInput` | 05: "A part that selects nothing is invalid input" |
| `V2-TOOL-edit-subject-field-invalid` | negative | a record type's field as subject | `@command.invalidInput` | Q48: a field of a record type is no slot |
| `V2-TOOL-edit-subject-position-invalid` | negative | `src/app/math.vib:12` as an edit subject | `@command.invalidInput` | Q1: "A position subject … is not a slot" |
| `V2-TOOL-edit-insert-into-fn-invalid` | negative | `insert @app.math.double '"…"'` | `@command.invalidInput` | Q1: "an insert into something that is not a container" |
| `V2-TOOL-edit-text-not-string-invalid` | negative | `TEXT` is `{body: "x"}` | `@command.invalidInput` | 05: `TEXT` is one canonical VIBON string |
| `V2-TOOL-edit-replace-formatted` | positive | a body on one line with odd spacing | the replacement is the formatter's layout | 05: the composed tree is printed with the formatter |
| `V2-TOOL-edit-replace-equal-text` | positive | a body replaced by its own text | `edits: []`, `documents: []`, an empty report, `@command.ok`; `applied: true` and `resultingRevision` equal to `workspaceRevision`, since every document of a plan with none is written | Q1; 05 Command payloads: "`applied`: boolean, true exactly when every document of the plan is `written`" |
| `V2-TOOL-edit-subject-impl` | positive | `remove '@app.model.User.impl."Printable"'` | the block removed; `@claim` for `User`; a caller's `@type.unsatisfiedBound` | Q48 |
| `V2-TOOL-edit-subject-test` | positive | `remove '@tests.math."doubles"'` under a current approval whose selection names it | the test removed; `voids` holds the approval with exactly `causes: [{kind: @file subject: "tests/math.vib"}, {kind: @selection subject: "@tests.math.\"doubles\""}]`, both independently known, in Q9's order | Q48, Q10; Q9: one list of causes |
| `ATK-edit-slot-parse-consumes-all` | negative | the host test over `slot::parse` for every kind with one trailing token appended | `Syntax` each time, located at the token; with the check removed the composed module has an `@error` node and `same_shape` fails | I28 |
| `ATK-edit-slot-places-section` | negative | a section inserted by a hook at the end of a construct instead of in canonical order | the reparse differs from the formatter's canonical order and `same_shape` fails; with placement in place the printed candidate equals the reader's canonical order | 01 Grammar: the sections' constraints; 01 Canonical format |
| `ATK-edit-compose-no-splice` | negative | the host test scans `slot.rs`, `staged.rs`, and `operations.rs` for a string concatenation or a byte-range replacement into a document's text, and drives every row above with `same_shape` disabled by a hook, then with `same_shape` comparing tokens instead of canonical texts | no splice site; with the check disabled the two comment shape rows fail; with token comparison the `performs {}` and respelled-atom rows are refused although their shape is unchanged, and the test fails | Q1: "No text is spliced into text"; I28 |
| `ATK-edit-slot-every-construct` | positive | the host test enumerates `CONSTRUCTS` and `ADMISSIBLE_SECTIONS` and resolves one slot of each kind on a tree that holds one of each | every kind resolves and parses; a kind the tables do not list is `InvalidInput` | Q1: the slot kinds are the reader's tables |
| `ATK-edit-staged-same-capture` | negative | the host test writes a plan's documents to a temporary copy of the tree and captures it, and captures the staged tree in memory, for a plan that creates `src/app/util.vib` in an existing directory; then a hook makes the staged tree skip a directory listing, then one that records the merged listing of `src/app/` instead of the base's | the two captures are equal in units, modules, dependencies, and diagnostics; the staged tree's `observations()` holds one entry per base-answered read, listing, kind, and absence, the base listing of `src/app/` (without `util.vib`) included, and none for an overlay-answered one; with either hook the observations differ and the test fails | Q45: "by the same discovery, layout rules, and checks as a real workspace"; Q51: "a listing the overlay extends is recorded as the base listing" |
| `ATK-edit-report-recomputed` | negative | the host test applies a plan's edits by hand to a copy, captures it, and compares `Identities` with their `uses`, rows, ceilings, recipes, and approval states with the plan's `postconditions[].after` and `voids`; then a hook makes the planner copy a postcondition from the operation's text | equal; with the hook the test fails | I11 |
| JSON validates | positive | every envelope | validates | 05 |

## Diagnostics and schema changes

Codes: `@tool.invalidPlan` (Q42); the syntax codes of a fragment error
(`@syntax.unmatchedDelimiter`, `@syntax.invalidForm`) located in the text;
the syntax, name, module, type, pattern, effect, data, and project codes of
the staged check as resulting diagnostics. Schema: the `edit` payload and
`urn:vibra:schema:v2:editPlan` (11), produced here for the first time.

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

`--write` on every edit (19); `edit rename`, `edit imports`, `edit fix`,
`lint`. The row `V2-TOOL-edit-vendored-subject-invalid` has no case: no
lock and no vendor directory is captured in this release, so no subject
can name a module under `dep/`.

## Excluded

Applying (19); the derived operations (30, 31, 32), including a plan that
holds a `@rename` operation, which step 30 owns; a position as an edit
subject.

## Completion evidence

- [ ] `conformance/rules.tsv` has one `active` row per case id of this
      step.
- [ ] Every row of "Positions" has its case; the report maps each.
- [ ] `ATK-edit-slot-parse-consumes-all`, `ATK-edit-slot-places-section`,
      `ATK-edit-compose-no-splice`, `ATK-edit-staged-same-capture`, and
      `ATK-edit-report-recomputed` were seen to fail with their checks
      removed; the report says how.
- [ ] The report quotes `slot::parse`'s whole-text check, `same_shape`'s
      comparison of the untouched subtrees' canonical texts and comment
      attachment, the staged tree's recording of a base listing it
      extends, and the planner's line that captures the staged tree.
- [ ] The validation commands exit 0.
