# M3 step 10 · Release identity and installed commands

## Independent calculation

The compiler, JSON envelope and `@toolchain.v2` record identify release
`0.0.3`. A CI tag suffix identifies the build attempt. It does not
participate in program identity. The standard library still identifies
its own declarations as `std` version `0.0.2`. The registry remains 2.0.

The inputs are the exact files of [the three public fixtures](02-public-build.md#calculation)
and the literal [workspace fixture](../../../../../crates/vibra-workspace/tests/it/build_identity.rs).
Use the [chapter 05 framing](../../../../spec/05-tooling.md#snapshot-claim-and-witness-identity)
and the [chapter 04 preimage](../../../../spec/04-programs-and-packages.md#portable-inputs)
with only the release field of the toolchain record changed.
The declaration seeds use the library version. These expected digests
were calculated directly from the inputs with Python's hashlib, without
invoking the compiler or taking values from a run.

| Input | Revision | Semantic identity |
| --- | --- | --- |
| `V2-TOOL-build-default` | `sha256:f7cad10c9fad51cf7417c9fbafaaa15579a1271ca5fdb42a11794918af5b885c` | `sha256:ada6bd453d591a121d83f2588d5348fb56ec71fb8eeccbd4f89c6d1fe3dae8e1` |
| `V2-TOOL-build-selected` | `sha256:544b3285530d92ca322719bbc7f57f9bd146c67e93f459c1b6337b21ebafb56b` | `sha256:1129c074320559204e70ce450c8f5b2215f83dec84dfa1a4b6cdb303a7ace132` |
| `V2-TOOL-build-second` | `sha256:544b3285530d92ca322719bbc7f57f9bd146c67e93f459c1b6337b21ebafb56b` | `sha256:dc9ec755ca4a27b057925f8ba4f845f2c7eff74e20a8116835d9945d6c2f6044` |
| Workspace test `atk_build_identity_platform_independent` | `sha256:fd8f6cf7c5cf5492ecdeb1b42338926ff4926fd0520ce3ba9eb034fad19b9a43` | `sha256:6c8f77c58dd7dd453f6c2af470dd9f639c1abdeb58f994e7a96028220ce063f0` |

The compact toolchain record now hashes to `sha256:8d451557a4ef96e7a489e5c734b92b04c3d68c5845f3fbf5b1e0ebddf62dbb05`.
The seeded and repaired gate projects pin the same approval, with
the toolchain digest replaced and every other byte preserved. Expect
`sha256:e9b7f0bd79174188247ee83c02bcd7d6fc11a63ae83936f7a2b3a691fae6f84e` for that file, before and after repair. Only this row
changes in the Windows installation exercise's expected listings.
Preserve the historical observations and their original pins.

For the corpus, change the toolchain field only where it named the
previous record. Keep deliberately stale digests. Recalculate affected
approval identities from the exact input files. Use
`conformance/tools/revisions.ps1 -Write` to update the workspace
revision fields from input bytes. Keep all expected program values,
events, error codes and test outcomes fixed.

## Required observations

- Reject a package with the wrong release tag before assembling it.
  Install the candidate successfully with its correct tag.
- On each target the installed help must report `0.0.3`. Compare all
  24 command lines with the specification, the supported flags with
  human help, the operations and profiles with the manual, and the full
  capabilities including schema IDs with `reference commands`.
- In a new copy of hello, check, preview formatting, run both tests and
  select one by name. Require exit 4 for `project inspect`.
- Check the plugin example, run its six tests and build it with the
  installed CLI. The native program and interpreter must give the same
  output for the sample text. Refuse an out-of-policy file.
- Repeat both suites, both clean checkout comparisons for each host and
  the Windows installation exercise with the new identities. Earlier
  runs remain evidence for their original builds only.

## Initial package checks

The [first Linux job](https://github.com/nahharris/vibra/actions/runs/52194201243/job/161400719723)
verified all 24 commands, then treated the human success notice on
stderr as failure. Use the JSON command verdict and payload for the
example checks. Require the formatter preview to leave the input unchanged.

The [Windows job](https://github.com/nahharris/vibra/actions/runs/52195015600/job/161403458035)
and [Linux job on the next step](https://github.com/nahharris/vibra/actions/runs/52195064747/job/161403623273)
then passed the hello check, preview and test selections. Both rejected
the package name at bytes `[42, 54)` of the plugin's project file with
`@data.invalidValue`. The directory is `word-stats`. Its package name
must be an identifier, so the corrected project uses `wordStats`.

The [Linux workspace suite](https://github.com/nahharris/vibra/actions/runs/52195987600/job/161406584353)
found two assertions sharing the earlier release's hello revision.
`conformance/tools/revisions.ps1 -Tree examples/hello` independently
framed the unchanged project with the new toolchain and produced
`sha256:a92917632d54bde8ddcff872c35f38eabdc3d2aa252ea9bfde140abff0da40ae`.
Both assertions use that value. The approval checks remain unchanged.

## Verification

On `ef6b69a89`, the [Linux workspace suite](https://github.com/nahharris/vibra/actions/runs/52197882242/job/161412682853)
passed with the recalculated revision. The [Linux installation](https://github.com/nahharris/vibra/actions/runs/52197882242/job/161412681853)
and [Windows installation](https://github.com/nahharris/vibra/actions/runs/52197882242/job/161412682273)
rejected the wrong release tag and verified all 24 commands, both examples
and the archive controls. Both pairs reproduced offline. The
[repair](https://github.com/nahharris/vibra/actions/runs/52197882242/job/161648696755)
matched the 57,389-byte manifest. The [independent observer](https://github.com/nahharris/vibra/actions/runs/52197882242/job/161648699372)
verified executable `b54430b0a2bee30004eb40293426640de45904f9497d4ba36ea19286a6d25eee`
and the four exits 0, 0, 2 and 1003.

GitHub cancelled the [first macOS job](https://github.com/nahharris/vibra/actions/runs/52197882242/job/161412682160)
and [its retry](https://github.com/nahharris/vibra/actions/runs/52197882242/job/161648691383)
before assigning a runner. On December 28 the owner deferred macOS for
integration while the runners were busy. The [actual macOS observation](https://github.com/nahharris/vibra/actions/runs/52203694638/job/161431186392)
below comes from step 11, with step 10 included. It covers the version
refusal, both examples, the installed inventory and the signed comparison.

| Host | Revision | Scheduled Rust passed / failed / ignored | Corpus |
| --- | --- | --- | --- |
| Linux | `ef6b69a89` | 4,476 / 0 / 6 | [1,940 passed](https://github.com/nahharris/vibra/actions/runs/52197882242/job/161412682384) |
| Windows | `ef6b69a89` | 2,974 / 0 / 2 | [1,940 passed](https://github.com/nahharris/vibra/actions/runs/52197882242/job/161412682053) |
| macOS | `7a49c5b58` | 3,001 / 0 / 2 | [1,940 passed](https://github.com/nahharris/vibra/actions/runs/52203694638/job/161431186392) |

Windows and macOS omit three full crate suites in ordinary PR checks.
The candidate sweep includes them. The [inventory comparison](11-inventory.md)
accounts for the changed fields and unchanged v0.0.1 evidence.
