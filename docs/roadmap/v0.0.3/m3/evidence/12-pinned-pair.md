# M3 step 12 · Pinned executable and manifest

**Preflight only.** [Step 12](../steps/12.md) depends on the merged
[build contract](01-build-contract.md). This record identifies the prior
observations, intended controls and gaps. No M3 toolchain, archive or
launch is qualified here. The public `command build` gap stays open.

## Independent observations

The [M2 sweep](../../m2/evidence/13-logs.zip) records the following
strings on `b4573888f` with the code frozen at `e6c702e24` as recorded
in `00-frozen.txt`. In each triple's directory, `00-machine.txt`
identifies the host image and SDK or C library. `03-corpus.txt` gives
the driver and linker actually selected, including the Windows SDK.
The Windows toolset supplies both MSVC versions.

| Triple | SDK or C library | Compiler | Linker |
| --- | --- | --- | --- |
| `x86_64-pc-windows-msvc` | `10.0.26100.0` | `14.52.37025` | `14.52.37025` |
| `x86_64-unknown-linux-gnu` | `glibc 2.43` | `cc (Ubuntu 15.2.0-16ubuntu1) 15.2.0` | `GNU ld (GNU Binutils for Ubuntu) 2.46` |
| `aarch64-apple-darwin` | `26.5` | `Apple clang version 21.0.0 (clang-2100.1.1.101)` | `@(#)PROGRAM:ld PROJECT:ld-1267` |

The [earlier Windows probe](../../m2/evidence/12-driver-diagnostics.md#windows-verification)
used a different toolset and SDK. The two synthetic generation fixtures
exercise record handling. Neither source determines the installed pins.
The sweep's `02-archives.txt` lists separate system and harness digests
of M2 debug builds. A new package needs the digest of the exact system
archive it ships. Record that digest when assembling the package, before
installing it or running a project build. Keep the independently retained
package digest for comparison with both the installed archive and the
manifest. A changed archive cannot supply its own new expected digest.

## Controls to run on each host

| Control | Expected observation | Nearest refusal or mutation |
| --- | --- | --- |
| `pinnedPair` | Prepare once, link privately, decode both identities and launch the system executable after moving it away from the manifest | Exchange snapshots or binding plans before emission |
| `closure` | Entry, helper, recursive group, selected implementation and embedded member appear with the check's evidence | Editing an unused neighbour changes the revision and source digest while the entry's evidence stays fixed. A startup-only symbol supplies no declaration |
| `toolPins` | Compare installed versions in SDK, compiler, linker order before the first link | Independently change each expected version, then all three. Restore the profile and retry |
| `archivePin` | The exact system archive reaches the linker | Refuse an unreadable archive, a same-target harness, an unrecognized archive and a modified system archive with a newer timestamp |
| `embeddedInputs` | Read back ABI, registry, launch record and origin table against the checked target | Swap the origin table or the launch requirements while keeping the executable digest consistent with the supplied bytes |

The [existing link path](../../../../../crates/vibra-build/src/pipeline.rs)
lets an unrecognized archive reach the linker. The public producer needs
positive identification before link. Keep the observed bytes paired
with what the linker reads, including when the installed file is replaced
between inspection and link. The existing
[object producer](../../../../../crates/vibra-codegen/src/emit.rs)
returns only the object and its target. Retain the exact launch and
origin bytes from emission for an independent read-back comparison.

## Hosted evidence still required

Record each tested commit, runner image, tool versions, exact system
archive digest, object and pair digests, observed launch and refusal
results, clean retry and job links. Run both suites through the hosted
workflow. The offline two-checkout comparisons belong to 04–06.
