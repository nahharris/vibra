//! The gap inventory, `conformance/native-gaps.tsv`, against the lists its
//! rows are taken from.
//!
//! [`enumeration`] reads each kind's names from the code or the document that
//! owns them, and [`Truth`] asks the code whether a cell is true. [`faults`]
//! compares the file with both and names every difference by kind and name, so
//! a gap can be neither dropped nor claimed to be closed.
//!
//! Two kinds have no list in the code. The requirements of item 13 of chapter
//! 07's required coverage are the parts of [`ITEM_13`], whose text must be the
//! item's, word for word. The tests of the remainder list come from its
//! document, [`HOMES`] names the successors of those that have one, and
//! [`TARGET_HOMES`] those of a test that every platform must pass for itself.
//!
//! A form the lowering refuses is no gap of a program: no source has one.
//! [`DEFENSIVE`] names each with the tests that construct it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::OnceLock;

use vibra_build::{BuildError, Target, build_object, native_target};
use vibra_conformance::differential::{self, Executables, Executor, Observed, Quota};
use vibra_conformance::parity::{
    Column, GAP_OWNERS, GAPS_HEADER, GapConflict, GapKind, Gaps, Inventory,
    NATIVE_BUILD_OWNER, NATIVE_POSIX_OWNER, NATIVE_WINDOWS_OWNER, PARITY_HEADER,
    ParityError, Support, gaps_path, parity_path, pending_owner,
};
use vibra_conformance::{
    Case, CaseStatus, ConformanceOperation, ConformanceProfile, ConformanceRunner,
    Corpus, Verdict, standard_dispatcher, workspace_root,
};
use vibra_exec::INTRINSIC_ROWS;
use vibra_host::recipe::{PROVIDERS, Provider};
use vibra_host::system::has_driver;
use vibra_ir::external::host::{HostInterface, HostOp, HostType, TestWorldOp};
use vibra_ir::external::{CompilerIntrinsic, NATIVE_ROWS};
use vibra_lower::{LowerError, form, lower_with_leaves};
use vibra_workspace::run::prepare_target;
use vibra_workspace::{Discovery, Expectations, Mode, RealTree, SourceSnapshot};

use super::{World, coverage_item, read};
use crate::support::{
    NOT_OBSERVED, committed_index, no_link_tools, scratch_directory, unavailable_root,
};
use crate::targets::{leaves, project, target};

/// A case every executor runs.
const RUN_CASE: &str = "V2-RUNTIME-slice-reads-twice";
/// An `interpret` case whose every form the slice has, and whose result type
/// the harness renders: the control case of its operation, as [`RUN_CASE`] is
/// of `workspaceRun`.
const ROOT_CASE: &str = "V2-TYPE-INFER-literal-suffix";
/// An `interpret` case whose root builds a product: the empty tuple.
const PRODUCT_CASE: &str = "V2-TYPE-NOMINAL-empty-tuple";
/// A `workspaceTest` case whose tests reach only what the slice has: the
/// control case of its operation.
const TEST_CASE: &str = "V2-PROJECT-test-order";
/// The operation whose root the stepper and the linked process both run.
const ROOT_OPERATION: &str = "interpret";
/// An `interpret` case that omits a labelled argument.
const DEFAULT_CASE: &str = "V2-SRC-CALLS-default-dict";

/// The forms of [`form::REFUSED`], each with the tests that construct a
/// program of the checked IR that has it and hold the lowering to its refusal.
/// The documentation of each form says why no checked source has one.
const DEFENSIVE: &[(&str, &[&str])] = &[
    (form::OTHER_DICT_KEY, &["first_forms_and_refusals"]),
    (
        form::OTHER_LITERAL,
        &[
            "the_refusal_is_the_first_form",
            "a_refused_form_is_unavailable_and_emits_nothing",
        ],
    ),
    (
        form::OTHER_PATTERN,
        &[
            "atk_native_refused_before_lowering",
            "slice_irrefutable_let_is_a_one_arm_match_distinguished_from_multi_arm_match",
        ],
    ),
    (
        form::DYNAMIC_CONTRACT,
        &["a_binder_inside_a_choice_refuses_the_contract_call"],
    ),
];

/// A piece of item 13.
enum Part {
    /// Words that state no requirement of their own.
    Glue(&'static str),
    /// The words of one requirement, its row, and the tests that meet it on
    /// each platform with native code. None means that the row is a gap there.
    Requirement(&'static str, &'static str, &'static [&'static str]),
}

use Part::{Glue, Requirement};

/// Item 13 of the required coverage, requirement by requirement.
///
/// The import graph of a program has no cycle, so a cross-module tail call
/// repeats only through an indirect callee: its tests are those of indirect
/// calls whose callees alternate between two modules.
const ITEM_13: &[Part] = &[
    Glue("**Runtime and native.** Tail calls through"),
    Requirement(
        "direct,",
        "tailCallDirect",
        &[
            "tail_transfer_has_constant_space",
            "bounded_tail_transfers_keep_the_frame_count_and_the_live_size_bounded",
        ],
    ),
    Requirement(
        "indirect,",
        "tailCallIndirect",
        &[
            "tail_recursion_through_a_value_has_the_same_peak_at_both_depths",
            "native_tail_recursion_through_a_value_has_the_same_peak_at_both_depths",
        ],
    ),
    Requirement(
        "and cross-module callees,",
        "tailCallCrossModule",
        &[
            "tail_recursion_through_a_value_has_the_same_peak_at_both_depths",
            "native_tail_recursion_through_a_value_has_the_same_peak_at_both_depths",
        ],
    ),
    Requirement(
        "closures,",
        "tailCallClosure",
        &[
            "tail_recursion_through_a_value_has_the_same_peak_at_both_depths",
            "native_tail_recursion_through_a_value_has_the_same_peak_at_both_depths",
            "a_tail_call_through_the_last_reference_keeps_the_callee_and_its_captures",
        ],
    ),
    Requirement(
        "interface members,",
        "tailCallInterfaceMember",
        &[
            "a_tail_call_replaces_the_activation_whatever_its_callee",
            "a_tail_await_replaces_the_activation_whatever_its_callee",
            "native_calls_in_tail_position_reuse_their_activation_whatever_the_callee",
            "native_awaits_in_tail_position_reuse_their_activation_whatever_the_callee",
        ],
    ),
    Requirement(
        "and `return await`",
        "tailCallReturnAwait",
        &[
            "native_tail_awaits_reuse_their_activation",
            "tail_awaits_run_in_constant_space",
            "a_deep_tail_chain_follows_the_reference",
        ],
    ),
    Glue("reuse their activation for at least 100,000 transfers."),
    Requirement(
        "Non-tail recursion 100,000 deep completes within context memory, with no \
         native stack frame per activation.",
        "nonTailRecursion",
        &["non_tail_recursion_a_hundred_thousand_deep_completes_natively"],
    ),
    Requirement(
        "Unbounded recursion ends in the memory host event.",
        "memoryHostEvent",
        &[
            "a_recursion_with_no_base_case_is_the_host_event_natively",
            "finite_recursion_recovers_with_more_memory_natively",
            "an_allocating_loop_keeps_live_and_peak_storage_constant_natively",
        ],
    ),
    Requirement(
        "Deep release is iterative;",
        "iterativeRelease",
        &[
            "a_value_nested_a_hundred_thousand_deep_releases_without_stack",
            "a_value_nested_a_hundred_thousand_deep_is_dropped_natively",
        ],
    ),
    Requirement(
        "live and peak storage are accounted at counts that differ by ten;",
        "storageAccounting",
        &[
            "an_allocating_loop_has_a_live_size_that_does_not_grow_with_its_iterations",
            "an_allocating_loop_keeps_live_and_peak_storage_constant_natively",
        ],
    ),
    Requirement(
        "module values initialize once per run.",
        "moduleValueOnce",
        &[
            "two_reads_enter_one_initializer",
            "a_module_value_is_initialized_once_however_often_it_is_read",
        ],
    ),
    Glue("A pending"),
    Requirement(
        "`ensures … else`",
        "pendingEnsuresElse",
        &["a_pending_exit_guard_prevents_the_tail_transfer"],
    ),
    Requirement(
        "or widening",
        "pendingWidening",
        &[
            "reboxing_and_widening_keep_one_activation_and_no_other_ending_does",
            "native_reboxing_and_widening_keep_one_activation",
        ],
    ),
    Glue("prevents a tail transfer. A built executable"),
    Requirement(
        "exits with the four fixed statuses of its platform for its own endings",
        "exitStatuses",
        &[
            "atk_native_exit_status_linked",
            "a_linked_executable_ends_in_the_trap_and_the_span_of_its_origin",
        ],
    ),
    Requirement(
        "and passes application codes through;",
        "applicationCodes",
        &["the_first_executable_exits_with_the_programs_code"],
    ),
    Requirement(
        "invocation ordinals",
        "invocationOrdinals",
        &["slice_agrees", "lowered_positions_follow_the_reference"],
    ),
    Requirement(
        "and source origins",
        "sourceOrigins",
        &["slice_agrees", "atk_native_trap_origin"],
    ),
    Glue("agree across executors;"),
    Requirement(
        "an interface value round trips through `@value.v2` with its held type,",
        "interfaceValueRoundTrip",
        &[
            "interface_values_match_on_both_executors",
            "an_interface_node_is_converted_at_the_type_its_leaf_names",
        ],
    ),
    Requirement(
        "and one holding a callable gives the observation error.",
        "callableObservationError",
        &["hidden_values_fail_observation_on_both_executors"],
    ),
];

