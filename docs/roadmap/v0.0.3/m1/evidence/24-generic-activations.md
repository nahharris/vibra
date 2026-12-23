# Step 24 evidence: Generic activations

Step of v0.0.3 M1, [guide 24](../steps/24.md), X3-13. A function with type
parameters takes one descriptor for each before its operands, and every
direct call, tail call and plan passes them. `Inst::Instantiate` writes the
descriptor of an open node at the descriptors of a frame, the context
interns the nodes the program does not hold, and a frame carries the ones
its tree reaches. A value widened to an interface value type inside a
generic function holds the type the activation was passed.

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `a8ba9af9` (steps 18, 21, 27, 12, 22, 16, 04, 13, 15, 05, 75 and 19 merged in) |
| Branch | `m1/24-generic-activations` |
| Spec sections | 02 Generics, Substitution; 06 Generic instantiation, Tail calls, Value arena |
| Decisions | N56, integrator decision I8; the [descriptor design](../design/descriptors.md), Descriptor values, What the verifier guarantees, Generic activations, The value walk |
| Target | `x86_64-pc-windows-msvc`, rustc 1.96.1; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper and native run |
| Runtime ABI | `ABI_VERSION` 12 (steps 12, 04 and 05 took 9, 10 and 11): the routine `nexus_instantiate`, beside the 124 compiler rows of step 05 in their order |
| Frame | `@rootFrame.v1`, with the optional field `types` beside a payload; `retained` counts the interned nodes too |

## What was built

| Part | Where | Held by |
| --- | --- | --- |
| `Context::instantiate`, interning in the context's table, `Stats::type_bytes` | `vibra-nexus` `context.rs`, `types.rs` (`TypeTable::instantiate`, `interned_bytes`, `reached`) | `vibra-nexus` `entry::tests::an_instantiation_is_the_node_the_table_holds_or_one_new_index`, `an_instantiation_one_node_short_of_the_limit_is_the_host_event` |
| `Inst::Instantiate`, its kind, text and example | `vibra-exec` `lib.rs`, `kinds.rs`, `text.rs` | `tests/it/inst_kinds.rs`, `text.rs` |
| Rule VT3 (`UnknownType`, `TypeArity`) and the class of its operands | `vibra-exec` `verify.rs` | `tests/it/kinds.rs`, `inst_kinds.rs`, `classes.rs` |
| The stepper's arm and its `METHODS` row | `vibra-nexus-eval` `lib.rs` | `tests/it/methods.rs` |
| The routine `nexus_instantiate` | `vibra-nexus-bridge` `routines.rs` | `tests/it/misuse.rs`, `hygiene.rs` |
| Its code generation | `vibra-codegen` `function.rs` (`CALLS`), `emit.rs` (`GENERATED`) | `tests/it/routine_table.rs`, `clif.rs`, the totality tests |
| The nodes of a frame | `vibra-ir` `arena/tree.rs` (`TypeRow`); `vibra-nexus-bridge` `harness.rs`; `vibra-host` `root_data.rs` | `vibra-host` `root_data::the_interned_nodes_of_a_frame_are_read_as_written` |
| The reader's checks over a frame's nodes | `vibra-conformance` `root.rs` (`leaves`) | `tests/it/generic_roots.rs` |
| Descriptor parameters, and the descriptors of a call, a tail call, a plan and an invariant's predicate | `vibra-lower` `layout.rs` (`Scope`, `type_arguments`, `arity`), `emit.rs` (`descriptor`, `with_descriptors`) | `vibra-lower` `tests/it/generics.rs` |
| One type table for every lowered program | `vibra-lower` `lib.rs` (`lower`, `lower_with_leaves`, `lower_tests`, `lower_root`) | `vibra-conformance` `expression_root::the_interned_result_type_of_every_root_is_its_checked_type` |

## Acceptance

