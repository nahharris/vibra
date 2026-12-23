# Step 29 evidence: Callable header

Step of v0.0.3 M1, [guide 29](../steps/29.md), X3-14. Tail recursion
through a callback has bounded peak activations, on the stepper and in a
linked process, whatever holds the callee.

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `bced8b3b` (unchanged at the final fetch) |
| Branch | `m1/29-callable-header` |
| Spec sections | 02 Generics, Functions as values, Application; 06 Generic instantiation, Tail calls |
| Decisions | the [descriptor design](../design/descriptors.md), Function values, closures and plans (one paragraph added) |
| Target | `x86_64-pc-windows-msvc`, rustc 1.96.1; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper and native run |
| Runtime ABI | the version of the integration base: no instruction, routine, row, status or layout is added |
| Frame | `@rootFrame.v1`, unchanged |

## What changed

`Context::call_value` and `Context::tail_call_value` take what the running
program says of the function a value names (`vibra_nexus::Callable`: its
frame size and arity, for a function entered with an environment). The
stepper answers from its verified program, the bridge from the admitted
image. Before anything is taken, the call holds the header
`[function][slots][params]` (`FUNCTION_HEADER` cells, each an `I64` that fits
a `u32`) to that answer and to the call's arity, and checks every operand
slot. Only then does the callee take its reference to the value, so a tail
transfer secures the captures and descriptors of a value the outgoing frame
alone held, and the operands, before that frame is released.

Before this step the header's frame size and arity were trusted, a function
that takes no environment was not refused, and an operand slot outside the
frame after a good callee left the copy of the callee and the operands
already moved out of their slots unreleased. `take_slots` now checks every
slot before taking the first, for every instruction that uses it.

No instruction builds a function value but `Inst::Function`, which takes its
header from the program, so a malformed header is a toolchain defect: the
tests forge one through the store.

## Acceptance

