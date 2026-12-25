# Step 01. Exit status contract

[Guide](../steps/01.md) · [C6 and C6.1](../../contracts.md#c6-eight-bit-exit-status) ·
[Entry outcome](../../../../spec/06-runtime.md#entry-outcome) ·
[Differential execution](../../../../spec/07-diagnostics-and-conformance.md#differential-execution)

## Contract

Spec 06 now gives the four statuses of the runtime for every platform: 101 to
104 on Linux and macOS, 1001 to 1004 on Windows. Application codes 0 to 255 are
unchanged everywhere. On Linux and macOS the four are application codes too.
A parent must not infer the ending from such a status. Spec 07 says that the
comparison reads the ending the harness records, and that a process a signal
terminated has no exit status and fails its comparison.

## Implementation

`StatusTarget::status` in `crates/vibra-host/src/exit.rs` is the one table. It is
a function of the target and the ending, with no wildcard. The launcher
(`exit_status_on` in `crates/vibra-nexus-bridge/src/launcher.rs`), the frame
(`RootEnding::status`) and the comparison (`ending` in
`crates/vibra-conformance/src/differential.rs`) all read it. The harness's own
failure stays outside the four: 1000 on Windows and 100 on Linux and macOS,
where the system would have cut 1000 to 232.

## Tests

| Obligation | Test |
| --- | --- |
| The four endings under both mappings, in both profiles | `atk_native_exit_status_table` |
| All 256 application codes under both mappings, and which codes collide | `every_application_code_is_its_own_status_on_both_targets` |
| All 256 codes through the harness launcher, with their documents | `every_application_code_is_the_status_and_is_recorded` |
| The mapping the build selects | `the_launcher_uses_the_table_of_its_platform` |
| Collisions told apart by the recorded ending, under both mappings | `a_shared_status_is_told_apart_by_the_recorded_ending` |
| Linked processes that return 0, 7, 102 and 255 | `the_first_executable_exits_with_the_programs_code` |
| Linked processes that end in the four endings | `atk_native_exit_status_linked`, `a_linked_executable_ends_in_the_trap_and_the_span_of_its_origin` |
| A parent reads each status a child exits with | `a_parent_reads_the_status_a_child_exits_with` |
| A signal termination is no exit status | `a_signal_termination_is_no_exit_status`, compiled on Linux and macOS only |

## What was measured

Everything above ran on Windows x64 except the signal test. That test was
only linted for the Linux target. No linked process has run on Linux or macOS, so
no platform cell moves here.
