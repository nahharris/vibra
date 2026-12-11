# Step 24: fix-identity

Kind: evidence. The fixes the review of step 23 found, each seen failing
first, with its case or host test; the rulings on the findings that are
not defects.
Depends on: 23.
Crates: `vibra-fmt`, `vibra-workspace`, `vibra-cli`, `conformance/cases`.

## Prerequisites

- Read: `docs/roadmap/v0.0.2/m3/evidence/review-identity.md` (written by
  step 23) and the integrator's rulings on it; the guides of steps 07, 08,
  11, 12, 16, 18.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-fmt/src/lib.rs:43` | `pub fn format_document` | the text source |
| `crates/vibra-resolve/src/identity.rs:133` | `pub fn identity` | the anchor |

The files owned below are those the findings can touch.

## Files owned

- `crates/vibra-fmt/src/fragment.rs`
- `crates/vibra-fmt/tests/it/fragment.rs`
- `crates/vibra-workspace/src/identity/mod.rs`
- `crates/vibra-workspace/src/identity/claim.rs`
- `crates/vibra-workspace/src/identity/witness.rs`
- `crates/vibra-workspace/src/approval.rs`
- `crates/vibra-workspace/src/approve_write.rs`
- `crates/vibra-workspace/src/present.rs`
- `crates/vibra-workspace/tests/it/claim.rs`
- `crates/vibra-workspace/tests/it/witness.rs`
- `crates/vibra-workspace/tests/it/approval.rs`
- `crates/vibra-workspace/tests/it/approve_write.rs`
- `crates/vibra-workspace/tests/it/present.rs`
- `crates/vibra-cli/src/approve/mod.rs`
- `crates/vibra-cli/src/approve/write.rs`
- `crates/vibra-cli/tests/it/approve.rs`
- `crates/vibra-cli/tests/it/approve_write.rs`
- `crates/vibra-cli/tests/it/approval.rs`
- `docs/roadmap/v0.0.2/m3/evidence/fix-identity.md`
- the case directories of the fixes

## Ordered tasks

1. For each finding ruled a defect: a case or host test written from the
   chapter that fails on the reviewed commit, then the least fix in the
   files owned.
2. For each finding ruled a limit or accepted: a sentence in
   `evidence/fix-identity.md` and, where the chapter must say so, a line
   in the report for the next spec batch.
3. A finding whose fix needs a file outside this list stops: the report
   names the file and the owner.

## Test matrix

Written by the step from the findings; each row cites the sentence of the
chapter the finding contradicted, as the M2 fix steps did. The ids are
`V2-TOOL-fix-identity-*` and `V2-GRANT-fix-approval-*`.

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| each defect | negative | the finding's probe | the chapter's behaviour; the test fails on the reviewed commit | the finding's sentence |
| `V2-TOOL-fix-identity-impl-receivers` | positive | an `impl I32` written in an interface, choosing `U8`, then `U16` | two claims of the interface | 05: the claim covers every implementation written in the declaration (RI-01) |
| `V2-TOOL-fix-identity-impl-in-type` | positive | an `impl` written in a type, its choice changed | the type's claim changes; the interface's is equal | the same |
| `ATK-fix-identity-impl-choice-plan` | negative | a plan that changes the choice of an `impl` for each of nine receivers | one `@claim` postcondition for the interface, both sides decided and different | the same |
| `V2-TOOL-fix-identity-field-order` | positive | `type User of {name: Str id: I32}` and the two fields exchanged | two claims, `order` stating each | 05: "A declared type's declaration order fixes its discriminants, rendering, and comparison order, so `order` states it" (RI-10) |
| `V2-TOOL-fix-identity-case-order` | positive | two cases exchanged; a case's fields exchanged | the type's claim changes; in the second pair the case's too | the same |
| `V2-TOOL-fix-identity-member-claims` | positive | a member's default `be 2i32`, then `be 3i32` | the member's claim and the owner's both change | 05: "An owner's claim holds each member's claim identity, so it changes whenever a member's claim does, a member's default included" (RI-11) |
| `V2-TOOL-fix-identity-query-name-error` | positive | `--expand declarations` beside a name error in another declaration | the sound record with both identities; the other with its claim, a `null` witness, and `applications: null` | 05: "The `declarations` expansion is decided per declaration"; "its body side, `effects` and `applications`, rests on the declaration's own body checked to its end and is absent otherwise" (RI-13) |
| no regression | positive | the suites of steps 07, 08, 13, 14, 18, 20 | unchanged results | execution model |

## Diagnostics and schema changes

None unless a finding names one; then the report says which.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-fmt -p vibra-workspace -p vibra-schema -p vibra-cli -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
pwsh -NoProfile -File conformance/tools/revisions.ps1 -Root conformance/cases -Check
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0.

## Stays unavailable

Unchanged.

## Excluded

Findings against the edit lane, queries, or evaluation: those go to gates
25, 27, and 37.

## Completion evidence

- [ ] `evidence/fix-identity.md` maps every finding to a fix, a ruling, or
      a stop.
- [ ] Each fix's test was seen failing on the reviewed commit; the report
      says how.
- [ ] The validation commands exit 0.
