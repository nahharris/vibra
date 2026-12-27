# Debugging Vibra programs with agents

[Release design for M2–M4](../../v0.0.4/design.md) ·
[Release gate](../../v0.0.4/README.md#release-gate)

Historical proposal, 2026-12-27. The original M1 was split into four
milestones. See the [release register](../../v0.0.4/contracts.md) for current
decisions including the later D04 and D05 rulings. No debugger API, encoding, command
or implementation is approved here. The previous proposal waited for native
execution and actors. The interpreter can demonstrate the investigation below
before either is needed.

## Owner direction

These decisions come from the M1 scope request and the two answers in the
same design session. The release register preserves these IDs.

| ID | Status and source | Scope and reason |
| --- | --- | --- |
| D01 | Owner direction, M1 request | Replace the editor client with deep instrumentation for agents. Keep dependencies, protected repair and MCP. A source location alone cannot explain a bad output byte. |
| D02 | Owner direction, answer 1 | Interpreter only for M1, including time travel and branching. Requiring native inspection or native replay would couple the gate to debug information on three native targets. |
| D03 | Owner direction, answer 2 | Keep the original and fork at a compatible call boundary. Replay from earlier if needed. Replacing a live frame could leave old locals in a body with different expectations. Restarting every experiment would lose the selected state. |

## One investigation to design around

A library upgrade corrupts a binary export. The protected test compares
bytes. At offset 17 it expects `00` and gets `0d`. The following is an
illustrative fixture, with no assumed command syntax.

1. Open the failed run. Return a compact failure, the exact revision and
   dependency identities, the first differing range and a bookmark there.
   Preserve zero and invalid UTF-8 bytes. Include a window around the mismatch.
2. Ask where byte 17 came from. Show the slice that copied it, the earlier
   call that selected the wrong input range, the evaluated condition, the
   source spans and the input read. Each hop links to a point in this run.
   Distinguish the byte's producer from the decision that selected it.
3. Ask when that condition first differed from a passing run. Match by
   source identity, call context and occurrence where justified. Show gaps
   or ambiguity when code moved. Equal event numbers alone prove nothing.
4. Seek to the responsible call and add a conditional breakpoint after
   recording. Inspect its arguments. Try a changed input in one child and
   a checked fix in another. Ask which one fixes the byte without changing
   the number or order of host requests. Keep the parent accessible.
5. Export a small evidence bundle with the relevant events, ranges and
   revision-checked patch. Apply the selected edit through the workspace
   service, then run the unchanged protected test from scratch. A passing
   branch alone cannot establish that the patch works from entry.

## Candidate session contract

One interpreter session service serves the machine CLI and MCP. Return
structured results with versioned capabilities. Let agents ask questions
over the entire recording in one operation. Paginate the evidence and keep
expensive searches cancellable. The following are proposed capabilities.

| Agent question | Operations and evidence |
| --- | --- |
| Where did execution stop? | Launch a pinned run or test, pause, resume, cancel, step into, over or out, run to an origin, break on a condition, hit count, failure, trap or host operation. Report precise stop reasons. |
| What can I see here? | Logical frames, arguments, bindings, captures, typed results, effect ceilings, grant projections, remaining budgets and source spans. Expand nested values lazily. Keep tail transfers in history without inventing live callers. |
| What changed? | Compare two points, watch a value or byte range, find the first or last change, search backward, or evaluate a bounded pure expression in the recorded environment. No implicit host access. |
| Why this result? | Follow data dependencies and evaluated predicates backward, or follow consumers forward. Link calls, returns, branches taken and skipped, pattern selection, failures, host submissions and outcomes. Mark unobserved paths explicitly. |
| Where did time or memory go? | Aggregate call counts, branch coverage, allocation volume, peak live bytes, work and host waits by origin. Separate deterministic work from measured elapsed time and debugger overhead. |
| Can another agent reproduce this? | Save, reopen and query an authorized recording using stable bookmarks. Include its capture profile, completeness, toolchain, revision and test identities. Locals and live frame handles expire on resume. |

**Byte accuracy.** Expose exact program byte sequences, encoded text with
the encoding identified, and authorized input and output buffers. Query
ranges by offset and length. Offer hex, decoded views and diffs over the same
bytes. A sorted or transformed value may depend on many input ranges.
Represent that set or report the limit of available provenance. A canonical
value serialization is a separate view. It says nothing about Rust object
layout, machine addresses or CPU registers.

**Recording.** Pin the executable inputs and world at launch. Track logical
events and causal edges with stable recording, branch and point identities.
Keep a searchable index by origin, call, value and host event. Use checkpoints
and deterministic re-execution to reconstruct detail on demand. Reverse step
can restore an earlier checkpoint and advance to the previous event. Check
that resuming from a checkpoint yields the same observations as replay from
entry. Indexes and checkpoints are rebuildable accelerators.

**Replay and effects.** Keep the [audit trace](../../../spec/06-runtime.md#audit-trace)
intact. It covers startup and completed calls. A debugger also needs the
input data, decisions and intermediate values necessary to reproduce a stop.
Use recorded answers only for matching requests in order, including their
operation, arguments and authority context. Never resubmit real effects on
seek, replay or fork. A changed request needs an explicit simulated response
or a stop explaining the divergence. No real-world fallback. Treat unresolved
in-flight operations as barriers. Never imply a previous write was undone.

**Live edits.** Check the candidate against the pinned snapshot and protected
inputs. A child links to its parent point, patch and new revision. To change
an active callee, go back before its invocation. Reuse state only when the
unchanged prefix and the live types, captures, effects, authority and call
contract are compatible. Otherwise move to an earlier verified boundary or
replay from entry. Report where the edit took effect and why. Reject invalid
edits without changing the paused parent. Keep simulated inputs and changed
code visible in comparisons. Never infer new authority from an edit.

**Access and cost.** Bind session control to its owner and run permissions.
Check inspection, persistence and export rights separately. Apply restrictions
to byte views, derived queries, indexes and checkpoints as well as summaries.
A grant remains a projection. If omitted data prevents reconstruction, say
which operations are unavailable. Measure recording overhead, peak memory,
storage per event, seek latency, response bytes and tool calls per repair.
Compare with an ordinary run and a build without instrumentation.

## Standards and prior art

| Reference | What to reuse or evaluate |
| --- | --- |
| [Debug Adapter Protocol schema](https://github.com/microsoft/debug-adapter-protocol/blob/main/debugAdapterProtocol.json) | Capability negotiation, stop reasons, handles, data breakpoints, memory reads, reverse step and reverse continue. An editor adapter can wait. |
| [LLDB MCP](https://lldb.llvm.org/use/mcp.html) and [lldb-dap](https://lldb.llvm.org/use/lldbdap.html) | Examples of two clients controlling one native debugger. Consider LLDB with [DWARF](https://dwarfstd.org/) or [PDB](https://llvm.org/docs/PDB/index.html) when native debugging is scheduled. |
| [Replay MCP](https://docs.replay.io/basics/replay-mcp/overview) | Give agents reusable execution points, virtual breakpoints and searches over recordings. |
| [rr](https://rr-project.org/), [WinDbg TTD](https://learn.microsoft.com/en-us/windows-hardware/drivers/debuggercmds/time-travel-debugging-object-model) and [Pernosco](https://pernos.co/about/overview/) | Reverse watchpoints, temporal range queries and tracing data through copies. These are product precedents. |
| [Erlang code loading](https://www.erlang.org/doc/system/code_loading.html) and [Flutter hot reload](https://docs.flutter.dev/tools/hot-reload) | Study when a change becomes visible and how retained state can hide a defect. Vibra's branch records the exact transition. |
| [OpenTelemetry tracing](https://opentelemetry.io/docs/specs/otel/trace/api/) and [OTLP](https://opentelemetry.io/docs/specs/otlp/) | Optional export of spans, links, events and metrics for correlation. Sampling can remove evidence needed for replay. |
| [Perfetto Trace Processor](https://perfetto.dev/docs/analysis/trace-processor) | Optional timeline and SQL analysis of calls, allocations and waits. Keep the recording authoritative if an export loses detail. |

## Earlier proposals superseded by the release register

Both depend on D01–D03. They are recommendations for review.

- **D04 · Capture limits, M1 history and replay.** A million-iteration
  loop can fill storage before the failing write. Prefer an explicit full
  recording budget with a visible stop and an option to extend it. A rolling
  window can serve long runs if its earliest replayable point is explicit.
  Silent sampling would invalidate an answer about the first occurrence.
- **D05 · Host coverage, M1 launch and branching.** A real driver can
  write a file before a failing assertion. Start with complete simulated
  worlds and separately qualify recordable real drivers one operation at a
  time. An alternative is to require every real driver for the first gate,
  which adds capture, retention and replay obligations for sensitive inputs.

## Evidence and restart point

At main `73eee2b79`, [checked origins](../../../../crates/vibra-ir/src/origin.rs),
[interpreter observation tests](../../../../crates/vibra-interp/tests/it/observation.rs)
and a [library origin case](../../../../conformance/cases/RUNTIME/V2-RUNTIME-trace-library-origin/case.toml)
give a starting point. The [native qualification record](../../v0.0.3/m2/exit.md)
concerns ordinary execution. None establishes debugger support.

Before implementation, resolve the open choices, specify the session,
recording, authorization, diagnostics and limits together, and review the
step plan. Test successful and failed investigations through both clients.
Include invalid UTF-8, a copied range, a tail transfer, a changed capture,
a stale stop, a truncated recording and a write counted exactly once across
all experiments. Check ordinary behavior with capture disabled.

Later work can map native stop locations to recoverable locals, then compare
logical stops across engines. For actors, settle pause scope, parked frames
and in-flight operations against the [kernel schedule](../../nexus/plan-v0.0.4.md).
Neither extension is required to debug a sequential interpreter run.
