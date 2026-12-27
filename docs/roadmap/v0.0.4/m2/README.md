# v0.0.4 M2 · Interactive programming and simulated worlds

Keep a typed interpreter environment across CLI and MCP requests. Evaluate
expressions, bind results, inspect values without serialization, create
temporary declarations and redefine a helper without editing the project.
Fork provider state, restore a checkpoint, compare outcomes, inject a
declared fault and export a reproducible fixture. This milestone uses pure
evaluation and isolated providers. Recording real operations follows in M3.
Saving a complete investigation across a service restart follows in M4.

## Gate map

Enter `v0.0.4/m2` after [M1](../m1/README.md#gate-map). Its local protocol,
permission model and paired harness are prerequisites. Read [D04–D06 and S1](../contracts.md).

| Gate | Stories | Steps and evidence |
| --- | --- | --- |
| Interactive evaluation | 3 | 14–17 demonstrate retained bindings and a reversible draft |
| Isolated state | 4 | 18–22 fork a world without sharing mutations or resetting a grant limit |
| Exit | 3–4 | 46 demonstrates a two-client session, private state and unchanged files |

## Step table

One merge unit per row. IDs are stable across the split. The table
lists local blockers. Prior milestones are required in full. See the
[implementation handoff](../handoff.md) for validation and evidence.

| Step | Package | Guide | Blocked by | Status | PR and merge |
| --- | --- | --- | --- | --- | --- |
| 14 | Session | [Specify checked interactive evaluation](steps/14.md) | — | not started | — |
| 15 | Session | [Open a pinned session and evaluate a form](steps/15.md) | 14 | not started | — |
| 16 | Session | [Retain and explore typed results](steps/16.md) | 15 | not started | — |
| 17 | Session | [Define and revise temporary declarations](steps/17.md) | 16 | not started | — |
| 18 | World | [Specify experiment worlds and recordings](steps/18.md) | — | not started | — |
| 19 | World | [Run an experiment against a simulated world](steps/19.md) | 18, 15 | not started | — |
| 20 | World | [Snapshot and fork a simulated world](steps/20.md) | 19 | not started | — |
| 21 | World | [Inspect and export world changes](steps/21.md) | 20 | not started | — |
| 22 | World | [Inject a declared simulated failure](steps/22.md) | 20 | not started | — |
| 46 | Evidence | [Demonstrate an isolated interactive session](steps/46.md) | 17, 21, 22 | not started | — |
