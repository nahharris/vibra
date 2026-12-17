# v0.0.3 M1: the whole language on native code

**Planned.** Widen the native slice of
[v0.0.2 M4](../../v0.0.2/m4/README.md) until every form of the supported
language lowers, verifies, steps, and runs as generated code on Windows, in
agreement with the interpreter.

Toolchain and target feasibility record: [feasibility.md](feasibility.md).

## Scope, in slices

The work packages are X3-10 to X3-19, X3-28, and X3-29 of the
[Nexus plan](../../nexus/plan-v0.0.3.md#x3-10-to-x3-19-x3-28-x3-29--the-whole-language).
Each slice extends the execution IR, its verifier, the runtime, the
lowering, the stepper, and the code generator together, and moves its rows
of the parity inventory.

1. **Scalars and arithmetic.** Saturating and checked operations,
   conversions, floats. No operation traps on user data.
2. **Aggregates and construction.** Tuples, records, variant types,
   wrappers, private representation, and both forms of `where`.
3. **Patterns and typed failure.** `match`, destructuring, `let … else`,
   `try`.
4. **Generic instantiation.** Type descriptors passed at run time.
5. **Calls.** Labelled operands, defaults, written operand order.
6. **Interfaces.** Static and interface-value dispatch, default members.
7. **Collections and text.** `List`, `Dict`, `Str`, `Bytes`, `Iter` and its
   adapters, the strict left `fold`.
8. **Module values.** Lazy, once, across modules.
9. **Tests and observation.** Canonical encoding of every value kind, the
   three assertions, the explicit error for a value that cannot be shown.
10. **Host operations.** All seventeen, behind grants and scope policies.
11. **Guards, completed.** On anonymous callables and interface members,
    and through conversion to a callable type.
12. **Plans and startup, completed.** Stored and returned plans, plans
    through interface values, every provider of the binding table.

A program that uses a form outside the slices landed so far is rejected as
a whole, by name. Nothing runs part of a program. A form the language
removed is not accepted through a fallback.

## Exit evidence

- The parity inventory lists every executable case once, with its status on
  the interpreter, the stepper, and Windows. Every cell of those columns is
  matched, with an unrestricted quota and with a quota of one. The Linux and
  macOS columns may still be pending; they are M2's.
- Expectations are written from the specification and are not regenerated
  from a candidate's output.
- The demo: one program with an indirect tail call across modules, a plan
  stored and awaited twice, an optional grant, a guard that returns its
  consequence, and a scoped file operation in the audit trace.
- Rejections before execution: invalid execution IR, a stale ABI or
  registry, an unknown symbol, a mismatched policy requirement.
- Two written audits: what the verifier guarantees to the generator, and
  every `unsafe` block of the bridge with the reason it is sound.
- Both suites pass for the claimed profile, with the commands, the commit,
  and the counts recorded.

## Not in this milestone

Linux and macOS, `vibra build`, an optimizer, and concurrency.

## Design decisions and gate map

- **01–03 establish the comparison first.** M4's workspace run path
  cannot observe an arbitrary scalar result. Pull the minimum of X3-18
  forward. Use a harness-only root with an explicit checked result type,
  leaving the system entry unchanged. Add observation for each new value
  in its own step. Keep a source-level workspace run as a second witness
  where available. The process deadline diagnoses the test infrastructure,
  never language nontermination.
- **04–22 cover scalars, products, invariants and control flow.** Use
  resolved concrete selections for early conversions and fixed payload
  shapes for checked carriers. Reuse the same descriptor representation
  when 23 adds parameter substitution. Never choose an implementation by
  spelling. Recheck early vectors through generic calls at 24 and 32.
- **23–33 cover generics, calls and interfaces.** A callable retains code
  identity, captures and creator evidence. At invocation add call evidence.
  Stage callee and operands before transferring ownership. Keep the result
  continuation only when the checker requires post-call work. This avoids
  both evaluating operands twice and retaining caller chains on tail calls.
- **34–46 cover collections, globals and test operations.** A suspended
  adapter holds its iterator state in the context. A module root is absent,
  initializing or ready within one execution. Publish a value only on
  successful return. Do not share roots across worlds or turn a rejected
  cycle into a lazy program. Keep harness test selection and assertion data
  out of the system launcher.
- **47–59 close host, guard and plan combinations.** Preserve the five
  transfers. Capture once at plan creation, allocate fresh invocation
  state per await, advance the resume point before a committed result can
  yield and release acquired leaves on every ending. No second broker or
  unchecked short path for a statically known host member.
- **60 closes every exit clause above.** In one two-module fixture pass a
  callback across the import edge to avoid a cycle. Use an optional grant,
  two awaits of one stored plan, a failing guard returning its consequence
  and a scoped file action. Freeze both present and refused optional worlds,
  predicted event order, origins, status and final file bytes before running.
  Tabulate each verifier guarantee against its generator use and a malformed
  program. Inventory every bridge unsafe site with caller, validated range,
  lifetime, aliasing and unwind assumptions and test. Record admission
  mutations, both suites and per-column totals here.

### Inherited gap ownership

This map partitions the 336 M1 rows at M4 exit. Use the live TSV for
status. A range owns the full family, including cases exposed by later
combinations. Keep narrower refusal checks until the last subform works.

| Kind | Count | Steps and selectors |
| --- | ---: | --- |
| form | 23 | 04–08 other literals, 09–13 tuple, record, if, atom widening and fields, 12/31/56 interface widening and non-static calls, 18/21 match, other patterns and try, 25–29 function, closure, capture, value call and default, 35–38 dict, Str, Bytes and lookup, 51 both unsupported registry categories, 58 record entry |
| intrinsic | 240 | 04–08 numeric (209) and char (2), 34–41 list (6), dict (3), str (8) and bytes (6), 45 assert (3), 48 grant (3) |
| nativeRow | 38 | 08 numeric (20), 34–37 list (3), dict (1), str (8) and bytes (6) |
| hostOperation | 6 | 47 stdin text and bytes, 48 metadata stat, 50 both clocks and random bytes |
| coverage | 8 | 29/54 indirect, cross-module, closure and interface tail calls, widening and cleanup, 12/44 interface round-trip and callable error |
| operation | 2 | 03–44 interpret and 46 workspaceTest |
| suite | 19 | Successors below |

Keep the 85 Windows capabilities already supported under regression.
M2 owns those on the other platforms plus the output path, non-tail
recursion and memory event. M3 alone owns the build command across targets.

### Inherited suite ownership

Use the [gap inventory](../../../../conformance/native-gaps.tsv) and
`coverage/gaps.rs` successor map. Steps 02–03 take the world-path,
two-source and hand-built suites. Steps 04–08 take integer operations,
comparison, balance, checker refusals and both former trap tests. Steps
10 and 22 take branch selection and dead code. Steps 25–29 take closures,
function values, indirect order and depth. Step 54 takes all callee kinds.
Step 60 takes the three fixture/template suites with a current-language
1,000-round demo and a typed division variant. M2 takes the output path.
Retain the historical test keys for traceability. Never recreate an
obsolete source surface or a zero-divisor trap.

## Step table

Proposed order for `v0.0.3/m1`. Follow the [session procedure](../handoff.md#start-a-session)
and [contract queue](../contracts.md). Each step depends on the previous
merge. The last step records the exit evidence. No gate is claimed.

| Step | Package | Guide | Status | PR and merge |
| --- | --- | --- | --- | --- |
| 01 | prep | [Review M4 obligations](steps.md#foundation) | not started | — |
| 02 | prep | [Bound process runs](steps.md#foundation) | not started | — |
| 03 | X3-18 | [Scalar observation](steps.md#foundation) | not started | — |
| 04 | X3-10 | [Integer primitives](steps.md#integers-and-text) | not started | — |
| 05 | X3-10 | [Checked arithmetic](steps.md#integers-and-text) | not started | — |
| 06 | X3-10 | [Integer conversions](steps.md#integers-and-text) | not started | — |
| 07 | X3-10 | [Floating point](steps.md#integers-and-text) | not started | — |
| 08 | X3-10 | [Number and character conversion](steps.md#integers-and-text) | not started | — |
| 09 | X3-11 | [Products](steps.md#values-and-branches) | not started | — |
| 10 | X3-11 | [Variants](steps.md#values-and-branches) | not started | — |
| 11 | X3-11 | [Wrappers](steps.md#values-and-branches) | not started | — |
| 12 | X3-11 | [Interface packing](steps.md#values-and-branches) | not started | — |
| 13 | X3-11 | [Projections](steps.md#values-and-branches) | not started | — |
| 14 | X3-11 | [Private representation](steps.md#values-and-branches) | not started | — |
| 15 | X3-11 | [Proved invariants](steps.md#values-and-branches) | not started | — |
| 16 | X3-11 | [Fallible invariants](steps.md#values-and-branches) | not started | — |
| 17 | X3-11 | [Ingress validation](steps.md#values-and-branches) | not started | — |
| 18 | X3-12 | [Match](steps.md#values-and-branches) | not started | — |
| 19 | X3-12 | [Destructuring](steps.md#values-and-branches) | not started | — |
| 20 | X3-12 | [Fallback](steps.md#values-and-branches) | not started | — |
| 21 | X3-12 | [Propagation](steps.md#values-and-branches) | not started | — |
| 22 | X3-12 | [Divergence](steps.md#values-and-branches) | not started | — |
| 23 | X3-13 | [Descriptors](steps.md#types-and-calls) | not started | — |
| 24 | X3-13 | [Generic activations](steps.md#types-and-calls) | not started | — |
| 25 | X3-13 | [Captured values](steps.md#types-and-calls) | not started | — |
| 26 | X3-13 | [Generic callables](steps.md#types-and-calls) | not started | — |
| 27 | X3-14 | [Labels and defaults](steps.md#types-and-calls) | not started | — |
| 28 | X3-14 | [Operand order](steps.md#types-and-calls) | not started | — |
| 29 | X3-14 | [Callable header](steps.md#types-and-calls) | not started | — |
| 30 | X3-15 | [Static members](steps.md#types-and-calls) | not started | — |
| 31 | X3-15 | [Dynamic members](steps.md#types-and-calls) | not started | — |
| 32 | X3-15 | [Destination dispatch](steps.md#types-and-calls) | not started | — |
| 33 | X3-15 | [Default members](steps.md#types-and-calls) | not started | — |
| 34 | X3-16 | [Lists](steps.md#containers) | not started | — |
| 35 | X3-16 | [Dictionaries](steps.md#containers) | not started | — |
| 36 | X3-16 | [Strings](steps.md#containers) | not started | — |
| 37 | X3-16 | [Bytes](steps.md#containers) | not started | — |
| 38 | X3-16 | [Lookup](steps.md#containers) | not started | — |
| 39 | X3-16 | [Iteration](steps.md#containers) | not started | — |
| 40 | X3-16 | [Adapters](steps.md#containers) | not started | — |
| 41 | X3-16 | [Left fold](steps.md#containers) | not started | — |
| 42 | X3-17 | [Lazy globals](steps.md#globals-and-tests) | not started | — |
| 43 | X3-17 | [Indirect initialization](steps.md#globals-and-tests) | not started | — |
| 44 | X3-18 | [Observation closure](steps.md#globals-and-tests) | not started | — |
| 45 | X3-18 | [Assertions](steps.md#globals-and-tests) | not started | — |
| 46 | X3-18 | [Test execution](steps.md#globals-and-tests) | not started | — |
| 47 | X3-19 | [Streams](steps.md#host-boundary) | not started | — |
| 48 | X3-19 | [Directories](steps.md#host-boundary) | not started | — |
| 49 | X3-19 | [Environment](steps.md#host-boundary) | not started | — |
| 50 | X3-19 | [Time and randomness](steps.md#host-boundary) | not started | — |
| 51 | X3-19 | [Host failure matrix](steps.md#host-boundary) | not started | — |
| 52 | X3-28 | [Callable guards](steps.md#guards-and-plans) | not started | — |
| 53 | X3-28 | [Conversion and proof](steps.md#guards-and-plans) | not started | — |
| 54 | X3-28 | [Tail matrix](steps.md#guards-and-plans) | not started | — |
| 55 | X3-29 | [Stored plans](steps.md#guards-and-plans) | not started | — |
| 56 | X3-29 | [Interface plans](steps.md#guards-and-plans) | not started | — |
| 57 | X3-29 | [Invocation guards](steps.md#guards-and-plans) | not started | — |
| 58 | X3-29 | [Grant shapes](steps.md#guards-and-plans) | not started | — |
| 59 | X3-29 | [Startup matrix](steps.md#guards-and-plans) | not started | — |
| 60 | exit | [Windows qualification](steps.md#exit) | not started | — |
