# Where M3 spends the time

28 December 2026 · [Protocol and artifacts](reproduce.md) · [Audited results](results.txt) · [Earlier FTLC comparison](../README.md)

**Keep the checks. Test the smaller changes individually before committing to a
new pipeline.** Indexing the intrinsic registry and sharing syntax account for
nearly all of the improvement on the two ordinary checks. The largest new
build finding is how much time passes *after* the linker returns. On the
larger first build, sharing a single validated manifest parse across identical
bytes saved 148 ms in paired trials. The entire link took about 96 ms.

This is exploratory work against `585c7679c`. No change to production, a
language rule, a release plan or a toolchain requirement is proposed for
approval here.

## What the user waits for

Windows x64 release CLI, fresh process per observation. Lower is better.
Medians in ms. Savings are medians of paired percentages. A first build
starts with an empty output slot and a warm OS cache. Replacing a build
exercises the existing generation history. The two series ran separately.

| Command and case | Control | Prototype | Paired saving | Faster |
| --- | ---: | ---: | ---: | ---: |
| check start | 163.5 | 73.4 | 55.7% | 9/9 |
| check tree511 | 215.1 | 115.7 | 46.1% | 9/9 |
| first build start | 688.8 | 544.2 | 21.6% | 7/7 |
| first build tree511 | 1,278.1 | 984.9 | 22.7% | 7/7 |
| replace start, front-end changes alone | 782.6 | 679.5 | 14.8% | 9/9 |
| replace tree511, front-end changes alone | 1,529.7 | 1,361.1 | 11.0% | 9/9 |

**The stock checker ran unchanged.** The stock build correctly refused SDK
10.0.22621.0. Successful builds used the public command with a research-only
profile matching this machine's SDK and MSVC 14.43.34808 on both sides.
The [stock refusal](parity.jsonl) is excluded from speed comparisons.
Repeat on the release toolchain before predicting shipped latency.

The check prototype uses the registry index, shared successful syntax,
overlap buckets and direct-alias ordering. The first-build prototype adds
manifest reuse. The replacement rows above isolate the front-end bundle
against the local control. The manifest-only comparisons below use a
separate instrumented binary with those front-end changes enabled in both
arms. Do not add savings across experiments.

### Why this changes the FTLC comparison

The [earlier runs](../fresh.csv) timed FTLC on equivalent small C computations.
The historical M2 harness ended near link completion. M3 also supplies a
checked program, evidence about the declarations it depends on, an executable
with a canonical manifest, and validated, recoverable publication. A C
compile-and-link time alone cannot price those obligations.

| First build with all prototypes, ms | start | tree511 |
| --- | ---: | ---: |
| Object emission | 0.8 | 122.3 |
| Tool discovery | 34.2 | 34.5 |
| Linker invocation | 93.0 | 96.2 |
| Everything after link through CLI return | 209.4 | 369.5 |
| Of that, publication from staged read through commit | 113.6 | 175.2 |
| Compiler CPU, excluding child processes | 296.9 | 625.0 |
| Peak compiler working set, MiB | 46.1 | 55.1 |

Selected and overlapping measurements. Each cell is a separate median.
Even instantaneous code generation and linking would leave more than
200 ms after link on start with this schedule. Compiler CPU fell from
422 to 297 ms on start and 922 to 625 ms on tree511. Peak working set
on tree511 rose from 52.1 to 55.1 MiB.

## Which changes earned their cost?

1. **Index the canonical intrinsic registry first.** In the same probe
   binary, changing lookup alone saved 72.0 ms on start and 68.2 ms on
   tree511 checks, each 9/9. One counted start build made 812,611 fewer
   allocations. Keep uniqueness, error behavior and enumeration order.
   The [registry experiment](../profile/README.md) includes the exhaustive
   row lookup check.
2. **Share successful syntax within one invocation.** Standard library
   sharing saved a further 18.9 and 20.1 ms on checks. Sharing project
   syntax too saved 11.1 ms on tree511 and 25.6 ms on tree1023, but only
   2.1 ms with 128 importing modules (5/9) and lost 0.1 ms on m3-demo-tests
   (4/9). It kept 124 of 178 source parse requests from parsing again on
   each ordinary build. Key by reader mode, source ID and exact bytes.
   Do not generalize the process-lifetime cache to a server.
