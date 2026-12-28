# 12. Recheck only readers of changed summaries

The verifier originally checked all functions on every fixed-point pass.
The first sweep still visits every function. While reading the return and
parameter requirements of another function it records a reverse edge.
This covers direct transfers, plan construction and module initializers.
Every block must be reached for verification to succeed. The target of
each such read is fixed by the execution IR. No edge survives the request.

If a summary changes, schedule its owner and every reader. Visit readers
that come later in the current sweep immediately in index order and put
earlier readers in the next sweep. The two ordered sets preserve error
priority and deduplicate work. No language or verifier rules change.
The tradeoff is additional space for reverse edges and two work sets.

## Measurements

Use the [backend procedure](11-translation.md#reproduce) with #545 and
this revision. [Raw results](profiles/12-backend.csv) give the median
verification time in ms over 60 measured pairs. Object bytes were identical
across clean builds, cached builds and revisions.

| Generated functions | Before | After | Faster pairs |
| ---: | ---: | ---: | ---: |
| 31 | 0.305 | 0.167 | 60/60 |
| 127 | 1.654 | 0.731 | 60/60 |
| 511 | 7.313 | 2.389 | 60/60 |
| 1023 | 16.302 | 4.861 | 60/60 |

[Full worker](12-direct.csv) means for start were 53.41 → 52.53 ms,
10/24 balanced groups faster. Tree511 was 101.23 → 102.64 ms, 11/24
groups faster. No full-request win established on these two inputs.
[Tree1023](12-large.csv) fell 139.82 → 130.27 ms, 6.8%, with 18/20
groups faster. Use the same two session commands as step 11.

## Steps 10–12 together

[Combined raw pairs](12-combined.csv) compare the uninstrumented #542
worker with this CLI. Use the step 9 runtime package in both arms.
Run session.py with `direct 48 balanced start tree511 tree1023`.
Every measured request changes one leaf, checks the revision and exit
and starts a new process. The results are specific to Windows x64 and
these generated fixtures. They do not measure clean or published builds.

| Fixture | Mean ms | Mean saving | Faster groups |
| --- | ---: | ---: | ---: |
| start | 55.07 → 53.20 | 3.4% | 18/24 |
| tree511 | 109.61 → 101.13 | 7.7% | 22/24 |
| tree1023 | 157.44 → 130.57 | 17.1% | 24/24 |

The follow-up [phase trace](profiles/12-final.csv) and
[file split](profiles/12-files.csv) use the updated [instrumentation](trace_worker.py)
and the same [procedure](10-staging.md#reproduce). The second trace on
tree511 gives 12.16 ms capture, 19.75 ms preparation, 2.51 ms verification
and 2.23 ms function emission. After object completion, another 10.71 ms
elapsed before PE emission, including waiting for staging and writing the
object. Reopening the DLL then took 0.66 ms and the executable 8.21 ms.
Spawn took 20.13 ms plus 5.22 ms to runtime entry. These are individual
medians from an instrumented run. Overlapping costs explain why an isolated
backend saving may have little effect on worker latency. The 50 ms worker
goal remains open.

## Independent checks

Run [compare_verifiers.py](compare_verifiers.py) from this checkout with
a separate disposable source copy as its argument. It inserts the preceding
dense sweep beside the new one and asserts equality of every verdict,
including the exact error and its position. Run the release vibra-exec
integration suite in the copy. All 75 tests passed both normally and under
the comparison, including the seeded mutation suites and a new case where
two callers learn of a bad global return after several rounds. Clippy and
the installed worker test also passed. [13 interpreter replies](12-parity.jsonl)
matched clean #542 processes. The native timing trials separately checked
application exits.
