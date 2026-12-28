# Closing the compiler latency gap

28 December 2026 · Unscheduled research · [First comparison](../README.md) · [Protocol, probes and raw data](reproduce.md)

**Test the lookup algorithm separately from changes to the pipeline.**
Keep the existing checks and their order as the reference.
A clean native build requires progress in three places. A small edit
can avoid much more work if the compiler remembers which facts changed.

## What prevents a tenfold improvement?

The earlier [FTLC run](../fresh.csv) took 17.2 ms for start and 15.1 ms
for the 511-helper C program at O3. Treat these as a latency target,
with the differences in delivered work described in the first comparison.
The noisy laptop timings below come from a new run with shared library
syntax, parallel emission where applicable and the new registry index.
They are medians of seven fresh processes after warm-up, in milliseconds.

| Workload | Prepare | Object | Entire interval before link | Write and link | Whole build |
| --- | ---: | ---: | ---: | ---: | ---: |
| start | 52.8 | 1.0 | 53.8 | 128.1 | 182.7 |
| m3-demo-tests | 62.6 | 28.4 | 87.3 | 147.6 | 223.1 |
| tree511 | 109.1 | 101.3 | 211.6 | 128.8 | 338.8 |

Each column is a separate median. Even a free linker would leave 54 ms
on start and 212 ms on tree511. Even a free compiler front end and
backend would leave about 128 ms in each link. At a 20 ms illustrative
target, any one of these intervals can rule out success. Optimizing a
single stage cannot close the gap.

## A concrete algorithmic fix

