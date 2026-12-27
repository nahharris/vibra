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
