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
