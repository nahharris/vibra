# M1 50 verification registration

03 standard operations and 06 clocks, randomness and audit trace.
Append time.nowWall and time.nowMonotonic to the host list. Check exact
signed wall and unsigned monotonic success, reject swapped tags before
commit in clock_replies_preserve_bits_and_reject_swapped_tags. Keep
fs.metadataStat refused. Recheck random.generateBytes with zero and
bounded counts and the seed 42 vector. Compare V2-GRANT-test-clock-steps,
V2-GRANT-test-clock-overflow, V2-GRANT-test-random-vector,
V2-RUNTIME-root-ordinals and V2-RUNTIME-invocation-gaps against their
registered documents on fresh worlds at both quotas.

## Verification

M1 50, X3-19, branch m1/50-time-randomness. Base and last pre-verification
merge 496feb6b. Tested 5477fc4684b43dec0702f731a145cb1307928dc4.
Integrator review, CI and merge pending. [Gate logs](50-logs.zip).

The private ABI is 20. Host positions 14 and 15 follow random.generateBytes
at 13. All 205 intrinsic positions and the routine list are unchanged.
The existing host terminator checks the registered arguments and error
cases. Nexus checks the success tag before converting either 64-bit
payload to its cell. Swapped tags trap without a commit, slot write,
resume advance or change of live storage. Metadata remains refused.
No change to public language, diagnostics, wire registry or schemas.

The new [target](../../../../../conformance/cases/RUNTIME/V2-RUNTIME-clock-random)
has binding roots mono, random and wall in lexical order. The entry is
invocation 1. Calls 2 through 6 return 10u64, -5i64, empty bytes, 13u64
and bytes 149, 110, 235 from the low end of the first SplitMix64 output
for seed 42. Source byte offsets and the prepared workspace revision
supply the origin and identity. The expectation predates execution.
Two formatter passes leave the checked source unchanged.

All five runs agree with that document and make exactly five submissions.
The interpreter runs once. The stepper and Windows executable each run
unbounded and at quota one. The other five registered cases agree on
the interpreter and remain unavailable at both quotas on both other
executors. The first four require assert.equal on Result with I64, U64,
Bytes or List(Str) success respectively. Invocation gaps needs dictionary
construction. No matched cell was removed. The stepper and Windows each
move from 288/472 to 289/473 matched, with 184 pending. Both clocks
move to supported on Windows. Random bytes was already supported.
Of 422 gap rows the owners are now M1 92, M2 329 and M3 1.

Host tests exercise repeated worlds, constant negative wall time, sticky
monotonic overflow, zero consumption, exact and excessive byte budgets
and the seed vector. The specification gives no separate finite random
fixture. The broker already checks the requested count before generation.
Step 51 retains the unsupported host operation form.

Windows x86_64-pc-windows-msvc, rustc and Cargo 1.96.1. Archive SHA-256
in system then harness order follows.

~~~
1D9980D357B996911E168EA3E10CF4BE93A78FEFC9B43170F7FCD829EE590A22
6406E91DE1668CA2203344F926313C6461E4497E991C1BAAE56351C5418D6DF0
~~~

Both archive builds succeeded before linked tests. Build 50 passed,
differential 45, coverage 31, architecture and evidence 46, combined
host, bridge and evaluator 566. The workspace run with --no-fail-fast
passed 4017 with 0 failures and 6 ignored. Documentation with warnings
denied passed. See [handoff](../../handoff.md#verification-and-handback)
for the locked offline commands.

Corpus exit 0, 1874 passed, 0 failed, unknown or unavailable. Interpreter
473 matched. Stepper and Windows each reported 289 matched, 0 pending,
184 unavailable, 0 failed. No first difference. Native workspaceRun
diagnostics remain excluded. Formatting, Windows and Linux Clippy with
warnings denied, and git diff --check passed. Linux was linted only.
macOS was not run.
