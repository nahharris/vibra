# Step 11: edit-plan-data

Kind: infrastructure. The `EditPlan` data type, its builder with the
ordering and overlap rules, its JSON schema, and the records every edit of
M3 fills: the operations as written, the documents with their change and
revision, the edits, the postconditions of every kind, the approvals
voided. No command produces a plan yet.
Depends on: 02.
Crates: `vibra-workspace`, `vibra-schema`.

## Prerequisites

- Read: [05 Transactional edit plans](../../../../spec/05-tooling.md#transactional-edit-plans)
  as the batch leaves it (`EditPlan`, version 2); [07 Diagnostic documents and spans](../../../../spec/07-diagnostics-and-conformance.md#diagnostic-documents-and-spans)
  (`fixes`); [architecture](../architecture.md) "Boundary types" (Edit),
  section 3; [questions](../spec-questions.md) Q12, Q13, Q18, Q19, Q42,
  Q49.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-diagnostics/src/diagnostic.rs:60` | `pub struct DocumentRevision` | the revision of a document a fix was computed against |
| `crates/vibra-diagnostics/src/span.rs:23` | `pub struct ByteSpan` | an edit's half-open span |
| `crates/vibra-schema/src/diagnostic.rs:119` | `pub struct DiagnosticDocument` | `resultingDiagnostics` are rendered with it |
| `crates/vibra-schema/src/envelope.rs:217` | `pub struct Envelope` | the plan rides in the `edit` payload |

Proposed: `edit::plan::{EditPlan, Operation, Change, PlanDocument, Edit,
Postcondition, PostconditionKind, Voided, SyntaxIdentity, PlanBuilder,
Planned}`; `vibra-schema::edit_plan::{EditPlanDocument, EditPayload}` with
`urn:vibra:schema:v2:edit-plan`.

## Files owned

- `crates/vibra-workspace/src/edit/plan.rs`
- `crates/vibra-workspace/tests/it/edit_plan.rs`
- `crates/vibra-schema/src/edit_plan.rs`
- `crates/vibra-schema/schemas/v2/edit-plan.json`
- `crates/vibra-schema/tests/it/edit_plan.rs`

## Ordered tasks

1. `EditPlan`: `{schemaVersion, toolVersion, workspaceRevision,
   operations, documents, edits, resultingDiagnostics, postconditions,
   voids, complete}`; `Operation` one of `{kind: @replace subject text}`,
   `{kind: @insert subject text}`, `{kind: @remove subject}`, `{kind:
   @rename subject name}`, `{kind: @imports path}`, `{kind: @fix subject}`,
   `{kind: @format path}`, `{kind: @recover transaction
   predictedRevision}`, every `subject` an `Atom` (Q48); `PlanDocument
   {path, change, revision}` with `change` one of `@changed`, `@created`,
   `@removed` and `revision` the `sha256:` of the document's exact bytes,
   absent for a created document (Q12); `Edit {path, span, replacement,
   syntaxIdentity: {nodeId, syntaxKind}, fingerprint}` (Q13), a created
   document's one edit at `path#0-0` with the empty fingerprint;
   `Postcondition {declaration, kind, subject, before, after, uses}` with
   `kind` one of `@nominal`, `@claim`, `@witness`, `@effects`,
   `@admission`, `@recipe`, `subject`, `before`, `after` optional, and
   `uses` a list of `{site, before, after}` present for `@witness` (Q19,
   Q49, Q57); `Voided {target, identity, kind, subject}` with `kind` one of
   `@file`, `@claim`, `@binding` (Q49); `complete` a boolean (Q45).
2. `PlanBuilder`: collects edits, sorts by path then span start, and
   derives `documents` from the edits' paths with the revisions of the
   capture's bytes, a removed document from its operation. An overlap or a
   nesting is a typed refusal of the plan, never a trap (Q18): the builder
   returns `Planned::Invalid(plan, diagnostic)` with the plan as built and
   `@tool.invalidPlan`, so the caller answers `@command.diagnostics` with
   `applied: false`. Invariant: a plan that reaches `Planned::Plan` has
   sorted, non-overlapping edits and sorted postconditions and voids.
3. The JSON form and schema: the `edit` payload is `{plan, applied,
   resultingRevision}`, `plan` the plan document or `null`; the payload's
   exhausted form (Q28) is `{plan: null, applied, resultingRevision}`.
4. Fixture plans the tests of steps 17, 19, 30, 31, 32, and 34 reuse: `P`,
   one document and one edit; `S`, two documents and four edits with a
   `@claim` and three `@witness` postconditions, each with its `uses`; `C`,
   one created and one removed document; `V`, one edit with one `voids`
   entry; `R`, one `@recipe` postcondition; `I`, a plan with `complete:
   false` and the capture's diagnostics.

## Test matrix

Host tests.

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-TOOL-edit-plan-schema` | positive | each fixture plan rendered to JSON | validates against `urn:vibra:schema:v2:edit-plan`; the `edit` payload validates in an envelope | 05: "`EditPlan`, version 2" |
| `V2-TOOL-edit-plan-document-revision` | positive | a document of 5 bytes | `revision` is `sha256:` of those bytes | Q12 |
| `V2-TOOL-edit-plan-created-document` | positive | the fixture `C` | the created document has `change: @created`, no `revision`, and one edit at `#0-0` with the empty fingerprint; the removed one has `change: @removed` and no edit | Q12, Q13, Q49 |
| `V2-TOOL-edit-plan-fields` | positive | one edit | `syntaxIdentity.nodeId` is `path#start-end`; `fingerprint` is the SHA-256 of the replaced bytes | Q13 |
| `V2-TOOL-edit-plan-operations-kept` | positive | the fixture `S` | `operations` lists the two records as written, in order, each `subject` an atom | 05: "`operations` lists the operation records as the caller wrote them, each `subject` an atom" |
| `V2-TOOL-edit-plan-witness-uses` | positive | the fixture `S` | each `@witness` postcondition carries `uses` with `site`, `before`, `after`; a side absent where the use gains or loses its target | 05: the `@witness` entry "with `uses`" |
| `V2-TOOL-edit-plan-recipe-and-incomplete` | positive | the fixtures `R` and `I` | `R` has one `@recipe` postcondition with `subject` the leaf and both identities; `I` has `complete: false`, empty `postconditions` and `voids`, and the capture's diagnostics | 05: `@recipe`; "`complete` is `false` when a project edit prevented a complete staged capture" |
| sorted | positive | edits given out of order over two paths | sorted by path, then span | 05: "Edits are ordered by path and span" |
| `ATK-edit-plan-overlap-refused` | negative | two edits whose spans overlap, then two whose spans nest | `Planned::Invalid` with the plan and `@tool.invalidPlan`; no trap | 05: "A plan that is stale, ambiguous, or overlapping fails with nothing written"; Q18 |
| adjacent not overlapping | boundary | spans `3..5` and `5..7` | accepted | 05: "do not overlap" |
| postconditions sorted | positive | five postconditions of every kind out of order | sorted by declaration then kind; `before` and `after` absent where the fixture leaves them | Q19 |
| voids sorted | positive | two voids out of order | sorted by target | Q49 |
| exhausted form | positive | `EditPayload::exhausted()` of an applied plan | `{plan: null, applied: true, resultingRevision: "sha256:…"}` validates | Q28 |
| schema rejects an unknown field | negative | a plan JSON with `extra: 1`, then an operation with an unknown `kind`, then an operation whose `subject` is not an atom | the schema refuses each | 05: "Unknown input fields and versions are rejected"; "each `subject` an atom" |

## Diagnostics and schema changes

Codes: `@tool.invalidPlan` (Q42, in the registry since step 01). Schema:
`urn:vibra:schema:v2:edit-plan` (new); the `edit` payload.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-workspace -p vibra-schema -p vibra-cli -p vibra-conformance --all-features
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0.

## Stays unavailable

Every `edit` command and `lint`.

## Excluded

Computing any edit (17, 30, 31, 32); applying (19).

## Completion evidence

- [ ] Each row is a test, named in the report.
- [ ] The report quotes `PlanBuilder::build`'s overlap check and the
      `Planned::Invalid` it returns.
- [ ] The validation commands exit 0.
