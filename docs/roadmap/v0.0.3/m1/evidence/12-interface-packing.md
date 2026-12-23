# Step 12 evidence: Interface packing

Step of v0.0.3 M1, [guide 12](../steps/12.md), X3-11. An interface value is
an object of the kind `INTERFACE` with two cells: the held value and the
descriptor of its closed type. The lowering builds one for
`Expr::WidenToInterface` of a value whose type is closed, the value walk
shows it as an object whose second cell is a descriptor leaf, and the
runner converts the held value at the type the leaf names. `assert.equal`
compares two of them by descriptor index and held value. A widening of a
type open in a type parameter is refused by name until
[24](../steps/24.md), and a call through the value until
[31](../steps/31.md).

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `5acb4be0` (nothing landed after it before the verification; the merge of `origin/v0.0.3/m1` was a no-op) |
| Branch | `m1/12-interface-packing` |
| Spec sections | 02 Interface values, Widening; 06 Canonical value encoding, Value arena, Test assertions; 07 Differential execution |
| Decisions | The [descriptor design](../design/descriptors.md): Interface values, The value walk, Q1 to Q3; A2 of step 69 |
| Target | `x86_64-pc-windows-msvc`; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper and native run |
| Runtime ABI | `ABI_VERSION` 9 (was 8): the build kind `KIND_INTERFACE` (5) |
| Frame | `@rootFrame.v1`, unchanged: an interface value is an object node of kind 12 |

## What was built

| Part | Where | Held by |
| --- | --- | --- |
| `kind::INTERFACE` (12) | `vibra-ir` `arena.rs` | `vibra-nexus` `tree::tests` |
| `ObjectKind::Interface` and its rule: two cells, a descriptor second | `vibra-exec` `lib.rs`, `verify.rs` | `tests/it/classes.rs`, `inst_kinds.rs` |
| The runtime's check in `Context::build` | `vibra-nexus` `context.rs` | `entry::tests::a_forged_interface_value_is_the_defect_trap_and_takes_nothing` |
| The stepper's arm, `KIND_INTERFACE`, its code generation | `vibra-nexus-eval` `lib.rs`; `vibra-nexus-bridge` `abi.rs`, `routines.rs`; `vibra-codegen` `function.rs` | `vibra-nexus-bridge` `misuse.rs`, `boundary.rs` |
| The lowering of a widening: the operand, `Inst::Type`, the build | `vibra-lower` `emit.rs` (`Task::Widen`), `layout.rs` (`type_of`), `lib.rs` (`lower_into`) | `tests/it/source.rs` |
| The refused name `widening of an open held type` | `vibra-lower` `lib.rs` (`form::OPEN_WIDENING`) | `tests/it/source.rs`, `closed.rs` |
| The interface object of the walk | `vibra-nexus` `tree.rs` | `entry::tests::an_interface_value_holds_a_value_and_the_descriptor_of_its_type` |
| Its conversion at an interface value type | `vibra-conformance` `root.rs` (`Shape::Interface`, `Rendering::value`) | `tests/it/expression_root.rs` |
| `assert.equal` at an interface value type | `vibra-lower` `layout.rs` (`observed`); the comparison is the tree's, unchanged | `vibra-conformance` `tests/it/test_root.rs` |

## Acceptance

