# Step 33: index

Kind: vertical. `query @workspace --include index`: the `@index.v2`
document with every declaration, implementation, and
reference of the local package, each declaration's claim and witness
identities, its JSON form, and the output bound.
Depends on: 24, 29.
Crates: `vibra-workspace`, `vibra-schema`, `conformance/cases`.

## Prerequisites

- Read: [05 Index records](../../../../spec/05-tooling.md#index-records) whole;
  [06 Open signatures](../../../../spec/06-runtime.md#open-signatures);
  [architecture](../architecture.md) rows I11, I17, I23;
  [questions](../spec-questions.md) Q28, Q33, Q34.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-resolve/src/snapshot.rs:439` | `pub fn canonical_text` | the model of a canonical observation writer (`@resolved.v2`) |
| `crates/vibra-ir/src/signature.rs:223` | `pub struct ImplementationRecord` | `implementations[].implementation` |
| `crates/vibra-syntax/src/schema.rs:530` | `pub fn canonical_bytes` | canonical bytes of the index |

From 08, 13, 24, 29: identities and the record builders. Proposed:
`query::index::{index, IndexDocument}`, filled into the dispatcher's
`index` entry; `vibra-schema::index` with `urn:vibra:schema:v2:index`.

## Files owned

- `crates/vibra-workspace/src/query/index.rs`
- `crates/vibra-workspace/tests/it/index.rs`
- `crates/vibra-cli/tests/it/query_index.rs`
- `crates/vibra-schema/src/index.rs`
- `crates/vibra-schema/schemas/v2/index.json`
- `crates/vibra-schema/schemas/v2/query/index.json`
- `crates/vibra-schema/tests/it/index.rs`
- the case directories of the matrix below

## Ordered tasks

1. `IndexDocument` with `format`, `revision`, `declarations` sorted by `id`,
   `implementations` sorted by the canonical bytes of `contract` then
   `receiver`, `references` sorted by source, start, end; written through
   the schema writer; the chapter's example decodes and round-trips.
2. Each declaration record: `id`, `kind`, `module`, `owner` (optional),
   `access`, `source`, `text` (the formatted source), `binding` for an
   external, `facts` when established with `claimIdentity` and
   `witnessIdentity`; an implementation record with its `members`; a
   reference record with `from`, `written`, `source`, `to`.
3. The JSON form with the same order and facts, atoms keeping `@`, absent
   fields `null`, under `metadata.index`; the VIBON text under
   `expect.index` for cases.
4. The bound: an index whose envelope would exceed the output limit is the
   exhausted envelope of step 02, `metadata.index` null, `complete: false`,
   `limits.reached: ["outputBytes"]`, status `unknown` (Q28).

## Test matrix

Cases are `query` with `@workspace --include index`, with or without
`--expand declarations`: the index is whole wherever it is stated.

| Case id | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-TOOL-index-example` | positive | the `hello` project of the chapter's example | the chapter's example, byte for byte: the module's record, the `facts` of `main`, its two references, and the tree's revision | 05: the `@index.v2` example; 05: "every declaration of the local package"; 05: "`facts` (optional, absent when the declaration has neither a claim nor a witness)" |
| `V2-TOOL-index-round-trip` | positive | the same | the JSON form decodes to the same facts; the VIBON decodes and round-trips | 07 Required coverage 15 |
| `V2-TOOL-index-facts` | positive | a project with a checked `fn`, a `proc` with a row, an `impl` | the `fn` has `facts` with `signature`, `errors`, `applications`, `contracts`, both identities; the `proc` has `ceiling` and `effects`; the `impl` has an implementation record with `members` | 05: the `facts` record |
| `V2-TOOL-index-identities-match` | positive | the trees of `V2-TOOL-claim-body-edit-same` | `claimIdentity` and `witnessIdentity` equal the host test's `Identities` | 05: "A `facts` record always holds its two identities" |
| `V2-TOOL-index-body-error` | positive | a declaration whose body has an error | `facts` with its `claimIdentity`, its header side, no `witnessIdentity`, and no `applications` | 05: "`facts` (optional, absent when the declaration has neither a claim nor a witness)"; 05: "its body side, `effects` and `applications`, rests on the declaration's own body checked to its end and is absent otherwise" |
| `V2-TOOL-index-reference-beside-error` | positive | a use inside a body with a type error; an unresolved name `missing()` | the reference in the body with the error keeps its `to`; the unresolved name leaves no reference record | 05: "`to` (`Str`, the identity of the declaration resolution bound the name to)"; 05: "A name that binds to nothing is no reference either" |
| `V2-TOOL-index-local-only` | positive | a project with a `@path` dependency and `@std` references | no dependency or `@std` declaration; references `to` their identities | 05: "The index covers the local package; a dependency or standard-library entity appears only as a reference target" |
| `V2-TOOL-index-implementation-identity` | positive | two applications `impl Feed(U8)` and `impl Feed(Str)` of a generic interface on one type, and its choice `type Item of U8` of an associated type changed to `Str` (a label in an `impl` target is `@type.typeArgumentMismatch`, 02 "Associated types") | two implementation records; a changed choice changes the implementation record and the receiver's claim | 05: "Two implementations for different applications of a generic interface never collapse into one" |
| `V2-TOOL-index-impl-members` | positive | an `impl` block with one choice and one `fn` | two entries of its implementation's `members` in written order: the choice, its `member` the associated type it chooses and no `signature`, then the `fn`; neither is a record of `declarations` | 05: the index implementation record, `members`; 05: "No member of an `impl` block, a choice included, is a record of `declarations`" |
| `V2-TOOL-index-module-declaration` | positive | the module record | no `access` and no `facts`; `text` the whole formatted module | 05: "A module declaration has no `access` and no `facts`, and its whole formatted text" |
| `V2-TOOL-index-external-binding` | positive | a library query of a declaration bound `external` is outside the local package; a local project has none | the `binding` field is absent for every local declaration, and the schema admits it | 05: "`binding` (optional record …, present for an external declaration)" |
| `V2-TOOL-index-rejected-body` | positive | a rejected `proc` | its `facts` have its `ceiling` and no `effects` and no `applications`, so no rows | 05: "A rejected body never shows exact rows or proofs"; 05: "its body side, `effects` and `applications`, rests on the declaration's own body checked to its end and is absent otherwise" |
| `V2-TOOL-query-index-bounded` | positive | a generated project with 10,000 declarations | the exhausted envelope: `metadata.index` null, `complete: false`, status `unknown`, `limits.reached: ["outputBytes"]`, a valid envelope within 16 MiB | 05: "the tool emits a bounded, valid document with status `unknown`"; Q28 |
| `V2-TOOL-index-without-expand` | positive | `--include index` alone on the tree of `V2-TOOL-index-example` | the whole index, byte for byte the document `--expand declarations` gives: the chapter's example | 05: "The index is whole wherever it is stated: it holds every declaration of the local package with or without `--expand declarations`" |
| `V2-TOOL-index-at-entity` | positive | the index at an entity subject and at `@workspace`, with and without `--expand declarations` | the two are equal byte for byte | 05: "The index describes the workspace, not the subject" |
| `V2-TOOL-index-impl-signature-reference` | positive | an `impl` member `render` whose result type `Str` is written in its signature | the reference's `from` is the `id` of the member's entry, the implementation record's `id`, `.`, and `render`; the entry's `facts` state its applications | 05: "every value `from` takes is an identity a record of the same index states"; Q66 |
| `V2-TOOL-index-impl-body-reference` | positive | an `impl` member whose body calls the top-level `seven()` | the references to `U8` and `seven` in the member have as their `from` the entry's `id`; the entry's `facts` state the `@function` application of `seven` | 05: "a reference written inside an `impl` member or a choice joins to its entry, and through it to its block, by identity"; Q66 |
| `V2-TOOL-index-impl-choice-reference` | positive | a choice `type Item of U8 endtype` | the reference to `U8` has as its `from` the choice's entry `id`; the target `Source` of `impl Source` has the owner's; the entry has no `facts` | 05: "A choice of an `impl` block is a member of its block with the block's identity, `.`, and its name"; Q66 |
| `V2-TOOL-index-dispatch-selected` | positive | `Ranked.rank(3i32)` (static), `Ranked.twice(3i32)` (default), `Ranked.rank` on `Self` and on a bounded `T` (closed), and on an interface value (dynamic) | `selected` is the `impl` member's entry `id` for the static selection and the interface member, equal to `member`, for the default one; absent for the three closed ones and the dynamic one | 05: the dispatch fact; Q66 |
| `V2-TOOL-index-impl-member-facts` | positive | a `proc` member of an `impl` block whose body performs nothing | its entry's `facts` state `effects` `{roots: []}` and `applications` `[]`, and no claim or witness identity | 05: the index implementation record, `F`; Q66 |
| JSON validates | positive | every envelope | validates against `urn:vibra:schema:v2:index` and the query schema | 05 |

## Diagnostics and schema changes

Codes: `@tool.limitExceeded` (the output bound). Schema:
`urn:vibra:schema:v2:index` (new); the `index` member of the query schema;
`@index.v2` gains a decoder.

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

Read: all exit 0; the bounded row's envelope size is in the report.

## Stays unavailable

Nothing new.

## Excluded

Embedding, ranking, storage.

## Completion evidence

- [ ] `conformance/rules.tsv` has one `active` row per case id.
- [ ] The chapter's example is reproduced byte for byte; the report shows
      the diff is empty.
- [ ] The validation commands exit 0.