/// The requirements of [`ITEM_13`]: each row's name with its tests.
fn requirements() -> impl Iterator<Item = (&'static str, &'static [&'static str])> {
    ITEM_13.iter().filter_map(|part| match part {
        Glue(_) => None,
        Requirement(_, name, tests) => Some((*name, *tests)),
    })
}

/// The document that lists the tests without a mechanical successor.
const REMAINDER: &str = "docs/roadmap/nexus/x2-01-remainder.md";

/// The tests of the remainder list that have a successor, with the tests that
/// assert the same of the current code. Every other test of the list is a row.
const HOMES: &[(&str, &[&str])] = &[
    (
        "an_indirect_call_evaluates_its_callee_once_before_its_operands",
        &[
            "the_callee_of_an_indirect_call_is_evaluated_once_before_its_operands",
            "a_call_of_a_value_fills_only_omitted_labels",
            "indirect_defaults_run_once_in_label_order_after_written_operands",
            "an_early_return_drops_the_held_callee_and_skips_later_arguments",
            "atk_native_submit_once_quota_one",
        ],
    ),
    (
        "every_operation_of_every_integer_type_agrees_across_the_executors",
        &[
            "every_vector_of_every_integer_row_matches_through_the_context",
            "integer_conversion_boundaries",
            "integer_conversions_on_every_executor",
        ],
    ),
    (
        "each_operation_lowers_balanced_and_answers_in_both_executors",
        &[
            "compare_answers_less_equal_and_greater_on_every_executor",
            "checked_arithmetic_returns_typed_results_on_every_executor",
            "integer_conversions_on_every_executor",
        ],
    ),
    (
        "division_and_remainder_test_the_divisor_and_trap_with_no_origin",
        &["checked_arithmetic_at_each_width", "atk_native_trap_origin"],
    ),
    (
        "a_zero_divisor_traps_in_every_executor_for_every_type",
        &["checked_arithmetic_returns_typed_results_on_every_executor"],
    ),
    (
        "code_that_cannot_run_is_lowered_and_discarded",
        &[
            "divergence_only_continuing_arms_supply_a_value",
            "divergence_dead_definition_cannot_supply_a_live_read",
            "divergence_selects_only_the_live_procedure",
            "divergence_matches_on_both_executors",
        ],
    ),
    (
        "an_if_evaluates_only_the_selected_arm",
        &[
            "selected_variants_match_on_both_executors",
            "an_if_checks_both_edges_but_runs_only_one",
        ],
    ),
    (
        "a_completed_run_is_read_from_its_dump",
        &["the_status_of_a_native_run_is_the_one_of_its_ending"],
    ),
    (
        "a_truncated_dump_is_unobserved_never_matched",
        &["a_malformed_output_is_a_failure"],
    ),
    // The two sources of a value are the store of the stepper and the frame of
    // a linked process, read by one conversion at the checked type.
    (
        "the_two_sources_read_the_same_value",
        &["the_scalar_roots_match_on_native_code_at_both_quotas"],
    ),
    (
        "a_dump_that_was_cut_off_is_not_observable",
        &[
            "a_malformed_output_is_a_failure",
            "an_injected_frame_is_read_under_its_closed_schema",
        ],
    ),
    (
        "a_linked_demo_runs_as_an_exe",
        &["the_cases_exit_as_their_expectations_say"],
    ),
    ("linked_programs_agree_with_the_stepper", &["slice_agrees"]),
    (
        "linked_hand_built_programs_agree_with_the_stepper",
        &["linked_hand_built_roots_agree_with_the_stepper"],
    ),
    (
        "the_world_path_is_a_relative_vibon_file_of_the_case",
        &["the_world_path_is_a_relative_file_of_the_case"],
    ),
    (
        "a_link_failure_reports_the_command_and_the_linker_output",
        &["a_link_that_fails_has_its_status_and_output_and_leaves_no_executable"],
    ),
    (
        "the_link_command_is_the_recorded_one",
        &["the_link_command_is_the_recorded_literal_list"],
    ),
    (
        "the_entry_outcome_is_computed_from_the_entry_result_type",
        &["no_variant_of_a_result_decides_how_an_entry_ended"],
    ),
    (
        "the_slice_cannot_express_an_err_entry_yet",
        &["no_variant_of_a_result_decides_how_an_entry_ended"],
    ),
    (
        "literals_are_scalars_constants_and_bool_enums",
        &["values_alone_and_nested"],
    ),
    (
        "a_sequence_evaluates_in_order_and_drops_what_it_discards",
        &["forms_in_each_position"],
    ),
    (
        "variables_are_read_from_parameters_and_bindings",
        &["forms_in_each_position"],
    ),
    (
        "a_let_binds_for_the_rest_of_the_body_and_a_discard_is_dropped",
        &["forms_in_each_position"],
    ),
    (
        "a_direct_call_passes_its_operands_and_returns_its_result",
        &["call_positions_and_fallback"],
    ),
    (
        "return_leaves_the_activation_and_releases_what_it_holds",
        &["call_positions_and_fallback"],
    ),
    (
        "a_module_value_is_evaluated_once_on_its_first_read",
        &["two_reads_enter_one_initializer"],
    ),
    (
        "a_host_operation_happens_once_with_its_operands_borrowed",
        &["a_host_member_is_one_transfer_on_its_receiver"],
    ),
    (
        "a_host_call_carries_the_origin_of_its_source_span",
        &["atk_native_trap_origin"],
    ),
    (
        "a_module_function_used_as_a_value_is_called_through_its_wrapper",
        &["a_module_function_as_a_value_is_called_through_its_wrapper"],
    ),
    (
        "a_closure_reads_its_captures_and_its_parameters",
        &["a_closure_reads_its_captures_and_its_parameters_on_each_call"],
    ),
    (
        "a_hundred_thousand_tail_calls_run_in_bounded_frames_and_live_size",
        &["tail_transfer_has_constant_space"],
    ),
    (
        "a_hundred_thousand_tail_calls_through_a_function_value_stay_bounded",
        &[
            "tail_recursion_through_a_value_has_the_same_peak_at_both_depths",
            "native_tail_recursion_through_a_value_has_the_same_peak_at_both_depths",
            "bounded_tail_transfers_keep_the_frame_count_and_the_live_size_bounded",
        ],
    ),
    (
        "a_tail_call_lowers_to_a_tail_transfer_for_every_kind_of_callee",
        &[
            "a_tail_call_replaces_the_activation_whatever_its_callee",
            "a_tail_await_replaces_the_activation_whatever_its_callee",
        ],
    ),
    (
        "a_form_outside_the_slice_is_not_lowered_and_names_the_form",
        &["the_refusal_is_the_first_form"],
    ),
    (
        "every_lowered_program_verifies",
        // The complete target run verifies each lowered program before
        // stepping it. The read-only host probe samples one case per
        // execution operation and cannot establish corpus-wide coverage.
        &[
            "atk_parity_inventory_complete",
            "a_run_qualifies_the_target_of_this_host_alone",
            "each_target_has_one_runner_of_a_stated_version",
        ],
    ),
    (
        "lowering_is_deterministic",
        &["atk_native_object_deterministic"],
    ),
    (
        "frames_are_as_small_as_a_simple_allocator_gives",
        &["atk_native_lower_iterative"],
    ),
    (
        "the_linked_fixture_equals_the_interpreter_on_result_trap_origin_and_trace",
        &["slice_agrees"],
    ),
    (
        "quota_one_has_one_stdout_event_and_yields_at_every_checkpoint",
        &["atk_native_quota_invariance"],
    ),
    (
        "peak_frames_and_live_size_do_not_grow_with_the_loop_count",
        &["bounded_tail_transfers_keep_the_frame_count_and_the_live_size_bounded"],
    ),
    (
        "a_program_mutated_after_verification_is_rejected_by_verify",
        &[
            "verified_wraps_exactly_the_programs_that_verify",
            "invalid_execution_ir_is_rejected_before_it_runs",
        ],
    ),
    (
        "an_object_with_another_abi_is_refused_by_the_launcher",
        &["a_program_built_for_another_abi_is_refused_by_the_launcher"],
    ),
    (
        "a_descriptor_naming_an_unknown_symbol_is_refused",
        &["a_program_naming_an_unknown_symbol_is_refused_by_the_launcher"],
    ),
    (
        "the_written_meaning_agrees_with_the_shared_vectors_on_the_edges",
        &["every_vector_of_the_plain_integer_operations_matches"],
    ),
    (
        "the_other_numeric_operations_are_not_lowered_and_name_the_form",
        &["unsupported_intrinsic_refused_before_emission"],
    ),
    (
        "the_runtime_names_each_operation_as_the_execution_ir_does",
        &["each_scalar_operation_is_stepped_as_the_runtime_operation_of_its_name"],
    ),
    (
        "the_table_names_every_executable_case_once",
        &["atk_parity_inventory_complete"],
    ),
    (
        "a_pending_cell_names_a_package_of_the_plan",
        &["atk_parity_inventory_complete"],
    ),
    (
        "every_form_the_lowering_refuses_has_an_owning_package",
        &[
            "atk_native_gaps_complete",
            "every_gap_has_an_owner",
            "every_refused_form_is_constructed_and_reached_by_no_case",
        ],
    ),
    (
        "the_checking_logic_reports_a_wrong_cell_and_its_reason",
        &["a_cell_is_held_to_what_the_stepper_did"],
    ),
    (
        "the_cells_have_two_forms_and_no_third",
        &["atk_parity_inventory_complete"],
    ),
    (
        "the_windows_checking_logic_reports_a_wrong_cell_and_a_row_that_should_move",
        &["atk_parity_matched_must_match"],
    ),
    (
        "every_windows_row_matches_its_linked_executable",
        &["a_run_qualifies_the_target_of_this_host_alone"],
    ),
    (
        "a_cell_that_matches_but_is_marked_pending_fails",
        &["a_pending_cell_of_any_target_is_named_by_target_and_case"],
    ),
    // The interpreter has code of its own for a native, so both are held to the
    // same independent vectors (06 "Native implementations"): its half is the
    // test that every row of the registry runs them.
    (
        "every_arm_of_the_interpreters_native_dispatch_calls_the_native_code",
        &[
            "every_row_of_the_table_is_implemented",
            "every_registry_row_has_a_test_named_after_its_wire_symbol",
        ],
    ),
    (
        "no_native_has_a_second_implementation_in_the_interpreter",
        &[
            "native_vectors",
            "every_registry_row_has_a_test_named_after_its_wire_symbol",
        ],
    ),
    (
        "the_manifest_native_list_is_exactly_the_registry_natives",
        &["the_bound_symbols_are_the_manifest_s_lists"],
    ),
    (
        "the_import_table_names_the_native_imports_and_the_looping_primitive_rows",
        &["every_native_row_is_a_pure_row_of_the_registry_once"],
    ),
    (
        "a_manifest_that_lists_a_native_the_toolchain_does_not_implement_is_a_provenance_defect",
        &["a_native_symbol_is_a_fault"],
    ),
    (
        "the_default_world_and_a_full_world_are_canonical",
        &["every_corpus_input_formats_idempotently_and_keeps_its_tokens"],
    ),
    ("an_audit_trace_is_canonical", &["a_trace_round_trips"]),
    (
        "the_io_module_is_canonical_source",
        &["every_module_formats_canonically"],
    ),
    (
        "the_standard_library_manifest_is_canonical_and_the_formatter_is_idempotent_over_it",
        &["the_manifest_round_trips_through_the_formatter"],
    ),
    (
        "a_workspace_case_may_name_a_host_world_and_the_loader_keeps_the_path",
        &["a_host_world_belongs_only_to_run_and_test_cases"],
    ),
    (
        "only_workspace_run_and_workspace_test_take_a_host_world",
        &["a_host_world_belongs_only_to_run_and_test_cases"],
    ),
    (
        "a_case_with_a_valid_world_loads_a_fresh_copy_each_time",
        &["each_run_has_a_fresh_world"],
    ),
    (
        "a_malformed_world_is_reported_once_per_diagnostic_at_the_document",
        &["each_fault_of_a_malformed_world_is_reported_once_at_its_document"],
    ),
    (
        "a_malformed_world_fails_its_case_and_not_the_corpus",
        &["a_malformed_world_fails_its_case_and_no_other"],
    ),
    // The three orderings at every width, in the runtime and through the
    // lowering on both executors of the slice.
    (
        "compare_answers_less_equal_and_greater_in_every_executor",
        &[
            "compare_answers_less_equal_and_greater_on_every_executor",
            "every_vector_of_every_integer_row_matches_through_the_context",
            "integers_at_their_limits_through_every_row",
        ],
    ),
    (
        "the_checker_still_rejects_what_has_no_such_operation",
        &["the_checker_rejects_what_an_integer_type_has_no_operation_for"],
    ),
    // The demo of v0.0.3 M1 is the fixture in the current language: one count of
    // a thousand rounds, one program in two worlds, and a variant whose division
    // by zero is a typed error and no trap.
    (
        "the_committed_fixture_is_the_template_at_one_thousand_rounds",
        &["the_demo_is_its_template_at_a_thousand_rounds_of_flat_frames"],
    ),
    (
        "the_fixture_case_of_the_corpus_is_the_example",
        &[
            "the_two_worlds_of_the_demo_run_one_program",
            "the_demo_matches_in_both_worlds_on_every_executor",
        ],
    ),
    (
        "the_division_variant_differs_from_the_fixture_only_in_the_test_of_its_loop",
        &["the_typed_division_variant_differs_only_in_the_test_of_its_loop"],
    ),
];

/// The tests of the remainder list whose successor is one test for each target,
/// which says nothing of a target it did not run on. Each keeps a row, whose
/// cell a run on that platform closes.
const TARGET_HOMES: &[(&str, &[&str])] = &[(
    "the_output_path_may_contain_spaces_and_non_ascii",
    &[
        "smoke_windows_paths",
        "smoke_linux_paths",
        "smoke_macos_paths",
    ],
)];

/// The tests of the remainder list, in its order.
fn remainder() -> Vec<String> {
    let names: Vec<String> = read(REMAINDER)
        .lines()
        .filter_map(|line| {
            let (file, test) = line.strip_prefix("| `")?.split_once("` | `")?;
            file.ends_with(".rs")
                .then(|| test.split('`').next().unwrap_or_default().to_owned())
        })
        .collect();
    assert!(!names.is_empty(), "{REMAINDER} lists tests");
    names
}

/// The case `id` of the corpus.
fn case(id: &str) -> &'static Case {
    World::get()
        .corpus
        .cases()
        .iter()
        .find(|case| case.manifest().id == id)
        .unwrap_or_else(|| panic!("the corpus has `{id}`"))
}

