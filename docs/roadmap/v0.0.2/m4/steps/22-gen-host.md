# Step 22: gen-host

Kind: vertical. The second half of the Host transfer: the generator's arm
and the routine, one call of `Context::host`. With it every kind of the
execution IR has its four parts, and the test that says so becomes an
equality.
Depends on: 20, 21.
Crates: `vibra-codegen`, `vibra-nexus-bridge`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q11, Q12, Q21;
  [architecture](../architecture.md) rows I1, I4, I12;
  [06 Host calls](../../../../spec/06-runtime.md#host-calls);
  [06 Native execution](../../../../spec/06-runtime.md#native-execution);
  step 21's guide.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-codegen/src/function.rs:493` | `Terminator::Host {` | the arm, written anew |
| `crates/vibra-nexus-bridge/src/routines.rs:316` | `pub unsafe extern "C" fn nexus_host(` | the routine, written anew |
| `crates/vibra-nexus-bridge/src/lib.rs:201` | `pub const ROUTINES: &[Routine] = &[` | the list, in `routines.rs` since step 14, gains the row |
| `crates/vibra-codegen/src/descriptor.rs:159` | `pub(crate) fn define_program(` | the reply shapes are read-only data beside the constants |
| `crates/vibra-codegen/tests/it/totality.rs:402` | `fn every_instruction_the_stepper_runs_is_generated() {` | becomes the equality of the three lists |
| `crates/vibra-exec/tests/it/kinds.rs:1` | `//!` | the rejected programs the parts test counts |
| `crates/vibra-nexus-bridge/tests/it/demo.rs:20` | `fn the_bridge_drives_the_demo() {` | the foundation's scenario whose host write step 02 removed: restored here as a read |
| `crates/vibra-nexus-bridge/tests/it/stepper.rs:6` | `use vibra_exec::{` | the demo's program, which regains its transfer |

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
- `crates/vibra-nexus-bridge/tests/it/demo.rs`

## Ordered tasks

1. The bridge: `nexus_host(ctx, op, grant, args, count, shape, dst,
   resume)`, one call of `Context::host`, with the shape read from the
   descriptor's read-only data after its length is checked. Invariant:
   the routine returns to generated code only a status, and the generated
   function returns it to the dispatcher at once.
2. The generator: the arm emits the argument list, the shape's address,
   and one call, then the return to the dispatcher; the shapes of a
   program are emitted once each, in program order. The kind joins
   `GENERATED`.
3. The demo regains its host transfer. Its program in `stepper.rs` and
   the hand-written step functions of `fixture.rs` end their thousand
   tail transfers with one read through a leaf the test binds, with and
   without the trap that follows it, and `demo.rs` runs both under
   `Watched` on the broker with a world driver, at the quotas it had:
   unbounded, 1, 2, and 7. Invariant: the test names nothing of the
   launcher, so it is no file of step 23, which may run beside this step.
4. The parts test: `GENERATED`, `STEPPED`, and `InstKind::ALL` are equal;
   every kind has an entry of `vibra_exec::RULES`, which the verifier's
   suite is checked against, so each has its accepted and rejected
   programs; every kind has a routine or is emitted inline
   by a listed arm. The test reads the lists from the crates.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| the routine | the positive positions of step 21's protocol; against: a shape pointer that is null, a shape longer than the data, an argument count past the frame, a grant handle that is a scalar |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-instruction-parts` | negative | the three lists and the verifier's suite; then a copy of `InstKind::ALL` with one kind more | equal lists, and each kind has its accepted and rejected programs; the copy names the kind with no stepper arm and no generated form | 07: "A new feature updates the IR instruction, its verification, the runtime, lowering, the stepper, the generator, the observations, and the cases together." |
| host, both ways | positive | each positive position of step 21 on hand-written step functions and on the stepper, under one world, at both quotas | equal traces as decoded values, and equal `Entered` values | 06: "The stepper and generated code share these transfers." |
| the demo's transfer is back | positive | the demo with its read, with and without the trap after it, on the hand-written step functions and on the stepper at a quota of 1, 2, 7, and unbounded | equal observations at every quota; one dispatch recorded, however often the run yielded; the trapped run keeps the read's event | 06: "Suspending and resuming around a submitted host instruction MUST NOT submit it again." |
| the transfer ends the step | positive | the listing of a function with a host transfer | the call is followed by the return to the dispatcher; the resume block is an argument of the call, not saved by generated code | 06 Host calls |
| misuse is a defect trap | negative | each negative position of the routine | the defect trap; no dispatch reached the driver | architecture, "What the argument does not cover" |
| the routine table still holds | positive | the table test of step 14 over every kind | one method per kind on both sides | architecture, row I1 |
| the imports are closed | positive | the import test of step 14 over the new programs | a subset of `ROUTINES` | architecture, row I30 |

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

Lowering a host member (25).

## Excluded

Any operation step 21's reader does not cover.

## Completion evidence

- [ ] Each row is a test, named in the report; the `ATK-` row was seen to
      fail with a kind removed from `GENERATED`.
- [ ] The `unsafe` blocks the step adds are listed with the invariant
      each relies on.
- [ ] The validation commands exit 0.
