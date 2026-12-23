# Step 80. Assertions as values

[Guide](../steps/80.md) · [Finding](../verifier-audit.md#findings) ·
[Assertions](../../../../spec/04-programs-and-packages.md#assertions) ·
[Logs](80-logs.zip)

## What the four probes check

Commit `f1c9d780` registered the sources from step 66 before execution.
The expected results follow spec 04. The spans are byte ranges of the
calls in `tests/same.vib`. The record encodings use the declaration identity
from [02](../../../../spec/02-type-system.md#declared-types) for package
`hello` version `0.1.0`, module `@tests.same`, kind `@type`, name `Point`.
The workspace snapshot supplied each revision.

| Case under `conformance/cases/PROJECT` | Expected observation |
| --- | --- |
| [true-fail](../../../../../conformance/cases/PROJECT/V2-PROJECT-assert-value-true-fail/test-run.vibon) | `assert.true` fails at `check(ok)` |
| [closed-fail](../../../../../conformance/cases/PROJECT/V2-PROJECT-assert-value-closed-fail/test-run.vibon) | `assert.equal` fails at `check(expected actual)`, with points (1, 2) and (2, 2) |
| [open-fail](../../../../../conformance/cases/PROJECT/V2-PROJECT-assert-value-open-fail/test-run.vibon) | The integer comparison passes. The generic call reports the same two points. |
| [open-pass](../../../../../conformance/cases/PROJECT/V2-PROJECT-assert-value-open-pass/test-run.vibon) | Integers and equal points both pass. |

## Execution

In `vibra-lower/src/emit.rs`, `Frame::wrapper` applies an assertion in
the frame entered by the indirect call. The wrapper may outlive the binding
and serve multiple instantiations. It packs each equality operand with
the captured descriptor, even for a closed type. Direct calls retain
their existing lowering. In `vibra-conformance/src/test_root.rs`, `compared`
uses the checked call sites from `equality_types` and the descriptor for
an indirect comparison. The existing private root frame v4 carries the
operands and type rows.

ABI 28 appends a source origin parameter to `nexus_call_value` and
`nexus_tail_call_value`. All row positions are unchanged. The verifier
and bridge check the ordinal. In `vibra-nexus/src/context.rs`, `Context::fail`
uses the current frame’s call origin for an assertion without its own
source call. An explicit direct call keeps its own origin. The host test
`assertion_values_report_the_invocation_that_failed` checks both a second
invocation in tail position and a direct assertion inside a function value.
The execution verifier tests reject unknown origins on both transfers.

## Verification

The single merge took `812c324d` into `a9001bd1`. The run started on
that merge. Commit `48be23cd` normalized the final newline of the four
expectations before corpus execution. Commit `626ba29f` updated the
admission test pins, verifier rejection inventory and IR text documentation.
The implementation is unchanged across those checks.

On x86_64-pc-windows-msvc with Rust 1.96.1, `affected.ps1` selected 14
crates. Both bridge archives built. The first host run exited 101 with
3,408 passed, 5 failed and 5 ignored. Four admission tests still pinned
ABI 27 and the verifier inventory omitted `UnknownOrigin` on both call
forms. After correction, `cargo test --locked --offline -p vibra-exec
-p vibra-nexus-bridge --all-targets --all-features --no-fail-fast` passed
all 202 tests in those two crates. The other suites were not repeated.

The full uncached corpus passed 1,922 cases with no failures, unknowns or
unavailable cases overall. The interpreter matched 520. The stepper and
Windows each matched 519 with only `V2-SRC-CALLS-default-dict` unavailable.
All four cases above matched at both native and stepper quotas (unbounded
and one). Linux and macOS execution remain pending for M2.

Formatting, workspace Clippy on Windows and Linux, documentation with
warnings denied, the step table and `git diff --check` passed.
