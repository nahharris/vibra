# 07 Floating point (X3-10)

Registered against `c1006569`. Chapter 06 "Floating-point operations" and
"NaN", with 06 "Compiler intrinsic registry", "Canonical value encoding" and
07 "Differential execution". No source, diagnostic, formatter, registry
signature or schema change.

## What runs

- **Rows.** `add`, `sub`, `mul`, `div`, `neg`, `equal` and `compareTotal` of
  `F32` and then `F64` are intrinsic slots 185 to 198, appended after
  `str.equal` (184, step 63). ABI 17. `toStr` and `parse` stay refused by
  name for step 08.
- **Cells.** An `F32` is an `F32` cell holding its IEEE bits in the low 32
  bits, an `F64` an `F64` cell holding its 64 bits. The lowering writes the
  bits of the checked constant, so a negative zero keeps its sign.
  `Context::scalar` refuses an `F32` cell with a high bit set.
- **Arithmetic.** `vibra-nexus` `float.rs` is the one place the runtime
  computes a float row, at the precision of the operand type. Division by
  zero is a value.
- **Equality and order.** `equal` is IEEE equality. `compareTotal`
  canonicalizes both operands and then applies `totalOrder`, so every NaN is
  one value above positive infinity and `-0.0` is below `0.0`.
- **Observation.** The value walk reads a NaN as the canonical NaN of its
  width. `assert.equal` and the root renderer both read through the walk, so
  neither sees a sign or a payload. Arithmetic keeps the NaN the processor
  produced, which the chapter allows.
- **Rendering.** The root renderer reads `F32` and `F64`, and the lowering
  takes `assert.equal` at both, so the two sets still agree.

## Host tests

| Crate | Tests |
| --- | --- |
| `vibra-nexus` (`float.rs`) | `every_nan_is_the_one_canonical_nan_and_nothing_else_changes`, `equal_is_ieee_equality`, `compare_total_orders_the_zeros_and_puts_every_nan_last`, `arithmetic_rounds_at_the_precision_of_its_type`, `division_by_zero_and_negation_are_values`, `an_operand_that_is_no_value_of_the_type_has_no_answer` |
| `vibra-nexus` (`intrinsic.rs`) | `every_vector_of_every_float_row_matches_through_the_context`, `the_exceptional_values_of_each_width_follow_the_specification`, `assert_equal_sees_one_nan_and_two_zeros`, `a_float_row_over_a_wrong_operand_is_a_toolchain_defect`, `a_total_comparison_that_cannot_allocate_is_the_host_event`, and the float arms of `a_row_runs_over_exactly_its_operand_count` and `a_row_outside_the_list_is_a_toolchain_defect` |
| `vibra-nexus` (`tree.rs`) | `a_nan_is_walked_as_the_one_canonical_nan_of_its_width` |
| `vibra-exec` | float arms of `the_rows_with_a_rule_are_those_of_the_slice`, `the_result_of_a_row_has_the_class_of_its_rule` and `atk_native_verify_intrinsic` (arity and wrong classes); `a_float_scalar_prints_its_class_and_every_bit` |
| `vibra-lower` | `floats_at_their_exceptional_values_through_every_row` (interpreter and stepper at both quotas), `the_text_rows_of_a_float_stay_refused_by_name`, the `F64` wrapper arm of `first_forms_and_refusals` |
| `vibra-conformance` | `a_hand_built_float_is_rendered_from_its_bits_with_one_nan`, `float_rows_on_every_executor`, float rows of `a_tree_that_does_not_fit_the_checked_type_is_a_named_failure` |
| `vibra-nexus-bridge` | boundary table rows 185 to 198 and ABI 17; admission pins; misuse row count 199 |

The acceptance items map to these: both NaN signs and several payloads
(`NANS_32`, `NANS_64` in `float.rs`, and the walk and renderer tests), a NaN
unequal to itself, equal zeros ordered distinctly, and `2^24 + 1`, which ties
to `2^24` in `F32` and is exact in `F64`.

## Corpus

Seven new cases, each expectation derived from the chapter:

| Case | Observation |
| --- | --- |
| `V2-RUNTIME-float-nan-negated` | a negated NaN is `@nan` |
| `V2-RUNTIME-float-zero-order` | zeros equal; `-0.0` less than `0.0` |
| `V2-RUNTIME-float-total-nan` | a NaN and its negation are one value, above both infinities; unequal under `equal` |
| `V2-RUNTIME-float-round-width` | `16777216.0f32` and `16777217.0f64` |
| `V2-RUNTIME-float-aggregate` | `-0.0`, `0.0`, both infinities, a NaN and `3.0` through a `List(F32)` |
| `V2-RUNTIME-float-arithmetic` | the five arithmetic rows at `F64` |
| `V2-RUNTIME-float-assert-nan` | `assert.equal` holds for a NaN and its negation at both widths (`workspaceTest`) |

