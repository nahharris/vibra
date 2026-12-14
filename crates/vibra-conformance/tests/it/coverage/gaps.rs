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
//! document, and [`HOMES`] names the successors of those that have one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use vibra_build::{BuildError, BuildOptions, Target, Toolchain, build_target};
use vibra_conformance::differential::{self, Executables, Executor, Observed, Quota};
use vibra_conformance::parity::{
    Column, ExecutableIndex, GAP_OWNERS, GAPS_HEADER, GapConflict, GapKind, Gaps,
    Inventory, NATIVE_BUILD_OWNER, NATIVE_POSIX_OWNER, NATIVE_WINDOWS_OWNER,
    ParityError, Support, gaps_path, parity_path,
};
use vibra_conformance::{Case, ConformanceOperation, workspace_root};
use vibra_exec::INTRINSIC_ROWS;
use vibra_host::recipe::{PROVIDERS, Provider};
use vibra_host::system::has_driver;
use vibra_ir::external::host::{HostInterface, HostOp};
use vibra_ir::external::{CompilerIntrinsic, NATIVE_ROWS};
use vibra_lower::form;
use vibra_workspace::run::prepare_target;
use vibra_workspace::{Discovery, Expectations, Mode, RealTree, SourceSnapshot};

use super::{World, coverage_item, read};

/// A case every executor runs.
const RUN_CASE: &str = "V2-RUNTIME-slice-reads-twice";

/// A piece of item 13.
enum Part {
    /// Words that state no requirement of their own.
    Glue(&'static str),
    /// The words of one requirement, its row, and the tests that meet it on
    /// Windows. None means that the row is a gap there.
    Requirement(&'static str, &'static str, &'static [&'static str]),
}

use Part::{Glue, Requirement};

/// Item 13 of the required coverage, requirement by requirement.
///
/// The slice has no function value, closure or interface value, and the import
/// graph of a program has no cycle, so a cross-module tail call cannot repeat
/// without an indirect callee.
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
    Requirement("indirect,", "tailCallIndirect", &[]),
    Requirement("and cross-module callees,", "tailCallCrossModule", &[]),
    Requirement("closures,", "tailCallClosure", &[]),
    Requirement("interface members,", "tailCallInterfaceMember", &[]),
    Requirement(
        "and `return await`",
        "tailCallReturnAwait",
        &[
            "tail_awaits_run_in_constant_space",
            "a_deep_tail_chain_follows_the_reference",
        ],
    ),
    Glue("reuse their activation for at least 100,000 transfers."),
    Requirement(
        "Non-tail recursion 100,000 deep completes within context memory, with no \
         native stack frame per activation.",
        "nonTailRecursion",
        &[],
    ),
    Requirement(
        "Unbounded recursion ends in the memory host event.",
        "memoryHostEvent",
        &[],
    ),
    Requirement(
        "Deep release is iterative;",
        "iterativeRelease",
        &["a_value_nested_a_hundred_thousand_deep_releases_without_stack"],
    ),
    Requirement(
        "live and peak storage are accounted at counts that differ by ten;",
        "storageAccounting",
        &["an_allocating_loop_has_a_live_size_that_does_not_grow_with_its_iterations"],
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
        "`ensures … else`,",
        "pendingEnsuresElse",
        &["a_pending_exit_guard_prevents_the_tail_transfer"],
    ),
    Requirement("widening,", "pendingWidening", &[]),
    Requirement("or cleanup", "pendingCleanup", &[]),
    Glue("prevents a tail transfer. A built executable on Windows"),
    Requirement(
        "exits with the four fixed statuses for its own endings",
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
        &[],
    ),
    Requirement(
        "and one holding a callable gives the observation error.",
        "callableObservationError",
        &[],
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
        "a_completed_run_is_read_from_its_dump",
        &["the_status_of_a_native_run_is_the_one_of_its_ending"],
    ),
    (
        "a_truncated_dump_is_unobserved_never_matched",
        &["a_malformed_output_is_a_failure"],
    ),
    (
        "a_dump_that_was_cut_off_is_not_observable",
        &["a_malformed_output_is_a_failure"],
    ),
    (
        "a_linked_demo_runs_as_an_exe",
        &["the_cases_exit_as_their_expectations_say"],
    ),
    ("linked_programs_agree_with_the_stepper", &["slice_agrees"]),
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
        "a_hundred_thousand_tail_calls_run_in_bounded_frames_and_live_size",
        &["tail_transfer_has_constant_space"],
    ),
    (
        "a_form_outside_the_slice_is_not_lowered_and_names_the_form",
        &["the_refusal_is_the_first_form"],
    ),
    (
        "every_lowered_program_verifies",
        &["the_whole_corpus_is_classified"],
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
        &["an_operation_number_is_the_position_of_the_operation_the_verifier_admits"],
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
        &["atk_native_gaps_complete", "every_gap_has_an_owner"],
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
        &["every_windows_cell_says_what_native_code_did"],
    ),
    (
        "a_cell_that_matches_but_is_marked_pending_fails",
        &["the_whole_corpus_is_classified"],
    ),
    (
        "every_arm_of_the_interpreters_native_dispatch_calls_the_native_code",
        &["every_row_of_the_table_is_implemented"],
    ),
    (
        "no_native_has_a_second_implementation_in_the_interpreter",
        &["native_vectors"],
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
        &["runner_command_reports_mismatch_path_and_observation_error"],
    ),
    (
        "a_malformed_world_fails_its_case_and_not_the_corpus",
        &["runner_command_reports_mismatch_path_and_observation_error"],
    ),
];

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

