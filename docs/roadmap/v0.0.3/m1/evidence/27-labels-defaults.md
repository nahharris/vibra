# Step 27 evidence: Labels and defaults

[Guide 27](../steps/27.md) covers labelled operands and default values of
calls under X3-14. Integration base `v0.0.3/m1` at `5cf405fc`, merged up to
`5acb4be0` (steps 10, 62, 09, 11, 68, 21 and 18). Branch
`m1/27-labels-defaults`.

## What was built

A direct or static contract call evaluates written operands once, in written
order, then fills each omitted label from the selected declaration in
canonical label order. A supplied operand leaves that default unevaluated.
The complete operand vector is transferred to the call or captured in the
plan. `Expr::Default` is in the lowering slice. A free-standing placeholder
and a placeholder without a matching default are malformed after preflight.

Defaults that hold a function value stay `Expr::Function` or `Expr::Closure`.
A dict default stays `other literal`. After step 10, a list or variant
constant default lowers with the rest of the constant layout.

## Checks

- `omitted_and_supplied_labelled_defaults` covers an omitted `U8` default, a
  supplied `U8` label, and a labelled argument written before a positional
  one.
- `omitted_defaults_fill_in_canonical_label_order` reads the emitted scalars
  `2` then `1` for labels `a` and `z`.
- `a_supplied_label_does_not_emit_its_default` finds only the written `3`.
- `a_supplied_label_skips_a_default_that_reads_a_module_value` returns the
  written value; omitting the label reads the module value.
- `an_omitted_list_default_is_the_checked_constant` returns `[]`.
- `exhausting_memory_while_materializing_a_default_releases_staged_values`
  exhausts a `Str` default and checks live size against retained size.
- `residual_default_shapes_keep_their_own_refusal` keeps a dict default and a
  function default on their own refused names.
- `built over omitted labelled defaults` captures the filled vector in a plan.
- Static refusals: `V2-SRC-CALLS-labelled-unknown`,
  `V2-SRC-CALLS-labelled-duplicate`, `V2-SRC-CALLS-label-on-positional`.
- Measured U8 controls, stepper and Windows, unbounded and quota one:
  [labelled U8](../../../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-labelled-u8),
  [omitted default](../../../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-default-u8-omitted),
  [supplied default](../../../../conformance/cases/SRC-CALLS/V2-SRC-CALLS-default-u8-supplied).
  Documents were written from the specification.

## Pending cases named by the guide

These stay pending because a reachable use is still refused. The first
refusal measured on the stepper after the last merge is named.

| Case | Still refused |
| --- | --- |
| `V2-SRC-CALLS-labelled-any-position` | `other literal` (`U64`, step 04) |
| `V2-SRC-CALLS-labelled-default` | `other literal` (`U64`, step 04) |
| `V2-TYPE-INTERFACE-labelled-member` | `Expr::WidenToInterface` (step 12) |
| `V2-TYPE-INTERFACE-labelled-default-member` | `non-static contract call` |
| `V2-SRC-CALLS-default-generic` | `other literal` (`U64`/`I32`, step 04); list rows |
| `V2-SRC-CALLS-default-dict` | `other literal` (`I32`, step 04); `Construction::Dict` |
| `V2-SRC-CALLS-default-proc-option-none` | `other literal` (`I32`, step 04) |
| `V2-SRC-CALLS-default-fn-*` | `other literal` (`I32`, step 04); `Expr::Function` or `Expr::Closure` (step 25) |
| `V2-TYPE-NOMINAL-fn-type-distinct-labels` | `Expr::Function` (step 25/29) |

`CallTarget::Value` and `non-static contract call` stay separate refused names.

## Accounting

`form Expr::Default` moved from `gap gap gap v0.0.3-m1` to
`supported gap gap v0.0.3-m2`. Stepper and Windows each gained the three U8
cases. After the merges, stepper and Windows are 64 matched of 383. Linux and
macOS stay pending.

## Verification

The [handoff](../../handoff.md#verification-and-handback) block and the
[package checks](../../../nexus/validation.md#before-merging-a-package), on
Windows x86_64-pc-windows-msvc, rustc 1.96.1, at `e873c142` after the last
merge. Logs: [runs/27](runs/27/).

| Command | Exit | Count |
| --- | ---: | --- |
| build system and harness archives | 0, 0 | |
| `cargo test -p vibra-build --all-features` | 0 | 48 passed |
| differential | 0 | 41 passed |
| coverage | 0 | 27 passed |
| workspace | 0 | 3798 passed, 0 failed, 6 ignored |
| corpus | 0 | 1777 passed; 64 matched on stepper and Windows |
| fmt, clippy Windows and Linux, doc, boundary, `git diff --check` | 0 | boundary 46 passed |
