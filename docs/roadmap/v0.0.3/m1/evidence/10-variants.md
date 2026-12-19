# Step 10 variants

The [step guide](../steps/10.md) covers declared cases and conditional
evaluation under X3-11. Integration base `968abe72`, branch
`m1/10-variants`. The [gate logs](10-logs.zip) record local checks.

## Expected behavior and probes

- [Declared types and joins](../../../../spec/02-type-system.md#declared-types)
  fix case and field order. [Value encoding](../../../../spec/06-runtime.md)
  preserves nominal type identity and omits the payload for an empty case.
  `variant_tags_and_fields_follow_the_checked_declaration` checks two
  equal-shaped cases with out-of-order labels, an unknown tag, the wrong
  kind and a missing payload. `a_nested_variant_literal_keeps_its_discriminants`
  checks a literal of type `Option(List(Option(U8)))` and releases its cells.
- [Evaluation](../../../../spec/06-runtime.md#evaluation) runs only the
  selected branch. [The new case](../../../../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-if-selected-variant)
  expects `Bool.false()` and puts a recursive call on each inactive edge.
  `an_if_checks_both_edges_but_runs_only_one` also checks two returning
  branches, a local binding, and whole-program refusal of an inactive
  general `match`. Both arms are preflighted. Only paths that fall through
  reach the continuation, with the result in the same slot.
- `selected_variants_match_on_both_executors` formats twice, rechecks and
  compares the conditional and [recursive tree](../../../../../conformance/cases/TYPE-NOMINAL/V2-TYPE-NOMINAL-recursive-list)
  against the hand-written documents. The interpreter runs once and the
  stepper and Windows process run unbounded and at quota one.
- The existing cases `V2-TYPE-CONTROL-if-not-bool` and
  `V2-CONTRACT-where-on-variant` require `@type.mismatch` at bytes 26–30
  and `@type.invalidInvariant` at 21–80, both errors. The checked IR also
  rejects variant invariants at type definition. No syntax, diagnostic,
  protocol, ABI, registry or public schema changes.

## Accounting

The existing store layout uses a scalar for Bool and an enum object for
every other case. The frame carries the structural tree. The renderer
indexes the reachable closed field types before execution and reads a
finite result iteratively, including lists that refer back to a variant.
No additional object layout is needed.

Stepper and Windows each move from 29/372 to 31/373 matches. Only the two
cases above change. Linux and macOS remain pending. Of 421 capability
rows, 330 have M1 as first owner, 90 M2 and one M3. `Expr::If` moves to M2
for the remaining platforms. The former suite row
`an_if_evaluates_only_the_selected_arm` has two tested successors in
`HOMES`. General match remains with 18, floating fields with 07 and
unreachable code after divergence with 22.

## Local verification

Tested merge `0305ee86148d6243cfcbec147267cf467ccd3a6f` includes step 23.
Windows x86_64-pc-windows-msvc, rustc 1.96.1 (31fca3adb).
All commands in the archived status.txt exited zero. Both bridge archives
built. Build tests passed 47, differential 41, coverage 26 and boundary 46.
The workspace passed 3,727 tests across 45 targets with six ignored and
zero failures. Formatting, Clippy for Windows and x86_64-unknown-linux-gnu
and rustdoc passed. The independent corpus passed 1,766 cases with zero
failed, unknown or unavailable. Of the 373 executable cases the interpreter
matched all, the stepper and Windows each matched 31 with 342 unavailable
and no failures. Native workspace run diagnostics are outside the comparison.
Integration review and CI remain pending.

SHA-256 for the system and harness bridge archives, respectively

```
BB59DE11B1A44546F9FF779E5048710175D0F7C3C98394D662504ED17FDC2782
F06E4039C252AB362D950C917067F46F8946CCFD450A0B566561B66C2D53593D
```
