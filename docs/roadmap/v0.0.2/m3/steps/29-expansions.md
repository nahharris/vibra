# Step 29: expansions

Kind: vertical. The expansions `references`, `members`, `calls`,
`applications`, and `declarations`, each a list of the index's records in
the index's order, under the output bound.
Depends on: 08, 13, 16.
Crates: `vibra-workspace`, `vibra-schema`, `conformance/cases`.

## Prerequisites

- Read: [05 Workspace queries](../../../../spec/05-tooling.md#workspace-queries)
  (`--expand`, "`calls` holds the edges that execute a function");
  [05 Index records](../../../../spec/05-tooling.md#index-records) (the
  record shapes); [questions](../spec-questions.md) Q28, Q34.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-resolve/src/snapshot.rs:151` | `pub struct ResolvedReference` | `references` |
| `crates/vibra-resolve/src/snapshot.rs:54` | `pub struct ResolvedDeclaration` | `declarations`, `members` |
| `crates/vibra-types/src/check/mod.rs:84` | `pub struct CheckResult` | the application facts of step 12 |
| `crates/vibra-cli/src/render.rs:471` | `pub fn emit` | the counting sink of step 02 that the bounded row reaches |

Proposed: `query::expansions::{expand, Expand}`, filled into the
dispatcher's five entries, and the record builders that step 33 reuses for
the index: `declaration_record`, `reference_record`, `application_record`.

## Files owned

- `crates/vibra-workspace/src/query/expansions.rs`
- `crates/vibra-workspace/tests/it/query_expansions.rs`
- `crates/vibra-cli/tests/it/query_expansions.rs`
- `crates/vibra-schema/schemas/v2/query/expansions.json`
- the case directories of the matrix below

## Ordered tasks

1. The record builders, in the index's field order and sort order, from
   the resolution and the facts; `facts` of a declaration record absent
   when it has neither a claim nor a witness, and each identity in it
   absent when the declaration has none; `references[].to` absent when it
   depends on failed checking.
2. `references`: the reference records whose `to` is the subject;
   `members`: the declaration records of the declarations directly inside
   the subject, a module's top-level declarations included; `calls`: the
   application facts that apply the subject (its `callee` or its
   `dispatch.member`) with kind `@function`, `@procPlan`, or `@contract`;
   `applications`: every application fact that applies the subject;
   `declarations`: every declaration record of the local package. Each is
   the index's records filtered by the subject, with the status Q34 gives.
3. The bound: an expansion whose envelope would exceed the output limit
   is the exhausted envelope of step 02, with every expansion list empty,
   `complete: false`, status `unknown`, `limits.reached` `outputBytes`
   (Q28); no list is truncated.

## Test matrix

Cases are `query` under `toolingV2`.

| Case id | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-TOOL-query-expand-references` | positive | `@app.math.double --expand references` with three uses in two modules | three reference records sorted by source, start, end, each `from` the enclosing declaration's identity | 05 Index records: `references` |
| `V2-TOOL-query-expand-references-label` | positive | `@app.source.Source.Item --expand references` on the tree of `V2-TOOL-edit-rename-associated-type` | four reference records: the use in the interface member, the use in each `impl` member, `from` the member's identity, the block's and its name, and the label in `Source(Item: I32)` | 05: `A name token is a reference exactly when what it names has an identity`; Q65 |
| `V2-TOOL-query-expand-members` | positive | `@app.model.User --expand members` | the records of its fields' owner's members: the `fn` and `proc` members | 05: `members` |
| `V2-TOOL-query-expand-calls` | positive | a `fn` called twice and passed once as a value | two application facts of kind `@function` | 05: "`calls` holds the edges that execute a function" |
| `V2-TOOL-query-expand-applications` | positive | a constructor applied, a plan built, a field read | `applications` holds `@constructor`, `@procPlan`, `@recordProjection` facts | 05: "`applications` also holds constructions, projections, collection lookups, and the building of plans" |
| `V2-TOOL-query-expand-declarations` | positive | `@workspace --expand declarations` | every declaration record of the local package sorted by `id`; none of `@std` | 05: "The index covers the local package" |
| `V2-TOOL-query-expand-declaration-facts` | positive | a declaration that checks | `facts` with `signature`, `errors: []`, `applications`, `contracts: []`, `claimIdentity`, `witnessIdentity` | 05: the `facts` record |
| `V2-TOOL-query-expand-declaration-body-error` | positive | a declaration whose body has an error | `facts` with its `claimIdentity`, `null` for `witnessIdentity`, `effects`, and `applications` | 05: "`facts` (optional, absent when the declaration has neither a claim nor a witness)"; 05: "its body side, `effects` and `applications`, rests on the declaration's own body checked to its end and is absent otherwise" |
| `V2-TOOL-query-expand-bounded` | positive | a generated tree with 20,000 references to one declaration | the exhausted envelope: `expansions.references: []`, `complete: false`, status `unknown`, `limits.reached: ["outputBytes"]`, the envelope within 16 MiB and valid | 05: "the tool emits a bounded, valid document with status `unknown`"; Q28 |
| `V2-TOOL-query-expand-unknown` | negative | `--expand bodies` | `@command.invalidInput` | 05: the option table |
| `V2-TOOL-query-calls-impl-member` | positive | `--expand calls` at the `impl` member `rank` of the tree of `V2-TOOL-index-dispatch-selected` | the one static application whose `dispatch.selected` it is, `exact`; the closed and dynamic applications of the same interface member are absent | 05: "At a member of an `impl` block `calls` lists the applications whose selection chose it"; Q34; Q66 |
| `V2-TOOL-query-applications-impl-member` | positive | `--expand calls,applications` at the same member | the two lists are equal, since only a contract application carries a dispatch | 05: "the two lists are equal there"; Q34; Q66 |
| `V2-TOOL-query-calls-interface-member-every-selection` | positive | `--expand calls` at the interface member `Ranked.rank` of the same tree | every application through it, static, closed, and dynamic, each with its selection, `exact` | 05: "An application whose selection is `closed` or `dynamic` applies the interface member alone and is listed there with its selection stated"; Q66 |
| `V2-TOOL-query-applications-default-once` | positive | `--expand calls,applications` at the default member `Ranked.twice` | its one `default` application, listed once although `selected` equals `member` | 05: "An application applies a declaration when its `callee` is that declaration, its `dispatch.member` is, or its `dispatch.selected` is"; Q66 |
| `V2-TOOL-query-calls-choice` | positive | `--expand calls,applications` at the choice of the tree of `V2-TOOL-index-impl-choice-reference` | both exact empty lists, as at the top-level type `Name` | 05: "No application applies an `impl` block or a choice"; Q66 |
| JSON validates | positive | every envelope | validates | 05 |

The `claimIdentity` and `witnessIdentity` of a `facts` record are those of
steps 08 and 13, which this step depends on.

## Diagnostics and schema changes

Codes: `@tool.limitExceeded`. Schema: the `expansions` member of the query
schema, one file.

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

Read: all exit 0.

## Stays unavailable

`--include index` (33).

## Excluded

The index document (33).

## Completion evidence

- [ ] `conformance/rules.tsv` has one `active` row per case id.
- [ ] The bounded row's envelope size is in the report.
- [ ] The validation commands exit 0.
