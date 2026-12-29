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
| C4.2e | accepted | C4.2a–d | Settle details in 01 with specifications and tests. Return scope changes or conflicts to the owner. | M3 01 |
| C4.2f | accepted | C4.1 | No backward compatibility requirement. Choose one result contract on its merits. | M3 01, 02 |
| C4.2g | accepted | C4.2a, C4.2d | Retain only current and previous after readers finish. | M3 01, 13, 02 |
| C4.2 | accepted | C4.2a–g | Freeze the records, ordering, preimages, results and recovery vectors in [01](m3/evidence/01-build-contract.md). | M3 01 |
| C5 | accepted | T1, C6.1, C3.2, C4.2 | Require both execution profiles on [all three tested hosts](m3/evidence/08-qualification.md#host-table). | M3 08–11 |

**M3 preparation, owner answers on 2026-12-27.** The owner accepted M3.1,
C4.2a and C4.2b in questions 1–3 respectively, then C4.2c and C4.2d in
questions 4 and 5. [M1](m1/exit.md) and [M2](m2/exit.md) have exited.
The [M3 table](m3/README.md#step-table) keeps the earlier IDs.
In answers 6–8 the owner delegated the remaining details, excluded
backward compatibility as a constraint and chose bounded retention.
The [step 01 evidence](m3/evidence/01-build-contract.md) separates
the resulting technical choices from the tests.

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

**C4.2e–f.** Under the delegated decision, use the six fields of the
[v2 envelope](../../spec/05-tooling.md#versioned-envelope-and-results).
They identify the request, path, canonical manifest and two identities.
The JSON fields retain their meaning. The closed VIBON record changes
shape, so only `@build.v3` is valid. No alternate writer or reader.

**C4.2g.** Unbounded retention would grow disk use on every build.
Removing the oldest directory during a third publication could break a
reader holding the first pair. [Hold the manifest](../../spec/05-tooling.md#reader-lifetime-and-retirement)
for the lifetime of the read. A bare path can expire. Pending retirement
records allow interrupted cleanup to resume without adding a recovery source.

**C4.2a.** A fixed executable path could name different bytes by the time
the caller reads its manifest. The command returns the path inside the
selected generation. The two paths stay paired across a later publication.
The local generation name stays out of the reproducible bytes.

**Publication mechanism.** Use a confined directory per
target and triple. Stage both files in a private generation on the same
volume, verify both, then publish a single generation selection under a
writer lock. Readers resolve the selection once and validate both digests
against that generation’s evidence. Reopen before returning success.
Test failure after each write and rename, a stale previous pair,
concurrent builders and a substituted parent.
Before selection changes, a reader must still see the previous pair.
Afterwards it must see the complete new pair. Keep a reader’s generation
alive until it releases it. The [commit rules](../../spec/05-tooling.md#commit-and-recovery)
specify platform operations and the observable failure results.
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

**Accepted by the release owner on 2026-12-27.** After reviewing the
[three installed packages](m3/evidence/07-package.md#three-installed-packages)
and [clean Windows trials](m3/evidence/07-runtime.md#clean-install-and-distribution),
the owner approved the [tested targets and pins](m3/evidence/08-qualification.md#host-table).
Require both `interpreterV2` and `nativeV1` for every executable case on
Windows x64, Linux x86-64 and macOS arm64. Keep stepper localization
and the interpreter for `run`, `test`, `eval` and
compile-time evaluation. [MCP](../../spec/05-tooling.md#mcp-server) has
no build tool. Share the workspace engine and leave adapter work to the
scheduled release. No change to shipped v0.0.1 evidence.

## Syntax review

On 2026-12-29 the owner made a final Vibra and VIBON review a v0.0.3
release gate, requested experiments with smaller models and asked for a
durable scientific record. The owner also directed that one macro name
have one grammar and suggested `lambda`.

### Round 1 decisions

The owner answered yes to all four numbered recommendations on 2026-12-29
in the syntax review conversation. **Accepted** here records direction for
the [M4 draft](m4/surface.md). Normative changes, implementation and
qualification remain pending. The [study](m4/study/README.md) found no
clear winner. The owner chose a consistent grammar across contexts.

| ID | Status | Depends on | Decision and rationale | M4 steps |
| --- | --- | --- | --- | --- |
| S1 | accepted | — | Use prefix application throughout, including types and patterns. Keep arithmetic as named calls such as `(I32.mul x y)`. Today's `f(g (x))` obscures call boundaries. Paired infix and conventional precedence both add a second expression rule. | 01, 03, 05 |
| S2 | accepted | — | Switch Vibra and VIBON together. On value bindings use `:` for types, `=` for values and `[=]` for an empty dictionary. The distinction between `{x: T}` and `{x = v}` becomes visible. S2.1 covers type bindings. Requalify changed canonical bytes and dependent artifacts. | 01–06 |
| S3 | accepted | — | Use `if … do …` with zero or more `elseif … do` clauses and one `endif`. Only discarded results may omit `else`. Use `otherwise … endlet` for binding failure so `else` in `if p do let x = v else … endif` belongs to `if`. No general `cases` form. | 01, 04–05 |
| S4 | accepted | — | Use `lambda … endlambda` for anonymous functions and `procLambda … endprocLambda` for anonymous procedures. Reserve `fn` and `proc` for named declarations. Distinct openers preserve one grammar each, even when a procedure has an empty effect row. | 01, 04–05 |

### Round 2 decisions

On 2026-12-29 the owner accepted questions 1, 3 and 4 of the second
syntax round in the review conversation. For question 2 the owner requested
evidence about shared versus role-specific words, learning cost and names
lost to programs. The draft uses `when` for the accepted guard. Testing
`if` as a counterfactual does not reopen guard semantics. The follow-up
below records the benchmark-based vocabulary choices.

| ID | Status | Depends on | Choice, recommendation and counterexample | M4 steps |
| --- | --- | --- | --- | --- |
| S5 | accepted | S1, S2 | One parameter vector. Required positionals precede defaulted labels in declarations and calls. Preserve written evaluation order. Re-author `f(k: first() second())` with ordered temporaries. Use lists for runtime varargs. Macro bodies may still contain any number of statements. | 01, 03–04 |
| S6.1 | accepted | S2 | At most one interface bound per parameter for v0.0.3. Reject `T: {I J}`. Multiple bounds would need rules for shared member names. | 01, 04 |
| S7.1 | accepted | S3, S4 | Include `case … when` with a certified Bool predicate. A false guard continues to the next arm. A guarded `some` can reject a matching value and cannot establish exhaustiveness. | 01, 04–05 |

### Keyword decisions

On 2026-12-29 the owner delegated all three vocabulary decisions to the
agent using the benchmarks. These are draft selections under that delegation.
The [study](m4/keywords/README.md) gives the scores, limits and tie-breaks.
Do not repeat the vocabulary vote. Normative approval remains separate.

| ID | Status | Depends on | Decision and counterexample | M4 steps |
| --- | --- | --- | --- | --- |
| S6 | selected | S2, S4 | Use `where T: I` for bounds and `invariant` for construction predicates. Retire `given`. A generic type may need both clauses. This pair scored highest in declaration repair, with three models tied. | 01, 04 |
| S6.2 | selected | S3, S6, S7.1 | Use contextual markers only at unique clause boundaries, including `when` and `invariant`. Preserve the identifier in `let when = 1i32`. Global reservation would also break existing `variant` fields if that marker were introduced. Keep independent openers and typed closers reserved. | 01–05 |
| S5.1 | selected | S5 | Keep `let` in both scopes. Both bind immutable values. A module binding requires a named, typed target and a pure initializer. A local pattern can fail. No writing gain justified adding `def`. | 01, 04 |

### Interface member review

On 2026-12-29 the owner directed reuse of `type` and `let` for associated
types and constants and suggested omitting `abstract`. The [draft](m4/surface.md#interface-members)
uses the existing bodyless callable rule. The owner also asked why S8
limited early returns. The question leaves the multiplicity decision open.

| ID | Status | Depends on | Decision and counterexample | M4 steps |
| --- | --- | --- | --- | --- |
| S7.4 | owner direction | S2.1, S5.1 | Use `type Item` and `type Item = U8`, and `let width: U64` and `let width: U64 = 8u64`. The enclosing scope constrains one grammar per opener. A module binding cannot omit its initializer. | 01, 04 |
| S7.5 | selected | S4 | Keep bodyless interface signatures. Omit `abstract`. An empty `do` still has a body and fails the return check. | 01, 04 |

### Type assignments and closers

On 2026-12-29 the owner corrected the closer on `type Item` and clarified
the meaning of both signs for values and types. This supersedes the draft's
`of`, colon for associated choices and unconditional declaration closers.
The [matched exercise](m4/type-slots/README.md) followed that direction.
The use of `do` for member lists is the draft's proposed way to distinguish
members from following declarations.

| ID | Status | Depends on | Decision and counterexample | M4 steps |
| --- | --- | --- | --- | --- |
| S2.1 | owner direction | S2 | For a type, `:` states a bound and `=` supplies a type. For a value, `:` gives its type and `=` supplies its value. In `where I: (Iter Item = T)`, T is the exact choice, not another bound. A nominal definition retains distinct identity. | 01, 03–05 |
| S7.7 | owner direction | S7.4 | A form with fixed operands alone takes no closer. One assignment counts as one operand. The draft applies this to bodyless signatures too. A `generic` or `performs` clause or a body requires the typed closer. | 01, 04–05 |

### Associated constant selection

On 2026-12-29 the owner supplied the applied interface spelling for
multiple implementations. This supersedes the proposed exclusion of
interfaces with positional arguments.

| ID | Status | Depends on | Decision and counterexample | M4 steps |
| --- | --- | --- | --- | --- |
| S7.8 | owner direction | S1, S7.4 | Use [`Type.(Interface args…).member`](m4/surface.md#associated-constant-lookup) to distinguish implementations of the same interface. `Wire.(Encoding U8).width` and `Wire.(Encoding U16).width` select distinct keys even though both results are U64. | 01, 03–06 |

### Final syntax decisions

On 2026-12-29 the owner accepted all six recommendations, including the
test boundaries and the six-step graph. These decisions close design review.
The [study](m4/composition/README.md) found no cross-model winner among
the notation alternatives. The rationale below resolves the ties. Step 01
still has to align the normative chapters and machine contracts.

| ID | Status | Depends on | Decision and rationale | M4 steps |
| --- | --- | --- | --- | --- |
| S7 | accepted | S3, S4, S7.7 | Use `case Pattern [when guard] do … endcase` and `block … endblock` for standalone expression blocks. Introduce member lists with `do` so the next declaration after a short type stays a sibling. | 01, 04 |
| S7.2 | accepted | S1, S2.1, S6.2 | Adopt [`enum {…}`](m4/enums.md) with unique nonempty alternatives and nominal identity under `type`. A written empty tuple gives zero slots, a written record expands into labels, all other payloads take one argument. Fix arity before substitution. | 01, 03–06 |
| S7.3 | accepted | S7.2 | Include [structural anonymous enums](m4/enums.md#anonymous-use). Require an expected type for `(.hit 6i32)` and use the subject type in patterns. No inferred unions, widening or implicit nominal conversion. Revise the charter and machine schemas together. | 01–06 |
| S7.6 | accepted | S7.4, S7.8 | Require the full interface reference even for a unique implementation. Each required constant has one typed, acyclic constant definition per implementation. Share the interface member namespace. Permit lookup through a matching declared bound. Adding another implementation preserves old lookups. | 01, 03–06 |
| S8 | accepted | S5, S6 | Allow any number of static preconditions first, then any number of [ordered runtime checks](m4/surface.md#contract-guards-s8). First failure returns immediately and skips the postcondition. Preserve order through exports and repeated awaits. At most one `ensures`, one `invariant`, one `performs` and one `where` per type parameter in their respective scopes. | 01, 04 |
| S9 | accepted | S1–S4 | Use the [six steps and test boundaries](m4/README.md#step-table) in one standing PR. Merge locally into `v0.0.3/m4`. Batch pushes, run affected checks and reserve full three-host requalification for the final inputs. A parser-only cutover would leave stale canonical bytes. | 01–06 |