/// The executable operations of the corpus, each with one of its cases:
/// [`RUN_CASE`], [`ROOT_CASE`] and [`TEST_CASE`] for their own operations, so
/// that no form of the case decides what an executor says of the operation,
/// and the first case for another. The parity inventory lists every
/// executable case, so its rows name them all.
fn executable_operations() -> BTreeMap<&'static str, &'static Case> {
    let inventory = Inventory::from_path(parity_path()).expect("the inventory reads");
    let mut operations = BTreeMap::new();
    let chosen = [case(RUN_CASE), case(ROOT_CASE), case(TEST_CASE)];
    for case in chosen.into_iter().chain(World::get().corpus.cases()) {
        let manifest = case.manifest();
        if inventory.get(&manifest.id).is_some() {
            operations
                .entry(manifest.operation.as_str())
                .or_insert(case);
        }
    }
    operations
}

fn assert_installed_build_inventory() {
    let cli = std::path::Path::new(env!("CARGO_BIN_EXE_vibra-conformance"))
        .with_file_name(format!("vibra{}", std::env::consts::EXE_SUFFIX));
    let output = std::process::Command::new(cli)
        .args(["--format", "json", "help"])
        .output()
        .expect("installed CLI help");
    assert!(output.status.success(), "{output:?}");
    let doc: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    vibra_schema::validate_command_result(&doc).unwrap();
    let capabilities = doc["payload"]["capabilities"]
        .as_array()
        .expect("capabilities");
    let mut builds = capabilities.iter().filter(|row| row["command"] == "build");
    let build = builds.next().expect("build capability");
    assert!(builds.next().is_none(), "duplicate build capability");
    assert_eq!(build["supported"], true);
    assert_eq!(build["operations"], serde_json::json!(["workspaceBuild"]));
    assert_eq!(build["profiles"], serde_json::json!(["nativeV1"]));
    // The public build operation has no MCP counterpart or command alias.
    let mut servers = capabilities.iter().filter(|row| row["command"] == "mcp");
    let server = servers.next().expect("mcp capability");
    assert!(servers.next().is_none(), "duplicate mcp capability");
    assert_eq!(server["operations"], serde_json::json!([]));
    for row in capabilities {
        let operations = row["operations"].as_array().expect("operations");
        if operations
            .iter()
            .any(|operation| operation == "workspaceBuild")
        {
            assert_eq!(row["command"], "build", "{row}");
        }
    }
}

/// The commands that make an executable for a target triple, each with whether
/// `vibra` supports it: the lines of the command table that take `--target`.
fn build_commands() -> BTreeMap<String, bool> {
    let table = read("crates/vibra-cli/src/inventory.rs");
    table
        .split("\n    Line {\n")
        .skip(1)
        .filter_map(|line| line.split_once("\n    },").map(|(line, _)| line))
        .filter(|line| line.contains("name = \"--target\""))
        .map(|line| {
            let words = line
                .split_once("words: &[")
                .and_then(|(_, rest)| rest.split_once(']'))
                .map(|(words, _)| words.replace(['"', ','], ""))
                .expect("a line has words");
            let supported = line.lines().any(|field| {
                field
                    .trim_start()
                    .strip_prefix("supported: ")
                    .is_some_and(|value| value != "false,")
            });
            (words, supported)
        })
        .collect()
}

/// The names of `kind`, read from the list that owns them.
fn enumeration(kind: GapKind) -> Vec<String> {
    match kind {
        GapKind::Form => form::SLICE.iter().map(|name| (*name).to_owned()).collect(),
        GapKind::Intrinsic => CompilerIntrinsic::all()
            .into_iter()
            .map(CompilerIntrinsic::symbol)
            .collect(),
        GapKind::NativeRow => NATIVE_ROWS.iter().map(|row| row.name()).collect(),
        GapKind::HostOperation => HostOp::ALL
            .iter()
            .map(|operation| operation.symbol())
            .chain(TestWorldOp::ALL.iter().map(|operation| operation.symbol()))
            .map(str::to_owned)
            .collect(),
        GapKind::Interface => HostInterface::ALL
            .iter()
            .map(|interface| interface.owner().path())
            .collect(),
        GapKind::Provider => PROVIDERS
            .iter()
            .flat_map(|row| {
                let kinds = row.resource_kinds.iter().map(|kind| kind.atom());
                std::iter::once(row.provider.atom()).chain(kinds)
            })
            .map(str::to_owned)
            .collect(),
        GapKind::Coverage => requirements().map(|(name, _)| name.to_owned()).collect(),
        GapKind::Operation => executable_operations()
            .into_keys()
            .map(str::to_owned)
            .collect(),
        GapKind::Command => build_commands().into_keys().collect(),
        GapKind::Suite => remainder()
            .into_iter()
            .filter(|test| HOMES.iter().all(|(old, _)| old != test))
            .collect(),
    }
}

/// The names of every kind.
type Lists = BTreeMap<GapKind, BTreeSet<String>>;

fn lists() -> Lists {
    GapKind::ALL
        .iter()
        .map(|&kind| (kind, enumeration(kind).into_iter().collect()))
        .collect()
}

/// What the code answers when it is asked whether a cell is true.
struct Truth {
    recipe: fn(CompilerIntrinsic) -> Option<vibra_lower::Expansion>,
    commands: BTreeMap<String, bool>,
    /// Whether the executor that was asked runs each operation.
    operations: BTreeMap<&'static str, bool>,
    /// The host operations a program of the slice can perform.
    performed: BTreeSet<&'static str>,
    /// The platform the executor answers for: the host's, when the host has a
    /// native target.
    native: Option<Column>,
    /// The platforms the build refuses ([`refused`]).
    refused: Vec<Column>,
}

impl Truth {
    /// Asks native code about the column of this host. A host without a native
    /// target has no such column: its build refuses its own platform.
    fn new() -> Self {
        match native_target() {
            Ok(_) => {
                let truth = Self::of(Executor::Native, Column::host(), true);
                // Never let the source table alone qualify the host. The
                // synthetic columns in asking() cannot run a foreign CLI.
                assert_eq!(truth.commands.get("build"), Some(&true));
                assert_installed_build_inventory();
                let control = case("V2-TOOL-build-default");
                let manifest = control.manifest();
                assert_eq!(manifest.operation.as_str(), "workspaceBuild");
                assert_eq!(manifest.expectations.verdict, Verdict::Accepted);
                let report = ConformanceRunner::new(standard_dispatcher())
                    .without_cache()
                    .run_case(control);
                assert_eq!(report.status, CaseStatus::Passed, "{report:?}");
                assert_eq!(report.provided_profile, Some(ConformanceProfile::NativeV1));
                truth
            }
            Err(_) => Self::of(Executor::Stepper, Column::host(), false),
        }
    }

    /// Asks `executor` as a host of `column` that has a native target does.
    fn asking(executor: Executor, column: Column) -> Self {
        Self::of(executor, Some(column), true)
    }

    /// Asks `executor` for the operations it runs. The stepper answers for
    /// native code: the two run the same operations, each the control case of
    /// its operation, and refuse every other in one place, before either looks
    /// at the case. `host` is the column of the host, and `linked` says whether
    /// it has a native target.
    fn of(executor: Executor, host: Option<Column>, linked: bool) -> Self {
        let directory = scratch_directory("operations");
        let executables = Executables::new(directory.clone()).without_cache();
        let operations = executable_operations()
            .into_iter()
            .map(|(name, case)| {
                let answer = runs(case, executor, &executables);
                (name, answer.unwrap_or_else(|reason| panic!("{reason}")))
            })
            .collect();
        std::fs::remove_dir_all(directory).expect("the executable is removed");
        Self {
            recipe: vibra_lower::expansion,
            commands: build_commands(),
            operations,
            performed: performed(),
            native: host.filter(|_| linked),
            refused: refused(host, linked, emitted_platforms()),
        }
    }

    /// Whether native code supports the element `name` of `kind` on `column`,
    /// or `None` when this host cannot tell: the platform is another one, whose
    /// own host links for it.
    fn supported(&self, kind: GapKind, name: &str, column: Column) -> Option<bool> {
        if self.native == Some(column) {
            self.on_native(kind, name)
        } else {
            self.refused.contains(&column).then_some(false)
        }
    }

    fn on_native(&self, kind: GapKind, name: &str) -> Option<bool> {
        match kind {
            GapKind::Form => Some(form::SLICE.contains(&name)),
            GapKind::Intrinsic => CompilerIntrinsic::all()
                .into_iter()
                .find(|row| row.symbol() == name)
                .map(|row| {
                    INTRINSIC_ROWS.contains(&row) || (self.recipe)(row).is_some()
                }),
            GapKind::NativeRow => {
                Some(INTRINSIC_ROWS.iter().any(|row| row.symbol() == name))
            }
            GapKind::HostOperation => Some(self.performed.contains(name)),
            GapKind::Interface => launched(|provider| {
                let types = provider.row().grant_types.iter();
                types.copied().any(|issued| issued.owner().path() == name)
            }),
            GapKind::Provider => launched(|provider| {
                let mut kinds = provider.row().resource_kinds.iter();
                provider.atom() == name || kinds.any(|kind| kind.atom() == name)
            }),
            GapKind::Coverage => Some(
                requirements()
                    .any(|(required, tests)| required == name && !tests.is_empty()),
            ),
            GapKind::Operation => self.operations.get(name).copied(),
            GapKind::Command => self.commands.get(name).copied(),
            GapKind::Suite => Some(TARGET_HOMES.iter().any(|(old, _)| *old == name)),
        }
    }
}

/// The symbols of the host operations a program of the slice can perform: the
/// execution IR has the row, and the program can make an operand of each
/// parameter's type.
///
/// An operand is written in the source, is the result of an intrinsic the
/// execution IR has, or is the result of another operation the program
/// performed, so the answer is the least set closed under performing one more.
fn performed() -> BTreeSet<&'static str> {
    let mut made: BTreeSet<String> = INTRINSIC_ROWS
        .iter()
        .map(|row| row.signature().1.spelling(&[]))
        .collect();
    let rows = || {
        vibra_exec::HOST_ROWS
            .iter()
            .map(|operation| operation.row())
    };
    for parameter in rows().flat_map(|row| row.parameters) {
        if is_written(parameter.ty) {
            made.insert(parameter.ty.spelling());
        }
    }
    let mut performed = BTreeSet::new();
    loop {
        let before = performed.len();
        for row in rows() {
            let mut parameters = row.parameters.iter();
            if parameters.all(|parameter| made.contains(&parameter.ty.spelling())) {
                performed.insert(row.symbol);
                made.insert(row.ok.spelling());
            }
        }
        if performed.len() == before {
            performed.extend(TestWorldOp::ALL.into_iter().map(TestWorldOp::symbol));
            return performed;
        }
    }
}

/// Whether the lowering takes a program that writes a value of `ty`.
fn is_written(ty: HostType) -> bool {
    let value = match ty {
        HostType::Str => "let _ be \"a\" endlet",
        HostType::Bytes => "let _ be Bytes([65u8]) endlet",
        HostType::U64 => "let _ be 10u64 endlet",
        HostType::RelativePath => {
            "let Result.ok(value: _) be RelativePath([\"a.txt\"]) endlet"
        }
        other => panic!(
            "no way to write a value of `{}` is stated here",
            other.spelling()
        ),
    };
    let target = target(
        &project("", "[=]"),
        &format!(
            "use @std.fs.RelativePath enduse
            use @std.process.ExitCode enduse
            proc main returns code: ExitCode
              do {value} return ExitCode(0u8) endproc"
        ),
    );
    match lower_with_leaves(&target.program, &leaves(&target)) {
        Ok(_) => true,
        Err(LowerError::Refused(..)) => false,
        Err(error) => panic!("{error}"),
    }
}

/// Whether the launcher admits a leaf of a provider `chosen` picks: it refuses
/// the plan of a provider that has no driver. The answer is that of this host,
/// so the want of a driver says nothing of another platform on a host that
/// native code does not run on.
fn launched(chosen: impl Fn(Provider) -> bool) -> Option<bool> {
    let mut providers = PROVIDERS.iter().map(|row| row.provider);
    let admitted = providers.any(|provider| chosen(provider) && has_driver(provider));
    (admitted || native_target().is_ok()).then_some(admitted)
}

