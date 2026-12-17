# Step 24: lower-plans

Kind: vertical. Procedures lower: a call of a `proc` builds a plan and
runs nothing, an `await` is a Call transfer on the plan, and an `await`
in tail position is a TailCall transfer unless something is pending.
Guards on a procedure are those of step 19, evaluated at each `await`.
Depends on: 19, 20.
Crates: `vibra-lower`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q13, Q14;
  [architecture](../architecture.md) section 2, "The slice", and rows I9,
  I10; [06 Cold plans](../../../../spec/06-runtime.md#cold-plans-and-invocation-identity);
  [06 Callable contract execution](../../../../spec/06-runtime.md#callable-contract-execution);
  [06 Tail calls](../../../../spec/06-runtime.md#tail-calls);
  step 17's guide.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-ir/src/expr.rs:698` | `pub enum Expr {` | the call of a procedure and the `await` |
| `crates/vibra-ir/src/expr.rs:904` | `pub struct Arguments {` | the arguments a plan captures |
| `crates/vibra-ir/src/module_set.rs:99` | `pub struct CheckedFunction {` | a procedure and its guards |
| `crates/vibra-lower/src/lib.rs:223` | `pub fn lower` | the entry of the crate, as step 19 leaves it |
| `crates/vibra-interp/src/plan.rs:138` | `pub(crate) fn await_plan(` | the reference: guards run at the `await`, in the new invocation |

## Files owned

- `crates/vibra-lower/`

## Ordered tasks

1. A procedure lowers as a function whose parameters are its declared
   parameters; its guards are the blocks of step 19 at the function's
   start and exit, so they run once per invocation.
2. A call whose callee is a procedure lowers to the plan instruction over
   the evaluated arguments, in argument order. Invariant: no transfer is
   emitted at a plan's construction.
3. `await e` lowers to a Call whose callee is the plan in `e`'s slot,
   with the origin of the `await`; the plan stays owned by its slot, so a
   second `await` of the same binding is the same lowering. In tail
   position, in a function with no exit guard and nothing pending, it
   lowers to a TailCall. Invariant: the plan operand is never marked
   consumed by an `await`.
4. The forms `Await`, the procedure call, and the procedure body move
   from `REFUSED` to `SLICE`.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| a plan | built and awaited once; built once and awaited twice; built and never awaited; built in one function and awaited in another; against: a plan stored in a record field, which stays refused |
| a tail `await` | the last expression of a procedure's body; against: the same under an exit guard, and followed by a use of the value |
| a procedure's guard | false at the first `await` and true at the second, through a parameter; against: the guard evaluated at the plan's construction |
| a bare guard of a procedure | discharged where its plan is built, beside the same source with the guard removed, compared as whole lowered programs and stepped at both quotas; against: any instruction in which the two differ |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| built once, awaited twice | positive | the shape of the fixture without its host member: a procedure that returns its argument | two invocations with distinct ordinals and the entry as parent, equal to the interpreter's, at both quotas | 06 Cold plans and invocation identity |
| construction emits no transfer | negative | the lowered function of a body that builds three plans | three plan instructions and no Call between them | questions, Q14 |
| a guard runs per invocation | positive | the third position | the consequence at the first `await`, the body's value at the second | 06 Callable contract execution |
| a bare guard of a procedure adds no code | positive | the fourth position | the two lowered programs are equal once origins are erased, and end alike at both quotas | 06: "An obligation that is unproved or unsupported MUST NOT become a run-time assertion." |
| a tail `await` is a TailCall | positive | the positive tail position, 100,000 awaits deep | completes with one frame; the parents are the reference's | 06 Tail calls |
| a pending exit guard prevents it | negative | the tail position under an exit guard | a Call, then the exit block | 07: "A pending `ensures … else`, widening, or cleanup prevents a tail transfer." |
| each position, stepped | positive | one program per positive position | the interpreter's value and ordinals at both quotas | 07 Differential execution |
| a stored plan is refused | negative | a plan placed in a record | refused under the form's name before any instruction | 06 Native execution |

## Diagnostics and schema changes

None.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-lower --all-features
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. Platforms: the three, every row.

## Stays unavailable

Host members and an entry with leaves (25); records, which no value enters
yet, a plan or another; closures over plans; and procedures as values, each a
row of the gap inventory. A plan is a value like any other, so a case, a
wrapper, and a list hold one.

## Excluded

A new instruction.

## Completion evidence

- [ ] Each row is a test, named in the report.
- [ ] The report gives the text form of the lowered fixture shape.
- [ ] The validation commands exit 0.
