# M3 step 03 · Identity and admission controls

These are expectations for [step 03](../steps/03.md). They claim no run.
Use the [X3-23 names](../../../nexus/plan-v0.0.3.md#x3-23--vibra-build-and-the-manifest)
so the hosted logs identify each comparison. Leave the 527 execution
cases unchanged. These controls examine the compiler and installed pairs.

## What to measure

For every valid pair read the file as typed VIBON, lay it out again and
compare every byte. Compare the canonical form with the CLI response.
Reconstruct the portable fields in chapter 04 order, omit the triple
and hash the compact record with the `vibraSemanticIdentityV2` tag and
zero byte. Compare with the workspace record and both reported semantic
identities. Independently hash the complete executable and compare it
with the output digest, artifact identity and response. Retain the raw
bytes for comparisons. A different hash alone does not explain the change.

Read the object through the [descriptor reader](../../../../../crates/vibra-build/tests/it/image.rs).
Compare the actual ABI, triple, CPU baseline, calling convention, launch
record, origins and their digests with the platform fields. Rebuild the
registry record from the descriptor version and ordered host symbols.
Check the launch record's bindings and
admission ceiling against the project. The manifest contains data only.
Run a verified, relocated copy without a sidecar and repeat with a foreign
sidecar. Require identical process observations. Independently require
distribution verification to reject the mismatched pair.

| Test | Single change from a fresh baseline | Required evidence |
| --- | --- | --- |
| `a_source_change_moves_the_semantic_identity_and_the_artifact_hash` | Change the selected entry's return value from 0 to 7 | Both identities and the contributing source digest change. The independently verified copies exit 0 and 7 with empty streams. |
| `a_policy_change_is_visible_separately_from_both` | In the [fixed project](../../../../../conformance/cases/RUNTIME/V2-RUNTIME-slice-reads-twice/tree/project.vibon) change the file rule suffix from `.txt` to `.log` only | Recompute the policy and recipe hashes. The `@notes` binding and the entry's claim change. Preserve the other bindings and claims, the ordered paths, seeds, witnesses and source hashes. Revision and semantic identity move. Check the changed launch requirements and the exits 0 and 3. Measure the artifact from actual bytes. |
| `adding_only_the_approval_changes_the_revision_and_semantic_identity` | Add only the canonical `approvals/app.vibon` for the one-binary project | The approval appears as `@current` with the SHA-256 of its exact file bytes. Revision and semantic identity change. The contributing sources, declaration evidence and bindings stay fixed. Only the revision changes within the launch record. Both programs exit 0 with empty streams. |
| `an_abi_bump_moves_only_the_artifact_identity` | Use `with_the_next_abi` on a copy of the object before a controlled link | The portable record stays fixed. Check the descriptor before linking, the object and output digests after linking, and rejection by the original runtime before startup. Never install this control. |
| `a_linker_flag_change_moves_only_the_artifact_identity` | Relink one unchanged object and system archive with one effective option | Preserve the complete portable record and entry evidence. Verify the actual option in provenance and locate its byte effect in the linked image. The executable and its digest must change. |
| Inert linker option | Change only a diagnostic option on the same controlled link | Record the new option. Require identical executable bytes and artifact digest even when platform provenance changes. Repeat the unchanged link first to detect unrelated linker variation. |

Repeat the unmodified ABI link at the same path before changing the
descriptor. Record byte stability and require it on Linux. Relink the
original after refusal and require exit 0 and a digest distinct from
the refused executable. Compare the restored bytes with the baseline
and require exact agreement on Linux. On Windows and macOS
[02 observed variation](02-public-build.md) across repeated builds.
Record both artifact hashes but attribute a source edit through the
changed object and exits 0 and 7, and the ABI change through the exact
version mismatch, runtime refusal and successful restoration.

Use a deterministic host for the two isolated link experiments. A changed
timestamp, path or signing identifier on a repeat link prevents attributing
that delta to the flag. Steps 04–06 independently require reproducibility
on each host. Do not normalize either file to compare it.

For every controlled link, reconstruct the ordered options and inputs
from the command that ran. Verify the object and archive paths and
hashes. Omit the output pathname, SDK path and library search directories
from the record. Require every library argument in order, including any
driver-specific spelling. Never reconstruct the command from the manifest.

## Evidence closure

For each project, reconstruct the workspace revision from the bytes
on disk and the recorded toolchain. Frame the fixed list of project,
dependency, approval, source and toolchain records in chapter 05 order. Separately
hash the contributing modules and compare the entire ordered source list.
The unimported module must enter the revision and the package hash
while remaining absent from the contributing sources.

Extend the [existing evidence fixtures](../../../../../crates/vibra-workspace/tests/it/build_evidence.rs)
to the decoded pair. Keep the recursive fixture out of the launch checks.
Require the two installed probes
`a_recursive_group_and_resolved_choice_are_in_the_pair` and
`a_dependency_edit_reaches_the_entry_witness`. Decode the launch record
and origin table from the emitted object. Compare the entry shape, ceiling
and canonical recipes with the checked target, excluding source spans
from recipes. Require the encoded records to round-trip byte for byte.

1. Follow the entry to `ping` and `pong`. Require distinct claims and
   exactly one shared witness across those two declarations. Follow a
   resolved choice through the bound on `show` to the `Display` implementation.
   Check the implementation block's witness and absence of a block claim.
   Change only the implementation's return string. Require the block,
   caller and entry witnesses to change, both recursive rows to remain
   identical, and all ordered paths, seeds and claims to stay fixed.
2. Change one unused function body in the contributing module. Require a
   new source digest, revision and semantic identity, identical declaration
   evidence and no row for that function. A comment edit is a separate trial.
3. Change the reached dependency body alone. Require its changed source
   digest and witness and examine the dependent entry separately. Keep the
   unused declaration outside the closure in both trials. Run both
   linked programs and require exits 0 and 7 with empty streams.
4. Change only an unimported dependency module. Require its package
   content hash, workspace revision and semantic identity to change.
   The selected sources and entry evidence must stay identical. Recompute
   the package content hash from the marker and all three module files
   for each trial, including the module absent from the source list.
   Run the unimported edit and require the baseline exit 0 and empty streams.
5. Publish the same staged bytes to another generation. Check that paths
   differ and both files are identical. This isolates naming from linking.

## Negative controls

- Swap the manifests of the 0 and 7 builds. Reject both pairings. Change
  one executable byte in memory and fail digest verification. Never execute
  the modified bytes.
- Substitute another valid object's different origin table while keeping
  the recipient's origin digest. Require `Refusal::Origins` naming the
  retained digest and the digest computed from the donor bytes. Restore
  the original table alone and require admission again. The separate
  ABI control must report `Refusal::Abi` with the incremented version
  and the runtime's actual version, before reading the other fields.
- Check the installed system archive against the independently hashed
  package input. Compare compiler, SDK and linker versions with the host
  tools' own reports collected outside discovery. A copy of the discovery
  result or the profile table cannot serve as the independent observation.
  Change just the required linker version in a copy of the pins. Require
  discovery to reject the exact mismatch, then accept the restored pin.
  Reopen and verify the original files unchanged. This trial measures
  eligibility for a new build independently of the existing pair's digests.
  [`pair::pinned_pair`](../../../../../crates/vibra-build/tests/it/pair.rs)
  substitutes a same-target harness archive with its own matching digest,
  requires refusal before link (`wrong-profile`), then restores and builds.
- Require the hosted conformance logs to show both
  `the_cli_does_not_depend_on_codegen_for_run_or_test` and
  `interpreter_commands_cannot_select_the_build_driver`. In the CLI logs
  require `only_build_requests_the_native_service` and
  `standalone_interpreter_commands_need_no_installed_toolchain`. The latter
  runs `run`, `test` and `eval` with a lone CLI and an empty search path.
  Absolute tool paths may still exist on a runner. The dispatcher and
  dependency checks independently guard against a native call.
- On the GitHub-hosted Linux CLI job run `python3 -I -B .github/scripts/no-linker.py`.
  Give the CLI a fresh root containing only its ELF loader, shared
  libraries, the CLI itself and the project. Drop privilege before
  invocation. Prove the absence of a link driver first. Require
  `build` to exit 3 with only `@tool.missingLinkTool` and four null
  output fields. With that same root and revision require `run` to
  return 0, one test to pass and `eval` to produce I32 42. No command
  may create a build directory.
- Inspect the installed JSON help. Require exactly one `mcp` row with
  no advertised operations and only `build` advertising `workspaceBuild`.
  [Chapter 05](../../../../spec/05-tooling.md#mcp-server) lists no build
  method. The server itself is outside this release.

## Hosted observations

Run `bash .github/scripts/check-identity.sh` after the two archive
builds. Require the test name and the child installation's report on
each host. The two linker options run on Linux x86-64. Preserve the
independent version lines for comparison with the package and manifest.

| Host | SDK observation | Compiler and linker observation |
| --- | --- | --- |
| Windows | Developer shell's SDK, with the x64 UCRT and kernel32 libraries present | Verify the selected x64 compiler and linker belong to the reported MSVC toolset. The pins name the toolset versions. |
| Linux | C library version from `ldd --version` | Ask `cc` and `ld` separately. Do not use the driver's forwarded linker query. |
| macOS | Read the selected SDK's `Version` from `SDKSettings.plist` | Ask the selected developer tools for the Clang and ld banners using `xcrun`. |

Record the tested revision, runner image, exact commands, selected test
counts, field deltas, process endings and job links for each applicable
host. Keep failed controls and any unobserved comparison explicit.

### First isolation attempt

At `98b8d11f0` the [Linux CLI job](https://github.com/nahharris/vibra/actions/runs/52160958975/job/161293533452)
passed 426 CLI and 99 schema integration tests. The isolated process
never started. The runner lacked `/usr/sbin/chroot`. The revised
probe uses system Python's `os.chroot`, changes directory to the new
root, clears supplementary groups and checks the real, effective and
saved user and group IDs before replacing itself with the CLI. The
expected commands, diagnostics, revision and results are unchanged.