/// The executable operations of the corpus, each with one of its cases. The
/// parity inventory lists every executable case, so its rows name them all.
fn executable_operations() -> BTreeMap<&'static str, &'static Case> {
    let inventory = Inventory::from_path(parity_path()).expect("the inventory reads");
    let mut operations = BTreeMap::new();
    for case in World::get().corpus.cases() {
        let manifest = case.manifest();
        if inventory.get(&manifest.id).is_some() {
            operations
                .entry(manifest.operation.as_str())
                .or_insert(case);
        }
    }
    operations
}

/// The commands that make an executable for a target triple, each with whether
/// `vibra` supports it: the lines of the command table that take `--target`.
fn build_commands() -> BTreeMap<String, bool> {
    let table = read("crates/vibra-cli/src/inventory.rs");
    table
        .split("\n    Line {\n")
        .skip(1)
        .filter_map(|line| line.split_once("\n    },").map(|(line, _)| line))
        .filter(|line| line.contains("name: \"--target\""))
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
        GapKind::Form => form::SLICE
            .iter()
            .chain(form::REFUSED)
            .map(|name| (*name).to_owned())
            .collect(),
        GapKind::Intrinsic => CompilerIntrinsic::all()
            .into_iter()
            .map(CompilerIntrinsic::symbol)
            .collect(),
        GapKind::NativeRow => NATIVE_ROWS.iter().map(|row| row.name()).collect(),
        GapKind::HostOperation => HostOp::ALL
            .iter()
            .map(|operation| operation.symbol().to_owned())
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
    commands: BTreeMap<String, bool>,
    operations: BTreeMap<&'static str, bool>,
    /// The platforms the build refuses to link for, whatever the program.
    refused: Vec<Column>,
}

impl Truth {
    fn new() -> Self {
        let operations = executable_operations()
            .into_iter()
            .map(|(name, case)| (name, runs(case)))
            .collect();
        Self {
            commands: build_commands(),
            operations,
            refused: refused_platforms(),
        }
    }

    /// Whether native code supports the element `name` of `kind` on `column`,
    /// or `None` when this host cannot tell.
    fn supported(&self, kind: GapKind, name: &str, column: Column) -> Option<bool> {
        match column {
            Column::Stepper => None,
            Column::Windows => self.on_windows(kind, name),
            Column::Linux | Column::Macos => {
                self.refused.contains(&column).then_some(false)
            }
        }
    }

    fn on_windows(&self, kind: GapKind, name: &str) -> Option<bool> {
        match kind {
            GapKind::Form => Some(form::SLICE.contains(&name)),
            GapKind::Intrinsic | GapKind::NativeRow => {
                Some(INTRINSIC_ROWS.iter().any(|row| row.symbol() == name))
            }
            GapKind::HostOperation => Some(
                vibra_exec::HOST_ROWS
                    .iter()
                    .any(|operation| operation.symbol() == name),
            ),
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
            GapKind::Suite => Some(false),
        }
    }
}