/// Whether `executor` runs the operation of `case`: it does when it ran the
/// case, and does not when it refuses the operation by name. Every other answer
/// says nothing of the operation and is an error: a refused form, a missing
/// tool, an executor this host does not have.
fn runs(
    case: &Case,
    executor: Executor,
    executables: &Executables,
) -> Result<bool, String> {
    let manifest = case.manifest();
    let refusal = format!("does not run operation `{}`", manifest.operation);
    match differential::observe(case, executor, Quota::Unbounded, executables) {
        Ok(Observed::Observation(_)) => Ok(true),
        Ok(Observed::Unavailable(reason)) if reason.ends_with(&refusal) => Ok(false),
        other => Err(format!(
            "`{}` on the {executor} does not decide its operation: {other:?}",
            manifest.id
        )),
    }
}

/// The triple of the platform `column`.
fn triple(column: Column) -> &'static str {
    match column {
        Column::Stepper => panic!("the stepper is no platform"),
        Column::Windows => Target::WINDOWS_X64.triple(),
        Column::Linux => Target::LINUX_X64.triple(),
        Column::Macos => Target::MACOS_ARM64.triple(),
    }
}

/// The platforms `vibra-build` makes an object for, which it does on any host.
fn emitted_platforms() -> &'static [Column] {
    static EMITTED: OnceLock<Vec<Column>> = OnceLock::new();
    EMITTED.get_or_init(|| {
        let tree = case(RUN_CASE)
            .tree_directory()
            .expect("a tree")
            .expect("a tree");
        let captured = SourceSnapshot::capture(
            &RealTree::new(),
            &tree,
            Discovery::Exact,
            Mode::Shared,
        );
        if let Some(hold) = captured.hold {
            hold.release();
        }
        let snapshot = captured.snapshot.expect("the tree captures");
        let target = prepare_target(&snapshot, None, &Expectations::default())
            .expect("the target is prepared");
        PLATFORMS
            .into_iter()
            .filter(|&column| match build_object(&target, triple(column)) {
                Ok(_) => true,
                Err(BuildError::Unsupported { .. }) => false,
                Err(error) => panic!("{column}: {error}"),
            })
            .collect()
    })
}

/// The platforms the build refuses, as a host of the column `host` finds: its
/// own when it has no native target (`linked`), and another when the build makes
/// no object for it (`emitted`). An object for another platform decides nothing,
/// because an executable is linked on its own platform alone.
fn refused(host: Option<Column>, linked: bool, emitted: &[Column]) -> Vec<Column> {
    PLATFORMS
        .into_iter()
        .filter(|column| {
            if host == Some(*column) {
                !linked
            } else {
                !emitted.contains(column)
            }
        })
        .collect()
}

/// One difference between the file and the code.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Fault {
    /// An element of the kind's list has no row.
    Missing(GapKind, String),
    /// A row names no element of the kind's list.
    Invented(GapKind, String),
    /// A cell is not what the code says.
    Untrue(GapKind, String, Column),
}

/// The platforms.
const PLATFORMS: [Column; 3] = [Column::Windows, Column::Linux, Column::Macos];

/// Every difference between `gaps` and the names of `lists`, and every cell
/// that `truth` contradicts.
fn faults(gaps: &Gaps, lists: &Lists, truth: &Truth) -> Vec<Fault> {
    let mut faults = Vec::new();
    for (&kind, names) in lists {
        for name in names {
            if gaps.get(kind, name).is_none() {
                faults.push(Fault::Missing(kind, name.clone()));
            }
        }
    }
    for row in gaps.rows() {
        let (kind, name) = (row.kind, row.name.as_str());
        if !lists.get(&kind).is_some_and(|names| names.contains(name)) {
            faults.push(Fault::Invented(kind, name.to_owned()));
            continue;
        }
        for column in PLATFORMS {
            let cell = row.cell(column).map(|cell| cell == Support::Supported);
            let answer = truth.supported(kind, name, column);
            if answer.is_some() && answer != cell {
                faults.push(Fault::Untrue(kind, name.to_owned(), column));
            }
        }
    }
    faults
}

/// The text of the file.
fn text() -> String {
    std::fs::read_to_string(gaps_path())
        .expect("the gap inventory reads")
        .replace("\r\n", "\n")
}

fn parse(text: &str) -> Gaps {
    Gaps::parse(text).unwrap_or_else(|error| panic!("{error}"))
}

/// The fields of the row `name` of `kind` in `text`.
fn fields<'t>(text: &'t str, kind: GapKind, name: &str) -> Vec<&'t str> {
    let start = format!("{kind}\t{name}\t");
    text.lines()
        .find(|line| line.starts_with(&start))
        .unwrap_or_else(|| panic!("a row for the {kind} `{name}`"))
        .split('\t')
        .collect()
}

/// `text` with the row `name` of `kind` written as `fields`, or left out.
fn with_row(text: &str, kind: GapKind, name: &str, fields: Option<&[&str]>) -> String {
    let old = format!("{}\n", self::fields(text, kind, name).join("\t"));
    let new =
        fields.map_or_else(String::new, |fields| format!("{}\n", fields.join("\t")));
    assert_eq!(text.matches(&old).count(), 1, "{old}");
    text.replacen(&old, &new, 1)
}

/// The position of the cell `column` among the fields of a row.
fn position(column: Column) -> usize {
    GAPS_HEADER
        .split('\t')
        .position(|header| header == column.as_str())
        .expect("a platform has a column")
}

/// The fields of a row with the owner its cells call for where the reader
/// wants another: none without a gap, and the platforms' milestone for a gap
/// of a row that had none.
fn owned(mut fields: Vec<&str>) -> Vec<&str> {
    if !fields[2..5].contains(&Support::Gap.as_str()) {
        fields[5] = "";
    } else if fields[5].is_empty() {
        fields[5] = NATIVE_POSIX_OWNER;
    }
    fields
}

/// `text` with the cell `column` of one row inverted.
fn inverted(text: &str, kind: GapKind, name: &str, column: Column) -> String {
    let mut fields = fields(text, kind, name);
    let position = position(column);
    fields[position] = if fields[position] == Support::Gap.as_str() {
        Support::Supported.as_str()
    } else {
        Support::Gap.as_str()
    };
    with_row(text, kind, name, Some(&owned(fields)))
}

/// `text` with the cell `column` of every row that of `cell`, which is given
/// the fields of the row.
fn with_column<'t>(
    text: &'t str,
    column: Column,
    cell: impl Fn(&[&'t str]) -> &'t str,
) -> String {
    let (notes, rows) = text
        .split_once(&format!("{GAPS_HEADER}\n"))
        .expect("the file has its header");
    let rows: String = rows
        .lines()
        .map(|line| {
            let mut fields: Vec<&str> = line.split('\t').collect();
            fields[position(column)] = cell(&fields);
            format!("{}\n", owned(fields).join("\t"))
        })
        .collect();
    format!("{notes}{GAPS_HEADER}\n{rows}")
}

/// `text` as it is when `column` is measured and has what Windows has.
fn measured(text: &str, column: Column) -> String {
    let windows = position(Column::Windows);
    with_column(text, column, |fields| fields[windows])
}

/// `text` where `column` is a gap in every row.
fn unsupported(text: &str, column: Column) -> String {
    with_column(text, column, |_| Support::Gap.as_str())
}

/// `ATK-native-gaps-complete`: the file has one row for each element of each
/// list and each cell is true. For each kind, a row left out, a row invented,
/// a cell inverted and an element the file does not know are each reported,
/// alone, by kind and name.
#[test]
fn atk_native_gaps_complete_and_true() {
    let truth = Truth::new();
    let (host, linked) = (Column::host(), native_target().is_ok());
    assert_eq!(truth.native, host.filter(|_| linked));
    assert_eq!(
        host.is_some_and(|host| truth.refused.contains(&host)),
        !linked && host.is_some()
    );
    each_fault_is_reported(&text(), &truth);
    if let Some(column) = truth.native {
        let mut missing = truth;
        missing.commands.insert("build".to_owned(), false);
        assert_eq!(
            faults(&parse(&text()), &lists(), &missing),
            [Fault::Untrue(GapKind::Command, "build".to_owned(), column)]
        );
    }
}

/// The host decides which column is asked, so each is asked here as its own
/// host would: with a native target its cells are those of the run, and a cell
/// left at `gap` is reported; without one each of them is a gap.
#[test]
fn each_column_is_held_as_on_its_own_host() {
    let lists = lists();
    for column in PLATFORMS {
        let mut truth = Truth::asking(Executor::Stepper, column);
        let measured = measured(&text(), column);
        each_fault_is_reported(&measured, &truth);

        // What no step moved after the platform was turned on is each reported.
        let stale: Vec<Fault> = parse(&measured)
            .rows()
            .filter(|row| row.cell(column) == Some(Support::Supported))
            .map(|row| Fault::Untrue(row.kind, row.name.clone(), column))
            .collect();
        assert!(!stale.is_empty());
        let unmeasured = unsupported(&text(), column);
        assert_eq!(faults(&parse(&unmeasured), &lists, &truth), stale);

        // The same host without a native target.
        truth.native = None;
        truth.refused = refused(Some(column), false, emitted_platforms());
        assert!(truth.refused.contains(&column), "{column}");
        assert_eq!(faults(&parse(&unmeasured), &lists, &truth), []);
        assert_eq!(faults(&parse(&measured), &lists, &truth), stale);
    }
}

/// A platform is refused by its own host when that links nothing, and by
/// another host when the build makes no object for it. What another host links
/// is not known here. The build of this workspace answers for this host.
#[test]
fn a_platform_is_refused_by_what_the_build_answers() {
    use Column::{Linux, Macos, Windows};
    for host in PLATFORMS {
        let others: Vec<Column> = PLATFORMS
            .into_iter()
            .filter(|other| *other != host)
            .collect();
        assert_eq!(refused(Some(host), true, &PLATFORMS), [], "{host}");
        assert_eq!(refused(Some(host), false, &PLATFORMS), [host], "{host}");
        assert_eq!(refused(Some(host), true, &[host]), others, "{host}");
        assert_eq!(refused(Some(host), false, &[]), PLATFORMS, "{host}");
    }
    assert_eq!(refused(None, false, &[Windows, Linux]), [Macos]);

    if let Ok(target) = native_target() {
        let host = Column::host().expect("a native target has a column");
        assert_eq!(triple(host), target.triple());
        assert!(emitted_platforms().contains(&host));
    }
}

/// `text` has no fault, and each way to break it is reported, alone. A cell of
/// a platform `truth` cannot tell of is not.
fn each_fault_is_reported(text: &str, truth: &Truth) {
    let lists = lists();
    assert_eq!(faults(&parse(text), &lists, truth), []);

    for &kind in GapKind::ALL {
        let names = &lists[&kind];
        let name = names
            .iter()
            .find(|name| truth.on_native(kind, name).is_some())
            .unwrap_or_else(|| panic!("no {kind} is decided on this host"));

        let removed = with_row(text, kind, name, None);
        assert_eq!(
            faults(&parse(&removed), &lists, truth),
            [Fault::Missing(kind, name.clone())]
        );

        let invented = format!("{text}{kind}\tinvented\tgap\tgap\tgap\tv0.0.3-m1\n");
        assert_eq!(
            faults(&parse(&invented), &lists, truth),
            [Fault::Invented(kind, "invented".to_owned())]
        );

        for column in PLATFORMS {
            let untrue = inverted(text, kind, name, column);
            let expected =
                if truth.native == Some(column) || truth.refused.contains(&column) {
                    vec![Fault::Untrue(kind, name.clone(), column)]
                } else {
                    Vec::new()
                };
            assert_eq!(faults(&parse(&untrue), &lists, truth), expected);
        }

        let mut longer = lists.clone();
        longer
            .entry(kind)
            .or_default()
            .insert("addedVariant".to_owned());
        assert_eq!(
            faults(&parse(text), &longer, truth),
            [Fault::Missing(kind, "addedVariant".to_owned())]
        );
    }
}

/// A `supported` cell holds for a form of `SLICE`, and `gap` is untrue. A row
/// for a form of `REFUSED` names what no program has.
#[test]
fn a_form_is_supported_exactly_when_the_slice_has_it() {
    let text = text();
    let lists = lists();
    let truth = Truth::asking(Executor::Stepper, Column::Windows);
    let gaps = parse(&text);
    for name in [form::LITERAL, form::IF, form::MATCH, form::LOOKUP] {
        assert_eq!(
            gaps.get(GapKind::Form, name).map(|row| row.windows),
            Some(Support::Supported)
        );
        let untrue = inverted(&text, GapKind::Form, name, Column::Windows);
        assert_eq!(
            faults(&parse(&untrue), &lists, &truth),
            [Fault::Untrue(
                GapKind::Form,
                name.to_owned(),
                Column::Windows
            )]
        );
    }
}

/// Check registered test names independently of running the lowering. A test
/// edit can remove a witness without changing any production code.
#[test]
fn each_defensive_form_names_a_test() {
    for (name, witnesses) in DEFENSIVE {
        assert!(!witnesses.is_empty(), "`{name}` has a witness");
        assert_eq!(unknown_tests(witnesses), [""; 0], "{name}");
    }
}

/// Every form the lowering refuses is in [`DEFENSIVE`] and has no row.
/// A row for one is reported. No program of the
/// corpus uses one: every executable case is matched on Windows, and a matched
/// case that uses a form without a row is a conflict.
#[test]
fn every_refused_form_is_constructed_and_reached_by_no_case() {
    let names: Vec<&str> = DEFENSIVE.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, form::REFUSED);
    let text = text();
    let gaps = parse(&text);
    let lists = lists();
    let truth = Truth::asking(Executor::Stepper, Column::Windows);
    for (name, _) in DEFENSIVE {
        assert!(gaps.get(GapKind::Form, name).is_none(), "{name}");
        let row = format!("{text}form\t{name}\tgap\tgap\tgap\tv0.0.3-m1\n");
        assert_eq!(
            faults(&parse(&row), &lists, &truth),
            [Fault::Invented(GapKind::Form, (*name).to_owned())]
        );
    }
    let index = committed_index();
    let inventory = Inventory::from_path(parity_path()).expect("the inventory reads");
    let unmatched: Vec<&str> = inventory
        .rows()
        .filter(|row| !row.windows.is_matched())
        .map(|row| row.case.as_str())
        .collect();
    assert_eq!(unmatched, [""; 0]);
    assert_eq!(inventory.conflicts_with(&gaps, index), []);
}

