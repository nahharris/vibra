# M1 step guides

Each numbered row is a guide together with its section's reading and
entry points, the [common tasks and matrix](../handoff.md#one-vertical-change),
[commands and evidence](../handoff.md#verification-and-handback) and the
[X3 tests](../../nexus/plan-v0.0.3.md) named by the [tracker](README.md#step-table).
Read [contract dependencies](../contracts.md) first. Work in table order.
Apply only the layers touched by the row. Keep all earlier probes green.

## Foundation

Read 07 Differential execution, Required coverage / 06 Native execution.

Start at conformance/parity.rs, differential.rs, tests/it/coverage/gaps.rs and nexus-bridge/harness.rs.

| Step | Change in order | Required probes |
| --- | --- | --- |
| 01 **Review M4 obligations** | Spec prerequisite. Resolve C2 and audit C1 against current main. Register the inherited gap and parity counts. | Mutate an owner, omit an executable case and distinguish reboxing from an ordinary drop. |
| 02 **Bound process runs** | Infrastructure. Put a configurable test deadline around spawn, concurrent stream drains, termination and reap. Reject incomplete observation frames. | Hang, flood stderr, truncate output, then run a healthy child. Timeout fails the harness even if the child wrote a plausible result. |
| 03 **Scalar observation** | Extend interpret through the harness with a typed scalar root and origin. Compare decoded values from both sources and structured failures. | Empty unit, Bool, invalid tag, truncated payload, injected trap. Restore the two-source and linked hand-built program suites. |

## Integers and text

Read 06 Compiler intrinsic registry, Native implementations, Canonical value encoding / 02 Conversion.

Start at ir/external/compiler.rs, native/number.rs, nexus/arith.rs and nexus/intrinsic.rs.

| Step | Change in order | Required probes |
| --- | --- | --- |
| 04 **Integer primitives** | Admit all signed and unsigned literal widths, comparisons, saturating arithmetic and shifts. Dispatch by checked width. | Min, max, overshift and equal operands. Cover every width and reject a missing operation. |
| 05 **Checked arithmetic** | Construct typed success and error carriers for checked arithmetic, shifts, division and remainder. Guard exceptional operands before machine division. | Zero divisor and signed minimum with minus one. Replace obsolete trap suites with typed outcomes and check origin on a separate injected defect. |
| 06 **Integer conversions** | Lower resolved From and TryFrom selections over the width matrix. Preserve the destination type. | Widen, narrow at both bounds and convert a negative to unsigned. Compare all integer operation vectors. |
| 07 **Floating point** | Implement both float widths and total comparison. Canonicalize at observation per 06. | Signed zeros, infinities, NaNs and a round-trip through an aggregate once available. |
| 08 **Number and character conversion** | Use shared number routines for parse and rendering. Validate character conversion and register native rows separately. | Invalid spelling, out-of-range scalar, surrogate, largest valid value and round-trip vectors. |

## Values and branches

Read 02 Declared types, Widening, Control flow and failure / 01 Patterns / 06 Evaluation.

Start at lower/layout.rs, lower/emit.rs, nexus/store.rs and conformance/observation.rs.

| Step | Change in order | Required probes |
| --- | --- | --- |
| 09 **Products** | Build tuples and records in written evaluation order. Store by checked slot and extend observation recursively. | Reordered fields with distinct effects, nested values, missing field and duplicate slot. |
| 10 **Variants** | Carry declaration and case identity through constructors and Bool branches. Lower if with one selected arm. | Same-shaped distinct cases, inactive failing arm and an invalid tag. Cover dead code without executing it. |
| 11 **Wrappers** | Keep the checked wrapper identity across construction, atom widening and encoding. | Equal payloads under distinct wrappers, invalid widening and nested wrappers. |
| 12 **Interface packing** | Pack the held value with concrete type and checked selection evidence. Reserve dynamic calls for X3-15. | Round-trip a simple held value, reject a forged pairing and retain the pending-widening continuation. |
| 13 **Projections** | Lower field reads with explicit ownership of the projected child. | Read after dropping parent, alias twice, reject invalid index. |
| 14 **Private representation** | Keep private construction and projection confined to checked access paths. | Public constructor used across modules, rejected external field access and valid adjacent declaration. |
| 15 **Proved invariants** | Erase proved bare where checks while preserving operand evaluation. | Proved and unproved pair, one operand effect and no residual predicate instruction. |
| 16 **Fallible invariants** | Execute where with else once and return the specified constant error on failure. | Boundary on both sides, no payload escape and no trap. |
| 17 **Ingress validation** | Enumerate other construction paths from the checker. Route rebuilds and externally supplied values through their specified validation. | Pattern rebuild, malformed host value and valid following ingress. Distinguish invalid host data from source failure. |
| 18 **Match** | Evaluate subject once, branch in source order and release failed bindings. Include exact list length and constant patterns. | Overlapping arms, short and long list, nested failed match and non-exhaustive source. |
| 19 **Destructuring** | Bind let and parameter patterns using checked projections. | Nested product, discarded child and rejected refutable parameter. |
| 20 **Fallback** | Commit let-else bindings only on success. Preserve early return in fallback. | Both branches, failure after partial binding and illegal binding escape. |
| 21 **Propagation** | Lower try using its checked carrier and expected result. Preserve the continuation inspecting the call. | Success, early error with no later effect and incompatible carrier. |
| 22 **Divergence** | Represent Never paths without a fabricated result slot. Validate reachable joins. | One returning arm, both arms exiting and a read after an unreachable definition. |

## Types and calls

Read 02 Generics, Functions as values, Application, Interfaces / 06 Generic instantiation, Tail calls.

Start at lower/layout.rs, exec/verify.rs, nexus/context.rs and codegen/function.rs.

| Step | Change in order | Required probes |
| --- | --- | --- |
| 23 **Descriptors** | Intern closed type descriptions per program. Pass descriptor references through a concrete typed construction. | Repeated type shares identity, distinct instantiations differ, reject cyclic or out-of-range descriptor data. |
| 24 **Generic activations** | Pass the checked substitution to generic functions and instantiated types. Replace it on tail transfer. | Nested generic container, two calls at different types and missing evidence. |
| 25 **Captured values** | Lower function values, indirect calls and closures using retained captures and creator type arguments. | Module function as value, capture surviving creator, callee evaluated once and invalid capture slot. |
| 26 **Generic callables** | Instantiate anonymous callables under creator and call substitutions separately. | Shadowed type parameters, two uses and an unbound type argument. |
| 27 **Labels and defaults** | Bind explicit operands to checked parameters and evaluate omitted defaults in the specified environment. | Omitted versus supplied argument, unknown label and a failing default bypassed when supplied. |
| 28 **Operand order** | Stage operands in written order before slot permutation. Include defaults and an indirect callee in the trace. | Distinct host events, early return suppressing later operands and duplicate label. |
| 29 **Callable header** | Complete value-call metadata and transfer owned captures, arguments and evidence on replacement. | Indirect cross-module recursion through a callback at 10k and 100k, malformed header and constant peak activations. |
| 30 **Static members** | Resolve selected members from closed substitutions including associated choices. | Two implementations with different choices and missing implementation evidence. |
| 31 **Dynamic members** | Dispatch on the held implementation, rebox Self results and separate grant from package receivers. | Same interface with both receivers, forbidden Self position and a non-tail rebox. |
| 32 **Destination dispatch** | Select conversion implementation from the instantiated destination. | One source to two destinations, wrong witness and typed conversion failure. |
| 33 **Default members** | Run defaults under the selected implementation and propagate associated choices. | Default versus override, nested selection and missing required member. |

## Containers

Read 02 Dict keys, equality, and order, Iteration / 06 Native implementations, Value arena.

Start at native/arena.rs, native/utf8.rs, ir/external/native.rs and nexus/store.rs.

| Step | Change in order | Required probes |
| --- | --- | --- |
| 34 **Lists** | Implement list operations and retained slices with recursive observation. | Empty, boundary slice, alias after release and concatenated lists. |
| 35 **Dictionaries** | Build and enumerate by specified key order with the later duplicate winning. | Unsorted duplicate keys with observable operand order, empty and invalid key. |
| 36 **Strings** | Complete Str construction, character operations, UTF-8 conversion and slicing. | Multibyte boundary, invalid UTF-8, empty string and shared source lifetime. |
| 37 **Bytes** | Complete byte construction, conversion, comparison, concatenation and slices. | Embedded zero, empty slice, invalid bounds and bytes above 127. |
| 38 **Lookup** | Lower collection lookup to the checked Option carrier. | Present first and last, absent key and out-of-range index. |
| 39 **Iteration** | Implement next over each specified source with explicit successor state. | Empty, singleton, exhausted and independent consumers of the same value. |
| 40 **Adapters** | Represent lazy adapter state in owned values. Resume callbacks through dispatcher frames. | Unused adapter has no callback, short consumer and callback failure. |
| 41 **Left fold** | Drive callbacks strictly left to right through resumable state. Compare accelerated and body paths. | Non-associative reducer, empty seed, large input and failure midway. |

## Globals and tests

Read 06 Evaluation, Test assertions, Canonical value encoding / 04 Tests.

Start at nexus/context.rs, nexus-bridge/harness.rs, workspace/test_runner.rs and conformance/workspace_test.rs.

| Step | Change in order | Required probes |
| --- | --- | --- |
| 42 **Lazy globals** | Memoize pure module values per run through Global. Preserve forward references across modules. | Unused initializer, repeated reads through two modules and rejected cycle. |
| 43 **Indirect initialization** | Reach a global through a callable and account for its retained root separately. | Two reads initialize once, fresh run starts empty, retained size matches measured storage. |
| 44 **Observation closure** | Complete recursive canonical observation including dynamic held types. Reject hidden authority without serialization. | Callable, plan and grant nested under interfaces and collections give the specified observation failure. |
| 45 **Assertions** | Implement the three assertion intrinsics with typed operand evidence and source spans. | Passing and failing true, false and equal, unobservable operand and next test unaffected. |
| 46 **Test execution** | Lower selected test bodies into a harness-only table. Prepare a fresh TestWorld and compare workspaceTest documents. | Mixed outcomes, fixture conflict, missing selection, isolation and no test hook in system archive. |

## Host boundary

Read 03 Standard operation inventory, Scope policies, Delivery and typed outcomes / 06 Host calls, Audit trace.

Start at host/broker.rs, host/policy.rs, host/test_world.rs, nexus/reply.rs and nexus-bridge/owned.rs.

| Step | Change in order | Required probes |
| --- | --- | --- |
| 47 **Streams** | Exercise text and byte operations for all three streams through the broker. | Empty input, invalid text, exact binary output, partial failure and one submission per operation. |
| 48 **Directories** | Complete read, list, write and stat paths, name validation and grant narrowing with shared limits. | Escape, denied write, exhausted child budget, metadata failure and unchanged outside tree. |
| 49 **Environment** | Read variables and arguments under their selected grants. | Missing versus empty, restricted set, empty argument and preserved order. |
| 50 **Time and randomness** | Complete both clocks and random bytes under deterministic worlds. | Zero and excessive request, scripted readings and exhausted fixture. |
| 51 **Host failure matrix** | Enumerate all 17 registry rows, four shared failures and operand bound. Check before dispatch and after resume. | Bound and bound plus one, malformed reply, unknown outcome without retry and quota one. |

## Guards and plans

Read 02 Guards / 03 Cold plans and performed rows / 04 Startup order / 06 Callable contract execution, Tail calls.

Start at lower/emit.rs, nexus/context.rs, host/startup.rs, host/launch_data.rs and nexus-bridge/launcher.rs.

| Step | Change in order | Required probes |
| --- | --- | --- |
| 52 **Callable guards** | Attach entry and exit checks to anonymous and member callables. | Fail each guard, test an override and retain the consequence origin. |
| 53 **Conversion and proof** | Preserve checks through callable conversion and erase only discharged guards without changing the type. | Converted failure, proved else branch, unproved bare guard and same callable type. |
| 54 **Tail matrix** | Cover every row of 06 including callback, field, collection and interface callees. Apply C2. | Equal peak at 10k and 100k when eligible. Pending checks, widening and reviewed cleanup retain work. |
| 55 **Stored plans** | Keep evaluated operands and captures in reusable plans across records, closures and returns. | Build without performing, drop unused, await twice and inspect invocation ordinals. |
| 56 **Interface plans** | Store selection and performed row for grant and package receivers. Rebox results after await when required. | Both receiver kinds, row mismatch and pending rebox inhibiting replacement. |
| 57 **Invocation guards** | Apply requires with else per await, preserving invocation-local state. | Repeated failed and successful invocations with exact consequence and no blocked body action. |
| 58 **Grant shapes** | Map record and tuple entry leaves through checked names to binding recipes. | Nested required and optional leaves, absent optional and malformed leaf mapping. |
| 59 **Startup matrix** | Cover every provider and resource selector, startup-only symbols and reverse release. | Mid-acquisition failure, failed release under C2, no entry on required failure and no repeated dispatch. |

## Exit

Read 06 Native execution / 07 Differential execution, Required implementation suites.

Start at nexus-bridge/admission.rs, codegen/descriptor.rs, conformance/differential.rs and tests/it/coverage/gaps.rs.

| Step | Change in order | Required probes |
| --- | --- | --- |
| 60 **Windows qualification** | Evidence. Run the combined demo, all executable rows and admission mutations. Publish both audits and inventories. | Zero pending stepper or Windows, zero M1 gaps, stale ABI, symbol, registry, policy and invalid IR refused before action. |
