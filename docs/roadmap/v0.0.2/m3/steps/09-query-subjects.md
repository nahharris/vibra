# Step 09: query-subjects

Kind: vertical. The one slot grammar, parser, and resolver for `query` and
for every edit: a subject is an atom of Q48 (each part a key at the node
the parts before it reached, read by the kind of collection at the node and
its key schema), a position, a registered diagnostic code, or `@workspace`.
The `query` command becomes available: every subject form is parsed and
resolved; the `--include` and `--expand` options are validated; the
diagnostic-code and `@workspace` subjects are answered; a position, entity,
or slot subject is resolved to its node or declaration with compact
metadata. The structural record is step 10 and the semantic members step
16; until they land their includes answer `unavailable` fields through the
dispatcher of step 02, never a wrong fact.
Depends on: 02, 03, 04, 07.
Crates: `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`,
`conformance/cases`, `conformance/tools`.

## Prerequisites

- Read: [05 Workspace queries](../../../../spec/05-tooling.md#workspace-queries)
  as the batch leaves it (the atom that names a slot); [05 Command payloads](../../../../spec/05-tooling.md#command-payloads) (`query`);
  [05 Program arguments, execution and evaluation](../../../../spec/05-tooling.md#program-arguments-execution-and-evaluation) ("Limits");
  [05 Versioned envelope and results](../../../../spec/05-tooling.md#versioned-envelope-and-results) (`workspaceRevision`);
  [05 Tests and selection](../../../../spec/05-tooling.md#tests-and-selection) (the selector atom);
  [02 Declared types](../../../../spec/02-type-system.md#declared-types) (the anchor of an `impl`);
  [01 Grammar](../../../../spec/01-source-language.md#grammar) (the sections and their reserved words);
  [07 Case operations and inputs](../../../../spec/07-diagnostics-and-conformance.md#case-operations-and-inputs);
  [04 Discovery and the source snapshot](../../../../spec/04-programs-and-packages.md#discovery-and-the-source-snapshot)
  (a directory that holds no module is no part of the layout);
  [architecture](../architecture.md) "Boundary types" (Query and slots), risk 2;
  [questions](../spec-questions.md) Q18, Q30, Q32, Q33, Q36, Q37, Q42,
  Q46, Q48, Q52, Q62.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-workspace/src/format_plan.rs:47` | `pub struct WorkspaceCapture` | the one capture a query answers from |
| `crates/vibra-workspace/src/format_plan.rs:161` | `pub fn revision` | the revision the result names |
| `crates/vibra-resolve/src/snapshot.rs:218` | `pub struct Resolution` | declarations by identity and path |
| `crates/vibra-resolve/src/paths.rs:545` | `if let Some(binding) = self` | the module scope: one binding per name, a declaration or an import |
| `crates/vibra-syntax/src/source/section.rs:46` | `pub struct Construct` | a declaration's sections and nested items, for a section or `impl` part |
| `crates/vibra-syntax/src/source/keyword.rs:46` | `pub const SECTIONS: &[&str] = &[` | the reserved words that select a section |
| `crates/vibra-syntax/src/source/declaration.rs:84` | `pub struct Atom<'a> {` | the typed parts of the subject atom (step 03) |
| `crates/vibra-diagnostics/src/registry.rs:185` | `pub enum DiagnosticCode` | the code subject |
| `crates/vibra-diagnostics/src/registry.rs:224` | `pub const fn summary` | its summary |
| `crates/vibra-cli/src/check.rs:190` | `pub fn run` | the shape of a command over a capture, with limits reached |
| `crates/vibra-conformance/src/format.rs:23` | `pub struct FormatHandler` | the model of a `toolingV2` handler |

From step 02: the dispatcher table of `query::mod`, `projection::to_vibon`,
the reserved unit name `workspace`, and the empty `slot.rs`. From step 07:
`vibra_resolve::identity::implementation_name` over a target's tokens.
Proposed: `slot::{Subject, AtomPart, Slot,
SlotKind, parse_subject, resolve}`; `query::subject::resolve_subject`,
`query::{query, QueryOptions, QueryResult, Include, Expand}`;
`vibra-cli::query::run`; `vibra-schema::query_payload::QueryPayload` with
the schema `urn:vibra:schema:v2:query`;
`vibra-conformance::query::QueryHandler`.

## Files owned

- `crates/vibra-workspace/src/slot.rs`
- `crates/vibra-workspace/src/query/subject.rs`
- `crates/vibra-workspace/tests/it/slot.rs`
- `crates/vibra-workspace/tests/it/query_subject.rs`
- `crates/vibra-cli/src/query.rs`
- `crates/vibra-cli/tests/it/query_subject.rs`
- `crates/vibra-schema/src/query_payload.rs`
- `crates/vibra-schema/schemas/v2/query/compact.json`
- `crates/vibra-schema/schemas/v2/query/diagnostic.json`
- `crates/vibra-schema/tests/it/query_payload.rs`
- `crates/vibra-conformance/src/query.rs`
- `crates/vibra-conformance/tests/it/engine_reads.rs`
- `conformance/tools/revisions.ps1`
- the case directories of the matrix below

## Ordered tasks

1. `parse_subject`: `path:offset` (a confined workspace path with `/`, a
   decimal offset); `@workspace`; an atom that is a registered diagnostic
   code; any other atom, read by the reader of step 03 into its parts.
   Anything else is invalid input. Invariant: the parse touches no file;
   the registered codes and `@workspace` are read before any slot, so a
   unit named `workspace` is `@project.reservedUnitName` at capture (step
   02) and a module that spells a registered code is reached by a position.
2. `slot::resolve(capture, subject)`: walks the atom part by part from the
   root. The table of Q48, one row per node kind and part kind, read by the
   kind of collection at the node and its key schema, and no other rule: at
   a unit or a directory of modules a word selects the directory of modules
   of that name when one holds a module (a slot of kind `ModuleDirectory`,
   which no edit takes: it is no container of items and nothing to replace
   or remove), else the module file of that name, existing or to create
   (`exists: false`), so `@app.text` beside `src/app/text/child.vib` has one
   meaning and an empty `text/` is no node at all; a word that names
   neither an existing directory of modules nor an existing module file and
   is followed by another part is a virtual directory of modules, so in
   `@app.deep.util` with no `deep/` and no `deep.vib` the parts after the
   last existing container are the path of the module to create,
   `src/app/deep/util.vib`, a slot with `exists: false` whose missing
   directories the staged tree holds as virtual and the write creates; a
   part that names an existing module file is that file, never a directory,
   so a part after it is a binding lookup in it (Q48); at a module file a word
   selects the binding of that name in the module's scope (a declaration or
   an import, one per name in a well-formed module), a reserved word
   included, since a module introduces no section, so a recovered
   declaration named `do` is `@app.math.do`; a string selects the test of
   that name; at a declaration, a test, or an `impl` block a reserved word
   selects the section it introduces (an absent optional section resolves
   to an empty span at its canonical position in its construct, after the
   last written part of a lower rank, a `case` standing where `of` stands,
   else after the head, so the absent `of` of a type stands before its
   cases; a section the construct does not admit selects nothing), and when the reader also recovered a member
   of that name under the node the part is `Ambiguous` with the section and
   the member as candidates, each with its span; at a type or an interface
   a word selects the member, case, or associated type of that name (a
   reserved word that introduces no section of the owner selects a
   recovered member of that name) and the word `impl` the owner's `impl`
   blocks; at the `impl` blocks a string selects the block whose target's
   canonical text, by `implementation_name` of step 07, equals it; at an
   `impl` block a word selects a member or an associated-type choice; at the
   root a string selects the confined data document at that path
   (`project.vibon` of the root or of a local package, a `.vibon` data file
   of the workspace, else nothing); at a record value a word selects a
   field; at a dict any value or string selects the entry whose key equals
   it under the dict's key type, an integer part included; at a list whose
   schema keys its records any other value or a string selects the record
   whose key equals it, and an integer part selects the entry at that
   position from 0; at a list with no key schema an integer part selects
   the entry at that position. A position or an ordinal is the value of a
   non-negative integer literal below 2^64 whatever its suffix, so `(1)`,
   `(1u8)`, and `(1u64)` are one position; a negative or fractional part at
   a list selects nothing. A part that selects nothing is `InvalidInput`. A
   part that selects several candidates (two bindings of one name, two
   tests of one name, two blocks of one target, which a written plan may
   leave) is settled by an integer value part that follows it, the
   candidate at that position in source order from 0, the candidates built
   from the syntax tree in source order and not from what resolution kept
   after recovery; with no such part the subject is `Ambiguous(candidates)`.
   The resolver also takes the marker-only capture a failed decode of the
   root's `project.vibon` leaves (the marker's bytes and the kinds the
   capture asked, no snapshot) and admits against it exactly one subject,
   the root document as a whole (`@"project.vibon"`), resolved from the
   document's bytes, so the plan of step 17 can replace a project record
   that does not decode (Q45); every other subject against it selects
   nothing.
   Invariant: the slot's `kind` is the one the fragment parser of step 17
   takes for it; the resolver is the only one, and `query` and every edit
   call it; the `impl."…"` match calls `implementation_name` and nothing
   else.
3. `resolve_subject` and `query`: a code subject reads the registry and
   takes no snapshot (`workspaceRevision` null, Q37); every other subject
   needs the capture. A capture fault is `@command.diagnostics` with the
   empty payload and `workspaceRevision: null`; a snapshot with a document
   over the nesting limit answers the limit alone with the captured
   snapshot's revision (Q36). A path that is no module or project file of
   a local unit, an offset past the end or inside a scalar, an atom that
   selects nothing, an unknown include or expand name: invalid input. An
   ambiguous atom: `@command.diagnostics` with one `@tool.invalidPlan`, no
   primary location, one related span per candidate in source order
   (Q42). Invariant: the result names the capture's revision whenever a
   snapshot was taken.
4. The compact metadata with no include: `{nodeId, identity,
   resolvedKind}`; `resolvedKind` one of `position`, `entity`, `slot`,
   `diagnosticCode`, `workspace`; `identity` of an entity subject from the
   resolution, of a position or a slot the declaration whose span contains
   it (for a data slot, `null`); `nodeId` the slot's node for a slot
   subject. Each member not yet produced (steps 10, 16, 21, 29, 33) answers
   `{status: "unavailable", value: null}` through the dispatcher's table.
5. `QueryPayload`, the `compact` and `diagnostic` member schemas, and the
   envelope's validation.
6. `vibra-cli::query::run`, `SUPPORTED = true`; the human format prints
   the subject, kind, identity, and each present member as text.
7. `QueryHandler`: runs the subject with the case's include and expand
   lists; `expect.query` is a VIBON file compared with the projection of
   the payload as decoded values ([Q30](../spec-questions.md#q30-the-query-case-inputs-expectation-comparison));
   `expect.index` as canonical bytes. `revisions.ps1` learns to rewrite
   `workspaceRevision: "sha256:…"` and `revision: "sha256:…"` fields of a
   VIBON expectation under `expect.query` and `expect.edit`, as it
   rewrites the `revision` of every other observation.
8. The architecture test `engine_reads.rs`: every call of `std::fs` read
   functions in `vibra-workspace/src` is inside the one `FileTree`
   implementation the capture reads through (step 02), `tree.rs`, and
   nowhere else, the approval capture included; no `query` or `slot` module
   reads a file.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| every part is a key at its node, by the collection's kind and key schema | a module file; a directory of modules; a declaration; an import; a recovered declaration with a reserved name at a module; a test; a section; an absent section; a member; a case; an `impl` block by its canonical target; an `impl` member; an `impl` choice; a data document; a field; a list entry by position; a record by its key; a dict entry by a string key and by an integer key; a code; `@workspace`; a position; against: a part that selects nothing at each node kind, one that selects two, a non-canonical `impl` target, an integer at a dict read as a position |
| the ordinal settles a candidate set, from syntax | two imports of one name, the second by `(1)` and by `(1u64)`; a reserved-word section beside a recovered member of that name (ambiguous, both related); against: no ordinal (ambiguous, candidates related); an ordinal after a part that selected one thing (nothing); a negative ordinal (nothing) |

## Test matrix

Cases are `query` under `toolingV2`; a row with no case id is a host test.
`T` has `src/app/math.vib` with `double` and an import `str`, a model module
with `type User` and `impl Printable`, `tests/math.vib` with the test
`"doubles"`, and a `@path` dependency.

| Case id | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-TOOL-query-revision-named` | positive | `@workspace`, no include | `@command.ok`; `workspaceRevision` is the tree's; `resolvedKind: "workspace"`; `metadata` compact | 05: "A query answers from one captured revision" |
| `V2-TOOL-query-entity-compact` | positive | `@app.math.double` | `resolvedKind: "entity"`, `identity: {kind: "@fn", canonical: "sha256:…"}` | 05 Workspace queries: a word selects "a declaration or import of that name" |
| `V2-TOOL-query-entity-unknown` | negative | `@app.math.nope` | `@command.invalidInput`, exit 2, no diagnostic | 05: "A part that selects nothing is invalid input" |
| `V2-TOOL-query-position-path-dependency-under-dep` | positive | `dep/money/src/money/cents.vib:3`, the project declaring `money` at `dep/money` | `resolvedKind: "position"`, the identity of the declaration in its package | 05: "a module of a unit of the snapshot is local wherever it lies, for every command"; Q64 |
| `V2-TOOL-query-entity-path-dependency-under-dep` | positive | `@money.cents.cents`, the project declaring `money` at `dep/money` | `resolvedKind: "entity"`, the identity of the declaration in its package, as at any other directory | 05: "a module of a unit of the snapshot is local wherever it lies, for every command"; Q64 |
| `V2-TOOL-query-code-known` | positive, host test of `vibra-workspace` | `@type.mismatch` | `resolvedKind: "diagnosticCode"`, `metadata.diagnostic` with `level: "@error"`, `domain: "type"`, `fixCapability: "@none"`, and a non-empty `summary`; `workspaceRevision: null`. It is a host test because the summary's wording is compiler data, not fixed text (07), and a case compares the whole payload | 05 Index records: "A diagnostic code used as a query subject reads the compiler's registry" |
| `V2-TOOL-query-code-unknown` | negative | `@typo.mismatch` | `@command.invalidInput` | Q37; 05: a part that selects nothing |
| `V2-TOOL-query-position-compact` | positive | `src/app/main.vib:12` inside `double`'s body | `resolvedKind: "position"`, `identity` of `double`, `nodeId` `src/app/main.vib#<start>-<end>` | 05: "`nodeId` is `<sourceId>#<start>-<end>`" |
| `V2-TOOL-query-position-not-a-module` | negative | `notes.txt:0` | `@command.invalidInput` | Q36 |
| `V2-TOOL-query-position-dependency` | positive | a position in a `@path` dependency's module | answered | Q32 |
| `V2-TOOL-query-slot-section` | positive | `@app.math.double.do` | `resolvedKind: "slot"`, `identity` of `double`, `nodeId` the body section's span | 05: "a reserved word selects the section it introduces" |
| `V2-TOOL-query-slot-absent-section` | positive | `@app.math.double.requires` on a `fn` with no `requires` | `resolvedKind: "slot"`, `nodeId` a zero-width span at the section's canonical position | Q1: "A section slot exists for every section the construct admits … written or not" |
| `V2-TOOL-query-slot-import` | positive | `@app.math.str` where `str` is an import | `resolvedKind: "slot"`, `nodeId` the `use` form's span, `identity: null` | 05: "a declaration or import of that name" |
| `V2-TOOL-query-slot-test` | positive | `'@tests.math."doubles"'` | `resolvedKind: "slot"`, `identity` of the test (`kind: "@test"`) | 05: "a string selects a test of a module" |
| `V2-TOOL-query-slot-impl` | positive | `'@app.model.User.impl."Printable"'` and `'@app.model.User.impl."Printable".render'` | `resolvedKind: "slot"`; the block's span, then the member's with the member's identity | 05: "an `impl` block by the canonical text of its target" |
| `V2-TOOL-query-slot-impl-canonical` | positive | `'@app.list.List.impl."Iter(U8)"'` on a tree whose block is written `impl Iter( // c\n U8 )`, a line comment inside the target; then `'@app.list.List.impl."Iter( U8 )"'` | the first selects the block, since the subject's string is the target's canonical text; the second is `@command.invalidInput`, since the string is not canonical | Q46; 02: the anchor's canonical text |
| `V2-TOOL-query-slot-impl-atom-respelled` | positive | `'@app.feed.Feed.impl."Feed(@\"A\")"'` on a tree whose block is written `impl Feed(@"\u{41}")`, then on the same tree after `fmt` | both select the block: the subject key is the target's canonical text with the atom canonicalized, and formatting changes neither the key nor the anchor | Q46: "one anchor and one subject key before and after formatting"; Q62 |
| `V2-TOOL-query-slot-module-nested-to-create` | positive | `@app.deep.util` on a tree with neither `src/app/deep/` nor `src/app/deep.vib`; then `@app.deep.util` on a tree with `src/app/deep.vib` and no binding `util` in it | the first is a slot with `exists: false` at `src/app/deep/util.vib`, `deep` a virtual directory; the second is `@command.invalidInput`: `deep` is a module file, so `util` is a binding lookup that selects nothing | Q48: "the parts after the last existing container are the path of the module to create"; "a part that names an existing module file is that file, never a directory" |
| `V2-TOOL-query-slot-module-directory` | positive | `@app.text` on a tree with `src/app/text/child.vib` and no `text.vib`; `@app.text.child` | `resolvedKind: "slot"`, a slot of kind `moduleDirectory` with `nodeId: null`; then the child module's slot | Q48: "the directory of modules of that name when one holds a module" |
| `V2-TOOL-query-slot-module-beside-empty-directory` | positive | `@app.text` on a tree with `src/app/text.vib` and an empty `src/app/text/` | the module file's slot; the empty directory is no node | Q52 |
| `V2-TOOL-query-slot-dict-integer-key` | positive, host test of `vibra-workspace` | the parts `(1u8)` and `(1)` at a dict keyed by `U8` | both equal the key `1u8`; neither is read as a position. It is a host test because a capture holds modules, the project file, and the project files of dependencies, and none of them has an integer-keyed dict | Q48: "at a dict every value part is a key, an integer included" |
| `V2-TOOL-query-slot-recovered-reserved-name` | positive | `@app.math.do` on a module where the reader recovered a declaration named `do` | the declaration's slot: at a module a reserved word is a word | Q48: "a reserved word is a word here, since a module node introduces no section" |
| `V2-TOOL-query-slot-reserved-ambiguous` | negative | `@app.model.User.of` on a type where the reader recovered a member named `of` | `@command.diagnostics` with one `@tool.invalidPlan`, two related spans: the `of` section and the recovered member; `@app.model.User.of.(1)` selects the member | Q48: "the part is ambiguous: `@tool.invalidPlan` with the section and the recovered member related" |
| `V2-TOOL-query-slot-impl-choice` | positive | `'@app.list.List.impl."Iter(U8)".Item'` | the associated-type choice's span, and its identity, the block's identity, `.`, and `Item`, of kind `@associatedType` | 05: "a member or choice of an `impl` block"; Q65 |
| `V2-TOOL-query-slot-module` | positive | `@app.math` | `resolvedKind: "slot"`, `nodeId` the document node's span, `identity` the module's | 05: "a child module" |
| `V2-TOOL-query-slot-data` | positive | `'@"project.vibon".targets.(@app).effects'` | `resolvedKind: "slot"`, `nodeId` the list's span in `project.vibon`, `identity: null` | 05: "the confined data document at that workspace path" |
| `V2-TOOL-query-slot-data-entry` | positive | `'@"project.vibon".targets.(@app).effects.(0)'`, `'@"project.vibon".targets.(@app).grants.(@notes.reader)'`, `'@"project.vibon".dependencies."money"'`, `'@"project.vibon".package.name'` | the list entry, the grant record, the dict entry, the field | 05: "a value in parentheses selects a list entry by position, a record of a list keyed by `name` or a dict entry by its key" |
| `V2-TOOL-query-slot-dependency-project` | positive | `'@"money/project.vibon".targets'` | the dependency's project file's list | Q44 |
| `V2-TOOL-query-slot-section-not-admitted` | negative | `@app.math.double.performs` | `@command.invalidInput` | 01: `performs` on a `fn` is `@syntax.invalidSection`; Q1 |
| `V2-TOOL-query-slot-unknown` | negative | `@app.math.nope`, `'@tests.math."nope"'`, `'@app.model.User.impl."Nope"'`, `'@"project.vibon".targets.(@nope)'`, `'@"nope.vibon"'`, `@nope.math` | each `@command.invalidInput` | 05: "A part that selects nothing is invalid input" |
| `V2-TOOL-query-slot-ambiguous` | negative | `@app.math.str` on a tree where a written plan left two bindings `str` (an import and a declaration) | `@command.diagnostics` with one `@tool.invalidPlan`, no location, two related spans in source order | 05: "one that selects several candidates with no ordinal after it is `@tool.invalidPlan` with each candidate related"; Q42 |
| `V2-TOOL-query-slot-ordinal` | positive | `@app.math.str.(1)` and `@app.math.str.(1u64)` on the same tree | the second candidate's span, the same for both spellings | 05: "the candidate at that position in source order"; Q48: the numeric domain |
| `V2-TOOL-query-slot-candidates-from-syntax` | positive | the same tree, where resolution kept the import as the effective binding | `@app.math.str.(0)` is the import and `.(1)` the declaration, in source order, whatever resolution kept | Q48: "candidates are built from syntax in source order" |
| `V2-TOOL-query-slot-ordinal-misplaced` | negative | `@app.math.double.(0)` where `double` is one declaration; `@app.math.str.(-1)` | each `@command.invalidInput` | Q48: an integer part at a node that offers no position selects nothing; a negative part selects nothing |
| `V2-TOOL-query-slot-word-string-distinct` | negative | `@tests.math.doubles` (a word where the test's name is a string) | `@command.invalidInput` | 01 Atoms: "`@a.b` and `@a."b"` are different atoms" |
| `V2-TOOL-query-include-unknown` | negative | `--include types` | `@command.invalidInput` | 05: the option table is closed |
| `V2-TOOL-query-index-at-entity` | positive | the chapter's example of the `hello` project, `@hello.main.main --include index` | `metadata.index` is the index of the workspace, whole without `--expand declarations` | 05: "The index describes the workspace, not the subject" |
| `V2-TOOL-query-nesting-limit` | negative | a tree with a module nested 1,025 levels; subject `@workspace` | `@tool.limitExceeded` alone, status `unknown`, `limits.reached: ["sourceNesting"]`, empty payload, `workspaceRevision` the captured tree's revision | 05 Limits: "No later stage runs on the snapshot that holds such a document"; 05: "`workspaceRevision` is `null` only when no snapshot was taken" |
| `V2-TOOL-query-capture-fault` | negative | a tree whose `project.vibon` has an invalid shape | `@command.diagnostics` with the capture's one diagnostic, empty payload, `workspaceRevision: null` | 05: "A run whose project could not be captured … answers `@command.diagnostics`" |
| `ATK-engine-reads-enumerated` | negative | the architecture test given a `slot.rs` containing `std::fs::read` | the test reports it | 05 One workspace engine: "Semantic phases consume immutable inputs they are given" |
| `ATK-slot-one-resolver` | negative | `git grep -n "fn resolve" crates/vibra-workspace/src` and the call sites of `slot::resolve` in `query/` and `edit/`; `git grep -n "implementation_name" crates/vibra-workspace/src` | one definition; every subject of `query` and of every edit goes through it; the `impl."…"` match is the one call of `implementation_name`; a hook that makes `edit` resolve a subject another way fails the test | Q48: one grammar, one resolver; Q46 |
| subject grammar | negative | `src/app/main.vib:x`, `src/app/main.vib`, `main.vib:3`, `@`, a code without its `@`, `@app.math.(other)`, `@thing(0).foo` | each `@command.invalidInput` (the last two are `@syntax.invalidName` on the operand, which the command line reports as invalid input) | 05 Workspace queries; 01 Atoms |
| JSON validates | positive | every envelope of the rows above | validates against the command-result schema with the query payload | 05: "A producer MUST validate every document it emits" |
| revisions in VIBON expectations | positive | `revisions.ps1 -Check` over a case with `expect.query` | finds and checks the `workspaceRevision` field | 05 Snapshot identity; Q30 |

## Diagnostics and schema changes

Codes: `@tool.limitExceeded` (the pending includes answer a status, not a
diagnostic), `@tool.invalidPlan` (an ambiguous subject, Q42). Schema:
`urn:vibra:schema:v2:query` (new), the `query` payload of the
command-result schema with its `compact` and `diagnostic` members;
`resolvedKind` admits `slot`.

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

Read: all exit 0; `help` now lists `query` as supported with `["query"]`.

## Stays unavailable

The includes `syntax` (10), `context`, `source`, `signature`, `type`,
`visibility`, `diagnostics` (16), `effects` (21), `index` (33); every
expansion (21, 29). Each answers the unavailable status.

## Excluded

Structural and semantic facts; expansions; the index; the fragment parser,
the composition, and the staged tree (17).

## Completion evidence

- [ ] `conformance/rules.tsv` has one `active` row per case id of this
      step.
- [ ] `query::query` takes a `&WorkspaceCapture` and no path: the report
      quotes the signature.
- [ ] The report quotes the resolver's table of node kind and part kind as
      one match, and `ATK-slot-one-resolver` was seen to fail with a second
      resolver.
- [ ] The validation commands exit 0.
