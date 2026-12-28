# M3 step 05 · Linux offline builds

Apply the [registered comparison procedure](https://github.com/nahharris/vibra/blob/208945fb443dd30228d7662b23f6b80b8260cb16/docs/roadmap/v0.0.3/m3/evidence/04-reproduction.md) to the installed
Linux x86-64 CLI. These expectations precede measurement. The
[M2 driver observations](../../m2/evidence/02-linux-process.md#tools)
give independent expectations for the library arguments and the two
dynamic dependencies. This step leaves the parity and capability
inventories unchanged.

## Before linking

In the host suite, use
`profile::scripts::changing_the_first_linux_driver_cannot_replace_the_pinned_compiler`.
The first present candidate must determine the result. Start with an
absent path, the installed driver and a substitute. The original selection
must survive the absent path. Swap the two present candidates. Require
`@tool.incompatibleToolchain` for the compiler with the actual string
`unlisted Linux compiler`. The substitute delegates only machine, input
and linker version queries. A request to link fails the control. Put
the installed driver first and require the original selection.

In the corpus job, use a new network namespace with only the loopback
interface. The observer must have a nonzero effective UID. Gather
the following observations before and after each build. Each tuple of
reported path, resolved path and file SHA-256 must agree across all
four readings.

| Query or input | Expected observation |
| --- | --- |
| `/usr/bin/cc -print-sysroot` | Host default or `/` |
| `-dumpmachine` | x86-64 Linux GNU |
| `-print-prog-name=ld` | Resolve with `/usr/bin:/bin` to the same file as `/usr/bin/ld` |
| `-print-file-name=NAME` | Resolve `Scrt1.o`, `crti.o`, `crtn.o`, `libc.so` and `libgcc_s.so` in that order |

## Output and launch

Require exactly one ordered platform list in each canonical response.
Check the SDK, compiler and linker in the manifest against the [Linux
profile](../../../../../crates/vibra-build/src/profile.rs) selected for
this trial. Expect `glibc 2.43`, `cc (Ubuntu 15.2.0-16ubuntu1) 15.2.0`
and `GNU ld (GNU Binutils for Ubuntu) 2.46`.
After the options `-m64 -pie`, expect an object, the system archive,
then `-lgcc_s -lutil -lrt -lpthread -lm -ldl -lc`. Verify the archive
digest independently and compare both objects' recorded digests.

Run `/usr/bin/readelf --wide --file-header --notes --dynamic` on each
unmodified executable. Expect ELF64, x86-64, type DYN, one matching
GNU build ID and no RPATH or RUNPATH. Record the ordered NEEDED names.
Require both lists to be identical and include `libgcc_s.so.1` and
`libc.so.6`, with no paths. Dynamic names can differ from the library
arguments supplied to the driver.

Compare both original files separately and launch each relocated copy
without a manifest. Require exit 7 with empty streams. Corrupt a copy
of the runtime archive, check the refusal and restore its original
byte. The repaired build must reproduce both original files.

The commands are `bash .github/scripts/check-substitutions.sh` and
`bash .github/scripts/check-reproduction.sh target/debug`. Record
the exact job, image, commit, all comparisons and failures here.
Repeat with `dist/installed` in step 07.

## Hosted observations

[Linux corpus and offline builds](https://github.com/nahharris/vibra/actions/runs/52176610262/job/161344035051)
ran on `ubuntu26 20261214.36.1` at GitHub's merge commit
`cc45e45ffeb864011ff4b812c37738eae58a9ca7` for head `cfe010389`
and temporary stack base `9c26e7d8a`. That base, the Windows head
`54c6df5ec` and the standing merge `bce27af08` all had tree `a4a93c44a`.
The tested merge and Linux head both had tree `7bfd160f3`.
The [registered procedure](https://github.com/nahharris/vibra/blob/7eb1135a6d6d2aa1adb034cfcc5ce341af5a8f9d/docs/roadmap/v0.0.3/m3/evidence/05-linux.md)
preceded both builds. All 1,940 cases passed, including 11 public
builds. The interpreter, stepper and native executor each matched 527
cases with zero pending, unavailable or failed.

UID 1001 saw only `lo`. The checkouts had path lengths 48 and 81.
The driver reported the host default sysroot and `x86_64-linux-gnu`.
All four readings agreed on the compiler, linker, startup objects and
library paths and digests. The platform pins and library argument
order matched the table and procedure above.

The [Linux host job](https://github.com/nahharris/vibra/actions/runs/52176610262/job/161344035201)
passed all 136 build integration tests. The isolated discovery filter
selected one test with 135 filtered out. It skipped an absent candidate,
refused `unlisted Linux compiler` before linking and recovered
`cc (Ubuntu 15.2.0-16ubuntu1) 15.2.0` after restoration. The identity
checks rejected foreign origins and swapped files. ABI 28 refused
ABI 29 with status 104. Restoring the object reproduced the executable
and recovered exit 0.

Both current selections verified. The two executables matched across
all 12,354,584 bytes and the two manifests across all 27,471 bytes.

| Input or output | SHA-256 |
| --- | --- |
| Compiler package | `5be50466b069396b9606dab24e4867063396bd35ad8da8d1f9e4d80fa151588c` |
| Object | `744cfb9f3a61b5de2ff4a71906e6d4a36cd57e8de70036c2747b0f57ae006c3b` |
| System archive | `6fabf11d798fe34142704d4142989060b441e22d8f201691dc17cafcf28c873a` |
| Executable | `72cbf538012a832e414c9f9f5b513eed0975fc5aae7b63f58190fd3beaf10601` |
| Manifest | `b2d38c7d6c5b73df719c1d41e33a3d555a45012d0438463f6ce323d725118b12` |

Each ELF64 x86-64 DYN image had build ID
`d387ca4381923155d85bf2c846aba915c4fef604` and neither RPATH nor
RUNPATH. Both listed `libgcc_s.so.1`, `libc.so.6` and
`ld-linux-x86-64.so.2` in that order. The loader appeared alongside
the two required libraries. Both standalone copies exited 7 with
empty streams. Corrupting the archive gave `@tool.incompatibleArtifact`
without an output pair. Restoring the byte reproduced both files.

The [Linux conformance integration suite](https://github.com/nahharris/vibra/actions/runs/52176610262/job/161344035234)
passed 378 tests including the installed command inventory. The
standalone timing benchmark was ignored on both Linux and Windows.
The [Windows integration suite](https://github.com/nahharris/vibra/actions/runs/52176610262/job/161344035133)
passed 377 tests with one timing benchmark ignored. It exercised
the installed command inventory. The [Windows corpus and comparison](https://github.com/nahharris/vibra/actions/runs/52176610262/job/161344034719)
passed all 1,940 cases and reproduced both original files, including
after archive repair.

The [next Linux run](https://github.com/nahharris/vibra/actions/runs/52176645756/job/161344244662)
on the macOS branch at `37c6a680c` repeated all 1,940 cases and matched
both digests and the ELF build ID above. With the shared driver check
enabled it observed the same flags and input order. Both relocated
programs again exited 7 with empty streams.

### Host totals on Linux

| Job | Binaries | Passed | Failed | Ignored |
| --- | ---: | ---: | ---: | ---: |
| [Workspace except the four separate suites](https://github.com/nahharris/vibra/actions/runs/52176610262/job/161344035201) | 35 | 2,614 | 0 | 1 |
| [CLI](https://github.com/nahharris/vibra/actions/runs/52176610262/job/161344035216) | 3 | 438 | 0 | 0 |
| [Workspace engine](https://github.com/nahharris/vibra/actions/runs/52176610262/job/161344035170) | 2 | 654 | 0 | 4 |
| [Types](https://github.com/nahharris/vibra/actions/runs/52176610262/job/161344035128) | 2 | 381 | 0 | 0 |
| [Conformance runner](https://github.com/nahharris/vibra/actions/runs/52176610262/job/161344035234) | 5 | 383 | 0 | 1 |
| Total | 47 | 4,470 | 0 | 6 |

Count the schema suite once, in the first job. Exclude focused reruns.
The totals include tests that report platform-specific omissions. The
57 visible `NOT RUN` notices covered 18 checks of other targets, 38
filesystem checks and a case requiring a platform without a directory
driver. These include the two new retirement checks for case aliases.
The ordinary job captures some passing tests' output. The release audit
must collect that output too.

### Final checks

The [macOS job](https://github.com/nahharris/vibra/actions/runs/52176610262/job/161344035236)
passed all 1,940 cases, including the 11 builds and 527 matches per
executor. It checked the installed pins and ABI refusal. The macOS
offline comparison belongs to [step 06](06-macos.md).
All [13 checks](https://github.com/nahharris/vibra/actions/runs/52176610262)
passed. The merge into M3 at `27db89c07` had the tested tree
`7bfd160f357118591eb51934bc7772293ed42941`.