/// Whether the launcher admits a leaf of a provider `chosen` picks: it refuses
/// the plan of a provider that has no driver. The driver of directories is for
/// Windows alone, so its absence on another host says nothing of Windows.
fn launched(chosen: impl Fn(Provider) -> bool) -> Option<bool> {
    let mut providers = PROVIDERS.iter().map(|row| row.provider);
    let admitted = providers.any(|provider| chosen(provider) && has_driver(provider));
    (admitted || cfg!(windows)).then_some(admitted)
}

/// Whether native code runs the operation of `case`. Nothing is built: an
/// operation it runs fails for want of a linker, and one it does not run is
/// refused before that. A host without a native executor asks the stepper,
/// which refuses the same operations.
fn runs(case: &Case) -> bool {
    let executor = if vibra_build::native_target().is_ok() {
        Executor::Native
    } else {
        Executor::Stepper
    };
    let mut no_tools = Executables::with_tools(
        PathBuf::new(),
        || Toolchain::discover(&vibra_build::Sources::default()),
        || Err(String::new()),
    );
    !matches!(
        differential::observe(case, executor, Quota::Unbounded, &mut no_tools),
        Ok(Observed::Unavailable(_))
    )
}

/// The platforms other than Windows that `vibra-build` links for on no host.
fn refused_platforms() -> Vec<Column> {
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
    [
        (Column::Linux, Target::LINUX_X64.triple()),
        (Column::Macos, "aarch64-apple-darwin"),
    ]
    .into_iter()
    .filter(|(_, triple)| {
        let options = BuildOptions {
            triple: (*triple).to_owned(),
            toolchain: Toolchain {
                link: PathBuf::from("no-such-linker"),
                library_dirs: Vec::new(),
                msvc_version: String::new(),
                sdk_version: String::new(),
            },
            archive: PathBuf::from("no-such-archive"),
            work_dir: PathBuf::from("no-such-work"),
            output: PathBuf::from("no-such-output"),
        };
        matches!(
            build_target(&target, &options),
            Err(BuildError::Unsupported { .. })
        )
    })
    .map(|(column, _)| column)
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

/// `text` with the cell `column` of one row inverted.
fn inverted(text: &str, kind: GapKind, name: &str, column: Column) -> String {
    let mut fields = fields(text, kind, name);
    let position = GAPS_HEADER
        .split('\t')
        .position(|header| header == column.as_str())
        .expect("a platform has a column");
    fields[position] = if fields[position] == Support::Gap.as_str() {
        Support::Supported.as_str()
    } else {
        Support::Gap.as_str()
    };
    with_row(text, kind, name, Some(&fields))
}

/// `ATK-native-gaps-complete`: the file has one row for each element of each
/// list and each cell is true. For each kind, a row left out, a row invented,
/// a cell inverted and an element the file does not know are each reported,
/// alone, by kind and name.
#[test]
fn atk_native_gaps_complete_and_true() {
    let text = text();
    let lists = lists();
    let truth = Truth::new();
    assert_eq!(truth.refused, [Column::Linux, Column::Macos]);
    assert_eq!(faults(&parse(&text), &lists, &truth), []);

    for &kind in GapKind::ALL {
        let names = &lists[&kind];
        let name = names
            .iter()
            .find(|name| truth.on_windows(kind, name).is_some())
            .unwrap_or_else(|| panic!("no {kind} is decided on this host"));

        let removed = with_row(&text, kind, name, None);
        assert_eq!(
            faults(&parse(&removed), &lists, &truth),
            [Fault::Missing(kind, name.clone())]
        );

        let invented = format!("{text}{kind}\tinvented\tgap\tgap\tgap\tv0.0.3-m1\n");
        assert_eq!(
            faults(&parse(&invented), &lists, &truth),
            [Fault::Invented(kind, "invented".to_owned())]
        );

        for column in PLATFORMS {
            let untrue = inverted(&text, kind, name, column);
            assert_eq!(
                faults(&parse(&untrue), &lists, &truth),
                [Fault::Untrue(kind, name.clone(), column)]
            );
        }

        let mut longer = lists.clone();
        longer
            .entry(kind)
            .or_default()
            .insert("addedVariant".to_owned());
        assert_eq!(
            faults(&parse(&text), &longer, &truth),
            [Fault::Missing(kind, "addedVariant".to_owned())]
        );
    }
}

/// A `supported` cell holds for a form of `SLICE` and a `gap` cell for one of
/// `REFUSED`; each the other way round is untrue.
#[test]
fn a_form_is_supported_exactly_when_the_slice_has_it() {
    let text = text();
    let lists = lists();
    let truth = Truth::new();
    let gaps = parse(&text);
    for (name, cell) in [
        (form::LITERAL, Support::Supported),
        (form::MATCH, Support::Gap),
    ] {
        assert_eq!(
            gaps.get(GapKind::Form, name).map(|row| row.windows),
            Some(cell)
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

/// Every gap names a milestone of v0.0.3, and the reader refuses a copy whose
/// gap has no owner or one that does not exist.
#[test]
fn every_gap_has_an_owner() {
    let text = text();
    let (kind, name) = (GapKind::Form, form::MATCH);
    let line = line_of(&text, kind, name);
    for (owner, message) in [
        ("", "the gap of form `Expr::Match` has no owner"),
        (
            "v0.0.3-m4",
            "form `Expr::Match`: the owner `v0.0.3-m4` is no milestone of v0.0.3",
        ),
    ] {
        let mut row = fields(&text, kind, name);
        row[5] = owner;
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
    for row in gaps.rows() {
        let owner = row.owner.expect("every row has a gap");
        if row.windows == Support::Supported {
            assert_eq!(owner, NATIVE_POSIX_OWNER, "{row:?}");
        }
        assert_eq!(
            owner == NATIVE_BUILD_OWNER,
            row.kind == GapKind::Command,
            "{row:?}"
        );
    }
    for (constructor, intrinsic) in [
        (form::BYTES_CONSTRUCTOR, "bytes.fromList"),
        (form::STR_CONSTRUCTOR, "str.fromChars"),
    ] {
        let form = gaps.get(GapKind::Form, constructor).expect("a row");
        let packs = gaps.get(GapKind::Intrinsic, intrinsic).expect("a row");
        assert_eq!((form.windows, packs.windows), (Support::Gap, Support::Gap));
        assert_eq!(form.owner, packs.owner);
        assert_eq!(form.owner, Some(NATIVE_WINDOWS_OWNER));
    }
}

/// The reader refuses a name listed twice, an unknown kind, an unknown cell, a
/// row of another width, an empty name, and a file without its header. A row
/// without a gap needs no owner.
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

/// What the lowering of the previous checked IR admitted or refused by name,
/// and the rows that hold each construct now. The plain integer operations are
/// [`OLD_INTEGER_MEMBERS`].
const OLD_CONSTRUCTS: &[(&str, &[(GapKind, &str)])] = &[
    (
        "a literal",
        &[
            (GapKind::Form, "Expr::Literal"),
            (GapKind::Form, "other literal"),
        ],
    ),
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
    ("an indirect call", &[(GapKind::Form, "CallTarget::Value")]),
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
    (
        "a host call",
        &[
            (GapKind::Form, "FunctionBody::Host"),
            (GapKind::Form, "unsupported host operation"),
        ],
    ),
    (
        "a host answer that is a record",
        &[
            (GapKind::HostOperation, "fs.metadataStat"),
            (GapKind::HostOperation, "time.nowWall"),
            (GapKind::HostOperation, "time.nowMonotonic"),
        ],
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
            (GapKind::Form, "unsupported intrinsic"),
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
    (
        "a match",
        &[
            (GapKind::Form, "Expr::Match"),
            (GapKind::Form, "other pattern"),
        ],
    ),
    (
        "a widening",
        &[
            (GapKind::Form, "Expr::WidenToInterface"),
            (GapKind::Form, "Expr::WidenAtom"),
        ],
    ),
    ("a try", &[(GapKind::Form, "Expr::Try")]),
    (
        "a record and its projection",
        &[
            (GapKind::Form, "Construction::Record"),
            (GapKind::Form, "Expr::Field"),
        ],
    ),
    ("a variant", &[(GapKind::Form, "Construction::Case")]),
    ("a wrapper", &[(GapKind::Form, "Construction::Wrapper")]),
    (
        "a tuple and its projection",
        &[
            (GapKind::Form, "Construction::Tuple"),
            (GapKind::Form, "other pattern"),
        ],
    ),
    ("an array", &[(GapKind::Form, "Construction::List")]),
    ("a dict", &[(GapKind::Form, "Construction::Dict")]),
    ("a lookup", &[(GapKind::Form, "Expr::Lookup")]),
    (
        "a call of a contract member",
        &[
            (GapKind::Form, "CallTarget::Contract"),
            (GapKind::Form, "non-static contract call"),
        ],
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
/// and never both.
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

/// No `matched` cell of the parity inventory is contradicted. A copy that marks
/// `matched` a case that uses a refused form, a case on a platform without
/// support, or a case of an operation native code does not run is, and so is
/// the inventory itself against a gap inventory without a row the case uses.
#[test]
fn parity_agrees_with_the_gaps() {
    let gaps = parse(&text());
    let index = ExecutableIndex::from_corpus(&World::get().corpus);
    let inventory = Inventory::from_path(parity_path()).expect("the inventory reads");
    assert_eq!(inventory.conflicts_with(&gaps, &index), []);
    assert!(
        inventory.rows().any(|row| row.windows.is_matched()),
        "a matched cell was checked"
    );

    // Its entry is one `match` of two arms over an optional grant.
    let refused = "V2-RUNTIME-run-optional-absent";
    let conflict = |id: &str, column, kind, name: &str| GapConflict {
        case_id: id.to_owned(),
        column,
        kind,
        name: name.to_owned(),
        listed: true,
    };
    let conflicts = marked(refused, &[Column::Windows]).conflicts_with(&gaps, &index);
    assert_eq!(
        conflicts,
        [conflict(
            refused,
            Column::Windows,
            GapKind::Form,
            form::MATCH
        )]
    );
    assert_eq!(
        conflicts[0].to_string(),
        "native-parity.tsv row `V2-RUNTIME-run-optional-absent` column `windows` is \
         matched, and the case uses the form `Expr::Match`, which native-gaps.tsv \
         marks a gap there"
    );
    // Every refused form is named, not the first alone: the case calls
    // `io.readAllText`, whose body has a `try`, a `U64` literal, a `match` and
    // `Str.concat`.
    let several = "V2-RUNTIME-run-stdin";
    assert_eq!(
        marked(several, &[Column::Windows]).conflicts_with(&gaps, &index),
        [
            (GapKind::Form, form::MATCH),
            (GapKind::Form, form::TRY),
            (GapKind::Form, form::OTHER_LITERAL),
            (GapKind::Form, form::OTHER_INTRINSIC),
            (GapKind::Intrinsic, "str.concat"),
        ]
        .map(|(kind, name)| conflict(several, Column::Windows, kind, name))
    );
    // The stepper is no platform, so its column is not read.
    let stepper = marked(refused, &[Column::Stepper]);
    assert_eq!(stepper.conflicts_with(&gaps, &index), []);

    // Every kind a target uses is read: on a platform where all is a gap, each
    // is named.
    let conflicts = marked(RUN_CASE, &[Column::Linux]).conflicts_with(&gaps, &index);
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
        let expected = conflict(RUN_CASE, Column::Linux, kind, name);
        assert!(conflicts.contains(&expected), "{expected}: {conflicts:?}");
    }

    // An operation native code does not run decides alone.
    for operation in [
        ConformanceOperation::Interpret,
        ConformanceOperation::WorkspaceTest,
    ] {
        let case = executable_operations()[operation.as_str()];
        let id = case.manifest().id.as_str();
        assert_eq!(
            marked(id, &[Column::Windows]).conflicts_with(&gaps, &index),
            [conflict(
                id,
                Column::Windows,
                GapKind::Operation,
                operation.as_str()
            )]
        );
    }

    // A use the gap inventory does not list is no support.
    let shorter = with_row(&text(), GapKind::Form, form::LET_ELSE, None);
    let conflicts = inventory.conflicts_with(&parse(&shorter), &index);
    assert!(!conflicts.is_empty());
    assert!(conflicts.iter().all(|conflict| {
        !conflict.listed
            && conflict.kind == GapKind::Form
            && conflict.name == form::LET_ELSE
    }));
}
