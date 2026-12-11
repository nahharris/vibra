# Step 29: fix-semantics

Kind: evidence. The findings of the second gate that were ruled `fix`,
each with a test that fails before its fix. No other step runs beside this
one, so it may touch any file of steps 11 to 27.
Depends on: 28.
Crates: `vibra-ir`, `vibra-exec`, `vibra-lower`, `vibra-nexus`,
`vibra-nexus-eval`, `vibra-codegen`, `vibra-nexus-bridge`, `vibra-build`,
`vibra-host`.

## Prerequisites

- Read: `docs/roadmap/v0.0.2/m4/evidence/review-semantics.md`, which step
  28 writes; the guide of each step a finding names.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-exec/src/verify.rs:123` | `pub fn verify(program: &Program) -> Result<(), VerifyError> {` | a finding in a rule adds its rejected program here |

## Files owned

- `docs/roadmap/v0.0.2/m4/evidence/fix-semantics.md`
- the files the findings name, listed here by the integrator before the
  step starts

## Ordered tasks

1. For each finding ruled `fix`: write the test that shows it, see it
   fail, fix it, and record the finding, the test, and the commit.
   Invariant: a fix in an instruction keeps its four parts together; a
   fix changes no slice expectation.
2. Record each tabled finding with its owner; a tabled finding about a
   form of the slice is a row of the gap inventory's notes for step 33.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| each fixed finding | negative | the finding's input | its test fails before the fix and passes after | execution model |
| nothing regressed | positive | the tests of every package a fix touched; the parts test of step 22; the corpus | pass | execution model |

## Diagnostics and schema changes

None expected; a finding that needs one is a specification question
first.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
cargo test --locked --offline -p vibra-codegen --all-features
```

Read: all exit 0, and beside them the package tests of every crate a fix
touched, one command per package, named in the evidence document.
Platforms: the three; Windows for a fix under the linked rows.

## Stays unavailable

The comparison of the three executors.

## Excluded

A change no finding asks for.

## Completion evidence

- [ ] The evidence document lists every finding with its test and commit,
      or its owner.
- [ ] The validation commands exit 0.
