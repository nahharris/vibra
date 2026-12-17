# Step 20: gen-plans

Kind: vertical. The second half of plans: the generator's arms for the
plan instruction and for an `await`, and the bridge's routines, each one
context method of step 17.
Depends on: 17, 18.
Crates: `vibra-codegen`, `vibra-nexus-bridge`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q14, Q21;
  [architecture](../architecture.md) rows I1, I9, I10;
  [06 Native execution](../../../../spec/06-runtime.md#native-execution);
  step 17's guide.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-codegen/src/function.rs:305` | `fn inst(&mut self, inst: &Inst) -> Result<(), EmitError> {` | the arm of the plan instruction |
| `crates/vibra-codegen/src/function.rs:449` | `Terminator::Call {` | the arm that gains the plan callee |
| `crates/vibra-codegen/src/function.rs:411` | `fn terminator(&mut self, term: &Terminator) -> Result<(), EmitError> {` | where a transfer ends a step |
| `crates/vibra-nexus-bridge/src/lib.rs:201` | `pub const ROUTINES: &[Routine] = &[` | the list, in `routines.rs` since step 14, gains three rows |
| `crates/vibra-nexus-bridge/src/abi.rs:33` | `pub const STATUS_WAIT: u32 = 4;` | the statuses a transfer answers; none is added |
| `crates/vibra-codegen/tests/it/totality.rs:432` | `fn every_terminator_the_stepper_runs_is_generated() {` | one of the two tests step 02 made the test over `InstKind::ALL`; it covers both plan kinds through their examples and turns from rejection to emission here with no edit |

## Files owned

- `crates/vibra-codegen/`
- `crates/vibra-nexus-bridge/src/routines.rs`
- `crates/vibra-nexus-bridge/src/generated.rs`
- `crates/vibra-nexus-bridge/tests/it/fixture.rs`
- `crates/vibra-nexus-bridge/tests/it/stepper.rs`
- `crates/vibra-nexus-bridge/tests/it/ops.rs`
- `crates/vibra-nexus-bridge/tests/it/sys.rs`
- `crates/vibra-nexus-bridge/tests/it/misuse.rs`
- `crates/vibra-nexus-bridge/tests/it/hygiene.rs`

## Ordered tasks

1. The bridge: `nexus_plan`, `nexus_await`, and `nexus_tail_await`, each
   one call of `Context::plan`, `await_plan`, and `tail_await`, with
   their rows and method names in `ROUTINES`. Invariant: after either
   `await` routine returns, the generated function returns to the
   dispatcher; it runs no further instruction of the block.
2. The generator: the plan instruction emits its capture list and one
   call; a Call or TailCall whose callee is a plan emits one call of the
   matching routine with the origin's ordinal, then the return to the
   dispatcher with the resume block saved, as an ordinary Call does. The
   kinds join `GENERATED`.
3. The tests: for each positive position of step 17, a step function
   written by hand against the routines and the same program on the
   stepper, both through `Run`.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| the routines | the positive positions of step 17, and its negative ones that a routine's arguments can express (a capture of the wrong class, an argument of an `await`, and a consumed plan are the verifier's alone); against: a plan handle that is not a plan, a capture pointer that is null with a count, a capture count past the frame |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| plans, both ways | positive | each positive position of step 17 on hand-written step functions and on the stepper, at both quotas | equal `Entered` values, equal sequences of ordinal and parent pairs, equal statistics | 06: "The stepper and generated code share these transfers." |
| an `await` ends the step | positive | the listing of a function with an `await` in mid block | the call of the routine takes the resume block, which the routine saves in the frame, and is followed by the return; no instruction between | 06: "A step runs from its saved resume block to the next checkpoint and leaves all resumable state in the context." |
| no native frame per invocation | positive | a chain of 100,000 awaits, each in tail position, and 10,000 nested ones, through hand-written step functions | completes; the native stack depth at the innermost step equals the depth at the first | 06: "The dispatcher owns push, replace, and pop. No generated Vibra call consumes another native stack frame directly." |
| misuse is a defect trap | negative | each negative position of the routines | the defect trap; the store unchanged | architecture, "What the argument does not cover" |
| the routine table still holds | positive | the table test of step 14 over the new kinds | one method per kind on both sides | architecture, row I1 |
| emission is deterministic | positive | each program emitted twice | byte-equal objects | 06 Determinism and observability |

## Diagnostics and schema changes

None. The ABI version is raised: the routine list grew.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-codegen -p vibra-nexus-bridge --all-features
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. Platforms: the three, every row; no row links.

## Stays unavailable

Lowering a procedure and an `await` (24).

## Excluded

The Host transfer (22).

## Completion evidence

- [ ] Each row is a test, named in the report.
- [ ] The `unsafe` blocks the step adds are listed with the invariant
      each relies on.
- [ ] The validation commands exit 0.
