# Step 21 propagation

[Guide](../steps/21.md) · X3-12 · `m1/21-propagation` · integration base
`f20fecd9` · [verification logs](21-logs.zip)

## Behavior

[Control flow and failure](../../../../spec/02-type-system.md#try) requires
the same carrier and an identical error type. The checker establishes that
before lowering. The two checked declarations have different tag orders.
The lowering looks up their cases and switches on the operand once. Success
reads cell zero and releases the operand. Failure transfers the original
carrier to the function's return path. This preserves the error even when
the payload type changes. Frame release covers staged operands. A pending
exit guard sees the candidate through the same slot as an explicit return.
No public diagnostic, grammar, schema, frame or ABI change is needed.

## Probes

- [Call case](../../../../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-try-call)
  expects `ok(3)`, `err(7)` and a replacement `err(9)`. The operand has a
  string success payload and the caller returns a byte success payload.
  `propagation_matches_on_both_executors` formats twice, rechecks, and compares
  the interpreter, stepper and linked Windows process with the same document.
  The two native executors run unbounded and at quota one. The inverse audit
  challenges the try and exit guard rows independently.
- `propagation_inspects_an_await_before_running_the_next_plan` records both
  attempts. The second await happens only on success. The list includes a
  staged operand before the try. The test checks the invocation sequence,
  list and zero live storage at both quotas.
- `propagation_checks_the_failure_candidate_once_before_replacing_it`
  expects the failed call, guard and replacement in order, each once.
  `propagation_inspects_a_final_call_and_unwraps_pattern_subjects` checks
  a final call under try and the subject type of a destructuring pattern.
- `propagation_rejects_unknown_tags_and_missing_payloads` changes the lowered
  program below the checker. Invalid tags and missing value or error cells
  trap as invalid checked programs. The root unwinds to zero live storage.
- [Wrong carrier](../../../../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-try-wrong-carrier)
  still requires `@type.invalidTry` at error level on bytes 67–72.
  [Wrong error type](../../../../../conformance/cases/TYPE-CONTROL/V2-TYPE-CONTROL-try-error-type)
  covers conversion refusal.

## Accounting

Only `Expr::Try` moves to supported on Windows, with Linux and macOS left
to M2. Of 430 rows, M1 owns 331, M2 owns 98 and M3 owns one. The four
guide cases remain unavailable on the stepper and Windows at this base.
The existing Option case uses I32, the Result and guard cases also need
multi-arm match, and the grant test uses TestWorld and a dictionary.
The new case raises each executor from 44/374 to 45/375 matches.

## Verification

The integration merge before verification was already up to date at
`f20fecd9`. The implementation was frozen at `73125589`. The corpus ran
with the corrected entry order and measured inventory at `839a8d8c`.
Subsequent edits normalized a line ending and changed only tests.
Final test revision `5d9842f64ccf7117d03ab3723565011686a223da`.

Windows x86_64-pc-windows-msvc, rustc 1.96.1 (31fca3adb).
System and harness archive SHA-256 respectively

```
4EC576F11CF1259F1CA2F5BB6051594BB60FFE612FA29B72C9CF2EA0F16367AF
9D2BD30A3A67AA9FAC99C69686D8371C7499F674C46BF33DB03FF2E0619F1A04
```

The handoff builds, tests and corpus runner exited zero on their final
runs. Build passed 48, differential 41, coverage 27 and boundary 46.
Workspace passed 3,771 with zero failures and six ignored. The first
coverage run found a stale singleton assumption in the tuple audit.
The corrected test rebuilt before its workspace execution and passed
both there and on the focused rerun. An early guard probe exceeded the
certified predicate fragment. Its corrected form passed all four focused
lowering tests and the workspace suite. Formatting, Windows and Linux
Clippy with warnings denied, and rustdoc with warnings denied passed.

The runner used dev optimization level 1 and a PowerShell runner that
copies the executable unchanged before launching it, to avoid a Windows
executable lock. An earlier baseline run held that lock and was stopped.
All 1,769 cases passed with zero failed, unknown or unavailable. The
interpreter matched 375. Both other executors matched 45 with 330
unavailable, zero pending agreements and no differences. Native workspace
run diagnostics are outside the comparison. Linux was linted only.
