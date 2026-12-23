# v0.0.3 M1: the whole language on native code

**Exited.** Every executable case agrees across the interpreter, the stepper,
and a linked Windows executable: [exit record](exit.md). M1 widened the native slice of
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

- **01–03, 61 and 62 establish the comparison first.** M4's workspace run
  path cannot observe an arbitrary scalar result, and the stepper and
  native code refuse `interpret` and `workspaceTest` by operation. Pull the
  minimum of X3-18 forward. 61 roots a checked expression on the stepper,
  03 carries that root through a linked harness process, and 62 does both
  for the tests of a workspace. Each root is harness-only with an explicit
  checked result type and leaves the system entry unchanged. See
  [harness roots](#harness-roots-and-private-observation). Add observation
  for each new value in its own step. Keep a source-level workspace run as
  a second witness where available. The process deadline diagnoses the
  test infrastructure, never language nontermination.
- **04–22 and 63 cover scalars, products, invariants and control flow.**
  Use resolved concrete selections for early conversions. 04 fixes the
  carrier of a fieldless result such as `Ordering` and 05 the carrier of a
  result with a payload; 06 to 08 reuse both. 23 lands the type table,
  its place in the object and its admission fact, 68 makes a closed type a
  value of a slot, 12 holds one beside a packed value, and 24 adds
  parameter substitution to the same representation, as the
  [descriptor design](design/descriptors.md) decides. Never choose an
  implementation by spelling. Recheck early vectors through generic calls
  at 24 and 32.
- **23–33 and 68 cover generics, calls and interfaces.** A callable retains code
  identity, captures and creator evidence. At invocation add call evidence.
  Stage callee and operands before transferring ownership. Keep the result
  continuation only when the checker requires post-call work. This avoids
  both evaluating operands twice and retaining caller chains on tail calls.
- **34–46 cover collections, globals and test operations.** `Iter`, its
  adapters and `fold` are library source over interface values, default
  members and patterns, so 39 to 41 wait for those steps. A suspended
  adapter holds its iterator state in the context. An instruction never
  transfers control, so a registry row that calls a callable back runs as
  frames of the dispatcher and not as one instruction. A module root is
  absent, initializing or ready within one execution. Publish a value only
  on successful return. Do not share roots across worlds or turn a rejected
  cycle into a lazy program. Keep harness test selection and assertion data
  out of the system launcher.
- **47–59 close host, guard and plan combinations.** Preserve the five
  transfers. Capture once at plan creation, allocate fresh invocation
  state per await, advance the resume point before a committed result can
  yield and release acquired leaves on every ending. No second broker or
  unchecked short path for a statically known host member.
- **64–67 and 60 close every exit clause above.** 64 builds the demo: in
  one two-module fixture pass a callback across the import edge to avoid a
  cycle. Use an optional grant, two awaits of one stored plan, a failing
  guard returning its consequence and a scoped file action. Freeze both
  present and refused optional worlds, predicted event order, origins,
  status and final file bytes before running. 65 mutates admission for
  every root. 66 tabulates each verifier guarantee against its generator
  use and a malformed program. 67 inventories every bridge unsafe site
  with caller, validated range, lifetime, aliasing and unwind assumptions
  and test. 60 runs the registered sweep and records both suites and
  per-column totals here.

### Harness roots and private observation

Accepted by the owner on 2026-12-19 (decisions O1 to O7 of the plan check),
built by [61](steps/61.md), [03](steps/03.md) and [62](steps/62.md). Names in
backticks that the code does not have yet are proposals.
The expectation shape of an `interpret` case whose value cannot be shown
(O8) is settled in chapter 07, [case operations and inputs](../../../spec/07-diagnostics-and-conformance.md#case-operations-and-inputs).

- **Three roots.** The entry of a binary, a checked expression, and the
  selected tests of a workspace. An expression root is the
  `CheckedProgram` of the function an `interpret` case names with `entry`
  ([75](steps/75.md)), never one chosen by position. It lowers and verifies as any program. Its result is
  no `ExitCode`, so Nexus hands the result cell to the caller of the root,
  and the entry keeps its own ending.
- **The object keeps its layout.** A harness root uses `VibraProgram` and
  `ABI_VERSION` unchanged. Its record field holds a private root record
  where an entry holds its launch record. The system archive therefore
  refuses it at the launch record fact, before startup, with code it
  already has. The harness archive reads the root from that record and
  never from an argument, the environment or its input.
- **One frame per process.** Standard output holds exactly one frame: a
  closed VIBON record on one line, with a private format tag and version,
  the root, the ending, the diagnostics by code, level and origin, the
  counters, the dispatches, and the payload. A reader refuses another
  version, an unknown field and a frame that does not end its line. The
  status of the process must be the one of the frame's ending.
- **A failure without a value is a complete frame.** An ending that
  returned has its payload and any other ending has none. A frame that
  breaks this, an absent or cut frame, a second frame and a passed
  deadline are failures of the harness, whatever the status, and are never
  compared with an expectation.
- **Values are rendered at the checked type.** A stored value carries its
  class and kind and no nominal identity. One walk of the store gives a
  structural tree: a scalar by class and bits, an object by kind, variant
  index and cells, text and bytes by content, a function, plan or
  grant by kind alone, and a type descriptor by its index into the
  program's type table. The runner converts the tree at the checked result
  type and writes `@value.v2` with the encoder the interpreter uses. A
  tree that does not fit its type is a failure of the harness, and so is a
  descriptor whose index the program does not hold. An interface value
  is an object of its own kind with two cells, the held value and the
  descriptor of its type: the runner resolves the descriptor in the
  program's type table and converts the held value at that type. Both the
  stepper and the process use this walk. Each later step adds its kind.
- **Private.** The frame and the root record are no schema of
  `vibra-schema`, no chapter of the specification, no line of the command
  inventory and no part of the manual. The writer is compiled only into
  the harness archive.
- **Inventory.** An `operation` row is supported once an executor runs the
  operation's root, as for `workspaceRun`, and names a control case of the
  slice. A case reports the forms and rows its own root reaches. A form
  that lowers only in part keeps a refused name of its own for the rest,
  with a row and its owning step.

### Inherited gap ownership

The four forms the lowering still refuses exist in constructed IR alone and
have no row ([82](evidence/82-residual-gaps.md)).
This map partitions the 335 inherited M1 rows after the [M4 rulings](../contracts.md#c2-continuations-and-release-lines). Use the live TSV for
status. A range owns the full family, including cases exposed by later
combinations. Keep narrower refusal checks until the last subform works.

| Kind | Count | Steps and selectors |
| --- | ---: | --- |
| form | 23 | 04, 07, 08 and 11 other literals (integers, floats, characters and atoms; a compound constant with its aggregate), 09–13 tuple, record, if, atom widening and fields, 15/16 product with invariant, 55 plan held in a product, 12/24/31/56 interface widening, its open held type and non-static calls, 18/63/19/21 match, other patterns and try, 25–29 function, closure, capture, value call and default, 35–38 dict, Str, Bytes and lookup, 51 unsupported host operation, the later of 41 and 48 unsupported intrinsic, 58 record entry |
| intrinsic | 240 | 04–08 numeric (209) and char (2), 34–41 list (6), dict (3), str (8) and bytes (6), 62 assert (3), 48 grant (3) |
| nativeRow | 38 | 08 numeric (20), 34–37 list (3), dict (1), str (8) and bytes (6) |
| hostOperation | 6 | 04 stdin text and bytes and random bytes, which a program can perform once a `U64` operand lowers; 47 and 50 keep their behavior. 48 metadata stat, 50 both clocks |
| coverage | 7 | 29/54 indirect, cross-module, closure and interface tail calls and widening, 12/44 interface round-trip and callable error |
| operation | 2 | 03 interpret and 62 workspaceTest, each with its first measured case |
| suite | 19 | Successors below |

A cell follows the predicate of `coverage/gaps.rs`, not the step that
finishes the family. A matched Windows cell of the parity inventory
conflicts with any gap its case uses, the operation included. A form row
is supported when its name is in the slice of the lowering. A `coverage`
row closes by naming its tests in the item's table, and a `suite` row by
naming its successor and leaving the file. The two residual registry
names leave the lowering's vocabulary with their last unsupported row.
A row that a step exposes joins the inventory with its owner: 62 adds the
six rows of the test-world registry, and 46 closes them.

Keep the 85 Windows capabilities already supported under regression.
M2 owns those on the other platforms plus the output path, non-tail
recursion and memory event. M3 alone owns the build command across targets.

### Inherited suite ownership

Use the [gap inventory](../../../../conformance/native-gaps.tsv) and
`coverage/gaps.rs` successor map. Steps 02, 61 and 03 take the world-path,
two-source and hand-built suites. Steps 04–08 take integer operations,
comparison, balance, checker refusals and both former trap tests. Steps
10 and 22 take branch selection and dead code. Steps 25–29 take closures,
function values, indirect order and depth. Step 54 takes all callee kinds.
Step 64 takes the three fixture/template suites with a current-language
1,000-round demo and a typed division variant. M2 takes the output path.
Retain the historical test keys for traceability. Never recreate an
obsolete source surface or a zero-divisor trap.

## Step table

Draft for `v0.0.3/m1`. [Session procedure](../handoff.md#start-a-session)
and [decision state](../contracts.md) apply. IDs are stable references:
a split keeps the ID of the row that carries the original gate and adds
IDs after the last one, since the design check accepts digits alone.
Use the first eligible row, including when its blockers have higher IDs.
The final row requires every branch of this graph.

| Step | Package | Guide | Blocked by | Status | PR and merge |
| --- | --- | --- | --- | --- | --- |
| 01 | prep | [Review M4 obligations](steps/01.md) | — | landed | [evidence](evidence/01-m4-obligations.md) |
| 02 | prep | [Bound process runs](steps/02.md) | — | landed | evidence in the step commit |
| 61 | X3-18 | [Expression root](steps/61.md) | 01 | landed | [evidence](evidence/61-expression-root.md) |
| 03 | X3-18 | [Scalar observation](steps/03.md) | 01, 02, 61 | landed | [evidence](evidence/03-scalar-observation.md) |
| 62 | X3-18 | [Test root](steps/62.md) | 03 | landed | [evidence](evidence/62-test-root.md) |
| 04 | X3-10 | [Integer primitives](steps/04.md) | 03 | landed | [evidence](evidence/04-integer-primitives.md) |
| 05 | X3-10 | [Checked arithmetic](steps/05.md) | 04, 72 | landed | [evidence](evidence/05-checked-arithmetic.md) |
| 06 | X3-10 | [Integer conversions](steps/06.md) | 05 | landed | [evidence](evidence/06-integer-conversions.md) |
| 07 | X3-10 | [Floating point](steps/07.md) | 04 | landed | [evidence](evidence/07-floating-point.md) |
| 08 | X3-10 | [Number and character conversion](steps/08.md) | 05, 07 | landed | [evidence](evidence/08-number-char-conversion.md) |
| 09 | X3-11 | [Products](steps/09.md) | 03 | landed | [evidence](evidence/09-products.md) |
| 10 | X3-11 | [Variants](steps/10.md) | 03 | landed | [evidence](evidence/10-variants.md) |
| 11 | X3-11 | [Wrappers](steps/11.md) | 03 | landed | [evidence](evidence/11-wrappers.md) |
| 12 | X3-11 | [Interface packing](steps/12.md) | 11, 68, 69, 70 | landed | [evidence](evidence/12-interface-packing.md) |
| 13 | X3-11 | [Projections](steps/13.md) | 09 | landed | [evidence](evidence/13-projections.md) |
| 14 | X3-11 | [Private representation](steps/14.md) | 13 | landed | [evidence](evidence/14-private-representation.md) |
| 15 | X3-11 | [Proved invariants](steps/15.md) | 09, 11 | landed | [evidence](evidence/15-proved-invariants.md) |
| 16 | X3-11 | [Fallible invariants](steps/16.md) | 09, 10, 11 | landed | [evidence](evidence/16-fallible.md) |
| 17 | X3-11 | [Ingress validation](steps/17.md) | 14, 15, 16 | landed | [evidence](evidence/17-ingress.md) |
| 18 | X3-12 | [Match](steps/18.md) | 09, 10 | landed | [evidence](evidence/18-match.md) |
| 63 | X3-12 | [Literal and list patterns](steps/63.md) | 18, 34 | landed | [evidence](evidence/63-literal-list-patterns.md) |
| 19 | X3-12 | [Destructuring](steps/19.md) | 13, 18 | landed | [evidence](evidence/19-destructuring.md) |
| 20 | X3-12 | [Fallback](steps/20.md) | 19 | landed | [evidence](evidence/20-fallback.md) |
| 21 | X3-12 | [Propagation](steps/21.md) | 10 | landed | [evidence](evidence/21-propagation.md) |
| 22 | X3-12 | [Divergence](steps/22.md) | 10, 21 | landed | [evidence](evidence/22-divergence.md) |
| 23 | X3-13 | [Descriptors](steps/23.md) | 03 | landed | [evidence](evidence/23-descriptors.md) |
| 68 | X3-13 | [Descriptor values](steps/68.md) | 09, 23 | landed | [evidence](evidence/68-descriptor-values.md) |
| 24 | X3-13 | [Generic activations](steps/24.md) | 68 | landed | [evidence](evidence/24-generic-activations.md) |
| 25 | X3-13 | [Captured values](steps/25.md) | 24 | landed | [evidence](evidence/25-captured-values.md) |
| 26 | X3-13 | [Generic callables](steps/26.md) | 25 | landed | [evidence](evidence/26-generic-callables.md) |
| 27 | X3-14 | [Labels and defaults](steps/27.md) | 03 | landed | [evidence](evidence/27-labels-defaults.md) |
| 28 | X3-14 | [Operand order](steps/28.md) | 25, 27 | landed | [evidence](evidence/28-operand-order.md) |
| 29 | X3-14 | [Callable header](steps/29.md) | 26, 28 | landed | [evidence](evidence/29-callable-header.md) |
| 30 | X3-15 | [Static members](steps/30.md) | 24 | landed | [evidence](evidence/30-static-members.md) |
| 31 | X3-15 | [Dynamic members](steps/31.md) | 12, 30 | landed | [evidence](evidence/31-dynamic-members.md) |
| 32 | X3-15 | [Destination dispatch](steps/32.md) | 06, 30 | landed | [evidence](evidence/32-destination-dispatch.md) |
| 33 | X3-15 | [Default members](steps/33.md) | 30 | landed | [evidence](evidence/33-default-members.md) |
| 34 | X3-16 | [Lists](steps/34.md) | 04 | landed | [evidence](evidence/34-lists.md) |
| 35 | X3-16 | [Dictionaries](steps/35.md) | 09, 34, 30 | landed | [evidence](evidence/35-dictionaries.md) |
| 36 | X3-16 | [Strings](steps/36.md) | 08, 34 | landed | [evidence](evidence/36-strings.md) |
| 37 | X3-16 | [Bytes](steps/37.md) | 34 | landed | [evidence](evidence/37-bytes.md) |
| 38 | X3-16 | [Lookup](steps/38.md) | 10, 35, 36, 37 | landed | [evidence](evidence/38-lookup.md) |
| 39 | X3-16 | [Iteration](steps/39.md) | 30, 38 | landed | [evidence](evidence/39-iteration.md) |
| 40 | X3-16 | [Adapters](steps/40.md) | 20, 25, 31, 33, 39 | landed | [evidence](evidence/40-adapters.md) |
| 41 | X3-16 | [Left fold](steps/41.md) | 18, 25, 33, 39 | landed | [evidence](evidence/41-left-fold.md) |
| 42 | X3-17 | [Lazy globals](steps/42.md) | 03 | landed | [evidence](evidence/42-lazy-globals.md) |
| 43 | X3-17 | [Indirect initialization](steps/43.md) | 25, 42 | landed | [evidence](evidence/43-indirect-initialization.md) |
| 44 | X3-18 | [Observation closure](steps/44.md) | 31, 35, 55, 71 | landed | [evidence](evidence/44-observation-closure.md) |
| 45 | X3-18 | [Assertions](steps/45.md) | 44, 62 | landed | [evidence](evidence/45-assertions.md) |
| 46 | X3-18 | [Test execution](steps/46.md) | 13, 27, 35, 62 | landed | [evidence](evidence/46-test-execution.md) |
| 47 | X3-19 | [Streams](steps/47.md) | 37 | landed | [evidence](evidence/47-streams.md) |
| 48 | X3-19 | [Directories](steps/48.md) | 13, 37 | landed | [evidence](evidence/48-directories.md) |
| 49 | X3-19 | [Environment](steps/49.md) | 34 | landed | [evidence](evidence/49-environment.md) |
| 50 | X3-19 | [Time and randomness](steps/50.md) | 04, 37 | landed | [evidence](evidence/50-time.md) |
| 51 | X3-19 | [Host failure matrix](steps/51.md) | 47, 48, 49, 50 | landed | [evidence](evidence/51-host-failures.md) |
| 52 | X3-28 | [Callable guards](steps/52.md) | 25, 31 | landed | [evidence](evidence/52-callable-guards.md) |
| 53 | X3-28 | [Conversion and proof](steps/53.md) | 52 | landed | [evidence](evidence/53-conversion-proof.md) |
| 54 | X3-28 | [Tail matrix](steps/54.md) | 20, 22, 29, 31, 38, 53, 56 | landed | [evidence](evidence/54-tail-matrix.md) |
| 55 | X3-29 | [Stored plans](steps/55.md) | 09, 25 | landed | [evidence](evidence/55-stored-plans.md) |
| 56 | X3-29 | [Interface plans](steps/56.md) | 31, 55 | landed | [evidence](evidence/56-interface-plans.md) |
| 57 | X3-29 | [Invocation guards](steps/57.md) | 53, 55 | landed | [evidence](evidence/57-invocation-guards.md) |
| 58 | X3-29 | [Grant shapes](steps/58.md) | 13 | landed | [evidence](evidence/58-grant-shapes.md) |
| 59 | X3-29 | [Startup matrix](steps/59.md) | 51, 58 | landed | [evidence](evidence/59-startup.md) |
| 64 | exit | [Demo fixture](steps/64.md) | 54, 57, 59 | landed | [evidence](evidence/64-demo-fixture.md) |
| 65 | exit | [Admission rejections](steps/65.md) | 46, 59 | landed | [matrix and finding](admission.md) |
| 66 | exit | [Verifier audit](steps/66.md) | 17, 32, 33, 40, 41, 43, 45, 46, 54, 57, 59, 63 | landed | [evidence](verifier-audit.md) |
| 67 | exit | [Bridge audit](steps/67.md) | 17, 32, 33, 40, 41, 43, 45, 46, 54, 57, 59, 63 | landed | [audit](bridge-audit.md) · [verification](evidence/67.md) |
| 69 | X3-13 | [Descriptor rulings](steps/69.md) | 01 | landed | [evidence](evidence/runs/69/summary.txt) |
| 70 | X3-13 | [Depth closure](steps/70.md) | 69 | landed | [evidence](evidence/runs/70/summary.txt) |
| 71 | X3-18 | [Unshowable expectation](steps/71.md) | 01 | landed | [evidence](evidence/runs/71/summary.txt) |
| 72 | X3-18 | [Interpret endings](steps/72.md) | 03, 71 | landed | [evidence](evidence/runs/72/summary.txt) |
| 73 | X3-18 | [Reduction limits](steps/73.md) | 05, 19, 46, 48 | landed | [evidence](evidence/73-reduction-limits.md) |
| 74 | X3-11 | [Product proofs by branch](steps/74.md) | 15 | landed | [evidence](evidence/74-product-proofs.md) |
| 75 | X3-18 | [Named interpret root](steps/75.md) | 72 | landed | evidence in the step commit |
| 76 | X3-15 | [Structural rows](steps/76.md) | 31, 56 | landed | [evidence](evidence/76-structural-rows.md) |
| 77 | tooling | [Corpus cache](steps/77.md) | — | landed | [evidence](evidence/77-corpus-cache.md) |
| 78 | X3-18 | [Admission before input](steps/78.md) | 65 | landed | [evidence](evidence/78-admission-before-input.md) |
| 79 | exit | [Frame bounds on borrowed lists](steps/79.md) | 66 | landed | [evidence](evidence/79-frame-bounds.md) |
| 80 | exit | [Assertions as values](steps/80.md) | 66 | landed | [evidence](evidence/80-assertion-values.md) |
| 81 | exit | [Constant constructions of library types](steps/81.md) | 66 | landed | [evidence](evidence/81-constants.md) |
| 82 | exit | [Residual gaps](steps/82.md) | 66 | landed | [evidence](evidence/82-residual-gaps.md) |
| 60 | exit | [Windows qualification](steps/60.md) | 64, 65, 66, 67, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82 | landed | [exit record](exit.md) |
