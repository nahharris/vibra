# M3 steps 04–06 · Offline build comparison

The [reproduction gate](../README.md#design-decisions-and-gate-map)
applies on each platform separately. These expectations precede the
measurements. A missing or cancelled job gives no result.

## Fixed inputs

Use two independent clean checkouts of the exact test commit in paths
of unequal lengths. In each checkout build the
[second binary](../../../../../conformance/cases/TOOL/V2-TOOL-build-second/case.toml)
with an explicit host triple. Its sources, project byte lengths,
revision and semantic identity were specified [before step 02](02-public-build.md).
Expect the same revision and semantic identity on every host. The
executable name and bytes depend on the target.

The product under comparison is the pair made by the installed
`vibra build`. The compiler, runtime archive and its packaged pin are
fixed inputs. Keep two byte-identical installations in distinct paths.
The launcher and the CLI must never fetch anything during either build.
Use separate empty output, temporary and cache directories. No shared
project state, previous selection, intermediate object or build cache.
Each checkout starts with the same three files in the fixture.

## Procedure

1. Fetch locked dependencies and stage the toolchain and clean checkouts.
   Record the commit, host image, resolved SDK, compiler and linker,
   ordered options, CLI and runtime digests. Record a single baseline
   of all three project files, the CLI, system archive and archive pin.
   Compare both checkouts and installations with it before and after
   each respective build and repeat for the repaired installation.
   Disable network access for
   the build process and its children. Record the isolation control
   separately. Cargo's offline switch alone cannot establish this.
2. Run `two_clean_offline_builds_from_different_paths_are_byte_identical`
   in the isolated environment. Separate the two build starts by at least
   two seconds to expose a one-second time field. Use the selected path
   from each successful JSON response. Require different generation names
   and check the slot against the selected atom and platform. Reconstruct
   each fresh selection independently from the returned path and both raw
   file digests. Require the exact current record and no previous record.
3. Compare all raw bytes of the executables and of the manifest files.
   Each response must give the SHA-256 of the actual executable. Check
   its output name and digest in the compact manifest and require the
   object to precede the exact system archive in the ordered link inputs.
   Compare the compact manifest strings separately. Print both input records,
   lengths, hashes and the first differing offset of **each** unequal file,
   including when one is a proper prefix. Count differing byte positions
   and contiguous ranges, and print the first 32 ranges as half-open
   offsets so they can be compared with the image headers. If the check
   fails, retain the raw pairs produced so far as a diagnostic artifact
   for seven days. Include only the executable and manifest from each
   build, without the checkouts, toolchain or runner environment.
4. Only after both comparisons pass, copy each executable by itself to a
   different empty directory. On macOS verify the relocated file's
   ad hoc signature again before launch. Run both copies and require
   exit 7 and empty streams. Record the digest for each launch and
   verify that the standalone bytes still match the original afterward.
   Never launch a corrupted control. Changing a single input byte or
   appending one byte to the comparison buffer must produce a mismatch.
5. Change the installed input or selected tool version specified by the
   host's step. Prove rejection before a link or selection. Restore that
   single input and require a successful retry.

## Host observations to retain

| Host | Compare and explain |
| --- | --- |
| Windows x64 | PE and COFF timestamps, debug directory entries, embedded paths and any differing ranges, including their producer. Compare unsigned bytes. |
| Linux x86-64 | ELF build ID, dynamic dependencies, search paths, compiler driver order and system library order. Show the substituted driver refused. |
| macOS arm64 | Mach-O identifiers, minimum OS, SDK, paths and code signature. Demonstrate the SDK refusal and run the final signed product. |

Chapter 04 [defines the exact bytes](../../../../spec/04-programs-and-packages.md#build-products).
On macOS the linker's own ad hoc signature stays in the comparison.
Do not strip signatures, zero timestamps, remove paths or edit either
output before hashing. A subsequent distribution signature makes a
separate file. Record its digest and execution separately.

For Windows, run the comparison under a temporary standard user on the
disposable GitHub runner. Scope the [outbound firewall rule](https://learn.microsoft.com/en-us/powershell/module/netsecurity/new-netfirewallrule#-localuser)
to that account. Require active profiles and inspect the effective rule,
its account filter and the identity of the child before any build.
Pass the three system directories used for discovery into the child's
fresh environment. Check and record `SystemRoot`, `ProgramData` and
`ProgramFiles(x86)` in that account before invoking Vibra. Keep
Actions outside the rule. Remove the rule and temporary user in cleanup.
Use the .NET PE reader to record the timestamp offset,
section hashes, debug data, CodeView paths and certificate table size.
Record each build's start and end in Unix seconds. Compare the unsigned
COFF timestamp with its own build interval and the differing ranges with
the four bytes at the timestamp offset. A changing timestamp alone
does not explain differences outside that field.
Reject a nonempty certificate table. On Linux, read the ELF header,
notes and dynamic section and print dependencies in load order. On
macOS, check the Mach-O header for an arm64 executable, require the
11.0 deployment target and SDK 26.5, and inspect the dylibs in load order.
Require system libraries and no embedded runtime search path. Retain
the UUID and signature commands and the signature verification result.
Report offsets and hashes for each file-backed Mach-O segment and
section and for the signature itself. Compare them with the differing
byte ranges to separate changes in the header, code, data and signature.
These observations never replace the comparison of both complete files.
For both checkouts check the executable and manifest bytes for local
project, installation and temporary directory paths, including escaped
backslashes in Windows paths.

On Linux and macOS use two local clones detached at the job's commit.
Require a clean tree in each. Run the comparison in a fresh Linux
network namespace after dropping privilege, or under a macOS profile
denying all network operations. Before either build run a child process
to inspect the Linux interfaces and effective user, or require the macOS
profile to refuse a loopback listener. Log these observations. A timeout
or an unrelated connection error cannot satisfy the control.

Before each Linux build query the driver with its fixed search path.
Record the default system root, target and resolved compiler and linker.
Require the same paths and file hashes for those tools and for the
driver's five discovery inputs, in order. These hashes describe the
host used for the comparison. They are outside the portable identity.
The link command and the ELF load order are separate observations.

For the Windows substitutions, use the installed tools as a control.
Keep their pins fixed. Replace only the Windows Kits root with a complete
fixture for SDK `10.0.99999.0`, then separately replace only the Visual
Studio root with a fixture for MSVC `14.99.99999`. Both must fail
selection with `@tool.incompatibleToolchain` and name the exact expected
and observed versions. MSVC provides both compiler and linker. Check
that the first mismatch is the compiler. Restore the original root after
each change and require the identical tool selection.

For the Linux substitution, keep the pinned compiler, linker and libc
expectations unchanged. Put a missing candidate first, followed by the
real driver, then a fixture that delegates only the machine, file and
linker queries while reporting a different compiler version. Reverse
the two present candidates. Require `@tool.incompatibleToolchain` for the
compiler before a link can be requested. Putting the real driver first
again must restore the original selection.

For macOS, keep the selected compiler and linker. Read another installed
macOS SDK's version from its property list independently of the driver.
Replace only the SDK path in the test's discovery inputs. Require
`@tool.incompatibleToolchain` for the SDK with the independently observed
version. Restore the path and require the original selection. A hosted
image with no different SDK cannot provide this observation.

These probes use the test driver's discovery inputs. Public projects
cannot override the installation's search list, SDK or pins.

Run `bash .github/scripts/check-substitutions.sh` in the host test job.
Require the exact integration test name and each refusal and restoration
line, including separate observations for the Windows SDK and toolset.
Run `bash .github/scripts/check-reproduction.sh target/debug` after
installing the CLI in the corpus job. Require the isolation observation,
both file comparisons, both relocated exits and the archive refusal and
repair. Step 07 repeats that comparison with `dist/installed` from the
release bundle.

The [step 12 observations](12-pinned-pair.md#final-verification) justify
investigating Windows and macOS differences. Those runs were independent
CI observations. They do not identify the differing field or prove a cause.

## Windows baseline

The [Windows corpus job](https://github.com/nahharris/vibra/actions/runs/52161945709/job/161296685389)
for `5ce05d69b` checked out the PR merge `b1a636bd7` on
`win25-vs2026 20261213.340.1`. All 1,940 cases passed. The subsequent
`bash .github/scripts/check-reproduction.sh target/debug` failed the
raw comparison. Actions retained the [two output pairs](https://github.com/nahharris/vibra/actions/runs/52161945709/artifacts/17996799035)
for seven days. The temporary account matched the effective outbound
block. The checkout paths had lengths 27 and 41. Both selections
verified. The comparison stopped before standalone execution or repair.

Both builds used SDK `10.0.26100.0` and MSVC `14.52.37025`. The
CLI, object and system archive had these SHA-256 digests in both builds.

| Input | SHA-256 |
| --- | --- |
| CLI | `c0ac51314b02968d1d07de3406aa801ada4623c34c5a833b3b354a73d9cc3f02` |
| Object | `9939f1d8c60418939401e3588e3f50d4f749d2ec5fa1d4a235502cd3c6788a83` |
| System archive | `5ec1780b96546fd787e3f605499a8f4055ea5b087311f026968d0be91d70c108` |

The two unsigned 1,890,816-byte PE files differed at just two byte
positions, `0xf8` and `0x180bb4`. The first begins the COFF timestamp.
The second lies in `.rdata`. The only debug directory entry was type
13. Its timestamp and the COFF timestamp both read `0x6b316fee` on the
first link and `0x6b316ff1` on the second. Both stamps matched their
link's exact Unix second, 1798402030 and 1798402033. Those values differ
only in their low byte, accounting for both offsets. The 27,464-byte
manifests first differed at `0x6a3e`. The differing executable digests
appeared in both `outputs` and `artifactIdentity`. The semantic identity
remained fixed.

Use `/Brepro` in the shared MSVC command and the manifest option list.
The next comparison requires the [PE reproducibility entry](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format#debug-type)
and records the offset of each debug stamp separately from its data
pointer. The pass condition still requires the full bytes of both
files to match, followed by both launches and archive refusal and repair.

## Windows comparison with `/Brepro`

At `6b0b8a25a` the [Windows corpus job](https://github.com/nahharris/vibra/actions/runs/52164826663/job/161306053395)
ran the comparison on merge `448b5fd52`, image `win25-vs2026 20261213.340.1`.
All 1,940 cases passed, including 11 public build cases. The interpreter,
stepper and native executor each matched 527 cases with zero pending,
unavailable or failed.

`bash .github/scripts/check-reproduction.sh target/debug` ran the two
builds as the temporary account covered by the outbound block. The clean
paths had lengths 27 and 41. Both `current.vibon` records verified against
their own generation and the two files. Neither had a previous selection.
The object and archive hashes matched the baseline above. Both manifests
recorded `/Brepro`. The raw files compared equal without normalization.

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| Installed CLI | — | `353e5650d68a6f2a523b9e00a50bc3a271f79887e22a603a0ccceb656c6bb9eb` |
| Executable | 1,890,816 | `9040c1e27c7bf269f2c4b8336c37da3968d8e0405bc8486adec8116e32b9b7d6` |
| Manifest | 27,474 | `e027833d2f339af8ed0cc3a173382236da0bbd9d74db1e9beb909074f425a246` |

The COFF stamp at `0xf8` and the debug stamps at `0x180bb4` and
`0x180bd0` all read `0xf5b5f723` in both images. That value fell outside
both build intervals, 1798402863–1798402865 and 1798402867–1798402868.
Each file contained one reproducibility entry and no certificate bytes.
Both relocated executables exited 7 with empty streams. A changed system
archive produced `@tool.incompatibleArtifact` and no output. Repairing it
reproduced both original files in a third checkout.

The [Windows host job](https://github.com/nahharris/vibra/actions/runs/52164826663/job/161306053607)
ran `bash .github/scripts/check-substitutions.sh` on the same image.
The single selected test, `discovery::substituted_windows_tools_are_refused_before_linking`,
passed. The SDK fixture reported `10.0.99999.0` and the MSVC fixture
reported `14.99.99999`. Each produced `@tool.incompatibleToolchain` for
the changed component before linking. Restoring each discovery root
recovered the original selection with SDK `10.0.26100.0` and MSVC
`14.52.37025`.

### CLI test setup

The [Linux CLI job](https://github.com/nahharris/vibra/actions/runs/52164826663/job/161306053810)
at the same head passed 425 tests. The remaining test failed to launch a
fresh copy of the test executable with `ETXTBSY` before either limit
was exercised. Commit `92ac4180b` runs the same assertions directly in
the test binary. All three hosts already install a pinned system archive
beside it. The output limit is local to the test thread.

## Repeat after the CLI test change

The [Linux CLI job](https://github.com/nahharris/vibra/actions/runs/52166442441/job/161311300473)
at `5b432c7d9` passed all 426 CLI and 99 schema integration tests.
The [Windows host job](https://github.com/nahharris/vibra/actions/runs/52166442441/job/161311300407)
passed the eight selected CLI integration tests and repeated both
tool refusals and restorations. The logs on both hosts include
`installed_command_enforces_both_limits_before_selection` and the
observation for both `nativeBuildSize` and `outputBytes`.

The [Windows corpus job](https://github.com/nahharris/vibra/actions/runs/52166442441/job/161311300569)
checked out merge `473c02470` on `win25-vs2026 20261213.340.1`.
All 1,940 cases passed, including 11 public builds. The interpreter,
stepper and native executor each matched 527 cases with zero pending,
unavailable or failed. The [conformance integration suite](https://github.com/nahharris/vibra/actions/runs/52166442441/job/161311300461)
passed 377 tests with one ignored. The installed command inventory ran.

The two clean builds and the archive repair again produced the
[executable and manifest hashes above](#windows-comparison-with-brepro).
Both standalone copies exited 7 with empty streams. The object and
system archive hashes also matched across jobs. The debug CLI itself
had SHA-256 `36ee026b410c562ddd7775e8ec10e748ab953654de3a7fc8ea3703ef4b0c4d78`
in this run. Each job used a fixed installation for its own comparisons.
This experiment establishes reproducibility of the output pair for
the fixed project. It makes no claim about rebuilding the compiler.

The [Linux corpus](https://github.com/nahharris/vibra/actions/runs/52166442441/job/161311300691)
also passed 1,940 cases, including all 11 public build cases. Each
executor matched 527 cases with no pending, unavailable or failed cases.
The [Linux conformance integration suite](https://github.com/nahharris/vibra/actions/runs/52166442441/job/161311300717)
passed 378 tests with one ignored, including a passing command inventory
check. The first [macOS attempt](https://github.com/nahharris/vibra/actions/runs/52166442441/job/161311300148)
was cancelled before any step ran. Only that job was retried.

The [macOS retry](https://github.com/nahharris/vibra/actions/runs/52166442441/job/161325458352)
on `macos26 20261215.0569.1` passed all eight selected CLI integration
tests and confirmed both limits on arm64. The conformance integration
suite passed 378 tests with one ignored. The installed inventory check
ran. The corpus passed 1,940 cases including all 11 public builds, and
each executor matched all 527 cases with zero pending, unavailable or
failed. The [workflow for `5b432c7d9`](https://github.com/nahharris/vibra/actions/runs/52166442441)
passed all 13 checks.

## Integration with the identity audit

The [Windows ABI trial in step 03](https://github.com/nahharris/vibra/blob/f4b802b49e493ad977601da9b66d92362288e9ac/docs/roadmap/v0.0.3/m3/evidence/03-identity.md#windows-x64)
recovered exit 0 but produced different executable bytes after restoring
the object. With `/Brepro` enabled, require the unchanged repeat and
the link after restoring the object to match the original link byte
for byte on Windows. Retain the intervening refusal of ABI 29 by ABI 28
with status 1004. This checks restoration separately from the clean
checkout comparison.

The [integrated Windows comparison](https://github.com/nahharris/vibra/actions/runs/52176403541/job/161343350176)
on `win25-vs2026 20261213.340.1` tested `54c6df5ec` merged with
`32c93ad35` at `9c26e7d8a`. It reproduced the executable and manifest
digests from the [first successful comparison](#windows-comparison-with-brepro).
The COFF and both debug stamps were `0xf5b5f723`. Neither build
interval contained that value. The certificate table remained empty.
Both standalone programs exited 7 with empty streams. Repair after the
archive refusal reproduced both files. All 1,940 cases passed. The
three executors matched all 527 cases and both scheduled executors
yielded in 472 at quota one.

The [Windows identity trial](https://github.com/nahharris/vibra/actions/runs/52176403541/job/161343349909)
passed all seven controls. Both unchanged links were identical.
ABI 28 refused ABI 29 with status 1004. Restoring the original object
recovered exit 0 and the exact executable bytes. The [macOS trial](https://github.com/nahharris/vibra/actions/runs/52176403541/job/161343350225)
also reproduced the original bytes after refusal with status 104.
The [Linux CLI job](https://github.com/nahharris/vibra/actions/runs/52176403541/job/161343350266)
passed 426 CLI and 99 schema integration tests. Without a linker it
observed `@tool.missingLinkTool` on build, exit 0 on run, one passing
test and `42i32` from eval.

All [13 checks](https://github.com/nahharris/vibra/actions/runs/52176403541)
passed on `54c6df5ec`. The [Linux corpus](https://github.com/nahharris/vibra/actions/runs/52176403541/job/161343350529)
also passed all 1,940 cases, including 11 public builds and 527 matches
per executor. Step 04 merged into the standing branch as `bce27af08`.
