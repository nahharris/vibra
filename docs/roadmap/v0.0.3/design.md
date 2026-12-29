# Native executables and the final syntax pass

M1 and M2 have exited. [Decision state](contracts.md) and
[delivery gates](README.md#release-gate) are tracked separately.

## Problem

A programmer can repair a project and prove that its tests pass under the
interpreter. The recipient still cannot run that program as a standalone
binary on any of the three promised platforms through the public build
command. Even a successful link would leave two questions unanswered.
Does the program mean the same thing, and can the recipient identify what
was built and which authority it requests?

## Solution

Keep the interpreter as the reference. Compare the same checked programs
through the stepper and actual linked processes before shipping a build
command. Deliver an executable and a reviewable manifest for a selected
target. A clean rebuild from identical inputs reproduces both. Startup
acquires fresh grants from approved recipes. Distribution transfers no
live authority.

## User stories

Each row states who benefits, the behavior they can check and the steps
responsible. See [M1](m1/README.md#step-table), [M2](m2/README.md#step-table),
[M3](m3/README.md#step-table) and [M4](m4/README.md#step-table) for the PRs and final evidence.

| ID | User outcome | Proof |
| --- | --- | --- |
| 1 | As a programmer I can trust arithmetic at the limits because division by zero returns the same typed error everywhere. | M1 03–08 |
| 2 | As a library author I can keep private invariants intact across construction, patterns and early returns. | M1 09–22, 63 |
| 3 | As a caller I can pass closures and interface values without losing captures, type choices or operand order. | M1 23–33, 68 |
| 4 | As a collection user I get stable key order, lazy adapters and a strict left fold even across yields. | M1 34–41 |
| 5 | As a test author I can distinguish a failed assertion, an unobservable value and a missing test run. | M1 42–46, 62 |
| 6 | As a grant issuer I can check that narrowing preserves shared limits and a yield never repeats a write. | M1 47–51, M2 06–07 |
| 7 | As a programmer I can await one stored plan twice and see each invocation check its own guards. | M1 52–59 |
| 8 | As a maintainer I can reproduce a disagreement by case, executor and quota and see the first differing field. | M1 01–03, 60–62, M2 04, 10 |
| 9 | As a CLI caller I can pass empty and Unicode arguments, pipe exact bytes and receive my program’s exit code on each target. | M2 01–05 |
| 10 | As an operator I can distinguish a controlled runtime limit from a deadline imposed by the test runner. | M1 02, M2 08–10 |
| 11 | As a builder I can correct an unsupported target or broken toolchain without mistaking stale output for a new build. | M2 11–12, M3 01, 12, 13, 02 |
| 12 | As a reviewer I can tell a changed build input from changed executable bytes and inspect the requested grants. | M3 01, 12, 02–03 |
| 13 | As a release engineer I can move a checkout, disconnect the network and reproduce both unsigned files. | M3 04–06 |
| 14 | As a recipient I can run the repaired program on clean Windows without the compiler, source or Rust. | M3 07 |
| 15 | As an agent I can still run tests and evaluate expressions without a linker, and discover which commands actually ship. | M3 02, 08–10 |
| 16 | As a release reviewer I can reject a missing platform even when every other job passes. | M1 60, 64–67, M2 13, M3 09–11 |
| 17 | As a programmer I can tell a type, binding, application and control form apart from a short example. | M4 01, 03–05 |
| 18 | As a tool author I can read the same data shapes in source and persistent files and reproduce canonical bytes. | M4 01–02, 06 |
| 19 | As an agent I can read, write and repair an unseen program without silently changing evaluation order. | M4 03–06 |

## Implementation decisions

The [M4 draft](m4/surface.md) incorporates [two decision rounds](contracts.md#syntax-review)
and [benchmark-based vocabulary choices](contracts.md#keyword-decisions).
The owner approved the [enum design](m4/enums.md), [final decisions](contracts.md#final-syntax-decisions)
and test boundaries for one integration PR. The active specification still governs
the compiler.

Use the [glossary](../../../GLOSSARY.md) for the distinctions between
prepared inputs, delivered bytes and authority. Keep the [Nexus pipeline](../nexus/design.md)
and the five transfers. The owner accepted these test seams. The proposed modules have
responsibilities expressed from each caller’s perspective.

| Caller and module | What the caller supplies and receives | What stays private and why |
| --- | --- | --- |
| Runner → differential execution | One executable case and the required executor matrix yield comparisons or a named missing observation. | World cloning, quotas, process deadlines, framing and first differences belong together. The caller cannot accidentally compare a world with its own mutated state. |
| Driver → checked preparation | A closed snapshot and selection yield one checked root, its origins and binding evidence, or a diagnostic. | Resolution, reachable symbols and revision pairing stay together. A caller cannot mix a new policy with an earlier check. |
| Preparation → native compilation | An immutable checked root and explicit target settings yield verified code and its descriptor or a whole-program refusal. | The verifier guards slot ownership and bounds. The generator never selects tools or reads workspace files. |
| Dispatcher → broker | An invocation, grant and request yield a typed completion or a classified failure. | The broker owns scope, shared budgets and submission state. Real and scripted adapters share this seam. No caller infers permission to retry from a missing reply. |
| CLI → build driver | A prepared target and selected platform yield the selected generation's executable path and manifest or a diagnostic. | The driver owns both producing the pinned pair (12) and publishing it (13). Only the publisher can confirm that a reader can reopen the pair. |
| Launcher → admission | Embedded requirements and the actual runtime profile yield admission or refusal before startup. | Check ABI, symbols, origins and policy once. A replacement sidecar cannot change the executable’s authority. |

### Distinct execution roots

Preserve the system entry for a binary. For harness builds, distinguish
a checked expression, a selected test set and a prepared workspace run.
Each carries only the evidence valid for that root. Share verification,
origins, resource accounting and admission. Do not manufacture an ExitCode
program for an expression or make the public launcher accept test data.

The private observation protocol needs a version and an explicit ending.
A completed execution can have a value, a run document, a test report or a
specified failure without a result. Validate the expected operation, status,
diagnostics, dispatch evidence and absence or presence of the payload.
Compare diagnostic identity, level and origin without scraping stderr.
The system archive never accepts a test world, quota or alternate root.

### Publication and identity

The driver binds the original snapshot to the prepared result. It records
claim and witness evidence for the entry and its transitive dependencies,
records tool inputs and hashes the linked bytes. A reader selects one
verified generation. The command returns the executable path within it.
Preserve the last valid generation through replacement and reject mixed
pairs during recovery. [C4.2](contracts.md#c4-build-record-and-publication)
tracks the remaining wire and recovery decisions. The
[identity matrix](m3/README.md#identity-checks) distinguishes a policy edit
that changes the revision from a change in executable bytes.

## Testing decisions

The [notation study](m4/study/README.md) compares short first responses.
The [M4 gate](m4/README.md#exit-evidence) additionally requires compiler,
repair and distribution evidence for the chosen grammar.

Prefer the existing corpus runner for language behavior and a launched
system process for distribution. Use the [M4 agreement](../v0.0.2/m4/exit.md)
as prior art and retain independent expectations for shared code.

| Scenario | Highest useful test seam | What would falsify the claim |
| --- | --- | --- |
| An accepted program exhausts memory | Corpus runner, all executors | A missing frame passes because no value was expected, or a complete expected host event counts as missing. |
| A write yields on completion | Scripted broker through the runner | Two submissions with identical final file bytes. Count submissions independently. |
| An invalid resume index or forged handle | Verifier or broker directly | Source cannot express the fault. The injected input reaches a driver or causes allocation before bounds checks. |
| A grant is refused before entry | Real system process and independent harness evidence | A sentinel file is created, or an acquisition failure becomes optional absence. |
| An unknown linker is selected | Controlled driver adapter, then the installed CLI | A fallback silently links with a different tool or exposes stale output. |
| A relocated offline checkout | Two isolated build invocations | Either file differs before signing, even when the program runs identically. |

A stepper mismatch helps localize a fault. Shared lowering, observation
and broker code can make two executors agree on the same defect. Keep
hand-derived witnesses and test the original externally observable
behavior when a module moves.

## Out of scope

The [release exclusions](README.md#not-in-this-release) apply. This
design adds no public test launcher, authority-restoring serialization,
MCP build command or cross-compilation promise.
