# Step 17: ir-plans

Kind: vertical. The first half of plans: the instruction that builds one,
the callee that awaits one, the immutable object in the arena, and the
invocation ordinal and parent that every frame carries. Building runs
nothing; each `await` is a Call or TailCall transfer that takes the next
ordinal. The generator rejects both until step 20.
Depends on: 15.
Crates: `vibra-ir`, `vibra-exec`, `vibra-nexus`, `vibra-nexus-eval`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q14;
  [architecture](../architecture.md) section 2 and rows I2, I9, I10;
  [06 Cold plans](../../../../spec/06-runtime.md#cold-plans-and-invocation-identity);
  [06 Audit trace](../../../../spec/06-runtime.md#audit-trace);
  [06 Tail calls](../../../../spec/06-runtime.md#tail-calls).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-exec/src/lib.rs:251` | `pub enum Inst {` | gains `Plan` |
| `crates/vibra-exec/src/lib.rs:348` | `pub enum Callee {` | gains `Plan`, with the origin of its `await` |
| `crates/vibra-nexus/src/context.rs:101` | `struct Frame {` | gains the ordinal, the parent, and the origin |
| `crates/vibra-nexus/src/context.rs:417` | `pub fn call(` | the transfer an `await` uses |
| `crates/vibra-nexus/src/context.rs:469` | `pub fn tail_call(&mut self, function: u32, slots: u32, args: &[u32]) -> Done<()> {` | the transfer a tail `await` uses |
| `crates/vibra-nexus/src/context.rs:835` | `pub fn make_function(` | the model of an object that holds a function and captured cells |
| `crates/vibra-interp/src/plan.rs:30` | `pub struct Invocation {` | the reference's ordinal and parent |
| `crates/vibra-interp/src/plan.rs:138` | `pub(crate) fn await_plan(` | the reference behaviour of an `await` |
| `crates/vibra-ir/src/arena.rs:83` | `pub const FUNCTION: u8 = 9;` | the plan kind follows the grant kind |

Proposed: `vibra_ir::arena::kind::PLAN`; `Inst::Plan`;
`Callee::Plan { plan, origin }`; `Context::plan`, `Context::await_plan`,
`Context::tail_await`, `Context::invocation`.

## Files owned

- `crates/vibra-ir/src/arena.rs`
- `crates/vibra-exec/`
- `crates/vibra-nexus/`
- `crates/vibra-nexus-eval/`

## Ordered tasks

1. `vibra-exec`: `Inst::Plan { dst, function, captures }` and
   `Callee::Plan { plan, origin }` under Call and TailCall. Rules: the
   function exists and its parameter count is the capture count; each
   capture's class is the parameter's; the destination is empty; the plan
   operand of an `await` has the reference class and is not consumed by
   it; an `await` passes no further argument. Both kinds join
   `InstKind::ALL`, each with its `InstKind::example`, so the generator's
   test over the kinds covers them with no change of its source.
2. `vibra-nexus`: the plan object holds the function and the captured
   cells and is never written after `Context::plan` returns. A frame
   holds its invocation ordinal, its parent's ordinal, and the origin of
   the `await` that started it. `Run` takes the first ordinal from the
   launch sequence and gives it to the entry's frame with no parent.
   `await_plan` reads the current frame's ordinal as the parent, takes
   the next ordinal from the context, and pushes the frame with copies of
   the captures; `tail_await` reads the parent in the same way before it
   replaces the frame. A value that is not a plan is the defect trap.
   Invariant: an ordinary Call or TailCall leaves the ordinal and the
   parent of the callee equal to the caller's: a `fn` is part of its
   caller's invocation.
3. `vibra-nexus-eval`: arms for the instruction and for the callee under
   both transfers; the two kinds join `STEPPED`.

This is a runtime half. Invariant: no public item of `vibra-nexus` or
`vibra-exec` that `vibra-codegen` or `vibra-nexus-bridge` names changes
its signature; additions only. The same holds for the items of
`vibra-nexus-eval` their tests name. The second test command of the
validation block builds and tests those two crates unchanged.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| building | a plan with zero and with two captures; built and dropped; built in a loop of calls; against: a missing function, a capture count that differs, a capture of the wrong class |
| awaiting | once; twice in sequence; in tail position; a plan that awaits a plan; a `fn` called between two awaits; against: an `await` of a tuple, an `await` with an argument, a plan operand marked consumed |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-verify-plan` | negative | one hand-built program per negative position | each rejected for exactly its kind; the accepted twins pass | 06: "A new IR operation arrives together with its verification rule, its accepted and rejected tests, its stepper semantics, and its code generation." |
| `ATK-native-plan-build-inert` | negative | a program that builds a plan whose function would trap, and never awaits it | completes; the next ordinal is unchanged; no frame was pushed | 06 Cold plans and invocation identity |
| `ATK-native-plan-immutable` | negative | the plan object's bytes before the first `await`, between the two, and after | equal three times; the second invocation sees the captures the first saw | questions, Q14 |
| `ATK-native-entry-ordinal-given` | negative | an entry that awaits one plan twice, through `Run` with a first ordinal of 1 and of 5; then a copy of `Run` that numbers from 1 whatever it is given | the pairs of ordinal and parent are (2, 1), (3, 1) and (6, 5), (7, 5); the copy fails the second run | 06: "The startup reads of the recipes come first, in processing order, each an invocation with no parent; the launcher's run of the entry's plan is the next invocation" |
| `ATK-native-tail-await-parent` | negative | an awaited procedure whose body ends in a tail `await`, beside the same body with a plain `await` | in both, the inner invocation's parent is the ordinal of the body that awaited it; the tail form uses one frame | 06 Audit trace |
| ordinals follow the reference | positive | each positive position of awaiting, on the stepper and on `vibra-interp` | the same sequence of ordinal and parent pairs | 06 Audit trace |
| a quota of one changes nothing | positive | each positive position at both quotas | equal results and ordinals | 07: "Every stepper and native case runs with an unbounded scheduler quota and with a quota of one. The observations MUST agree. Equal step counts between engines are not required." |
| the generator still rejects | negative | a verified program with a plan, to `emit` | unsupported, naming the kind; no object | 06: "It MUST reject an unsupported instruction and MUST NOT emit partial code." |

## Diagnostics and schema changes

None.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-ir -p vibra-exec -p vibra-nexus -p vibra-nexus-eval --all-features
cargo test --locked --offline -p vibra-codegen -p vibra-nexus-bridge --all-features
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. Platforms: the three, every row.

## Stays unavailable

Plans in generated code (20); lowering a procedure (24); a plan stored in
a module value, passed across an actor, or with a cleanup, each a row of
the gap inventory.

## Excluded

The Host transfer, which reads the ordinals this step adds (21).

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed (the plan run at build; a capture
      moved out of the plan; the parent read after the frame is
      replaced).
- [ ] The validation commands exit 0.
