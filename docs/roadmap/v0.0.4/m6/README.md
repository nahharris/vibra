# v0.0.4 M6: concurrency semantics and simulation

**Planned.** Concurrency is specified, then built on the interpreter and a
shared kernel, under a deterministic scheduler whose schedules can be
recorded and replayed.

The work packages are X4-S1 and X4-01 to X4-04 of the
[Nexus plan](../../nexus/plan-v0.0.4.md). Part of the kernel (mailboxes,
lifecycle, reply slots, the scheduler core) is already in the workspace. It
is a starting point, not evidence for this milestone.

## The specification comes first

Package X4-S1 is one reviewed change to the specification. It defines:

- scoped start, join, cancel, and what a scope does at its exit;
- the bounded, ordered parallel map;
- the lifetime of a receive-loop actor;
- which values, captures, and grants may cross to another context;
- the operation set of an endpoint type;
- mailbox bounds and order; a send that is refused, or that meets a full or
  closed mailbox;
- reply slots and a duplicate reply; exit while a caller waits; timeouts; a
  run in which nothing can proceed;
- admission by the target of the host operations of every body a program
  can start;
- the report of the causal path from a send, through a handler, to a host
  operation.

No placeholder API is advertised before that change is approved.

## Scope, in slices

1. **Kernel and simulation.** Bounded mailboxes, first-in first-out per
   sender and receiver. One owner per activation. Virtual time.
   Deterministic actions. Each waiter is resolved at most once.
2. **Scoped children and join.** Nested scopes, a bound on admission,
   cleanup on failure and on exit, cancellation before and after a
   submission, and late outcomes. No child is left running after its scope
   has completed.
3. **Typed protocols and authority.** Sending an operation the endpoint
   type does not admit is a type error. A request outside the endpoint's
   scope is denied by the kernel. Host grants and endpoints are disjoint
   kinds. Narrowing never widens rights or scope, and never resets an
   inherited limit.
4. **The parallel map.** Results correspond to inputs in order. The
   configured bound holds. The sequential fallback gives the same result.
   The callback and its captures cross under the checked rule. The empty
   input and an early failure are covered.
5. **Interpreter and replay.** Real source parks at kernel actions.
   Outcomes and origins are as expected. A schedule that is impossible, cut
   short, or has decisions left over is a replay error, not a program
   failure.

## Exit evidence

- Each kernel rule has a source-level case that succeeds and one that is
  rejected or fails with a typed outcome.
- The cases include a send to oneself, a full and a closed mailbox, a
  duplicate reply, an actor exit, a timeout, a blocked run, and a program
  with no actor at all, which must behave as before.
- Seeded schedule campaigns state their finite domains and assumptions.
  They do not claim to cover every interleaving.
- Both suites, the schemas, and the diagnostics pass for the supported
  profile.

Passing this milestone says nothing about service recovery.

## Not in this milestone

Distribution, any claim about native-worker speed, a durable journal,
revocation, linear ownership of a reply, and rollback of an external effect.

## Gate map

Integration branch `v0.0.4/m6` after [M5 exit](../m5/README.md#gate-map). Read [handoff](../handoff.md)
and [C1](../contracts.md). Use existing infrastructure for internal kernel
checks. New concurrency behavior follows 01.
The broad X4-02 checker and X4-03 executor packages land together per
language behavior. X4-S1 remains one reviewed change.

| Gate | Stories | Steps and evidence |
| --- | --- | --- |
| A · Model | 11–13 | 01–03 rule inventory, scripted kernel and seeded campaign |
| B · Structured work | 11 | 04–07 source cases for joins, cancellation and map |
| C · Protocols | 12 | 08–12 delivery, authority, slots, late outcomes and blocked runs |
| D · Replay | 13 | 13–14 schedule validation and causal queries |
| Exit | 11–13 | 15 ties A–D to ordinary trace regressions and both suites |

## Step table

| Step | Package | Guide | Blocked by | Status | PR and merge |
| --- | --- | --- | --- | --- | --- |
| 01 | X4-S1 | [Agree on concurrency as one observable contract](steps/01.md) | — | not started | — |
| 02 | X4-01 | [Qualify the inherited kernel model](steps/02.md) | 01 | not started | — |
| 03 | X4-01 | [Validate recorded scheduler decisions](steps/03.md) | 02 | not started | — |
| 04 | X4-02/03 | [Start and join a bounded child](steps/04.md) | 03 | not started | — |
| 05 | X4-02/03 | [Cancel nested scopes on failure](steps/05.md) | 04 | not started | — |
| 06 | X4-02/03 | [Validate parallel callback transfer](steps/06.md) | 05 | not started | — |
| 07 | X4-03 | [Run an ordered map with several children](steps/07.md) | 06 | not started | — |
| 08 | X4-02/03 | [Run a typed receive loop](steps/08.md) | 04 | not started | — |
| 09 | X4-02/03 | [Narrow and delegate actor authority](steps/09.md) | 08 | not started | — |
| 10 | X4-03 | [Enforce mailbox bounds and order](steps/10.md) | 08 | not started | — |
| 11 | X4-03 | [Resolve replies and actor exit](steps/11.md) | 10 | not started | — |
| 12 | X4-03 | [Distinguish timeouts and blocked runs](steps/12.md) | 11, 05 | not started | — |
| 13 | X4-04 | [Replay source programs from schedules](steps/13.md) | 07, 09, 12 | not started | — |
| 14 | X4-04 | [Explain the path from send to host action](steps/14.md) | 09, 10 | not started | — |
| 15 | X4-04 | [Qualify interpreter concurrency](steps/15.md) | 13, 14 | not started | — |