| Requirement | Test |
| --- | --- |
| The `U8` 200 widened to `Any` encodes as the runtime chapter's example on the stepper and on Windows at both quotas, and so does a list of two interface values with different held types | The cases `V2-TYPE-INTERFACE-any-holds-u8` and `V2-TYPE-INTERFACE-any-list-held-types`, written from chapter 06: `expression_root::interface_values_match_on_both_executors`, the corpus runner and `differential::every_windows_cell_says_what_native_code_did`. The hand-built program of `expression_root::linked_hand_built_roots_agree_with_the_stepper` compares the two frames node for node |
| A build with one cell and a build with a scalar second are refused by the verifier | `vibra-exec` `classes::an_interface_value_is_built_of_the_held_value_and_a_descriptor`, `classes::a_parameter_packed_as_a_descriptor_is_held_to_it_at_the_call`; at the boundary, `vibra-nexus-bridge` `misuse` (the cases of `descriptor_step`, `a_kind_no_build_has_is_refused`) |
| A frame whose interface node names an index no table holds is refused by the harness | `expression_root::an_interface_node_is_converted_at_the_type_its_leaf_names` (also one cell, three cells, a scalar second, and a held type no rendering converts) |
| A widening after a call is no tail call, and frames grow where the same chain without the widening does not | `expression_root::a_widening_after_a_call_keeps_the_call_out_of_tail_position`, on the stepper's counters: the plain chain peaks at 1 frame with 3 tail transfers, the widened one at 2 with 2, and a chain that widens at every link peaks at its length plus 2. The case `V2-TYPE-INTERFACE-any-after-call` shows the value on both executors |
| Two interface values that hold equal values of different types are unequal for `assert.equal`, and two that hold equal values of one type are equal | `test_root::interface_values_are_equal_by_held_type_and_held_value` against a hand-written `@testRun.v2`, on the interpreter, the stepper and Windows at both quotas (`0u8` and `void` are stored as one scalar and differ by descriptor); in the runtime, `entry::tests::an_interface_value_holds_a_value_and_the_descriptor_of_its_type` |

## Pinned layout and version tests changed

| Test | Change |
| --- | --- |
| `vibra-nexus-bridge` `boundary::a_number_of_the_boundary_belongs_to_its_version` | `ABI_VERSION` 8 to 9; `KIND_INTERFACE` 5 added |
| `vibra-nexus-bridge` `admission` | `(9, 8)` to `(10, 9)`, `PREVIOUS_ABI` 7 to 8, `(7, 8)` to `(8, 9)`, `(2, 8)` to `(2, 9)`, the version in a statement |
| `vibra-nexus-bridge` `misuse::the_union_kind_is_refused` | now `a_kind_no_build_has_is_refused`: the code 5 is the interface kind, and 6 is the first no build has |
| `vibra-exec` `inst_kinds` | the object kind `Interface` in its list |
| `vibra-nexus` `tree::tests` | the kind no walk knows is 13 |
| `vibra-lower` `tests/it/main.rs` | `SUBFORMS` 15 names to 16 |

The layout of `VibraProgram` did not change. The object of a binary target
and of a test table now carry the type table of the held types they widen.

## Parity

| File | Change |
| --- | --- |
| `native-gaps.tsv` | `form Expr::WidenToInterface` is `supported` on Windows, owner `v0.0.3-m2`; the new row `form widening of an open held type` is a gap of `v0.0.3-m1` |
| `native-parity.tsv` | three new rows, `V2-TYPE-INTERFACE-any-holds-u8`, `-any-list-held-types` and `-any-after-call`, `matched` on the stepper and on Windows |
| `rules.tsv` | the three rules of those cases, active |

Each cell was measured by `differential::the_whole_corpus_is_classified`
and `differential::every_windows_cell_says_what_native_code_did`. No other
case of the corpus changed its answer, and none failed on the stepper or on
Windows at either quota. The coverage row `pendingWidening` stays a gap: its
native check is step 54's.

## Commands

The raw logs are in [runs/12](runs/12/summary.txt).

| Command | Exit | Count |
| --- | --- | --- |
| build of the `system` archive | 0 | |
| build of the `harness` archive | 0 | |
| `cargo test -p vibra-build --all-features` | 0 | 48 passed |
| `cargo test -p vibra-conformance --all-features differential` | 0 | 41 passed |
| `cargo test -p vibra-conformance --all-features coverage` | 0 | 27 passed |
| `cargo test --workspace --all-targets --all-features --no-fail-fast` | 0 | 3801 passed, 0 failed, 6 ignored |
| corpus runner | 0 | 1777 passed, 0 failed, 0 unknown, 0 unavailable; stepper and native 64 matched, 0 pending, 319 unavailable, 0 failed |
| `cargo fmt --all --check` | 0 | |
| `cargo clippy` for the host | 0 | |
| `cargo clippy` for `x86_64-unknown-linux-gnu` | 0 | |
| `cargo doc` with `-D warnings` | 0 | |
| boundary, registry, evidence and ambient-read tests | 0 | 46 passed |
| `git diff --check` | 0 | |

Every command ran with `--locked --offline`, on `9ebb4233`.
