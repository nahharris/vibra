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
| C4 | accepted | — | Version the expanded manifest and retain the portable preimage. The closed v2 record lacks required provenance. | M3 01–03 |
| C6.1 | accepted | C6 | Use 101–104 on Linux and macOS. Keep Windows at 1001–1004. | M2 01 |
| C3.1 | accepted | C3 | Report a missing SDK separately from an installed but incompatible toolchain. | M2 11 |
| C3.2 | accepted | C3.1 | Accepted as drafted on 2026-12-25: the two new spellings, the refusal order, archive and process-spawn classification, and the controlled case fields. | M2 11 |
| C4.1 | accepted | C4, C3 | Use `@build.v3` with target evidence and platform provenance. Preserve the last valid generation. | M3 01–03 |
| C4.2 | proposed | C4.1 | Freeze ordering, preimages, output selection and publication recovery vectors. | M3 01 |
| C5 | waiting | T1, C6.1, C3.2, C4.2 | Review cutover with actual target and install evidence. | M3 08–11 |

**Breakdown open by owner request, round two, 2026-12-17.** Review the
[M1](m1/README.md#step-table), [M2](m2/README.md#step-table) and
[M3](m3/README.md#step-table) drafts for step size, missing edges and
splits. Review M1 03’s private observation protocol and M3 02’s publication
scope first. No step is approved for implementation by this record.
C4.2 remains specification drafting work. C5 needs measured evidence.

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

**M2 prerequisite before either port.** [06 Entry outcome](../../spec/06-runtime.md#entry-outcome)
leaves Linux and macOS open. Preserve every application U8 unchanged.
The owner selected this mapping for the specification prerequisite.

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

M2 needs a real corpus path to the driver before the public command ships.
Specify the case input, controlled tool selection, expected envelope,
operation/profile and fixture isolation in 07. Use a test-only driver
adapter. Test an absent tool, an incompatible
descriptor before startup and a linker returning failure. Never accept a
shell command from a case. M3 repeats these through the CLI.

## C4 Build record and publication

**M3 prerequisite before X3-23.** [04 Build products](../../spec/04-programs-and-packages.md#build-products)
says every emitted file enters outputs. Its example lists only the binary.
Including the manifest would require its own digest. Resolve this explicitly
as final payload files only, excluding the manifest, scratch files and
post-build signatures. Pin the output root, relative names, collisions,
replacement, interrupted publication and nullable failure fields in 04/05.
Preserve the last valid generation until its replacement is complete.
Reject a mixed pair on recovery. For C4.2 propose a confined directory per
target and triple. Stage both files in a private generation on the same
volume, verify both, then publish a single generation selection under a
writer lock. Readers resolve the selection once and validate both digests
against that generation’s evidence. Reopen before returning success. Test failure after each write and rename,
a stale previous pair, concurrent builders and a substituted parent.
Before selection changes, a reader must still see the previous pair.
Afterwards it must see the complete new pair. On restart reject a damaged
selection and check the previous generation before reuse. Keep a reader’s
generation alive until it releases it. Specify the target-specific selection
primitive and interrupted-first-build behavior in the contract PR.
Two independent file renames cannot establish this property.

The closed `@build.v2` lacks the explicit provenance requested by M3.
[05](../../spec/05-tooling.md#schemas-delivery-and-exclusions) requires a
new major for changed fields. Use `@build.v3` with the
unchanged `@buildIdentity.v2` portable preimage, independently versioned
policy, approval, claim and witness references, and a platform section
for CPU, ABI, origin table, archive, object, linker, SDK, flags and ordered
link inputs. Define the selected claim/witness set, ordering, absence and
hash preimages with vectors. Bind the checked reports to the emitted
descriptor. Keep local discovery paths, timestamps, live values and secrets
out of provenance. Resolve Q24–26 against local dependency, startup-only
symbol and unused module fixtures. No new dependency acquisition.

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
