# v0.0.3 M2: three platforms

**Exited.** Real processes match the interpreter on Windows x64, Linux x86-64
and macOS arm64, with no pending case. The [exit record](exit.md) has the
evidence. [M1](../m1/README.md) supplied the whole language on native code,
qualified on Windows. This milestone changed no language semantics.

## Scope

The work packages are X3-08 and X3-20 to X3-22 of the
[Nexus plan](../../nexus/plan-v0.0.3.md).

1. **Linux and macOS paths.** Code generation for both architectures, the
   link driver and runtime archive for each target, and the filesystem
   adapter for each under the scope-policy contract. X3-08 feasibility work on
   the v0.0.2 slice may run beside M1.
2. **Real processes.** On each target's own runner: executable and working
   paths with spaces and non-ASCII characters; arguments, including an empty
   one and a non-ASCII one; exact standard output and error bytes; standard
   input; scoped file reads and writes; startup outcomes; the application's
   exit code.
3. **Full parity.** Canonical results, encoding errors, typed failures,
   assertions, origins, and completed audit events, under fresh equivalent
   worlds. A quota of one equals an unrestricted quota.
4. **Memory.** 100,000 frames of non-tail recursion on a small native stack.
   Equal peak activation at 10,000 and 100,000 tail transfers. Release of a
   deep value without native recursion. A stable live size in an allocating
   loop. Memory exhaustion as the host event, never a `Result`.
5. **Grants and drivers.** The same vectors through the fake and the real
   drivers. A grant from another world, a stale one, and a forged one are
   rejected. Narrowing never widens a scope or resets a shared limit. No
   directory handle is kept between invocations. A submission whose outcome
   is unknown is not retried.
6. **Baseline and audits.** Per target, with hardware, commit, and profile:
   build and start time, steady execution, peak live and frame memory,
   bridge call counts, and the work a long primitive charges. No speedup
   threshold is set. The compiler, runtime, `unsafe`, and driver audits are
   brought up to date.

## The parity inventory

Every executable case has one row, with its status per executor and
platform. A cell marked matched that fails, fails the run. A case cannot
leave the table because the corpus changed. A pass on the stepper is not a
pass on a platform. A platform without a runner stays pending.


## Exit evidence

- Zero pending and zero failed executable cases on all three platforms.
- Both suites pass, with current schemas and source maps, and the approval
  and repair regressions of v0.0.2.
- Expectations were reviewed against the specification, not regenerated.
- The record states which host assumptions were tested and which are
  trusted.
- No expectation of this profile is a trap caused by user data. Tests that
  inject defects are kept separate.

Yielding must not repeat a host action. That is not a promise of
exactly-once external behavior or of durability across a crash.

## Audits

What the trusted code requires, who guarantees it on each target, and the test
that holds it. A site of `unsafe` without a row fails a test.

- [Bridge](../m1/bridge-audit.md): the routines, the admission of a descriptor,
  the launchers, the three C conventions and the start on POSIX.
- [Verifier](../m1/verifier-audit.md): what `verify` guarantees, what the
  generator rests on, and what arm64 changes.
- [Filesystem](filesystem-audit.md): the system calls of `vibra-fs-scope`.
- [Build driver and host assumptions](driver-audit.md): what reaches the linker,
  and the table of what was tested on each host and what is trusted.

## Not in this milestone

Remote targets, cross-compilation as a product, an optimizer, and
concurrency. [M3](../m3/README.md) packages what is qualified here.

## Design decisions and gate map

