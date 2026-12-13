# Step 11: lower-core

Kind: vertical. The first forms lower: values, bindings, constructions,
patterns of one case, direct calls, and returns, with the instructions the
execution IR already has. Every other form stays refused by name, before
any instruction exists.
Depends on: 10.
Crates: `vibra-lower`.

## Prerequisites

- Read: [architecture](../architecture.md) section 2, "The slice", and
  rows I3, I5; [questions](../spec-questions.md) Q15;
  [06 Evaluation](../../../../spec/06-runtime.md#evaluation);
  [06 Tail calls](../../../../spec/06-runtime.md#tail-calls);
  [06 Native execution](../../../../spec/06-runtime.md#native-execution);
  step 06's report, for the forms the fixture uses.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-lower/src/lib.rs:118` | `pub mod form` | the refusal list, as step 02 leaves it |
| `crates/vibra-lower/src/lib.rs:223` | `pub fn lower` | the one entry of the crate |
| `crates/vibra-ir/src/program.rs:113` | `pub fn for_entry(` | the checked program of one entry |
| `crates/vibra-ir/src/expr.rs:698` | `pub enum Expr {` | the forms |
| `crates/vibra-ir/src/expr.rs:846` | `pub enum Construction {` | wrapper, case, list |
| `crates/vibra-ir/src/expr.rs:869` | `pub enum CallTarget {` | a direct call; a contract call resolved statically |
| `crates/vibra-ir/src/module_set.rs:46` | `pub enum FunctionBody {` | a source body; the others stay refused here |
| `crates/vibra-exec/src/verify.rs:174` | `pub fn verified(program: &Program) -> Result<Verified<'_>, VerifyError> {` | every lowered program passes it |
| `crates/vibra-nexus-eval/src/lib.rs:99` | `pub fn new(program: &'p Program) -> Result<Self, EvalError> {` | the tests step what they lower |
| `crates/vibra-workspace/src/lib.rs:79` | `pub use nesting::{COMMAND_STACK, SOURCE_NESTING, nesting_fault, source_nesting_limit};` | the nesting limit the deep row uses |
| `crates/vibra-conformance/tests/it/deep_nesting.rs:1` | `//!` | the model of a test on a small stack |
| `crates/vibra-nexus/src/context.rs:91` | `pub struct Stats {` | the frames held and the tail transfers made, which the tail-call row reads |

## Files owned

- `crates/vibra-lower/`

## Ordered tasks

1. Split `form::ALL` into `form::SLICE` and `form::REFUSED`, the two
   disjoint and their union the whole list; move into `SLICE` only the
   forms this step lowers. The pre-pass over the reachable functions
   answers the first form of `REFUSED`, in a fixed order, before the
   lowering allocates a function. Invariant: a refusal returns no program
   and has run no lowering code for any function.
2. Lower with explicit work lists: one over the reachable functions, one
   over the nodes of a body. Slots are assigned by a single pass; a value
   used after a move is copied by the ownership rule the verifier checks.
   Invariant: host stack use does not depend on a body's nesting or
   length.
3. The lowering admits a checked literal of `Bool`, `U8`, `Str`, or `Void`.
   A read of a module value, including the prelude's `true` and `false`,
   lowers to Global. The initializer is a function of the program and runs
   once on the first read. The other forms are a variable; `let`; a
   sequence; `return`; a direct call of a `fn`, as Call, and in tail
   position as TailCall; a construction of a wrapper without an invariant,
   of a case, of a list; `let … else` and a pattern of one case or one
   wrapper, as a variant test, a branch, and cell reads; a `match` of one
   arm whose pattern cannot fail (`form::MATCH_ONE_ARM`, the checked IR
   form of an irrefutable destructuring `let` over one wrapper or one
   case), as cell reads and slot bindings (while a `match` of two or more
   arms stays in `REFUSED` as `form::MATCH`); a contract call
   whose implementation the checked program names, as a direct call of
   that member when its body is a source body. Variant indices are read
   from the checked type's declaration order. Invariant: every origin of
   the lowered program is the checked node's.
4. The tests check a source text, lower it, verify it, step it with a
   quota of one and unbounded on a context that refuses host requests,
   and compare the entry's value with the interpreter's. These forms hold
   no arithmetic, no branch on a computed value, and no pattern of a
   list, and a type may not hold itself, so no source of this step counts
   down: the tail-call row runs a self call that never returns under a
   bounded quota and reads the context's counters, and never compares a
   value.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| a form lowers | each form of task 3 alone and nested in each other; against: the same program with one refused form added in a callee |
| a tail call | the last expression of a body; against: a call followed by a use of its value, a call under a pending `let … else` |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-form-list-closed` | negative | `SLICE` and `REFUSED` against the variants of the checked IR's enums; then with one variant's name removed from a copy of the list | a partition of every variant; the copy fails | 07: "Every admitted source form lowers, verifies, and emits completely, or the profile fails. A program is never partly executed." |
| `ATK-native-refused-before-lowering` | negative | a program whose third reachable function holds a two-arm `match` (`form::MATCH`); the lowering instrumented to count allocated functions | the refusal names `form::MATCH`; the count is zero | 06: "An executor that does not support an admitted operation MUST reject the program before running any of it." |
| `ATK-native-lower-iterative` | negative | a body nested to the source nesting limit; a sequence of 100,000 statements; both on a thread with a 256 KiB stack | both lower and verify | standing rule: no recursion on the host stack in proportion to the program |
| each form, stepped | positive | one program per form and per position, including reads of `true` and `false` and two reads of a source module value | the interpreter's value at both quotas and one initializer entry for the two reads | 07 Differential execution |
| a tail call is a TailCall | positive | `fn spin` whose body is `return spin(x)`, called by the entry and stepped under a quota of 100,000 | the block ends in a TailCall; the run yields with one frame of `spin` held, 100,000 tail transfers counted, and no growth of live bytes | 06 Tail calls |
| origins are the checked nodes' | positive | each lowered instruction's origin | a span of the source, never empty | 06 Traps |

## Diagnostics and schema changes

None. A refusal is a value of the lowering here; step 26 gives it its
diagnostic.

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

Intrinsics, guards, plans, `await`, host members, an entry with
parameters, and every form of `REFUSED`; code generation of what lowers is
exercised only from step 26.

## Excluded

A new instruction; the gap inventory's rows (33).

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed (a wildcard arm in the list's test;
      the pre-pass skipped; a recursive walk).
- [ ] The report lists `SLICE` and `REFUSED`.
- [ ] The validation commands exit 0.
