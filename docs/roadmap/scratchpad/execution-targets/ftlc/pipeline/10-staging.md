# 10. Overlap worker staging with compilation

## Where time went on #542

[Phase trace](profiles/10-files.csv), Windows x64 release, ms medians after
one warmup and 31 alternating edits. Each header names the **start** marker
of an interval in nanoseconds. The next marker ends it. For example,
entry.obj ends the shim check and starts the DLL check. The first
[coarser pass](profiles/10-parent.csv) grouped all reopens together.
Instrumentation and process scheduling affect these numbers.

| Interval | start | tree511 |
| --- | ---: | ---: |
| Capture | 1.69 | 12.06 |
| Prepare | 9.11 | 19.67 |
| Lower | 0.09 | 4.79 |
| Verify | 0.02 | 7.68 |
| Encode origins and remaining inputs | 0.01 | 2.07 |
| Translate, compile and install functions | 0.30 | 8.07 |
| PE emission | 0.06 | 1.06 |
| Reopen and compare staged DLL | 13.92 | 12.05 |
| Spawn call | 15.02 | 17.22 |
| Spawn return to runtime entry | 5.29 | 5.21 |
| Child admission | 0.42 | 4.57 |
| Launch and execute | 0.10 | 1.01 |
| Cleanup | 1.30 | 1.46 |
| Total | 53.98 | 112.82 |

The spawn boundary can overlap child execution. Cross-process timestamps
use the same host clock. The loader interval includes other startup costs.
[Import control](profiles/10-load.csv) compares two trivial Rust executables
with and without an import of the actual bridge DLL. Neither calls it.
Median time to exit with the import was 12.18 vs 10.88 ms at stable paths
and 47.27 vs 45.47 ms with fresh copies (60 pairs each). The differential
is small compared with the fresh-path penalty. This control has a different
image and runtime startup. It cannot attribute time to any particular OS
service. Keep the real DLL and fresh child.

## Implementation and paired results

Use one scoped thread for pin checks, private installation and the first
DLL read while the session thread generates the object. Join before PE
emission. Object errors take priority. Reopen and compare every staged
input and output before launch as before. If spawning fails, stage serially.
All requests still use a fresh private tree and clean it up.

[Unconditional overlap](10-unconditional.csv) reduced mean tree511 time
6.5% but cost start 10.5%. The shipped heuristic uses the serial path under
512 checked functions including the library. The cutoff separates these
fixtures. It is not a fitted crossover or a measure of reachability.

| [Final pairs](10-direct.csv) | Mean ms | Median ms | Faster two-pair groups |
| --- | ---: | ---: | ---: |
| start | 52.11 → 50.57 | 51.63 → 50.34 | 18/24 |
| tree511 | 106.36 → 100.35 | 105.28 → 99.54 | 20/24 |

The 5.6% mean saving on tree511 includes the extra final DLL check. Only
27/48 individual pairs won. Treat the small serial difference as noise.
89 build tests and Clippy passed. The installed test covers both paths,
including refusal after staging, cleanup and a valid retry.

## Reproduce

Use the [step 9 install](09-direct.md) with the local Windows runtime and
repository CLI pins. In a disposable #542 checkout apply
`python trace_worker.py CHECKOUT` **before** building the CLI and
development DLL. Package them together, then run
`python profile_worker.py CLI FIXTURES UNUSED.csv`. Run
`python loader.py WORKER_DIRECTORY UNUSED.csv` against the uninstrumented
package. The probe compiles [one control](load_control.rs) twice.
For the timing trials use uninstrumented release CLIs with
`python session.py PARENT CURRENT FIXTURES UNUSED.csv direct 48 balanced`
and [audit.py](audit.py). FIXTURES contains start and tree511. Exclude
block zero and compare consecutive groups of two pairs in opposite order.