- **01–04, 14 and 15** qualify the [three named triples](../README.md#supported-targets).
  X3-08 feasibility probes may overlap M1 on disposable branches. Integrate
  from the exited M1 tree and rerun the complete inventory. Bind each
  profile to object format, architecture, baseline CPU, ABI, runtime archive
  flavor, SDK or sysroot, driver and ordered inputs. Reject a mismatched
  tuple before linking. Record the actual resolved versions on the runner.
  Reuse the same profile for codegen, admission and M3 pinning so these
  cannot silently select different hosts. 14 emits the arm64 object without a
  Mac. 15 makes the inventory checks follow the host. 02 and 03 each move the
  cells their own runner measured, and 04 closes the rest.
- **05–07 and 16** prove real process and driver behavior separately from the
  harness. Keep foreign filesystem operations inside `vibra-fs-scope`.
  Resolve relative to acquired directory handles, validate each component
  and fail closed if containment cannot be guaranteed. Include substitution
  during traversal. Compare deterministic fixtures exactly. For clocks
  and random sources assert the specified properties on real drivers and
  exact values in scripted worlds. Never substitute a fake for process proof.
  16 holds both drivers to one table, and 05 to 07 launch the shipped archive.
- **08–12** separate language memory exhaustion, tool limits, process
  deadlines and injected defects. Vary one bound at a time. A larger
  budget can complete a finite computation, never a recursion without a
  base case. Keep the test-only build adapter behind C3.
  08, 09 and 10 are written and pass on Windows first. Their tests follow the
  host, so a new target runs them without a change.
- **13 and 17–19** close the milestone. 19 repeats the M1 demo on all
  hosts, then injects a bad host reply at a known site to check trap and
  origin. 17 builds the tool for each platform's baseline metrics above,
  using the same fixture, iterations and profile. 18 refreshes the verifier,
  bridge, filesystem and driver audits with tested versus trusted
  assumptions. 13 publishes the numbers and attaches source maps,
  approval/repair regression logs, both suites and the full parity
  inventory. No speed threshold.
- **Version pins** (owner, 2026-12-25). No project can state a tool version
  before M3. In M2 the caller of the driver passes the pin, and only the test
  adapter of [12](steps/12.md) does.
- **Baseline metrics** (owner, 2026-12-25). Object bytes, bridge routine calls
  and charged work units take the place of Wasm fuel and module bytes, which
  have no native equal. [17](steps/17.md) measures with a release archive.

## Step table

Draft for `v0.0.3/m2`. [Session procedure](../handoff.md#start-a-session)
and [decision state](../contracts.md) apply. IDs are stable references.
Use the first eligible row, including when its blockers have higher IDs.
The final row requires every branch of this graph.

| Step | Package | Guide | Blocked by | Status | PR and merge |
| --- | --- | --- | --- | --- | --- |
| 01 | X3-08 | [Exit status contract](steps/01.md) | — | landed | [evidence](evidence/01-exit-status.md) |
| 02 | X3-08 | [Linux process](steps/02.md) | 01, 15 | landed | [evidence](evidence/02-linux-process.md) |
| 03 | X3-08 | [macOS process](steps/03.md) | 01, 02, 14 | landed | [evidence](evidence/03-macos-process.md) |
| 04 | X3-08 | [Platform inventory](steps/04.md) | 02, 03, 15 | landed | [evidence](evidence/04-platform-inventory.md) |
| 05 | X3-20 | [Process I/O](steps/05.md) | 02, 03 | landed | [evidence](evidence/05-process-io.md) |
| 06 | X3-20 | [Directory authority](steps/06.md) | 02, 03 | landed | [evidence](evidence/06-directory-authority.md) |
| 07 | X3-20 | [Startup and broker](steps/07.md) | 02, 03, 08 | landed | [evidence](evidence/07-startup-broker.md) |
| 08 | X3-21 | [Activation bounds](steps/08.md) | 01 | landed | [evidence](evidence/08-activation-bounds.md) |
| 09 | X3-21 | [Memory events](steps/09.md) | 01 | landed | [evidence](evidence/09-memory-events.md) |
| 10 | X3-21 | [Yield and work](steps/10.md) | 15 | landed | [evidence](evidence/10-yield-and-work.md) |
| 11 | X3-21 | [Driver case contract](steps/11.md) | — | landed | [evidence](evidence/11-driver-case-contract.md) |
| 12 | X3-21 | [Driver diagnostics](steps/12.md) | 02, 03, 11 | landed | [evidence](evidence/12-driver-diagnostics.md) |
| 14 | X3-08 | [Mach-O objects](steps/14.md) | 02 | landed | [evidence](evidence/14-mach-o-objects.md) |
| 15 | X3-08 | [Host column checks](steps/15.md) | 01 | landed | [evidence](evidence/15-host-column.md) |
| 16 | X3-20 | [Driver vectors](steps/16.md) | — | landed | [evidence](evidence/16-driver-vectors.md) |
| 17 | X3-22 | [Baseline tool](steps/17.md) | 10 | landed | [evidence](evidence/17-baseline-tool.md) |
| 18 | X3-22 | [Audits](steps/18.md) | 05, 06, 07, 10, 12, 16 | landed | [evidence](evidence/18-audits.md) |
| 19 | X3-22 | [Combined demo](steps/19.md) | 04, 07 | landed | [evidence](evidence/19-combined-demo.md) |
| 13 | X3-22 | [Three-target qualification](steps/13.md) | 08, 09, 17, 18, 19 | landed | [evidence](evidence/13-three-target-qualification.md) |