/// A field read is in the slice.
#[test]
fn a_field_read_is_supported() {
    let text = text();
    let lists = lists();
    let truth = Truth::asking(Executor::Stepper, Column::Windows);
    let gaps = parse(&text);
    let row = gaps.get(GapKind::Form, form::FIELD).expect("a row");
    assert_eq!(row.windows, Support::Supported);
    assert_eq!(row.owner, None);
    let untrue = inverted(&text, GapKind::Form, form::FIELD, Column::Windows);
    assert_eq!(
        faults(&parse(&untrue), &lists, &truth),
        [Fault::Untrue(
            GapKind::Form,
            form::FIELD.to_owned(),
            Column::Windows
        )]
    );
}

/// An entry parameter that is a record of grant shapes is in the slice on
/// Windows (step 58), and its cell is held to the slice: written as a gap, it
/// is untrue. An entry with parameters stays supported beside it.
#[test]
fn a_record_entry_parameter_is_supported() {
    let text = text();
    let lists = lists();
    let truth = Truth::asking(Executor::Stepper, Column::Windows);
    let gaps = parse(&text);
    for name in [form::ENTRY_RECORD, form::ENTRY_WITH_PARAMETERS] {
        let row = gaps.get(GapKind::Form, name).expect("a row");
        assert_eq!(row.windows, Support::Supported, "{name}");
        assert_eq!(row.owner, None, "{name}");
    }
    assert!(!form::REFUSED.contains(&form::ENTRY_RECORD));
    let untrue = inverted(&text, GapKind::Form, form::ENTRY_RECORD, Column::Windows);
    assert_eq!(
        faults(&parse(&untrue), &lists, &truth),
        [Fault::Untrue(
            GapKind::Form,
            form::ENTRY_RECORD.to_owned(),
            Column::Windows
        )]
    );
}

/// `list.length`, `list.append`, `list.concat`, `list.slice` and
/// `list.next` are in the slice, as intrinsics and, for the three that copy,
/// as native rows. Fold is supported only through its lowering recipe.
#[test]
fn the_list_and_byte_rows_are_supported_and_their_neighbours_stay_gaps() {
    let text = text();
    let lists = lists();
    let truth = Truth::asking(Executor::Stepper, Column::Windows);
    let gaps = parse(&text);
    let supported = [
        (GapKind::Intrinsic, "list.length"),
        (GapKind::Intrinsic, "list.append"),
        (GapKind::Form, form::BYTES_CONSTRUCTOR),
        (GapKind::Intrinsic, "bytes.concat"),
        (GapKind::Intrinsic, "bytes.equal"),
        (GapKind::Intrinsic, "bytes.fromList"),
        (GapKind::Intrinsic, "bytes.length"),
        (GapKind::Intrinsic, "bytes.slice"),
        (GapKind::Intrinsic, "bytes.toList"),
        (GapKind::NativeRow, "bytes.concat"),
        (GapKind::NativeRow, "bytes.equal"),
        (GapKind::NativeRow, "bytes.fromList"),
        (GapKind::NativeRow, "bytes.length"),
        (GapKind::NativeRow, "bytes.slice"),
        (GapKind::NativeRow, "bytes.toList"),
        (GapKind::Intrinsic, "list.concat"),
        (GapKind::Intrinsic, "list.slice"),
        (GapKind::Intrinsic, "list.next"),
        (GapKind::NativeRow, "list.append"),
        (GapKind::NativeRow, "list.concat"),
        (GapKind::NativeRow, "list.slice"),
    ];
    for (kind, name) in supported {
        let row = gaps.get(kind, name).expect("a row");
        assert_eq!(row.windows, Support::Supported, "{kind} {name}");
        assert_eq!(row.owner, None, "{kind} {name}");
        let untrue = inverted(&text, kind, name, Column::Windows);
        assert_eq!(
            faults(&parse(&untrue), &lists, &truth),
            [Fault::Untrue(kind, name.to_owned(), Column::Windows)],
            "{kind} {name}"
        );
    }
    let fold = gaps.get(GapKind::Intrinsic, "list.fold").expect("a row");
    assert_eq!(fold.windows, Support::Supported);
    let kind = GapKind::Intrinsic;
    let expected = [Fault::Untrue(kind, "list.fold".to_owned(), Column::Windows)];
    let changed = inverted(&text, kind, "list.fold", Column::Windows);
    assert_eq!(faults(&parse(&changed), &lists, &truth), expected);
    let mut disabled = truth;
    disabled.recipe = |row| {
        if row == CompilerIntrinsic::ListFold {
            None
        } else {
            vibra_lower::expansion(row)
        }
    };
    assert_eq!(faults(&gaps, &lists, &disabled), expected);
    for row in CompilerIntrinsic::all() {
        assert_ne!(
            INTRINSIC_ROWS.contains(&row),
            vibra_lower::expansion(row).is_some(),
            "{}",
            row.symbol()
        );
    }
    let construction = gaps
        .get(GapKind::Form, "Construction::List")
        .expect("a row");
    assert_eq!(construction.windows, Support::Supported);
}

/// `dict.entries` is in the slice as an intrinsic and as a native row, and a
/// dict literal as a form (step 35), and `dict.next` as an intrinsic (step
/// 39). Step 41 expands conversion through the same insertion routine.
#[test]
fn dict_entries_and_literals_are_supported() {
    let text = text();
    let lists = lists();
    let truth = Truth::asking(Executor::Stepper, Column::Windows);
    let gaps = parse(&text);
    for (kind, name) in [
        (GapKind::Intrinsic, "dict.entries"),
        (GapKind::Intrinsic, "dict.next"),
        (GapKind::Intrinsic, "dict.fromList"),
        (GapKind::NativeRow, "dict.entries"),
        (GapKind::Form, "Construction::Dict"),
    ] {
        let row = gaps.get(kind, name).expect("a row");
        assert_eq!(row.windows, Support::Supported, "{kind} {name}");
        assert_eq!(row.owner, None, "{kind} {name}");
        let untrue = inverted(&text, kind, name, Column::Windows);
        assert_eq!(
            faults(&parse(&untrue), &lists, &truth),
            [Fault::Untrue(kind, name.to_owned(), Column::Windows)],
            "{kind} {name}"
        );
    }
}

/// Every text row is in the slice as an intrinsic and as a native row, and
/// the `Str` constructor as a form (step 63 for `str.equal`, step 36 for the
/// rest): each cell inverted is untrue.
#[test]
fn the_text_rows_are_supported() {
    let text = text();
    let lists = lists();
    let truth = Truth::asking(Executor::Stepper, Column::Windows);
    let gaps = parse(&text);
    let rows = [
        "str.concat",
        "str.equal",
        "str.length",
        "str.slice",
        "str.toChars",
        "str.fromChars",
        "str.toUtf8",
        "str.fromUtf8",
    ];
    let cells = rows
        .iter()
        .flat_map(|name| [(GapKind::Intrinsic, *name), (GapKind::NativeRow, *name)])
        .chain([(GapKind::Form, form::STR_CONSTRUCTOR)]);
    for (kind, name) in cells {
        let row = gaps.get(kind, name).expect("a row");
        assert_eq!(row.windows, Support::Supported, "{kind} {name}");
        assert_eq!(row.owner, None, "{kind} {name}");
        let untrue = inverted(&text, kind, name, Column::Windows);
        assert_eq!(
            faults(&parse(&untrue), &lists, &truth),
            [Fault::Untrue(kind, name.to_owned(), Column::Windows)],
            "{kind} {name}"
        );
    }
}

