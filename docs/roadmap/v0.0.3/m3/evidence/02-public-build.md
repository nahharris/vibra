# M3 step 02 · Public build cases

**Independent expectations.** These are inputs for [step 02](../steps/02.md),
registered after the publisher landed in
[`09c35a564`](https://github.com/nahharris/vibra/commit/09c35a564f2696d8443425665410776f78e6923e).
See [hosted observations](#hosted-observations) for the results.
Use `workspaceBuild` on `nativeV1`. All three hosts should produce the
same portable identity for each of the three successful cases.

## Hosted prerequisites

The [response order](../../../../spec/05-tooling.md#build-results) and
[driver order](../../../../spec/05-tooling.md#native-driver-refusals)
meet at the host check. An unsupported triple has no native representation
to measure. On a supported host the checked program's size is observable
before discovery and staging. Exercise both outcomes with one oversized
frame, including a conflicting output root. Separately inject the two
typed backend size errors and an unrelated backend error at the conversion
boundary. On Unix invoke a symlink outside the installation and verify
the selected pair. The link directory has no archive or pins.

Start each job from its own checkout. In the [workflow](../../../../../.github/workflows/ci.yml)
the Linux and Windows corpus jobs entered this step with just the
harness archive. Build the system archive separately with the locked offline
command in the [handoff](../../handoff.md#verification-and-handback).
Place the CLI and [packaged archive](../../../../../crates/vibra-build/package_archive.py)
beside the conformance runner before running the corpus. The same
installation is required for the command inventory checks. The macOS
job already builds both archives. Package for its corpus and reuse
the installation for the host checks. Never use the harness archive
as the public system archive.

The [capability audit](../../../../../crates/vibra-conformance/tests/it/coverage/gaps.rs)
must run the default case through the standard dispatcher without a
cache. Require a passing `nativeV1` observation on this host and a
single supported build capability in the installed CLI's schema-validated
JSON help, with operation `workspaceBuild` and profile `nativeV1`.
No other command, including `mcp`, may advertise that operation.
Flip the observed command to
unsupported in a copy. Only the host's `command build` cell should
disagree. Simulated columns supply no build evidence for another host.
When all three hosts have run, the completed row must have six fields
and an empty owner. Keep the 527 execution rows unchanged.

The [runner controls](../../../../../crates/vibra-conformance/tests/it/runner.rs)
also run a disposable two-case corpus twice with caching enabled in
the child process. On the second invocation the reader must be a hit.
The unsupported-platform build must still check its installation and
refuse the request, contributing neither a hit nor a miss. The full
hosted corpus keeps caching disabled.

The [diagnostic audit](../../../../../crates/vibra-conformance/tests/it/coverage/m4.rs)
must now find `@tool.unsupportedTarget` in the public corpus. Keeping
it on the host-only list as well would be a duplicate classification.
The controls that remove link tools or alter an installed runtime stay
in the host tests.

The separate CLI suite needs the system archive for disposable
installations. Run its installed build, refusal and interpreter tests
also on Windows and macOS, where the pull request matrix omits the
full CLI suite. Confirm each filter selected tests. A passing harness
or a package built in another job does not establish these prerequisites.

## Portable input fixtures

Write each file in UTF-8 with one LF at the end and no leading blank
line. The one-target project is 179 bytes. Its `src/app/main.vib` is 111
bytes and has digest `sha256:fe99fd487adf5d968ee8250b16d271b3d789509a2e6355f416baf803033f68db`.

```vibon
{format: @project.v2 package: {name: "hello" version: "0.1.0"} targets: [{name: @app kind: @bin root: "src/app" entry: @app.main.main effects: [] grants: [:]}] dependencies: [:]}
```

```vibra
use @std.process.ExitCode enduse

proc main returns code: ExitCode performs {} do return ExitCode(0u8) endproc
```

The two-target project is 271 bytes. Keep the original module and add
`src/other/main.vib` with exactly the same bytes except for changing
`0u8` to `7u8`. Its digest is
`sha256:a62470930e6f390af54866ccd6114b0a47b348a71614247ff2403582a41e40d2`.

```vibon
{format: @project.v2 package: {name: "hello" version: "0.1.0"} targets: [{name: @app kind: @bin root: "src/app" entry: @app.main.main effects: [] grants: [:]} {name: @other kind: @bin root: "src/other" entry: @other.main.main effects: [] grants: [:]}] dependencies: [:]}
```

## Calculation

Use the fixed toolchain record of the existing
[identity test](../../../../../crates/vibra-workspace/tests/it/build_identity.rs).
For the [workspace revision](../../../../spec/05-tooling.md#snapshot-claim-and-witness-identity),
hash the tag `vibraWorkspaceRevisionV2`, one zero byte, a big-endian
eight-byte record count and the following records. Each of the three
fields per record has its own big-endian eight-byte byte length.

| Kind | Identifier | Contents |
| --- | --- | --- |
| project | `project.vibon` | The chosen project file |
| source | `src/app/main.vib` | The app module |
| source | `src/other/main.vib` | Only for the two-target tree |
| toolchain | `@toolchain` | The compact toolchain record, no LF |

The [portable preimage](../../../../spec/04-programs-and-packages.md#portable-inputs)
has one source in each case, no dependencies, effects, bindings or host
symbols, and registry 2.0. Hash `vibraSemanticIdentityV2`, one zero byte
and the compact preimage without a trailing LF. These answers were
calculated from the literal inputs with .NET SHA-256 independently of
Vibra. A toolchain change requires a new calculation.

| Rule | Target and triple arguments | Revision | Semantic identity |
| --- | --- | --- | --- |
| `V2-TOOL-build-default` | Both omitted | `sha256:a613fb77f997f2ba7002e5a9be99366217d830c6993cbb2c936db7153d5d389e` | `sha256:af3553428cc18f7e482ef86b3320b1799e406a033ac238bf2468ad867cb82897` |
| `V2-TOOL-build-selected` | `@app`, explicit host | `sha256:5995d4b853c0b16a0e7fbd98d2eba60be085325b1dc025879ed5b29408ce5c40` | `sha256:324b72086b79a39ee65c3839084032bcaef398b815ee3082881666bc9d3bbb31` |
| `V2-TOOL-build-second` | `@other`, host omitted | `sha256:5995d4b853c0b16a0e7fbd98d2eba60be085325b1dc025879ed5b29408ce5c40` | `sha256:dc4edfbf988bbc62235bb52a61f3fc1cd21ad3e78d831074a105b7c976617fa8` |

Give each [public corpus case](../../../../spec/07-diagnostics-and-conformance.md#public-build-cases)
its own fresh copy. Require the installed host prerequisites even for a
refusal. On success independently derive the slot from the selected atom
and host triple. Expect one current record and no previous record. Hold
the generation while comparing the response to the two files. No corpus
case launches a program or counts toward differential execution.

Add a separate CLI control, `installed_build::relocate_the_inferred_binary`,
for the `V2-TOOL-build-default` row. Invoke `build` with both selectors
omitted. Require the revision and identity above and verify the selected
pair. Copy its executable while holding the reader. Release it and remove
both project and installation before launching the copy. Require exit 0
and two empty streams. Check the launch marker on every host. The
`ambiguous` case adds a second binary to the same project and must
refuse the same command without selecting a generation.

In a **separate CLI integration test**, repeat the last two builds in
one project. Require two distinct slots and unchanged bytes in the first
slot after the second build. Copy both programs outside the project
while holding their respective readers. The build commands both exit 0.
Damage the installed archive without updating its pin. Require
`@tool.incompatibleArtifact`, four null output fields and the original
selection. Restore only the archive and retry the same JSON command.
Publish a third app generation in human mode and compare its only
stdout line to the selected relative path. The original reader can still copy
the first executable. After release require exactly two generation
directories and the lock and two selection files. Remove the temporary
installation and project before launching either relocated program.
The relocated programs exit 0 and 7 respectively with empty standard
streams. This distinguishes target selection from always building the
first declared binary.

## Approval facts after selection

Use a separate one-target tree. Write its approval and check the current
state. Add only a new pinned file, `tests/support.vib`, to make the
same approval stale. Compare each build with `check @app`, including
the revision, diagnostics and complete causes. The manifest states the
selected approval's identity and state. Expect the revision and portable
identity to change and the declaration list to stay fixed. For each
state invoke the same target with an unsupported triple. Require exit 3,
all approval facts, four null output fields and an unchanged host selection.

## Interpreter independence

Copy just the CLI to a fresh directory with no installed runtime. In a
second directory use a binary returning 0, a public function returning
`42i32` and one test of that function. Clear the command search path in
each child. Require `run` to report application code 0, `test` to select
and pass exactly one test and `eval` to return the canonical I32 value
42. All three must pass schema validation, report the same revision and
leave the project without a build slot.

The [discovery test](../../../../../crates/vibra-build/tests/it/discovery.rs)
demonstrates that an empty search path can still leave the linker
discoverable. Separately test the dispatcher with no native service.
Require those three commands to succeed without invoking the service,
then dispatch `build` as a positive control and observe exactly one
request. In the dependency graph, removing the single CLI edge to the
driver must leave no path to a native crate. The workspace must have
no such path even before removing the edge. Exercise a synthetic
transitive bypass through the workspace, a driver alias outside the
build module and a dispatch arm changed to select the wrong command.

## Driver refusal controls

Keep the [eight controlled cases](../../../../../conformance/driver) and
their [real link and repair checks](../../../../../crates/vibra-conformance/tests/it/driver/adapter.rs).
The controlled adapter uses the harness archive. It can produce failures
that a valid public project on an installed machine cannot request.
Exercise the CLI response to each failure separately, using the one-target
project and test-only driver inputs. A command response alone cannot
establish that the linker actually failed.

| Failure in order of precedence | Expected diagnostic |
| --- | --- |
| Unsupported triple, also no linker | `@tool.unsupportedTarget` |
| No linker, also no SDK | `@tool.missingLinkTool` |
| Missing SDK, also wrong pin | `@tool.missingSdk` |
| Different SDK, compiler or linker version | `@tool.incompatibleToolchain` |
| File read fails before the archive can be inspected | `@tool.buildFileFailed` |
| Wrong archive profile or stale archive pin | `@tool.incompatibleArtifact` |
| Selected linker disappears before spawn | `@tool.linkFailed` |
| Linker starts and exits nonzero | `@tool.linkFailed` |

Each response must have exit 3, `@command.operationalFailure`,
`unknown`, the captured revision, the selected binary and requested
triple, four present null outputs and exactly one unlocated error.
Check that the message identifies the target, triple and embedded
toolchain record independently of its free text. Preserve the first
diagnostic if removing the failed attempt also fails. An invalid
checked program is a separate control with exit 5, `@command.trap`
and `@runtime.invalidCheckedProgram`. Never expose an injection
option or a tool path through a public case.

Repeat the unsupported triple and stale archive cases through the
installed CLI. Restore the host triple or the original archive alone.
Require a successful build and verify its new selection. The descriptor
admission refusal after launch belongs to the process tests.

## Output limits and failure ordering

Use the [build result table](../../../../spec/05-tooling.md#build-results).
Calculate the compact validated JSON lengths including each final LF
outside the publisher's budget callback. Count bytes after escaping.
Use the same fixed pair for each trial, changing only the output limit.

| Control | Expected observation |
| --- | --- |
| Limit equals the larger of the success and largest post-selection failure envelopes | Success in both human and JSON modes, with a fresh path |
| One byte less, with an earlier verified pair | Exit 1, `["outputBytes"]`, empty target and triple, four null outputs, and both prior selection files unchanged |
| One byte less, on a first build | Same response, neither selection present |
| Check passes, native size exceeded | Exit 1, `["nativeBuildSize"]`, selected target and triple, four null outputs and one unlocated limit diagnostic |
| Same native excess and output too large | Exit 1, `["nativeBuildSize", "outputBytes"]`, empty target and triple, four null outputs and both limit diagnostics in order |
| Current rename succeeds, final reopen fails | Exit 3, incomplete, four null outputs. Reopen independently and accept the new pair only if it verifies. |

For each limit refusal require `unknown` and `complete: false`. Check
the payload against the schema even in human mode. Exercise test-only
faults through the host suite and keep the public command free of
injection options. A successful retry must select a new generation.

Also inspect the in-process build response before rendering at a bound
of 1,536 bytes. Require a diagnostics result, an exhausted payload and
one reached limit, `outputBytes`. Rendering must produce exactly one
limit diagnostic and leave the slot unselected.

Use a separate installed probe to exercise the real lowerer. In the
one-target tree, replace both `@app` atoms with `@app` followed by 1,024
lowercase `x` characters. Leave the directory and entry source path
alone. Insert `let _ be [`, 65,537 copies of `0u8 ` and `] endlet `
immediately before the return. The flat list avoids a source nesting
limit. The [operand staging code](../../../../../crates/vibra-lower/src/emit.rs)
reserves a slot for each list element before evaluating any of them.
Those operands alone exceed 65,536 slots. This must be a frame limit
even if it is detected before the execution verifier sees the frame.

The [row limit](../../../../../crates/vibra-build/src/pipeline.rs)
and [byte limit](../../../../../crates/vibra-codegen/tests/it/admitted.rs)
apply to different properties of the origin table. Accept 65,536 rows
and reject 65,537 with a diagnostic naming the origin row count.
Accept 16 MiB of encoded origins and reject one byte more with a
diagnostic naming the encoded origin byte count. Both refusals use
`nativeBuildSize`. A message naming only the table cannot distinguish
which input to reduce.

Measure the first native refusal including the LF and repeat with a
bound one byte smaller. Dropping the long target from the payload
leaves room for the second diagnostic. Keep the original limit
diagnostic unchanged in first position. Neither trial may select a pair.
For the small successful program also repeat with the exact measured
JSON length and one byte less, using fresh names of the same width.

## Corpus reader and adapter controls

Use the [closed case contract](../../../../spec/07-diagnostics-and-conformance.md#public-build-cases)
and change one field of a valid case per test. The existing
[manifest reader](../../../../../crates/vibra-conformance/src/manifest.rs)
defaults absent lists to empty lists. Check which keys were written
before applying those defaults. A wrong key with an empty list still
violates the input contract.

| Mutation | Expected observation |
| --- | --- |
| Use `toolingV2` or `fullV2` instead of `nativeV1` | Malformed case before invoking the driver |
| Replace `project` by a different tree's project or omit `tree` | Malformed case |
| Add `data = []`, `include = []`, `expand = []` or `arguments = []` | Malformed case for each added key |
| Supply a host world, link tool, output path or injection option | Malformed case |
| Empty string for either selector | Malformed case |
| Use `app` for `target` | Pass it literally to the CLI and observe invalid input |
| Use `host` for `target` | Pass it literally to the CLI. Only `triple` expands `host`. |
| Omit `commandResult` or give a successful case just one of `target` and `semanticIdentity` | Malformed case |
| Add either success field to a refusal | Malformed case |
| Remove the installed profile before a selector refusal | Report missing coverage even though the command can refuse the selector without linking |
| Substitute another complete generation's response path or change only the manifest's raw layout | Reject the observation even if its executable digest matches |

Keep these as host-language controls. None contributes to the count of
registered public cases. The cache must not supply a previous observation
in place of checking this installation and a fresh tree.

## Confined output controls

Start with the one-target fixture and a matching installed profile. Run
the ordinary check before each build. These trees must pass capture and
checking so the test reaches the [output rule](../../../../spec/05-tooling.md#names-and-confinement).
The [target root check](../../../../../crates/vibra-workspace/src/snapshot.rs)
allows a leading dot in a directory above a module. Keep the file name
`main.vib` and the entry atom unchanged.

| Variant | Input change | Expected build |
| --- | --- | --- |
| Equal | Move `src/app` to `.vibra-build` and update the target root | Refuse |
| Descendant | Make the same move to `.vibra-build/app` | Refuse |
| Unselected | Add an unselected library target with root `.vibra-build/auxiliary` | Refuse |
| Package | Add the local package below, even though the entry imports nothing from it | Refuse |
| Prefix only | Move the binary root to `.vibra-build-input/app` | Publish |
| Repeat | Rebuild the prefix-only project without deleting the first output | Publish another generation with the same workspace revision |

For the unselected variant add `{name: @helper kind: @lib root: ".vibra-build/auxiliary"}`.
For the package variant replace the dependency dictionary with
`["helper": {kind: @path path: ".vibra-build/helper"}]` and write this
project to `.vibra-build/helper/project.vibon`.

```vibon
{format: @project.v2 package: {name: "helper" version: "0.1.0"} targets: [{name: @helper kind: @lib root: "src"}] dependencies: [:]}
```

In either library root put `fn value returns n: U8 visibility @public do return 0u8 endfn`
in `value.vib`. Each refusal must preserve every input byte and create
no slot, lock or generation. Expect `@command.operationalFailure`, exit 3,
`unknown`, the checked revision, one unlocated `@tool.buildFileFailed`,
`@app`, the host triple and four null outputs. Move only the conflicting
directory and update the matching project field, then require success.
For the prefix control retain the first pair and compare its hashes
after the second build. Use a new project for each other row.

## Refusals

Each form below must leave the fresh output unselected. Use the common
`V2-TOOL-build-` prefix. The selector cases expect `@command.invalidInput`,
exit 2, no revision, no diagnostics and an empty payload. The invalid
source control distinguishes selection from source checking.

| Suffix | Change to the fixture |
| --- | --- |
| `ambiguous` | Omit the selector from the two-target case |
| `no-binary` | Use only a library with no entry, effects or grants |
| `library` | Make the second target a library and select it by name |
| `unknown` | Request `@absent` on the one-target tree |
| `malformed` | Pass `app` without the leading `@` |
| `selection-first` | Request `@absent` and replace the entry's return expression with `missing` |

For `V2-TOOL-build-check-error` use the same erroneous tree as
`selection-first` and change only the selector to `@app`. Require
`@command.diagnostics`, exit 1, a captured revision, `refuted` and
a failed build payload naming `@app` and the host triple. The ASCII
prefix ending in `return ` occupies 89 bytes. The seven bytes of
`missing` give the following expectation.

```toml
[expect]
verdict = "refuted"
commandResult = "@command.diagnostics"

[[expect.diagnostics]]
code = "@name.unknownSymbol"
level = "@error"
source = "src/app/main.vib"
span = { start = 89, end = 96 }
```

Across these eleven cases expect three accepted, seven refuted and
one unknown verdict. The three cells of `command build` in
[the gap inventory](../../../../../conformance/native-gaps.tsv)
stay open until the respective installed commands have been observed.

For `unsupported-triple` keep the valid one-target tree and use
`unlisted-vibra-platform`. Expect `@command.operationalFailure`, exit 3,
the captured revision, `@tool.unsupportedTarget` without a source location,
the selected target, the requested triple and four null output fields.
Keep the control that changes only the triple back to the host.

The existing [diagnostic matcher](../../../../../crates/vibra-conformance/src/runner.rs)
compares a source identifier only when the case supplies one. Also
mutate the driver response to name `src/app/main.vib` at `0..0` and
require the build adapter to reject it. The following case uses the
one-target tree.

```toml
id = "V2-TOOL-build-unsupported-triple"
rule = "V2-TOOL-build-unsupported-triple"
operation = "workspaceBuild"
profile = "nativeV1"

[inputs]
tree = "tree"
project = "tree/project.vibon"
triple = "unlisted-vibra-platform"

[expect]
verdict = "unknown"
commandResult = "@command.operationalFailure"

[[expect.diagnostics]]
code = "@tool.unsupportedTarget"
level = "@error"
span = { start = 0, end = 0 }
```

## Hosted observations

The [integration base](https://github.com/nahharris/vibra/actions/runs/52142373583)
at `6eb494a80` passed 13 checks. The first macOS job could not acquire
a runner. The [retry](https://github.com/nahharris/vibra/actions/runs/52142373583/job/161245010385)
passed 1,929 cases and 527 comparisons per executor before the public
build cases were added.

[Run 52143998387](https://github.com/nahharris/vibra/actions/runs/52143998387)
tested `1e31a1b46` with all three build cells still marked `gap`.
The [Windows lint failure](https://github.com/nahharris/vibra/actions/runs/52143392021/job/161237438139)
exposed errors in the CLI tests. The [next Linux lint run](https://github.com/nahharris/vibra/actions/runs/52143724364/job/161238496545)
caught a borrow across a mutation in the diagnostic control. Both
lint jobs passed after separating the borrow from the mutation.

The [host script](../../../../../.github/scripts/check-build.sh) ran
`cargo test --locked --offline -p vibra-cli -p vibra-schema --all-features`
in two parts on Ubuntu 26.04, with `--all-targets -- --show-output`
and then `--doc`. The [CLI and schema job](https://github.com/nahharris/vibra/actions/runs/52143998387/job/161239366244)
reported 425 CLI and 99 schema integration passes, with zero failures
or ignored tests in either set. It observed both approval states,
the separate and combined size refusals and the two selected identities
above. After release of the last reader, the CLI test found only the
current and previous generations. The relocated programs exited 0 and
7 with empty streams after removal of the installation and project.

The [Linux corpus](https://github.com/nahharris/vibra/actions/runs/52143998387/job/161239366264)
ran `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases --target x86_64-unknown-linux-gnu`.
All 1,940 cases passed, including 11 on `nativeV1`. The other profiles
contributed 181 reader, 873 static, 566 interpreter and 309 tooling
cases. Each executor matched 527 cases. The stepper and native executor
agreed across quotas and each yielded in 472 cases at quota one.

The [Linux host suite](https://github.com/nahharris/vibra/actions/runs/52143998387/job/161239366419)
reported 366 passes, 12 failures and one ignored test in the conformance
integration binary. Every failed comparison included exactly one extra
disagreement for `command build`. The native audit checked the Linux
installation. The other comparisons used a synthetic Windows column,
which cannot establish support on Windows.

The [Windows host suite](https://github.com/nahharris/vibra/actions/runs/52143998387/job/161239366367)
reported 365 passes, 12 failures and one ignored test. The extra
disagreement in each comparison was the Windows build cell, including
the audit of the installed command. Both hosts passed the public case
and warm reader cache controls. Both omitted the timing measurement
that requires an isolated run.

The [Windows](https://github.com/nahharris/vibra/actions/runs/52143998387/job/161239366431)
and [macOS](https://github.com/nahharris/vibra/actions/runs/52143998387/job/161239366222)
corpus steps passed the same command with `x86_64-pc-windows-msvc`
and `aarch64-apple-darwin`, respectively. Each exercised its own
installation. Both reported the same 1,940 passes, all 11 build
cases and 527 matches per executor as Linux. The macOS conformance
integration binary had 366 passes, the same 12 inventory failures and
one ignored timing test. Its native audit flagged the macOS build cell.
On that evidence the
[inventory](../../../../../conformance/native-gaps.tsv)
changes from one gap to zero per host across 411 rows. The sixth
field of the build row is now empty. The audit still inverts the
observed result and also checks for another command claiming the same
operation. The [parity table](../../../../../conformance/native-parity.tsv)
is unchanged.

### Installed programs

The [Windows](https://github.com/nahharris/vibra/actions/runs/52143998387/job/161239366325)
and [macOS](https://github.com/nahharris/vibra/actions/runs/52143998387/job/161239366222)
jobs ran the following focused CLI command. Each passed three library
and seven integration controls. Both observed the same approval states,
limit refusals, portable identities and relocated exits as Linux.

```sh
cargo test --locked --offline -p vibra-cli --all-features --lib --test it -- \
    build:: build_refusals:: installed_build:: standalone:: --show-output
```

The table gives distinct executable SHA-256 prefixes from the selected
two-target builds. The job logs contain the full digests. Each build
verified its own bytes against the selected manifest.

| Hosted image | `@app` (exit 0) | `@other` (exit 7) |
| --- | --- | --- |
| Ubuntu 26.04 `20261214.36` | `4370fd4dfda6` | `72cbf538012a` |
| Windows 2025 VS 2026 `20261213.340` | `38b86a510dcb`, `54bc04904b99` | `3b7f5ae068fa` |
| macOS 26 arm64 `20261215.0569` | `c249fa06d5b4`, `449c657e321c` | `2d941364f017` |

The repeated `@app` builds had one semantic identity across all three
hosts. Executable bytes varied on Windows and macOS. These trials do
not isolate the cause. [04](../steps/04.md) through [06](../steps/06.md)
require separate clean offline comparisons of both raw files.

### Driver and installation checks

The conformance jobs at `1e31a1b46` packaged the following system
archives for the public command. In each job the CLI installation
and the in-process test installation reported the same SHA-256.
The [platform pins](12-pinned-pair.md#independent-observations) apply
to the SDK, compiler and linker. The archive digest belongs to the
specific package under test.

| Job | System archive SHA-256 |
| --- | --- |
| [Linux](https://github.com/nahharris/vibra/actions/runs/52143998387/job/161239366419) | `6fabf11d798fe34142704d4142989060b441e22d8f201691dc17cafcf28c873a` |
| [Windows](https://github.com/nahharris/vibra/actions/runs/52143998387/job/161239366367) | `5ec1780b96546fd787e3f605499a8f4055ea5b087311f026968d0be91d70c108` |
| [macOS](https://github.com/nahharris/vibra/actions/runs/52143998387/job/161239366222) | `c56d8259ffbf8d0e1e2a392d7f442344adcfd12121e1b2dd342b86eb6099ca39` |

Each job passed all three [adapter controls](../../../../../crates/vibra-conformance/src/workspace_build/controls.rs).
They required an installed profile even for a selector refusal,
rejected a location on a driver error and rejected a different
generation's path or changed manifest layout. The
[dependency test](../../../../../crates/vibra-conformance/tests/it/architecture_boundary.rs)
and all six `driver::` tests passed on each platform. The controlled
driver tests use the harness archive for their link attempts and
repairs. They add no public build or parity cases.

### After inventory promotion

[Run 52146569882](https://github.com/nahharris/vibra/actions/runs/52146569882)
checks `0da92838e`, including the three supported cells and the
assertion that only `build` advertises `workspaceBuild`.
The [Linux CLI and schema job](https://github.com/nahharris/vibra/actions/runs/52146569882/job/161247497729)
again passed 425 and 99 integration tests respectively, including the
relocation and limit controls. The test for a host without a directory
driver printed `NOT RUN` because this host has one. The totals do not
establish coverage of that configuration.
The workflow was superseded before the three inventory audits finished
so the next run could also exercise the inferred binary after relocation.

[Run 52147747101](https://github.com/nahharris/vibra/actions/runs/52147747101)
at `5cb0f512b` includes the separate inferred-binary launch added in
`9878a2cd8`. The [Linux CLI and schema job](https://github.com/nahharris/vibra/actions/runs/52147747101/job/161251388948)
passed 426 CLI and 99 schema integration tests. The additional test
omitted both selectors, verified the pair, removed the installation and
project, and observed exit 0 with empty streams from the relocated file.
The two explicitly selected binaries again exited 0 and 7.

The [Windows host job](https://github.com/nahharris/vibra/actions/runs/52147747101/job/161251388733)
passed three selected CLI library tests and eight integration tests.
The inferred binary exited 0 after relocation. The explicit binaries
exited 0 and 7. All three had empty streams. The job also confirmed
both approval states and the native and output size refusals.

The [command control](../../../../../crates/vibra-cli/src/build/driver.rs)
first rejects an over-budget response and an error before selection.
It then injects an error after a real move, repeats with a damaged
executable and retries successfully. It checks the response and
the independently reopened slot separately. The [writer interruption
matrix](13-publication.md#publication-results-on-f7e0c2258) covers
process termination during publication. The CLI exposes no fault switch.

Windows and the [Linux host job](https://github.com/nahharris/vibra/actions/runs/52147747101/job/161251389115)
both exercised substitution of the verified executable and coordination
file. Linux also exercised output root substitution. Windows prevented
the rename, so its [writer test](../../../../../crates/vibra-build/tests/publication/writer.rs)
checked ordinary publication instead. Linux skipped the two case alias
retirement controls on its case-sensitive volume. Both hosts reported
the same pinned versions and archive digests as their earlier runs.

The [Windows](https://github.com/nahharris/vibra/actions/runs/52147747101/job/161251388959)
and [Linux](https://github.com/nahharris/vibra/actions/runs/52147747101/job/161251389041)
corpus jobs each passed 1,940 cases, including all 11 `nativeV1` cases, with zero failed,
unknown or unavailable. The interpreter, stepper and native executor
each matched all 527 execution cases.

The [inventory](../../../../../conformance/native-gaps.tsv) has 411 data
rows. Changing only the `command build` row moved each platform from
410 supported and one gap to 411 supported and zero gaps. The last
field of the row is empty. The [audit](../../../../../crates/vibra-conformance/tests/it/coverage/gaps.rs)
checks the host column against the installed CLI, then removes build
support in a copy and requires exactly one disagreement in that column.

The conformance integration suites passed
[378 tests on Linux](https://github.com/nahharris/vibra/actions/runs/52147747101/job/161251388840)
and [377 on Windows](https://github.com/nahharris/vibra/actions/runs/52147747101/job/161251388991).
Each reported zero failures, no filter and one ignored timing test
that requires an isolated run. The previous 12 mismatches on each
host are resolved.

The [macOS job](https://github.com/nahharris/vibra/actions/runs/52147747101/job/161251388505)
on image `20261215.0569.1` passed the corpus, native baseline and
workspace suites, including the inventory audit. Its three selected CLI
library tests and eight integration tests passed. The inferred binary
exited 0 after relocation. The explicitly selected binaries exited 0
and 7. All had empty streams. The job confirmed both approval states,
the size refusals and all three substitution controls. Its system
archive digest and pinned versions matched the earlier macOS run.

All 13 checks passed on `5cb0f512b`. The retained macOS log excerpt
covers the focused CLI and publication tests but omits the earlier
aggregate counts. The macOS counts under [hosted observations](#hosted-observations)
belong to `1e31a1b46`. The follow-up workflow prints the inventory
test result at the end of each host's suite and repeats the macOS
corpus totals from the same run. Reproducibility and release
qualification remain separate gates.

### Final verification

The [final workflow](https://github.com/nahharris/vibra/actions/runs/52153294511)
ran on `b10c49212`. GitHub cancelled the first [macOS attempt](https://github.com/nahharris/vibra/actions/runs/52153294511/job/161269024027)
before assigning a runner. The following observations come from the retry.

| Host | Installed inventory audit | Public build cases and full corpus | Relocated launches |
| --- | --- | --- | --- |
| Linux x86-64 | [378 passed, one ignored](https://github.com/nahharris/vibra/actions/runs/52153294511/job/161276843501) | [11 and 1,940 passed](https://github.com/nahharris/vibra/actions/runs/52153294511/job/161276822311) | [Explicit 0 and 7, inferred 0](https://github.com/nahharris/vibra/actions/runs/52153294511/job/161276821139) |
| Windows x64 | [377 passed, one ignored](https://github.com/nahharris/vibra/actions/runs/52153294511/job/161276816905) | [11 and 1,940 passed](https://github.com/nahharris/vibra/actions/runs/52153294511/job/161276829134) | [Explicit 0 and 7, inferred 0](https://github.com/nahharris/vibra/actions/runs/52153294511/job/161276843293) |
| macOS arm64 | [Inventory passed](https://github.com/nahharris/vibra/actions/runs/52153294511/job/161276775203) | [11 and 1,940 passed](https://github.com/nahharris/vibra/actions/runs/52153294511/job/161276775203) | [Explicit 0 and 7, inferred 0](https://github.com/nahharris/vibra/actions/runs/52153294511/job/161276775203) |

The 1,940 cases include the 11 public build cases. All hosts reported
zero failures, unknowns or unavailable cases. Each execution engine
matched all 527 cases per host with zero pending, unavailable or failed.
All 13 checks passed. [#507](https://github.com/nahharris/vibra/pull/507)
merged into M3 as `7259c882e`.
