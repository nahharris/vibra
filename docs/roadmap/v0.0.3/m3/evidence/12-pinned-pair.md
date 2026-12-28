# M3 step 12 · Pinned executable and manifest

[Step 12](../steps/12.md) in [#505](https://github.com/nahharris/vibra/pull/505)
follows the merged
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

## Controls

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
empty. CI repeats the pair tests with `--show-output` to record
the tool versions and digests from each job.

## Hosted verification

[Run 52106435962](https://github.com/nahharris/vibra/actions/runs/52106435962)
tested `c0f647b19071b3183fc46fe5639f8e863cf8f851` on
`v003-m3/12-pinned-pair` against `b5565d348`. All 13 jobs passed.
The following excerpts preserve the child process output from the
named test after building the system and harness archives separately
with the [hosted workflow](../../../../../.github/workflows/ci.yml).
The three profiles matched the independently recorded versions above.

Each host refused a missing archive, a missing or malformed digest,
a matching digest for the wrong launcher or an unrecognized archive,
a newer modified archive and occupied staging. Each then built from
the restored package. The reader verified the executable digest
and manifest layout. Both descriptor mutations failed admission.
After relocation without a manifest the program returned 7 and
wrote nothing to either stream.

### [test (ubuntu-26.04)](https://github.com/nahharris/vibra/actions/runs/52106435962/job/161119278128)

```text
---- pair::pinned_pair stdout ----

running 1 test
verified system pair x86_64-unknown-linux-gnu Versions { sdk: "glibc 2.43", compiler: "cc (Ubuntu 15.2.0-16ubuntu1) 15.2.0", linker: "GNU ld (GNU Binutils for Ubuntu) 2.46" } archive sha256:6ceeed368045498f8cfb4e4e287962a2291c7726a81856755eadabe57e77d143
object sha256:e21054d4dbf256d37a8ebdb2d6451f74bf36110ad4145161521b996a0bf5b4d5 executable sha256:3000487783c31ebbfd22636dcf03647de2bb07eaff98558b8d25d181b2d72ee1
manifest sha256:df5b9f5717aff2489a03590c80ca5a70d92f0b0cb94825c661ec04486945fceb exit 7
test pair::pinned_pair ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 126 filtered out; finished in 2.41s
```

### [test (windows-2025-vs2026)](https://github.com/nahharris/vibra/actions/runs/52106435962/job/161119278378)

```text
---- pair::pinned_pair stdout ----

running 1 test
verified system pair x86_64-pc-windows-msvc Versions { sdk: "10.0.26100.0", compiler: "14.52.37025", linker: "14.52.37025" } archive sha256:e5e84c1b79088b1a9b36ba87813aec071b5a15157dfe89e74f0b107ed472bf20
object sha256:16ff40493704e7017fd7d65d14eebfb6ccb44c8f3d04c5698f0bd90e8b9937bb executable sha256:cda81e7a140203809c4d2ac21679810d377116eda82c8727ea1510beeedc3843
manifest sha256:7fc9f28fbe952fb218bd11a58fa702e7ab61aa5a4956d790b10cc3f84fe90afb exit 7
test pair::pinned_pair ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 117 filtered out; finished in 3.12s
```

### [macos (macos-26)](https://github.com/nahharris/vibra/actions/runs/52106435962/job/161119278549)

```text
---- pair::pinned_pair stdout ----

running 1 test
verified system pair aarch64-apple-darwin Versions { sdk: "26.5", compiler: "Apple clang version 21.0.0 (clang-2100.1.1.101)", linker: "@(#)PROGRAM:ld PROJECT:ld-1267" } archive sha256:f0c3ad46334b9576ce4b691b89f48d0a04c305c49d3da09d5bdf9a3e7dad3fe6
object sha256:961fbd6e2988981d7657d0bec33672a2e52b19d67a0760f3d2f20f2ca78bb187 executable sha256:64f6bb0e2e7cefb368f385223da24d7d0445984230bd9a19c33ce282ea49ec09
manifest sha256:543bbd79cce25ca25850ed42350236168bb8406c8d53b8cb9f552b0e413bcccb exit 7
test pair::pinned_pair ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 126 filtered out; finished in 7.29s
```

### Regression checks

- [Ubuntu workspace](https://github.com/nahharris/vibra/actions/runs/52106435962/job/161119278652)
  recorded 621 passing integration tests, four ignored and no failures.
  The [earlier run](https://github.com/nahharris/vibra/actions/runs/52105070965/job/161114829578)
  treated the re-exported type `Expectations` as a module. The unit
  tests now import it through `approval`. Both checks for host access
  remain intact.
- All 99 schema integration tests passed on each host. The
  [Ubuntu](https://github.com/nahharris/vibra/actions/runs/52106435962/job/161119278458)
  and [Windows](https://github.com/nahharris/vibra/actions/runs/52106435962/job/161119278442)
  conformance integration runs passed 371 and 370 tests respectively,
  each with one ignored and no failures.
- The [Ubuntu](https://github.com/nahharris/vibra/actions/runs/52106435962/job/161119278586)
  and [Windows](https://github.com/nahharris/vibra/actions/runs/52106435962/job/161119278338)
  corpora each passed all 1,929 cases. Each executor matched all 527
  execution cases with zero pending, unavailable or failed. The macOS
  job passed its corpus and baseline checks. No inventory changed.
- The [lint job](https://github.com/nahharris/vibra/actions/runs/52106435962/job/161119278519)
  verified 114 step briefs and blockers. No local tests ran.

The full workspace suite in that PR run was Linux-only. The completing
workflow also selects the 15 portable identity tests, nine entry evidence
integration tests and three library claim tests on Windows and macOS.
It records both `pair::` tests with the image version. The offline
two-checkout comparisons belong to 04–06.

### Final verification

[All 13 checks](https://github.com/nahharris/vibra/actions/runs/52110909589)
passed on `3dbf85d94`, merged as `dc8b9d31a`. Both pair tests passed on
[Ubuntu 20261214.36.1](https://github.com/nahharris/vibra/actions/runs/52110909589/job/161133459985),
[Windows 20261213.340.1](https://github.com/nahharris/vibra/actions/runs/52110909589/job/161133459941)
and [macOS 20261215.0569.1](https://github.com/nahharris/vibra/actions/runs/52110909589/job/161133459652).
Windows and macOS each passed all three focused unit and 24 integration
tests. All three programs again exited 7.

Across these CI runs the Windows and macOS object and archive digests
matched, but the executable and manifest digests changed. The second
Windows executable had SHA-256
`93c87368f373c0abef8b93c023e81cb8faa232f7f70f5d392c85bac7069d289a`
and the second macOS executable
`b90db17c4c15c1d15d308e8e3fd30a84d09307fea3b9dcf68111bba3be778780`.
Investigate the link outputs in [04](../steps/04.md) and
[06](../steps/06.md). These were separate CI revisions, so they do
not establish reproducibility on any platform.
