# Step 28 • Operand order

[Guide](../steps/28.md) · X3-14 · branch `m1/28-operand-order` ·
integration base `b64be9c4` · implementation and fixtures frozen at `79faac48`.

## Rule and observations

Under 02 (Application, Functions as values, Generics and Interfaces) and
06 (Evaluation, Generic instantiation and Tail calls), a call keeps the
selected value through evaluation of its explicit operands. The checker
preserves interleaving. Lowering assigns a unique slot to each destination,
evaluates the callee and written operands once, then invokes the selected
defaults for missing labels in canonical order. The transfer consumes the
complete vector in parameter order. The [environment layout](../design/descriptors.md)
uses existing function captures. No new instruction, ABI, intrinsic,
diagnostic, public schema or source syntax is needed.

- `V2-SRC-CALLS-indirect-default` selects two functions with the same type.
  The expected tuple is (1 + 3, (2 + 7) + (2 + 8)) = (4, 19).
- `V2-SRC-CALLS-indirect-order` writes C in the callee and Z, P, A in
  the labelled, positional and labelled arguments. The omitted b gives
  (8 + 1) − (6 + 3) = 0. `atk_native_submit_once_quota_one` independently
  checks dispatches 3, 5, 7 and 9 against the completed events.
- `indirect_defaults_run_once_in_label_order_after_written_operands`
  counts entries for a and b, none for supplied z, after pick, last and
  first. `an_indirect_default_uses_the_selected_generic_descriptors`
  uses an open list type. `a_call_of_a_value_fills_only_omitted_labels`
  covers anonymous callables.
- `an_early_return_drops_the_held_callee_and_skips_later_arguments`
  returns none through a middle try before a divergent operand. The
  comparison drops the result and checks only interned type bytes remain.
- Both new sources format idempotently and recheck. A repeated s on a
  callable value followed by a valid function gives one
  `@type.argumentMismatch` at the second binding (bytes 118..124).
  The corpus also checks `V2-SRC-CALLS-labelled-duplicate`.

## Accounting

The form `omitted default of a callable value` moves to Windows support
with Linux and macOS left to M2. The inherited suite
`an_indirect_call_evaluates_its_callee_once_before_its_operands` retires
to named successors in HOMES. Capability rows go from 424 to 423
(M1 130 → 128, M2 293 → 294, M3 1). Relative to the merged base,
the two new rows take the inventory from 441 to 443 programs.

The five guide cases under `V2-SRC-CALLS-` (`callee-expression`,
`function-value`, `default-fn-named`, `default-fn-anonymous` and
`default-fn-generic`) already matched on the base and still agree.
`order-observed` is a workspace test of failing assertions and remains
unavailable on both backends. Its interpreter result agrees.

The first merged differential run exited 101 (40 passed, two stale-cell
assertions). Both columns named `V2-TYPE-INFER-default-open-anonymous`
and `V2-TYPE-NOMINAL-fn-type-distinct-labels`. The former returns 4
for Option.none and the latter returns 1 + 4 + 2 = 7. A ten-case run
confirmed both pending agreements before promotion and nine matches
plus the one unavailable test afterwards. No expectation changed.
Stepper and Windows each move from 219/441 to 223/443 matched, reducing
the pending inventory from 222 to 220 per column. No observation differed.

## Verification

[Raw logs and commands](28-logs.zip) include the first run and the
successful differential recheck. Tested `1253aec1` after the inventory
correction. Both bridge builds and the build tests used the same code at
`79faac48`. Windows x86_64 MSVC, rustc 1.96.1, unbounded and quota one.
System and harness SHA-256 in that order:

```text
5E9A323B3E7C14BABEF28867D11D4CBE8BE5292544B3171350FBB0653F6DC4A8
63C709CC3E3939C90228E7122A71A2A9450FA23CFEEFD1359CB65A1A503407D1
```

Build tests 48 passed, differential 42 passed on rerun, coverage 30
passed. Workspace 3,927 passed, 0 failed, 6 ignored across 46 targets.
Independent corpus 1,843 passed, 0 failed, unknown or unavailable.
Interpreter 443 matched. Stepper and linked Windows each 223 matched,
220 unavailable, 0 pending agreements and 0 failures. Linux was linted
only. No macOS execution.

Both archives, all final test selections (including 46 boundary tests),
corpus, fmt, Windows and Linux Clippy, workspace docs and diff check
exited 0. The first differential failure is retained above.
