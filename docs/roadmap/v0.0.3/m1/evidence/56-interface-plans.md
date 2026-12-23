# Step 56 evidence for interface plans

[Guide 56](../steps/56.md) covers plans built through an interface value
in X3-29. The integration base is `496feb6b`.

## What was already built, and what this step adds

Step 31 lowered a `proc` member called through an interface value (its
deviation 1): the member is selected where the plan is built, a package
receiver's plan keeps the selected value, the held value and the
descriptor, and a sealed grant's plan is over the host member. Step 56
found each item of its guide in that lowering and adds no compiler change.
It adds the evidence the guide asks for and the rules that follow from it in
the [descriptor design](../design/descriptors.md#selection-and-dynamic-dispatch).

The expectations below follow from
[cold plans](../../../../spec/03-effects.md#cold-plans-and-performed-rows),
[invocation identity](../../../../spec/06-runtime.md#cold-plans-and-invocation-identity),
[interface values](../../../../spec/02-type-system.md#interface-values) and
[tail calls](../../../../spec/06-runtime.md#tail-calls). They were written
before any executor ran the fixtures.

- `V2-RUNTIME-held-grant-plan-awaited-twice`: `prepare`, a `fn`, builds a
  plan over the sealed grant `@notes` and one over a model, both through
  `DirReadText` values, and stores them in a record. `main` awaits the
  grant's, the model's, then the grant's again. Each await is a new
  invocation under the entry 2: 3, 4 and 5. Only 3 and 5 submit a read,
  each with the origin of its own `await` (bytes 1649..1666 and 1834..1851
  of `main.vib`). The model gives `Result.err`, the grant `"hello"`, so the
  code is 0.
- `V2-RUNTIME-held-grant-plan-stored-inert`: the same record, of which only
  the model's plan is awaited. The trace holds the startup events alone.
- `V2-RUNTIME-model-proc-self-deferred`: a plan over `Source.take`, whose
  result is `{U8 Self}`, is built by a `fn` and stored. Each await reboxes
  the remainder, which holds the type it started from: the values are 1,
  2, 1 and 3, with no event.

Revisions were computed in PowerShell from the framing of
[chapter 05](../../../../spec/05-tooling.md#snapshot-claim-and-witness-identity).
The toolchain record names the library digest
`sha256:b0a01b9e…df3f7`; the same calculation reproduces the recorded
revisions of `V2-RUNTIME-model-impl-interface-value` and
`V2-RUNTIME-grant-and-model-one-call`, the two controls.

## Host tests

- `vibra-lower` `interface_plans::repeated_awaits_retain_the_held_receiver`:
  plans over two held types, stored and awaited three times, enter the
  member of the receiver each was built over as invocations 2, 3 and 4
  under 1, at both quotas, and never ask the host.
- `interface_plans::a_deferred_rebox_keeps_its_continuation_live`: the
  plan's body calls the member (no tail call) and boxes in the block it
  resumes at; an `await` of such a plan in tail position is still a tail
  await.
- `interface_plans::an_eligible_tail_await_is_not_reboxed`: a plan with no
  `Self` result has no rebox body, its apply body tail-calls the selected
  value, and a recursion of 200 awaits through the interface value keeps
  the frame depth of a recursion of 2.
- `host::a_held_plan_keeps_a_grant_on_the_sealed_edge_only`: the sealed
  edge's plan is over the host member, the other edge's over the apply
  body, and the two awaits borrow one plan.
- `vibra-nexus-eval` `selection::a_plan_over_a_mismatched_row_traps_before_any_invocation`:
  a selection that matches no row traps where the plan is built, with no
  frame entered and no transfer; a matching one enters the member in the
  plan body's place.

A grant whose world refuses the operation already traps at the await with
no event (`host::a_driver_fault_or_malformed_reply_traps_at_the_await`,
`host::atk_native_grant_stale`), through `Context::host`.

## Verification

The tested head is `d50e2a5e`, step 56 merged with `origin/v0.0.3/m1` at
`b1193a5b` (step 50). The block of the
[handoff](../../handoff.md#verification-and-handback) ran on it, with locked
offline dependencies, both archives built first, on `x86_64-pc-windows-msvc`
with rustc 1.96.1. Archive SHA-256: system
`02361D3D07AF44D86B94D75BB2237E196DF5D6ADAC8038CB6B0D839D0AC9133F`, harness
`A5CE1AB1D2A8D7BA2E1D36C0E7DE0717A9A7DF113D0DAC29560CF0227F5C73A8`.

| Gate | Exit | Count |
| --- | --- | --- |
| system and harness archives | 0, 0 | |
| `vibra-build` tests | 0 | 50 passed |
| differential | 0 | 45 passed |
| coverage | 0 | 31 passed |
| workspace, all targets | 0 | 4022 passed, 0 failed, 6 ignored, 46 targets |
| corpus runner | 0 | 1877 passed, 0 failed, 0 unknown, 0 unavailable |
| fmt, clippy, Linux clippy, doc | 0 each | |
| boundary selection | 0 | 46 passed |
| `git diff --check origin/v0.0.3/m1` | 0 | |

The corpus runner matched 476 cases on the interpreter, and 292 on the
stepper and on Windows, each at a quota of one and unbounded, with 0
pending, 184 unavailable and 0 failed. The three new cases are among the
matched. Linux was linted only; macOS was not run.

The same block ran before the merge, on `a0581bfd`: every gate passed but `cargo fmt --check`, which asked to wrap three
assertions of the new tests. `ca340c99` formats them, and the `vibra-lower`
tests and clippy passed again on it. Both runs' logs are in
[56-logs.zip](56-logs.zip): `premerge/` and `merged/`.