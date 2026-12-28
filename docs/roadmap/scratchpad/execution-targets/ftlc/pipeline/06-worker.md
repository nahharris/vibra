# 6. Link the program to a prebuilt development runtime

[Package and run](../../../../../../crates/vibra-build/worker.md) ·
[System runtime requirements](../../../../../spec/06-runtime.md#native-execution) ·
[Installed test](../../../../../../crates/vibra-build/worker_test.py)

On Windows x64 MSVC a session can request `worker`. The compiler still
generates current verified program code and data, discovers the pinned
linker and starts one fresh process for each run. Instead of staging a
26,502,436-byte static archive for the linker, the measured build stages
a 7,680-byte import library, a 517-byte entry object and the 1,761,792-byte
runtime DLL. Windows resolves the imported routines. The launcher calls
the same system admission and execution code as the static launcher. The
worker has no IPC after launch and never maps user code into the compiler.

The installation is trusted. Verify its versioned pin on every request,
copy the checked bytes to fresh paths, check embedded descriptor inputs
and compare the staged files on reopen. The development pin includes the
installed archive pin digest. The worker never links or needs to copy
the static archive itself. Compilation of the DLL is a one-time packaging
cost outside these timings. Published builds, harnesses and plain
`vibra-dev` still use their static link paths.

## From changing one literal to observing the child's exit

Release builds, same machine and local SDK and MSVC substitutions as
[the original trial](../reproduce.md). Use [session.py](session.py)
with the parent and this branch's development executables, generated
fixture directory, unused output path and `worker`. Run [audit.py](audit.py)
to recompute the medians. Each process starts with an untimed-for-summary
warmup (block zero is recorded). Every measured request changes the revision,
flips the expected exit and includes capture, checks, generation, linking,
launch, exit, read-back and cleanup. Ordering is randomized per pair.
The commands are grant-free, with no program arguments or output.

| Comparison | Static median ms | Worker median ms | Paired saving | Wins |
| --- | ---: | ---: | ---: | ---: |
| [Before step 4](06-isolated.csv), start | 388.86 | 149.26 | 62.2% | 11/11 |
| Before step 4, tree511 | 707.44 | 297.76 | 56.3% | 11/11 |
| [On step 5](06-worker.csv), start | 337.46 | 120.08 | 64.3% | 21/21 |
| On step 5, tree511 | 499.30 | 187.20 | 62.0% | 21/21 |

Use 21 as the last argument for the comparison on step 5. The smaller
trial uses the step 3 compiler with step 5 applied to both arms. The
[installed test](../../../../../../crates/vibra-build/worker_test.py)
exercised a repeated launch, changed DLL, import library, entry, pin and
archive pin, a failed edit, recovery, grant refusals, malformed requests
and cleanup. All 111 bridge integration tests passed, including export
hygiene and the extended [unsafe inventory](../../../../v0.0.3/m1/bridge-audit.md).

## Whole workflow against the reader-only branch

Compare the reader-only companion from step 1 to the end of this stack.
These are separate paired runs on the same shared host. Staged native
execution starts with a new `vibra-dev @app` process on the left and a
`worker` request on the right. The interpreter comparison uses the
earlier `vibra --format json run @app` and the new `interpret` request.
A nonzero application result gives CLI status 6. The harness checks the
actual application code and revision in the JSON response. This compares
two different interfaces including their output and startup costs.

| Mode, project | Fresh ms | Session ms | Paired ratio | Wins |
| --- | ---: | ---: | ---: | ---: |
| [Native](06-stack.csv), start | 398.68 | 121.37 | 3.26x | 11/11 |
| Native, tree511 | 750.36 | 232.41 | 3.32x | 11/11 |
| [Interpreter](06-edited-run.csv), start | 110.18 | 19.74 | 5.72x | 11/11 |
| Interpreter, tree511 | 222.65 | 58.59 | 3.19x | 11/11 |

Use the step 1 executables as the first argument of the same script and
the modes `stack` and `edited-run` respectively. Other builds overlapped
some runs. Use each paired comparison on its own. No speedup for release
publication or cross-host tail latency is inferred. This implementation
still pays for a program link, staging, OS loading and starting a process.
It misses the proposed 50 ms native goal. Investigate those costs before
choosing an alternative to Cranelift.
