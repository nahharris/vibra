# Interactive development, foundational libraries and bounded concurrency

[Release gates](README.md#release-gate) · [Decisions](contracts.md) · [Handoff](handoff.md)

An agent upgrading a library needs to reproduce an error, inspect what
happened inside a dependency and try several repairs against the same
inputs. Later, a program should perform bounded local work in parallel,
with a reproducible account of its observable actions. These needs share
checked source identities, authority limits and explicit observations.
They use different replay contracts.

## User stories

Each row names the smallest end-to-end outcome and the gate that verifies it.

| ID | As a Vibra programmer or agent, I can… | Gate and steps |
| --- | --- | --- |
| 1 | Pin a library offline, explain an upgrade and repair the consumer without moving the protected oracle. | [M1](m1/README.md#gate-map) 01–07, 48–50, 45 |
| 2 | Use the same query, evaluation, execution, edit and sync facts through either client. | [M1](m1/README.md#gate-map) 08–13, 45 |
| 3 | Evaluate a form in its module, bind a result and revise a temporary definition without writing a file. | [M2](m2/README.md#gate-map) 14–17, 46 |
| 4 | Fork an isolated world, inject one failure, compare effects and export the inputs. | [M2](m2/README.md#gate-map) 18–22, 46 |
| 5 | Pause at a call, inspect raw bytes and evaluate a pure expression at that stop after the program exits. | [M3](m3/README.md#gate-map) 23–28, 47 |
| 6 | Locate the first bad value, its sources, the predicate that selected it and the cost of producing it. | [M3](m3/README.md#gate-map) 29–31, 47 |
| 7 | Revisit an authorized real run without repeating any live operation. | [M3](m3/README.md#gate-map) 32–35, 47 |
| 8 | Try alternative inputs and checked implementations at a past call and compare evidence. | [M4](m4/README.md#gate-map) 36–38, 44 |
| 9 | Save explicitly, reopen after restart and share only authorized evidence. | [M4](m4/README.md#gate-map) 39–40, 44 |
| 10 | Promote an example into a test and verify selected declarations in a fresh run. | [M4](m4/README.md#gate-map) 41–44 |
| 11 | Join bounded children, cancel them safely and map a pure callback in input order. | [M6](m6/README.md#gate-map) 01–07, 15 |
| 12 | Use a typed endpoint, handle backpressure and observe a caller's fate if a handler exits. | [M6](m6/README.md#gate-map) 08–12, 15 |
| 13 | Reproduce an interleaving and connect a send to a handler and host effect. | [M6](m6/README.md#gate-map) 13–15 |
| 14 | Run the same schedule on the stepper and three linked targets with matching observations. | [M7](m7/README.md#gate-map) 01–09, 12, 14 |
| 15 | See two real workers progress together and measure their overhead. | [M7](m7/README.md#gate-map) 10–11, 13–14 |
| 16 | Read and write portable binary data and encode it for text transport. | [M5](m5/README.md#gate-map) 01–05, 09, 20–21 |
| 17 | Compute a measurement summary with documented numerical errors and limits. | [M5](m5/README.md#gate-map) 06–08, 20–21 |
| 18 | Load JSON or YAML into the same typed configuration with useful source errors. | [M5](m5/README.md#gate-map) 10–14, 20–21 |
| 19 | Exchange bounded compressed data and diagnose corruption in another program. | [M5](m5/README.md#gate-map) 15–21 |

## Implementation decisions

The owner approved the scope and planning boundaries in the [register](contracts.md).
The interfaces below describe responsibilities. The linked specification steps
own final names, schemas, diagnostics and normative wording. Reuse the existing
workspace, interpreter, broker and kernel where possible.

| Caller and owner | Smallest operation | Invariant and failure | Private implementation |
| --- | --- | --- | --- |
| CLI and MCP → workspace | Capture, compare or apply an exact revision | A changed lock or protected input invalidates the plan. Sync alone acquires dependencies. | Discovery, verification, staging, publication recovery |
| Both clients → local session service | Open or address a session, check expected state, cancel or close | Workspace and owner match. A stale mutation fails without changing the draft. | Connection management, scheduling, cache and storage |
| Session → checker and interpreter | Check a form, bind its typed result or evaluate at a frame | Lexical identity and effects hold. No ambient provider in pure evaluation. | Parsed forms, checked overlays, retained values |
| Interpreter → broker | Submit an admitted operation to the selected provider | Match request and authority exactly. Divergence stops recorded replay. | Driver selection, virtual state and response ledger |
| Interpreter and query engine → history | Append an event, seek a point or return a bounded slice | Parent history is immutable. Missing evidence is explicit. | Checkpoints, compression, indexes and replay accelerators |
| Session → workspace edit service | Preview selected declarations and tests, apply a validated plan | No promotion by side effect. Reject stale inputs and unauthorized destinations. | Plan generation and transaction coordination |
| Interpreter, stepper and native executor → actor kernel | Advance to an action and receive one answer | Single owner, bounded queues, explicit refusal and no double wake. | Scheduler, timer queue, slot storage and placement |

### Interactive session

Open against a workspace revision and module with a declared permission set.
The service outlives individual client requests. Keep ordinary eval pure,
fresh and limited to its existing contract. A session can evaluate a checked
expression, retain an opaque result, expand nested fields, define a temporary
helper and revise it. Invalid input leaves the previous draft usable.
Recheck dependencies before advancing the draft. Provide explicit release
of retained values and visible budgets for evaluation, output and storage.

A live local belongs to its stop. An enduring bookmark identifies a point
in a recording. Seeking there resolves new handles under current permissions.
Bind a result for later use only where its type and authority permit.
A serialized projection cannot reconstruct a callable or live grant.

All interactive behavior reaches both clients in its owning step. Publish
only available capabilities. The stdio server starts read-only. Check
evaluation, execution, inspection, persistence, export and write permissions
independently. An allowed tool does not acquire a resource on the program's
behalf. Compare the same pinned inputs, status, diagnostics and observations
even when clients page the results differently.

### Worlds and execution history

| Execution | Provider behavior |
| --- | --- |
| Pure expression | No provider, including evaluation in a recorded frame |
| Simulated run | Private world populated from validated inputs and normal recipes. Only the test runner supplies a TestWorld root to a test. |
| Original real run | Explicitly authorized target, approved resources and a recording of startup and each admitted operation |
| Recorded replay | Only captured responses, in order, matched to operation, arguments, scope and budget context |
| Changed experiment | Reuse a verified prefix. A new request needs an explicit simulated world or a visible stop. Never contact the real host. |

A world document seeds execution. Restoring an existing execution also needs
the interpreter continuation, input offsets, output, file changes, virtual
time, random stream position, limits and consumed authority. Reconstruct
them from verified history or a compatible checkpoint. Forking after the
first read must leave both siblings at the second read. Each branch records
any injection under a separate versioned fault profile. A real operation
with an unknown outcome is a barrier to claims about its completion.

Record decisions, calls and returns, logical tail transfers, values, host
requests and outcomes, producer and consumer edges, origins and failures.
Keep canonical audit events distinct from debug history. Expose exact bytes
for buffers and authorized I/O, labelled encodings for strings, and source
spans for code. A displayed serialization does not describe process memory.
Return evidence for evaluated paths only. Preserve many-to-many provenance
through copies and transforms. Distinguish missing detail from an empty result.

At a recording limit, pause with the last complete point and the option to
extend. Reserve capacity before submitting a real operation. W1 must cover
responses that exceed reservation and previously submitted effects. Mark
incomplete evidence and never retry a side effect to fill a gap. Keep
program resource limits separate from debug storage and query quotas.

### A repair from one recorded failure

1. Pin the failing consumer, both library revisions, driver versions and
   independent protected expectations. Record conversion and modelling costs.
2. Find the first differing byte. Query its input range, producing call and
   predicate. Revisit the historical frame and evaluate a proposed helper.
3. Fork once with an alternative input and once with a checked replacement
   body. If a callee is active, go back before its call. Check the prefix,
   live types, effects, captures and authority before reuse. Replay from
   earlier or from entry when needed and report where the change took effect.
4. Compare candidates under equal budgets and independent worlds. Return the
   first aligned divergence, changed effects, cost and a distinguishing input.
   Ambiguous alignment and incomplete searches remain explicit.
5. Save deliberately and reopen after restarting the service. Reauthorize
   access. Rebuild indexes if needed. Export only permitted evidence, including
   any restrictions on reconstructing the run. Preserve the failing parent.
6. Preview the chosen patch and new test separately from the protected oracle.
   Apply under the exact revision and rerun from entry outside the session.
   A branch passing under an injected response cannot qualify the repair.

### Libraries as independent consumers of the language

Use [CBOR and the offline packer](libraries.md) to exercise the language
through published packages. The application owns grants. The package
boundary takes values and returns values or typed errors.

| Caller and owner | Operation and invariant | Failure and private choices |
| --- | --- | --- |
| Packer and codec clients → binary, bits and encoding | Read a bounded field or render bytes with explicit order | Report the offending range. Keep cursor and buffer layout private. |
| Measurement code → math | Evaluate with declared rounding and domain limits | Preserve defined special values. Keep approximations internal and check accuracy independently. |
| Configuration loader → parser, JSON and YAML | Decode the same record from either profile | Identify syntax spans and conversion paths. Hide parser strategy. |
| Archive reader and writer → checksums, compression and CBOR | Frame metadata and payload, then verify declared sizes and original data | Distinguish bad header, limit, malformed payload and checksum failure. Keep tables and window storage private. |

### Concurrency and native execution

Follow [X4-S1 through X4-09](../nexus/plan-v0.0.4.md). M6 introduces source
behavior and deterministic simulation at kernel actions. M7 brings the same
actions to the native runtime, with pinned contexts, neutral messages and
broker-mediated delegation. The scheduler's decision document cannot replace
an interpreter recording. The release requires causal queries and schedule
replay for concurrent programs. General time travel across live native workers,
native debugging and distributed or durable actors are outside this plan.

## Testing decisions

The owner accepted these boundaries in T1. Exercise user behavior at the
highest observable interface. Use independent expectations so shared code
cannot make two clients agree on the wrong answer.

| Evidence | Required control |
| --- | --- |
| Actual CLI and stdio MCP transcripts | Mutate a revision, denied permission or event order. Retry a valid request after malformed input. |
| Independently authored Vibra programs and world fixtures | Preserve the original failing upgrade and a clean passing repair. Include invalid UTF-8 and a changed authority requirement. |
| Rust tests under the public surface | Inject interrupted publication, stale handles, ledger corruption, partial copy and duplicate wake where source cannot directly force the internal state. |
| Provider counts and replay observation | One authorized original write, zero live replay calls. Change one request and verify no real fallback. |
| Independent format readers, frozen vectors and offline consumer | Change ordering, break a checksum, exceed a bound and compare with original bytes. A self-round-trip alone is insufficient. |
| Kernel model and source cases | Pair an invariant failure with a source witness. Report seeded domains and assumptions. |
| Linked native processes and real hardware | Compare schedule bytes, origins and outcomes against the independent corpus. Reject a serialized overlap control. |

Measure disabled and enabled instrumentation separately. Report machine,
inputs, repetitions, peak memory, storage, seek latency, response bytes and
tool calls. Agent pilots may inform design but cannot replace conformance.
Use the [handoff](handoff.md#verification) for executable checks.
