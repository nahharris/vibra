# Step 12: ir-intrinsics

Kind: vertical. The first half of the intrinsic instruction: its
verification rule with accepted and rejected programs, its method on the
context, and its arm in the stepper, for the two rows the slice needs,
`fs.validNames` and `u8.equal`. The generator still rejects it; no
lowering emits it before step 14.
Depends on: 10.
Crates: `vibra-exec`, `vibra-nexus`, `vibra-nexus-eval`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q21;
  [architecture](../architecture.md) rows I2, I4;
  [06 Compiler intrinsic registry](../../../../spec/06-runtime.md#compiler-intrinsic-registry);
  [06 Native implementations](../../../../spec/06-runtime.md#native-implementations);
  [06 Native execution](../../../../spec/06-runtime.md#native-execution).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-exec/src/lib.rs:297` | `Intrinsic {` | the instruction, which has no rule that types its operands |
| `crates/vibra-exec/src/verify.rs:47` | `pub enum VerifyErrorKind {` | the rejections of the new rule |
| `crates/vibra-exec/tests/it/kinds.rs:1` | `//!` | every kind of rejection has a program rejected for exactly it |
| `crates/vibra-nexus-eval/src/lib.rs:108` | `return Err(EvalError::Unsupported("intrinsic"));` | replaced by the row check |
| `crates/vibra-nexus-eval/src/lib.rs:198` | `Inst::Intrinsic { .. } => Err(ctx.trap(TrapCode::InvalidCheckedProgram, 0)),` | the stepper's arm |
| `crates/vibra-ir/src/external/compiler.rs:332` | `pub enum CompilerIntrinsic {` | the registry's rows |
| `crates/vibra-ir/src/external/compiler.rs:406` | `FsValidNames,` | the first row |
| `crates/vibra-ir/src/names.rs:132` | `pub fn valid_names<S: AsRef<str>>(names: &[S]) -> bool {` | the one implementation both executors call |
| `crates/vibra-interp/src/intrinsics.rs:578` | `(C::FsValidNames, [list]) => {` | the reference behaviour |
| `crates/vibra-native/src/arena.rs:276` | `pub struct Cells<'m>(Object<'m>);` | how the runtime reads a list from the arena |

## Files owned

- `crates/vibra-exec/`
- `crates/vibra-nexus/`
- `crates/vibra-nexus-eval/`

## Ordered tasks

1. `vibra-exec`: the rule of the intrinsic instruction: the row is
   registered; the operand count and each operand's class are the row's;
   the destination is empty; a consumed operand is not used again. The
   crate declares `INTRINSIC_ROWS`, the rows that have a rule, and the
   intrinsic kind's `InstKind::example` uses one of them. Invariant: one
   accepted and one rejected program for each kind of rejection.
2. `vibra-nexus`: `Context::intrinsic(row, operands, dst)`, which reads
   its operands from the arena, calls the shared implementation, and
   writes the result. `fs.validNames` calls `vibra_ir::names::valid_names`
   over the list's strings; `u8.equal` compares two scalars. Invariant: no
   algorithm is written a second time; a long row charges its work after
   it completes.
3. `vibra-nexus-eval`: the arm calls the method; `Evaluator::new` rejects,
   by the row's name, a program whose row the context has no method for;
   the intrinsic kind joins `STEPPED`. The crate exports `METHODS`, the
   context method each kind's arm calls, and each arm reaches the context
   through the entry of that table, so the table cannot differ from the
   arms.

This is a runtime half. Invariant: no public item of `vibra-nexus` or
`vibra-exec` that `vibra-codegen` or `vibra-nexus-bridge` names changes
its signature; additions only. The same holds for the items of
`vibra-nexus-eval` their tests name. The second test command of the
validation block builds and tests those two crates unchanged.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| the rule | each row accepted; against: an unregistered row, one operand too few, one too many, a scalar where a reference is owed, a full destination, a consumed operand reused |
| the method | valid names, an empty list, `.`, `..`, a name with a separator, an empty name; equal and unequal bytes at 0 and 255 |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-verify-intrinsic` | negative | one hand-built program per rejection of the Positions table | each rejected for exactly its kind; the accepted twin passes | 06: "A new IR operation arrives together with its verification rule, its accepted and rejected tests, its stepper semantics, and its code generation." |
| the stepper answers as the registry says | positive | each position of the method, through the stepper | `fs.validNames` equals `vibra_ir::names::valid_names`, the one function the interpreter's row calls; `u8.equal` equals the registry's vectors. The stepper's tests have no edge to the interpreter; step 30 compares the two executors | 06 Compiler intrinsic registry |
| an unsupported row is refused whole | negative | a verified program with a registered row outside the two | `Evaluator::new` names the row; nothing runs | 06: "An executor that does not support an admitted operation MUST reject the program before running any of it." |
| the generator still rejects | negative | a verified program with the instruction, to `emit` | unsupported, naming the kind; no object | 06: "It MUST reject an unsupported instruction and MUST NOT emit partial code." |
| the fuzzer covers the rule | positive | the verifier's random programs with the instruction in the generator's alphabet | no panic; a well-typed program over the rows steps to its results with no trap; a verified program whose operand has the right class and another type ends in the defect trap, since the verifier checks classes, not types | 07 Required implementation suites |

## Diagnostics and schema changes

None.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-exec -p vibra-nexus -p vibra-nexus-eval --all-features
cargo test --locked --offline -p vibra-codegen -p vibra-nexus-bridge --all-features
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0; the second test command shows the generator and the
bridge unchanged. Platforms: the three, every row.

## Stays unavailable

The instruction in generated code; every other intrinsic row, each a row
of the gap inventory.

## Excluded

The generator's arm and the routine (14); lowering an intrinsic call (19).

## Completion evidence

- [ ] Each row is a test, named in the report; the `ATK-` row was seen to
      fail with the class check removed.
- [ ] The report lists `INTRINSIC_ROWS` and the registry rows left out.
- [ ] The validation commands exit 0.
