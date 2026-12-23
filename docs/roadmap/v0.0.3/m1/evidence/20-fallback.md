# Step 20 fallback

[Guide](../steps/20.md) · X3-12 · [Verification logs](20-logs.zip)

## Contract and evidence

[Let](../../../../spec/01-source-language.md#let), 02 Coverage and
[Evaluation](../../../../spec/06-runtime.md#evaluation) require one initializer
evaluation. Only a complete match introduces names. The fallback leaves the
enclosing sequence. The source language forbids shadowing a visible name,
so the outer name and the child have different spellings in the positive
case. The checker test separately rejects shadowing.

- [Nested product](../../../../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-let-else-nested)
  expects 3 when the subject is absent, 3 after reading the first child
  but missing the second case, and 7 on success. The expression root test
  formats twice, rechecks and judges against the same document.
- [Binding escape](../../../../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-let-else-escape)
  expects @name.unknownSymbol on the use of child inside the fallback.
  The same name is in scope after endlet. A valid function follows.
- [Lowering tests](../../../../../crates/vibra-lower/tests/it/fallback.rs)
  exercise owned strings, zero live storage after release, an exit guard
  replacing the fallback candidate and a dead packed wrapper refusal.
  [Procedure visits](../../../../../crates/vibra-lower/tests/it/plans.rs)
  count one awaited subject and only the selected call at both quotas.

The existing pattern lowering already calls project, shares one failure
block, drops empty or filled projections and scratch there, and schedules
Return before installing bindings with Matched. No implementation, ABI,
frame, instruction, schema or diagnostic change was needed. Expr::LetElse
remains supported. Other pattern remains refused for the residual forms.
No capability row moves (200 M1, 224 M2, one M3).

## Verification

Registration acd0f512. Integration base 4b4b03de was already an ancestor.
The measured inventory at b49bf0555c0bed18a50233da462d6245bea1a4d4 adds
one stepper and Windows match. Linux and macOS remain pending.
Windows x86_64-pc-windows-msvc, rustc 1.96.1 (31fca3adb).
The interpreter runs once, the stepper and linked executable at quota one
and unbounded. System and harness archive SHA-256 respectively

    54AFE2AF7E678C433DDD1E3B5FC1DFC274F2BBBEB0EA05BE57E41844AA983A84
    C328914374A6F4AAF443429927714FB45BE6FA68DE69ACEE708C978181241E87

The first discovery probe caught missing rule registrations, fixed in
5ceccac8. The focused binary then passed. The first formatting check
detected CRLF in two Rust sources. Normalizing them cleared the check.

The initial coverage, boundary and workspace builds could not replace the
running corpus executable on Windows. Serial retries after it exited passed.
The archive includes status.txt with commands and exits, including retries.
The focused executable rerun (probe.log) passed and the same test passed
in the workspace. The build and lint checks started before the final TSV
updates. Differential, coverage, boundary, workspace and corpus results
include the registered cases and measured inventory.

- Workspace 3863 passed, 0 failed, 6 ignored across 46 result lines.
  Build 48, fallback 7, differential 42, coverage 28, boundary 46 passed.
  Both bridge builds, formatting, Windows and Linux Clippy, docs and
  git diff --check passed.
- Corpus 1,816 passed, zero failed, unknown or unavailable. Interpreter
  417 matched. Stepper and Windows each went from 166/416 to 167/417
  matched, with 250 unavailable, zero pending agreements and zero failures.
  No first difference. V2-RUNTIME-run-reads-note, run-reads-note-absent,
  slice-invalid-path and slice-reads-twice retained their measured cells.
  V2-TYPE-CONTROL-let-else still needs step 38 for indexing.
