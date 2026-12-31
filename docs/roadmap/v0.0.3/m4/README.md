# M4 · Final Vibra and VIBON syntax pass

**Design approved.** The owner requested this release gate on 2026-12-29.
The [draft](surface.md) reflects [two owner rounds](../contracts.md#syntax-review)
and the [keyword decisions](../contracts.md#keyword-decisions). See the
[initial study](study/README.md), [keyword and enum results](keywords/README.md),
[type assignment study](type-slots/README.md), [enum proposal](enums.md),
[44-session composition study](composition/README.md)
and [final decisions](../contracts.md#final-syntax-decisions).
The compiler, tooling and data migration are integrated locally. See the [focused checks](data-checks.md).
The owner directed local implementation to proceed during M3 qualification.
Keep the M3 audit and final M4 qualification as release gates.

## Baseline

At `c40049505` the [charter](../../../spec/00-charter.md#commitments)
commits to bracket roles, immutable bindings and a single data subset.
[Source grammar](../../../spec/01-source-language.md#grammar) and
[data grammar](../../../spec/04-programs-and-packages.md#vibon-data-documents)
define the current forms. The [expression view](../../../../crates/vibra-syntax/src/source/expr.rs)
represents postfix chains. [Host tests](../../../../crates/vibra-syntax/tests/it)
and an [indirect call case](../../../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-indirect-default/main.vib)
show what a change must preserve. The tracked conformance tree contains
3,268 .vib and 2,703 .vibon files at this base. These are file counts,
including negative cases, not tests passed or counts requiring edits.
[M2](../m2/exit.md) and [M3](../m3/README.md) measured earlier inputs.

## Semantic checks

The [example project](examples/project.vibon) pairs the [draft](surface.md)
and [enum proposal](enums.md) with runnable examples in the active syntax.
From the repository root, build the CLI and run the seven [tests](examples/tests/examples.vib).

```powershell
cargo build --locked -p vibra-cli
target/debug/vibra --workspace docs/roadmap/v0.0.3/m4/examples check
target/debug/vibra --workspace docs/roadmap/v0.0.3/m4/examples test
```

On 2026-12-29 the Windows build passed the project check and all seven
tests. They cover default arguments, absence, nested `try await`, selection
between two functions, a bodyless interface member with an associated
return type, a generic invariant, patterns, collection
types, and stream success and failure using `TestWorld`. The library exports
[adjust](examples/src/draft/math.vib) so tests also check its default
through an import. The type assignment test checks the nominal Score wrapper,
Pair construction, a bound with a fixed associated choice and an interface value.

In disposable copies, zero count failed with `@contract.refuted` and a
single Option layer in `unwrap` failed with `@type.mismatch`. Removing
the numeric suffix from `let when = 1i32` or substituting
`(Option.none)`, `[]` or `[=]` gave `@type.ambiguousInference`.
Repeating the scale label gave `@type.argumentMismatch` and omitting
the none arm gave `@pattern.nonExhaustive`. Substituting a bare I32 for
Score gave `@type.argumentMismatch`. Supplying a list of I32 for an iterator
with Item fixed to U8 gave `@type.mismatch`. Passing that interface value
itself as the generic receiver gave `@type.unsatisfiedBound`. The positive
case uses `Iter.next` on the interface value and passes a list to `readFirst`.
The same test selects two Encoding implementations on Wire via typed
method arguments. U8 selects 8 and U16 selects 16. This checks the
[implementation keys](surface.md#associated-constant-lookup). In disposable
copies, changing the second sample from `0u16` to `0u8` returned `8u64`
and failed the `16u64` assertion. Using `0u32` gave `@type.unsatisfiedBound`.

These tests exercise the intended computations. They use a nested `if`
for `elseif`, an explicit condition inside a successful pattern for
`when`, and named cases with labelled payloads for the proposed sums.
They cannot establish the proposed grammar, associated constants, repeated
preconditions, guard coverage, anonymous type identity or new VIBON bytes.
The [composition replay](composition/README.md) now checks the actual
forms directly. The [held-out pilot](heldout/README.md) records fresh first
responses and repairs.

## Step table

The owner approved all six steps and their test boundaries on 2026-12-29.
Use one standing draft PR from `v0.0.3/m4` into `main`. Integrate steps
locally and batch pushes. The [handoff](../handoff.md#resume-design) gives checks and base.
M3 qualification remains a release prerequisite.

| Step | Package | Guide | Blocked by | Status | PR and merge |
| --- | --- | --- | --- | --- | --- |
| 01 | Syntax | [Freeze the grammar and independent examples](steps/01.md) | — | in progress | [Local checks](data-checks.md) |
| 02 | Data | [Round-trip source data and VIBON](steps/02.md) | 01 | in progress | [Local checks](data-checks.md) |
| 03 | Calls | [Apply values and types in one direction](steps/03.md) | 02 | in progress | [Local checks](data-checks.md) |
| 04 | Forms | [Bind and branch with typed closers](steps/04.md) | 03 | in progress | [Local checks](data-checks.md) |
| 05 | Agents | [Teach and repair unseen programs](steps/05.md) | 04 | in progress | [Pilot](heldout/README.md) |
| 06 | Release | [Qualify the final syntax on three hosts](steps/06.md) | 05 | in progress | [Host gaps](data-checks.md#integrated-windows-checks) |

02 needs byte and schema vectors. 03 needs the value-pair rule for labelled
arguments and patterns. 04 needs callable and constructor trees. 05 needs
the whole grammar for independent edits. 06 qualifies the exact material
that 05 taught. Keep each accepted subset coherent on the milestone branch.
Change each spelling once across its readers and writers. If a new binder
or closure cannot be staged without a second grammar, combine the affected
cutover in the plan before starting. No compatibility bridge.

## Approved test boundaries

| Caller and existing boundary | Observation | Private work and lower-level check |
| --- | --- | --- |
| Compiler and editor → syntax and formatter | Text and selected grammar yield one tree, origins, formatted text or stable errors. | Keep token lookahead and recovery private. Test a missing closer directly because a recovered node can be invisible to run. |
| Project, snapshot and build loaders → data reader and canonical writer | Schema plus bytes yield one value and stable canonical bytes or a located rejection. | Check decoded duplicate keys, opaque sorting and omitted defaults with independent byte vectors. A successful build cannot detect a second spelling. |
| CLI and agent adapters → workspace | A revision-bound edit yields fresh diagnostics and either an atomic change or refusal. | Keep tree paths and caches private. Reuse public check, context and edit commands. Test stale revisions and changed origins. |
| Corpus runner → interpreter, stepper and native process | One checked fixture has the specified value, failure, operation order and origins across quotas. | Keep executor state private. Compare with independent expectations because all three consume shared syntax. |

## Exit evidence

1. Resolve every S decision, including subdecisions, with source and status.
   Publish an accepted disposition
   for every surface row, including retained exclusions. All affected
   active chapters agree. Preserve the [manual map](../../../manual/features.md)
   and executable examples in each behavior change.
2. Check both suites, independent data bytes, formatter idempotence,
   schema and diagnostic spans, transactional edits, clean installs and
   release-program repair. Reject obsolete spellings where they are no
   longer valid. Demonstrate the intended tree for overlaps.
3. Publish held-out model prompts, first attempts, missing trials, scoring
   and limitations. A claim of improved agent success needs a predeclared
   comparison. A tie requires explicit design rationale.
4. Re-run [release qualification](../README.md#release-gate) on final inputs
   across all three hosts. No pending, unknown or unavailable evidence.
   Owner review and a passing design checker alone cannot close this gate.
