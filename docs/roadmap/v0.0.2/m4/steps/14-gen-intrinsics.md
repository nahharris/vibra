# Step 14: gen-intrinsics

Kind: vertical. The second half of the intrinsic instruction: the
generator's arm and the bridge's routine. With it comes the table that
holds the stepper and generated code to one context method per
instruction, and the check that an object imports only the bridge's
routines.
Depends on: 12.
Crates: `vibra-codegen`, `vibra-nexus-bridge`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q21;
  [architecture](../architecture.md) section 3 and rows I1, I30;
  [06 Native execution](../../../../spec/06-runtime.md#native-execution).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-codegen/src/function.rs:305` | `fn inst(&mut self, inst: &Inst) -> Result<(), EmitError> {` | where an instruction becomes calls |
| `crates/vibra-codegen/src/function.rs:348` | `Inst::Intrinsic { .. } => Err(EmitError::Unsupported("an intrinsic")),` | the arm this step writes |
| `crates/vibra-codegen/src/services.rs:9` | `use vibra_nexus_bridge::{ROUTINES, Routine};` | the only source of an import |
| `crates/vibra-codegen/tests/it/totality.rs:457` | `fn an_intrinsic_anywhere_refuses_the_whole_program() {` | replaced by the row check |
| `crates/vibra-codegen/tests/it/object_shape.rs:1` | `//!` | the reader of an object's symbols and relocations |
| `crates/vibra-nexus-bridge/src/lib.rs:190` | `pub struct Routine {` | gains the name of the context method it calls |
| `crates/vibra-nexus-bridge/src/lib.rs:201` | `pub const ROUTINES: &[Routine] = &[` | the closed list |
| `crates/vibra-nexus-bridge/tests/it/fixture.rs:1` | `//!` | step functions written by hand against the routines |
| `crates/vibra-nexus-bridge/tests/it/misuse.rs:1` | `//!` | a routine stays memory-safe on a wrong call |

## Files owned

- `crates/vibra-codegen/`
- `crates/vibra-nexus-bridge/src/lib.rs`
- `crates/vibra-nexus-bridge/src/routines.rs`
- `crates/vibra-nexus-bridge/src/generated.rs`
- `crates/vibra-nexus-bridge/tests/it/fixture.rs`
- `crates/vibra-nexus-bridge/tests/it/stepper.rs`
- `crates/vibra-nexus-bridge/tests/it/ops.rs`
- `crates/vibra-nexus-bridge/tests/it/sys.rs`
- `crates/vibra-nexus-bridge/tests/it/misuse.rs`
- `crates/vibra-nexus-bridge/tests/it/hygiene.rs`

## Ordered tasks

1. The bridge's `lib.rs`: `Routine` and `ROUTINES` move into
   `routines.rs`, and `lib.rs` declares the modules and re-exports each
   module's public items whole. Invariant: after this step no generator
   step edits `lib.rs`, which is the launcher's (23): a routine or an
   item added in a module is exported by that module's one line.
2. The bridge: `nexus_intrinsic(ctx, row, operands, count, dst)`, one call
   of `Context::intrinsic`, with the pointer and count checked before use;
   its row in `ROUTINES`. Each `Routine` names the context method it
   calls. Invariant: a wrong row, a null pointer, or a count past the
   frame is the defect trap, never undefined behaviour.
3. The generator: the arm emits the operand list and one call of the
   routine, then the status check every routine call has; a row outside
   the context's rows is rejected before emission; the kind joins
   `GENERATED`.
4. The routine table's test: for each kind of `GENERATED`, the routine
   the generator imports for it and the method the stepper's arm calls
   are the same method. The stepper's side is read from a table
   `vibra-nexus-eval` exports, which its own arms are tested against.
5. The import test: the undefined symbols of the object of every program
   of the generator's suite are a subset of `ROUTINES`.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| the routine | each row with valid operands; against: an unknown row, a null operand pointer, a count of zero and of one too many, a full destination |
| the arm | the instruction first, last, and between two transfers of a block; against: a row the context lacks |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-routine-table` | negative | the three lists; then a copy of the bridge's list in which one routine names another method | every kind maps to the same set of methods on both sides, be it one method, several, or none; the copy fails | 06: "The stepper and generated code share these transfers." |
| `ATK-native-imports-closed` | negative | the object of every program of the suite; then an object with one more undefined symbol written by the test | a subset of `ROUTINES`; the extra symbol is reported | 06: "Generated code names slots and calls runtime routines." |
| the routine against the stepper | positive | a hand-written step function calling the routine, and the same program on the stepper, at each position of the routine | equal results and equal context statistics | 06 Native execution |
| the emitted calls | positive | the listing of a program with each row | one call of the routine per instruction, with the row and the slots | 06 Native execution |
| misuse is a defect trap | negative | each negative position of the routine | the defect trap; the store unchanged | architecture, "What the argument does not cover" |
| emission is deterministic | positive | each program emitted twice | byte-equal objects | 06 Determinism and observability |

## Diagnostics and schema changes

None. The ABI version is raised: the routine list grew.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-codegen -p vibra-nexus-bridge --all-features
cargo test --locked --offline -p vibra-conformance --all-features architecture_boundary
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. Platforms: the three, every row: an object for Windows
is emitted and read on every host, and no row links.

## Stays unavailable

Running generated code: nothing links before step 23.

## Excluded

Lowering an intrinsic call (19); any other row.

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed.
- [ ] The `unsafe` blocks the step adds are listed in the report with the
      invariant each relies on.
- [ ] The validation commands exit 0.
