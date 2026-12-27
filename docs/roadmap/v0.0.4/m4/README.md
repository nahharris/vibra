# v0.0.4 M4 · Branched experiments and repair

Fork a past call with changed input or checked code, preserve the parent,
compare alternative executions and promote a chosen repair and regression
test. Explicitly save, reopen and share bounded evidence across sessions.
Experimental results cannot substitute for a fresh protected test run.

## Gate map

Enter `v0.0.4/m4` after [M3](../m3/README.md#gate-map). Require the original
M1 upgrade fixture, M2 isolated state and M3 stop, capture and replay
contracts. Read [D01–D06, S1 and L1](../contracts.md).

| Gate | Stories | Steps and evidence |
| --- | --- | --- |
| Alternatives | 8 | 36–38 compare interventions from compatible boundaries |
| Persistence | 9 | 39–40 reopen authorized state and export bounded evidence |
| Promotion | 10 | 41–43 check selected changes from entry and measure investigation cost |
| Exit | 1–10 | 44 reruns the real upgrade through both clients, from the failure to verified repair |

## Step table

One merge unit per row. IDs are stable across the split. The table
lists local blockers. Prior milestones are required in full. See the
[implementation handoff](../handoff.md) for validation and evidence.

| Step | Package | Guide | Blocked by | Status | PR and merge |
| --- | --- | --- | --- | --- | --- |
| 36 | Experiment | [Fork execution with an alternative input](steps/36.md) | — | not started | — |
| 37 | Experiment | [Try a checked edit at a call boundary](steps/37.md) | 36 | not started | — |
| 38 | Experiment | [Compare candidate runs and find first divergence](steps/38.md) | 37 | not started | — |
| 39 | Persistence | [Save and reopen an investigation](steps/39.md) | 36 | not started | — |
| 40 | Persistence | [Export bounded evidence to another session](steps/40.md) | 39 | not started | — |
| 41 | Promotion | [Promote a counterexample to a test](steps/41.md) | 38 | not started | — |
| 42 | Promotion | [Apply selected declarations and verify from entry](steps/42.md) | 41 | not started | — |
| 43 | Evidence | [Measure capture and investigation costs](steps/43.md) | 38, 39 | not started | — |
| 44 | Evidence | [Demonstrate the complete upgrade repair](steps/44.md) | 40, 42, 43 | not started | — |
