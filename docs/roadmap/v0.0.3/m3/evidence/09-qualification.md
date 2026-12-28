# M3 step 09 · Target qualification

## Registered controls

This is an infrastructure change under [C5](../../contracts.md#c5-qualification)
and [differential execution](../../../../spec/07-diagnostics-and-conformance.md#differential-execution).
It adds no case, command, machine schema or inventory row. The
[execution inventory](../../../../../conformance/native-parity.tsv)
has 527 rows. The [capability inventory](../../../../../conformance/native-gaps.tsv)
has 411 rows with all three hosts supported. Recheck both against the
checked corpus. A successful build contributes to command coverage only.

Use the following command on each host with its own triple. CI must
exercise the actual host, the installed CLI and two separate archives.
Do not reuse observations from a previous run.

```sh
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases --target "$triple"
```

Expect 1,940 corpus passes including 11 public builds. Require fresh
`interpreterV2` and `nativeV1` results on the same 527 checked programs.
Each stepper and linked process runs unbounded and at one. Expect 472
cases to yield at one on each. Require zero pending, unavailable,
unexpectedly unknown and failed results. A checked program remains
executable even when the specified ending is an error. The larger set
of interpreter-profile cases includes cases outside this comparison.

### Control cases

Use the [target tests](../../../../../crates/vibra-conformance/tests/it/differential/complete.rs)
and [root tests](../../../../../crates/vibra-conformance/tests/it/expression_root.rs).
Test all platform-independent failures on each host. Check status and
the first differing field on the real target.

| Fixture or change | Required observation |
| --- | --- |
| `V2-RUNTIME-slice-reads-twice`, unchanged | One execution match under each named profile and one on the stepper, with a yield at one. No public build case. |
| Register only a `fullV2` handler | Ordinary dispatch can pass. Exact interpreter dispatch is unavailable. Replaying the fallback report gives no interpreter credit. |
| Remove the inventory row | Fail the target and name the missing case. |
| List `V2-TOOL-build-second` in place of an executable case | The public build passes. Reject the inventory row as non-executable. Count zero native executions. |
| Remove a runner or its `--target` flag | The workflow test must fail even when a target name survives elsewhere. |
| Require another host, remove an executor or leave a target cell pending | Fail the affected target. The other hosts cannot discharge that obligation. |
| Replace only the native verdict with `unknown` | Fail by target, case, executor and verdict. Record the unknown separately. |
| Alter the first native read's source, start, end or entire origin | Identify event 3 and the changed origin field at each quota separately. Identical corruption at both quotas must also fail. |
| Drop the last event or repeat a submission at quota one | Fail by event or dispatch even if the final application result is unchanged. |
| `V2-RUNTIME-memory-exhausted` | Require the locationless memory diagnostic, unknown verdict, memory host event and no result. Reject a missing diagnostic or extra result. |
| `V2-RUNTIME-run-exhausted` | Require the target document and native process status. Reject a missing event, missing process record, missing document or ordinary exit. Native run diagnostics remain human-readable. |
| `V2-PROJECT-test-exhaustion-isolated` | Require the complete test record with its unaffected sibling and the locationless diagnostic. Reject a missing document, missing event, omitted diagnostics or invented source. |

Retain the existing negative cases for an invalid or truncated frame,
incorrect exit, deadline expiry and a restored expectation. Record the
actual commands and per-host totals, including any ignored tests,
cancellations or failures.
