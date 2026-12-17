# M2 step guides

Each numbered row is a guide together with its section's reading and
entry points, the [common tasks and matrix](../handoff.md#one-vertical-change),
[commands and evidence](../handoff.md#verification-and-handback) and the
[X3 tests](../../nexus/plan-v0.0.3.md) named by the [tracker](README.md#step-table).
Read [contract dependencies](../contracts.md) first. Work in table order.
Apply only the layers touched by the row. Keep all earlier probes green.

## Real targets

Read 06 Native execution, Entry outcome / 03 Scope policies / 07 Differential execution.

Start at codegen/target.rs, build/toolchain.rs, build/link.rs, build/pipeline.rs, fs-scope and .github/workflows/ci.yml.

| Step | Change in order | Required probes |
| --- | --- | --- |
| 01 **Exit status contract** | Spec prerequisite. Resolve C6 in 06 and 07 before porting the launcher. | Cover all application bytes and the four overlapping runtime endings. |
| 02 **Linux process** | Enable x86 emission, ELF, explicit driver and archive selection. Run the M4 fixture on Linux with scoped directory access. | Native link test, wrong archive rejected, missing driver, path escape denied and clean retry. |
| 03 **macOS process** | Enable arm64 emission, Mach-O, SDK selection and both archives. Run the M4 fixture on Apple silicon with scoped directory access. | Native link test, incorrect architecture and SDK, escaped link denied and clean retry. |
| 04 **Platform inventory** | Connect both runners to all M1 rows. Replace Windows-only truth predicates with measured per-target checks. | Run all three link-driver tests on their own targets. Remove a runner or corrupt a target result and observe a failed qualification. |
| 05 **Process I/O** | Launch the system archive under executable and working paths with spaces and non-ASCII characters. Exercise exact stream bytes. | Empty and Unicode arguments after argv zero, stdin, stderr, binary stdout, no newline conversion and application status. |
| 06 **Directory authority** | Run the same policy vectors through fake and real adapters using a fresh tree per invocation. Bind by argument and reopen in the parent. | Read back writes, reject traversal and replaced links, no outside file, no retained handle, narrow without resetting limits. |
| 07 **Startup and broker** | Exercise required and optional refusal, acquisition failure and reverse release. Inject protocol faults only in the controlled driver. | No entry on failure, stale, foreign and forged grants rejected, unknown submission never retried. Check all provider families. |

## Limits and audit

Read 06 Activations and memory, Reclamation, Host calls / 07 Diagnostics are a language surface, Required implementation suites.

Start at nexus/context.rs, nexus/store.rs, nexus-bridge/launcher.rs, build/error.rs and conformance/profile.rs.

| Step | Change in order | Required probes |
| --- | --- | --- |
| 08 **Activation bounds** | Run the named depth tests with a 256 KiB stack. Record live and peak frames and activation bytes. | 100k non-tail frames complete. Compare 10k and 100k tail transfers and drop a deep value iteratively. |
| 09 **Memory events** | Drive a bounded allocation loop, a finite run across two budgets and separately an unbounded recursion. | Stable live size, insufficient budget ends as memory host event, larger budget finishes the finite run only. |
| 10 **Yield and work** | Instrument checkpoint resume and long primitive charges. Run yield_everywhere for the whole matrix. | Concatenate two 100k-element lists, charge at least 100k, yield at next checkpoint and compare independent submission counts. |
| 11 **Driver case contract** | Spec prerequisite. Resolve C3 and register the fixture shape and diagnostic matrix. | Unknown field, unsupported operation, refused external command and canonical valid fixture. |
| 12 **Driver diagnostics** | Run real build refusal paths under the reviewed corpus adapter. Assert exact code, level, location and target context. | Unsupported triple, missing tool, bad link, incompatible artifact, pin and I/O failures, then a valid link. |
| 13 **Three-target qualification** | Evidence. Run the combined demo and injected trap variant with forced yields. Publish performance-baseline.md, audits and all suite counts. | No failed or pending executable case, no remaining platform gap other than build, repair and approval regressions green. |
