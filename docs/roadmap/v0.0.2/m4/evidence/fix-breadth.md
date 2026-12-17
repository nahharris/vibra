# M4 gate 3: the fixes of the comparison review

Step [35](../steps/35-fix-breadth.md). The findings and their rulings are in
the [review](review-breadth.md). Two parts fixed them, each in its own branch,
and the integrator merged the two. The branches are squashed into one commit
of the standing branch. Opus 5.5 built both.

No executor changed, and no expectation did. One case was added to the corpus:
19 cases match on the stepper and on native code, and the slice is still nine.

## The comparison

The tests are in `crates/vibra-conformance/tests/it/differential.rs`, and that
of A-04 in `differential/submission.rs`.

| Finding | Test | Before | What changed |
| --- | --- | --- | --- |
| A-01 | `a_run_without_a_document_to_compare_is_no_match` | the runner exits 0 and prints `native: 1 matched` for a copy of a case without `expect.targetRun` | `compare_observation` answers an error on the stepper and native code when the case declares no document; a run without one differs at `targetRun` |
| A-02 | `a_row_of_a_case_that_is_not_executable_fails_the_runner` | the runner exits 0 and prints `native: 1 matched` for `V2-RUNTIME-run-static-error`, with nothing built | such a row fails before it is observed, whatever its cell. A check that ends the run is an error of the observer |
| A-03 | `every_answer_of_the_observer_is_judged` | six calls where four are expected, and with the first native call failing `native: 1 matched, 0 failed` | the capability says whether an executor is missing. Each case and quota is observed once and judged |
| A-04 | `a_native_run_is_held_to_its_quota` | no failure for a process always given `unbounded` and asked for `one` | `run_native` reads the yields of the process: none at the unbounded quota, and at least one at a quota of one when the entry dispatched |

A-04 has a limit. The check is of the quota `run_native` is asked for. When
`observe_native` itself asks for the wrong one,
`the_status_of_a_native_run_is_the_one_of_its_ending` fails and `slice_agrees`
does not. The yields stay out of the comparison of documents, since chapter 07
requires no equal step counts.

## The inventories, the expectations, the platforms

| Finding | Test | With the fix undone, or before it | What changed |
| --- | --- | --- | --- |
| B-01 | `coverage/gaps.rs`: `the_cells_are_true_where_the_stepper_is_asked`, which takes the path of the other platforms on every host, and `what_is_no_answer_for_an_operation_is_an_error` | `Untrue(Operation, "workspaceRun", Windows)` | an executor answers for an operation only by running it or by refusing it by name; a refused form or a missing tool is no answer |
| B-02 | none: a job of CI | | a pull request runs the tests of `vibra-conformance` on macOS too |
| B-03 | `vibra-nexus-eval` `main.rs`: `each_scalar_operation_is_stepped_as_the_runtime_operation_of_its_name` | with `Sub` mapped to `Mul`: `Int(Mul, I8)` against `Int(Sub, I8)` | the test, named in `HOMES` |
| B-04 | `gaps.rs`: `a_host_operation_is_supported_exactly_when_a_program_can_perform_it` | `io.stdinBytes`, `io.stdinText` and `random.generateBytes` untrue, and no other | the three are gaps of v0.0.3-m1. The truth of a row starts from the types a lowered program can write and adds the results of what it can perform; it names no operation |
| B-05 | the case `V2-RUNTIME-run-reads-note-absent` | with the case indices reversed in the generator this case differs on native code, and the 18 others match | the case: its program returns 0 only when it receives `notFound` |
| B-06 | `gaps.rs`: `parity_agrees_with_the_gaps` | with the walk stopped at a refused intrinsic, the conflict on `str.concat` is missing | the case the reviewer named |
| B-07 | `vibra-build` `executable.rs`: `native_tail_awaits_reuse_their_activation` | with tail awaits lowered as calls: 0 tail transfers against 1,001. The comparison of the peaks was not seen to fail by itself | 1,000 and 10,000 transfers have one peak of storage and of frames on the harness executable, and 100,000 end as they must on the system executable |
| B-08 | `architecture_boundary.rs`: `every_platform_decision_of_a_test_reads_the_capability` | with the two directories added to the scan: `gaps.rs:591` | the capability decides; the scan reads the tests of `vibra-build` and `vibra-conformance`, with two lines excepted that test the capability itself |
| B-09 | `manifest.rs`: `a_host_world_belongs_only_to_run_and_test_cases`; `runner.rs`: `each_fault_of_a_malformed_world_is_reported_once_at_its_document`, `a_malformed_world_fails_its_case_and_no_other` | four mutations, each seen by its test | the tests assert what the old ones did, and the two rows on natives name the interpreter's half |
| B-10 | `runner.rs`: `the_runner_says_what_is_not_compared_on_native` | no such line | the runner's last line says that diagnostics are not compared on native code |
| B-12 | `linked.rs`: `the_line_of_a_test_that_did_not_run_names_the_test`; `refusal.rs`: `file_failure_removing_the_previous_executable` | `NOT RUN: no native target` without a name; with the two `cfg`s exchanged the second fails and names the target | both, and the lines of `ci.yml` in guides 36 and 37 |

## Tabled

| Finding | Owner |
| --- | --- |
| B-11, a check of the archive's age | v0.0.3-m3. The registration of step 36 builds both archives first, in a clean checkout |
| B-12, `pendingCleanup` | Hannah: item 13 of chapter 07 says cleanup, and no chapter defines it. The row stays a gap |
| A, the missing deadline of a native process | v0.0.3-m1 |

## Validation of the merged tree

On Windows, with `RUSTFLAGS='-D warnings'`.
| Command | Exit | Result |
| --- | --- | --- |
| `cargo fmt --all --check` | 0 | |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 | |
| the same with `--target x86_64-unknown-linux-gnu` | 0 | a lint; nothing ran on Linux |
| `cargo doc --locked --offline --workspace --no-deps --all-features` | 0 | |
| both builds of `vibra-nexus-bridge`, `system` and `harness` | 0 | |
| the corpus runner on `conformance/cases` | 0 | 1,747 passed; interpreter 361 matched; stepper and native 19 matched each, 0 failed |
| `cargo test --locked --offline --workspace --all-features --no-fail-fast` | 0 | 3,625 passed, 0 failed, 6 ignored |

The 18 runs of the slice on the linked executable and the 27 others are lines
of `differential::slice_agrees`, which is one of these tests.