3. **Reuse a successfully read manifest when its complete bytes match.**
   [Publication](../../../../../../crates/vibra-build/src/system/publication.rs#L410)
   repeatedly reopens generations. The [prototype](publication.py) keeps
   one previously decoded manifest for the command. All reads, byte
   comparisons, current executable hashing, target and triple checks,
   locking, budget checks and publication steps still run. A changed
   manifest must parse again. This only reuses the pure part of
   [verification](../../../../../../crates/vibra-build/src/manifest.rs#L665).

| Manifest experiment | Hits / calls | Parse time before → after, ms | Paired wall saving, ms | Faster |
| --- | ---: | ---: | ---: | ---: |
| First start | 7/8 | 22.2 → 3.1 | 33.5 | 7/7 |
| First tree511 | 7/8 | 149.7 → 19.6 | 148.0 | 7/7 |
| Replace unchanged start | 13/14 | 43.8 → 2.9 | 49.2 | 7/7 |
| Replace unchanged tree511 | 13/14 | 274.2 → 20.4 | 221.2 | 7/7 |

Parse time includes schema, canonical layout and relation validation or a
cache lookup. The wall saving also includes noise elsewhere. A change from
exit 0 to exit 7 caused three misses across eleven calls as publication
visited different generations. A type error and subsequent restoration
produced the same observations as the control. See [edit history](changes.jsonl).

### Two scaling problems with different priorities

[Overlaps](../../../../../../crates/vibra-types/src/check/interfaces.rs#L1371)
compares earlier implementations in order. [Group candidates](buckets.rs)
by interface, keep From and TryFrom together, and split by declared
receiver only if every implementation in that group has a declared
receiver and no positional arguments. Then a different declaration cannot
unify at the receiver. Retain the existing unifier, source order and first
conflict. The control uses a single ordered bucket. Both arms already have
the registry index and syntax sharing.

| Distinct receivers for one interface | Overlap interval, ms | Whole check, ms | Paired wall saving |
| ---: | ---: | ---: | ---: |
| 64 | 4.4 → 3.0 | 75.7 → 73.6 | 2.8% |
| 256 | 23.0 → 3.1 | 108.5 → 90.7 | 19.1% |
| 512 | 84.7 → 3.4 | 207.4 → 123.9 | 40.3% |
| 1,024 | 324.1 → 3.3 | 568.8 → 249.8 | 57.7% |

At 1,024 receivers, 530,012 unifications fell to 6,236. The difference
is exactly 1,024 × 1,023 / 2. Work can still be quadratic inside a bucket.
The counted front-end bundle reduced allocations from 11.73 million to
3.88 million relative to indexed shared syntax here. The ordinary cases
showed no consistent gain from adding both scaling changes.

[Constants](../../../../../../crates/vibra-types/src/check/lower.rs#L1046)
are folded repeatedly until no new values appear. Schedule direct global
aliases after their dependencies, retaining the original fixed point for
everything else. With 512 aliases including the seed in reverse order,
fold attempts fell from 131,332 to 516, the interval from 22.1 to 1.2 ms,
and whole check time from 124.7 to 103.8 ms (8/9 wins). In forward order
both did 516 attempts and the prototype lost a paired 1.9 ms (3/9 wins).
**Defer unconditional sorting.** Try scheduling pending aliases only
after an unresolved first pass. Composite dependencies remain untested.

## What to measure next

- **Evidence.** The [closure builder](../../../../../../crates/vibra-workspace/src/identity/evidence.rs#L95)
  resolves inputs again, constructs witnesses for the graph, and then
  walks the entry closure. Witness record creation alone cost 39/73 ms
  on the first builds. Measure graph size versus reachable groups, schema
  construction, encode/decode and canonicalization independently. Test
  sharing immutable resolution only with identical input coverage. Preserve
  unresolved groups, witness and claim bytes, failure order and diagnostics.
- **I/O and publication.** The first read of the image after linking alone
  occupied 50/91 ms. Separate filesystem waits, child CPU, flushes and
  scheduling with a scoped Windows stack and file trace on a pinned host.
  No specific cause for those waits is established here. Exercise the
  existing replacement, failure and recovery tests for any candidate.
- **Allocation and codegen.** In the separate counted tree511 replacement,
  even after front-end changes, 1.58 GB passed through the allocator.
  About 577 MB fell in the commit interval and 412 MB in the evidence
  tail. These are cumulative bytes. Profile allocation stacks before
  choosing an arena. Recheck parallel emission against M3 deterministic
  artifact bytes. The earlier parallel and function reuse results were M2.

The [audit](summary.py) checks 634 rows, including warm-ups, 148 successful
executions and seven invalid programs. It compares observable responses and
outputs, without claiming equality of all intermediate facts. This is
single-host evidence, with no full conformance run, release qualification,
sampled stacks, or evidence for a tenfold speedup. Keep the redesign open.
