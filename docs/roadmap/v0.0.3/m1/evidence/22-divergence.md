# Step 22 divergence

[Guide](../steps/22.md) · X3-12 · `m1/22-divergence` · [verification logs](22-logs.zip)

## Registered observations

[Return and Never](../../../../spec/02-type-system.md#return-and-never)
and [evaluation](../../../../spec/06-runtime.md#evaluation) require only
continuing arms to supply values. [Tail calls](../../../../spec/06-runtime.md#tail-calls)
preserve the distinction between a return operand and an initializer.

- [Never join](../../../../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-never-join)
  must select the byte 3, then replace it with 9 at the exit guard.
  Format twice, recheck and compare the interpreter, stepper and Windows
  process. Run the latter two unbounded and at quota one.
- The existing never-branch-skipped and return-never-call programs expect
  I32 values 1 and 3. The written-never-binds control expects 1 because
  `Result(Void Never)` still has an inhabited success case.
- The return-never-call-after refusal requires `@type.unreachableCode`
  at error level on bytes 122–133, related to 105–119. The never-operand
  refusal requires the same error on bytes 32–43.
- Inspect the non-tail resume, recursive transfer, both arms exiting,
  selected procedure visits and a pattern with a divergent first arm.
  A read of a slot defined only on the exiting edge must fail verification.
  Retire only the suite key `code_that_cannot_run_is_lowered_and_discarded`.
  Other platform measurements belong to M2.

## Lowering and execution

The checked function signature distinguishes a call returning `Never`
from one producing a value. Applying a procedure still builds a cold plan.
For an await, the lowerer follows the plan's checked result. When a
pattern subject starts with a divergent branch, its alternative retains
the surrounding `try` and `await` projections.

The existing work list restores bindings after an exit and emits only
continuing edges at joins. Tail transfers keep their existing terminator.
A non-tail call still owns a frame. Its mandatory resume block traps an
invalid checked program if the callee unexpectedly returns. It contains
no instructions and cannot reach a join. The first actual return allocates
the shared guard block. A function with no candidate has no guard block.
The full preflight walk still rejects an unsupported list pattern inside a cold callee.

The existing verifier rejects the mutated live read as `ReadOfEmpty`.
Its control reads the initialized slot. The procedure probe counts
`sample` and `selected` exactly once at each quota and observes no
invocation of `spin`. No new broker operation, instruction, diagnostic,
public schema, ABI or frame version was needed.

## Accounting

The [new case](../../../../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-never-join)
matched on all three executors. In the focused probe before steps 18 and 27 merged, each guide case matched
the interpreter and was unavailable on the stepper and Windows at both
quotas. The first refusal was `other literal` for each. See `measure.log`
and the temporary test in `probe.rs` in the archive. Recheck after
integer support, including the static Ordered call and the single-arm
Result match. The three original cells on each executor stay pending.

The new case takes each measured executor from 64/383 to 65/384.
M1 owns 328 of the 429 remaining capability rows, M2 owns 100 and M3
owns one. The retired suite key has four successors in `HOMES`.

## Verification

Integration base `80eea2221fbc1f9b0802fd6fb5f74b555710f545`, merged and
rechecked before the sweep. Tested revision
`48df3b2a271be6170794f1449d67eeedde36a21e`.
Windows x86_64-pc-windows-msvc, rustc 1.96.1 (31fca3adb).
System and harness archive SHA-256 respectively

```
94DB3695ECBBF4F6493192C26BC217896B2D9CB44CD4D7B8B41CFFA2854BAD84
FDD4B4CF6D55C144FBB7C2EF5235F4484071AA10D7F55F5F9B9759338BB55A06
```

The archive includes the PowerShell commands, raw logs and exit records.
Cargo used locked offline dependencies, three test threads and warnings
denied for Clippy and rustdoc. The corpus used dev optimization level 1.
The PowerShell runner launched an unchanged copy of the executable to
avoid a Windows binary lock during concurrent workspace testing.

Earlier development logs include the unregistered rule, a structural test
that assumed a fixed block position and an invalid `return await` operand.
The corrected red test found the non-tail resume reaching the join.
The first broader lowering run exposed three failures on ordinary calls
with pending exit guards. Using the checked result independently of the
tail marker fixed all three. The focused guard rerun passed 18 tests.

## Results and handoff

The merged sweep included steps 18 and 27. Step 27 made default arguments
available, so the cold-callee test now uses a list pattern. Step 12 landed
during verification. Moving two groups of tests alongside propagation at
`28aaf4d1` resolved parallel additions at the ends of files. The workspace
binaries had already run those tests. The six lowering and conformance
tests passed again after relocation. A merge-tree check against
`29122433` was clean. That later integration tip was not executed here.

All final commands exited zero. Both bridges built. Six focused host tests
and one linked case passed. Build passed 48, differential 41, coverage 27
and boundary 46. Workspace passed 3,805 with zero failures and six ignored.
Formatting, Windows and Linux Clippy and rustdoc passed. Linux was linted
only. The corpus passed 1,778 with zero failed, unknown or unavailable.
The interpreter matched all 384 executable cases. The stepper and Windows
each matched 65, with 319 unavailable, zero pending agreements and no
differences. Native workspace run diagnostics remain outside comparison.

The verification commands are in verify22.ps1 and corpus22.ps1 inside
the archive. The post-move check used
`cargo test --locked --offline -p vibra-lower -p vibra-conformance --all-features divergence`.
The workspace run added `--no-fail-fast`. Earlier exploratory failures
are in baseline.log, red.log, red2.log and lower.log. See exits.log for
the final gate statuses.

No open specification question. Integration review, CI and the actual
merge SHA remain with the integrator on the standing draft PR #452.
This step makes no milestone exit claim.
