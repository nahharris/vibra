# Step 19: lower-guards

Kind: vertical. Guards lower to blocks: an entry guard with a consequence,
an exit guard with a consequence, and the invariant of a wrapper's
construction. A bare guard lowers to nothing, because the checked IR has
no node for one. Intrinsic calls lower to the instruction of steps 12 and
14, which the predicates need.
Depends on: 11, 14.
Crates: `vibra-lower`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q13;
  [architecture](../architecture.md) rows I6, I7, I8;
  [02 Guards](../../../../spec/02-type-system.md#guards),
  [Bare guards](../../../../spec/02-type-system.md#bare-guards),
  [Guards with else](../../../../spec/02-type-system.md#guards-with-else);
  [02 Type invariants](../../../../spec/02-type-system.md#type-invariants);
  [06 Callable contract execution](../../../../spec/06-runtime.md#callable-contract-execution);
  [06 Tail calls](../../../../spec/06-runtime.md#tail-calls).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-ir/src/expr.rs:974` | `pub struct Guard {` | an entry guard of a checked function |
| `crates/vibra-ir/src/expr.rs:983` | `pub struct ExitGuard {` | an exit guard, with the candidate's binding |
| `crates/vibra-ir/src/module_set.rs:99` | `pub struct CheckedFunction {` | holds an optional entry guard and an optional exit guard, each with a consequence, and nothing else: a bare guard has no representation |
| `conformance/cases/CONTRACT/V2-CONTRACT-bare-requires-unproved/case.toml:1` | `id = "V2-CONTRACT-bare-requires-unproved"` | the checker rejects a bare `requires` no rule discharges, so no accepted program holds one undischarged |
| `crates/vibra-ir/src/module_set.rs:46` | `pub enum FunctionBody {` | an intrinsic body, lowered here |
| `crates/vibra-ir/src/expr.rs:846` | `pub enum Construction {` | a wrapper whose type has an invariant |
| `crates/vibra-lower/src/lib.rs:223` | `pub fn lower` | the entry of the crate, as step 11 leaves it |
| `crates/vibra-exec/src/lib.rs:357` | `pub enum Terminator {` | Branch and Return are all a guard needs |

## Files owned

- `crates/vibra-lower/`

## Ordered tasks

1. A call whose target's body is an intrinsic of `INTRINSIC_ROWS` lowers
   to the instruction; any other row stays in `REFUSED` under its own
   name.
2. An entry guard `requires C else V`: the function's first blocks
   evaluate `C` once; on true control enters the body; on false they
   evaluate `V` once and Return it, through no exit guard. A declaration
   has at most one `requires`. Invariant: no trap terminator is emitted
   for a guard, and the body's blocks are unreachable from the false edge.
3. An exit guard `ensures C else V`: every return of the body jumps to
   one exit block with the candidate in the guard's binding; the block
   evaluates `C` once; on true it Returns the candidate; on false it
   evaluates `V` once and Returns it. Invariant: a function with an exit
   guard has no TailCall in its body, and the consequence's value passes
   through no guard again.
4. A construction of a wrapper whose type has an invariant with a
   consequence: the predicate over the candidate, then the `ok` case
   around the wrapper or the `err` case around the consequence, with the
   indices of the checked `Result`.

A bare guard has no task: the type of a checked function cannot hold one,
so the lowering has nothing to lower and nothing to refuse. What can
change is the type. The lowering therefore reads a `CheckedFunction` by
one pattern that names every field and has no rest pattern, so a field
added to the checked IR, for a bare guard or for anything else, stops this
crate's build until the lowering says what it does with it.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| an entry guard | true and false; a guarded function that calls a guarded function, the first guard false, the second false; a guard whose predicate calls a `fn`; against: the body's effects on the false edge |
| an exit guard | true and false; a body with two returns; a body whose last expression is a call; against: a TailCall in such a body, the consequence checked again |
| a bare guard | discharged by a literal argument at a direct call, beside the same source with the guard removed, compared as whole programs; where a plan is built, the two checked programs compared, the lowered ones being step 24's; against: a checked function with a field the lowering does not name |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-guard-no-trap` | negative | every lowered function of the guard positions, read for a trap terminator and for an edge from a false guard into the body | none of either; the false edge reaches only the consequence and a Return | 02 Guards with `else` |
| `ATK-native-bare-guard-no-code` | positive | a source whose bare guard is discharged at its call and the same source with the guard removed, both checked and lowered whole | the two lowered programs, the caller and every reachable function, are equal once origins are erased | 06: "An obligation that is unproved or unsupported MUST NOT become a run-time assertion." |
| a checked function is read whole | negative | the lowering's source, read for its pattern of `CheckedFunction`; in the report, the build with one field added to the type | one pattern, every field named, no rest pattern; the build fails at that pattern | questions, Q13 |
| `ATK-native-exit-guard-once` | negative | a body whose candidate fails the exit guard, with a consequence that would fail it too; a predicate that counts its evaluations through a `fn` the test can observe | the consequence is returned; the predicate ran once | 07: "A pending `ensures … else`, widening, or cleanup prevents a tail transfer." |
| each position, stepped | positive | one program per positive position | the interpreter's value at both quotas | 07 Differential execution |
| a wrapper with an invariant | positive | a valid and an invalid path list through the construction | `ok` around the wrapper; `err` around the consequence | 02 Type invariants |
| an intrinsic outside the rows | negative | a program that calls another registered row | refused under the row's name before any instruction | 06 Native execution |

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

Guards on a procedure's plan before step 24; a guard on a callable type's
value, widening, and cleanup, each a row of the gap inventory.

## Excluded

A new instruction; the written review of sound removal of discharged
guards, which is the checker's and v0.0.3's.

## Completion evidence

- [ ] Each row is a test, named in the report; each negative row was seen to
      fail with its protection removed (a trap emitted on the false edge;
      the exit block entered from the consequence), and the lowering was
      seen not to build with a field added to `CheckedFunction`.
- [ ] The report gives the text form of one lowered function per guard
      kind.
- [ ] The validation commands exit 0.
