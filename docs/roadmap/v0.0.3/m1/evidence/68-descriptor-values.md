# Step 68 evidence: Descriptor values

Step of v0.0.3 M1, [guide 68](../steps/68.md), X3-13. A closed type is a
value of a slot: a cell of the class `TYPE` that holds the index of a node
of the program's type table. `Inst::Type` writes one on both executors, the
value walk shows it as a leaf, and the lowering of an expression root
interns the root's checked result type, which the runner holds to the
checked type before it converts a tree. No form of the language makes a
descriptor yet: [24](../steps/24.md) adds instantiation and
[12](../steps/12.md) the interface value.

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `16107d71` (nothing landed after it before the verification) |
| Branch | `m1/68-descriptor-values` |
| Spec sections | 06 Generic instantiation, Value arena, Native execution |
| Decisions | N56; the [descriptor design](../design/descriptors.md), Descriptor values, What the verifier guarantees, The value walk |
| Target | `x86_64-pc-windows-msvc`; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper and native run |
| Runtime ABI | `ABI_VERSION` 8 (was 7): the routine `nexus_type` and the cell class `TYPE` |
| Frame | `@rootFrame.v1`, with the node `{node: @type index}` added |

## What was built

| Part | Where | Held by |
| --- | --- | --- |
| The class `TYPE` (5) and its cell | `vibra-ir` `arena.rs`; `vibra-nexus` `store.rs` (`Cell::as_type`) | `vibra-nexus` `entry::tests` |
| `Context::type_descriptor`; `Context::scalar` writes a scalar class only | `vibra-nexus` `context.rs`, `types.rs` (`TypeTable::is_closed`) | `entry::tests::a_descriptor_names_a_closed_node_and_is_a_scalar_for_every_transfer`, `a_descriptor_past_the_table_or_of_an_open_node_is_the_defect_trap`, `a_scalar_is_of_a_scalar_class_and_never_a_descriptor_or_a_reference` |
| `Inst::Type`, its kind, text and example | `vibra-exec` `lib.rs`, `kinds.rs`, `text.rs` | `tests/it/inst_kinds.rs`, `text.rs` |
| Rule VT2 (`UnknownType`, `OpenType`) and the class `Type` of V4 | `vibra-exec` `verify.rs` (`ValueClass::Type`, `ExpectedClass::Type`, `ClassMask::TYPE`) | `tests/it/kinds.rs`, `inst_kinds.rs`, `classes.rs` |
| The stepper's arm and its `METHODS` row | `vibra-nexus-eval` `lib.rs` | `tests/it/methods.rs` |
| The routine `nexus_type` | `vibra-nexus-bridge` `routines.rs` | `tests/it/misuse.rs`, `hygiene.rs` |
| Its code generation | `vibra-codegen` `function.rs` (`CALLS`), `emit.rs` (`GENERATED`) | `tests/it/routine_table.rs`, `clif.rs`, the totality tests |
| The descriptor leaf of the walk | `vibra-ir` `arena/tree.rs` (`Node::Type`); `vibra-nexus` `tree.rs` | `tree::tests::a_descriptor_is_a_leaf_that_names_its_index_wherever_it_is_held` |
| The leaf in the frame | `vibra-host` `root_data.rs` | `tests/it/root_data.rs` |
| The lowering's interner for a root | `vibra-lower` `lower_root`; `vibra-build` `build_root_object` | `vibra-conformance` `expression_root::the_interned_result_type_of_every_root_is_its_checked_type` |
| The reader's checks | `vibra-conformance` `root.rs` (`leaves`, `held_to`, `result_type`, `Rendering::over`, `Rendering::leaves`) | `tests/it/expression_root.rs` |

## Acceptance

