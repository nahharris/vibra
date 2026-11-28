# Step 07: query-subjects

Kind: vertical. The `query` command becomes available: every subject form
is parsed and resolved, the position, entity, slot, diagnostic-code, and
`@workspace` subjects included; the `--include` and `--expand` options are
validated; the diagnostic-code and `@workspace` subjects are answered; a
position, entity, or slot subject is resolved to its node or declaration
with compact metadata. The structural record is step 08 and the semantic
members step 14; until they land their includes answer `unavailable`
fields through the dispatcher of step 02, never a wrong fact.
Depends on: 02.
Crates: `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`,
`conformance/cases`, `conformance/tools`.

## Prerequisites

- Read: [05 Workspace queries](../../../../spec/05-tooling.md#workspace-queries)
  as the batch leaves it (the slot subjects); [05 Command payloads](../../../../spec/05-tooling.md#command-payloads) (`query`);
  [05 Program arguments, execution and evaluation](../../../../spec/05-tooling.md#program-arguments-execution-and-evaluation) ("Limits");
  [05 Versioned envelope and results](../../../../spec/05-tooling.md#versioned-envelope-and-results) (`workspaceRevision`);
  [05 Tests and selection](../../../../spec/05-tooling.md#tests-and-selection) (the selector grammar);
  [02 Declared types](../../../../spec/02-type-system.md#declared-types) (the anchor of an `impl`);
  [07 Case operations and inputs](../../../../spec/07-diagnostics-and-conformance.md#case-operations-and-inputs);
  [questions](../spec-questions.md) Q30, Q32, Q33, Q36, Q37, Q48.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-workspace/src/format_plan.rs:53` | `pub struct WorkspaceCapture` | the one capture a query answers from |
| `crates/vibra-workspace/src/format_plan.rs:150` | `pub fn revision` | the revision the result names |
| `crates/vibra-resolve/src/snapshot.rs:218` | `pub struct Resolution` | declarations by identity and path |
| `crates/vibra-syntax/src/source/section.rs:46` | `pub struct Construct` | a declaration's sections and nested items, for a section or `impl` subject |
| `crates/vibra-diagnostics/src/registry.rs:185` | `pub enum DiagnosticCode` | the code subject |
| `crates/vibra-diagnostics/src/registry.rs:224` | `pub const fn summary` | its summary |
| `crates/vibra-cli/src/check.rs:172` | `pub fn run` | the shape of a command over a capture, with limits reached |
| `crates/vibra-conformance/src/format.rs:23` | `pub struct FormatHandler` | the model of a `toolingV2` handler |

From step 02: the dispatcher table of `query::mod` and
`projection::to_vibon`. Proposed: `query::subject::{Subject, DataPart,
parse_subject, resolve_subject}`, `query::{query, QueryOptions,
QueryResult, Include, Expand}`; `vibra-cli::query::run`;
`vibra-schema::query_payload::QueryPayload` with the schema
`urn:vibra:schema:v2:query`; `vibra-conformance::query::QueryHandler`.

## Files owned

- `crates/vibra-workspace/src/query/subject.rs`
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
   decimal offset); a canonical entity atom; a test selector
   (`@tests.m::"name"`); an import (`@module::name`, an identifier after
   `::`); an `impl` (`OWNER#impl(TARGET)`, `TARGET` the target in the
   anchor's spelling, optionally `.member`); a module atom; any of these
   followed by `#` and a section keyword; a data slot (`project.vibon` or a
   confined path ending in `project.vibon`, then `#` and a field path whose
   parts are identifiers, with `[@atom]` or `["str"]` keys); a registered
   diagnostic code; `@workspace`. Anything else is invalid input.
   Invariant: the parse touches no file, and the grammar is one table of
   forms the report quotes.
2. `resolve_subject` and `query`: a code subject reads the registry and
   takes no snapshot (`workspaceRevision` null, Q37); every other subject
   needs the capture. A capture fault is `@command.diagnostics` with the
   empty payload and `workspaceRevision: null`; a snapshot with a document
   over the nesting limit answers the limit alone with the captured
   snapshot's revision (Q36). A path that is no module or project file of
   a local unit, an offset past the end or inside a scalar, an atom that
   resolves to nothing, a selector that names no test, an import name no
   `use` of the module binds, an `impl` target no block of the owner
   spells, a section the construct does not admit, a data path that names
   no slot, an unknown include or expand name: invalid input; a subject
   that resolves to two slots (an `impl` target given without the
   arguments that tell two blocks apart): invalid input. Invariant: the
   result names the capture's revision whenever a snapshot was taken.
3. The compact metadata with no include: `{nodeId, identity,
   resolvedKind}`; `resolvedKind` one of `position`, `entity`, `slot`,
   `diagnosticCode`, `workspace`; `identity` of an entity subject from the
   resolution, of a position or a slot the declaration whose span contains
   it (for a data slot, `null`); `nodeId` the slot's node for a slot
   subject. Each member not yet produced (steps 08, 14, 19, 27, 31) answers
   `{status: "unavailable", value: null}` through the dispatcher's table.
4. `QueryPayload`, the `compact` and `diagnostic` member schemas, and the
   envelope's validation.
5. `vibra-cli::query::run`, `SUPPORTED = true`; the human format prints
   the subject, kind, identity, and each present member as text.
6. `QueryHandler`: runs the subject with the case's include and expand
   lists; `expect.query` is a VIBON file compared with the projection of
   the payload as decoded values ([Q30](../spec-questions.md#q30-the-query-case-inputs-expectation-comparison));
   `expect.index` as canonical bytes. `revisions.ps1` learns to rewrite
   `workspaceRevision: "sha256:…"` and `revision: "sha256:…"` fields of a
   VIBON expectation under `expect.query` and `expect.edit`, as it
   rewrites the `revision` of every other observation.
7. The architecture test `engine_reads.rs`: every call of `std::fs` read
   functions in `vibra-workspace/src` is in `discovery.rs`, `snapshot.rs`,
   `approval.rs`, `edit/journal.rs`, or `format_plan.rs`; no `query`
   module reads a file.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| every subject form parses and resolves | a position; an entity; a test; an import; an `impl`; an `impl` member; a module; a section; a data slot; a code; `@workspace`; against: a malformed form of each, and one that resolves to nothing or to two |

## Test matrix

Cases are `query` under `toolingV2`; a row with no case id is a host test.

| Case id | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-TOOL-query-revision-named` | positive | `@workspace`, no include | `@command.ok`; `workspaceRevision` is the tree's; `resolvedKind: "workspace"`; `metadata` compact | 05: "A query answers from one captured revision" |
| `V2-TOOL-query-entity-compact` | positive | `@app.math.double` | `resolvedKind: "entity"`, `identity: {kind: "@fn", canonical: "sha256:…"}` | 05 Workspace queries: "a canonical entity atom" |
| `V2-TOOL-query-entity-unknown` | negative | `@app.math.nope` | `@command.invalidInput`, exit 2, no diagnostic | 05 Command surface: "A subject that matches nothing … is invalid input" |
| `V2-TOOL-query-code-known` | positive | `@type.mismatch` | `resolvedKind: "diagnosticCode"`, `metadata.diagnostic` with `level: "@error"`, `domain: "type"`, `fixCapability: "@none"`; `workspaceRevision: null` | 05 Index records: "A diagnostic code used as a query subject reads the compiler's registry" |
| `V2-TOOL-query-code-unknown` | negative | `@typo.mismatch` | `@command.invalidInput` | Q37 |
| `V2-TOOL-query-position-compact` | positive | `src/app/main.vib:12` inside `double`'s body | `resolvedKind: "position"`, `identity` of `double`, `nodeId` `src/app/main.vib#<start>-<end>` | 05: "`nodeId` is `<sourceId>#<start>-<end>`" |
| `V2-TOOL-query-position-not-a-module` | negative | `notes.txt:0` | `@command.invalidInput` | Q36 |
| `V2-TOOL-query-position-dependency` | positive | a position in a `@path` dependency's module | answered | Q32 |
| `V2-TOOL-query-slot-section` | positive | `@app.math.double#do` | `resolvedKind: "slot"`, `identity` of `double`, `nodeId` the body section's span | 05: "a section of a declaration by the declaration's subject, `#`, and the section's keyword" |
| `V2-TOOL-query-slot-absent-section` | positive | `@app.math.double#requires` on a `fn` with no `requires` | `resolvedKind: "slot"`, `nodeId` a zero-width span at the section's canonical position | Q1: "A section slot exists for every section the construct admits … written or not" |
| `V2-TOOL-query-slot-import` | positive | `@app.math::str` | `resolvedKind: "slot"`, `nodeId` the `use` form's span, `identity: null` | 05: "an import by its module's atom, `::`, and its local name" |
| `V2-TOOL-query-slot-test` | positive | `@tests.math::"doubles"` | `resolvedKind: "slot"`, `identity` of the test (`kind: "@test"`) | 05: "a test by its selector" |
| `V2-TOOL-query-slot-impl` | positive | `@app.model.User#impl(Printable)` and `…#impl(Printable).render` | `resolvedKind: "slot"`; the block's span, then the member's with the member's identity | 05: "an `impl` block by its owner's atom and `#impl(TARGET)`" |
| `V2-TOOL-query-slot-module` | positive | `@app.math` | `resolvedKind: "slot"`, `nodeId` the document node's span, `identity` the module's | 05: "a module by its atom" |
| `V2-TOOL-query-slot-data` | positive | `project.vibon#targets[@app].effects` | `resolvedKind: "slot"`, `nodeId` the list's span in `project.vibon`, `identity: null` | 05: "the project file of a local package, or a record, list, or entry of it" |
| `V2-TOOL-query-slot-section-not-admitted` | negative | `@app.math.double#performs` | `@command.invalidInput` | 01: `performs` on a `fn` is `@syntax.invalidSection`; Q1 |
| `V2-TOOL-query-slot-unknown` | negative | `@app.math::nope`, `@tests.math::"nope"`, `@app.model.User#impl(Nope)`, `project.vibon#targets[@nope]` | each `@command.invalidInput` | 05: "A subject that matches nothing … is invalid input" |
| `V2-TOOL-query-slot-ambiguous` | negative | `@app.model.Seq#impl(Iter)` where `Seq` has `impl Iter(U8)` and `impl Iter(Str)` | `@command.invalidInput` | 05: "or several things, is invalid input" |
| `V2-TOOL-query-include-unknown` | negative | `--include types` | `@command.invalidInput` | 05: the option table is closed |
| `V2-TOOL-query-include-pending` | positive | `@app.math.double --include type` before step 14 | `metadata.type` is `{status: "unavailable", value: null}` | 05: "`unavailable` (with a `null` value)" |
| `V2-TOOL-query-nesting-limit` | negative | a tree with a module nested 1,025 levels; subject `@workspace` | `@tool.limitExceeded` alone, status `unknown`, `limits.reached: ["sourceNesting"]`, empty payload, `workspaceRevision` the captured tree's revision | 05 Limits: "No later stage runs on the snapshot that holds such a document"; 05: "`workspaceRevision` is `null` only when no snapshot was taken" |
| `V2-TOOL-query-capture-fault` | negative | a tree whose `project.vibon` has an invalid shape | `@command.diagnostics` with the capture's one diagnostic, empty payload, `workspaceRevision: null` | 05: "A run whose project could not be captured … answers `@command.diagnostics`" |
| `ATK-engine-reads-enumerated` | negative | the architecture test given a `query/subject.rs` containing `std::fs::read` | the test reports it | 05 One workspace engine: "Semantic phases consume immutable inputs they are given" |
| subject grammar | negative | `src/app/main.vib:x`, `src/app/main.vib`, `main.vib:3`, `@`, a code without its `@`, `@app.math#do` (a module has no section), `@app.math::"x"` (a string after a module that is not `@tests`), `project.vibon#targets.@app` | each `@command.invalidInput` | 05 Workspace queries |
| JSON validates | positive | every envelope of the rows above | validates against the command-result schema with the query payload | 05: "A producer MUST validate every document it emits" |
| revisions in VIBON expectations | positive | `revisions.ps1 -Check` over a case with `expect.query` | finds and checks the `workspaceRevision` field | 05 Snapshot identity; Q30 |

## Diagnostics and schema changes

Codes: `@tool.limitExceeded` (the pending includes answer a status, not a
diagnostic). Schema: `urn:vibra:schema:v2:query` (new), the `query` payload
of the command-result schema with its `compact` and `diagnostic` members;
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

The includes `syntax` (08), `context`, `source`, `signature`, `type`,
`visibility`, `diagnostics` (14), `effects` (19), `index` (31); every
expansion (19, 27). Each answers the unavailable status.

## Excluded

Structural and semantic facts; expansions; the index; the edit engine's
use of slots (15).

## Completion evidence

- [ ] `conformance/rules.tsv` has one `active` row per case id of this
      step.
- [ ] `query::query` takes a `&WorkspaceCapture` and no path: the report
      quotes the signature.
- [ ] The report quotes the subject grammar as one table.
- [ ] The validation commands exit 0.