/// Probe each product capability independently, including indirect plan storage.
#[test]
fn products_with_invariants_and_stored_plans_are_supported() {
    let lowered = |declarations: &str, body: &str| {
        let target = target(
            &project("", "[=]"),
            &format!(
                "use @std.process.ExitCode enduse
                fn holds takes {{raw: {{low: U8 high: U8}}}} returns ok: Bool
                  do return Bool.true() endfn
                proc work returns r: U8 do return 1u8 endproc
                {declarations}
                proc main returns code: ExitCode
                  do {body} return ExitCode(0u8) endproc"
            ),
        );
        lower_with_leaves(&target.program, &leaves(&target))
            .map(|_| ())
            .map_err(|error| error.to_string())
    };
    let plain = "type Range of {low: U8 high: U8} endtype";
    for body in [
        "let _ be {1u8 \"a\"} endlet",
        "let _ be {} endlet",
        "let _ be {b: 1u8 a: {2u8 3u8}} endlet",
        "let _ be Range(high: 2u8 low: 1u8) endlet",
        // A plan alone is in the slice.
        "let _ be work() endlet",
    ] {
        assert_eq!(lowered(plain, body), Ok(()), "{body}");
    }
    for invariant in ["where holds", "where holds else 7u8"] {
        let declared =
            format!("type Range of {{low: U8 high: U8}} {invariant} endtype");
        assert_eq!(
            lowered(&declared, "let _ be Range(high: 2u8 low: 1u8) endlet"),
            Ok(()),
            "{invariant}"
        );
    }
    let held = "type Held of {plan: Intent(U8)} endtype
        type Job of Intent(U8) endtype";
    for body in [
        "let _ be {plan: work()} endlet",
        "let _ be {1u8 work()} endlet",
        "let _ be Held(plan: work()) endlet",
        "let _ be {job: Job(work())} endlet",
        "let _ be {jobs: [work()]} endlet",
    ] {
        assert_eq!(lowered(held, body), Ok(()), "{body}");
    }

    let text = text();
    let lists = lists();
    let truth = Truth::asking(Executor::Stepper, Column::Windows);
    let gaps = parse(&text);
    for name in [
        form::CONSTRUCTION_TUPLE,
        form::CONSTRUCTION_RECORD,
        form::INVARIANT,
        form::PRODUCT_PLAN,
    ] {
        let row = gaps.get(GapKind::Form, name).expect("a row");
        assert_eq!(row.windows, Support::Supported, "{name}");
        assert_eq!(row.owner, None, "{name}");
        let untrue = inverted(&text, GapKind::Form, name, Column::Windows);
        assert_eq!(
            faults(&parse(&untrue), &lists, &truth),
            [Fault::Untrue(
                GapKind::Form,
                name.to_owned(),
                Column::Windows
            )]
        );
    }

    // The matched cell of a case that builds a product holds while the row of
    // its form is supported, and conflicts with a copy where it is a gap.
    let index = committed_index();
    let inventory = Inventory::from_path(parity_path()).expect("the inventory reads");
    let row = inventory.get(PRODUCT_CASE).expect("a row");
    assert!(row.windows.is_matched() && row.stepper.is_matched());
    let unbuilt = inverted(
        &text,
        GapKind::Form,
        form::CONSTRUCTION_TUPLE,
        Column::Windows,
    );
    // Every other matched case that builds a tuple conflicts too, and nothing
    // else does.
    let conflicts = inventory.conflicts_with(&parse(&unbuilt), index);
    let expected = GapConflict {
        case_id: PRODUCT_CASE.to_owned(),
        column: Column::Windows,
        kind: GapKind::Form,
        name: form::CONSTRUCTION_TUPLE.to_owned(),
        listed: true,
    };
    assert!(conflicts.contains(&expected), "{conflicts:?}");
    assert!(
        conflicts.iter().all(|conflict| {
            conflict.column == Column::Windows
                && conflict.kind == GapKind::Form
                && conflict.name == form::CONSTRUCTION_TUPLE
                && inventory
                    .get(&conflict.case_id)
                    .is_some_and(|row| row.windows.is_matched())
        }),
        "{conflicts:?}"
    );
}

/// A host without a native target asks the stepper, and every host takes that
/// path here: it contradicts no cell of the file, and it says of each operation
/// what native code does. Both run a `workspaceRun` case, the root of an
/// `interpret` case and the tests of a `workspaceTest` case, each named by the
/// control case of its operation.
#[test]
fn the_cells_are_true_where_the_stepper_is_asked() {
    let truth = Truth::asking(Executor::Stepper, Column::Windows);
    assert_eq!(faults(&parse(&text()), &lists(), &truth), []);
    let operations = BTreeMap::from([
        (ROOT_OPERATION, true),
        ("workspaceRun", true),
        ("workspaceTest", true),
    ]);
    assert_eq!(truth.operations, operations);
    for (&name, &runs) in &operations {
        assert_eq!(
            truth.supported(GapKind::Operation, name, Column::Windows),
            Some(runs)
        );
    }
    let controls = executable_operations();
    assert_eq!(controls[ROOT_OPERATION].manifest().id, ROOT_CASE);
    assert_eq!(controls["workspaceRun"].manifest().id, RUN_CASE);
    assert_eq!(controls["workspaceTest"].manifest().id, TEST_CASE);
    if native_target().is_ok() {
        let native = Truth::new();
        let host = Column::host().expect("a native target has a column");
        assert_eq!(native.operations, operations);
        assert_eq!(faults(&parse(&text()), &lists(), &native), []);
        // The row of the operation is held both ways: a gap where native code
        // runs the root is as untrue as support where it does not.
        let gap = inverted(&text(), GapKind::Operation, ROOT_OPERATION, host);
        assert_eq!(
            faults(&parse(&gap), &lists(), &native),
            [Fault::Untrue(
                GapKind::Operation,
                ROOT_OPERATION.to_owned(),
                host
            )]
        );
    }
}

/// A host operation is supported when a program of the slice can perform it, not
/// when only the execution IR has its row: the count a read of standard input
/// takes is a `U64` literal, which the slice writes, so each such read is
/// supported, and the bytes of a write come from a file that was read.
#[test]
fn a_host_operation_is_supported_exactly_when_a_program_can_perform_it() {
    let truth = Truth::asking(Executor::Stepper, Column::Windows);
    let lowered = |effects: &str, stream: &str, body: &str| {
        let directory = "@notes = {provider = @host.fs.directory
            resource = {kind = @fixedPath path = \"data\"}
            policy = {format = @scopePolicy.v1 family = @filesystem expression =
              {kind = @fileRule root = @notes prefix = [] depth = @tree
               actions = [@read] names = {kind = @anyName}}} after = []}";
        let target = target(
            &project(
                &format!("@std.fs.DirReadBytes @std.io.{effects}"),
                &format!(
                    "[{directory} @stream = {{provider = {stream}
                      resource = {{kind = @processStream}} after = []}}]"
                ),
            ),
            &format!(
                "use @std.fs.DirReadBytes enduse
                use @std.fs.RelativePath enduse
                use @std.io.{effects} enduse
                use @std.process.ExitCode enduse
                proc main takes {{notes: DirReadBytes stream: {effects}}}
                  returns code: ExitCode performs {{DirReadBytes {effects}}}
                  do
                    let Result.ok(value = at) be RelativePath([\"a.txt\"]) endlet
                    {body}
                    return ExitCode(0u8)
                  endproc"
            ),
        );
        lower_with_leaves(&target.program, &leaves(&target))
            .map(|_| ())
            .map_err(|error| error.to_string())
    };
    let write = lowered(
        "StdoutBytes",
        "@host.io.stdout",
        "let Result.ok(value: text) be await DirReadBytes.read(notes at) else
           return ExitCode(1u8)
         endlet
         let _ be await StdoutBytes.write(stream text) endlet",
    );
    assert_eq!(write, Ok(()));
    assert!(truth.performed.contains("io.stdoutBytes"));

    let read = lowered(
        "StdinBytes",
        "@host.io.stdin",
        "let _ be await StdinBytes.read(stream 10u64) endlet",
    );
    assert_eq!(read, Ok(()));
    for operation in ["io.stdinBytes", "io.stdinText", "random.generateBytes"] {
        assert!(truth.performed.contains(operation), "{operation}");
    }

    assert!(truth.performed.contains("fs.metadataStat"));
    let counted = HostOp::ALL.into_iter().filter(|operation| {
        let mut parameters = operation.row().parameters.iter();
        *operation == HostOp::FsMetadataStat
            || parameters.any(|parameter| parameter.ty == HostType::U64)
    });
    for operation in counted {
        let untrue = inverted(
            &text(),
            GapKind::HostOperation,
            operation.symbol(),
            Column::Windows,
        );
        assert_eq!(
            faults(&parse(&untrue), &lists(), &truth),
            [Fault::Untrue(
                GapKind::HostOperation,
                operation.symbol().to_owned(),
                Column::Windows
            )]
        );
    }
}

/// Neither a case the executor cannot observe nor the want of a tool answers
/// for the operation.
#[test]
fn what_is_no_answer_for_an_operation_is_an_error() {
    let no_tools = || {
        Executables::with_tools(PathBuf::new(), no_link_tools, || Err(String::new()))
            .without_cache()
    };
    let reason = native_target().err().unwrap_or("@tool.missingLinkTool");
    let error = runs(case(RUN_CASE), Executor::Native, &no_tools())
        .expect_err("a missing tool is no answer");
    assert!(error.contains(reason), "{error}");

    // The same for the operation of a root: an unavailable case says nothing
    // of `interpret`, on either executor, and builds nothing; the control case
    // decides the row, and needs the tools on native code.
    let base = scratch_directory("no-answer");
    let corpus = Corpus::discover(unavailable_root(&base)).expect("the corpus loads");
    let [unavailable] = corpus.cases() else {
        panic!("the corpus has one case")
    };
    let error = runs(unavailable, Executor::Stepper, &no_tools())
        .expect_err("an unavailable case is no answer");
    assert!(error.contains(NOT_OBSERVED), "{error}");
    assert_eq!(
        runs(case(ROOT_CASE), Executor::Stepper, &no_tools()),
        Ok(true)
    );
    let error = runs(case(ROOT_CASE), Executor::Native, &no_tools())
        .expect_err("a missing tool is no answer");
    assert!(error.contains(reason), "{error}");
    if native_target().is_ok() {
        let error = runs(unavailable, Executor::Native, &no_tools())
            .expect_err("an unavailable case is no answer");
        assert!(error.contains(NOT_OBSERVED), "{error}");
    }
}

/// The line and the message of the reader's refusal of `text`.
fn refusal(text: &str) -> (usize, String) {
    match Gaps::parse(text) {
        Err(ParityError::Invalid {
            file: "native-gaps.tsv",
            line,
            message,
        }) => (line, message),
        other => panic!("no refusal: {other:?}"),
    }
}

/// The one-based line of the row `name` of `kind`.
fn line_of(text: &str, kind: GapKind, name: &str) -> usize {
    let row = fields(text, kind, name).join("\t");
    1 + text
        .lines()
        .position(|line| line == row)
        .expect("the row is a line")
}

/// Every row whose owner is not the one its kind and cells call for: the
/// command waits for the build's milestone, a row supported on Windows for the
/// platforms', and a Windows gap is v0.0.3-m1's. A row with no gap has no owner,
/// as the reader holds.
fn misowned(gaps: &Gaps) -> Vec<(GapKind, String)> {
    gaps.rows()
        .filter(|row| {
            let Some(owner) = row.owner else {
                return false;
            };
            let expected = if row.kind == GapKind::Command {
                NATIVE_BUILD_OWNER
            } else if row.windows == Support::Supported {
                NATIVE_POSIX_OWNER
            } else {
                NATIVE_WINDOWS_OWNER
            };
            owner != expected
        })
        .map(|row| (row.kind, row.name.clone()))
        .collect()
}

/// Every gap names a milestone of v0.0.3, and the reader refuses a copy whose
/// gap has no owner or one that does not exist.
#[test]
fn every_gap_has_an_owner() {
    let text = text();
    let (kind, name) = (GapKind::Form, form::LITERAL);
    let line = line_of(&text, kind, name);
    for (owner, message) in [
        ("", "the gap of form `Expr::Literal` has no owner"),
        (
            "v0.0.3-m4",
            "form `Expr::Literal`: the owner `v0.0.3-m4` is no milestone of v0.0.3",
        ),
    ] {
        let mut row = fields(&text, kind, name);
        // The row has no gap, so the copy is given one.
        (row[4], row[5]) = ("gap", owner);
        let copy = with_row(&text, kind, name, Some(&row));
        assert_eq!(refusal(&copy), (line, message.to_owned()));
    }

    // The owners the reader knows are the milestones the roadmap has.
    let roadmap = workspace_root().join("docs/roadmap/v0.0.3");
    let milestones: BTreeSet<String> = std::fs::read_dir(roadmap)
        .expect("the roadmap of v0.0.3 reads")
        .map(|entry| entry.expect("a directory entry reads"))
        .filter(|entry| entry.path().is_dir())
        .map(|entry| format!("v0.0.3-{}", entry.file_name().to_string_lossy()))
        .collect();
    let owners: BTreeSet<String> =
        GAP_OWNERS.iter().map(|owner| (*owner).to_owned()).collect();
    assert_eq!(owners, milestones);

    // A row without a Windows gap waits for the platforms' milestone, and the
    // command for the build's. A refused constructor waits with the intrinsic
    // that packs it.
    let gaps = parse(&text);
    assert_eq!(misowned(&gaps), []);

    for (constructor, intrinsic) in [
        (form::BYTES_CONSTRUCTOR, "bytes.fromList"),
        (form::STR_CONSTRUCTOR, "str.fromChars"),
    ] {
        let form = gaps.get(GapKind::Form, constructor).expect("a row");
        let packs = gaps.get(GapKind::Intrinsic, intrinsic).expect("a row");
        assert_eq!(form.windows, packs.windows);
        assert_eq!(form.owner, packs.owner);
        assert_eq!(form.owner, None);
    }
}

