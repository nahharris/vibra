# Step 23 evidence: Descriptors

Step of v0.0.3 M1, [guide 23](../steps/23.md), X3-13. A program's type
descriptions are one verified table of the execution IR. The object carries
it, admission validates it as `Fact::Types`, and the context of a run holds
it before the first step. Nothing reads it yet: [68](../steps/68.md) adds
the values.

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `272ee813` |
| Branch | `m1/23-descriptors` |
| Spec sections | 02 Structural types; 06 Generic instantiation, Native execution (Admission) |
| Decisions | N56; the [descriptor design](../design/descriptors.md) |
| Target | `x86_64-pc-windows-msvc`; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper and native run |
| Runtime ABI | `ABI_VERSION` 6; `VibraProgram` 224 bytes |

## What was built

| Part | Where | Held by |
| --- | --- | --- |
| The table, its interner and the type an index resolves to | `vibra-exec` `types.rs` (`TypeRef`, `TypeForm`, `TypeNode`, `TypeHead`, `TypeInterner`, `resolve_type`) | `tests/it/types.rs` |
| Rule VT1, before any state of a function | `vibra-exec` `verify.rs`, eleven rejections, each a row of `RULES` under the kind `Types` | `tests/it/types.rs`, `kinds.rs`, `inst_kinds.rs`, `fuzz.rs` |
| The printed `heads` and `types` sections | `vibra-exec` `text.rs` | `tests/it/text.rs` |
| The table of a context | `vibra-nexus` `types.rs` (`TypeTable`, `TypeFault`), `Context::set_types`, `Run::types`, `Root::types` | `types::tests`, `entry::tests::the_type_table_is_installed_before_the_first_step` |
| The stepper installs it | `vibra-nexus-eval` `type_table`, `Evaluator::types`, `start` | `tests/it/types.rs` |
| The layout | `vibra-nexus-bridge` `abi.rs` (`VibraType`, `types` at 192, `type_components` at 208), the crate documentation | `hygiene::the_descriptor_has_the_documented_layout` |
| The emitted tables | `vibra-codegen` `descriptor.rs` (`vibra_types`, `vibra_type_components`) | `object_shape::the_descriptor_bytes_decode_to_the_program`, `admitted::the_emitted_descriptor_is_admitted` |
| The admission fact | `vibra-nexus-bridge` `admission.rs` (`Fact::Types`, after `Fact::Counts`; `Admitted::types`) | `tests/it/admission.rs` |
| The definition of the type table | `docs/spec/06-runtime.md`, Generic instantiation | review |

## Acceptance

| Requirement | Test |
| --- | --- |
| A repeated type is one index, distinct instantiations differ, and each resolves to the type it came from | `vibra-exec` `types::a_repeated_type_is_one_index_and_distinct_types_differ` and the resolve tests of that file |
| The verifier refuses each rejection vector by its own rule name, before any state of a function | `vibra-exec` `tests/it/types.rs` (the vectors of `refused_tables`, also with a frame of `u32::MAX` slots and with no block), `kinds.rs` |
| `Fact::Types` refuses the vectors, a bad form code, a gap, an overlap and a count past the component table, with the node, the value found and the value wanted, and nothing ran | `vibra-nexus-bridge` `admission::a_type_table_that_is_not_canonical_is_refused_by_its_node`, `atk_native_admission_table`, `the_first_mismatch_is_the_earlier_fact`; on the bytes of a built object, `vibra-codegen` `admitted::a_changed_type_table_of_a_built_object_is_refused` |
| A null address with a length, and an oversized table | `admission::a_length_is_checked_before_its_address_is_read`, two new positions |
| An object of ABI 5 is refused at `Fact::Abi` | `admission::the_previous_abi_is_refused_before_any_code_runs` |
| The fuzz covers the new fact | `admission::a_changed_descriptor_is_admitted_only_when_every_fact_holds`, with a statement of the rules over the rows that shares no code with admission |
| A program without a type is admitted with two empty tables | `admission::an_admitted_type_table_is_the_objects_node_for_node` |
| The emitted tables are the tables admission reads back, node for node, and the stepper's | `vibra-codegen` `admitted::the_emitted_descriptor_is_admitted` (program `typed`), `object_shape::the_descriptor_bytes_decode_to_the_program` |
| The verifier and the runtime hold a table to one set of rules | `vibra-nexus-eval` `types::the_verifier_and_the_runtime_refuse_the_same_tables`, `the_form_codes_and_the_limits_are_the_execution_irs` |
| The table is in the context before the first step | `vibra-nexus` `entry::tests::the_type_table_is_installed_before_the_first_step`; `vibra-nexus-eval` `types::the_stepper_installs_the_table_before_the_first_step`; `vibra-nexus-bridge` `admission::the_context_of_an_admitted_program_holds_its_type_table` |

