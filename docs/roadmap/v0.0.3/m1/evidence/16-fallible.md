# Step 16 fallible invariants

From a9ddce40, X3-11, chapter 02 Type invariants and Guards with else,
01 Patterns and 06 Evaluation. V2-CONTRACT-where-else-products expects
2, 7, 1, 9 from successful record projection, failed record construction,
successful tuple projection and failed tuple construction. Test
fallible_invariants_match_on_both_executors. Charge construction with
invariant and the product form. Keep bare product refusal until step 15
and preserve plan refusal. Count predicate visits and check storage.

The final fixture adds 3 and 8 for wrapper success and failure. A Bool
field distinguishes the structural predicate order from declaration order
without relying on literal patterns. The raw copies are consumed by one
call. The true edge builds the declared product from retained cells. The
false edge drops them before loading the declared constant. No new IR,
ABI, frame, schema or diagnostic. Step 15 still owns bare products and
step 17 owns ingress. Returning an invariant type directly through the
observation walk remains outside this step.

## Verification

M1 / 16 / X3-11 / m1/16-fallible-invariants / standing draft #452.
Base a9ddce40, tested 4d2499dc. The requested merge was already current.
[Logs and PowerShell commands](16-logs.zip) include the exit ledger.
Rust 1.96.1 (31fca3adb), x86_64-pc-windows-msvc. Archive SHA-256 values

- System 8D840FAC54F05C890F44295B1EFE93F79310040983A087EC1C7C645F9C186BA0
- Harness 9534A7FE1FE6926F471D4F8321B49D411359CB9A42A0A3D3FEC457632D13EB02

The expression root test formats twice, rechecks and compares with the
handwritten expectation on interpreter, stepper and linked Windows.
Both quotas (one and unbounded) pass. The two Rust probes
`fallible_invariants_run_once_in_written_order` and
`fallible_record_exposes_only_the_declared_error` cover call counts,
release and the exact error tree. The corpus retains the nearest invalid
constructor use in V2-CONTRACT-where-else-plain-type.

The first focused, differential and coverage builds hit a Windows lock
on the exploratory corpus executable. The first Clippy run caught two
unchecked indexes. An overlapping workspace rebuild hit LNK1104.
The retries after releasing locks and checking indexes passed.
Focused 3, build 48, differential 41, coverage 27, boundary 46,
workspace 3818 passed, 0 failed, 6 ignored. Corpus 1782 passed, 0 failed,
unknown or unavailable. Interpreter matched 388. Stepper and Windows
each moved from 68/387 to 69/388 matched, 319 unavailable each, zero
pending agreements or differences. Native workspace run diagnostics
remain excluded. Linux and macOS execution remain pending for M2.

All final commands exited zero, including both bridge builds, formatting,
Windows and Linux Clippy, rustdoc and diff checks. Linux was linted only.
Review, CI and merge SHA are pending with the integrator. Landing depends
on merge. No open specification questions.
