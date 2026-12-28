# M3 step 06 · macOS offline builds

Apply the [registered two-checkout procedure](https://github.com/nahharris/vibra/blob/208945fb443dd30228d7662b23f6b80b8260cb16/docs/roadmap/v0.0.3/m3/evidence/04-reproduction.md) to
`aarch64-apple-darwin`. The [M2 observations](../../m2/evidence/03-macos-process.md#the-executable)
establish a baseline for the SDK, deployment target, load commands
and signature. They compared repeated links at one path. This trial
changes the checkout, installation, generation and temporary paths.

## Exact output boundary

Use the [chapter 04 comparison rule](../../../../spec/04-programs-and-packages.md#assembly-and-comparison).
The raw linker output already includes its ad hoc signature. Compare
it in full before any later signing. No step removes, edits or replaces
the signature. The distributed executable for this trial is that same
file copied to an empty directory. Verify its signature, SHA-256, exit
code and streams after relocation.

## Controls

1. In the host test job run `bash .github/scripts/check-substitutions.sh`.
   Require `profile::scripts::a_different_macos_sdk_is_refused_with_the_original_driver_and_pins`.
   Select the installed profile, find another installed SDK under Xcode
   or Command Line Tools, read its version with `plutil` and change only
   the SDK path. Require the exact expected and found SDK versions and
   `@tool.incompatibleToolchain`. Restore the path and require the original
   selection. Having no different SDK is missing evidence.
2. In the same hosted job run
   `bash .github/scripts/check-reproduction.sh target/debug`. Repeat with
   `dist/installed` in step 07. A child of the restricted process must
   observe an explicit permission denial when opening a local listener.
   In each manifest check SDK 26.5, Apple Clang 21.0.0
   (`clang-2100.1.1.101`) and linker `ld-1267`. Require the options
   `-arch arm64 -mmacosx-version-min=11.0`, the object, the pinned
   system archive and `-liconv -lc -lm` in that order.
3. Require `otool -hv` to identify a 64-bit ARM executable. With
   `otool -l` record the UUID, `LC_BUILD_VERSION`, library paths in load
   order and `LC_CODE_SIGNATURE`. Check the minimum OS is 11.0, SDK is
   26.5, all libraries come from system locations and there is no
   `LC_RPATH`. Compare the two UUIDs and the exact command fields.
4. Run `codesign --verify --strict` on both outputs. Record the
   identifier, CDHash and the ad hoc and linker-signed flags using
   `codesign -d --verbose=4`. Hash the byte ranges for every file-backed
   segment and section and the signature. If the comparison fails,
   locate changed bytes within these ranges. A different signature
   can also be a consequence of changed code or metadata elsewhere.
5. Require identical raw images and manifests, identical canonical
   responses after selecting the manifest field, verified selections,
   two standalone exits of 7 with empty streams and reproduction of
   the original files after archive refusal and repair.

Record the run, revision, image, tools, input hashes, measurements and
failures here. The public build fixture leaves the inventory unchanged.

## First hosted comparison

The [macOS job on `37c6a680c`](https://github.com/nahharris/vibra/actions/runs/52176645756/job/161344244568)
tested merge `40bbb2f9d` on `macos26 20261215.0569.1`. Two controls
failed. The substitution failed both in the host suite and in isolation.
The selected SDK was 26.5 under Xcode 26.6. The alternate was the
unversioned `MacOSX.sdk` directory of Xcode 26.0.1. Its version was
readable with `plutil`, but the driver returned `@tool.missingLinkTool`
before comparing versions. Read the version of the selected root from
its own `SDKSettings.plist`. Cross-check the default SDK separately
against the version that `xcrun` reports. Keep the exact refusal and
restoration requirements above.

The sandbox denied a listener. Both builds used object SHA-256
`00d7bba5cbde733cc6afc7d550d821dec04b6fb7b6bc4e229f902b138b5bede8`
and archive SHA-256
`c56d8259ffbf8d0e1e2a392d7f442344adcfd12121e1b2dd342b86eb6099ca39`.
The [original pairs](https://github.com/nahharris/vibra/actions/runs/52176645756/artifacts/18003818526)
had identical `__TEXT,__text` bytes but their lengths differed by 160
bytes (8,135,960 and 8,136,120). The first difference was at `0x6c0`.
The `__LINKEDIT` string tables named archive members under different
temporary roots, including each build's random staging name. The
signature offsets were `0x7b2e40` and `0x7b2ee0`. Both signatures
verified but the UUIDs and CDHashes differed. The only differences
in the 27,335-byte manifests were the output and artifact digests.
The comparison stopped before relocation or repair.

For the retry add `-Wl,-S` after the minimum OS option in the driver
arguments and manifest. Suppress the linker's debug map when producing
the executable. Reject any remaining staged archive member path in the
raw file. Keep the source origin table, UUID, entire signature and all
existing byte comparisons.

## Signed comparison after the linker change

The [macOS retry](https://github.com/nahharris/vibra/actions/runs/52183127904/job/161365135186)
ran on `macos26 20261215.0569.1` with Xcode 26.6. GitHub's test merge
`43d4e4975`, head `9a95a1b1a` and the final merge into M3 `4eed40ceb`
all have tree `0e06d3b34a56bdbd612f0ff72040b5f4401c0602`.
Changing the SDK to 26.0 under Xcode 26.0.1 gave the required
`@tool.incompatibleToolchain`. Restoring the original path selected 26.5.

The sandbox denied the local listener with errno 1. Checkouts with
path lengths 49 and 82 selected different generation names. Both current
records verified. Each of the following digests matched across builds.

| Input or output | SHA-256 |
| --- | --- |
| CLI | `f55d1304d29b0e353b64a37b3e56759adc8de426cdfb6fcef8e6f5488db63bb5` |
| Object | `00d7bba5cbde733cc6afc7d550d821dec04b6fb7b6bc4e229f902b138b5bede8` |
| System archive | `c56d8259ffbf8d0e1e2a392d7f442344adcfd12121e1b2dd342b86eb6099ca39` |
| Executable (7,999,128 bytes) | `db726c140bca8690b6b4a2c26e15edc90488cadf8128aee09cfe552ed8ae8273` |
| Manifest (27,344 bytes) | `50e3bf40a1f2abb70fc2898e26a5b2ba5e3c6232309c5dde5dda3261bcfd8c54` |
| Signature at `[0x791be0, 0x7a0e98)` | `272bdb7f5200d2afcad3c529548af7f4260c6efe10f82006e20087874c044b04` |

Both ARM64 files had UUID `ACB80931-4C34-388E-86B8-D076790A09C7`,
minimum OS 11.0 and SDK 26.5. They loaded `/usr/lib/libiconv.2.dylib`
then `/usr/lib/libSystem.B.dylib` with no runtime search path. No staged
archive path remained. The signatures verified with identifier `program`,
flags `0x20002` (ad hoc, linker signed) and CDHash
`8d743de4b19cd50ebeeb13f640580e1060a36ff9`. The two raw files matched
in full. Both relocated programs verified and exited 7 with empty streams.
The changed archive yielded `@tool.incompatibleArtifact` and no output.
Restoring the archive reproduced both original files.

The macOS workspace selection passed 2,996 tests in 40 binaries, with
zero failures and two ignored. It excludes the full CLI, workspace engine
and types suites. The corpus passed 1,940 cases including 11 builds.
All three executors matched 527 cases each. The stepper and native process
each yielded in 472 at quota one. [Windows](https://github.com/nahharris/vibra/actions/runs/52183127904/job/161365135504)
and [Linux](https://github.com/nahharris/vibra/actions/runs/52183127904/job/161365135460)
again reproduced their pairs. All [13 checks](https://github.com/nahharris/vibra/actions/runs/52183127904)
passed before the merge.
