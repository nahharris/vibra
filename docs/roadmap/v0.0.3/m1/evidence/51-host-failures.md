# M1 step 51 · Host failure matrix

X3-19 on m1/51-host-failure-matrix for the standing draft PR #452.
Base eae15a24512005e145906507a5aad3cd05694e88. The single fetch and
merge found that base current. Tests and corpus selection frozen at
a0207c5a5d4f9272b92b87e4fd06489a357c448e.

## Contract and evidence

[03 delivery](../../../../spec/03-effects.md#delivery-and-typed-outcomes)
and [06 host calls](../../../../spec/06-runtime.md#host-calls) distinguish
refusals, completed calls and driver defects. The
[host tests](../../../../../crates/vibra-nexus-eval/tests/it/host.rs)
exercise all 17 registry rows. Each has a success witness and these
additional checks using borrowed operands and reversed error indices.

| Reply injected at the host boundary | Expected observation |
| --- | --- |
| denied, limitExceeded, unsupported as refusals | Typed error, resume 5, zero commits |
| outcomeUnknown | Typed error, resume 5, one commit |
| outcomeUnknown of another family | InvalidHostValue, empty destination, unchanged resume and storage, zero commits |

Every request is counted once. Dropping the result restores the prior
live size and returning releases the frame. A separate broker launch
changes a completed file read to outcomeUnknown. Both quotas return the
full error value with one dispatch and one entry event. The inspected
value distinguishes its zero error index from a successful exit.

The [test root](../../../../../crates/vibra-conformance/tests/it/test_root.rs)
runs [V2-GRANT-limit-stdin-over](../../../../../conformance/cases/GRANT/V2-GRANT-limit-stdin-over)
against its existing expectation. A three-byte request under a two-byte
limit leaves abc for the parent. Invocations 3 and 4 both reach the broker.
Only 4 completes. Duplicating the final dispatch while preserving the trace
must fail, as in V2-GRANT-test-stream-binary. The interpreter runs once,
the stepper and linked Windows harness at quota one and unbounded.
Driver corruption and unknown completion use Rust injection because the
deterministic world does not script these faults.

[N36](../../../nexus/decisions.md) uses the verifier option. The
[operand test](../../../../../crates/vibra-exec/tests/it/inst_kinds.rs)
borrows one reference twice in a two-slot frame. The third operand fails
with FrameTooSmall before arity checking. Extending the frame restores
the registry arity refusal. This is a structural IR probe. A grant cannot
stand for a path or text at dispatch. No language surface, public
diagnostic, schema, manual feature or ABI row changes.

The redundant form “unsupported host operation” is retired. Every
registered operation has a measured hostOperation row. A malformed
declaration and a test-world member at an entry root remain refused.
Capability counts move from 423 to 422 (M1 18 to 17, M2 404, M3 one).

## Verification

Tested code at 4da76b2534a00dfea06cd471a957529c2d1647ba.
[Raw logs](51-logs.zip) include the failing verifier control before
the bound check and the successful test after it. Linux lint caught a
stale subform array length during the build. The corrected length was
compiled by the Windows suite and Linux lint passed on rerun.

Windows x86_64-pc-windows-msvc, rustc and Cargo 1.96.1. SHA-256 of
the system archive followed by the harness archive.

~~~
504EEC051F62F7CB22CB3283DE88B30476995AE7B7FEB249F987BFFCFEB4B76F
CA6C535A87D67DAAA639FE36C31EE596BD23D7B182CBFD8879DD2F5445872076
~~~

~~~powershell
pwsh -NoProfile -File ../v003-m1-briefs/affected.ps1
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings
$env:RUSTDOCFLAGS = '-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
pwsh -NoProfile -File ../v003-m1-briefs/check-table.ps1
git diff --check origin/v0.0.3/m1
~~~

Affected verification selected 13 crates. Both archives built and
3,213 tests passed, zero failed and five were ignored. The stepper and
Windows inventories stay at 424 matched and 78 pending of 502 each.
Linux and macOS execution remain pending for all 502. Review, CI and
integration remain with the integrator.

All final commands exited 0, including formatting and affected Clippy.
The standalone corpus passed 1,904 with zero failed, unknown or unavailable
overall. The interpreter matched all 502 executable cases. Independently,
the stepper and Windows each had 78 unavailable and zero failures.
There was no first difference. No unavailable result counts as a match.
