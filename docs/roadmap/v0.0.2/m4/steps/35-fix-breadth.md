# Step 35: fix-breadth

Kind: evidence. The findings of the third gate that were ruled `fix`,
each with a test that fails before its fix. No other step runs beside this
one. A finding that an expectation is wrong is fixed in the case, with
the sentence of the chapters that decides it, and then every executor
must meet the corrected expectation.
Depends on: 34.
Crates: `vibra-exec`, `vibra-lower`, `vibra-nexus`, `vibra-nexus-eval`,
`vibra-codegen`, `vibra-nexus-bridge`, `vibra-build`, `vibra-host`,
`vibra-conformance`, `conformance`.

## Prerequisites

- Read: `docs/roadmap/v0.0.2/m4/evidence/review-breadth.md`, which step
  34 writes; the guide of each step a finding names.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-conformance/tests/it/coverage.rs:313` | `pub(super) fn audit(milestone: &Milestone) -> Findings {` | the audit that must still pass |

## Files owned

- `docs/roadmap/v0.0.2/m4/evidence/fix-breadth.md`
- `.github/workflows/ci.yml`
- `conformance/native-gaps.tsv`, `conformance/native-parity.tsv`, and one
  new case of `conformance/cases`
- `crates/vibra-conformance`: the comparison, the inventories, the runner,
  and their tests
- the tests of `vibra-nexus-eval`, `vibra-lower`, and `vibra-build`, and
  the architecture boundary test
- the module documentation of the bridge's `harness.rs`, on its line of
  counters
- the sentence of guide [33](33-gap-inventory.md) that defines a supported
  host operation

## Ordered tasks

1. For each finding ruled `fix`: write the test that shows it, see it
   fail, fix it, and record the finding, the test, and the commit.
   Invariant: an expectation changes only with the sentence that decides
   it written beside the change, and never to the output of an executor.
2. Record each tabled finding with its owner; a missing gap is added to
   the inventory.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| each fixed finding | negative | the finding's input | its test fails before the fix and passes after | execution model |
| the slice still agrees | positive | `differential::slice_agrees` after the fixes | every document equal to its expectation | M4 README, "Exit evidence" |
| nothing regressed | positive | the tests of every package a fix touched; the corpus | pass | execution model |

## Diagnostics and schema changes

None expected.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
cargo test --locked --offline -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
```

Read: all exit 0, and beside them the package tests of every crate a fix
touched, one command per package, named in the evidence document.
Platforms: the three; the linked rows on Windows.

## Stays unavailable

The registered agreement.

## Excluded

A change no finding asks for.

## Completion evidence

- [ ] The evidence document lists every finding with its test and commit,
      or its owner.
- [ ] The validation commands exit 0.
