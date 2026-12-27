# v0.0.4 M7: native workers

**Planned.** The semantics of [M6](../m6/README.md) run on native code, and
contexts run on several CPU workers.

It needs M6 and the qualified native execution of
[v0.0.3](../../v0.0.3/README.md) M2. The work packages are X4-05 to X4-09 of
the [Nexus plan](../../nexus/plan-v0.0.4.md). The runtime already has
contexts and a reserved waiting status; those are where the work starts, not
a qualified scheduler.

## Scope, in slices

1. **The kernel on the native runtime.** A parked activation keeps its
   state in its context's frames. It resumes once, with the kernel's answer.
   Origins are kept. The ABI version is bumped and an older descriptor is
   refused.
2. **Transfer and delegation.** A copied message shares no arena block with
   its source: releasing the sender leaves the receiver intact. A deep copy
   uses no native recursion. A grant is delegated through the broker, never
   as a stored offset. The parallel map's callback crosses with its code
   identity and captures.
3. **Fixed workers and placement.** Placement is chosen before
   initialization. Contexts are pinned. Debug builds check that a context
   has one owner. No migration and no stealing. Placement is visible to
   tooling, and an address does not depend on it.
4. **Parity and stress.** The same simulation schedule on the interpreter,
   the stepper, and the native targets. Bounded actor and mailbox stress.
   Race instrumentation where the platform supports it; a check that could
   not run is reported as not run.
5. **Overlap and cost.** CPU-bound work makes progress on two real workers
   at once. The record states the hardware, the intervals, the comparison
   with one worker, the overhead of copying and of parked memory, and the
   bounds.

## Exit evidence

- Both suites pass.
- Scope cleanup, lifetimes, ordering, backpressure, typed outcomes, and
  authority hold on the interpreter and on native code.
- A context has exclusive access, and no arena offset crosses the broker.
- Replay is defined at kernel actions, not at instruction or quota counts.
  A production run on several workers need not have one global event order.
- The runtime, `unsafe`, and broker boundaries are reviewed. The event and
  schedule schemas are versioned.
- Instrumentation that was not run is not a proof of race freedom.
- Recheck the library, interactive development, replay and concurrency
  gates against the release revision.

## Not in this milestone

A shared arena, migration, stealing, a remote transport, and hard real-time
scheduling. Durable and slow service behavior is
[v0.0.5](../../v0.0.5/README.md).

## Gate map

Integration branch `v0.0.4/m7` after M6 exit. Require the qualified native
baseline, the M6 approved action contract, replay inventory and verified
current ABI before 01. Read [handoff](../handoff.md) and [C2](../contracts.md).

| Gate | Stories | Steps and evidence |
| --- | --- | --- |
| A · Native boundary | 14 | 01–04 descriptors, parked state, neutral transfer and accounting |
| B · Source parity | 14 | 05–09 and 12 compare linked processes on all targets |
| C · Workers | 15 | 10–11 and 13 measure exclusive access, stress and physical overlap |
| Release | 1–19 | 14 requires A–C and rechecks all earlier gates at the release revision |

## Step table

| Step | Package | Guide | Blocked by | Status | PR and merge |
| --- | --- | --- | --- | --- | --- |
| 01 | X4-05 | [Freeze the native concurrency boundary](steps/01.md) | — | not started | — |
| 02 | X4-05 | [Exercise a parked native context](steps/02.md) | 01 | not started | — |
| 03 | X4-05 | [Transfer neutral data without sharing stores](steps/03.md) | 02 | not started | — |
| 04 | X4-05 | [Delegate resources across contexts](steps/04.md) | 03 | not started | — |
| 05 | X4-06 | [Compile scoped start and join](steps/05.md) | 02, 03 | not started | — |
| 06 | X4-06 | [Compile cancellation and late completion](steps/06.md) | 05, 04 | not started | — |
| 07 | X4-06 | [Compile bounded parallel map](steps/07.md) | 06, 04 | not started | — |
| 08 | X4-06 | [Compile endpoint dispatch and receive](steps/08.md) | 05, 04 | not started | — |
| 09 | X4-06 | [Compile replies and timed waits](steps/09.md) | 08, 06 | not started | — |
| 10 | X4-07 | [Run pinned contexts on fixed workers](steps/10.md) | 07, 09 | not started | — |
| 11 | X4-07 | [Stress worker ownership and transfer](steps/11.md) | 10 | not started | — |
| 12 | X4-08 | [Qualify the three-target schedule matrix](steps/12.md) | 07, 09 | not started | — |
| 13 | X4-09 | [Demonstrate two workers overlapping](steps/13.md) | 10 | not started | — |
| 14 | Release | [Audit the release gates](steps/14.md) | 11, 12, 13 | not started | — |
