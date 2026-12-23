# Step 43 evidence for indirect initialization

[Guide 43](../steps/43.md) covers X3-17 on branch
`m1/43-indirect-initialization`, based on `b64be9c4`.
[Runtime initialization](../../../../spec/06-runtime.md#module-value-initialization)
requires one initialization per declaration per execution. A dependency
includes a read reached through a helper, a closure or an indirect call.
[Tests](../../../../spec/04-programs-and-packages.md#tests) start each test
with fresh module values.

## Checks

- `reachable` follows a function used as a value and a closure the entry
  creates. A capture of a module value is a read of the creator. A body
  that names the module value is a read of that body.
- A direct reader, a wrapper and a closure share one initializer ID.
  Creating the closure or the function value leaves a deferred read
  unread. Capturing the value initializes it.
- [The closure case](../../../../../conformance/cases/RUNTIME/V2-RUNTIME-module-value-closure)
  reads `U8.add(1u8 2u8)` from a direct caller and from a closure. The
  expected observation is `3u8`. The source was unchanged on two formatter
  passes.
- [Stepper tests](../../../../../crates/vibra-nexus-eval/tests/it/globals.rs)
  enter the initializer once. The direct read yields into the initializer
  before publication. The later closure read continues without another
  transfer. Exhaustion during the initializer publishes nothing. After
  releasing the readers, retained size equals live size. A fresh context
  starts empty.
- `V2-TYPE-CONTROL-module-value`, `V2-TYPE-CONTROL-module-value-forward`,
  `V2-SRC-CALLS-default-fn-module-value` and
  `V2-PROJECT-test-fresh-state` remain matched.
  `V2-GRANT-module-value-holds-model` stays pending: the stepper refuses
  `assert.equal` of `Result(Str FsError)`.

The interpreter, lowering, global transfer, code generator and linked
bridge already implement this behavior. No new instruction, ABI,
diagnostic, public schema or capability row is needed. `Expr::Global` and
`moduleValueOnce` stay supported. Linux and macOS remain pending.

## Verification

On x86_64-pc-windows-msvc with rustc 1.96.1 (31fca3adb), the commands in
[the handoff](../../handoff.md#verification-and-handback) and
[package checks](../../../nexus/validation.md#before-merging-a-package)
passed at `5fd986fe`. Cargo used locked offline dependencies and warnings
as errors. The corpus used `CARGO_PROFILE_DEV_OPT_LEVEL=1`.

The two archives, build tests (48), coverage (30), differential (43 at
`5fd986fe`, 44 after the grant-case test),
workspace (3931 passed, 0 failed, 6 ignored in 46 targets), format,
Windows and Linux Clippy, docs and boundary tests (46) are in
[the gate logs](43-logs.zip). The corpus passed 1,842 cases with no
failures, unknowns or unavailable cases. The interpreter matched all 442
executable cases. The stepper and Windows each moved from 219 of 441 to
220 of 442 matched, with 222 unavailable and zero failures.

Archive SHA-256 digests for the system and harness builds respectively

```
E4B659A8E7CE6EEB751F8A1A9A83D04FD4492DC13BBF61A610C0909C301FC57F
72D5D60E00DB4A5A16EC4C2E0CA4416EB283962FD458EEB0322B949206989E96
```

A later commit records why the grant case stays pending. Local
verification only. Integration review, CI and merge remain pending.