/// The reader refuses a name listed twice, an unknown kind, an unknown cell, a
/// row of another width, an empty name, an owner on a row without a gap, and a
/// file without its header. A row without a gap needs no owner, and still has
/// six fields.
#[test]
fn the_reader_refuses_a_malformed_row() {
    let file = |rows: &str| format!("# A note.\n{GAPS_HEADER}\n{rows}");
    let good = "form\ta\tgap\tgap\tgap\tv0.0.3-m1\n";
    for (rows, line, message) in [
        (format!("{good}{good}"), 4, "duplicate form `a`"),
        (
            "shape\ta\tgap\tgap\tgap\tv0.0.3-m1\n".to_owned(),
            3,
            "unknown kind `shape`",
        ),
        (
            "form\ta\tgap\tpartial\tgap\tv0.0.3-m1\n".to_owned(),
            3,
            "column `linux`: unknown cell `partial`; expected `supported` or `gap`",
        ),
        (
            "form\ta\tgap\tgap\tgap\n".to_owned(),
            3,
            "a row has six tab-separated fields, not 5",
        ),
        (
            "form\t\tgap\tgap\tgap\tv0.0.3-m1\n".to_owned(),
            3,
            "the name column is empty",
        ),
        (
            "form\ta\tsupported\tsupported\tgap\t\n".to_owned(),
            3,
            "the gap of form `a` has no owner",
        ),
        (
            "form\ta\tsupported\tsupported\tsupported\tv0.0.3-m2\n".to_owned(),
            3,
            "form `a` has no gap, so it names no owner, not `v0.0.3-m2`",
        ),
        (
            "form\ta\tsupported\tsupported\tsupported\n".to_owned(),
            3,
            "a row has six tab-separated fields, not 5",
        ),
    ] {
        assert_eq!(refusal(&file(&rows)), (line, message.to_owned()));
    }
    assert_eq!(refusal(good).0, 1);
    assert_eq!(refusal("# A note.\n").0, 1);

    let met = parse(&file("form\ta\tsupported\tsupported\tsupported\t\n"));
    let row = met.get(GapKind::Form, "a").expect("the row is read");
    assert_eq!(row.owner, None);
    // One name under two kinds is two rows.
    let two = file(&format!("{good}intrinsic\ta\tgap\tgap\tgap\tv0.0.3-m1\n"));
    assert_eq!(parse(&two).rows().count(), 2);
}

/// The rows of `text` after its header.
fn row_lines(text: &str) -> BTreeSet<String> {
    text.lines()
        .skip_while(|line| *line != GAPS_HEADER)
        .skip(1)
        .map(str::to_owned)
        .collect()
}

/// Each row of `gaps` written back in the file's form.
fn written(gaps: &Gaps) -> BTreeSet<String> {
    gaps.rows()
        .map(|row| {
            let cells = [row.windows, row.linux, row.macos].map(Support::as_str);
            format!(
                "{}\t{}\t{}\t{}",
                row.kind,
                row.name,
                cells.join("\t"),
                row.owner.unwrap_or_default()
            )
        })
        .collect()
}

/// C1 of the v0.0.3 decisions: what the reader reads is the file's text, row
/// for row, and a row supported on every platform keeps its sixth field empty
/// after the tab. Without the tab, or with an owner, the row is refused at its
/// line.
#[test]
fn a_completed_row_round_trips_with_an_empty_owner() {
    let text = text();
    assert_eq!(written(&parse(&text)), row_lines(&text));

    let (kind, name) = (GapKind::Form, form::LITERAL);
    let line = line_of(&text, kind, name);
    let old = fields(&text, kind, name);
    let supported = Support::Supported.as_str();
    let completed = [old[0], old[1], supported, supported, supported, ""];
    let copy = with_row(&text, kind, name, Some(&completed));
    assert!(copy.contains(&format!("{}\n", completed.join("\t"))));
    let gaps = parse(&copy);
    let row = gaps.get(kind, name).expect("the completed row is read");
    assert_eq!(row.owner, None);
    assert_eq!(written(&gaps), row_lines(&copy));
    assert_eq!(misowned(&gaps), []);

    let untabbed = with_row(&text, kind, name, Some(&completed[..5]));
    assert_eq!(
        refusal(&untabbed),
        (line, "a row has six tab-separated fields, not 5".to_owned())
    );
    for &owner in GAP_OWNERS {
        let named = [old[0], old[1], supported, supported, supported, owner];
        let copy = with_row(&text, kind, name, Some(&named));
        assert_eq!(
            refusal(&copy),
            (
                line,
                format!(
                    "form `{name}` has no gap, so it names no owner, not `{owner}`"
                )
            )
        );
    }
}

/// C1 of the v0.0.3 decisions: when a step closes a row's Windows gap, the row
/// passes to v0.0.3-m2, which owes Linux and macOS. A row left with
/// v0.0.3-m1, a Windows gap of v0.0.3-m1 given to v0.0.3-m2, and a row supported
/// on Windows given back to v0.0.3-m1 are each reported, alone, by kind and name.
#[test]
fn the_owner_moves_to_m2_with_the_windows_cell() {
    let text = text();
    assert_eq!(misowned(&parse(&text)), []);
    let (gap, supported) = (Support::Gap.as_str(), Support::Supported.as_str());

    let (kind, name) = (GapKind::Form, form::LITERAL);
    let old = fields(&text, kind, name);
    assert_eq!(old[2], supported);
    for (windows, owner, reported) in [
        (gap, NATIVE_WINDOWS_OWNER, false),
        (supported, NATIVE_WINDOWS_OWNER, true),
        (supported, NATIVE_POSIX_OWNER, false),
        (gap, NATIVE_POSIX_OWNER, true),
    ] {
        let row = [old[0], old[1], windows, gap, gap, owner];
        let copy = with_row(&text, kind, name, Some(&row));
        let expected = if reported {
            vec![(kind, name.to_owned())]
        } else {
            Vec::new()
        };
        assert_eq!(misowned(&parse(&copy)), expected, "{windows} {owner}");
    }
}

/// What the lowering of the previous checked IR admitted or refused by name,
/// and the rows that hold each construct now. The plain integer operations are
/// [`OLD_INTEGER_MEMBERS`].
const OLD_CONSTRUCTS: &[(&str, &[(GapKind, &str)])] = &[
    ("a literal", &[(GapKind::Form, "Expr::Literal")]),
    ("a sequence", &[(GapKind::Form, "Expr::Sequence")]),
    ("a variable", &[(GapKind::Form, "Expr::Variable")]),
    ("a let", &[(GapKind::Form, "Expr::Let")]),
    ("an if", &[(GapKind::Form, "Expr::If")]),
    (
        "a direct call",
        &[
            (GapKind::Form, "Expr::Call"),
            (GapKind::Form, "Expr::TailCall"),
            (GapKind::Form, "CallTarget::Direct"),
        ],
    ),
    (
        "an indirect call",
        &[
            (GapKind::Form, "CallTarget::Value"),
            (GapKind::Form, "omitted default of a callable value"),
        ],
    ),
    (
        "a function as a value",
        &[(GapKind::Form, "Expr::Function")],
    ),
    (
        "a closure and its captures",
        &[
            (GapKind::Form, "Expr::Closure"),
            (GapKind::Form, "Expr::Captured"),
        ],
    ),
    ("a module value", &[(GapKind::Form, "Expr::Global")]),
    ("a return", &[(GapKind::Form, "Expr::Return")]),
    ("a host call", &[(GapKind::Form, "FunctionBody::Host")]),
    (
        "a host answer that is a record",
        &[(GapKind::HostOperation, "fs.metadataStat")],
    ),
    (
        "a division that traps",
        &[
            (GapKind::Intrinsic, "i32.divChecked"),
            (GapKind::Intrinsic, "i32.remChecked"),
        ],
    ),
    (
        "an entry with parameters",
        &[
            (GapKind::Form, "entry with parameters"),
            (GapKind::Form, "entry parameter that is a record"),
        ],
    ),
    (
        "a labelled parameter and its default",
        &[(GapKind::Form, "Expr::Default")],
    ),
    (
        "a test assertion",
        &[
            (GapKind::Operation, "workspaceTest"),
            (GapKind::Intrinsic, "assert.true"),
            (GapKind::Intrinsic, "assert.false"),
            (GapKind::Intrinsic, "assert.equal"),
        ],
    ),
    (
        "another numeric operation",
        &[
            (GapKind::Intrinsic, "f64.add"),
            (GapKind::Intrinsic, "i32.addChecked"),
            (GapKind::Intrinsic, "i32.toI64"),
        ],
    ),
    (
        "a collection operation",
        &[
            (GapKind::Intrinsic, "list.append"),
            (GapKind::Intrinsic, "dict.entries"),
            (GapKind::NativeRow, "list.append"),
        ],
    ),
    ("a match", &[(GapKind::Form, "Expr::Match")]),
    (
        "a widening",
        &[
            (GapKind::Form, "Expr::WidenToInterface"),
            (GapKind::Form, "widening of an open held type"),
            (GapKind::Form, "Expr::WidenAtom"),
        ],
    ),
    ("a try", &[(GapKind::Form, "Expr::Try")]),
    (
        "a record and its projection",
        &[
            (GapKind::Form, "Construction::Record"),
            (GapKind::Form, "plan held in a product"),
            (GapKind::Form, "Expr::Field"),
        ],
    ),
    ("a variant", &[(GapKind::Form, "Construction::Case")]),
    ("a wrapper", &[(GapKind::Form, "Construction::Wrapper")]),
    (
        "a tuple and its projection",
        &[
            (GapKind::Form, "Construction::Tuple"),
            (GapKind::Form, "plan held in a product"),
        ],
    ),
    ("an array", &[(GapKind::Form, "Construction::List")]),
    ("a dict", &[(GapKind::Form, "Construction::Dict")]),
    ("a lookup", &[(GapKind::Form, "Expr::Lookup")]),
    (
        "a call of a contract member",
        &[(GapKind::Form, "CallTarget::Contract")],
    ),
];

/// The integer types of the previous lowering, each with whether it is signed.
const OLD_INTEGER_TYPES: &[(&str, bool)] = &[
    ("i8", true),
    ("i16", true),
    ("i32", true),
    ("i64", true),
    ("u8", false),
    ("u16", false),
    ("u32", false),
    ("u64", false),
];

/// The plain integer members it admitted that the registry still has; `neg` is
/// a member of a signed type alone. Division and remainder have the checked
/// members alone.
const OLD_INTEGER_MEMBERS: &[&str] = &[
    "add",
    "sub",
    "mul",
    "neg",
    "shiftLeft",
    "shiftRight",
    "equal",
    "compare",
    "divChecked",
    "remChecked",
];

