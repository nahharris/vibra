# M1 32 Destination dispatch

[Step 32](../steps/32.md) · X3-15 · [Raw logs](32-logs.zip)

The observations registered at `920e313e`
preceded the fixtures at `7b0167c0`. Integration base `51304b2e` on
`origin/v0.0.3/m1`. The tested code is `91a2915f`. The corpus ran at
`623643aa`, before the final Rust test for an escaped function.

## Selection

[Dispatch](../../../../spec/02-type-system.md#dispatch) fixes the receiver
from the expected result. [Generic instantiation](../../../../spec/06-runtime.md#generic-instantiation)
closes it at each call. For `From` the result itself supplies the destination.
For `TryFrom` the success position supplies it. The positional argument is
the source. An associated error is checked after selection.

Before this change a generic `From(I16)` reached `dict.fromList` and failed
preflight. The [descriptor design](../design/descriptors.md#selection-and-dynamic-dispatch)
records how the checked program retains all possible direct destinations.
Open keys, escaped functions and closure bodies keep conservative reachability.
A reachable unsupported member still prevents execution on a dead branch.
Runtime selection, case construction, transfer, ABI and diagnostics are unchanged.

## Observations

Both new cases formatted twice identically and passed after formatting.
The 19-case probe includes the 14 guide cases, the existing generic
`bound-positional`, two new programs and both rejection controls
(`ambiguous-destination` and `destination-shape`). All 17 executable
expectations matched the interpreter. At both quotas the stepper and Windows
each had five existing matches, three agreeing pending cells and nine
unavailable cases. The strict copy required all 17 and exited 1 as expected,
identifying exactly the following refusals in both executors.

| Cases | First refusal |
| --- | --- |
| ingress-conversion | non-static contract call |
| dict-from-list, dict-from-list-duplicate | dict.fromList |
| float-parse, float-text | f64.parse, other literal respectively |
| parse-integer, parse-unsigned-minus, dispatch-tryfrom-str | i8.parse, u8.parse, u8.parse respectively |
| render-integer | i32.toStr |

The five existing matches are `destination-dispatch`,
`expected-positional-destination`, `generic-twice`, `from-integer` and
`tryfrom-integer`. Only the following three cases moved on each executor.

- `V2-TYPE-GENERIC-bound-positional` returns the Celsius wrapper.
- `V2-TYPE-INTERFACE-destination-alternating` returns 11, 2 and 13.
- `V2-TYPE-INTERFACE-destination-result` returns −1, 300 and 7.
  The first result distinguishes outOfRange from a different error.

Host tests also distinguish signed and unsigned source descriptors at one
destination. A mismatched source or destination traps as invalid checked
evidence before any tail transfer. The valid control transfers once.
A generic failed parse reaches only `u8.parse`. Step 08 owns that operation.
There is no independent capability change. Of 423 gap rows, 125 remain
with M1, 297 with M2 and one with M3.

## Verification

On x86_64-pc-windows-msvc with rustc 1.96.1, warnings denied,
[handoff commands](../../handoff.md#verification-and-handback) and the Nexus
checks ran locked and offline. Each gate log starts with its command.
Both archives were rebuilt before linked execution. Windows locked the
running corpus executable during initial Cargo test builds. The serial
retries below supersede those attempts.

| Gate | Exit | Observation |
| --- | --- | --- |
| System and harness archives | 0 each | ABI unchanged |
| Focused destination tests | 0 | 7 passed |
| vibra-build | 0 | 48 passed |
| Differential | 0 | 44 passed |
| Coverage | 0 | 31 passed |
| Boundary | 0 | 46 passed |
| Workspace | 0 | 3968 passed, 0 failed, 6 ignored across 46 targets |
| Corpus | 0 | 1,852 passed, no failed, unknown or unavailable cases |
| Formatting, Clippy on Windows and Linux, docs, diff check | 0 each | Linux lint only |

Interpreter 452 matched. Stepper and Windows each matched 255, with zero
pending agreements, 197 unavailable and zero failed. The two quotas were
unbounded and one. No differing field. Linux and macOS parity is unchanged.

## Merge onto 33

Merge 210f9a59 combines step 33 (52a29763) with step 32 (f47bb424).
After a second merge of step 26 (bced8b3b127589d03facfe7beb0d721815517cf4),
the full sweep ran at 99a1b4521fba89c0903c7c20d9a8ec451acfe411.
[Final commands, logs and exit codes](32-merge-logs.zip).

The selected body and each omitted label use the same reachable targets.
Inherited bodies retain their row descriptors. Only single abstract
destination members qualify for narrowing. Associated choices can still
use the wider table. The incoming step table changed only at row 32.
No new ABI, diagnostics, gap closures or fixture changes.

All gates exited 0 with warnings denied on Windows x86_64 MSVC, rustc
1.96.1. Both archives rebuilt before linked tests with the same SHA-256
values as in the original handback. Selection passed 20 tests, build 48,
differential 44, coverage 31 and boundary 46. The workspace passed 3,977
across 46 targets with 0 failed and 6 ignored. Formatting, Windows and
Linux Clippy, docs and git diff --check passed.

The full corpus passed 1,857 cases with no failed, unknown or unavailable
profiles. Interpreter matched 456. At unbounded and quota one, stepper
and Windows each matched 260 with 196 unavailable, 0 pending agreements
and 0 failures. Each column went from 257/454 on step 26 to 260/456.
All measured cells from both sides survived. Neither differential check
identified additional stale cells. No Linux or macOS execution.