| Requirement | Test |
| --- | --- |
| A hand-built root that returns the descriptors of `I32`, `List(I32)` and `List(I32)` in a tuple shows three leaves on the stepper and in a linked process at both quotas, the last two with one index, and each resolves to its type | `vibra-conformance` `expression_root::a_root_of_three_descriptors_shows_three_leaves_on_the_stepper`; `expression_root::linked_hand_built_roots_agree_with_the_stepper` (the program `the descriptors of three types`, stepped and linked at both quotas, the two frames equal node for node, and the same under a limit that admits no frame) |
| The verifier refuses `Inst::Type` over a missing node and over an open node | `vibra-exec` `kinds::every_verify_error_kind_has_a_rejected_program`; `inst_kinds::the_verifier_suite_has_a_rejected_program_for_every_rejection_of_every_rule` (a missing node, the parameter node, a list of it, a slot outside the frame, a full slot) |
| The verifier refuses a descriptor as the operand of a scalar operation, a branch and an object read | `vibra-exec` `classes::a_descriptor_is_no_operand_of_a_scalar_operation_a_branch_or_an_object_read` (also a switch, a called function value, an awaited plan, the three rows of the registry that state a class, and through a copy and a move); `classes::a_descriptor_passed_to_a_function_is_held_to_the_use_of_its_parameter`; the control `classes::a_descriptor_is_copied_moved_dropped_stored_passed_and_returned` |
| `nexus_scalar` with the class of a descriptor and `Context::type_descriptor` past the table record the defect trap | `vibra-nexus-bridge` `misuse::a_descriptor_is_written_by_nexus_type_alone_and_of_a_closed_node` (the routines, in a run of an admitted program); `vibra-nexus` `entry::tests`, the three tests above |
| For every `interpret` case the lowering accepts, the root's interned result type resolves to the checked result type. With one head row swapped the comparison fails, and it passes again when restored | `vibra-conformance` `expression_root::the_interned_result_type_of_every_root_is_its_checked_type`: 21 roots lower, 14 of them of the 224 committed `interpret` cases and 7 product roots of the test file; the 2 whose table has two head rows were swapped and restored. Every run of an `interpret` case on the stepper and on native code makes the comparison first (`root::lowered_root`) |
| A frame whose leaf names an index the program does not hold fails the harness, and so does a leaf where a checked type expects a value | `vibra-conformance` `expression_root::a_leaf_of_an_unknown_index_and_a_leaf_at_a_value_fail_the_harness`, on frames written and read back; the frame itself, `vibra-host` `root_data::a_frame_is_read_as_written_on_one_line` and `bytes_that_are_no_frame_are_rejected_by_their_field` |
| After each run the live size is what the module values keep | `assert_three_leaves` of the two tests of the first line; `linked_hand_built_roots_agree_with_the_stepper` for both frames of every program; `misuse::a_descriptor_is_written_by_nexus_type_alone_and_of_a_closed_node` (`live` 0) |

## Pinned layout and version tests changed

| Test | Change |
| --- | --- |
| `vibra-nexus-bridge` `boundary::a_number_of_the_boundary_belongs_to_its_version` | `ABI_VERSION` 7 to 8 in its table |
| `vibra-nexus-bridge` `admission::a_program_built_for_another_abi_is_refused_by_the_launcher` | `(8, 7)` to `(9, 8)` |
| `vibra-nexus-bridge` `admission::the_previous_abi_is_refused_before_any_code_runs` | `PREVIOUS_ABI` 6 to 7, `(6, 7)` to `(7, 8)` |
| `vibra-nexus-bridge` `admission::a_descriptor_of_the_old_layout_is_refused_by_its_version` | `(2, 7)` to `(2, 8)` |
| `vibra-nexus-bridge` `admission::a_changed_descriptor_is_admitted_only_when_every_fact_holds` | the version 7 to 8 in its statement |
| `vibra-nexus-bridge` `hygiene::a_host_request_is_made_in_one_place` | the routine `nexus_type` after `nexus_plan` |
| `vibra-nexus-bridge` `misuse::random_misuse_never_panics_and_leaves_the_context_consistent` | one more routine in the random calls; its program has a type table |
| `vibra-exec` `kinds::NAMES` | 37 names to 39 |
| `vibra-exec` `inst_kinds::every_instruction_and_terminator_has_one_kind` | 12 instructions to 13 |
| `vibra-exec` `text` | the line `s5 = type t1` |
| `vibra-host` `root_data` | the node `@type` in the frame of every node |
| `vibra-conformance` `expression_root::linked_hand_built_roots_agree_with_the_stepper` | one more program; the kinds of node compared gain `type` |

The layout of `VibraProgram` did not change. The object of an expression
root now carries the type table of its result type; the object of a binary
target and of a test table carry an empty one, as before.

## Parity

No cell of `native-parity.tsv` and no row of `native-gaps.tsv` changed, and
no case failed on the stepper or on Windows at either quota. No inventory
cell moved, and the step added no form of the language, source diagnostic,
schema, registry row or manual page.

## Commands

The raw logs are in [runs/68](runs/68/summary.txt).

| Command | Exit | Count |
| --- | --- | --- |
| build of the `system` archive | 0 | |
| build of the `harness` archive | 0 | |
| `cargo test -p vibra-build --all-features` | 0 | 48 passed |
| `cargo test -p vibra-conformance --all-features differential` | 0 | 41 passed |
| `cargo test -p vibra-conformance --all-features coverage` | 0 | 27 passed |
| `cargo test --workspace --all-targets --all-features --no-fail-fast` | 0 | 3774 passed, 0 failed, 6 ignored |
| corpus runner | 0 | 1766 passed, 0 failed, 0 unknown, 0 unavailable; stepper and native 42 matched, 0 pending, 331 unavailable, 0 failed |
| `cargo fmt --all --check` | 0 | |
| `cargo clippy` for the host | 0 | |
| `cargo clippy` for `x86_64-unknown-linux-gnu` | 0 | |
| `cargo doc` with `-D warnings` | 0 | |
| boundary, registry, evidence and ambient-read tests | 0 | 46 passed |
| `git diff --check` | 0 | |

Every command ran with `--locked --offline`, on `b25405d0`. The first run
of the workspace command ended with exit -1 and a log cut inside its last
test binary, with no failed test recorded; the row is the second run of the
same command, which is whole. Its two `NOT RUN` lines are those of the
base: a directory target of other platforms, and a file exchange this
machine refuses.