[CompilerIntrinsic::from_symbol](../../../../../../crates/vibra-ir/src/external/compiler.rs#L952)
calls `all()`, which constructs a vector, filters it, formats the symbol
of every row and sorts by those strings. Lookup then formats symbols again
during a linear search. The manifest, external bindings and both sets of
function headers all call it. Even start made **1,026 lookups on first
preparation and 263 on the next** against just 242 rows.

For Q queries over R rows, the existing path repeats O(R log R) work
per query. A process-local immutable ordered index built once from the
canonical registry costs O(R log R + Q log R) under bounded key lengths.
A sorted vector with stored names is also worth testing. Keep one registry
definition, the same unknown-name behavior and ordering, and test uniqueness.
The [prototype](index.py) uses a OnceLock and BTreeMap.

| First preparation | Rebuild and scan | Indexed | Median paired reduction | Faster pairs |
| --- | ---: | ---: | ---: | ---: |
| start | 122.6 ms | 52.8 ms | 53.7% | 7/7 |
| m3-demo-tests | 140.8 ms | 62.6 ms | 49.4% | 7/7 |
| tree511 | 177.8 ms | 109.1 ms | 41.7% | 7/7 |

Whole builds saved a paired median of 63.7, 48.9 and 70.1 ms respectively
(7, 5 and 7 wins in seven). The first index construction is included.
The registry check exercised every row and missing, whitespace-prefixed
and suffixed names under both paths. Across processes, the native object
digest for each unchanged workload matched. Keep this change independent
of any redesign.

## Clean builds

**Share one parsed document per immutable input.** Today [capture](../../../../../../crates/vibra-workspace/src/snapshot.rs#L679)
parses for nesting faults, [resolution](../../../../../../crates/vibra-resolve/src/graph.rs#L196)
parses for names and [checking](../../../../../../crates/vibra-types/src/check/declare.rs#L74)
parses for types. Preserve the nesting rejection point and reuse the same
tree with its diagnostics. A standard-library parse has a different mode.
On warm tree511 the two later parse windows together cost 12.3 ms.
Capture itself took 10.8 ms including filesystem work. These are measured
costs. Sharing cannot reclaim all of them.

**Prepare the fixed library once.** After indexing, the first library
load still took 29.4 ms on start, including its independent contract
review. The project then resolves and checks embedded modules again.
A persistent workspace service can retain that work for successive edits.
A genuinely fresh CLI needs a versioned, validated library image to avoid
paying it again. Bind the image to the toolchain, library bytes, roles,
registries and semantic settings. Keep project-dependent scope, coherence,
generic selection, grants, obligations and diagnostics live. Confirm the
same results with the image deleted, mismatched and regenerated. A saved
tree alone leaves most of this work in place.

**Narrow the provisional pass.** [The two body passes](../../../../../../crates/vibra-types/src/check/lower.rs#L1128)
produce facts under different assumptions. The first finds unsupported
library declarations, constants and invariant error types. The second uses
the resulting layout and records final tooling facts. Profile which bodies
depend on provisional information. Test an explicit dependency worklist
that settles initializers, guards and affected bodies before final checking.
Compare every diagnostic, span, fact and obligation in the original order.
Blindly deleting one pass is unsound. The first pass alone took 11.9 ms
on warm tree511.

**Measure native generation separately.** Across the larger balanced trees,
doubling helper count roughly doubled object time. This sample reveals no
clear quadratic bottleneck there. It does not exercise every graph shape.

| Warm, indexed, ms | Prepare | Both body passes | Verify execution IR | Cranelift compilation | Ordered definitions and context drops | Object |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 127 helpers | 39.0 | 10.8 | 1.7 | 13.5 | 5.1 | 29.4 |
| 255 helpers | 52.5 | 15.4 | 3.7 | 23.6 | 8.5 | 50.0 |
| 511 helpers | 84.8 | 24.7 | 7.4 | 49.8 | 17.5 | 101.1 |
| 1,023 helpers | 146.4 | 45.8 | 16.1 | 92.7 | 38.3 | 196.2 |

Body passes are within preparation. Verification and generation are within
object time. The new probe queues contexts and feeds the object writer
in order. Split allocation, relocation processing, serial insertion and
destruction in the next profile. Try bounded batches and worker-owned
context recycling. Inspect the number of generated instructions per
execution IR instruction, especially repeated bridge calls and status
branches. A new emitter needs evidence on large **clean** builds, with
slot ownership, checkpoint, trap and admission behavior unchanged.

## One changed literal

The [edit probe](edits.jsonl) changes a leaf in tree511 so that the program
alternates between exit codes 0 and 1. Both arms recapture, check, lower
and verify the full program. The prototype compares each newly translated
Cranelift function against its previous version and reuses previously
compiled code and relocations on an exact match in the fixed process.
The descriptor and object are rebuilt. **513 of 514 functions hit on every
edit.** This is a favorable change with stable numbering and unchanged
signatures, not a projected hit rate for a normal project.

| Interval | Full generation | Function reuse | Paired reduction | Wins |
| --- | ---: | ---: | ---: | ---: |
| Emission | 92.7 ms | 18.2 ms | 83.0% | 11/11 |
| Object including verification | 119.3 ms | 40.2 ms | 68.0% | 11/11 |
| Capture through object | 238.1 ms | 153.9 ms | 35.3% | 11/11 |
| Through linked executable | 401.3 ms | 315.6 ms | 24.3% | 10/11 |

The resulting objects were byte-identical to full regeneration on the same
source. Interpreter documents and native counters agreed on every pair.
Cached functions reuse an earlier Cranelift verification and compilation.
All current language checks and the full execution IR verifier still run.
The edit run was slower overall than the earlier clean run. Compare arms
within a trial and do not add independent percentages.

Move reuse earlier next. Give each declaration a stable identity and track
the facts a consumer actually reads. A body-only change can preserve a
caller's signature while changing constant values, inferred effects, calls,
contracts or available implementations. Recheck reverse dependents until
the affected facts stabilize. Propagate changes in source positions to
origins and diagnostics even when code is reusable. Rebuild dynamic
reachability when a widening or implementation changes. Test a shifted
function index, overload selection, same-name replacement, signature
change, edited effect ceiling, changed grant, invalid edit and restoration.
An unseen or ambiguous dependency forces recomputation. Bound memory and
measure hit rates before committing to a persistent cache.

## Linking is a separate project

The [LLD replay](links.jsonl) uses the same object and 26.9 MB release
harness archive with `/time /Brepro`. The linker's own timer is shorter
than the measured caller interval. Its reported phases do not cover the
entire interval.

| Fresh replay, ms | Caller | LLD internal | Input reading | Identical code folding | Layout | Output commit |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| start | 102 | 74 | 22 | 10 | 15 | 2 |
| tree511 | 137 | 105 | 27 | 16 | 19 | 2 |

All 16 links per workload returned one image digest per workload on this
machine. This is encouraging for the timestamp issue in the first study.
It provides no cross-machine reproducibility guarantee. Moving the same
linker into the compiler would still leave its internal work.

For check, query and interpreter workflows, measure the response at the
requested semantic boundary. For a build, count the entire executable.
Test an exact linked-artifact cache first for identical inputs. For changed
objects, prototype reusing the runtime's processed archive sections,
symbols and relocation information. Validate changes to required symbols,
layout, dead stripping, target, CPU, SDK, runtime, flags and ordered inputs.
Compare the final image to a clean deterministic link and rerun admission.
The [runtime specification](../../../../../spec/06-runtime.md#determinism-and-observability)
and [Nexus decisions N4–N6 and N13](../../../../nexus/decisions.md)
preserve a verified program and static runtime archive. Substituting the
test stepper, a DLL or a different artifact requires a separate decision.
There is no measured speedup for a new linker here.

## Next profiling sequence

1. Keep separate fresh, repeated, body edit, public surface edit and
   invalid-edit trials. Add many modules, high fan-out imports, dense
   implementations, long constant chains and a single very large function.
   Record wall time, CPU time, peak memory, work counts and output hashes.
   Repeat on the system profile and all supported targets. Add p95 only
   after collecting enough trials to characterize the tail.
2. Collect CPU samples with release optimization and symbols, separately
   from the timing run. On Windows use a scoped WPR CPU trace and inspect
   compiler and linker call stacks in WPA. Attribute waits and filesystem
   activity separately. Use a second allocation trace to measure formatted
   names, cloned syntax and IR, context teardown and retained cache size.
   The present study measured phase clocks and counters, not sampled stacks.
3. Vary one dimension at a time. The [overlap check](../../../../../../crates/vibra-types/src/check/interfaces.rs#L1371)
   compares pairs of implementations. It cost about 1.5 ms in warm tree511.
   Vary implementation count independently before indexing by interface and
   receiver, keeping the special From/TryFrom interaction and first error
   order. Measure constant-folding rounds and reverse dependencies rather
   than assuming a bottleneck from a nested loop.
4. Require cached and clean diagnostics, facts, obligations, object bytes,
   native observations and deterministic artifacts to agree. Run host tests
   and Vibra conformance before any milestone claim. The current probes are
   experimental, successful-input evidence only.
