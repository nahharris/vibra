# Step 10: fix-rebase

Kind: evidence. The findings of the first gate that were ruled `fix`,
each with a test that fails before its fix. No other step runs beside this
one, so it may touch any file of steps 02 to 08.
Depends on: 09.
Crates: `vibra-exec`, `vibra-lower`, `vibra-nexus`, `vibra-nexus-eval`,
`vibra-codegen`, `vibra-nexus-bridge`, `vibra-build`, `vibra-host`,
`vibra-workspace`, `vibra-conformance`, `conformance`.

## Prerequisites

- Read: `docs/roadmap/v0.0.2/m4/evidence/review-rebase.md`, which step 09
  writes; the guide of each step a finding names.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-conformance/tests/it/coverage.rs:313` | `pub(super) fn audit(milestone: &Milestone) -> Findings {` | the audit that must still pass |

## Files owned

- `docs/roadmap/v0.0.2/m4/evidence/fix-rebase.md`
- the files the findings name, listed here by the integrator before the
  step starts

## Ordered tasks

1. For each finding ruled `fix`: write the test that shows it, see it
   fail, fix it, and record the finding, the test, and the commit in the
   evidence document. Invariant: a fix changes no slice expectation; a
   finding that needs one returns to the reviewer.
2. Record each tabled finding with its owner in the same document.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| each fixed finding | negative | the finding's input | its test fails before the fix and passes after | execution model |
| nothing regressed | positive | the tests of every package a fix touched; the corpus | pass; the counts are those of step 08's merge plus the new tests | execution model |

## Diagnostics and schema changes

None expected; a finding that needs one is a specification question
first.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
cargo test --locked --offline -p vibra-conformance --all-features
```

Read: all exit 0, and beside them the package tests of every crate a fix
touched, one command per package, named in the evidence document.
Platforms: the three.

## Stays unavailable

The whole native path.

## Excluded

A change no finding asks for.

## Completion evidence

- [ ] The evidence document lists every finding with its test and commit,
      or its owner.
- [ ] The validation commands exit 0.
