# 4. Retain one check and recheck affected declarations

A session fixes one selector, keeps a single previous check and reuses
syntax by module ID, reader mode and exact bytes. On any request error
it forgets both the prepared target and the retained check. Replacing a
syntax tree now refunds the old text's byte charge. The 512-entry and
4 MiB source-text caps still apply. These caps do not measure all heap
allocations.

The [checker](../../../../../../crates/vibra-types/src/check/session.rs)
requires the same graph, declarations, layout and context. It can handle
body-only replacements with unchanged exterior spans. Resolution can be
reused only for the narrower literal-only change. It checks affected
bodies, replays the effects of the others in order and still runs global
analyses. Changing a header, moving a subsequent span or changing the
graph can require a full check. Fact-recording queries do not use these
fragments. This is deliberately conservative.

## End to end

Compare #535 and this change using release development companions with
the [Windows setup](../m3/setup.py). Run
`python session.py PARENT_DEV CURRENT_DEV FIXTURES OUT.csv edit 31`.
The first pair warms the two processes. Each later request changes the
program, alternating a single same-width literal. It must miss the exact
target cache, agree on revision and return the expected alternating exit.
The interval covers writing the request to receiving the reply, including
recapture, checking and a fresh interpreter run.

| Project | Parent ms | Session ms | Median paired saving | Wins |
| --- | ---: | ---: | ---: | ---: |
| [start](04-edit.csv) | 33.01 | 14.99 | 53.5% | 31/31 |
| [tree511](04-edit.csv) | 82.93 | 44.23 | 42.6% | 31/31 |

These are median observations on a shared machine. Tree511 still exceeds
the proposed 30 ms goal. In a separate ablation, removing just the nested
per-request syntax cache (before the replacement accounting fix) helped
start in 10/11 and 49/51 pairs. On tree511 the first trial regressed
8.1% and the repeat improved 2.5% with only 26/51 wins. The tree result
for syntax alone is inconclusive. [Initial](04-syntax.csv) ·
[Repeat](04-syntax-repeat.csv) · [Audit](audit.py).

[parity.py](parity.py) compared [13 replies](04-parity.jsonl) against a
fresh #535 process each time. It compares every response field except
the separately asserted exact-hit flag. Include a width change, shifted
spans, a rename, type, name, syntax and project errors and recovery.
The [checker tests](../../../../../../crates/vibra-types/src/check/tests/incremental.rs)
also compare internal results.

The [component experiment](../incremental-check/tree511-run1.csv)
changed a different leaf every other edit, then restored it. In all 40
edits the settled pass checked one unit and reused 580. The median of
each series (mean of the two middle samples) was 80.46 ms alone and
32.28 ms in-session. These were sequential runs and exclude the driver.
The [timing probe](../incremental-check/tree511_timing.rs) goes only in
a disposable test copy. Use the paired command trial for the workflow.

## Retention

Run `./edits.ps1 EXE FIXTURES/tree511 OUT.csv` from PowerShell 7. Every
one of 1,000 distinct literal changes returned a fresh revision and the
expected exit. The Windows working set and private bytes were sampled at
the response boundary, with process peak recorded separately.

| Working set, MiB | First 100 edits, median | Last 100 edits, median | Process peak |
| --- | ---: | ---: | ---: |
| [Step 2](02-edits.csv) | 27.84 | 29.14 | 30.45 |
| [Step 3](03-edits.csv) | 27.68 | 29.78 | 30.56 |
| [Step 4](04-edits.csv) | 33.88 | 48.30 | 48.37 |

Step 4 costs about 18.5 MiB more than its parent over the last 100 edits.
The jump at edit 489 coincides with the literal widening from 999 to
1000 and a full fallback. The working set then stayed near 48 MiB.
This single run cannot establish a general bound or distinguish live
objects from memory retained by the allocator.