| Requirement | Test |
| --- | --- |
| A generic identity at two types and a nested generic container match on the stepper and on Windows at both quotas | The cases `V2-TYPE-GENERIC-one-body-two-types` and `V2-TYPE-GENERIC-argument-built-around-parameter`, matched in both columns by the differential run; `vibra-conformance` `generic_roots::a_generic_identity_is_passed_the_descriptor_of_each_type_argument` (hand-built, at `I32` and `I64`, stepped and linked at both quotas); `vibra-lower` `generics::a_generic_identity_takes_the_descriptor_of_its_type_argument_first`, `a_type_built_around_a_type_argument_is_instantiated_over_the_frame` |
| A generic function that widens its operand to `Any` encodes the instantiated type each time | The case `V2-TYPE-GENERIC-any-holds-instantiated-type`, matched in both columns: `U8`, `Str`, and `List(U8)` and `List(Str)`, which the program does not hold and the frame carries; `vibra-lower` `source::a_widening_of_an_open_held_type_holds_the_instantiated_type`. The refusal `widening of an open held type` of [12](../steps/12.md) is lifted |
| `List` of parameter 0 at `I32` is the index of the program's `List(I32)`; at a type the program does not hold it is a new index, and the same the second time | `vibra-nexus` `entry::tests::an_instantiation_is_the_node_the_table_holds_or_one_new_index`; `vibra-conformance` `generic_roots::an_instantiated_type_has_the_held_index_or_one_new_index`, on both executors; `vibra-nexus-bridge` `misuse::an_instantiation_is_a_held_node_a_charged_node_a_defect_or_the_host_event`; from source, `vibra-lower` `generics::a_type_built_around_a_type_argument_is_instantiated_over_the_frame` (20 bytes charged once for two calls, none when the program holds the type) |
| A tail loop that changes its type argument at each transfer runs in a constant frame, and the live size after is what the module values keep and the interned nodes charge | `generic_roots::a_tail_loop_that_changes_its_type_arguments_runs_in_a_constant_frame` (2, 10 and 1000 rounds: one frame, one peak, `live` equal to `retained`); `vibra-lower` `generics::a_tail_loop_that_swaps_its_type_arguments_runs_in_a_constant_frame` (100 001 transfers from source) |
| A direct call with a descriptor missing, a value in a descriptor's place and `Inst::Instantiate` with a wrong operand count are refused before execution | `vibra-exec` `classes::a_generic_call_passes_a_descriptor_for_each_type_argument` (`Arity`, `ClassMismatch`, `TypeArity`); `inst_kinds::the_verifier_suite_has_a_rejected_program_for_every_rejection_of_every_rule`; `kinds::every_verify_error_kind_has_a_rejected_program` |
| A limit one node short gives the host event | `vibra-nexus` `entry::tests::an_instantiation_one_node_short_of_the_limit_is_the_host_event`; `generic_roots::a_limit_one_node_short_is_the_host_event`, on both executors; `misuse::an_instantiation_is_a_held_node_a_charged_node_a_defect_or_the_host_event` |
| A frame whose rows no leaf reaches, that repeat a held node or that are out of order fails the harness | `generic_roots::rows_no_run_leaves_fail_the_harness`; `vibra-host` `root_data` |
| A field read of a parameter inside a generic function reads the frame's slot of the parameter, after the descriptors ([13](../steps/13.md) landed beside this step) | The case `V2-TYPE-GENERIC-field-read-of-parameter`, matched in both columns: a declared record at `Str` and at `U8`, and a structural record that is the second parameter of a function of two type arguments; `vibra-lower` `generics::a_field_read_of_a_parameter_reads_the_slot_after_the_descriptors` (the receiver is slot 1 after one descriptor and slot 3 after two, never a checked position) |
| The early vectors pass through a generic call | `vibra-lower` `generics::the_values_of_earlier_steps_pass_through_a_generic_call` (Bool, U8, Void, Str, a wrapper, both cases of a variant and a list, through three generic functions); `a_generic_call_with_a_default_passes_the_descriptor_first`, `a_member_takes_the_descriptors_of_its_activation`, `a_plan_over_a_generic_procedure_captures_the_descriptors_first`, `the_predicate_of_a_generic_invariant_takes_the_arguments_of_the_type` |

## Pinned layout and version tests changed

| Test | Change |
| --- | --- |
| `vibra-nexus-bridge` `boundary::a_number_of_the_boundary_belongs_to_its_version` | `ABI_VERSION` 11 to 12 |
| `vibra-nexus-bridge` `admission` | the pairs `(12, 11)`, `(10, 11)` and `(2, 11)` to `(13, 12)`, `(11, 12)` and `(2, 12)`; `PREVIOUS_ABI` 10 to 11; the version 11 to 12 in the fixture's statement |
| `vibra-lower` `closed::the_list_is_closed`, `source` | `widening of an open held type` is a form of the slice; its refusal test is the test of its lowering |
| `vibra-conformance` `Rendering::value`, `Rendering::document` | take the nodes of the frame; the callers in `expression_root` pass none, the two roots of a proved invariant of step 15 among them |
| `vibra-nexus-bridge` `hygiene::a_host_request_is_made_in_one_place` | the routine `nexus_instantiate` |
| `vibra-nexus-bridge` `misuse::random_misuse_never_panics_and_leaves_the_context_consistent` | one more routine in the random calls |
| `vibra-exec` `kinds::NAMES` | 39 names to 40 |
| `vibra-exec` `inst_kinds::every_instruction_and_terminator_has_one_kind` | 13 instructions to 14 |
| `vibra-exec` `text` | the line `s4 = instantiate t4 [s5, s5]` |
| `vibra-lower` `host` (a default member of a host interface) | 2 parameters to 3: the descriptor of `Self` leads |
| `vibra-lower` `source::agrees` | the live size after a run is `Stats::type_bytes`, which is zero where it was zero |
| `vibra-conformance` `expression_root` | two leak messages name the interned types; a frame has `types`; the table of a root is the table of `lower`, then what the result type adds, where it was the result type alone |

The layout of `VibraProgram` did not change. The object of a binary target
and of a test table now carries the type table of the descriptors it
writes, where it carried an empty one.

## Parity

