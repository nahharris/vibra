# M3 step 03 · Identity and admission controls

The [step 03](../steps/03.md) controls examine the compiler and installed
pairs. [Commit `44b7c75f3`](https://github.com/nahharris/vibra/blob/44b7c75f3a12782815b8c6d60bf8cf0cee1d61fc/docs/roadmap/v0.0.3/m3/evidence/03-identity.md)
registered the expectations before measurement. The [hosted observations](#hosted-observations)
use the [X3-23 names](../../../nexus/plan-v0.0.3.md#x3-23--vibra-build-and-the-manifest).
The 527 execution cases are unchanged.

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

The [workflow](https://github.com/nahharris/vibra/blob/05c927c291c5fdf9b8621d7bfa575ad180e70bc5/.github/workflows/ci.yml)
ran on [#509](https://github.com/nahharris/vibra/pull/509) from base
`7259c882e` on `v0.0.3/m3`. After building both archive profiles,
each host ran `cargo test --locked --offline -p vibra-build --all-features
--test it -- pair:: --show-output` and the
[identity script](../../../../../.github/scripts/check-identity.sh).
The latter selects `identity::` with the same arguments and requires a
verification line from every child process. The inventory still contains
411 supported capabilities on each host and 527 matches per executor,
with no gaps or pending rows.

### First isolation attempt

At `98b8d11f0` the [Linux CLI job](https://github.com/nahharris/vibra/actions/runs/52160958975/job/161293533452)
passed 426 CLI and 99 schema integration tests. The isolated process
never started. The runner lacked `/usr/sbin/chroot`. The revised
probe uses system Python's `os.chroot`, changes directory to the new
root, clears supplementary groups and checks the real, effective and
saved user and group IDs before replacing itself with the CLI. The
expected commands, diagnostics, revision and results are unchanged.

### Linux x86-64

The [host job](https://github.com/nahharris/vibra/actions/runs/52161619468/job/161295752041)
ran `bash .github/scripts/check-identity.sh` at `05c927c29` on
`ubuntu26 20261214.36.1`. All eight tests passed. The independent
reports gave glibc 2.43, `cc (Ubuntu 15.2.0-16ubuntu1) 15.2.0` and
`GNU ld (GNU Binutils for Ubuntu) 2.46`. Discovery refused the changed
linker pin and accepted the restored one. The separate `pair::pinned_pair`
test passed with the harness substitution.

The control linked the original object twice, then changed one option
at a time. The bytes matched the producer's executable, the repeat
and the link with `-Wl,--fatal-warnings`. Selecting build ID
`11223344556677889900aabbccddeeff10203040` changed the ELF note and
the executable digest. Neither option changed the portable identity.

| Observation | SHA-256 |
| --- | --- |
| Portable identity | `af3553428cc18f7e482ef86b3320b1799e406a033ac238bf2468ad867cb82897` |
| Object | `69b9556ad5e49312be816bb9e925834188a695daea6d6cf267ed7ba42dce6ef8` |
| System archive | `6fabf11d798fe34142704d4142989060b441e22d8f201691dc17cafcf28c873a` |
| Baseline, repeat and diagnostic flag | `80612b5ca52b79f3b62baa42fab8f36174dcd0d76caf1e96fe15f03d9e46f88f` |
| Explicit ELF build ID | `6c1c388fbc2d0e63c8ed505412ea443f6d680d16313b6307d50e30810cce8e60` |

Runtime ABI 28 refused ABI 29 with status 104. Restoring the object
restored the original bytes and exit 0. The policy change moved the
entry claim and the notes binding and changed exit 0 to 3. Approval
alone changed the revision and semantic identity with both exits 0.
The resolved choice changed the implementation, caller and entry
witnesses. Both recursive rows stayed unchanged. The dependency
baseline, reached edit and unimported edit exited 0, 7 and 0.
The origin substitution, swapped pairs and damaged files were refused.
The 0 and 7 programs retained their exits without a sidecar and with
a foreign one. Publishing one staged pair twice changed only its path.

The [CLI and schema job](https://github.com/nahharris/vibra/actions/runs/52161619468/job/161295751845)
ran `bash .github/scripts/check-build.sh`. All 426 CLI and 99 schema
integration tests passed. In the restricted root on revision
`sha256:3729296b9741bd468009b6f7585ac8133a960fbf5f56d76a8a9d1a24a3bfaad3`,
`build` reported `@tool.missingLinkTool` with exit 3, `run` exited 0,
`test` passed its one test and `eval` returned `42i32`. No output
directory appeared.

### Windows x64

The [host job](https://github.com/nahharris/vibra/actions/runs/52161619468/job/161295751797)
ran `bash .github/scripts/check-identity.sh` at `05c927c29` on
`win25-vs2026 20261213.340.1`. All seven tests passed. The independent
reports gave SDK `10.0.26100.0` and MSVC `14.52.37025` for both compiler
and linker. Discovery refused the altered linker pin, then accepted the
original. The separate `pair::pinned_pair` test passed with system archive
SHA-256 `5ec1780b96546fd787e3f605499a8f4055ea5b087311f026968d0be91d70c108`.

The zero-returning program had the same portable identity as on Linux.
The object digest was `0fed60a1471981ab997c0eb21d31026f22605b051b481215eb27907c8a284476`.
The two initial ABI links matched. ABI 28 refused 29 with status 1004.
Restoring the object restored exit 0 but produced different bytes.
Publishing the same staged pair twice preserved both files. These are
separate observations. [Step 04](https://github.com/nahharris/vibra/blob/5b432c7d9b2c82c8fa11dc14b3514c75298e5163/docs/roadmap/v0.0.3/m3/evidence/04-reproduction.md#windows-baseline)
traces the linker timestamps in a separate experiment. The policy, approval, dependency,
choice, origin, damaged pair and sidecar controls all gave the same
results as on Linux.

### Linux and Windows suites

The [Linux](https://github.com/nahharris/vibra/actions/runs/52161619468/job/161295751889)
and [Windows](https://github.com/nahharris/vibra/actions/runs/52161619468/job/161295751808)
corpus jobs each passed 1,940 cases, including 11 public build cases.
Each executor matched 527 cases with zero pending, unavailable or failed.

The [Linux](https://github.com/nahharris/vibra/actions/runs/52161619468/job/161295751933)
and [Windows](https://github.com/nahharris/vibra/actions/runs/52161619468/job/161295752059)
conformance integration suites passed 378 and 377 tests respectively,
with one ignored on each. The installed inventory check ran and both
architecture checks passed.

### macOS arm64

The [first macOS job](https://github.com/nahharris/vibra/actions/runs/52161619468/job/161295751698)
was cancelled in the queue before any step ran. Only that job was retried.

The [retry](https://github.com/nahharris/vibra/actions/runs/52161619468/job/161310085699)
ran on `macos26 20261215.0569.1`. All seven identity tests passed.
The independent reports gave SDK `26.5`, `Apple clang version 21.0.0
(clang-2100.1.1.101)` and `@(#)PROGRAM:ld PROJECT:ld-1267`. The changed
linker pin was refused and the original accepted. The system archive
SHA-256 was `c56d8259ffbf8d0e1e2a392d7f442344adcfd12121e1b2dd342b86eb6099ca39`.
The separate harness substitution control passed.

The zero-returning program had the same portable identity as on Linux
and Windows. The object SHA-256 was
`ce00c732904e5a92e49ca2f2cc5855133e8db3d7df056cc310996eb875be93b0`.
The unchanged ABI links matched. ABI 28 refused 29 with status 104.
Restoring the original object restored the baseline bytes and exit 0.
The policy, approval, recursive group, resolved choice, dependency,
generation and negative controls agreed with Linux. Both relocated
programs retained their exits with a foreign sidecar and without one.
The repeated links used the same path. Step 06 must compare fresh
builds at different paths with their ad hoc signatures intact.

The conformance integration suite passed 378 tests with one ignored,
including successful inventory and interpreter boundary checks. The
corpus passed all 1,940 cases, including 11 public builds. Interpreter,
stepper and native each matched 527 cases with zero pending, unavailable
or failed. All 13 [checks at `05c927c29`](https://github.com/nahharris/vibra/actions/runs/52161619468)
passed after the retry.
