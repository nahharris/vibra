# Step 40 — Adapters

Spec sections: 02 Iteration; 06 Character, sequence and dictionary operations
(Iteration), Tail calls, Value arena. Quotas: unbounded and one on every
stepper and native run.

## What runs

`map`, `filter`, `skip` and `take` are default members of `Iter`, and their
adapters are library records with an `impl Iter`. Steps 31, 33 and 39 lower
them, so this step changes no compiler, runtime or library source, and adds no
row, routine, status or diagnostic. It proves that they are lazy.

A pure program cannot count its own calls. The stepper tests record each
function entered. A source enters `pull` once for each call of its `next`,
the exhausted one included, and each callback is a function of its own. The
expected sequences are derived by hand from the bodies in 02.

## Checks

`vibra-lower` `adapters.rs`, on the interpreter and on the stepper at both
quotas, with the storage left live compared after each run:

| Claim | Observed entries |
| --- | --- |
| One result of filter over map over skip on an endless source | two pulls, one map and one filter call, then one of each |
| The next result, from the remainder | continues; no rejected item is entered again |
| Four adapters built and never pulled | none |
| `take` of zero, also over a filter that accepts nothing | none |
| `collect` of `take` of two | two pulls, two callbacks, no third pull |
| A source that ends first | one last pull, no callback |
| Two consumers of one adapter | each makes its own pulls |
| Captures and source after their creator returned | right values, nothing left live |

Three more run on the stepper alone, because the interpreter has no quota:

- At a quota of one the run yields on the callback's own frame in each of
  three calls. No pull or callback is entered again.
- Memory runs out inside the first callback. No later pull happens, and the
  root releases the chain.
- A trap put in place of the second callback ends the chain. Source has no
  `fn` that can trap, so the test injects it.

`vibra-build` `adapters.rs`, in linked processes at both quotas: the endless
source with an unused filter, a `take` of zero, a short consumer, a split and a
capture; `filter` and `skip` passing over 1,000 and 10,000 items with the same
peak of frames and of live storage; and exhaustion inside a callback, with a
control that has no limit. Nothing stays live but what a run retains.

**Negative control.** With `Iter.map` and the `next` of `take` made to pull
early in the library, and its digest updated, `take_zero_never_touches_its_source`,
`an_unused_adapter_enters_nothing` and `a_stopped_consumer_pulls_no_more` fail
on their pull counts. The library was restored.

New corpus cases, written from 02: `V2-TYPE-INTERFACE-iter-take-zero`,
`-iter-adapter-unused`, `-iter-adapter-captures` and `-iter-adapter-past-end`.
The formatter gives the same text twice for each.

## Inventory

The five cases of the guide were already `matched`, moved by step 39 when their
library source first lowered. They were run again here. The four new cases are
`matched` on the stepper and Windows. No gap row closes. `CallTarget::Value`,
`Expr::Closure`, `Expr::WidenToInterface` and `Expr::LetElse` stay supported on
Windows, and `non-static contract call` keeps its residual refusals; no adapter
chain meets one.

Four cells stay pending: `V2-SRC-CALLS-default-dict`,
`V2-TYPE-CONVERT-dict-from-list`, `V2-TYPE-CONVERT-dict-from-list-duplicate`
and `V2-TYPE-GENERIC-dict-bounded-key`.

## Verification

Final code and cases at 74e702f0. Only this page, its logs and the step row
come after it. It holds the one merge of `origin/v0.0.3/m1`, at be2b5b9d (steps
51 and 73). The branch started from step 39 before it landed, so the merge sets
the ABI of its rows to 27. Windows x86_64-pc-windows-msvc. Archives:

- System B2C31AB07120F0BE665830F1490D8A0B5686FF07D0A0A6FB5F71A09AE82FA55A
- Harness 97634630579D4A52BB6B367D21A4341D851719B18DFF316750BDF1B8BA7E3D36

The commands are those of `affected.ps1` for the 14 crates it lists, with the
test step split into its binaries, three at a time, and the conformance binary
into five disjoint parts.

| Command | Exit |
| --- | --- |
| both `vibra-nexus-bridge` archives | 0 |
| tests of the 14 affected crates, `--all-targets --all-features` | 0, after one fix |
| corpus runner over `conformance/cases`, `--no-cache` | 0, 1, 0 |
| `cargo fmt --all --check` | 0 |
| `cargo clippy` on the affected crates, `-D warnings` | 0 |
| `cargo clippy --workspace --target x86_64-unknown-linux-gnu`, `-D warnings` | 0 |
| `cargo doc --workspace --no-deps`, `RUSTDOCFLAGS=-D warnings` | 0 |
| `git diff --check`, `check-table.ps1` | 0 |

Tests: 3375 passed, 0 failed, 5 ignored in 35 result lines. The whole set ran at
f11bf3a5 with one failure, the ABI pin of
`a_descriptor_of_the_old_layout_is_refused_by_its_version`, which the merge had
left at 26. With the pin fixed and the four new cases in canonical form, the
bridge and conformance tests ran again at 74e702f0. The other counts are of the
first run, whose crates did not change. Clippy ran again on the bridge alone;
the Linux lint and `cargo doc` did not run again, since only two integration test
files changed.

Corpus: 1912 passed, 0 failed, unknown or unavailable. Interpreter matched 510;
stepper and Windows 506, with 4 unavailable and 0 failed, at both quotas. No
first difference. The second of the three runs failed:
`V2-PROJECT-test-exhaustion-isolated` reached the 120 s deadline of a linked
process on Windows at quota one, with the machine at full load. The archives
were the same as in the other two runs. Alone it matched three times of three, in
133 to 166 s for all its executions.

Linux was linted only; macOS was not run. Review and CI pending. Logs:
[40-logs.zip](40-logs.zip).
