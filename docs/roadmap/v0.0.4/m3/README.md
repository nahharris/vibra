# v0.0.4 M3 · Interpreter debugging and time travel

Record a run or test, pause, inspect exact bytes and typed locals, search
the past and find the input and decision responsible for a bad result.
Support reverse execution and retrospective breakpoints. Qualify every
supported real interpreter operation with isolated replay. Pause visibly at
the storage bound. No native debugging, concurrent scheduling or replacement
of active frames.

## Gate map

Enter `v0.0.4/m3` after [M2](../m2/README.md#gate-map). Require its scoped
environment and isolated worlds plus the M1 host inventory and failure pair.
Read [D02–D06](../contracts.md).

| Gate | Stories | Steps and evidence |
| --- | --- | --- |
| Inspection | 5–6 | 23–31 cover stops, historical eval, backward queries, dataflow, budgets and profiles |
| Real capture | 7 | 32–35 reconcile all supported operations and startup on applicable hosts |
| Exit | 5–7 | 47 explains the upgrade failure and verifies zero live calls during replay |

## Step table

One merge unit per row. IDs are stable across the split. The table
lists local blockers. Prior milestones are required in full. See the
[implementation handoff](../handoff.md) for validation and evidence.

| Step | Package | Guide | Blocked by | Status | PR and merge |
| --- | --- | --- | --- | --- | --- |
| 23 | History | [Specify stop points and historical queries](steps/23.md) | — | not started | — |
| 24 | History | [Record a simulated run or protected test](steps/24.md) | 23 | not started | — |
| 25 | History | [Control a live interpreted execution](steps/25.md) | 24 | not started | — |
| 26 | History | [Inspect frames and byte ranges](steps/26.md) | 25 | not started | — |
| 27 | History | [Seek and reverse a completed run](steps/27.md) | 24 | not started | — |
| 28 | History | [Evaluate at a historical frame](steps/28.md) | 26, 27 | not started | — |
| 29 | History | [Search with conditional watches](steps/29.md) | 28 | not started | — |
| 30 | History | [Explain data and control dependencies](steps/30.md) | 29 | not started | — |
| 31 | History | [Profile a recorded investigation](steps/31.md) | 24 | not started | — |
| 32 | Capture | [Record startup and stream interactions](steps/32.md) | 27 | not started | — |
| 33 | Capture | [Replay process inputs and nondeterminism](steps/33.md) | 32 | not started | — |
| 34 | Capture | [Record directory operations and failures](steps/34.md) | 32 | not started | — |
| 35 | Capture | [Audit the complete host inventory](steps/35.md) | 33, 34 | not started | — |
| 47 | Evidence | [Qualify recorded investigations](steps/47.md) | 30, 31, 35 | not started | — |
