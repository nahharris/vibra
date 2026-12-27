# M3 step 07 · Package and installer checks

Use each target's pinned runner image and the release profile. Build the
system archive separately with the bridge's default features. The
[assembler](../../../../../crates/vibra-build/package_archive.py) writes
the pin for that archive once. The executable embeds both the
[standard library](../../../../../crates/vibra-types/src/stdlib.rs)
and its own [profile](../../../../../crates/vibra-build/src/profile.rs).
Keep the toolchain directory beside the CLI when distributing.

Repeat the [offline builds](04-reproduction.md) with a fresh installation
of the just-verified bundle on every host. Use the CLI and runtime under
`dist/installed`. Compare both files with their extracted counterparts
before starting, then log their digests alongside the comparison. An
earlier run with a development profile cannot qualify the release bundle.

The [tag workflow](../../../../../.github/workflows/release.yml) uses
the same package builder, installation checks and offline comparison
on the three pinned images. Each job transfers its archive, checksum
and source revision separately from its installation. Before creating
or updating the release, require all three revisions to match the tag
and each checksum to agree with the exact archive and filename. Publish
only those bundles, their checksums and the license. Exercise package
creation in PR checks without publishing a release. If the comparison
fails in either workflow, preserve only the raw output pairs as a separate
diagnostic artifact for seven days. The release job downloads only
`bundle-*` artifacts, so a failed attempt's diagnostic files cannot
enter a release on retry.

The package helper `vibra-install` belongs to the extracted bundle.
It never changes the command grammar, registers a system path, contacts
a server or installs an external SDK. Run it without elevation.
Check the package checksum before unpacking and use a private destination
under an existing directory. A failed copy can leave a partial directory.
Never execute its contents or use it as an update destination.

| Check | Expected observation |
| --- | --- |
| `vibra-install --requirements` | Exact SDK, compiler and linker requirements from the compiled profile. No discovery or writes. |
| Windows with the discovery location for VS Installer absent | Requirements still work. Installation names the missing MSVC linker and creates nothing. |
| Restore discovery only | The same package installs into a fresh directory, including one with spaces in its name. |
| Change only the target triple in the package pin | Require the prerequisites on stdout, a pin mismatch and no destination. Restore the pin and verify a fresh installation byte for byte. |
| Change one archive byte but leave the packaged pin unchanged | Refuse before creating the destination. Restore only the byte and retry. |
| Repeat into the existing directory with a sentinel | Nonzero exit, every file preserved. |
| Verify installed contents | CLI, license, archive and pin equal the package members. Both installations show the build syntax. In JSON help only the supported build row lists `workspaceBuild`, with profile `nativeV1`. |

