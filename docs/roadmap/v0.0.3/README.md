# Vibra v0.0.3

**Planned pre-alpha release.** Vibra compiles the whole supported language to
native executables on Windows, Linux, and macOS, and `vibra build` ships. The
interpreter is the semantic reference and the engine of `run`, `test`, and
`eval`.

| Order | Milestone | Evidence |
| --- | --- | --- |
| M1 | [The whole language on native code](m1/README.md) | Every executable case agrees across the interpreter, the stepper, and a linked Windows executable. |
| M2 | [Three platforms](m2/README.md) | Real processes on Windows x64, Linux x86-64, and macOS arm64 match the interpreter, with no pending case. |
| M3 | [Build, distribution, and cutover](m3/README.md) | `vibra build` with a manifest, byte-identical rebuilds, a clean-machine install, and native execution as a qualified profile. |

## Design handoff

**Step breakdown open for review.** Start with the [user stories and design](design.md).
Resume decisions in the [contract queue](contracts.md). Use the
[implementation handoff](handoff.md) for accepted work. Track each PR in its milestone table.
The Nexus numbers map those steps back to the original packages.

| Planned integration branch | First assignment |
| --- | --- |
| [v0.0.3/m1](m1/README.md#step-table) | Review inherited M4 obligations and bound the native test process |
| [v0.0.3/m2](m2/README.md#step-table) | Settle eight-bit process outcomes before porting |
| [v0.0.3/m3](m3/README.md#step-table) | Freeze build provenance and publication |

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
[execution model](../execution.md) before its implementation begins. No gate
of this release is evidenced yet.
