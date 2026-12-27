# M3 step 12 · Pinned executable and manifest

**In progress.** [Step 12](../steps/12.md) follows the merged
[build contract](01-build-contract.md) at `b5565d348`. The public
`command build` gap stays open.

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

## Checked declarations and manifest

[Entry evidence](../../../../../crates/vibra-workspace/src/identity/evidence.rs)
walks the checked witness records through uses and choices, including
the embedded library. The [workspace cases](../../../../../crates/vibra-workspace/tests/it/build_evidence.rs)
also compare with the whole snapshot and exercise changes outside the
entry's dependencies. Compiler-owned types with no written fields or
cases have an empty order. A signature without a represented type
states its binders alone, following chapter 05.

The [manifest reader](../../../../../crates/vibra-build/src/manifest.rs)
checks the typed record, the exact file layout, the cross-field relations
and the executable digest. The two fixed pairs have only bare digest
seeds. An implementation member in a real build has a compound seed
such as a block digest followed by `.equal`, as the index requires.
Chapter 04 and both readers now distinguish these seeds from the hashes
in the other fields. The real fixture calls `Equatable.equal` on `U8`.

## Staging and package controls

The [package assembler](../../../../../crates/vibra-build/package_archive.py)
copies the completed system archive into a fresh
`vibra-toolchain/<triple>/` beside the binary. It supplies the archive
digest in `archive.vibon`, a closed `@archivePin.v1` record with `triple`
and `digest`. The installed [profiles](../../../../../crates/vibra-build/src/profile.rs)
carry the three expected tool versions. Neither discovery nor project
input can choose a new expected value.

The [producer](../../../../../crates/vibra-build/src/pair.rs) hashes and
identifies one buffer and links a private copy. It retains the exact
descriptor inputs passed to emission, checks those bytes in the linked
output, then reopens the pair. Byte presence does not establish the
descriptor's pointer relationships. The [process test](../../../../../crates/vibra-build/tests/it/pair.rs)
also follows the relocations in the object, exercises admission with
changed launch and origin bytes, and runs the relocated executable after
removing its manifest. The later independent audit is [03](../steps/03.md).

The test installs a copy of the test runner in an isolated directory
and uses Python 3 on the packaging host. It restores the original
packaged archive after mutations. The tested driver discovers its
installation from its own executable. The launched program needs
neither Python nor Rust. The test's intended exit is 7 with both streams
empty. CI repeats `pair::pinned_pair` with `--exact --show-output` to
record the tool versions and digests from each job.

## Hosted evidence still required

Record each tested commit, runner image, tool versions, exact system
archive digest, object and pair digests, observed launch and refusal
results, clean retry and job links. Run both suites through the hosted
workflow. The offline two-checkout comparisons belong to 04–06.