/// Each construct the previous lowering knew has its rows, so what native code
/// once ran and runs no longer is a gap with an owner.
#[test]
fn the_old_constructs_are_named() {
    let gaps = parse(&text());
    let mut missing = Vec::new();
    for (construct, rows) in OLD_CONSTRUCTS {
        assert!(!rows.is_empty(), "{construct}");
        for &(kind, name) in *rows {
            if gaps.get(kind, name).is_none() {
                missing.push(format!("{construct}: {kind} `{name}`"));
            }
        }
    }
    for (integer, signed) in OLD_INTEGER_TYPES {
        for member in OLD_INTEGER_MEMBERS {
            let name = format!("{integer}.{member}");
            let exists = *member != "neg" || *signed;
            if gaps.get(GapKind::Intrinsic, &name).is_some() != exists {
                missing.push(format!("a plain integer operation: `{name}`"));
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

/// The names of `tests` that are no test of the workspace.
fn unknown_tests(tests: &[&'static str]) -> Vec<&'static str> {
    let known = &World::get().functions;
    let exists = |test: &str| {
        known
            .keys()
            .any(|known| known == test || is_attack(test) && known.starts_with(test))
    };
    tests.iter().copied().filter(|test| !exists(test)).collect()
}

/// Whether `test` names an attack row's test, which a longer name may extend.
fn is_attack(test: &str) -> bool {
    test.starts_with("atk_")
}

/// Item 13 of the required coverage has one row per requirement: the parts of
/// [`ITEM_13`] are the item's own words, in order. A requirement the slice
/// meets is `supported` on Windows and names tests that exist.
#[test]
fn item_13_is_itemised() {
    let item = coverage_item(&World::get().chapter_07, 13);
    let words: Vec<&str> = ITEM_13
        .iter()
        .map(|part| match part {
            Glue(words) | Requirement(words, ..) => *words,
        })
        .collect();
    assert_eq!(format!("13. {}", words.join(" ")), item);

    let gaps = parse(&text());
    let mut rows = 0;
    for (name, tests) in requirements() {
        let row = gaps
            .get(GapKind::Coverage, name)
            .unwrap_or_else(|| panic!("a row for `{name}`"));
        let met = row.windows == Support::Supported;
        assert_eq!(met, !tests.is_empty(), "{name}");
        assert_eq!(unknown_tests(tests), [""; 0], "{name}");
        rows += 1;
    }
    let listed = gaps
        .rows()
        .filter(|row| row.kind == GapKind::Coverage)
        .count();
    assert_eq!(rows, listed);
}

/// Every test of the remainder list is a row or has a successor that exists,
/// and never both. One with a successor for each target is a row.
#[test]
fn every_test_of_the_remainder_list_is_a_row_or_has_a_home() {
    let remainder = remainder();
    let names: BTreeSet<&str> = remainder.iter().map(String::as_str).collect();
    assert_eq!(names.len(), remainder.len(), "each test is listed once");
    let gaps = parse(&text());
    let mut homes = BTreeSet::new();
    for (old, successors) in HOMES {
        assert!(homes.insert(*old), "`{old}` has two entries");
        assert!(names.contains(old), "{REMAINDER} has no `{old}`");
        assert!(!successors.is_empty(), "`{old}` names a successor");
        assert_eq!(unknown_tests(successors), [""; 0], "{old}");
    }
    for (old, successors) in TARGET_HOMES {
        assert!(names.contains(old), "{REMAINDER} has no `{old}`");
        assert_eq!(successors.len(), PLATFORMS.len(), "{old}");
        assert_eq!(unknown_tests(successors), [""; 0], "{old}");
        assert!(gaps.get(GapKind::Suite, old).is_some(), "a row for `{old}`");
    }
    for name in names {
        assert_ne!(
            homes.contains(name),
            gaps.get(GapKind::Suite, name).is_some(),
            "`{name}` has a home or a row, and not both"
        );
    }
}

/// The parity inventory with the cells of `id` in `columns` marked `matched`.
fn marked(id: &str, columns: &[Column]) -> Inventory {
    let text = std::fs::read_to_string(parity_path()).expect("the inventory reads");
    let mut found = false;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            let mut fields: Vec<&str> = line.split('\t').collect();
            if fields[0] == id {
                found = true;
                for (&column, field) in Column::ALL.iter().zip(&mut fields[1..]) {
                    if columns.contains(&column) {
                        *field = "matched";
                    }
                }
            }
            fields.join("\t")
        })
        .collect();
    assert!(found, "the inventory lists `{id}`");
    Inventory::parse(&format!("{}\n", lines.join("\n"))).expect("the copy parses")
}

/// The parity inventory of `id` alone, `matched` in `column` and pending in
/// every other.
fn matched_only(id: &str, column: Column) -> Inventory {
    let cells: Vec<String> = Column::ALL
        .iter()
        .map(|&other| {
            if other == column {
                "matched".to_owned()
            } else {
                format!("pending {}", pending_owner(id, other))
            }
        })
        .collect();
    Inventory::parse(&format!("{PARITY_HEADER}\n{id}\t{}\n", cells.join("\t")))
        .expect("the row parses")
}

/// No `matched` cell of the parity inventory is contradicted. A copy that marks
/// `matched` a case that uses a form with a gap, a case on a platform without
/// support, or a case of an operation native code does not run is, and so is
/// the inventory itself against a gap inventory without a row the case uses.
#[test]
fn parity_agrees_with_the_gaps() {
    let gaps = parse(&text());
    let index = committed_index();
    let inventory = Inventory::from_path(parity_path()).expect("the inventory reads");
    assert_eq!(inventory.conflicts_with(&gaps, index), []);
    assert!(
        inventory.rows().any(|row| row.windows.is_matched()),
        "a matched cell was checked"
    );

    // Without the row of an omitted default, the case that omits one conflicts
    // at that form alone: its operation stays decided, and is not named.
    let omits = DEFAULT_CASE;
    let undefaulted = parse(&inverted(
        &text(),
        GapKind::Form,
        form::DEFAULT,
        Column::Windows,
    ));
    let conflict = |id: &str, column, kind, name: &str| GapConflict {
        case_id: id.to_owned(),
        column,
        kind,
        name: name.to_owned(),
        listed: true,
    };
    let mut conflicts = inventory.conflicts_with(&undefaulted, index);
    conflicts.retain(|conflict| conflict.case_id == omits);
    assert_eq!(
        conflicts,
        [conflict(
            omits,
            Column::Windows,
            GapKind::Form,
            form::DEFAULT
        )]
    );
    assert_eq!(
        conflicts[0].to_string(),
        "native-parity.tsv row `V2-SRC-CALLS-default-dict` column \
         `windows` is matched, and the case uses the form `Expr::Default`, \
         which native-gaps.tsv marks a gap there"
    );
    // Every row with a gap is named, not the first alone: the program converts a list to a dict
    // and folds the dict, and `dict.next` is made a gap here. Other matched
    // cases call it too, so the conflicts of this case are read alone.
    let several = "V2-TYPE-GENERIC-dict-bounded-key";
    let more = inverted(&text(), GapKind::Intrinsic, "dict.next", Column::Windows);
    let more = inverted(&more, GapKind::Intrinsic, "dict.fromList", Column::Windows);
    let mut conflicts =
        marked(several, &[Column::Windows]).conflicts_with(&parse(&more), index);
    conflicts.retain(|conflict| conflict.case_id == several);
    assert_eq!(
        conflicts,
        [
            (GapKind::Intrinsic, "dict.fromList"),
            (GapKind::Intrinsic, "dict.next"),
        ]
        .map(|(kind, name)| conflict(several, Column::Windows, kind, name))
    );

    let all_gaps = |column| parse(&unsupported(&text(), column));

    // The stepper is no platform, so its column is not read.
    let stepper = marked(omits, &[Column::Stepper]);
    assert_eq!(stepper.conflicts_with(&gaps, index), []);

    // Every kind a target uses is read: on a platform where all is a gap, each
    // is named.
    for column in PLATFORMS {
        let conflicts =
            matched_only(RUN_CASE, column).conflicts_with(&all_gaps(column), index);
        assert!(conflicts.iter().all(|conflict| conflict.column == column));
        for (kind, name) in [
            (GapKind::Operation, "workspaceRun"),
            (GapKind::Form, form::AWAIT),
            (GapKind::HostOperation, "fs.readText"),
            (GapKind::Interface, "@std.fs.DirReadText"),
            (GapKind::Provider, "@host.fs.directory"),
            (GapKind::Provider, "@argumentPath"),
            // Startup alone reads the argument.
            (GapKind::HostOperation, "env.readArgs"),
        ] {
            let expected = conflict(RUN_CASE, column, kind, name);
            assert!(conflicts.contains(&expected), "{expected}: {conflicts:?}");
        }
    }

    // A `workspaceTest` case uses its operation and what its tests reach:
    // its matched cell agrees with the file, and on a platform where all is
    // a gap, both the operation and the assertion row are named.
    let operation = ConformanceOperation::WorkspaceTest;
    assert!(
        inventory
            .get(TEST_CASE)
            .is_some_and(|row| row.windows.is_matched())
    );
    assert_eq!(
        marked(TEST_CASE, &[Column::Windows]).conflicts_with(&gaps, index),
        []
    );
    for column in PLATFORMS {
        let conflicts =
            matched_only(TEST_CASE, column).conflicts_with(&all_gaps(column), index);
        assert!(conflicts.iter().all(|conflict| conflict.column == column));
        for (kind, name) in [
            (GapKind::Operation, operation.as_str()),
            (GapKind::Intrinsic, "assert.true"),
        ] {
            let expected = conflict(TEST_CASE, column, kind, name);
            assert!(conflicts.contains(&expected), "{expected}: {conflicts:?}");
        }
    }

    let fixtures = "V2-RUNTIME-test-world-fixtures";
    for member in TestWorldOp::ALL {
        let name = member.symbol();
        let missing = inverted(&text(), GapKind::HostOperation, name, Column::Windows);
        let conflicts = marked(fixtures, &[Column::Windows])
            .conflicts_with(&parse(&missing), index);
        assert!(
            conflicts.contains(&conflict(
                fixtures,
                Column::Windows,
                GapKind::HostOperation,
                name
            )),
            "{name}: {conflicts:?}"
        );
    }

    // An `interpret` case uses its operation and what its root reaches. Its
    // matched cell conflicts while the row of the operation is a gap,
    assert!(
        inventory
            .get(ROOT_CASE)
            .is_some_and(|row| row.windows.is_matched())
    );
    let unrun = inverted(&text(), GapKind::Operation, ROOT_OPERATION, Column::Windows);
    let conflicts = inventory.conflicts_with(&parse(&unrun), index);
    let expected = conflict(
        ROOT_CASE,
        Column::Windows,
        GapKind::Operation,
        ROOT_OPERATION,
    );
    assert!(conflicts.contains(&expected), "{expected}: {conflicts:?}");
    assert!(conflicts.iter().all(|found| {
        found.kind == GapKind::Operation && found.name == ROOT_OPERATION
    }));
    // and while a form its root reaches is one: the root is a literal.
    let unlowered = inverted(&text(), GapKind::Form, form::LITERAL, Column::Windows);
    let conflicts = inventory.conflicts_with(&parse(&unlowered), index);
    let expected = conflict(ROOT_CASE, Column::Windows, GapKind::Form, form::LITERAL);
    assert!(conflicts.contains(&expected), "{expected}: {conflicts:?}");
    for name in [form::TRY, form::EXIT_GUARD] {
        let missing = inverted(&text(), GapKind::Form, name, Column::Windows);
        let conflicts = inventory.conflicts_with(&parse(&missing), index);
        let expected = conflict(
            "V2-TYPE-CONTROL-try-call",
            Column::Windows,
            GapKind::Form,
            name,
        );
        assert!(conflicts.contains(&expected), "{expected}: {conflicts:?}");
    }
    // The singleton is inferred before it reaches Rank's written Atom slot.
    // Both the wrapper and the widening are necessary to claim this result.
    for name in [form::CONSTRUCTION_WRAPPER, form::WIDEN_ATOM] {
        let missing = inverted(&text(), GapKind::Form, name, Column::Windows);
        let conflicts = inventory.conflicts_with(&parse(&missing), index);
        let expected = conflict(
            "V2-TYPE-NOMINAL-nested-atom",
            Column::Windows,
            GapKind::Form,
            name,
        );
        assert!(conflicts.contains(&expected), "{expected}: {conflicts:?}");
    }
    // On a platform where all is a gap, both are named.
    for column in PLATFORMS {
        let conflicts =
            matched_only(ROOT_CASE, column).conflicts_with(&all_gaps(column), index);
        assert!(conflicts.iter().all(|conflict| conflict.column == column));
        for (kind, name) in [
            (GapKind::Operation, ROOT_OPERATION),
            (GapKind::Form, form::LITERAL),
        ] {
            let expected = conflict(ROOT_CASE, column, kind, name);
            assert!(conflicts.contains(&expected), "{expected}: {conflicts:?}");
        }
    }

    // A use the gap inventory does not list is no support.
    let shorter = with_row(&text(), GapKind::Form, form::LET_ELSE, None);
    let conflicts = inventory.conflicts_with(&parse(&shorter), index);
    assert!(!conflicts.is_empty());
    assert!(conflicts.iter().all(|conflict| {
        !conflict.listed
            && conflict.kind == GapKind::Form
            && conflict.name == form::LET_ELSE
    }));
}
