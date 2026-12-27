# Contract review queue

The release owner answered two design rounds on 2026-12-17. This records
design direction. The [M4 follow-up](https://github.com/nahharris/vibra/pull/450)
at `c3bb8b20` carries the earlier M4 rulings. Check the actual integration
base before relying on them. Record normative changes and test evidence
separately from owner decisions.

## Decision round

| ID | State | Depends on | Decision and reason | Affected work |
| --- | --- | --- | --- | --- |
| T1 | accepted | — | Use the conformance runner and launched processes. Inject faults below them only where source cannot exercise the condition. | [Test seams](design.md#testing-decisions), all milestones |
| C1 | existing | — | Preserve the current inventory encoding. Audit completed and partial cases. | M1 01, 03 |
| C2a | accepted | — | Reboxing leaves work after a call. Follow M4’s removal of the independent cleanup obligation. | M1 01, 54 |
| C2b | accepted | — | Preserve the uncoded release log line and original status per M4. | M1 01, 59 |
| C6 | accepted | — | Preserve all application bytes. Distinguish colliding outcomes under the harness. | M2 01–03 |
| C3 | accepted | — | Distinguish toolchain and file failures. Use a controlled driver adapter before CLI exposure. | M2 11–12, M3 01 |
| C4 | accepted | — | Version the expanded manifest and retain the portable preimage. The closed v2 record lacks required provenance. | M3 01–03, 12 |
| C6.1 | accepted | C6 | Use 101–104 on Linux and macOS. Keep Windows at 1001–1004. | M2 01 |
| C3.1 | accepted | C3 | Report a missing SDK separately from an installed but incompatible toolchain. | M2 11 |
| C3.2 | accepted | C3.1 | Accepted as drafted on 2026-12-25: the two new spellings, the refusal order, archive and process-spawn classification, and the controlled case fields. | M2 11 |
| C4.1 | accepted | C4, C3 | Use `@build.v3` with target evidence and platform provenance. Preserve the last valid generation. | M3 01–03, 12–13 |
| M3.1 | accepted | T1, C4.1 | Keep M3's scope. Split production of a pinned pair (12) and publication and recovery (13) out of the public command (02). | [M3 steps](m3/README.md#step-table) |
| C4.2a | accepted | C4.1 | Publish one verified generation at a time. Return the selected executable's generation-specific path. | M3 01, 13, 02 |
| C4.2b | accepted | C4.1 | Select claims and witnesses for the entry and its transitive dependencies. The workspace revision still covers the snapshot. | M3 01, 12, 03 |
| C4.2c | accepted | C3.2, C4.1 | Ship the platform pins with Vibra. Keep them outside the project's portable inputs. | M3 01, 12, 04–07 |
| C4.2d | accepted | C4.2a | Recover only a verified current or previous selection. Ignore unselected staging directories. | M3 01, 13, 02 |
| C4.2e | existing | C4.2a–d | The step brief assigns the record and protocol details to 01. Scope changes and unresolved choices follow the design workflow. | M3 01 |
| C4.2f | existing | C4.1 | Chapter 05 specifies the six-field JSON v2 build payload. The embedded VIBON has its own major. | M3 01, 02 |
| C4.2g | proposed | C4.2a, C4.2d | Keep published pairs until deliberately removed so a returned path outlives later builds. | M3 01, 13 |
| C4.2 | proposed | C4.2a–d | Freeze the exact records, ordering, preimages, command results and publication recovery vectors. | M3 01 |
| C5 | waiting | T1, C6.1, C3.2, C4.2 | Review cutover with actual target and install evidence. | M3 08–11 |

**M3 preparation, owner answers on 2026-12-27.** The owner accepted M3.1,
C4.2a and C4.2b in questions 1–3 respectively, then C4.2c and C4.2d in
questions 4 and 5. [M1](m1/exit.md) and [M2](m2/exit.md) have exited.
The [M3 table](m3/README.md#step-table) keeps the earlier IDs.
Review of questions 6 and 7 identified existing requirements in the
[01 brief](m3/steps/01.md) and the [command payloads](../../spec/05-tooling.md#command-payloads).
Question 8 on retention remains open.
The [step 01 draft](m3/evidence/01-build-contract.md) records proposed
rules and fixtures separately. C5 waits for measured evidence.

## C1 Inventory

Keep the two TSV files and their present headers. The gap reader
(`conformance/parity.rs`, `parse_gap_row` or its current equivalent)
already accepts an empty sixth field when all three cells are supported.
Use that form, keeping the tab. Test round-trip, missing column, ownerless
gap and a spurious owner on a completed row in the coverage audit. Verify
the Windows-only owner transition to M2 separately. A pending parity cell
always needs its own owner. M1 infrastructure owns these checks.

## C2 Continuations and release lines

At [M4 follow-up](https://github.com/nahharris/vibra/pull/450) the owner
settled Q6, Q23–25, A-16 and the separate cleanup obligation. Verify the
resulting 06 and 07 wording and inventory on main in M1 01. If still
outstanding, coordinate with M4 instead of duplicating its changes.

Under [tail calls](../../spec/06-runtime.md#tail-calls), an interface
member result that must be reboxed has a continuation. Compare a direct
tail call with the same call requiring reboxing, including a returned
await. A proved and erased guard adds no work. Neither ordinary frame
release nor post-entry grant release creates a source cleanup construct.
A failed grant release logs an uncoded line after any ending diagnostic.
Test reverse order after success and failure with unchanged status and
stdout. Confirm A-16’s default redaction and free startup message before
asserting the fixture.

## C6 Eight-bit exit status

**Landed in [M2 01](m2/evidence/01-exit-status.md).**
[06 Entry outcome](../../spec/06-runtime.md#entry-outcome) preserves every
application U8 unchanged and defines these runtime outcomes.

| Ending | Linux and macOS | Windows |
| --- | ---: | ---: |
| Defect trap | 101 | 1001 |
| Memory exhaustion | 102 | 1002 |
| Failed startup | 103 | 1003 |
| Refused admission | 104 | 1004 |

Map explicitly. Application return 102 and runtime memory exhaustion both
produce 102 on Linux and macOS. The harness must identify different endings.

There are 260 distinguishable outcomes and only 256 normal statuses.
A parent cannot infer the ending from the byte alone. Program stderr is
also untrusted. Preserve the diagnostic line for people and compare the
structured ending under the harness. Keep signal termination distinct from
normal process exit. Update 06, 07, launcher tests, manual and platform gates together. Exercise all 256
returns, all four failures, deliberate collisions and signal termination.

## C3 Tool failures

**M2 prerequisite for build failure cases, M3 for publication.**
[Chapter 07](../../spec/07-diagnostics-and-conformance.md#diagnostics-are-a-language-surface)
and the M4 rulings cover the existing cases. The owner chose separate
categories for a missing SDK and an incompatible version. C3.2 fixes
the spellings below. Both new entries are `@error` without a source
location. Keep the target and toolchain in diagnostic context.

| Single fault | Diagnostic | Authority |
| --- | --- | --- |
| Unsupported triple | `@tool.unsupportedTarget` | 07 |
| Linker absent (including Linux compiler driver) | `@tool.missingLinkTool` | 07 |
| Required SDK absent (including Linux C library startup or link files queried at discovery) | `@tool.missingSdk` | 07 |
| Present SDK, compiler or linker fails version pin | `@tool.incompatibleToolchain` | 07 |
| Build file or directory cannot be read or written | `@tool.buildFileFailed` | M4 follow-up |
| Runtime archive declares another target or launcher profile before linking | `@tool.incompatibleArtifact` | 05, 07 |
| Linker runs and fails | `@tool.linkFailed` | 07 |
| Runtime refuses incompatible artifact | `@tool.incompatibleArtifact` | 07 |

Distinguish an absent SDK from an unreadable file inside a selected SDK.
Chapters 05 and 07 hold the accepted contract. Read [precedence and spawn failures](../../spec/05-tooling.md#native-driver-refusals)
and [controlled cases](../../spec/07-diagnostics-and-conformance.md#controlled-driver-cases)
before implementing driver refusals.
For each vector repair only the injected fault and require a successful
retry. Update 05, 07, schema and registry tests together.

[M2 11](m2/evidence/11-driver-case-contract.md) specified the private
adapter. [M2 12](m2/evidence/12-driver-diagnostics.md) exercised all eight
faults. M3 repeats the build refusals through the CLI and checks runtime
admission on the launched process. Keep the fault controls test-only.

## C4 Build record and publication

**M3 01, the specification prerequisite for X3-23.** The former rule
covering every emitted file would require a manifest to hash itself.
[04 Build products](../../spec/04-programs-and-packages.md#build-products)
covers only the executable in outputs. The [selection](../../spec/05-tooling.md#build-publication)
binds the digest of the laid-out manifest separately. A mixed pair fails.

**C4.2e–f.** The [design workflow](../design.md) already separates
the owner rulings from the normative diff. The [v2 envelope](../../spec/05-tooling.md#versioned-envelope-and-results)
already specifies canonical VIBON text in `manifest`. Changing the closed
record inside that text requires a new VIBON major under C4.1. The JSON
field keeps its type and meaning.

**C4.2g, proposal.** Retaining just two generations could invalidate
the first path before its caller opens it after two more builds. The
command has no reader lease. Preserve each published pair until the
owner removes it, at the cost of disk space. Only current and previous
remain eligible for recovery, regardless of how many pairs exist.

**C4.2a.** A fixed executable path could name different bytes by the time
the caller reads its manifest. The command returns the path inside the
selected generation. The two paths stay paired across a later publication.
The local generation name stays out of the reproducible bytes.

**Proposed mechanism for review.** Use a confined directory per
target and triple. Stage both files in a private generation on the same
volume, verify both, then publish a single generation selection under a
writer lock. Readers resolve the selection once and validate both digests
against that generation’s evidence. Reopen before returning success.
Test failure after each write and rename, a stale previous pair,
concurrent builders and a substituted parent.
Before selection changes, a reader must still see the previous pair.
Afterwards it must see the complete new pair. Keep a reader’s generation
alive until it releases it. Specify the target-specific selection primitive,
retention rules and observable failure results in the contract PR.
Two independent file renames cannot establish this property.

**C4.2d.** Validate the current selection and its pair. If damaged, only
a separately recorded and verified previous selection is eligible. A
complete staged pair can belong to an abandoned build. Never elect it by
timestamp, directory scan or digest alone. With no valid selection after
an interrupted first build, the next build starts fresh.

**C4.2c.** The installed toolchain supplies exact target-specific linker,
SDK and runtime archive pins. A project override would make platform
selection a project input. Keep it outside the portable identity and
report the selected platform evidence separately. M2's
[controlled adapter](m2/evidence/12-driver-diagnostics.md) passes versions
in tests. Discovering a version on the build machine cannot establish the
expected pin.

### Manifest evidence

The closed `@build.v2` lacks the explicit provenance requested by M3.
[05](../../spec/05-tooling.md#schemas-delivery-and-exclusions) requires a
new major for changed fields. Use `@build.v3` with the
unchanged `@buildIdentity.v2` portable preimage, independently versioned
policy, approval, claim and witness references, and a platform section
for CPU, ABI, origin table, archive, object, linker, SDK, flags and ordered
link inputs. Define the selected claim/witness set, ordering, absence and
hash preimages with vectors. Bind the checked reports to the emitted
descriptor. Keep local discovery paths, timestamps, live values and secrets
out of provenance. Preserve the [Q24–26 rulings](../v0.0.2/m4/spec-questions.md#q24-the-content-hash-of-a-local-dependency)
with local dependency, startup-only symbol and unused module fixtures.
No new dependency acquisition.

**C4.2b.** Follow the selected entry's transitive dependencies, including
resolved choices. An unused declaration in the entry module still affects
the source digest and revision when edited. Listing every declaration in
that module would incorrectly imply that the entry depends on it. Test
this distinction with a used helper, an unused neighbour and a recursive
group. Preserve [chapter 05](../../spec/05-tooling.md#snapshot-claim-and-witness-identity)'s
group witnesses. Step 01 specifies how to identify each dependency and
represent each available kind of evidence.

Review 04, 05, 06 admission and 07 together, including the version of any
changed JSON result, canonical examples, unknown fields, duplicate keys,
wrong major and byte-for-byte decode/encode. Replace the affected spelling
in one change. No alternate writer or compatibility decoder. The system
launcher must work without reading a sidecar.

## C5 Qualification

**M3 before cutover.** Confirm the three target profiles and tool pins
from actual runner evidence. Review charter, 04–07 and support inventory
as one change. Require both interpreterV2 and nativeV1 for executable cases.
Keep stepper localization and the interpreter for run, test, eval and
compile-time evaluation. [MCP](../../spec/05-tooling.md#mcp-server) has
no build tool. Share the workspace engine and leave adapter work to the
scheduled release. No change to shipped v0.0.1 evidence.
