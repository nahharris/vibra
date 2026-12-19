# Step 42 evidence for lazy module values

[Guide 42](../steps/42.md) covers X3-17 on branch `m1/42-lazy-globals`,
based on `272ee813`. The tested fixture is frozen at `2c520098`.
[Runtime initialization](../../../../spec/06-runtime.md#module-value-initialization)
requires one initialization per declaration per execution, shared by imports.
[Activations and memory](../../../../spec/06-runtime.md#activations-and-memory)
defines the effect of exhaustion and checkpoint quotas.

## Checks

- [The diamond](../../../../../conformance/cases/RUNTIME/V2-RUNTIME-module-value-diamond)
  reads a public string through two modules. The shared initializer reads
  a later declaration. The expected run acquires stdout, writes one
  `hello\n`, releases the grant and exits with code zero. The entry and
  expected events come from the own-library control. The workspace revision
  was recomputed from the source, project and embedded toolchain records.
  All five sources were unchanged on two formatter passes.
- `two_imports_share_one_initializer_in_the_lowered_program` checks the four
  global IDs and five reads in the prepared target, then compares the
  stepper's document at both quotas. This guards against duplicating
  common.message even when two copies would print identical text.
- [Stepper tests](../../../../../crates/vibra-nexus-eval/tests/it/globals.rs)
  record function and resume IDs at dispatch. Left enters common, which
  tail-calls make. Right reads the ready value without another transfer.
  An untaken branch never enters its initializer. After releasing the
  result, the retained size equals the live size, counting shared storage
  once. Between two successful 64 MiB runs, a 4096-byte run exhausts in
  make, leaving zero frames and zero retained or live bytes. The host
  receives zero requests. Both quotas run this sequence.
- A bad index and a parameterized initializer fail verification. Re-entry
  in hand-built IR traps as an invalid checked program and unwinds.
  The source cycle stays a static `@type.initializerCycle` error in
  `V2-TYPE-CONTROL-initializer-cycle`.

The interpreter, global transfer, code generator and linked bridge already
implement this behavior. Step 61 supplied the retained-size walk. No new
instruction, ABI, diagnostic, public schema or capability row is needed.
The two existing U8 controls remain matched. The new case adds one match.
Linux and macOS
remain pending. The 422 gap rows have 332 M1, 89 M2 and one M3 owner.
Indirect initialization stays with step 43.

## Verification

The final inventory at `a348babe` also records two inherited stale cells
per executor. Step 70 added `V2-TYPE-GENERIC-depth-associated-within`
and `V2-TYPE-GENERIC-depth-written-bound-within`. Both already agreed
under step 03. A focused run with the old inventory showed two pending
agreements and a repeat confirmed two matches at both quotas. Including
the diamond, the stepper and Windows each moved from 26 of 369 to 29
of 370 matched, with 341 unavailable and zero failures. The interpreter
matched all 370. The corpus passed 1,763 cases with no failures, unknowns
or unavailable cases. Workspace runs compare the decoded target document
and trace. Native workspace diagnostics are outside this comparison.

On x86_64-pc-windows-msvc with rustc 1.96.1 (31fca3adb), all commands
in [the handoff](../../handoff.md#verification-and-handback) and
[package checks](../../../nexus/validation.md#before-merging-a-package)
passed after reruns. Cargo used locked offline dependencies
and warnings as errors. The final corpus used CARGO_PROFILE_DEV_OPT_LEVEL=1.
The two archives, build tests (47), coverage (26), differential (41),
workspace (3700 passed, 0 failed, 6 ignored in 45 targets),
format, Windows and Linux Clippy, docs and boundary tests (46) are in
[the gate logs](42-logs.zip). The build tests preceded the final fixture
newline and inventory adjustments. Linux lint preceded the inventory edits.
The workspace, focused differential rerun and final corpus include both.

Archive SHA-256 digests for the system and harness builds respectively

```
FBCB123C91E47633A103EE7379046EA1ABAB956291E0CCF3E1E31BEAACCB0E8B
0FC9B75B2B01F1A5C3DCD39A17D9A3D37459341DCF539D3758AA1214C3015FA1
```

Local verification only. Integration review, CI and merge remain pending.
