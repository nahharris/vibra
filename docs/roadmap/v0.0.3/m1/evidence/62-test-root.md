# Step 62 evidence: Test root

Step of v0.0.3 M1, [guide 62](../steps/62.md), X3-18. The tests of a
`workspaceTest` case run as one table of harness roots, on the stepper and in
a linked harness, each test in a context of its own, and are observed through
the runner's one writer of `@testRun.v2`.

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `259189ff`, merged up to `968abe72` |
| Branch | `m1/62-test-root` |
| Spec sections | 04 Tests, Assertions; 05 `TestItem`; 06 Test assertions, Native execution; 07 Persistent observations (`@testRun.v2`), Differential execution |
| Decisions | O1 to O7 of [Harness roots and private observation](../README.md#harness-roots-and-private-observation): O6, `assert.equal` decided in the process kind by kind; O7, a case with one unlowerable selected test is unavailable whole |
| Target | `x86_64-pc-windows-msvc`; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper and native run |
| ABI | `ABI_VERSION` 7, on top of step 23's 6: `nexus_intrinsic` takes an origin, and the step status `STATUS_FAILED` is 6 |

## What was built

| Part | Where | Held by |
| --- | --- | --- |
| The three assertion rows as execution rows, with their rule | `vibra-exec` `INTRINSIC_ROWS` (`ExpectedClass::Value` for `assert.equal`) | `vibra-exec` `tests/it/intrinsic.rs`, `fuzz.rs` |
| An assertion that does not hold ends the step: `Halt::Failed`, `Step::Failed`, the first `Failure` recorded with its row, origin and, for `assert.equal`, both trees | `vibra-nexus` `context.rs`, `intrinsic.rs`, `entry.rs` (`Rooted::Failed`) | `intrinsic::tests` (`a_bool_assertion_holds_or_records_its_row_and_its_origin`, `assert_equal_compares_the_trees_of_its_operands`, `the_first_failure_is_the_one_recorded`) |
| The failed status across the boundary, and the origin of an intrinsic call | `vibra-nexus-bridge` `abi.rs` (`STATUS_FAILED`), `routines.rs` (`nexus_intrinsic`), `generated.rs`; `vibra-codegen` `function.rs`; `vibra-nexus-eval` | bridge `boundary`, `misuse`, `sys`; codegen `clif`, `totality`; nexus-eval `intrinsic`, `methods` |
| The test record and frame: `RootKind::Test`, the table, a report per test | `vibra-host` `root_data.rs` (`RootRecord.tests`, `TestTable`, `TestReport`, `TestEnding`, `FrameFailure`) | `tests/it/root_data.rs` (10) |
| A table of roots in the checked program, the n-th test being function n | `vibra-ir` `program.rs` (`CheckedProgram::for_roots`) | its tests |
| The lowering of a table: `lower_tests`, `test_uses`, `equality_types`; an assertion call inlined as `Task::Intrinsic`; the forms `assert.equal of another type` and `test that takes its world` | `vibra-lower` `lib.rs`, `layout.rs` (`observed`), `emit.rs` | `vibra-lower` unit and closed-list tests (13 subforms) |
| The object and executable of a table | `vibra-build` `build_root_object`, `root_program_object` (refuses a record that names no table, and a root the program lacks) | `tests/it/root.rs::a_test_table_is_refused_by_the_system_archive_and_run_by_the_harness` |
| Admission of a table, and the harness running each test in a fresh context | `vibra-nexus-bridge` `admission.rs` (`admit_root`), `harness.rs` (`run_root`), layout in `lib.rs` | bridge `root::harness::a_test_table_reports_each_test_and_ends_returned`, `a_test_table_the_harness_does_not_admit_is_refused_before_any_step` |
| The runner's seam: selection, check and discovery stay the runner's, an executor gets a `Suite` and answers each test | `vibra-workspace` `test_runner.rs` (`run_tests_with`, `Suite`, `PlannedTest`, `Executed`) | workspace tests |
| The stepper's and the process's answer for a table, read once | `vibra-conformance` `test_root.rs` (`plan`, `run_stepper_tests`, `executed`), `root.rs` (`stepper_test_frame`) | `tests/it/test_root.rs` |
| The `workspaceTest` arm of the stepper and of native code | `differential.rs` (`observe_tests`, `observe_native_tests`) | `differential::*` |
| A `workspaceTest` case uses its operation and what its tests reach | `parity.rs` (`uses`, `test_uses`, `world_symbols`) | `coverage::gaps::parity_agrees_with_the_gaps` |

A test frame, one line of standard output:

```text
{format: @rootFrame.v1 root: @test ending: @returned diagnostics: [] counters: {...all zero...} dispatches: [] table: [0u32 1u32] reports: [{ending: @passed ...} {ending: @failed ... failure: {row: "assert.true" origin: {...}}}]}
```

| Report ending | What the runner records |
| --- | --- |
| `@passed` | `@test.passed` |
| `@failed` | `@test.assertionFailed`, kind `@assertion`, the row, the span of the call, and for `assert.equal` the canonical text of both trees at the checked operand type |
| `@trap` | `@test.trap`, the trap at its origin |
| `@memoryExhausted` | `@test.exhausted` |

The frame of a table ends `@returned` with status 0 whatever its tests did. A
test that did not complete abandons its frames, so the leak check holds only a
test that passed, and an expression root that returned.

## Acceptance

| Requirement | Test |
| --- | --- |
| A passing and a failing `assert.true`, `assert.false` and `assert.equal` over `Bool`, `U8` and `Str`, mixed in one suite | `test_root::every_assertion_passes_and_fails_as_the_hand_written_run_says`: one hand-written `@testRun.v2`, matched by the interpreter, the stepper and the linked harness at both quotas |
| An `assert.equal` over a type outside the walk refused by name | `test_root::an_equality_of_another_type_refuses_the_case_by_name` (`not lowered: assert.equal of another type `I32``) |
| A trap and a memory event in one test, the next test still run | `test_root::a_trap_and_a_memory_event_end_only_their_own_test`: a table written in the execution IR, stepped and linked at both quotas, report for report; bridge `a_test_table_reports_each_test_and_ends_returned` |
| Module values initialized again in each test | `test_root::module_values_are_initialized_again_in_each_test`: the document, and two reports with the same counters, each keeping the value |
| The stepper and the linked harness agree with a hand-written `@testRun.v2` at both quotas, each test with its own trace | the first test above; `differential::every_windows_cell_says_what_native_code_did` over the corpus |
| A test that takes its world and a test over a refused form each make the case unavailable, by name | `test_root::a_test_that_takes_its_world_or_a_refused_form_refuses_the_case_by_name` (`test that takes its world`, `other literal`), nothing built; a call of a test-world row is refused by the row (`unsupported host operation testWorld.random` in the corpus) |
| The system archive refuses an object that holds a test table | `vibra-build` `root::a_test_table_is_refused_by_the_system_archive_and_run_by_the_harness` |
| No argument or input selects a test | the same test: a third argument, an argument alone, and a record as input each end with 1000 and no frame |
| A cut report, a report for another table and a missing test record fail the harness | `test_root::a_frame_that_is_not_the_tables_fails_the_harness`; `vibra-host` `root_data::a_test_frame_whose_reports_do_not_fit_its_table_is_rejected`, `a_record_whose_table_does_not_fit_its_root_is_rejected`; bridge `a_test_table_the_harness_does_not_admit_is_refused_before_any_step` |
| The types the process compares are those the harness renders | `test_root::the_types_the_process_compares_are_the_types_it_renders` |

## Parity

Measured by `differential::the_whole_corpus_is_classified` (stepper) and
`differential::every_windows_cell_says_what_native_code_did` (Windows), which
fail for a stale cell either way.

| Row | Before | After |
| --- | --- | --- |
| `operation workspaceTest` in `native-gaps.tsv` | `gap gap gap v0.0.3-m1` | `supported gap gap v0.0.3-m2` |
| `intrinsic assert.true`, `assert.false`, `assert.equal` | `gap gap gap v0.0.3-m1` | `supported gap gap v0.0.3-m2` |
| `form assert.equal of another type`, `form test that takes its world` | none | `gap gap gap v0.0.3-m1` |
| `hostOperation testWorld.directory` to `testWorld.output` (six rows) | none | `gap gap gap v0.0.3-m1`, lifted by step 46 |
| Stepper and Windows cells of eleven `workspaceTest` cases | `pending v0.0.3-m1` | `matched` |

The eleven cases: `V2-CONTRACT-unused-effect-test`, `V2-EFFECT-row-on-test`,
`V2-EFFECT-test-row-empty-written`, `V2-PROJECT-test-assert-renamed`,
`V2-PROJECT-test-empty-suite`, `V2-PROJECT-test-order` (the control case of
the operation), `V2-RUNTIME-await-unbounded`, `V2-RUNTIME-plan-built-not-run`,
`V2-TOOL-selector-atom-accepted`, `V2-TYPE-GENERIC-depth-associated-within`,
`V2-TYPE-GENERIC-depth-written-bound-within`. Every other `workspaceTest`
case is unavailable on both, by the name of a refused form, most often
`assert.equal of another type` at `I32`.

## Verification

The block of [`handoff.md`](../../handoff.md) and the checks of
[validation](../../../nexus/validation.md#before-merging-a-package), on
Windows, at `a83120c6`. Both clippy runs failed there on one lint, a large
error variant in `vibra-lower`; `1c8a948b` boxes the type it holds, and
clippy on both targets, fmt, the `vibra-lower` tests and the conformance
tests that read the refusal were rerun on it. Raw logs: [runs/62](runs/62/).

| Command | Exit | Count |
| --- | --- | --- |
| build `vibra-nexus-bridge`, system and harness | 0, 0 | |
| `cargo test -p vibra-build --all-features` | 0 | 48 passed |
| `cargo test -p vibra-conformance --all-features differential` | 0 | 41 passed |
| `cargo test -p vibra-conformance --all-features coverage` | 0 | 26 passed |
| `cargo test --workspace --all-targets --all-features` | 0 | 3741 passed, 0 failed, 6 ignored, 45 binaries |
| the corpus runner | 0 | 1765 passed; interpreter 372 matched; stepper 38 matched, 334 unavailable; native 38 matched, 334 unavailable; 0 failed |
| `cargo fmt --all --check` | 0 | |
| clippy, Windows and `x86_64-unknown-linux-gnu` | 101, 101; rerun 0, 0 | |
| `cargo doc` with `-D warnings`; the boundary tests; `git diff --check` | 0, 0, 0 | boundary 46 passed |