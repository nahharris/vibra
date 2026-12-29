# Vibra v0.0.3

**Pre-alpha, M3 qualification and M4 design.** M1 and M2 established native parity for
the executable corpus on Windows, Linux and macOS. The public
[`vibra build` command](../../manual/projects.md#build-a-native-executable)
produces a native executable and its manifest for the current host.
The interpreter is the semantic reference and runs `run`, `test` and `eval`.

| Order | Milestone | Evidence |
| --- | --- | --- |
| M1 | [The whole language on native code](m1/README.md) | [Exited](m1/exit.md) with parity across the interpreter, stepper and linked Windows processes. |
| M2 | [Three platforms](m2/README.md) | [Exited](m2/exit.md) with 527 executable cases matched on each of Windows x64, Linux x86-64 and macOS arm64. |
| M3 | [Build, distribution, and cutover](m3/README.md) | `vibra build` with a manifest, byte-identical rebuilds, a clean-machine install, and native execution as a qualified profile. |
| M4 | [Final Vibra and VIBON syntax pass](m4/README.md) | Open. [Owner decisions](contracts.md#syntax-review) and [keyword experiments](m4/keywords/README.md) inform the [draft](m4/surface.md). The [enum proposal](m4/enums.md), remaining contracts and step review are pending. |

## Design handoff

Use the [contract queue](contracts.md) for the build and qualification
decisions on `v0.0.3/m3`. The [M3 table](m3/README.md#step-table)
tracks blockers and evidence. See the [design](design.md) for user outcomes
and the [handoff](handoff.md) for the baseline and checks.

## Starting point

[v0.0.2](../v0.0.2/README.md) supplies the language on the interpreter, with
its contracts frozen in M0, and one native slice in M4: a guard with a
consequence, a plan, a scoped file operation through a grant, startup, and
the `ExitCode` entry, linked on Windows. This release widens that slice to
the whole language and to three platforms.

The [Nexus plan](../nexus/README.md) holds the design and the work packages.
It cannot override the [specification](../../spec/00-charter.md).

The [M4 exit record](../v0.0.2/m4/exit.md) identifies the measured slice,
unavailable paths and remaining audits. Recheck after final v0.0.2 tweaks.

Source files and immutable snapshots stay the authority. The portable
identity of a build is computed from a closed snapshot with its pinned
dependencies and its claim, witness, and policy identities. No published
store or code database is involved.

## Supported targets

| Platform | Triple | Object and link |
| --- | --- | --- |
| Windows x64 | `x86_64-pc-windows-msvc` | PE/COFF; MSVC linker and Windows SDK, discovered explicitly and pinned |
| Linux x86-64 | `x86_64-unknown-linux-gnu` | ELF; a pinned compiler driver and link environment |
| macOS arm64 | `aarch64-apple-darwin` | Mach-O; a pinned Apple SDK and compiler driver |

Windows comes first in engineering order. A target is qualified only by
running on it: emitting an object for another platform is not evidence. An
unsupported target or toolchain gives one of the `@tool.*` diagnostics, never
a silently chosen host target.

## Release gate

**Syntax.** Review the entire source and data grammar before release.
Record the chosen spellings and exclusions, align the active specification,
implementation, tooling, manual and corpus, and qualify the resulting
release inputs. [M4](m4/README.md#exit-evidence) adds this gate. Its
design and experiments may overlap M3 qualification.

**Parity.** For the complete supported executable profile, the interpreter,
the stepper, and native code agree on canonical results, typed errors, test
outcomes, source origins, startup records, and the order of completed audit
events. Expectations are written from the specification, independently of
any executor's output. Every native comparison runs twice, with an
unrestricted scheduling quota and with a quota of one; yielding must neither
repeat a host action nor change an observation.

**A real program.** The release program of v0.0.2 is created, inspected,
repaired, checked, tested, built, distributed, and run on a clean Windows
machine, with its arguments, streams, scoped files, required and optional
grants, typed failures, and exit code. A run in a development interpreter is
not distribution evidence.

**No gaps.** M2 and M3 need zero pending cases on all three targets, both
suites, schema validation, and the repair and approval regressions of
v0.0.2. A case that is unsupported or was not run is a gap.

If a platform cannot qualify, the release stays incomplete until the support
plan is changed on review. Readiness decides when native compilation ships;
it does not decide whether.

## Not in this release

A GPU or remote backend, a foreign function interface, a public
native-library ABI, cross-compilation as a product, a native debugger, an
optimizer beyond what parity needs, and any guarantee about service
recovery. Concurrency is [v0.0.4](../v0.0.4/README.md) and services are
[v0.0.5](../v0.0.5/README.md). Safety here is an obligation of a trusted
toolchain and runtime; it is not operating-system confinement of foreign
machine code.

Each milestone needs an approved contract and a step plan under the
[execution model](../execution.md) before its implementation begins.
The release requires both [M3's native audit](m3/steps/11.md) and
[M4's final review](m4/steps/06.md).
