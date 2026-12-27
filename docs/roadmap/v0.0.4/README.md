# Vibra v0.0.4

**Planned pre-alpha release.** Vibra programs use real dependencies. Agents
can investigate a recorded failure, try a repair on a branch and verify it
in a fresh run. Programs gain bounded local concurrency on several CPU workers.

| Order | Milestone | Evidence |
| --- | --- | --- |
| M1 | [Libraries and MCP](m1/README.md) | Upgrade and repair a real dependency through ordinary tools and preserve the failure. |
| M2 | [Interactive programming and simulated worlds](m2/README.md) | Revise a helper and compare isolated worlds in one session. |
| M3 | [Interpreter debugging and time travel](m3/README.md) | Explain a bad byte and replay every supported host operation in isolation. |
| M4 | [Branched experiments and repair](m4/README.md) | Compare checked fixes, reopen the investigation and verify the selected repair. |
| M5 | [Foundational libraries](m5/README.md) | Combine nine library areas with CBOR in a working offline packer. |
| M6 | [Concurrency semantics and simulation](m6/README.md) | Replay bounded children, ordered parallel map and receive loops. |
| M7 | [Native workers](m7/README.md) | Match schedules on three targets and demonstrate real two-worker overlap. |

## Design handoff

**Library scope approved. The expanded step breakdown is pending review.**
Read the [stories and test boundaries](design.md), [contract queue](contracts.md)
and [implementation handoff](handoff.md). The seven milestones have 100 planned merge units. Start with
[M1 01](m1/steps/01.md). Specification prerequisites remain open.

## What programmers can build

A separately maintained CBOR package provides the first two-revision
upgrade in M1. M5 adds bits, binary, math, encoding, parsing, JSON, a
YAML 1.2 configuration subset, checksums and DEFLATE/zlib compression.
The [library plan](libraries.md) covers scope, quality criteria and later
candidates. The M5 example reads sensor captures and produces an archive
that another implementation can unpack.

## What an agent can investigate

The M2–M4 sessions target the interpreter only. An agent can ask which input produced a
wrong byte, which decision let it through and whether a different function
body would have prevented it. It can revisit the failure after trying the
edit. The original recording remains intact. The [research notes](../scratchpad/agent-tooling/debugger.md)
collect comparisons with other tools. The release owns scope and decisions.

## What concurrency looks like

A shared actor kernel is the substrate. It is not what most programs meet
first. The first two library paths are:

- **A scoped child with join.** A scope bounds the children started in it,
  and defines what join, cancel, and exit do.
- **A bounded, ordered parallel map.** It has an explicit bound, returns
  results in input order, and has a sequential fallback with the same
  result. Its callback is pure.

A long-lived actor is a receive loop with an explicit lifetime. The author
of a command-line program is not required to design a mailbox protocol to
use two cores.

## Starting point

Host grants and closed effect ceilings exist from
[v0.0.2](../v0.0.2/README.md). An actor endpoint is one more kind of grant,
checked by the kernel when a message is dispatched; it is not the language's
first capability.

M1 reuses the snapshots and tooling of v0.0.2. Its integration baseline
includes the v0.0.3 build and dependency identity rules, though M2–M4
need no native execution. M6 runs on the interpreter and the shared kernel. M7
needs the qualified native execution of [v0.0.3](../v0.0.3/README.md) M2.
Design may overlap v0.0.3 M3. Follow the execution model for integration
branches and milestone exits.

The concurrency design and its work packages are in the
[Nexus plan](../nexus/plan-v0.0.4.md).

## Specification first

Each session capability needs its own prerequisite in the [specification queue](contracts.md#specification-queue).
Reconcile the tooling exclusions before exposing persistent evaluation.
Keep one-shot eval fresh and pure. Before concurrency implementation,
the specification gains the exact library and
source shapes, diagnostics, and schemas, in one reviewed change (package
X4-S1). The first choice is library types and operation interfaces over the
existing forms; a new keyword needs its own justification. An implementation
package does not invent a name the specification left open.

## Boundaries

- **One kernel.** It owns lifetimes, mailboxes, protocol checks, replies,
  timers, and events. The interpreter and the native runtime both drive it.
  A parked activation has one owner at a time.
- **Cancellation is not rollback.** Cancelling after a host action was
  submitted does not undo it. A late or unknown outcome stays visible.
- **The parallel map promises order, not speed.** Purity does not promise a
  speedup or bounded memory. Its callback crosses to another context under
  its own checked rule for code and captures; the general rule that a
  function cannot cross in a message does not disable it.
- **Workers.** A fixed pool of operating-system threads. Placement is chosen
  before initialization. A context is pinned and has one owner. No work
  stealing and no migration. Reference counts stay non-atomic.
- **Transfer.** A message is copied as neutral data. A grant is delegated
  through the broker. No arena offset crosses a context.
- **Wait cycles.** An acyclic import graph does not rule out two contexts
  waiting on each other at run time. A run in which nothing can proceed is
  reported.

## Release gate

**Libraries.** Integrate and upgrade a separately maintained CBOR
library across two exact revisions. The record
states the costs of conversion, of modelling its behavior, and of the
assurance it needed, and where its authority begins and ends.

**Interactive sessions.** Across CLI and MCP, retain typed results, redefine a
helper, inspect a past frame and compare candidates in independent simulated
worlds. Inject a declared fault. Save, restart and reopen the investigation.
Export a reproducible fixture and promote an example into a test. Show that
the workspace changes only through an explicitly selected, checked plan.

**Agent debugging.** Reproduce a protected test failure after the upgrade.
Use the interpreter recording to follow an output byte back to its source,
step backward and try a checked change at a compatible call boundary. Show
the first divergence, replay the unchanged original and pass the protected
test from a clean start. Replay and branching cause no duplicate host effect.
The CLI and MCP expose the same evidence. This gate requires no editor,
native debugger or actor scheduler. Demonstrate a visible storage stop,
explicit extension and complete isolated replay coverage for all supported
real interpreter host operations in addition to the simulated exercise.

**Foundational libraries.** Require [M5 quality evidence](libraries.md#quality-gate)
for each area. Build the packer offline from exact inputs. Demonstrate
equivalent JSON and YAML configuration, cross-read compressed data,
verify original bytes and report damage or limits without silent loss.

**Concurrency.** Cases cover nested bounded fan-out, an early failure,
cancellation before and after dispatch, a late reply, backpressure, a
timeout, and exit while a caller waits. A full mailbox, a closed mailbox,
and a duplicate reply are typed outcomes. Nothing proves statically that a
handler replies.

**Replay.** A recorded simulation schedule replays on the interpreter and on
all three native targets, with equal outcomes, message and host events, and
origins. An invalid, truncated, or over-long schedule fails replay
explicitly. A production run on several cores need not reproduce the
simulation's event order; it must keep the promised ordering and safety.

**Overlap.** A separate fixture on real hardware shows two workers making
progress at the same time.

Both suites and the schema, diagnostic, and approval regressions pass before
tagging.

## Not in this release

Distribution, live migration, work stealing, implicitly shared heaps, a
linear type that forces a reply, a proof of deadlock freedom, exactly-once
external effects, and crash recovery. [v0.0.5](../v0.0.5/README.md)
qualifies service behavior and recovery. Native user interfaces remain
future work.

Each milestone needs an approved contract and a step plan under the
[execution model](../execution.md) before its implementation begins. No gate
of this release is evidenced yet.
