# Step 64 evidence: Demo fixture

Step of v0.0.3 M1, [guide 64](../steps/64.md), an exit step. One program of
two modules shows the indirect tail call, the stored plan, the optional
grant, the guard and the scoped file action together, in a world that grants
the optional leaf and in one that refuses it.

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `cf596384` |
| Branch | `m1/64-demo-fixture` |
| Expectation commit | `232b423c`, before the first run. No expectation changed after it |
| Spec sections | 03 Cold plans, Scope policies; 04 Startup order; 06 Tail calls, Cold plans and invocation identity, Audit trace, Integer operations |
| Target | `x86_64-pc-windows-msvc`; lint also for `x86_64-unknown-linux-gnu` |
| Runtime ABI | 27, unchanged. No runtime, lowering or generator change |

## The program

`app.main` passes `onward` to `ticks.count` in a record. Each of the 1,000
rounds is an indirect tail call from `app.ticks` into `app.main` and a tail
call back, and `app.ticks` imports nothing of `app.main`.

| Invocation | Parent | What runs | Event |
| ---: | ---: | --- | --- |
| 1, 2, 3 | none | the argument reads of `@log.reader`, `@log.writer` and `@mirror` | three `env.readArgs` at startup |
| 4 | none | the entry | none |
| 5 | 4 | `append` of an empty text: the guard gives 7 | none |
| 6 | 4 | the stored plan, first await | 7 reads `start`, 8 writes `start done` |
| 9 | 4 | the stored plan, second await | 10 reads `start done`, 11 writes `start done done` |
| 12 | 4 | the last read | the final bytes of the log |
| 13 | 4 | the write through `@mirror` | only where the leaf is granted |

The second await reads what the first wrote, so it has its own state. Every
file event is under the scope policy of its leaf: one exact name and one
action. The last read puts the final bytes, `start\ndone\ndone\n`, in the
trace of every executor. The refused leaf changes its startup record and
event, removes its policy, and removes invocation 13. Every other event is
equal, its argument read included.

## Results

| Case | Interpreter | Stepper, both quotas | Windows, both quotas |
| --- | --- | --- | --- |
| `V2-RUNTIME-demo-optional-granted` | matched | matched | matched |
| `V2-RUNTIME-demo-optional-refused` | matched | matched | matched |
| `V2-RUNTIME-demo-division` | matched | matched | matched |

All matched on their first run. Changing one ordinal of an expectation in a
scratch corpus fails on each executor at `auditTrace.events[9].invocation`,
and restoring it passes.

| Rounds | Peak activations | Tail transfers |
| ---: | ---: | ---: |
| 100 | 4 | 301 |
| 1,000 | 4 | 3,001 |
| 10,000 | 4 | 30,001 |

The stepper and the linked process give these same numbers at both quotas.
The interpreter holds the same peak at 100 and at 1,000 rounds. The system
profile, on real directories, leaves the same bytes in `log.txt`, and
`copy.txt` only where the second directory exists.

## Successors of the three suites

| Historical key | Successor |
| --- | --- |
| `the_committed_fixture_is_the_template_at_one_thousand_rounds` | `the_demo_is_its_template_at_a_thousand_rounds_of_flat_frames` |
| `the_fixture_case_of_the_corpus_is_the_example` | `the_two_worlds_of_the_demo_run_one_program`, `the_demo_matches_in_both_worlds_on_every_executor` |
| `the_division_variant_differs_from_the_fixture_only_in_the_test_of_its_loop` | `the_typed_division_variant_differs_only_in_the_test_of_its_loop` |

The loop of the variant ends when `U64.remChecked` by its counter gives
`ArithmeticError.divisionByZero`, a value and no trap.

## The tail matrix

`CALLEES` has two more kinds: a function in a dict with `Str` keys, and a
walk over `Iter.next` through a bound. For an `await` the walk is the
recursive `proc` of 06. Peaks are equal at 10,000 and 100,000 hops. The
`Str` dict peaks one activation higher, at 5 on the stepper and 6 natively,
because the order of `Str` is library source: `compareLexicographic`,
`Iter.next` of the text and `Iter.next` of its scalars stand under the
lookup. The bound of the other callees on the stepper stays 4. The native
bound covers one executable of all callees and is now 6.

## Verification

Tested at `2739d235`; only this section and the logs came after.
`origin/v0.0.3/m1` was still the integration base when merged. Windows,
Rust 1.96.1. The [raw logs](64-logs.zip) hold every run below
but the last row.

| Check | Result |
| --- | --- |
| Both bridge archives | exit 0 |
| Tests of the 12 affected crates | exit 101: 3,193 passed, 2 failed, 5 ignored |
| `vibra-fmt` rebuilt and rerun whole | exit 0: 85 passed, the 2 included |
| Corpus | exit 0: 1,918 passed, 0 failed, unknown or unavailable |
| `cargo fmt`, Clippy on the affected crates | exit 0 |
| Clippy of the workspace for Linux, `cargo doc` with `-D warnings` | exit 0 |
| `check-table.ps1`, `git diff --check` | exit 0 |

The interpreter matched 516 cases. The stepper and Windows each matched 515,
with one unavailable. None is pending or failed.

The two failures were `every_corpus_input_formats_idempotently_and_keeps_its_tokens`
and `every_impl_target_has_one_text_from_the_formatter_and_the_reader`. The
test executable in the reused target directory had been built in the worktree
of step 54, since removed, and looked for the corpus there. Touching the
test sources made cargo build it again, and both pass with no source change.
The affected run was not repeated as a whole after that.