| Requirement | Test |
| --- | --- |
| Equal peak activations at both depths, a callee owned by the outgoing frame | `vibra-lower` `tail_values::tail_recursion_through_a_value_has_the_same_peak_at_both_depths` (stepper) and `vibra-build` `tail_values::native_tail_recursion_through_a_value_has_the_same_peak_at_both_depths` (linked root); the program "owned by the outgoing frame" makes a closure at each hop, binds it and tail-calls it. `vibra-nexus` `entry::tests::a_tail_call_through_the_last_reference_keeps_the_callee_and_its_captures` reads the capture after 100,000 replacements |
| Indirect cross-module recursion through a callback at 10k and 100k | the program "across modules" of both tests: `even` in `app.main`, `odd` and the table in `app.relay`, each hop an indirect call into the other module; and "generic wrapper", a generic function of `app.relay` as a value whose wrapper holds the descriptor of `Str` |
| Malformed header | `entry::tests::a_malformed_header_is_refused_before_anything_is_taken` (eight headers, both positions, a forged control with the program's header that is entered) and `vibra-nexus-bridge` `tail_value::a_bad_callee_is_the_same_defect_on_the_stepper_and_through_the_bridge` |
| Bad target, arity, environment | `entry::tests::a_bad_target_or_arity_is_refused_before_anything_is_taken`, `entry::tests::a_bad_operand_is_refused_before_the_callee_or_any_operand_is_taken`, and the bridge test, which runs one program on the stepper and through `nexus_tail_call_value`, forges the callee before the transfer, and requires the same `Ran` |
| Pending-work control | `tail_values::pending_work_after_a_call_through_a_value_grows_with_the_depth` and its native twin |

### Measured peaks

Stepper, at quota one and unbounded, depths 10,000 and 100,000 (all four
runs of each program equal):

| Program | Peak frames | Peak live bytes |
| --- | ---: | ---: |
| fields | 2 | 528 |
| across modules | 2 | 528 |
| closure | 2 | 480 |
| owned by the outgoing frame | 2 | 400 |
| generic wrapper | 2 | 544 |
| control, 1,000 / 10,000 | 1,002 / 10,002 | 256,560 / 2,560,560 |

Linked harness root (the entry is a `proc` that compares the result, hence
one more frame), both quotas equal but for the yields:

| Program | Peak frames | Peak live bytes | Tail transfers at 10k / 100k |
| --- | ---: | ---: | ---: |
| across modules | 3 | 720 | 20,000 / 200,000 |
| closure | 3 | 688 | 10,000 / 100,000 |
| owned by the outgoing frame | 3 | 560 | 20,000 / 200,000 |
| generic wrapper | 3 | 752 | 20,000 / 200,000 |
| control, 1,000 / 10,000 | 1,003 / 10,003 | 256,752 / 2,560,752 | |

Each run ends with `live` equal to `retained`.

### Red checks

- With the operand check removed from `callee` and `take_slots`,
  `a_bad_operand_is_refused_before_the_callee_or_any_operand_is_taken`
  fails (the arena differs: the callee's count was raised and not lowered).
- With the bridge's answer ignoring the environment flag, the bridge test
  fails: the stepper traps and the bridge enters `plain`, a function of
  `body`'s shape that takes no environment, and returns 5.

## Inventory

- `native-gaps.tsv`: `coverage` `tailCallIndirect`, `tailCallCrossModule`
  and `tailCallClosure` are supported on Windows, owner `v0.0.3-m2`; each
  names its tests in `coverage/gaps.rs` `ITEM_13`. The `suite` row
  `a_hundred_thousand_tail_calls_through_a_function_value_stay_bounded` is
  removed: `HOMES` names its successors. `tailCallInterfaceMember` and the
  rest are untouched (step 54).
- `native-parity.tsv`: two cases added, `V2-RUNTIME-tail-through-value-ten-thousand`
  and `V2-RUNTIME-tail-through-closure-ten-thousand`, written from the
  specification (one per hop from zero), added `pending` and moved to
  `matched` in both columns after the differential run named each as a match
  left pending. `V2-RUNTIME-tail-through-value` and `-closure` were already
  matched (step 25) and still agree. No other cell moved.
- `rules.tsv`: two rows, after the last.

## Verification

Logs in [29-logs.zip](29-logs.zip). `RUSTFLAGS` and `RUSTDOCFLAGS` were
`-D warnings`. The block ran on `15e53251`; the two lints failed there on one
`clippy::type_complexity` in the new stepper test, fixed in `f68fa5be`, on
which the lints, `fmt`, that test and the whole workspace ran again.

| Command | SHA | Exit | Count |
| --- | --- | ---: | --- |
| both archive builds | `15e53251` | 0 | system `B1E36FBD…3457D50C`, harness `F3B5EA52…F30E985D` (SHA-256) |
| `cargo test -p vibra-build --all-features` | `15e53251` | 0 | 50 passed |
| `cargo test -p vibra-conformance --all-features differential` | `15e53251` | 0 | 44 passed |
| `cargo test -p vibra-conformance --all-features coverage` | `15e53251` | 0 | 31 passed |
| `cargo test --workspace --all-targets --all-features --no-fail-fast` | `15e53251` | 101 | 1 failed: `every_windows_cell_says_what_native_code_did`, two links ending in `LNK1180` (no disk space) and `LNK1108`; the disk had filled while other steps built |
| the same | `f68fa5be` | 0 | 3,979 passed, 0 failed, 6 ignored, 46 targets |
| corpus runner | `15e53251` | 0 | 1,857 passed, 0 failed, 0 unknown, 0 unavailable; interpreter 456 matched; stepper and native 259 matched, 0 pending, 197 unavailable, 0 failed |
| `cargo fmt --all --check` | `f68fa5be` | 0 | |
| host clippy, `-D warnings` | `15e53251` / `f68fa5be` | 101 / 0 | |
| Linux-target clippy, `-D warnings` | `15e53251` / `f68fa5be` | 101 / 0 | |
| `cargo doc --workspace --no-deps --all-features` | `15e53251` | 0 | |
| boundary selection | `15e53251` | 0 | 46 passed |
| `git diff --check origin/v0.0.3/m1` | `15e53251` | 0 | |

Earlier, on `0d43cfec` with the two new rows `pending`, the differential run
exited 101 naming exactly the two new cases as matches left pending in both
columns (`differential-pending.log`).

Parity: stepper and Windows 257 of 454 matched at the base, 259 of 456 now:
the two new cases, no other cell. Gap rows 423 to 422 (M1 125 to 121, M2
297 to 300). First difference: none.
