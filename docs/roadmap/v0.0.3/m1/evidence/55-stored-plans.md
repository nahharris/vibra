# Step 55 evidence for stored plans

[Guide 55](../steps/55.md) covers storage in X3-29. The integration base
is `b64be9c4`. The [descriptor design](../design/descriptors.md#function-values-closures-and-plans)
and [cold plan rules](../../../../spec/03-effects.md#cold-plans-and-performed-rows)
give the following expectations for the fixtures frozen at `800325f7`.

- `V2-RUNTIME-plan-stored-in-record` returns a record containing two plans.
  Extracting one after the helper returns drops the unused divergent sibling.
  Both awaits must yield `[[7u8]]` with the captured generic argument.
- `V2-RUNTIME-plan-returned-through-closure` returns a plan built through
  a procedure value, captures it in a closure and retrieves it after both
  helpers return. Both awaits must yield `[9u8]`.
- Each workspace test must pass with an empty event trace. Revision hashes
  follow the [workspace revision framing](../../../../spec/05-tooling.md)
  over the project, both sources and the toolchain record. The generic
  repeated-await fixture served as a control for the independent calculation.

The lowering probe checks one callee evaluation and one operand evaluation
under invocation 1. The procedure wrapper and body share ordinal 2 on the
first await and 3 on the second, each with parent 1. Both scheduler quotas
must leave zero live bytes after releasing the result. The Nexus alias test
retains both results, drops both plan handles, then releases one result and
reads the other before checking live storage. The existing non-plan trap
and tail-await tests cover failure and last-owner transfer.

The product predicate still distinguishes `plan held in a product` from
ordinary tuple and record construction. The coverage probe includes a
declared record, a wrapper and a list, and flips each supported cell to
check the audit. Dynamic interface plans remain with step 56.

## Verification

The tested implementation is `02875f2ee23c9839d9df089d1db3502e1a7319d1` on
`m1/55-stored-plans`, based on `b64be9c4`. The final tracking commit adds
this verification record, logs and the step table entry. The host was
`x86_64-pc-windows-msvc`, rustc and Cargo 1.96.1. The bridge archives had
the following SHA-256 digests.

- System `8B4258FDBAD17B73A0FF0BD284DDEA1CE10F40FE412A01267F62CD836F03B3A9`
- Harness `611E2CF77C2B64352A186C063000CF3EB1B79E1229A91E6BA480188979091A4B`

[Logs](55-logs.zip) include commands and exit statuses in `results.txt`.
The [handoff commands](../../handoff.md#verification-and-handback) used
locked offline dependencies. Both archives built before linked testing.
The focused runner compared the seven controls in the guide and the two
new cases. All nine matched the interpreter and both native executors
(stepper and linked Windows, unbounded and quota one). No first difference.
The product row moves to M2 for Linux and macOS. Of 424 capabilities, M1
owns 129 instead of 130, M2 owns 294 and M3 owns one. Of 443 executable
cases, 221 match in both columns, up from 219 of 441. The same 222 cases
remain pending on M1.

Both formatted copies passed `vibra test` and a second `fmt --write`
left each hash unchanged. Replacing the two operands with lists in a
scratch copy gave two `@effect.invalidAwait` errors at 372..383 and
407..418. The language, diagnostics, ABI, intrinsic rows and schemas
are unchanged.

The initial host test reproduced the product refusal. After enabling it,
the visit assertion needed to include the wrapper of the procedure value.
The first workspace run found an ordering mismatch in the supported form
list. Moving the product key before open widening restored the declared
order. The standalone differential and coverage selections preceded that
order-only correction. Both run again within the final workspace suite.

Final exits were zero for both archive builds, 48 build tests, 42
differential tests, 30 coverage tests, 46 boundary tests, 17 lowering
and five Nexus plan tests, formatting, both Clippy targets, documentation,
the full workspace and independent corpus. The workspace passed 3,925
tests with zero failures and six ignored. The corpus passed 1,843 cases
with zero failed, unknown or unavailable. The interpreter matched 443.
Stepper and Windows each matched 221 with 222 unavailable, zero pending
comparisons and zero failures. The unavailable cases remain inventory
debt. Linux was linted only. macOS was not run. Windows could not
replace a running corpus executable on the first workspace retry.
The serialized rerun is in `workspace-final.log`.
