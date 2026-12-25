# Step 04. Platform inventory

[Guide](../steps/04.md) · [Differential execution](../../../../spec/07-diagnostics-and-conformance.md#differential-execution) ·
[C1](../../contracts.md#c1-inventory)

No language, spec or expectation change. No cell moved: steps 02 and 03 had moved
them all, and the step checked that.

## The inventory

| File | Rows | State |
| --- | --- | --- |
| `native-parity.tsv` | 527 | each cell `matched`: stepper, Windows, Linux, macOS |
| `native-gaps.tsv` | 411 | `command` `build` is a gap, of v0.0.3-m3. Every other row is supported on the three and has no owner |

## The complete run

`vibra-conformance --root conformance/cases --target <triple>` is the one complete
run of a target. It passes only when:

- the machine links for that triple, and it prints the link tools it found;
- every executor matched every row of the inventory. The number of rows is read
  from the file;
- no cell of the stepper or of the target is pending;
- the two quotas of each matched case agree with each other (`compare_quotas`),
  and some case yielded at a quota of one.

Each failure is a line `TARGET FAIL` with the target and the case.

Without `--target` a run on one of the three supported hosts still fails when
native code is missing, and names the target. `required_target` states the three
hosts, and does not ask the build. A test of `vibra-conformance` that would print
NOT RUN there fails in the same way. On another host both still say so and pass.

### Why the runner and not the suite

Both observed each of the 527 rows on the stepper and in linked processes, at both
quotas. The runner stays complete because it alone runs all 1929 cases, it is the
suite that chapter 07 asks for beside the host tests, and it prints the line of
each executor. Its cache cannot serve the suite: the digest of the running program
is part of the key.

What the suite alone did, comparing the quotas with each other, is now done by the
runner. The suite keeps the controls that show each check fail.

One sweep stays in the suite. `atk_differential_no_regeneration` runs the
interpreter and the stepper over a read-only copy of the corpus, to show that the
harness writes nothing. It links one case of each operation.

## Where each check runs

| Check | Before | After |
| --- | --- | --- |
| 1929 cases by their handlers | corpus job | the same |
| 527 rows, stepper and native, both quotas, against the expectation | corpus job, and the suite: `the_whole_corpus_is_classified`, `every_host_cell_says_what_native_code_did` | corpus job |
| The two quotas against each other, and that a run yields | suite, `yield_everywhere` | corpus job |
| A match left pending fails | suite, the two tests above | corpus job, `--target` |
| A refusal has a name of the lowering's list | suite, `the_whole_corpus_is_classified` | no row is refused, and a refused one fails the corpus job with its reason |
| Control: wrong cell | `a_wrong_cell_is_named_by_case_and_column` | `a_pending_cell_of_any_target_is_named_by_target_and_case`, `a_failed_match_fails_the_runner`, `atk_parity_matched_must_match` |
| Control: quotas that differ | `a_departure_between_the_quotas_is_reported` | the same, and `two_quotas_that_disagree_fail_a_matched_case` |
| The other tests of `vibra-conformance` | suite, three systems | the same |
| Native baseline | Windows corpus job, after the corpus | the same. Since [13](13-three-target-qualification.md) on Linux too, and in the one job of macOS |
| Fuzz smoke, formatting, documentation, `check_design.py`, archive isolation | Linux | the same |
| Lints | three systems | the same, macOS in its one job |
| Tests of the other crates | `test`, three systems | the same, macOS in its one job |
| `vibra-cli`, `vibra-workspace`, `vibra-types` | Linux; on `main` the three | the same, macOS in its one job |
| Stack budget, unoptimized | `main`, three systems | the same, macOS in its one job |

Four tests left the suite: `yield_everywhere`, `the_whole_corpus_is_classified`,
`every_host_cell_says_what_native_code_did` and
`a_wrong_cell_is_named_by_case_and_column`. Evidence of earlier steps names them.

## Jobs

| Before | After |
| --- | --- |
| `lint (ubuntu-latest)`, `lint (windows-latest)` | `lint (ubuntu-26.04)`, `lint (windows-2025-vs2026)` |
| `test (ubuntu-latest)`, `test (windows-latest)` | `test (ubuntu-26.04)`, `test (windows-2025-vs2026)` |
| `test vibra-conformance (ubuntu-latest)`, `(windows-latest)` | `test vibra-conformance (ubuntu-26.04)`, `(windows-2025-vs2026)` |
| `test vibra-cli`, `vibra-workspace`, `vibra-types` `(ubuntu-latest)` | the same with `(ubuntu-26.04)` |
| `conformance corpus (ubuntu-latest)`, `(windows-latest)` | `conformance corpus (ubuntu-26.04)`, `(windows-2025-vs2026)` |
| `lint`, `test`, `test vibra-conformance`, `conformance corpus`, each `(macos-latest)` | `macos (macos-26)` |
| `archive stays out of the build` | the same |

A pull request needs one macOS machine and not four, and a push to `main` one and
not seven. A step of that job that fails does not keep the next from running. The
job has no retry, and the workflow has the same permissions and actions as before.

`main` requires no check by name (branch protection, read on 2026-12-25).

### Images

`ubuntu-26.04`, `windows-2025-vs2026` and `macos-26` are what the `-latest` labels
resolved to in run 51786412174. Each job but `archive stays out of the build`
prints the version of its image and `rustc -vV`; the macOS job prints Xcode and the
SDK too. The corpus run prints the driver, the linker and the SDK or system root
that the build itself found. `release.yml` keeps its labels: no job of this step
runs it. The build caches keep their names with `-latest`, because `main` saved
them so and a new name would start empty until the milestone merges.

## Times

Minutes of each job, without the wait for a machine. Before:
[51782324259](https://github.com/nahharris/vibra/actions/runs/51782324259) and
[51786412174](https://github.com/nahharris/vibra/actions/runs/51786412174). In both
macOS had no native code. After:
[51799326643](https://github.com/nahharris/vibra/actions/runs/51799326643),
the first run of the standing branch with this step, in which every job passed.

| Job | 51782324259 | 51786412174 | After |
| --- | --- | --- | --- |
| lint, Linux | 1.3 | 1.0 | 1.2 |
| lint, Windows | 1.1 | 1.1 | 1.1 |
| test, Linux | 4.3 | 6.9 | 4.3 |
| test, Windows | 11.9 | 12.3 | 12.3 |
| test vibra-conformance, Linux | 9.0 | 14.6 | 11.4 |
| test vibra-conformance, Windows | 22.7 | 15.8 | 16.9 |
| test vibra-cli, Linux | 3.7 | 3.5 | 2.7 |
| test vibra-workspace, Linux | 4.0 | 5.0 | 3.7 |
| test vibra-types, Linux | 2.2 | 1.9 | 1.8 |
| conformance corpus, Linux | 7.0 | 7.2 | 9.2 |
| conformance corpus, Windows | 9.9 | 8.9 | 10.2 |
| macOS: lint | 1.9 | 1.1 | one job |
| macOS: test | 8.5 | no machine, cancelled after 17 | one job |
| macOS: test vibra-conformance | no machine, cancelled after 44 | 9.7 | one job |
| macOS: conformance corpus | 6.1 | 7.6 | one job |
| macOS: the one job | — | — | 21.4 |

The [probe of step 03](https://github.com/nahharris/vibra/actions/runs/51788510323)
ran most of this in one macOS job, with native code, in 21.6 minutes. A hosted job
may take six hours.

## Negative controls

Host tests, in `crates/vibra-conformance/tests/it/differential/complete.rs`. None
needed a runner, so there was no temporary workflow.

| Control | What fails | Test |
| --- | --- | --- |
| A runner is dropped from `ci.yml` | the target of its line, for each of the three | `each_target_has_one_runner_of_a_stated_version` |
| The job runs on another system | `target X: this host links for Y`, status 1 of the program | `a_run_qualifies_the_target_of_this_host_alone` |
| A supported host has no native target | the target | `a_supported_host_without_its_target_is_named` |
| The document of native code alone is corrupted, at a quota of one | target, case, executor, quota and event; the stepper is not blamed | `a_corrupt_document_of_one_target_is_named_by_target_and_case` |
| One cell of one target is pending | that target and the case, and no other target | `a_pending_cell_of_any_target_is_named_by_target_and_case` |
| An expectation is altered | target and case, status 1 of the program | `a_run_qualifies_the_target_of_this_host_alone` |
| One operation is submitted twice at a quota of one | case, quota and dispatch, though the document matches | `two_quotas_that_disagree_fail_a_matched_case` |

Each has its control, which passes, and the altered expectation is restored and
passes again.

## Link-driver tests

`linked::the_build_links`, `linked::the_first_executable_exits_with_the_programs_code`
and `linked::a_linked_executable_ends_in_the_trap_and_the_span_of_its_origin`, each
under its own target, passed on Windows, Linux and macOS in one run,
[51799326643](https://github.com/nahharris/vibra/actions/runs/51799326643).
