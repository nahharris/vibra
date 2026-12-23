# Step 54 evidence: Tail matrix

Step of v0.0.3 M1, [guide 54](../steps/54.md), X3-28. Every call and every
`await` in tail position replaces its activation on the interpreter, the
stepper and a linked Windows process, whatever its callee, and each place
that is no tail position keeps its own.

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `be2b5b9d` (step 51 merged in) |
| Branch | `m1/54-tail-matrix` |
| Spec sections | 06 [Tail calls](../../../../spec/06-runtime.md#tail-calls), Callable contract execution, Cold plans and invocation identity |
| Decisions | [C2](../../contracts.md#c2-continuations-and-release-lines) |
| Target | `x86_64-pc-windows-msvc`; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper and native run |
| Runtime ABI | 26, unchanged: no row, routine, instruction or status is added |

## Defects found and fixed

The matrix failed on three programs that must keep one peak. Each kept one
activation per hop: about 10,000 at 10,000 hops and 100,000 at 100,000.

| Program | Cause | Change |
| --- | --- | --- |
| `return if … else await p endif`, and the same in an arm of a `match` | the lowering recognized a tail `await` only directly under its `return`, so the join of the branch counted as work. The interpreter was right | `returned` in `vibra-lower` `emit.rs` passes the joins of `if` and `match` |
| `return f(…)`, where `f` is a `fn` whose result is a plan | the checker marked no call whose result is an `Intent`, and the checked IR refused one, to keep the application of a `proc` out. Both executors build a plan there in any position | the checker marks every call in tail position, and the IR admits it |
| a `proc` member of a bound used as a value | the closure the checker builds for it awaited the member with no `return`, which no executor takes for a tail position | `closure_body` returns the `await` |

## The matrix

The programs are `crates/vibra-lower/tests/support/tails.rs`, each written
once for a call of a `fn` and once for an `await` of a `proc`.

| Part | Contents |
| --- | --- |
| Tail positions | operand of `return`; final value of a `do`; `then`, `else` and both branches of an `if`; an arm and the one arm of a `match`; a `do` in an arm in a branch; a `return` in the fallback of a `let` |
| Callees | function in a record field, a list and a dict; parameter; captured by an anonymous function; member dispatched statically, by a bound, by default and through an interface value; member as a value, concrete and of a bound; generic function as a value; under a proved bare `ensures`; under `requires … else` |
| Plans | a call whose result is a plan; `await` of a plan held in a field, a parameter and a variable |
| Work remains | `let` initializer, operand, condition, `match` subject, value a fallback tests, operand of `try`, pending `ensures … else`, the same at the end of an arm |
| C2 | the result of an interface member passed on or reboxed; the result of a static member passed on or widened |

| Executor | Tests | Bound |
| --- | --- | --- |
| Stepper | `vibra-lower` `tail_matrix` | equal peak activations and live bytes at 10,000 and 100,000; with work remaining, over 500 and 5,000 activations at those depths |
| Linked process | `vibra-build` `tail_matrix` | the tail positions and callees are the modules of one executable for calls and one for awaits, with equal peaks at 10,000 and 100,000; one control under a pending `ensures … else` grows |
| Interpreter | `vibra-conformance` `lowered_plans` `the_reference_follows_the_tail_matrix_of_calls` and `_of_awaits` | at most 6 activations at 2,000 hops; over 500 at 500 with work remaining |

Reboxing and widening cost exactly one activation more than passing the
result on, for a call and for an `await`, on the stepper and natively. No
recursion can be made of them: the member returns its own type, so neither
result can be passed to the same tail position again.

## Two transfers per hop (step 29, Q1)

Neither is the call with work after it.
`the_transfers_of_pending_work_are_the_operation_and_the_wrapper` counts
them. `return I32.add(t.even(…) 1i32)` is a call of `I32.add` in tail
position, which is one. The wrapper of a function value transfers to its
function, which is the other. With a `let` in place of the addition and a
direct callee there are none.

## Inventory

- `coverage` `tailCallInterfaceMember` and `pendingWidening` are supported on
  Windows, owner `v0.0.3-m2`. The suite row
  `a_tail_call_lowers_to_a_tail_transfer_for_every_kind_of_callee` leaves the
  file for its successors in `HOMES`.
- Two cases added, written from the specification and matched on the stepper
  and Windows: `V2-RUNTIME-tail-through-interface-member-ten-thousand` and
  `V2-RUNTIME-tail-await-at-the-end-of-a-branch`. The revision of the second
  was computed from the framing of
  [chapter 05](../../../../spec/05-tooling.md#snapshot-claim-and-witness-identity);
  the same calculation gives the recorded revision of `V2-RUNTIME-return-await-tail`.

A recursive `proc` over `Iter.next`, which chapter 06 names, waits for the
row `list.next` of step 39.

## Verification

On `512f53bd`; later commits change only this page and add the logs, in
[54-logs.zip](54-logs.zip).

| Command | Exit | Count |
| --- | ---: | --- |
| both archive builds | 0 | system `AF06F8EA…42A9A009B9`, harness `DC268856…010ABFD1690` (SHA-256) |
| tests of the 16 affected crates (of 22) | **101** | 3,543 passed, 1 failed, 5 ignored, 35 targets |
| the failed test again, alone, without the cache | 0 | 1 passed |
| corpus runner | 0 | 1,906 passed, 0 failed, 0 unknown, 0 unavailable; interpreter 504 matched; stepper and native 430 matched, 0 pending, 74 unavailable, 0 failed; no cache hit |
| `cargo fmt --all --check`, host clippy | 0 | |
| Linux-target clippy, `cargo doc` | 0 | |

The failure was `differential::every_windows_cell_says_what_native_code_did`:
the process of `V2-PROJECT-test-exhaustion-isolated`, which doubles a list
until memory is exhausted, passed its deadline of 120 seconds while the Linux
lint and the documentation were being built beside it. The corpus run of the
same commit matched that case.

Parity: 428 of 502 cases matched on the stepper and Windows at the base, 430
of 504 now: the two new cases. Gap rows 405 to 404 (M1 17 to 14, M2 387 to
389). First difference: none.
