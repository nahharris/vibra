# M3 step 08 · Execution qualification

## Host table

Use each package on its own host. The compiler, SDK and linker columns
are the exact strings in [the installed profiles](../../../../../crates/vibra-build/src/profile.rs).
Each bundle adds its own system archive with its own digest in
`archive.vibon`. Check the archive and tools before every build.
The program's portable identity excludes these platform pins.

| Target | SDK or C library | Compiler | Linker | Offline pair |
| --- | --- | --- | --- | --- |
| `x86_64-pc-windows-msvc` | `10.0.26100.0` | `14.52.37025` | `14.52.37025` | [Windows](04-reproduction.md#integration-with-the-identity-audit) |
| `x86_64-unknown-linux-gnu` | `glibc 2.43` | `cc (Ubuntu 15.2.0-16ubuntu1) 15.2.0` | `GNU ld (GNU Binutils for Ubuntu) 2.46` | [Linux](05-linux.md#hosted-observations) |
| `aarch64-apple-darwin` | `26.5` | `Apple clang version 21.0.0 (clang-2100.1.1.101)` | `@(#)PROGRAM:ld PROJECT:ld-1267` | [macOS](06-macos.md#signed-comparison-after-the-linker-change) |

The [M2 sweep](../../m2/exit.md#the-sweep) exercised the linked harness on
all three targets. The [pair tests](12-pinned-pair.md#final-verification)
and [admission audit](03-identity.md#hosted-observations) checked actual
tool reports, source and policy identity, the runtime archive and ABI
refusal. The [installed package comparisons](07-package.md) exercise the
system launcher. The [Windows distribution trial](07-runtime.md) covers
repair and execution on separate machines. macOS 11.0 is the deployment
minimum encoded by the linker. The measured host is macOS 26.

## Required evidence

The unit of qualification is one checked executable case on one host.
Use the same expectation in both profiles. An `eval` case exercises the
interpreter. A `workspaceBuild` case exercises the public native build.
Neither operation runs the case through both executors. A controlled
`driverBuild` refusal is a separate test of the build driver.

1. Collect an `interpreterV2` observation. Keep the selected profile
   in the report so a handler for another profile cannot earn credit.
2. Compare the reference stepper and the linked native process at both
   quotas against the same expectation. Compare the quotas with each
   other. Retain the target, case, executor, quota and first difference
   on failure. Record the actual process status where applicable.
3. Match every executable case to an inventory row and every row to an
   executable case. Require a complete result on all three hosts. A
   memory exhaustion case must establish its expected event and the
   diagnostic or run record for that operation.
4. Keep the ordinary interpreter paths independent of link tools. Keep
   the MCP inventory unchanged. No new build adapter is introduced.

[Step 09](../steps/09.md) enforces these checks in the runner.
[Step 10](../steps/10.md) checks the published inventory against each
installation. [Step 11](../steps/11.md) repeats both suites on the
candidate. This decision alone establishes no `fullV2` claim.

## First qualification run

At `85865700e` the [17 checks](https://github.com/nahharris/vibra/actions/runs/52193320611)
passed. [Linux](https://github.com/nahharris/vibra/actions/runs/52193320611/job/161397922069),
[Windows](https://github.com/nahharris/vibra/actions/runs/52193320611/job/161397922053)
and [macOS](https://github.com/nahharris/vibra/actions/runs/52193320611/job/161397921806)
each passed all 1,940 cases and matched 527 executions per executor.
The [repair](https://github.com/nahharris/vibra/actions/runs/52193320611/job/161401191627)
and [standalone](https://github.com/nahharris/vibra/actions/runs/52193320611/job/161402935759)
trials passed. The stack update after step 07 changed the parent of
this commit. Both revisions have tree `e4d1bc77e9630fce4d5fd688259f0046542f2915`.

## Verification after step 07

All [17 checks at `dc7a37866`](https://github.com/nahharris/vibra/actions/runs/52197880708)
passed. The [PR matrix](https://github.com/nahharris/vibra/pull/516)
links the host suites, installed package comparisons, repair and standalone
trials. Counts below exclude repeated focused checks. Windows and macOS
reserve the full CLI, workspace and types suites for the candidate sweep.

| Host | Rust passed / failed / ignored | Corpus | Matches per executor |
| --- | --- | --- | ---: |
| Linux | 4,471 / 0 / 6 | [1,940 passed](https://github.com/nahharris/vibra/actions/runs/52197880708/job/161412563942) | 527 |
| Windows | 2,970 / 0 / 2 | [1,940 passed](https://github.com/nahharris/vibra/actions/runs/52197880708/job/161412563990) | 527 |
| macOS | 2,997 / 0 / 2 | [1,940 passed](https://github.com/nahharris/vibra/actions/runs/52197880708/job/161412563621) | 527 |
