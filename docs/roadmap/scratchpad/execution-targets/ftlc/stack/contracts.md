# Compiler pipeline experiments

Unscheduled research for [the profiling study](../m3/README.md). No release
assignment, normative approval, new public syntax or milestone gate.

## Owner direction

Round 1, 28 December 2026, recorded from the owner's replies on the research
stack. These choices guide experiments. They do not authorize implementation
in the shipped language.

| ID | Status | Depends on | Decision, counterexample and alternatives |
| --- | --- | --- | --- |
| P1 | Owner direction | — | Explore a separate, opt-in development command producing a short-lived local executable. Keep normal build guarantees. An interrupted development run must never replace the last published program. Compare with paying full publication cost on every edit. |
| P2 | Owner direction to explore | — | Price expensive language analyses individually and make differences in diagnostics explicit before considering opt-in analysis. A partial result that misses a contract violation cannot be reported as a successful full check. Compare with running every check and reusing identical work. |
| P3 | Experiment | — | Share only exact resolution inputs and schedule evidence concurrently with object planning. A filtered target may omit an unrelated binary. Reusing the full graph without checking coverage could change its evidence. Compare with serial recomputation. |
| P4 | Open | P1, P2 | Decide which development results can be run, which can only inform an editor and how incomplete work is labelled. Prefer full language checks for every runnable artifact pending measurements and review. |
| P5 | Open | — | Compare backend settings and alternative emitters with the same verified program and runtime. Faster emission that changes faults, origins or effects is a failed result. Keep the current backend until end-to-end gains justify ongoing qualification. |

The active [build contract](../../../../../spec/04-programs-and-packages.md#build-products)
and [runtime](../../../../../spec/06-runtime.md) govern every shipped command.
The proposals need separate specification and release decisions before implementation.

## Implementation review

The owner requested implementation on each draft. The build driver now
overlaps identity and evidence with planning and propagates a worker panic.
Graph retention stays experimental. The development and feedback contracts
are separate changes for review. No release gate follows from a benchmark.
