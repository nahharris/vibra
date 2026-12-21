# M1 step 47 · Streams

X3-19 on m1/47-streams for the M1 integration PR #452. Base 3c49b2fb,
fixture frozen at 15dee752, tested 7466725551f5b935351d3e721c47d0a2661b92a3.
The pre-verification fetch and merge found the base current.

## Contract and probes

[03](../../../../spec/03-effects.md) defines delivery, limits and the six
standard stream operations. [06](../../../../spec/06-runtime.md) defines
the input window, output progress and audit events. The base already
registers all six at host positions 0 through 5 and packs their arguments
and successes in Nexus. All six Windows hostOperation capabilities were
already supported. No private ABI change, new row, public syntax, manual
feature, diagnosis or schema change is needed. The 423 capability rows
retain 38 M1, 384 M2 and one M3 owner.

- The [binary fixture](../../../../../conformance/cases/GRANT/V2-GRANT-test-stream-binary)
  reads 97 and 98 from input and writes 0 and 255 to stderr with stdout
  empty. The expectation adapts the registered stream-bytes document for
  the new payload, source end offset and snapshot revision. The test root
  checks invocations 3 and 4 with parent 1 against the full document and
  dispatches. A duplicated write dispatch with the trace unchanged fails.
- The host test stream_sets_have_independent_cursors_but_share_one_input_per_set
  reads zero bytes, then the first byte of a two-byte scalar. The text
  grant consumes the invalid remainder and sees EOF. A second set still
  reads the intact string. Existing system tests stdout_partial_failure_known
  and stdout_partial_failure_unknown check prefix charges, refunds, exact
  limits and refusal before submission.
- The Nexus test stream_receipt_requires_the_whole_result_and_resume
  budgets precisely the frame, grant and byte payload. The enclosing
  Result exhausts storage, releases the payload and leaves the resume
  and destination untouched after one call with no commit. A fresh
  stderr write commits once after advancing to resume 7.

## Measurement

The interpreter runs once and the stepper and Windows executable run at
unbounded quota and one. The new case matched all five. Existing matches
are V2-RUNTIME-run-hello and V2-GRANT-test-{stdin-twice,stream-bytes,
output-captured,output-two-stream-sets}. V2-RUNTIME-run-stdin needs
str.concat (36). V2-GRANT-limit-{stdin-count,stdin-exact,stdin-over,
stdin-zero,input-bytes,output-bytes} need grant.limit (48). All seven
stay pending on both executors. No unavailable observation counted as
matched. Step 51 retains the cross-family failure matrix.

## Verification

[Logs](47-logs.zip) for x86_64-pc-windows-msvc, rustc and Cargo 1.96.1.
System and harness archive SHA-256 respectively follow.

~~~
CF48E63AB62A180F660EF97C8655DF351CA0FECD2966DA12D54843050D268E6C
1B80D5082E560D77E214AC4716853AA1EFDD9A5C30FC8BE10F66551B4C49DF85
~~~

The first run caught a bridge hygiene assertion on method syntax in the
new test. The test now uses the same explicit Context::host call as its
neighbors. The focused hygiene check and full rerun passed. All final build, test, corpus, lint and documentation commands exited 0. The affected script selected 13 crates, built both
archives, ran 3,258 passing host tests with 0 failures and 5 ignored,
ran the corpus, formatting and Clippy. The corpus passed 1,892 with
0 failed, unknown or unavailable overall. Interpreter matched 490.
Stepper and Windows each moved from 385/489 to 386/490 with 104
unavailable before and after, no failures and no first difference.
Linux and macOS execution remain pending for all 490. A formatted
copy of the fixture was stable at the second pass and passed check.

~~~powershell
pwsh -NoProfile -File ../v003-m1-briefs/affected.ps1
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings
$env:RUSTDOCFLAGS = '-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
pwsh -NoProfile -File ../v003-m1-briefs/check-table.ps1
git diff --check 3c49b2fb
~~~

The table check exited 1 with "47 landed ahead of 36". The proposed
landed row is conditional on 36 landing first. Keep that dependency and
rerun the check at integration. Review, CI and squash merge remain open.