Four cases were added and measured: `V2-TYPE-GENERIC-one-body-two-types`,
`V2-TYPE-GENERIC-argument-built-around-parameter`,
`V2-TYPE-GENERIC-any-holds-instantiated-type` and
`V2-TYPE-GENERIC-field-read-of-parameter` are `matched` on the stepper
and on Windows. The form row `widening of an open held type` of
`native-gaps.tsv` is `supported` on Windows and its owner is now
v0.0.3-m2, for Linux and macOS. No other cell moved: a generic call already
lowered, with its type arguments erased, so no pending case waited for this
step alone, and none waited for this step together with steps 13, 15 and 05:
the differential run names a match left pending, and names none. Every
measured cell of those steps is kept. Linux and macOS are unchanged. The step adds no form of the
language, source diagnostic, registry row or manual page.

## Local verification

Tested head `0af1c864d10b450cbec4f2467d8aa127bcaf5050`, which holds
`origin/v0.0.3/m1` at `e17885ad` (step 75). Archives: system SHA-256
`2AA460346BD382F9B8AD92C0D1C93CE3B6632A470900E20EA4E3D7251D7A1427`, harness
`503736A6059CA03933A4BC40F1626A4D3150436664B3DD94EF4B8A931319B419`. Logs and
exit codes under `merge-05/` in [24-logs.zip](24-logs.zip).

| Command | Exit | Count |
| --- | ---: | --- |
| `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 | |
| `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 0 | |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 | 48 passed |
| `cargo test --locked --offline -p vibra-conformance --all-features differential` | 0 | 42 passed |
| `cargo test --locked --offline -p vibra-conformance --all-features coverage` | 0 | 28 passed |
| `cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast` | 0 | 3870 passed, 0 failed, 6 ignored, 46 targets |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 | 1813 passed, 0 failed, 0 unknown, 0 unavailable; interpreter 416 matched; stepper and native 166 matched, 0 pending, 250 unavailable, 0 failed |
| `cargo fmt --all --check` | 0 | |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 | |
| `cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings` | 0 | |
| `cargo doc --locked --offline --workspace --no-deps --all-features` with `RUSTDOCFLAGS=-D warnings` | 0 | |
| `cargo test --locked --offline -p vibra-conformance --test it -- architecture_boundary:: diagnostic_registry:: evidence:: ambient_reads::` | 0 | 46 passed |
| `git diff --check` | 0 | |

Step 19 landed after that run and is merged at `3153d454` (its tests,
cases and pages; one conflict, the list of test modules of `vibra-lower`).
On `3153d454` these ran, each exit 0: both archive builds, `cargo test -p
vibra-lower --all-features` (132 passed), `cargo test -p vibra-conformance
--all-features` (292 passed, 1 ignored, the differential and coverage
selections among them), the corpus runner (1815 passed, 0 failed, 0
unknown, 0 unavailable; interpreter 418 matched; stepper and native 168
matched, 0 pending, 250 unavailable, 0 failed), `cargo fmt --all --check`,
both lints and `git diff --check`. The whole-workspace run, `vibra-build`
alone, `cargo doc` and the boundary selection alone were not run again on
`3153d454`; logs under `merge-05/after-19/`.

The branch head differs from `3153d454` by the counts of this page and its
logs. After them the boundary selection and `git diff --check` ran again
and passed.

The block ran first on `d6cc8517`, the merge of step 05, and failed to
build: two roots of a proved invariant that step 15 added to
`expression_root` called `Rendering::document` without the rows of a
frame, which this step made its second operand. The merge had no textual
conflict there. They pass none now (`9337596a`), and the format of the new
lowering test was corrected in the same commit. It then passed whole on
`9337596a` (3868 passed, corpus 1813), before step 75 landed. Step 75
makes every `interpret` case name its `entry`; the four cases of this step
name `@app.main.main` since `0af1c864`. The summary of the failed run is
`merge-05/first-d6cc8517-summary.txt` in the archive.
The block also ran on earlier heads as steps landed on the integration
branch, and every command passed on `a76acfa2` (before step 27),
`a9d9de2d` (before step 12), `feccae76` (before step 16) and `e6d7369e`
(before step 04), and on `4e110447` (step 04 merged, 3844 passed, corpus
1794 passed). Two of those runs had a failure:

- On `0a42d6ab` (before step 22) the first workspace run failed
  `vibra-workspace` `coordination::atk_coordination_run_releases_before_program`
  ("waited 11.8159692s for a writer while the command is paused, which did
  not finish"): a test of the workspace lock with a time limit, which this
  step does not touch, on a machine other builds were loading. The same
  command on the same head then passed whole (3827 passed), and the test
  passed in every later run.
- On `2e2989e5` (the merge of step 04) the workspace run failed
  `vibra-conformance`
  `expression_root::the_interned_result_type_of_every_root_is_its_checked_type`
  for `V2-TYPE-GENERIC-depth-recursion-within`, which step 04 made
  lowerable: its result type `I32` is already a node of the type a
  descriptor is written from, so it is not the last node of the table. The
  assertion was wrong for such a root and now states what holds; the run
  of this table is the one after that change.

The logs of both failures are `earlier-0a42d6ab-6-workspace.txt` and
`earlier-2e2989e5-6-workspace.txt` in the archive.