## Pinned layout and version tests changed

| Test | Change |
| --- | --- |
| `vibra-nexus-bridge` `hygiene::the_descriptor_has_the_documented_layout` | 192 to 224 bytes; offsets 192 and 208; the layout of `VibraType` |
| `vibra-nexus-bridge` `boundary::a_number_of_the_boundary_belongs_to_its_version` | `ABI_VERSION` 5 to 6 in its table |
| `vibra-nexus-bridge` `admission::a_program_built_for_another_abi_is_refused_by_the_launcher` | `(6, 5)` to `(7, 6)` |
| `vibra-nexus-bridge` `admission::the_previous_abi_is_refused_before_any_code_runs` | `PREVIOUS_ABI` 4 to 5, `(4, 5)` to `(5, 6)` |
| `vibra-nexus-bridge` `admission::a_descriptor_of_the_old_layout_is_refused_by_its_version` | `(2, 5)` to `(2, 6)` |
| `vibra-nexus-bridge` `admission::FACTS`, `atk_native_admission_table` | nine facts, `type table` after the counts |
| `vibra-nexus-bridge` `admission::a_length_is_checked_before_its_address_is_read` | ten positions to twelve |
| `vibra-nexus-bridge` `admission::a_changed_descriptor_is_admitted_only_when_every_fact_holds` | the version 5 to 6 in its statement; two new mutations |
| `vibra-codegen` `object_shape::the_descriptor_layout_is_the_bridges` | 192 to 224, and `VibraType` |
| `vibra-codegen` `object_shape::the_descriptor_bytes_decode_to_the_program` | ten tables to twelve; the last field is `type_components` |
| `vibra-codegen` `totality::atk_native_instruction_parts`, `routine_table::the_table_has_one_row_for_each_generated_kind` and the audits of both crates | the kind `Types`, which has no arm and no routine |
| `vibra-exec` `kinds::NAMES` | 26 names to 37 |

The readers of an emitted object in `vibra-codegen` `tests/it/admitted.rs`
and `vibra-build` `tests/it/image.rs` read the two new tables.
`vibra-build` `root::the_object_of_every_slice_case_is_unchanged` compares
an object with one emitted beside it, and holds unchanged.

## Parity

No cell of `native-parity.tsv` and no row of `native-gaps.tsv` changed, and
no case failed on the stepper or on Windows at either quota.

`differential::the_whole_corpus_is_classified` and
`differential::every_windows_cell_says_what_native_code_did` fail at their
stale-cell assertion: `V2-TYPE-GENERIC-depth-associated-within` and
`V2-TYPE-GENERIC-depth-written-bound-within` match on both executors while
their cells say `pending v0.0.3-m1`. The cells are those of step 70 and the
failure is that of the integration base, which the report of step 71 names.
This step left them as they are.

## Commands

The raw logs are in [runs/23](runs/23/summary.txt).

| Command | Exit | Count |
| --- | --- | --- |
| build of the `system` archive | 0 | |
| build of the `harness` archive | 0 | |
| `cargo test -p vibra-build --all-features` | 0 | 44 passed |
| `cargo test -p vibra-conformance --all-features differential` | 101 | 38 passed, 2 failed (the stale cells above) |
| `cargo test -p vibra-conformance --all-features coverage` | 0 | 26 passed |
| `cargo test --workspace --all-targets --all-features --no-fail-fast` | 101 | 3716 passed, 2 failed (the same two), 6 ignored |
| corpus runner | 0 | 1762 passed, 0 failed, 0 unknown, 0 unavailable; stepper and native 26 matched, 2 pending, 341 unavailable, 0 failed |
| `cargo fmt --all --check` | 0 | |
| `cargo clippy` for the host | 0 | |
| `cargo clippy` for `x86_64-unknown-linux-gnu` | 0 | |
| `cargo doc` with `-D warnings` | 0 | |
| boundary, registry, evidence and ambient-read tests | 0 | 46 passed |
| `git diff --check` | 0 | |

Every command ran with `--locked --offline`. The first seven ran on
`8cdf1dd0`. The rest ran one commit later, which differs in two lint
changes of tests, and `vibra-nexus` and `vibra-exec` were rerun there (68
and 55 passed).