# Step 53 evidence: Conversion and proof

Step of v0.0.3 M1, [guide 53](../steps/53.md), X3-28. A callable converted
to a callable type keeps its own checks, a proved guard leaves no predicate
and still evaluates its operands, and only an exit check that remains keeps
a call in `return` from replacing the activation. All of it already held on
the stepper and in a linked process; this step adds the tests that hold it.
No lowering, instruction, routine, intrinsic row or ABI changed. Seven of
the ten cells the guide names were already matched; the other three stay
pending on [step 76](../steps/76.md) (below).

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `b5d2f6de` (cut at `d36ed6d3`; merged 35, 56 and `b5d2f6de`) |
| Branch | `m1/53-conversion-proof` |
| Spec sections | 02 Guards (Bare guards, Guards with `else`, Guards and callable types); 06 Callable contract execution (Proven guards, Conversion keeps the contract), Tail calls |
| Decisions | C2 (a proved and erased guard adds no work) |
| Target | `x86_64-pc-windows-msvc`; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper and native run |
| Runtime ABI | untouched by this step (no row, routine or raise) |

## What holds conversion and proof

| Behavior | Test |
| --- | --- |
| A named callable with `requires … else` and `ensures … else`, called directly, passed as a parameter, bound by a `let` at its callable type and returned from a function, gives the same entry consequence (7) and the same replaced candidate (9). The predicates are called only inside the callable: no adapter checks again. The consequences keep the origins written in its declaration. | `vibra-lower` `conversion::a_converted_callable_keeps_its_checks` (8 programs) |
| The guarded callable and a plain one have one checked callable type, and each is accepted where the other is. | `conversion::a_guard_with_else_leaves_the_callable_type_unchanged` |
| The call through the function value in `apply` is an indirect tail call, since the converted callable runs its exit check in its own activation; the call in the guarded callable's `return`, which an `ensures … else` follows, is not. | `conversion::an_indirect_call_of_a_converted_callable_still_replaces_the_caller` |
| A guard proved by rule 1 (`requires … else`, `ensures … else`, bare `ensures`, `requires true else`) lowers to the same program as no guard; the predicate's function is not reached; the guarded function has no intrinsic; the operand `double(3u8)` is entered once. | `conversion::a_proved_guard_leaves_no_predicate_and_evaluates_operands_once` |
| A `requires … else` proved false selects its consequence: the body does not run and the operand is entered once. | `conversion::a_guard_proved_false_selects_its_consequence` |
| C2: a `return` call replaces the activation with no guard, a proved bare `ensures`, a proved `ensures … else` and a `requires … else`; only an unproved `ensures … else` keeps the frame. | `conversion::only_a_remaining_exit_check_keeps_a_return_call_from_replacing` |
| An unproved bare guard stays a checker error: `@contract.unproved` at a direct call, `@contract.obligationLost` converting a named and an anonymous callable. With an `else` the same conversion checks and runs. | `conversion::an_unproved_bare_guard_is_a_checker_error` |
| The converted uses and a proved guard with its operand in one linked root at both quotas: exact digest, live storage back to retained. | `vibra-build` `guards::native_converted_callables_keep_their_checks` |

Each stepper program is also held to the interpreter's value and leaves
nothing live but its type nodes (`agrees`); entered functions are recorded
at each quota and must be equal.

Red checks (logs in `53-logs.zip`):

- `lower/emit.rs:continuation` replacing whenever the call is in tail
  position, pending exit or not, fails `a_converted_callable_keeps_its_checks`,
  `an_indirect_call_…` and `only_a_remaining_exit_check_…` (`red-tail-ignores-exit.log`).
- Never replacing fails `an_indirect_call_…` and `only_a_remaining_exit_check_…`
  (`red-no-tail.log`).
- `vibra-types` `check/lower.rs:lower_guard` keeping a guard proved true
  fails `a_proved_guard_…` and `only_a_remaining_exit_check_…`
  (`red-proved-kept.log`).
- A wrong expected digest fails the linked test on its exit status
  (`red-native-digest.log`), so the linked process ran.

## Cells

A focused corpus of the ten cases (`probe.log`): interpreter 10 matched;
stepper and native 7 matched, 3 unavailable, 0 failed. The seven matched
were already `matched` in `native-parity.tsv`. Lowering each of the three
others gives one refusal, `non-static contract call`, the inherited
`Ordered.greater` at `I32` (step 76):

| Case | Stays pending on |
| --- | --- |
| `V2-CONTRACT-anonymous-else-converts` | 76 |
| `V2-CONTRACT-else-converts-freely` | 76 |
| `V2-CONTRACT-where-bare-branch` | 76 (the predicate `isPositive` runs in the branch) |

No inventory cell or gap row moved. No independent guard row closes; `entry
guard` and `exit guard` stay supported.

## Verification

Logs: `53-logs.zip` (on `9a831ecf`, before the merges) and
`53-merged-logs.zip` (`merged2/` on `fd7489df` with 35 and 56, `merged3/`
on `fd177ccd` with `b5d2f6de`).

| Command | Exit | Count on the merged head |
| --- | ---: | --- |
| both archive builds | 0 | |
| `cargo test -p vibra-build --all-features` | 0 | 49 + 3 passed |
| `cargo test -p vibra-conformance --all-features differential` | 0 | 45 passed |
| `cargo test -p vibra-conformance --all-features coverage` | 0 | 32 passed (`merged3`; in `merged2` the process ended without a result line, all 32 also passed in that run's workspace pass) |
| `cargo test --workspace --all-targets --all-features --no-fail-fast` | 0 | 4,037 passed, 0 failed, 6 ignored, 46 targets (`merged2`) |
| corpus runner | 0 | 1,880 passed, 0 failed, 0 unknown, 0 unavailable; interpreter 479 matched; stepper and native 296 matched, 0 pending, 183 unavailable, 0 failed (`merged2`) |
| `cargo fmt --all --check`, host clippy, Linux-target clippy | 0 / 0 / 0 | (`merged3`) |