Compare the entire prerequisite text with a separate table in the
package check, using [step 12's observed versions](12-pinned-pair.md#final-verification).
The archived text and the installer's output must both agree with that
table, including the host triple and the SDK, compiler and linker lines.

The conformance audit must identify exactly two ambient readers in
`vibra-build/src`, the existing library module `system.rs` and the
installer module `bin/vibra-install/system.rs`. A negative fixture
places the same reads in the installer entry point and an unrelated
`other/system.rs`. The audit must report both extra readers.

Use the [repair and process expectations](07-runtime.md) for the
independent Windows jobs. Only the packaging host gets a checkout.
The installer and repaired build run without Rust. The distribution
job gets the standalone executable, expected digest and separate
observer. Record image and prerequisite versions, package checksum,
CLI, archive, executable and manifest digests, command statuses and
individual observations. Retain the job logs and report missing runs.

## Transfer between Windows jobs

1. On the packaging host, verify the 13 tracked files of each project
   against the registered before and after listings. Account for the
   two empty locks that the trial provisions. Transfer only the seeded
   tree, listings, quoted operand from turn 7 and the PowerShell helpers
   to the repair job. Keep the pristine project and transcript out of
   that job. Transfer the release archive and checksum separately.
2. Use two fresh GitHub-hosted Windows images without a checkout or
   restored build cache. Record the image and PowerShell versions. If
   rustup is present, uninstall the disposable runner account's Rust
   tools and allow up to 15 seconds for the manager to remove itself.
   Before creating an account, remove the Default profile's Cargo binary
   and rustup toolchain directories on the disposable VM. Refuse redirected
   paths. Leave every other account unchanged.
   Reject remaining files in Cargo binary or rustup toolchain directories
   of local profiles, including Default. Check the original search path
   for Cargo, rustc, rustup and Vibra. A restricted
   child search path alone cannot establish a clean installation.
3. Verify the archive checksum before extraction. As a standard user
   under the outbound block from [04](04-reproduction.md), inspect
   requirements with the Visual Studio locator missing. Try installation
   in that same state. Restore the locator, install to the original
   destination and compare each installed file with its bundle member.
   Require the supported build line in help before beginning the repair.
4. Keep the repair envelopes and selected manifest together as evidence.
   Pass the expected digest as a job output, the lone program as one
   artifact and the observer as another. The distribution job receives
   neither the installer nor the repair data. Verify the digest before
   launching the executable and again after the last process exits.

## First package results

The [Windows](https://github.com/nahharris/vibra/actions/runs/52176690089/job/161344408638)
and [Linux](https://github.com/nahharris/vibra/actions/runs/52176690089/job/161344409102)
jobs tested `231686598` at merge `c4fec5ca2` on `win25-vs2026 20261213.340.1`
and `ubuntu26 20261214.36.1`. Both checked the prerequisite text, refused
the changed pin and archive with exit 1, installed after each restoration
with exit 0 and refused to overwrite the destination with exit 1.
Text and JSON help each exited 0 from both installations.

| SHA-256 | Windows x64 | Linux x86-64 |
| --- | --- | --- |
| Bundle | `69c92aa65fabd2b64eaa0e32914d783aa4412392acf366005f938d375276e79f` | `0cd45240dcb4ae42ca568bcd5c05ba96907d7b2c158a4e4f089be8308361f40a` |
| Installed CLI | `9b2c4f237a923951ae5570a7cdc3dd1aa077f38fc0cd954aca0df1f10cd5b0b0` | `6582470079941ac04496d4e9984e45235668e814d00aa1dc862396c56ce056f0` |
| Object | `9939f1d8c60418939401e3588e3f50d4f749d2ec5fa1d4a235502cd3c6788a83` | `744cfb9f3a61b5de2ff4a71906e6d4a36cd57e8de70036c2747b0f57ae006c3b` |
| System archive | `89fb2845c29cd69c81e466890e48dfd4c0d2f47812ea8029be4064182f3feb2d` | `e204a8ae2b508ad32369c53e55afafd6a78c7b848feab1d0665350ee19f40c67` |
| Executable | `06112c486d3d1142d26172da1ea25968abd1bc35e7a5d987cb4bd37babc9e399` | `e37605c6c7ae9023d7b665500a74c73990a93b2641745b2fe4d3135c936f964a` |
| Manifest | `a1c5bcfcc3630b2d50371ed0275feda86fcca097ee4f581e7576cbb08c8f05b5` | `7501632dcc1f06392746e87172b0394546739bef3cc30ea60a4b81693fa4cc80` |

Each host produced identical files in two clean offline builds. The
Windows executable and manifest measured 1,512,448 and 27,474 bytes.
The Linux pair measured 10,437,696 and 27,471 bytes. All four relocated
copies exited 7 with empty streams. Both hosts refused the damaged
archive with `@tool.incompatibleArtifact` and no output. Restoring the
archive reproduced the original files.

The [macOS job](https://github.com/nahharris/vibra/actions/runs/52176690089/job/161344409246)
stopped before packaging. It repeated the [step 06 failures](06-macos.md#first-hosted-comparison)
in SDK classification and image metadata. Repeat the package trial
with the SDK lookup and debug map changes from `9a95a1b1a`.

The [first clean Windows job](https://github.com/nahharris/vibra/actions/runs/52176690089/job/161369824471)
used PowerShell 7.6.11 on the same Windows image. The runner's own
Rust installation was removed, but `C:\Users\Default\.cargo\bin\rustc.exe`
remained in the profile template. The inventory check stopped the job
before extraction, so no repair or standalone execution took place.
Repeat on fresh VMs with the template cleanup above and the same checks
of all profiles and the original search path.
