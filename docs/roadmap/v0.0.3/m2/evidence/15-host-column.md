# Step 15. Host column checks

[Guide](../steps/15.md) · [C1](../../contracts.md#c1-inventory) ·
[Differential execution](../../../../spec/07-diagnostics-and-conformance.md#differential-execution)

## Rule

`Column::host` in `crates/vibra-conformance/src/parity.rs` is the one function
from the platform of the build to its column. `Row::host_native_cell` reads it,
so the runner does too. It names a cell. Whether there is native code to ask is
`vibra_build::native_target`'s answer.

For each cell of the gap inventory, `Truth::supported` answers:

| Column | Answer |
| --- | --- |
| The host's, with a native target | What the run and the code's own lists say |
| The host's, without one | A gap: the build refuses it |
| Another, for which the build makes no object | A gap: the build refuses it |
| Another, for which the build makes an object | Nothing: only its own host links for it |

The third row asks `build_object`, which gives the same answer on every host.
So a Windows run no longer decides the Linux gap cells: the build emits an ELF
object there and does not link it. The Linux run decides them, as a refusal
until step 02 and from native code after it.

## Tests

| Obligation | Test |
| --- | --- |
| Which platforms are refused, for each host, with and without a native target | `a_platform_is_refused_by_what_the_build_answers` |
| Each gap column held as on its own host: true cells, stale cells, a host without native code | `each_column_is_held_as_on_its_own_host` |
| The committed file on this host | `atk_native_gaps_complete_and_true` |
| A stale pending cell, a refused matched cell and a failed matched cell, by case and column, with a control, for each column | `a_wrong_cell_is_named_by_case_and_column` |
| Every parity cell of the host's column against its linked process | `every_host_cell_says_what_native_code_did` |
| The runner fails a matched cell of the host's column | `atk_parity_matched_must_match` |
| Missing link tools and a missing archive, with no Windows path | `a_build_without_its_tools_is_a_failure` |
| A parity cell matched where all is a gap, for each column | `parity_agrees_with_the_gaps` |

The tests that take a column run for Windows, Linux and macOS on every host. For
the Linux and macOS columns they use copies of the inventories in which the
column is measured, with the stepper answering for native code.

## What was measured

All of it ran on Windows x64. No inventory cell changed. No process ran on Linux
or macOS, so this is evidence about the checks and not about either platform.
