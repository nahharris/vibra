# Contract review queue

Read alongside the [M4 open items](../v0.0.2/m4/exit.md#open-with-the-owner).
C1 records an existing format. C2–C6 are proposals for owner review. No
ruling or specification change is implied. In each applicable prerequisite
PR record the decision, reviewer, linked spec diff, registry and schema
fixtures, affected steps and counterexample here. An unresolved question
blocks the listed behavior. Recheck the current tree for intervening rulings.

## C1 Inventory

Keep the two TSV files and their present headers. The gap reader
(`conformance/parity.rs`, `parse_gap_row` or its current equivalent)
already accepts an empty sixth field when all three cells are supported.
Use that form, keeping the tab. Test round-trip, missing column, ownerless
gap and a spurious owner on a completed row in the coverage audit. Verify
the Windows-only owner transition to M2 separately. A pending parity cell
always needs its own owner. M1 infrastructure owns these checks.

## C2 Continuations and release lines

**M1 prerequisite for the tail matrix and launcher comparisons.** B-12 in
[M4](../v0.0.2/m4/evidence/fix-breadth.md#tabled) concerns chapter 07
item 13. Chapter 06 [tail calls](../../spec/06-runtime.md#tail-calls)
defines remaining work, but gives no independent source cleanup construct.
Propose to define cleanup by an actual outstanding continuation, with
result reboxing as the concrete test. An ordinary frame drop can be done
on replacement. Grant release after entry belongs to the launcher. Neither
alone inhibits a tail call. Review chapters 06 and 07 together, update
`ITEM_13` and the coverage key with a positive and negative witness. If
cleanup requires a distinct operation, specify that operation first. Do
not close the gap with an unreachable synthetic source case.

For [Q6](../v0.0.2/m4/spec-questions.md#q6-what-a-built-executable-writes-for-its-own-endings)
propose keeping a failed release as an uncoded log line after any ending
diagnostic. Keep the original exit status and stdout. Check two failed
releases in reverse acquisition order after both success and failure.
Reconcile 05 streams, 06 entry outcome and 07 before changing output.
Review Q23's executable-case definition against the current corpus.
Keep the current definition pending any approved change. Check A-16's
fixture fields against the [M4 record](../v0.0.2/m4/evidence/fix-rebase.md#tabled-with-owners)
before using them as an oracle.

## C6 Eight-bit exit status

**M2 prerequisite before either port.** [06 Entry outcome](../../spec/06-runtime.md#entry-outcome)
leaves Linux and macOS open. Preserve every application U8 unchanged.
Propose explicit 101, 102, 103 and 104 for trap, memory exhaustion, failed
startup and refused admission respectively. Windows retains 1001–1004.
Use a table per platform, never an implicit cast of a Windows status.
These values are suggestions for review, not reserved application codes.

There are 260 distinguishable outcomes and only 256 normal statuses.
A parent cannot infer the ending from the byte alone. Program stderr is
also untrusted. Preserve the diagnostic line for people and compare the
structured ending under the harness. Keep signal termination distinct from
normal process exit. If disjoint machine-readable system outcomes are
required, review an additional channel before implementation. Update 06,
07, launcher tests, manual and platform gates together. Exercise all 256
returns, all four failures, deliberate collisions and signal termination.

## C3 Tool failures

**M2 prerequisite for build failure cases, M3 for publication.**
[Chapter 07](../../spec/07-diagnostics-and-conformance.md#diagnostics-are-a-language-surface)
assigns no-location errors for unsupported target, missing linker, failed
link and incompatible artifact. A missing SDK, mismatched pinned version
and a build-file read or write failure (M4 Q-06) need explicit mappings.
Propose distinct toolchain mismatch and build I/O errors, both without
source locations, with target and toolchain context. Assign spellings and
levels in the registry only after review. Define missing SDK versus missing
linker and process-spawn versus nonzero link exit. Add negative and recovery
vectors to 05, 07, schema and registry tests.

M2 needs a real corpus path to the driver before the public command ships.
Specify the case input, controlled tool selection, expected envelope,
operation/profile and fixture isolation in 07. Prefer a test-only driver
adapter over a public command switch. Test an absent tool, an incompatible
descriptor before startup and a linker returning failure. Never accept a
shell command from a case. M3 repeats these through the CLI.

## C4 Build record and publication

**M3 prerequisite before X3-23.** [04 Build products](../../spec/04-programs-and-packages.md#build-products)
says every emitted file enters outputs. Its example lists only the binary.
Including the manifest would require its own digest. Resolve this explicitly
as final payload files only, excluding the manifest, scratch files and
post-build signatures. Pin the output root, relative names, collisions,
replacement, interrupted publication and nullable failure fields in 04/05.
Propose a confined per-target and triple directory, staging both files on
the same volume, verifying both before publication and reporting success
only after reopening the pair. Test failure after each write and rename,
a stale previous pair, concurrent builders and a substituted parent.
Specify how readers reject a mixed pair and how a retry recovers. Two
renames alone give no atomic pair guarantee.

The closed `@build.v2` lacks the explicit provenance requested by M3.
[05](../../spec/05-tooling.md#schemas-delivery-and-exclusions) requires a
new major for changed fields. Propose one successor manifest with the
existing portable preimage retained unchanged, independently versioned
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
in one change. No alternate writer or compatibility decoder. If review
keeps v2 unchanged, reconcile the roadmap's provenance requirement before
implementation. The system launcher must work without reading a sidecar.

## C5 Qualification

**M3 before cutover.** Confirm the three target profiles and tool pins
from actual runner evidence. Review charter, 04–07 and support inventory
as one change. Require both interpreterV2 and nativeV1 for executable cases.
Keep stepper localization and the interpreter for run, test, eval and
compile-time evaluation. [MCP](../../spec/05-tooling.md#mcp-server) has
no build tool. Share the workspace engine and leave adapter work to the
scheduled release. No change to shipped v0.0.1 evidence.
