# v0.0.3 M3: build, distribution, and cutover

**Integrated with macOS qualification pending at merge.** [M2 exited](../m2/exit.md) on all three platforms.
The [standing PR](https://github.com/nahharris/vibra/pull/503) collects
the steps below. [01](steps/01.md) specifies the build contract.
[02](steps/02.md) verifies the [public command](evidence/02-public-build.md)
on all three hosts. [03](steps/03.md) records the
[identity and admission audit](evidence/03-identity.md#hosted-observations).
The [Windows](evidence/04-reproduction.md#integration-with-the-identity-audit),
[Linux](evidence/05-linux.md#hosted-observations) and
[macOS](evidence/06-macos.md#signed-comparison-after-the-linker-change)
builds reproduced both files offline. [07](steps/07.md) repeated the
comparisons from the installed release packages and verified
[clean Windows installation and distribution](evidence/07-runtime.md#clean-install-and-distribution).

## Starting evidence

The [handoff](../handoff.md#resume-design) records the integration base.
Use these distinctions when reviewing the first changes.

| What exists at M2 exit | What M3 must demonstrate |
| --- | --- |
| [527 executable cases](../m2/exit.md#the-inventories) matched per platform. The only open capability row is `command build`. | 02 demonstrates the public command on each host before promoting its cell. The eight [controlled driver cases](../m2/evidence/12-driver-diagnostics.md) stay separate from parity. |
| [Portable identity tests](../../../../crates/vibra-workspace/tests/it/build_identity.rs) cover sources, dependency content, startup symbols and snapshot pairing. | 01 fixes the external record and 12 binds actual emitted bytes to those inputs. |
| [Discovery](../../../../crates/vibra-build/src/tools.rs) can check caller-supplied versions. [Archive inspection](../../../../crates/vibra-build/src/contents.rs) recognizes target and launcher profile. | 12 enforces installed pins, including the archive digest. 04–06 reproduce the pair. 07 delivers the same profiles. |
| [The link pipeline](../../../../crates/vibra-build/src/pipeline.rs) removes an existing output before linking. | 12 links only to private staging. 13 preserves a previously selected pair even if a new link fails. |
| [The CLI inventory](../../../../crates/vibra-cli/src/inventory.rs) recognizes `build` as unavailable. [Architecture tests](../../../../crates/vibra-conformance/tests/it/architecture_boundary.rs) forbid the CLI and workspace from reaching any native crate. | 02 isolates the build dependency, keeps the workspace independent of the backend and proves interpreter commands work without link tools. |

## Scope

The work packages are X3-23 to X3-27 of the
[Nexus plan](../../nexus/plan-v0.0.3.md).

1. **`vibra build`.** `vibra [GLOBAL...] build [TARGET] [--target TRIPLE]`,
   the host triple by default. An unsupported target, a missing link tool,
   and a link failure are structured diagnostics. Lowering and code
   generation acquire nothing: files, tools, and dependencies are found by
   the build driver only.
2. **Inputs and manifest.** The [approved design for `@build.v3`](../contracts.md#c4-build-record-and-publication) requires a specification update to the
   [programs chapter](../../../spec/04-programs-and-packages.md#build-products):
   source and dependency identities; claim, witness, approval, and policy
   identities; registry, driver, and tool versions; target, CPU baseline,
   ABI, link inputs, and archive; and the origin table's identity.
3. **Reproducible builds.** Per target, two clean offline builds in
   different checkout paths produce byte-identical executables and
   manifests, compared before signing. An unknown tool or SDK version is
   rejected.
4. **Clean install.** On a clean Windows machine with no Rust tools: install
   the package, inspect what it requires, build the release program of
   v0.0.2, and run it with its arguments, streams, scoped files, and exit
   code. A linker or SDK the user must install is stated up front.
5. **Cutover.** Native execution becomes a qualified profile of the
   release: the specification, the conformance job, the README, and the
   packaging name interpreter and native conformance on the three targets.
   `run`, `test`, and `eval` still work without a linker. The shipped v0.0.1
   evidence is not touched.
6. **Release audit.** Admission, the bridge, driver authority, memory
   limits, error and exit mapping, schemas, release metadata, and the
   support inventory. Both suites and the tooling regressions on all three
   targets.

## Manifest and admission

- **Separate identities.** The selected binary and workspace revision
  participate in the portable identity. The platform triple and pins
  belong to provenance. Only a change in executable bytes moves the
  artifact digest. Policy and approval identities are independently
  reviewable even though their documents also affect the revision.
- **Admission before the entry.** The descriptor and manifest checks cover
  the ABI, the registry, and the driver, world, and policy requirements. The
  static effect and guard reports stay bound to the exact code, even though
  rows are erased in execution.
- **Nothing live is serialized.** No grant, callable, or plan is written in a
  form that could restore authority.
- **No hash cycle.** Identities are computed in prerequisite order: inputs,
  object, executable, manifest payload, signature. A payload excludes its
  own hash and signature. Signing comes after the reproducibility
  comparison. A change to pinned tooling changes provenance and invalidates
  reuse even if the executable bytes happen to match.

## Exit evidence

- Per platform, the commands and counts, and the complete parity inventory.
- The clean-machine record: the whole workflow of create, repair, test,
  build, distribute, and run, on Windows.
- No failure was removed, and nothing that was not run is reported as
  passed.

The release is complete only with all three targets.

## Not in this milestone

A public native-library ABI, a foreign function interface, a package
registry, a debugger, and service recovery.

## Design decisions and gate map

- **Steps 01, 12, 13, 02 and 03.** The owner split the original 02 so a
  failed link and an interrupted publication have independent tests.
  01 gives both steps the same canonical pair and refusal vectors. 12
  produces a pair from a checked target. 13 can exercise replacement and
  recovery using the fixed pairs from 01 without a linker. 02 needs both
  to report success through the real CLI. 03 audits that result against
  independent inputs and embedded admission data.
- **04–06** compare raw bytes of the executable and manifest separately.
  After dependency fetch, disable network access, isolate output and cache
  roots, change checkout lengths and rebuild from scratch. Record the first
  differing offset, object and archive hashes and resolved inputs on
  mismatch. Never normalize the files being compared. M2 observed an
  [ad hoc linker signature](../m2/evidence/03-macos-process.md#signature)
  on macOS. 06 compares the complete linker output with that signature
  intact before any later signing. Verify the signature and run each
  relocated copy.
- **07** starts from the [v0.0.2 gate](../../v0.0.2/README.md#release-gate).
  Preserve its failing test, query, preview, apply, retest and negative
  approval controls. Build the repaired target offline. Move the product
  to a clean Windows runtime location without the source or toolchain.
  Check arguments, redirected streams, files, required refusal, optional
  absence, typed failure and process exit against frozen expectations.
- **08–11** apply [C5](../contracts.md#c5-qualification), approved after
  the identity audit and install evidence. 08 records the
  [measured hosts](evidence/08-qualification.md#host-table).
  09 enforces the qualified profiles. 10 checks the
  installed inventory against that requirement. 11 records both suites,
  raw comparisons, the clean-machine run and the audit of every
  [M2 assumption](../m2/exit.md#open-and-trusted). Revisit the
  [Linux random source](../m2/driver-audit.md#the-random-source) explicitly.
  The inventory does not exercise the fallback when a standard stream
  was closed.

### Identity checks

Compute the portable preimage before emission. Hash final executable bytes
after link. Only then assemble the manifest. No executable byte depends on
its own digest. Runtime admission uses embedded requirements before startup.
Distribution verification checks the file against the manifest independently.

| Mutation | Expected observation |
| --- | --- |
| Move checkout only | Same revision, portable identity and output bytes |
| Edit a contributing comment | Revision and semantic identity change. Check the exact emitted bytes independently. |
| Change an unused helper in a contributing module | The source digest and revision move. The helper stays outside the entry's dependency evidence. |
| Change a target pin or ABI alone | Portable inputs unchanged. Platform provenance changes. A changed binary has a different artifact digest. |
| Change a policy or approval file | Its own identity and workspace revision change, so semantic identity also changes. Verify admission again. |
| Tamper with one executable byte | Digest mismatch before distribution. Do not execute the damaged file. |

A separate policy identity lets reviewers see why the input changed.
[Revision framing](../../../spec/05-tooling.md#snapshot-claim-and-witness-identity)
includes policy and approval records. A linker option with no byte effect
cannot change the binary digest.

## Step table

Integration branch `v0.0.3/m3`. Follow the [session procedure](../handoff.md#start-a-session)
and [decision state](../contracts.md). IDs stay stable. Steps 12 and 13
were split from 02. Use the lowest eligible ID. Steps 03–06 can run
independently after 02. Step 07 needs reproducible builds from all
three hosts. Step 08 needs both 03 and 07, plus the C5 decision.

| Step | Package | Guide | Blocked by | Status | PR and merge |
| --- | --- | --- | --- | --- | --- |
| 01 | X3-23 | [Freeze the build contract](steps/01.md) | — | landed | [#504](https://github.com/nahharris/vibra/pull/504) · `b5565d348` · [vectors](evidence/01-build-contract.md) |
| 12 | X3-23 | [Produce a pinned executable and manifest](steps/12.md) | 01 | landed | [#505](https://github.com/nahharris/vibra/pull/505) · `dc8b9d31a` · [hosted evidence](evidence/12-pinned-pair.md) |
| 13 | X3-23 | [Publish and recover a generation](steps/13.md) | 01 | landed | [#506](https://github.com/nahharris/vibra/pull/506) · `6eb494a80` · [hosted evidence](evidence/13-publication.md) |
| 02 | X3-23 | [Build a binary](steps/02.md) | 12, 13 | landed | [#507](https://github.com/nahharris/vibra/pull/507) · `7259c882e` · [hosted evidence](evidence/02-public-build.md) |
| 03 | X3-23 | [Identity and admission audit](steps/03.md) | 02 | landed | [#509](https://github.com/nahharris/vibra/pull/509) · `32c93ad35` · [hosted evidence](evidence/03-identity.md#hosted-observations) |
| 04 | X3-24 | [Windows reproduction](steps/04.md) | 02 | landed | [#510](https://github.com/nahharris/vibra/pull/510) · `bce27af08` · [hosted evidence](evidence/04-reproduction.md#windows-comparison-with-brepro) |
| 05 | X3-24 | [Linux reproduction](steps/05.md) | 02 | landed | [#511](https://github.com/nahharris/vibra/pull/511) · `27db89c07` · [hosted evidence](evidence/05-linux.md#hosted-observations) |
| 06 | X3-24 | [macOS reproduction](steps/06.md) | 02 | landed | [#513](https://github.com/nahharris/vibra/pull/513) · `4eed40ceb` · [hosted evidence](evidence/06-macos.md#signed-comparison-after-the-linker-change) |
| 07 | X3-25 | [Package and install](steps/07.md) | 04, 05, 06 | landed | [#514](https://github.com/nahharris/vibra/pull/514) · `f63a06d73` · [package controls](evidence/07-package.md) · [clean install](evidence/07-runtime.md#clean-install-and-distribution) |
| 08 | X3-26 | [Qualification text](steps/08.md) | 03, 07 | landed | [#516](https://github.com/nahharris/vibra/pull/516) · `34624dafd` · [host table](evidence/08-qualification.md#host-table) |
| 09 | X3-26 | [Required jobs](steps/09.md) | 08 | landed | [#517](https://github.com/nahharris/vibra/pull/517) · `f82aaf9f2` · [Registered controls](evidence/09-qualification.md#registered-controls) |
| 10 | X3-26 | [Published inventory](steps/10.md) | 09 | landed | [#518](https://github.com/nahharris/vibra/pull/518) · `e854fe184` · [Release inputs](evidence/10-inventory.md#independent-calculation) · [installed examples](evidence/10-inventory.md#required-observations) |
| 11 | X3-27 | [Release audit](steps/11.md) | 10 | landed | [#519](https://github.com/nahharris/vibra/pull/519) · `61e236f0d` · [Audit registration](evidence/11-registration.md) · [Linux streams](evidence/11-streams.md) · [Windows linker paths](evidence/11-paths.md) |

## macOS follow-up

The [candidate job](https://github.com/nahharris/vibra/actions/runs/52271693910/job/161650017726)
later failed at `check-candidate.sh` line 48. Bash treated the empty feature
array as unbound under `set -u`. The [integration job](https://github.com/nahharris/vibra/actions/runs/52279446413/job/161705772423)
passed on `19d50352f` with the ordinary workflow, which omitted the
optimized candidate sweep. The [single-host replay](https://github.com/nahharris/vibra/actions/runs/52636289690)
on `fa8faa372` uses `e7a60ce7c` with only the workflow restricted to
manual macOS and the empty-array expansion corrected. Compare its output
to the [registration](evidence/11-registration.md) before marking M3 complete.

## Release audit at integration

The [candidate sweep](https://github.com/nahharris/vibra/actions/runs/52271693910)
tested `e7a60ce7c`. The merge tree of #519 is identical to the frozen
tree `bcc315887276cccc49e2377b44b14614ea92260f`. The owner requested
integration while macOS was running. This record makes no full release
claim. See [inventory](evidence/11-inventory.md), [assumptions](evidence/11-assumptions.md)
and the [registered controls](evidence/11-registration.md).

| Host | Rust passed / failed / ignored | Corpus, development and optimized | Matches per executor |
| --- | --- | --- | --- |
| Linux | 4,480 / 0 / 6 | [1,940](https://github.com/nahharris/vibra/actions/runs/52271693910/job/161650017617) and [1,940](https://github.com/nahharris/vibra/actions/runs/52271693910/job/161650017738) | 527 |
| Windows | 4,448 / 0 / 6 | [1,940](https://github.com/nahharris/vibra/actions/runs/52271693910/job/161650017611) and [1,940](https://github.com/nahharris/vibra/actions/runs/52271693910/job/161650017813) | 527 |
| macOS | [Pending at integration](https://github.com/nahharris/vibra/actions/runs/52271693910/job/161650017726) | [Earlier 1,940 development passes](https://github.com/nahharris/vibra/actions/runs/52203694638/job/161431186392) | 527 earlier |

The [Linux](https://github.com/nahharris/vibra/actions/runs/52271693910/job/161650017633)
and [Windows](https://github.com/nahharris/vibra/actions/runs/52271693910/job/161650017554)
suites passed the previous ABI refusal, closed routine table, forged
grant refusal, unbounded recursion memory event, native exit table and
linked trap origin controls. The package jobs verified installed help,
release tags, archive pins, offline reproduction and both optimized
bridge configurations. Both quotas agreed with 472 yields at one.
The [repair](https://github.com/nahharris/vibra/actions/runs/52271693910/job/161670964083)
matched all 57,389 manifest bytes. The [standalone trial](https://github.com/nahharris/vibra/actions/runs/52271693910/job/161672284777)
verified the executable digest and exits 0, 0, 2 and 1003.

## Follow-up under review

The [local native development command](../../../spec/05-tooling.md#local-native-development)
extends M3 tooling. Gate the separate launcher on installed execution, failure
cleanup and preservation of the selected generation on every native host.
No existing reproduction or distribution gate is waived.

The [feedback option](../../../spec/05-tooling.md#diagnostic-feedback)
requires a partial-result rejection case and unchanged full-check and
runnable command results. It is independent of native execution.

Gate development sessions on a capture per request, edit and error recovery,
fresh execution and no change to the selected build generation.

Gate the optional Windows development runtime on a fresh child, normal
admission, rejection of changed package inputs, cleanup and matching exits
after valid and invalid edits. Keep the static release and harness gates.

The opt-in worker emits its private Windows image directly. Gate this
change on successful installed execution with linker discovery disabled,
refusal of unsupported image inputs and a paired comparison with the
previous worker on changed revisions. Keep the package pins and validate
the embedded descriptor on every launch. Normal builds retain pinned
linker discovery and recoverable publication.
