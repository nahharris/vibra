# M4 exit record

The evidence that M4 meets the [exit evidence](README.md#exit-evidence) of
its README. Each line names the step, the row, and the recorded output that
shows it. The agreement ran at the freeze commit `9c2e6510` under the
[registration](evidence/agreement-registration.md) of step 36, and
[`evidence/agreement-run.md`](evidence/agreement-run.md) records it with the
whole output of every command in [`evidence/runs/`](evidence/runs/).

## Status

M4 has exited. The registered run's verdict is `agrees`: on Windows the
interpreter, the reference stepper, and the linked executable agree on the nine
cases of the slice, at a quota of one step and unbounded; on Linux and macOS
the interpreter and the stepper agree and each native line prints its reason.
No host operation is submitted twice. The gap inventory lists, per feature and
platform, what native code does not yet support, each row with its v0.0.3
owner.

The questions and findings left for the owner are listed in
[Open with the owner](#open-with-the-owner); none is an exit clause.

## Exit clauses

| Exit clause | Status | Steps and rows | Recorded output |
| --- | --- | --- | --- |
| the interpreter, the reference stepper, and the linked Windows executable agree on result, exit code, and audit trace for the slice | met: 45 of 45 lines `agrees` on Windows | 06 (the nine `V2-RUNTIME-slice-*` cases), 30 and 31 (`differential::slice_agrees`), 27 (`ATK-native-exit-status-linked`) | commands 5, 6, and 7 of [the run](evidence/agreement-run.md#windows): [`runs/windows-5.txt`](evidence/runs/windows-5.txt), [`runs/windows-6.txt`](evidence/runs/windows-6.txt), [`runs/windows-7.txt`](evidence/runs/windows-7.txt) |
| with the scheduler quota at one step and unbounded | met: each case agrees at both quotas on the stepper and on the executable | 30 (`ATK-stepper-quota-invariance`), 31 (`ATK-native-quota-invariance`), 32 (`a_native_run_is_held_to_its_quota`) | [`runs/windows-6.txt`](evidence/runs/windows-6.txt), [`runs/windows-7.txt`](evidence/runs/windows-7.txt) |
| no host operation is submitted twice | met: the five lists of each case hold the same dispatches, none twice | 21 (`ATK-native-commit-after-advance`), 06 (`V2-RUNTIME-slice-limit-exact`), 32 (`ATK-native-submit-once-quota-one`, `ATK-native-yield-every-checkpoint`, `ATK-native-exhaustion-kind`) | [No operation is submitted twice](evidence/agreement-run.md#no-operation-is-submitted-twice), from [`runs/windows-6.txt`](evidence/runs/windows-6.txt) |
| the gap inventory | met: `conformance/native-gaps.tsv`, 425 rows, bound to the code's lists | 04 (`ATK-parity-inventory-complete`), 33 (`ATK-native-gaps-complete`) | [`runs/windows-6.txt`](evidence/runs/windows-6.txt) (the tests of `coverage::gaps`); [The gap inventory](#the-gap-inventory) |

On Linux and macOS the run is attempt 3 of the workflow run
[49416273672](https://github.com/nahharris/vibra/actions/runs/49416273672),
whose tree is the freeze commit's: 27 lines agree and 18 say
`NOT RUN: no native target on this platform`, and the four registered jobs
pass on each. Their output is in [`evidence/runs/`](evidence/runs/), named by
platform and job.

## The agreement run

| Platform | Commands | Result |
| --- | --- | --- |
| Windows 11, Intel Core Ultra 7 155H, `rustc` 1.96.1 | the eight of the registration, in a new worktree at `9c2e65109d722744bcc0589c0be4127505ad2e48` | each exits 0 with its registered counts: `vibra-build` 43 passed; `vibra-conformance` 216 passed, 1 ignored; `differential` 38 passed; the corpus 1,747 passed, 19 matched on the stepper and on native code |
| Linux, `ubuntu-26.04` | `lint`, `test`, `test vibra-conformance`, `conformance corpus` | each passes; `native: missing (no native target on this platform)` |
| macOS, `macos-26-arm64` | the same | the same |

The record gives each command's wall time and peak memory, the CI job links,
and the two earlier attempts of the workflow run, which got no runner for the
macOS corpus job and are no part of the run.

## The gap inventory

`conformance/native-gaps.tsv` has one row per form, intrinsic, host operation,
interface, provider, operation, command, coverage item, test suite, and native
row of the parity inventory. Every Linux and macOS cell is `gap`. On Windows:

| Kind | Supported | Gap |
| --- | --- | --- |
| `form` | 27 | 23 |
| `intrinsic` | 2 | 240 |
| `hostOperation` | 11 | 6 |
| `interface` | 17 | 0 |
| `provider` | 17 | 0 |
| `operation` | 1 | 2 |
| `command` | 0 | 1 |
| `coverage` | 10 | 10 |
| `suite` | 0 | 20 |
| `nativeRow` | 0 | 38 |
| total | 85 | 340 |

| Owner | Rows | What it owes |
| --- | --- | --- |
| v0.0.3-m1 | 336 | the whole language on Windows: each of these rows is a gap there |
| v0.0.3-m2 | 88 | Linux and macOS: the 85 rows supported on Windows, and three that need a second platform or a host event (`nonTailRecursion`, `memoryHostEvent`, and the suite `the_output_path_may_contain_spaces_and_non_ascii`) |
| v0.0.3-m3 | 1 | `build`, the command |

The tests of `coverage::gaps` hold every row to the list its kind is taken
from, both ways: a form is supported exactly when the slice has it, a host
operation exactly when a program can perform it, and every gap has an owner.

## Coverage audit

`crates/vibra-conformance/tests/it/coverage/m4.rs` is M4's data table for the
one audit engine of `coverage.rs`. It reads the [owner table](../m0/owners.md),
the 31 rows of the [agreement argument](architecture.md), the diagnostic codes
the owner table gives M4, and the corpus. With every step of the
[step table](README.md#step-table) marked `landed`, it finds no row without its
test or case:

| Test | What it checks |
| --- | --- |
| `m4_coverage` | every M4 owner row, every M4 code, and every row I1 to I31: each `ATK-` identity a host test, each `V2-` identity a case, each host-only code the test that produces it |
| `m4_harness_step_rows_resolve_when_landed` | the rows of steps 01 and 04 resolve alone |
| `m4_audit_reports_gaps` | an invented owner row, two missing identities, and an invented row of the argument are each reported, all at once |
| `m4_audit_rejects_unannotated_atk_helper` | a function that is not a test does not hold an `ATK-` row |

The codes no case expects in this release, each with the host tests that
produce it: `@runtime.invalidCheckedProgram`, `@runtime.invalidHostValue`,
`@tool.unsupportedTarget`, `@tool.missingLinkTool`, `@tool.linkFailed`, and
`@tool.incompatibleArtifact`. No command of this release builds.

## What is not claimed

The non-claims of the [registration](evidence/agreement-registration.md#what-is-not-claimed),
unchanged:

- One slice: nine programs. Ten more cases of the corpus match on native code
  and are compared by command 8. Nothing is claimed of any other program.
- Executables on Windows x64 alone, linked with the MSVC tools of the machine.
- No `vibra build`: the pipeline runs under tests, and the command answers that
  it is unavailable.
- No reproducible executable. The object file is deterministic; the linked file
  is not claimed to be.
- Diagnostics are not compared on native code, since an executable writes them
  as text. For three matched cases that expect some, the document is compared
  and they are not.
- What only shared code decides (the launch sequence, the broker, the world, the
  writer of the document) is held by the hand-derived expectations and not by
  the agreement, as the [review](evidence/review-breadth.md#the-questions-of-the-step)
  says.
- No row that `conformance/native-gaps.tsv` marks `gap`: 340 of its 425 rows on
  Windows, and every row on Linux and macOS.

## What stays unavailable

`vibra build` answers `@tool.unavailable`. Linux and macOS have no native
target. Every form, intrinsic, host operation, and provider outside the slice
is a row of the gap inventory with its owner.

## Tabled findings

From the three review gates, each with its owner:

| Finding | Owner | Record |
| --- | --- | --- |
| F-07, `@git` dependencies | the release that admits them | [fix-rebase](evidence/fix-rebase.md#tabled-with-owners) |
| A-16, two fields of step 06's cases | Hannah | [fix-rebase](evidence/fix-rebase.md#tabled-with-owners) |
| Q-06, a diagnostic code for a file of the build that cannot be read or written | Hannah | [fix-semantics](evidence/fix-semantics.md#tabled-with-owners) |
| B-11, a check of the archive's age | v0.0.3-m3 | [fix-breadth](evidence/fix-breadth.md#tabled) |
| B-12, `pendingCleanup` | Hannah | [fix-breadth](evidence/fix-breadth.md#tabled) |
| A, the deadline of a native process | v0.0.3-m1 | [fix-breadth](evidence/fix-breadth.md#tabled) |

## Specification questions

Every [question](spec-questions.md) is ruled: Q1 to Q8 and Q26 by Hannah, Q9
to Q25 by the integrator.

### Open with the owner

- Q23, Q24, and Q25: ruled by the integrator while building and put to Hannah,
  each with the chapter sentence it changed.
- Q6 gives the line of a failed release "the same form" as a diagnostic, which
  starts with a code. No code exists for it, and chapter 06 calls it a line in
  the tool's log, so the launcher writes the text alone. The wording of Q6 or
  the launcher changes.
- Q-06 and B-12 above.

## Handoff to v0.0.3 M1

[v0.0.3 M1](../../v0.0.3/m1/README.md) widens the slice to the whole language.
It inherits:

| What | Files |
| --- | --- |
| the parity inventory and its test | `conformance/native-parity.tsv`, `crates/vibra-conformance/src/parity.rs` |
| the gap inventory, its rows the work list | `conformance/native-gaps.tsv`, `crates/vibra-conformance/tests/it/coverage/gaps.rs` |
| the launch record | `crates/vibra-host/src/launch_data.rs` |
| the descriptor and the admission table | `crates/vibra-nexus-bridge/src/admission.rs` |
| the launcher and its status table | `crates/vibra-nexus-bridge/src/launcher.rs` |
| the differential harness over three executors and two quotas | `crates/vibra-conformance/src/differential.rs`, `crates/vibra-conformance/tests/it/differential.rs`, `crates/vibra-conformance/tests/it/differential/submission.rs` |
| the two archives, `system` and `harness` | `crates/vibra-nexus-bridge`, built without and with the feature `harness` |
| the build pipeline and Windows linking | `crates/vibra-build/src/pipeline.rs` |
| the closed refusal list of the lowering | `crates/vibra-lower` |

It still owes the two written audits of its exit evidence: what the verifier
guarantees to the generator, and every `unsafe` block of the bridge with the
reason it is sound. M4 wrote neither.
