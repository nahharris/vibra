# When is it safe to reuse a check?

Status: unscheduled research, non-normative

Change `h` from returning `1i32` to returning `2i32`. Only `g` calls `h`,
and only `f` calls `g`. No signature changes. Can a query about `f` give
its old answer?

It depends on the question. The result type is still `I32`. The witness of
`f` has changed. For a skill, the useful instruction is “When reviewing a
body edit, check the callers' witnesses even if their claims stayed put.”

## What is already known

[Chapter 05](../../../spec/05-tooling.md#one-workspace-engine) permits a
disposable cache. Files remain authoritative. [M3](../../v0.0.2/m3/README.md)
is planned on [main at 1e27358][main]. The [open M3 draft][m3] at
`c7b928f` records [no cache][timing]. In a successful capture of both
trees, an edit preview [collects facts twice][both], once before and once
after. [Each collection][facts] checks the snapshot, resolves names for
identity and computes identities. That gives us a place to measure reuse
within one command, even if every CLI invocation starts a fresh process.

The draft's [slow checks][timing] give 7.2 seconds for a release build
querying a 10,000-declaration index on Windows. The debug run emitted
15,250,031 bytes. The facts-cost test compares recording facts with
leaving them out.
Neither measurement isolates repeated checking on a local edit. There is
no case here yet for keeping a cache between commands.

[Blue sky](../blue-sky/spec/07-compiler.md#incrementality) stops propagation
at an unchanged claim. In that design [dependents name claims](../blue-sky/spec/01-programs.md).
In M3 a [witness pins the witnesses of its dependencies][identity], with
a recursive group hashed together. The [existing transitive case][case]
already checks that all three witnesses change. The extra test is whether
the same observations survive **different histories of reuse**, including
a failed edit and an undo. It needs no [native executor](../../v0.0.2/m4/README.md).

## What counts as the same answer?

Hammer and colleagues, [*Incremental Computation with Names*][names]
(abstract and §4, [alphaXiv][names-index]), describe from-scratch
consistency as producing “the same answer as simply re-running the
computation.” Their theorem concerns their calculus. For Vibra, fix the
captured inputs, toolchain, policy, request and limits. Compare every
observable part of the answer with a fresh run of the same workspace
engine. For a preview, fix **both** the starting tree and the operations.
Two different edits ending in identical files need not have identical plans.

Mokhov, Mitchell and Peyton Jones, [*Build Systems à la Carte*][build]
(§2.3), explain early cutoff when “the result is unchanged from the
previous build”. Apply that test to the specific fact being reused. A
consumer of the type alone might stop at `g`. A consumer of the witness
cannot. Even equal witnesses do not locate a diagnostic after a comment
moves its source span.

Zwaan, van Antwerpen and Visser, [*Incremental Type-Checking for Free*][scope]
(abstract), use “name resolution queries in scope graphs” to discover
dependencies. One useful test follows without adopting their machinery.
A failed lookup also has an answer. Adding a missing declaration can
change it while the file containing the use stays byte-for-byte the same.

## Measure one preview first

Use the draft's [three-function library][tree] as a correctness control.
With a CLI built from that draft, try these reads in its `tree` directory.

```sh
vibra --format json query @app.main.f --include signature
vibra --format json edit replace @app.main.h.do '"return 2i32"'
vibra --format json query @workspace --include index
```

The preview should show changes to the witnesses of `h`, `g` and `f`.
The last query still sees the original files. Repeat it in the
[variant][variant] to see the new witnesses. A preview that leaks the
staged answer into the next read is wrong even if the edit itself checked.

For a cost decision, also take a representative multi-module library and
record its revision, size and fan-out. In a release build, time a local
query and a one-body preview separately, then use a guard edit and a
whole index as controls. Report host, output bytes, peak memory and the
median and range of ten fresh-process runs per operation. Separate capture,
parse, resolution, checking and fact recording, identity, and rendering.
Count repeated work on unchanged inputs within each preview. Time the
unmodified command as a control for profiling overhead.

If rendering or capture dominates, work on that cost first. If recording
unused facts dominates, compare the draft's suggestion of lazy recording.
Only try reuse if the same avoidable work is the largest cost of a typical
local preview in two independent runs of the series. Try one in-memory
result for the duration of the preview, recording exactly which inputs
it read. For example, if parsing dominates, try reusing the tree of one
untouched module with the same source identity, bytes, grammar and limits.
Discard it on any uncertain dependency. Retake the snapshot normally and
never reuse a write decision or an approval.

## Look for stale answers

Run each history once with full recomputation, once with reuse inside
each preview and once evicting the candidate result before its next use.
Preview each transition, then supply the next tree as a fresh fixture.
For a trial that later keeps state across requests, also reach the same
tree directly and through an undo. Hold the toolchain and limits fixed.
Use a separate project with a current approval for the last row.

| History | First stale answer to look for |
| --- | --- |
| Preview the body change, discard it, preview it again | A missing transitive witness change or a staged witness in the base query |
| Remove `h`, read the index, restore `h`, then read it again | A witness retained through an unresolved name, or a missing witness after the repair |
| Make `h` call `g`, then restore its constant body | A recursive group that fails to form or split, leaving the wrong witness at `f` |
| Move a failing call down one line with a comment | A diagnostic, related span or proposed edit at the old byte offset |
| Strengthen a guard used by an untouched caller, then undo | An old discharge, a stale counterexample or a diagnostic left behind |
| Change a pinned test, then restore its bytes | An approval still current after the change, or still stale after restoration |

Compare each step, including the broken intermediate tree. Compare exit
status and the entire decoded machine answer, including revisions,
availability, ordered diagnostics, obligations, claims, witnesses, approval
causes, limits and plan contents. Check that reads and previews leave the
tree untouched. Repeat at a limit boundary so reuse cannot turn an
incomplete result into a pass. Deliberately stop witness propagation at
`g` once. If the comparison misses it, fix the test before trusting a hit.

One discrepancy rules out that reuse rule. With exact agreement, keep it
only if the local preview improves beyond the run-to-run spread in both
series, without a comparable regression on cold reads or in peak memory.
Otherwise keep full recomputation. These are proposed trials. The timings
above are M3's, and no incremental checker has been measured here.

[main]: https://github.com/nahharris/vibra/blob/1e27358ebbce4b520ddeb28ce93989a9e2709af4/docs/roadmap/README.md
[m3]: https://github.com/nahharris/vibra/pull/423
[timing]: https://github.com/nahharris/vibra/blob/c7b928f8c059e2ec1a66b3a3c0f0f7a9d514b3f1/docs/roadmap/v0.0.2/m3/exit.md#L543-L563
[both]: https://github.com/nahharris/vibra/blob/c7b928f8c059e2ec1a66b3a3c0f0f7a9d514b3f1/crates/vibra-workspace/src/edit/operations.rs#L1745-L1775
[facts]: https://github.com/nahharris/vibra/blob/c7b928f8c059e2ec1a66b3a3c0f0f7a9d514b3f1/crates/vibra-workspace/src/edit/operations.rs#L1269-L1288
[identity]: https://github.com/nahharris/vibra/blob/c7b928f8c059e2ec1a66b3a3c0f0f7a9d514b3f1/docs/spec/05-tooling.md#L795-L821
[case]: https://github.com/nahharris/vibra/blob/c7b928f8c059e2ec1a66b3a3c0f0f7a9d514b3f1/crates/vibra-workspace/tests/it/witness.rs#L383-L389
[tree]: https://github.com/nahharris/vibra/tree/c7b928f8c059e2ec1a66b3a3c0f0f7a9d514b3f1/conformance/cases/TOOL/V2-TOOL-witness-transitive/tree
[variant]: https://github.com/nahharris/vibra/tree/c7b928f8c059e2ec1a66b3a3c0f0f7a9d514b3f1/conformance/cases/TOOL/V2-TOOL-witness-transitive/variant
[names]: https://arxiv.org/pdf/1503.07792
[names-index]: https://www.alphaxiv.org/abs/1503.07792
[build]: https://www.microsoft.com/en-us/research/wp-content/uploads/2018/03/build-systems.pdf#page=5
[scope]: https://doi.org/10.1145/3563303
