# Step 08. Activation bounds

[Guide](../steps/08.md) ·
[Activations and memory](../../../../spec/06-runtime.md#activations-and-memory) ·
[Reclamation](../../../../spec/06-runtime.md#reclamation)

## Harness controls

After its quota and its optional limit the harness takes named controls,
`name=value`, in any order and each at most once (`controls` in
`crates/vibra-nexus-bridge/src/harness.rs`). An unknown, repeated or malformed
one is a failure of the harness: its own status, one line on standard error, no
document and no frame.

The first control is `stack`, in bytes, above zero. `main` in `entry.rs` hands
the launch to `on_stack`, which runs it on a thread of that size. A size the
system does not give is a failure of the harness too. The system archive reads
no control. The controls are private to the test archive, so no specification
or schema changes.

## Frames at the peak

The recursion returns `I32.add(1i32 sum(I32.sub(n 1i32)))`. At depth `d` the
peak is `d + 3` frames: the entry, which compares the sum, `sum` for each number
from `d` to zero, and the `Equatable.equal` that finds the zero. A compiler
primitive is a function with an activation of its own. The `add` that ends each
level but the last is a tail call, so the run makes exactly `d` tail transfers.
At 100,000 the peak is 100,003.

## Tests

Each depth runs at 10,000 and 100,000 on a stack of 256 KiB, at both quotas, with
the same counters but the yields. A return address for each of 100,000 levels
takes 800,000 bytes, more than the stack.

| Obligation | Test |
| --- | --- |
| Non-tail recursion, its exact frames, nothing live after it | `non_tail_recursion_a_hundred_thousand_deep_completes_natively` |
| A value nested as deep, built and released by generated code; what is left is the module value, the same at both depths | `a_value_nested_a_hundred_thousand_deep_is_dropped_natively` |
| Refused controls and a stack of an exbibyte, in a linked process | `a_control_the_harness_cannot_take_runs_nothing_natively` |
| Refused controls, before any step | `the_harnesss_own_failure_is_no_ending_of_a_program` |
| The launch has a thread of its own exactly when a stack is asked for | `a_stack_control_gives_the_launch_its_own_thread` |
| The system archive ignores the control | `atk_native_system_ignores_environment` |
| `main` of the archive makes one call in each profile | `atk_native_bridge_no_ambient` |

Before the control existed the depth tests failed: the harness read `stack=262144`
as a limit.

## What was measured

The Windows cell of `nonTailRecursion` moved to `supported`, from linked processes
on Windows x64. The Linux cell moved after the three `depth::` tests passed
on `ubuntu-latest`, in the [test job](https://github.com/nahharris/vibra/actions/runs/51779482288/job/160075334029) of
#462. The macOS cell did not move. The tests ask
`native_target()`, so they run there without a change once the target exists.

## Results on the other platforms

The macOS cell moved with step 03: the three `depth::` tests passed in the
[run of step 03](03-macos-process.md#measurement).
