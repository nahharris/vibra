# Step 11 wrappers

[Guide](../steps/11.md) · X3-11 · `m1/11-wrappers` · integration base
`16107d71` · [verification logs](11-logs.zip)

## Behavior and probes

- [Declared types](../../../../spec/02-type-system.md#declared-types)
  and [evaluation](../../../../spec/06-runtime.md#evaluation) give a wrapper
  one representation operand. The verifier checks its arity before consuming
  slots. The existing V4 `Arity` rejection covers empty and surplus builds.
  The observer checks kind, variant zero and one child independently.
  `wrappers_require_one_cell_and_the_checked_representation` reads the same
  payload at two declarations, checks both occurrences of the nominal path
  in each document and rejects a different singleton and malformed trees.
- [Widening](../../../../spec/02-type-system.md#widening) preserves the
  checked atom. `first_forms_and_refusals` checks one execution constant for
  the widened singleton. `atom_constants_keep_the_checked_value_part`
  compares escaped and literal A and distinct B, checks the atom storage
  kind and verifies release at both quotas.
- `nested_wrappers_and_widening_match_on_both_executors` formats twice,
  rechecks and compares the [nested result](../../../../../conformance/cases/TYPE-NOMINAL/V2-TYPE-NOMINAL-nested-atom)
  and [parameter](../../../../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-widen-atom)
  against hand-authored documents. The interpreter runs once, the stepper
  and Windows process each unbounded and at one. The [reverse conversion](../../../../../conformance/cases/TYPE-INTERFACE/V2-TYPE-INTERFACE-atom-no-narrow)
  requires `@type.mismatch` at error level on bytes 51–52, followed by a valid
  declaration. Syntax, diagnostics, public schemas, frame and ABI are unchanged.

## Accounting and remaining scope

`Expr::WidenAtom` joins the supported forms. The inverse audit flips that
row and `Construction::Wrapper` separately to check both dependencies.
The result walk still refuses types with invariants before execution. Steps
15 and 16 own those results. The existing predicate and consequence path
remains intact. Dedicated library layouts stay separate. `Str` and `Bytes`
construction remain with 36 and 37. `other literal` remains a named refusal
for constants with unsupported leaves or aggregate layouts.

Both executors move from 42 matches in 373 cases to 44 in 374, leaving
330 unavailable per executor. Linux and macOS remain pending. Of 430
capabilities, 332 have M1 as first owner, 97 M2 and one M3.

## Local verification

Tested merge `1db28e06ad4fd46b67bcfd4af5b7ccc5bec1f9d1` includes steps
09 and 62. Windows x86_64-pc-windows-msvc, rustc 1.96.1 (31fca3adb),
with warnings denied for Rust and rustdoc. System and harness bridge
archive SHA-256 digests, respectively

```
14CA270D8A2E40EB769EF985980EB77D69D664C75A895CDC38B26A964ACC7041
C2384E986665E006F181B0DB915694D5CB8BD2FD2495099C9F1AD89368DEA3A9
```

Build tests passed 48 and coverage 27. The first differential process
exited abnormally (0xffffffff) after 40 successes. A full retry with
`RUST_TEST_THREADS=3` passed all 41, including every Windows cell.

The workspace passed 3,766 tests with zero failures and six ignored.
The first corpus process exited -1 without a verdict. The same command
with `CARGO_PROFILE_DEV_OPT_LEVEL=1` passed 1,768 cases, zero failed,
unknown or unavailable. The interpreter matched 374 executable cases.
Neither native executor had a difference. Native workspace run diagnostics
remain outside comparison. Formatting, Windows and Linux Clippy, rustdoc
and all 46 boundary checks passed. The logs include both attempts and
the commands with individual exit codes. Integration review and CI remain
pending.