The `revision` hash in `V2-RUNTIME-float-assert-nan/test-run.vibon` is the
content hash of the case's tree. It was read from the interpreter's first
run, which differed from the hand-written expectation in that field only.

## Inventory

- Parity: 437 to 444 cases. Stepper and Windows each 192 to 204 matched and
  245 to 240 pending. Moved: the seven new cases,
  `V2-RUNTIME-float-nan-observed`, `V2-RUNTIME-float-ops`, and three cases
  floats complete: `V2-TYPE-NOMINAL-wrapper`,
  `V2-TYPE-NOMINAL-variant-fields` and `V2-TYPE-CONTROL-let-wrapper-pattern`.
- The three were found by a [trial run](runs/07/trial-all-pending-marked-matched.log)
  with every pending M1 cell marked `matched`: 240 cases were refused as
  unavailable on both executors, none disagreed, and these three agreed. The
  file was restored and only the three were promoted.
- Gaps: the 14 float intrinsic rows are `supported` on Windows and owed by
  M2. M1 obligations 133 to 119. `f32.parse`, `f32.toStr`, `f64.parse` and
  `f64.toStr` stay gaps owed by M1. `other literal` stays out of
  `form::SLICE`: `Char`, `Bytes` and `Dict` literals remain.

## Integration

Merged `origin/v0.0.3/m1` four times: at `b64be9c4` (steps 25 and 17), at
`a378099b` (step 28), at `f2c823da` (steps 43, 55, 30 and 63) and at
`51304b2e` (a guide change only). The first two brought no intrinsic row and
no ABI change.

- The first merged head, `086ef4cf`, failed two differential tests on one
  stale cell: `V2-TYPE-INFER-constructor-wrapped` agrees on the stepper and on
  Windows once floats meet the landed steps. [Logs](runs/07/merged-stale-cell/).
  The cell was promoted in `2408d318`, and the whole block passed on that
  head. [Logs](runs/07/merged-b64be9c4/).
- Against `a378099b`: parity 443 to 450 cases, stepper and Windows each 223
  to 236 matched and 220 to 214 pending. Thirteen cells moved: the twelve
  above and `V2-TYPE-INFER-constructor-wrapped`. M1 gap obligations 129 to
  115. [Logs](runs/07/merged/).
- Steps 30 and 63 each took an ABI (15 and 16) and 63 appended `str.equal`
  at 184. The landed row keeps its position: the float rows moved to 185 to
  198 in `vibra-exec` `INTRINSIC_ROWS` and `vibra-nexus` `INTRINSICS`, and
  this step took ABI 17. Moved pins: `ABI_VERSION`, the boundary table, the
  admission pairs (18, 17), (16, 17), (2, 17), `PREVIOUS_ABI` 16 and
  `fixture.abi` 17, misuse `(0, 1, 199)`, and the row counts and slices in
  nexus `intrinsic::tests`, codegen `totality.rs`, the nexus-eval stepping
  test and `vibra-exec` `tests/it/intrinsic.rs`.
- Against `f2c823da`: parity 450 to 457 cases, stepper and Windows each 252
  to 265 matched and 198 to 192 pending. M1 gap obligations 126 to 112. The
  differential tests named no stale cell. A [trial run](runs/07/trial-merged-30-63-all-pending-marked-matched.log)
  with every remaining pending M1 cell marked `matched` found all 192
  unavailable on both executors and none in disagreement, so no further cell
  was promoted.

## Results

Tested `8e6bfbba` on Windows MSVC (`x86_64-pc-windows-msvc`, rustc 1.96.1,
cargo 1.96.1) with `RUSTFLAGS` and `RUSTDOCFLAGS` at `-D warnings`. Commands,
exit codes and raw logs are in [runs/07/merged-30-63](runs/07/merged-30-63/);
every command exited zero.

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check`, Clippy (Windows and Linux target), `cargo doc`, `git diff --check` | exit 0 |
| System and harness archives | built; SHA-256 `C6B5218C…71ED45DB` and `184F2AF7…8F42F78B` |
| `vibra-build` | 48 passed |
| `vibra-conformance differential` | 44 passed |
| `vibra-conformance coverage` | 31 passed |
| Boundary selection | 46 passed |
| Workspace | 46 targets, 3978 passed, 0 failed, 6 ignored |
| Corpus | 1857 passed, 0 failed, 0 unknown, 0 unavailable |
| Interpreter | 457 matched |
| Stepper, native (Windows) | 265 matched, 0 pending, 192 unavailable, 0 failed each |

No difference between executors was observed. Linux and macOS were not
executed; the Linux target was linted only. The run at `d252b1a7`, before
any merge, is in [runs/07/final](runs/07/final/).
