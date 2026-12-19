# Step 03 evidence: Scalar observation

Step of v0.0.3 M1, [guide 03](../steps/03.md), X3-18. The root of an
`interpret` case is built without a prepared target, linked against the
`harness` archive, run as a process at both quotas, and observed through one
private frame, for results of type `Bool`, `U8`, `Str` and `Void`.

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `08afd25a` |
| Branch | `m1/03-scalar-observation` |
| Spec sections | 06 Native execution (Admission, Profiles), Traps, Activations and memory; 07 Case operations and inputs, Differential execution |
| Decisions | O1 to O7 of [Harness roots and private observation](../README.md#harness-roots-and-private-observation); the integrator's three rulings for this step, below |
| Target | `x86_64-pc-windows-msvc`; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper and native run |

## What was built

| Part | Where | Held by |
| --- | --- | --- |
| The tree of a result as shared vocabulary, valid by construction | `vibra-ir` `arena/tree.rs` (`Node`, `Tree::new`) | its unit tests (2) |
| The walk with a limit of nodes | `vibra-nexus` `tree.rs` (`walk`, `NODE_LIMIT`, `WalkError`) | `tree::tests` (8) |
| The root record and the frame: one codec, closed schemas, canonical spelling | `vibra-host` `root_data.rs` | `tests/it/root_data.rs` (6) |
| Admission of a root record after the shared facts | `vibra-nexus-bridge` `admission.rs` (`admit_root`, `Image`) | `tests/it/root.rs` |
| The harness runs a root and writes its frame | `vibra-nexus-bridge` `harness.rs` (`run_root`) | `tests/it/root.rs` (8) |
| The layout of both, written once | `vibra-nexus-bridge` `lib.rs`, "The root record and the frame" | the codec's tests |
| The object and the executable of a root | `vibra-build` `build_root_object`, `build_root`, `root_program_object`, `build_root_program` | `tests/it/root.rs` (4) |
| One reading of a frame for the stepper and the process | `vibra-conformance` `root.rs` (`stepper_frame`, `frame_observation`, `lowered_root`) | `tests/it/expression_root.rs` |
| The native arm of an `interpret` case and its reader | `differential.rs` (`observe_native_root`, `run_native_root`, `native_root_frame`) | `tests/it/expression_root.rs` |
| An `interpret` case uses its operation and what its root reaches | `parity.rs` (`uses`, `root_uses`) | `coverage::gaps::parity_agrees_with_the_gaps` |

The frame, one line of standard output:

```text
{format: @rootFrame.v1 root: @expression ending: @returned diagnostics: [] counters: {yields: 0u64 peakFrames: 1u64 tailTransfers: 0u64 peakLive: 64u64 live: 0u64 retained: 0u64} dispatches: [] payload: [{node: @scalar class: 0u8 bits: 7u64}]}
```

| Ending | Status | Diagnostics | Payload |
| --- | --- | --- | --- |
| `@returned` | 0 | none | the tree of the result |
| `@trap` | 1001 | the trap's, with its origin when it has one | none |
| `@memoryExhausted` | 1002 | the host event's, without origin | none |

A refused object writes no frame and ends with 1004. An argument or an input
that is not the root's, a result of more than 2^20 nodes, and a store the
harness cannot read end with 1000 and write no frame.

## The rulings of the integrator

| Ruling | What was done |
| --- | --- |
| A trap ending of a root is part of the frame | The stepper and the process both report it as an observation: verdict `unknown`, the trap's diagnostic at its origin, no host event, no document. The `interpret` handler is unchanged, since chapter 07 states no such observation: see the report's open question |
| The walk has a node limit, and a shared value counts per holding cell | `NODE_LIMIT` is 2^20 on both executors, through the one `walk`. Past it the stepper answers `RootError::Limit` and the harness ends with 1000 and no frame |
| The three inherited suites | Two have successors; the world-path suite stays a row: see below |

## Acceptance

| Requirement | Test |
| --- | --- |
| `V2-TYPE-INFER-literal-suffix` and a `Bool`, `Str`, `Void` root match on the stepper and on Windows at both quotas | `expression_root::the_scalar_roots_match_on_native_code_at_both_quotas`, `the_literal_suffix_case_matches_on_the_stepper_at_both_quotas`, `a_bool_a_str_and_a_void_root_match_hand_written_documents` |
| A complete failure frame with the expected host event and no result | `expression_root::an_injected_frame_is_read_under_its_closed_schema` |
| Rejected: a missing frame, a second frame, a frame with no line end, another version, an unknown field, a wrong root or operation, a missing diagnostic, a value beside a failed ending, a returned ending without a value, a truncated payload, a status that is not the ending's, a nonempty dispatch list | the same test, 21 injected outputs and a prefix at every tenth byte; `vibra-host` `root_data::*` reads every prefix |
| The system archive linked with an expression object refuses before any step, with `@tool.incompatibleArtifact` at the launch record | `vibra-build` `root::a_linked_root_is_refused_by_the_system_archive_and_run_by_the_harness`; `vibra-nexus-bridge` `root::the_system_profile_refuses_the_object_of_a_root_at_its_launch_record` |
| The harness refuses a root record whose entry takes an operand | `vibra-nexus-bridge` `root::harness::a_root_record_the_harness_does_not_admit_is_refused_before_any_step` |
| No argument and no input names a root | `vibra-nexus-bridge` `root::harness::no_argument_and_no_input_names_a_root`, and the linked process in the `vibra-build` test |
| The object of every M4 slice case is unchanged | `vibra-build` `root::the_object_of_every_slice_case_is_unchanged`; `vibra-codegen` is untouched |
| A matched Windows cell of an `interpret` case conflicts while the operation row is a gap and while a form its root reaches is one | `coverage::gaps::parity_agrees_with_the_gaps` |
| A case refused for a form leaves the operation row decided | `coverage::gaps::what_is_no_answer_for_an_operation_is_an_error`, `parity_agrees_with_the_gaps`, `the_cells_are_true_where_the_stepper_is_asked` |

## Parity

Measured by `differential::every_windows_cell_says_what_native_code_did`,
which fails for a stale cell either way.

| Row | Before | After |
| --- | --- | --- |
| `operation interpret` in `native-gaps.tsv` | `gap gap gap v0.0.3-m1` | `supported gap gap v0.0.3-m2` |
| Windows cell of `V2-TYPE-CONTROL-module-value` | `pending v0.0.3-m1` | `matched` |
| Windows cell of `V2-TYPE-CONTROL-module-value-forward` | `pending v0.0.3-m1` | `matched` |
| Windows cell of `V2-TYPE-GENERIC-bound-contract-expected-satisfied` | `pending v0.0.3-m1` | `matched` |
| Windows cell of `V2-TYPE-GENERIC-bound-impl-target-satisfied` | `pending v0.0.3-m1` | `matched` |
| Windows cell of `V2-TYPE-INFER-literal-suffix` | `pending v0.0.3-m1` | `matched` |
| Windows cell of `V2-TYPE-INTERFACE-assoc-any-choice` | `pending v0.0.3-m1` | `matched` |
| Windows cell of `V2-TYPE-INTERFACE-expected-positional` | `pending v0.0.3-m1` | `matched` |

These are the seven `interpret` cases the stepper already matched. No other
cell moved.

## Inherited suites

| Suite of the remainder list | Now |
| --- | --- |
| `the_two_sources_read_the_same_value` | Successor `the_scalar_roots_match_on_native_code_at_both_quotas`: the store of the stepper and the frame of a process, read by one conversion; row removed |
| `linked_hand_built_programs_agree_with_the_stepper` | Successor `linked_hand_built_roots_agree_with_the_stepper`: eight programs written in the execution IR, each stepped and linked, at both quotas and under two limits; row removed |
| `the_world_path_is_a_relative_vibon_file_of_the_case` | Still a row. No frame answers it: it is about the path of a host world in a case manifest |

## Verification

The block of [`handoff.md`](../../handoff.md), on Windows, at the tested SHA
of the report.
