# v0.0.4 M1: libraries, MCP and agent debugging

**Planned.** A program depends on real code written by someone else. An
agent can debug that program through the interpreter, inspect its history
and test a change without losing the failure.

It needs the snapshots, protected approval, and the query, evaluation, test,
and edit engine of [v0.0.2](../../v0.0.2/README.md). M1 needs neither native
code nor the actor scheduler. The [debugging research and decisions](../../scratchpad/agent-tooling/debugger.md)
record the owner direction, candidate interfaces and unresolved choices.

## Scope, in slices

1. **Exact dependencies.** Local and Git dependencies with a lock. Each
   package and unit has a canonical identity, and revisions are exact. A
   package or import cycle is rejected. A stale, missing, or tampered lock
   is refused. Paths stay inside the dependency. A second resolution offline
   gives the same result.
2. **One dependency worth having.** A real library is integrated through
   explicit types and conversions, with a stated boundary for its authority
   and for how its behavior is modelled in tests. Its failures are typed,
   and the driver and policy it runs under are recorded.
3. **Upgrade and repair.** The pinned revision changes. The tooling
   classifies what changed in public claims, nominal types, and authority. A
   stale approval is rejected. A real failing protected test is repaired,
   and the effort is recorded.
4. **A thin MCP adapter.** It returns the same pinned query, evaluation,
   test, edit and debug facts, statuses, and revision preconditions as the machine
   CLI. Malformed, stale, and denied requests, and bounded output, are
   covered.
5. **Interactive interpreter sessions.** Launch a named run or test in
   debug mode. Pause, step, set conditional breakpoints and watches, and
   inspect logical frames, typed values, exact bytes, effects and drivers.
6. **Queryable execution history.** Record control flow, value origins
   and host interactions. Find the first wrong byte and its producers,
   search past decisions, step backward and replay to a selected event.
   Report missing evidence and capture limits explicitly.
7. **Branch and edit.** Preserve the recording. Try an alternative input
   or checked code change in an isolated branch at a compatible call
   boundary. Replay from an earlier point when needed. Compare the branches,
   preview a revision-checked workspace edit and rerun the protected tests.

## Exit evidence

- A real dependency is used, pinned, inspected, upgraded, and repaired under
  the supported offline and local story.
- The test oracle is protected: test bodies, fixtures, selection, and the
  runner are pinned for each run, separately from the candidate code.
- The record states the integration, conversion, and modelling costs and
  the features that are unsupported. It does not claim an ecosystem.
- An agent traces a failed upgrade from a differing byte through a callee
  to the responsible input and decision, replays the failure, compares a
  checked repair branch and verifies the repair in a fresh ordinary run.
  Both histories remain inspectable. Experimental results cannot approve a change.
- Exercise stale handles, invalid edits, incomplete recordings, denied
  inspection and a divergent host request. A replay or branch never repeats
  a real write. Inspect the same evidence through MCP and the machine CLI,
  with matching identities, schemas and diagnostics from one engine.
- Record the cost of capture, storage, seeking and answering agent queries.
  Run the same workload with debugging enabled and disabled.
- Both suites pass.

## Not in this milestone

A package registry, version-range solving, dependency lifecycle scripts, a
foreign function interface, automatic trust in a driver, an editor client,
native debugging, actor scheduling, arbitrary replacement of active frames
and a publish workflow backed by a database.
