# v0.0.4 M1 · Libraries and MCP

Integrate a separately maintained CBOR library through explicit
types and conversions. Pin two immutable revisions. Upgrade, classify changes
to public claims, nominal types and authority, reject stale approval, and
repair a failing protected test through ordinary tools. Preserve the failed
revision and observations for later investigations.

Path inputs are fingerprinted on every capture. Git dependencies require
the exact lock and a verified vendor tree. Only sync acquires dependencies.
Keep query, pure eval, test, run, edit and sync on one workspace engine,
with a versioned stdio MCP adapter and the machine CLI. Refuse unauthorized,
malformed, stale or unbounded requests. No editor, registry, version solver,
lifecycle scripts, foreign interface or automatic trust in drivers.

## Gate map

Enter `v0.0.4/m1` from refreshed main after v0.0.3 exit. Read [L1 and S1](../contracts.md).
Steps 48–50 supply the CBOR profile and both release pins for 06.
They use the existing toolchain and cannot depend on M5. See the
[bootstrap and independent consumer](../libraries.md#cbor-before-m5).

| Gate | Stories | Steps and evidence |
| --- | --- | --- |
| Upgrade | 1 | 01–07 and 48–50 verify lock, offline repeat, cycles, integration cost, protected oracle and changed authority |
| Access | 2 | 08–13 compare paired requests, revision pins, permission failures and recovery |
| Exit | 1–2 | 45 repairs the upgrade without a debugger and preserves the failing fixture |

## Step table

One merge unit per row. IDs are stable across the split. The table
lists local blockers. Prior milestones are required in full. See the
[implementation handoff](../handoff.md) for validation and evidence.

| Step | Package | Guide | Blocked by | Status | PR and merge |
| --- | --- | --- | --- | --- | --- |
| 01 | Entry | [Reconcile the integration base](steps/01.md) | — | not started | — |
| 02 | Library | [Settle acquisition and upgrade contracts](steps/02.md) | 01 | not started | — |
| 03 | Library | [Consume a verified offline vendor tree](steps/03.md) | 02 | not started | — |
| 04 | Library | [Acquire and publish one exact Git revision](steps/04.md) | 03 | not started | — |
| 05 | Library | [Synchronize a mixed dependency graph](steps/05.md) | 04 | not started | — |
| 48 | CBOR | [Specify the bootstrap codec and consumer](steps/48.md) | 02 | not started | — |
| 49 | CBOR | [Qualify the first CBOR release](steps/49.md) | 48 | not started | — |
| 50 | CBOR | [Qualify a second interoperable revision](steps/50.md) | 49 | not started | — |
| 06 | Library | [Register the real library and failing upgrade](steps/06.md) | 02, 50 | not started | — |
| 07 | Library | [Explain a dependency upgrade](steps/07.md) | 05, 06 | not started | — |
| 08 | Protocol | [Freeze the local session and adapter contract](steps/08.md) | 01 | not started | — |
| 09 | Protocol | [Run paired command and MCP transcripts](steps/09.md) | 08 | not started | — |
| 10 | Protocol | [Serve a read-only workspace query](steps/10.md) | 09 | not started | — |
| 11 | Protocol | [Expose evaluation and protected execution](steps/11.md) | 10 | not started | — |
| 12 | Protocol | [Apply a reviewed plan through MCP](steps/12.md) | 10 | not started | — |
| 13 | Protocol | [Expose dependency sync through MCP](steps/13.md) | 05, 10 | not started | — |
| 45 | Evidence | [Verify offline upgrade and adapter parity](steps/45.md) | 07, 11, 12, 13 | not started | — |
