# Step 41 — Left fold

X3-16. The branch starts at step 39 (`313a019c`) and incorporates
`origin/v0.0.3/m1` at `be2b5b9d` once, in `93f78458`. This reconciles the
iteration rows with step 73 at ABI 27. Step 41 adds no boundary rows.

## Rules and observations

- [Iteration](../../../../spec/02-type-system.md#iteration) and
  [runtime](../../../../spec/06-runtime.md#native-implementations).
  The list, seed and callback are evaluated once. The bounds check precedes
  each item read. A non-tail indirect call takes the accumulator and item.
  Its resume block advances the index. The frame owns the list and callback
  across suspension and releases them on return or failure.
- [Key order](../../../../spec/02-type-system.md#dict-keys-equality-and-order).
  Conversion passes the original list of pairs and the key comparison to
  the existing insertion function. The earlier key and later value survive
  an equal comparison. A generic conversion selects the comparison using
  the key descriptor.
- Both registry symbols remain in `uses`. Both are supported Windows
  intrinsics under the production expansion predicate. Neither has a
  native row or an instruction. The unsupported intrinsic form is retired.
  Raw execution IR still rejects unexpanded calls. Refusal probes use a
  nonempty dictionary constant in a default.

## Focused checks

The fixture in [fold.rs](../../../../../crates/vibra-lower/tests/support/fold.rs)
constructs checked IR independently of the library. The stepper tests an
expression and the linked harness tests a registry body at both quotas.
Subtraction from 10 over 2 and 5 gives 3. Saturating subtraction of the
minimum then maximum signed 32-bit integers gives 0 and distinguishes
reversal. Empty gives 10 and 1,024 ones give −1,014. The incomplete match
in the failure vector traps at the second item. Each run checks retained
storage. The preflight mutation removes the recipe and checks the specific
refusal. The gap audit independently removes it or inverts the Windows cell
and expects just the fold fault.

`left_fold_and_dictionary_conversion_on_every_executor` checks formatting
twice, rechecks the source and compares the interpreter, stepper and native
results. The new `V2-TYPE-INTERFACE-iter-fold-order` starts at 10 and applies
`acc * 10 - item` to 2 and 5, giving 975. The other roots are
`V2-TYPE-INTERFACE-iter-fold`, `-iter-fold-empty`, `-fold-member-local`,
`V2-TYPE-GENERIC-dict-bounded-key`, `V2-TYPE-CONVERT-dict-from-list` and
`-dict-from-list-duplicate`. The three dictionary roots move from pending
to matched on both executors. The other existing roots already matched.

## Verification

Windows x86_64-pc-windows-msvc, quotas one and unbounded.

- System 1E7DB8FF7B27BD1696090758DFF2768E777465AC029021193C2A124D98A96758
- Harness D9E67AEB1713745E546E34771404C699E521F0A853555227CA4EC30DCB0230E6

The verification run used rustc 1.96.1, with the code through `94a588d9`
and manual through `61840f62`. The merged tree received only lint, fixture
import and boundary pin corrections during the builds. [Logs](41-logs.zip)
include the affected script output, the two retries, Linux lint and docs.

| Command | Exit |
| --- | --- |
| affected.ps1, 14 crates | 1 |
| System and Harness archive builds | 0 each |
| cargo test --locked --offline on the selection, all features and targets | 101 |
| Same conformance test binary, both failed tests serially, first and second retry | 101 then 0 |
| cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases | 0 |
| cargo fmt --all --check and affected Clippy with warnings denied | 0 each |
| cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings | 0 |
| cargo doc --locked --offline --workspace --no-deps --all-features | 0 |

Host tests initially passed 3,364, failed 2 and ignored 5. The Windows
parity and reduction-limit tests encountered the 120 s process deadline
for `V2-GRANT-policy-4096-nodes`, `V2-PROJECT-test-exhaustion-isolated`
and `V2-PROJECT-test-exhausted-after-failed`. Both tests passed on the
second serial retry with the original binary, limits and expectations.
That gives 3,366 distinct passes after retries. There was no value mismatch.

The independent uncached corpus passed 1,909 with zero failed, unknown or
unavailable. The interpreter matched 507. Stepper and Windows each matched
506, with one unavailable, zero pending observations and zero failed.
`V2-SRC-CALLS-default-dict` remains pending in the inventory. The four
reduction cases pending at step 39 came in matched from step 73.
Linux was linted only. macOS, review and CI remain outstanding.

The final table check and git diff --check passed. Coverage rerun after the table edit passed all 32 selected tests.
