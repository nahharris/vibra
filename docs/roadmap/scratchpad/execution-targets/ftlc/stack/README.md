# Compiler pipeline experiments

[Decision ledger](contracts.md) · [M3 baseline](../m3/README.md) · [Raw trials](schedule.jsonl)

[2. Local development execution and the cost of language analyses](development.md)

[3. Optimization levels and backend replacement](backend.md)

[4. Partial diagnostic feedback](feedback.md) · [Review and handoff](handoff.md)

## 1. Schedule independent work after a successful check

**Advance the overlap experiment. Defer retaining resolution by default.**
A build needs both a target object and a record of why it is valid.
[Object planning](../../../../../../crates/vibra-build/src/pair.rs#L168)
and [evidence](../../../../../../crates/vibra-workspace/src/run.rs#L648)
read the same prepared target. Today the evidence step waits for the
object and toolchain selection.

The [prototype](schedule.py) borrows immutable evidence inputs before
planning. It sends a closure to one scoped worker, leaving interpreter
diagnostic state on its owner thread. This separation matters because
`PreparedTarget` holds a mutable diagnostic cell. The caller joins before
staging, consumes the plan result first and handles evidence errors at
the original point. No second writer or speculative link. Failure to
start a worker falls back to serial work. The experiment also retries a
panicked worker serially. A shipping version must surface defects through
the established error boundary and test worker failure and cancellation.

An independent switch retains the resolver input and graph in the checked
result. Evidence still constructs its filtered input. It can borrow the
graph only on exact equality, including package, units, source bytes,
dependencies and embedded modules. This costs an input clone, retains
the graph and compares inputs linearly in their size. The two-target
negative control selected only one binary and fell back in both enabled
arms. A revision ID alone would miss that distinction.

| First build medians in ms | Serial | Retain | Overlap | Both |
| --- | ---: | ---: | ---: | ---: |
| start | 706.7 | 612.3 | 606.1 | 611.9 |
| tree511 | 1,187.9 | 1,138.2 | 987.1 | 978.8 |

Paired savings with overlap alone were 82.4 ms (5/7) and 253.6 ms
(6/7). On tree511 median compiler CPU rose from 766 to 797 ms and peak
working set rose from 55.3 to 56.6 MiB. Retention alone won 4/7 there.
The two optimizations can hide the same work. The combined result does
not establish that retaining the extra graph is worthwhile.

### Evidence and limits

All four arms use the M3 research variants for intrinsic lookup, shared
syntax, overlap grouping, alias ordering and manifest reuse. Every trial
uses a fresh process and output slot. The public command in this archive
uses the same local SDK and MSVC pins as [M3](../m3/reproduce.md).
All 80 observations are included. Exclude block zero for timing. The
other seven blocks randomize case and arm order. The control is local
to this run. Do not subtract timings from previous series.

The [audit](audit.py) checks identical normalized responses, image and
manifest digests, application exits and streams per case, plus the expected
reuse decisions. It includes an exit-7 program, a filtered target, duplicate
implementations and a type error. The two measured workloads also reproduced
the earlier M3 image and manifest digests. The counters use the M3 units.
The audit prints wall time and CPU in ms and peak working set in MiB.
Concurrent events interleave on a common clock. Only outer elapsed time
and process counters are used to compare these schedules. Stage markers
cannot attribute parallel work to individual threads.

### Replay

In a fresh research checkout, run the [M3 replay](../m3/replay.ps1) first.
From its disposable `tmp/lab` directory, set `$stack` to the absolute path
of this folder and `$py` to Python 3. The helper builds only inside that
archive and copies the existing system archive to a new sibling folder.

```powershell
. "$stack/lab.ps1"
New-LabVariant schedule schedule
& $py -B "$stack/bench.py"
& $py -B "$stack/audit.py"
```

The [runner](bench.py) writes fresh results under `tmp/runs-schedule`.
The audit reads the checked-in data. To audit a rerun, copy the audit
script beside that run's JSONL and execute that copy. Keep the same
archive for the next experiment.

Before implementation, test multi-package coverage, unresolved claims,
limits, simultaneous faults, worker admission and memory bounds, plus all
three platform gates. These are unscheduled experiments. The step graph,
interfaces and any release assignment remain open for owner review.
