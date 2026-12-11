# v0.0.2 M4: first native slice

**Planned.** One slice of the new checked language runs as a linked native
executable and agrees with the interpreter. This is the handoff to
[v0.0.3](../../v0.0.3/README.md), not the native release.

## Scope

- Reconcile the existing lowering, execution IR, verifier, stepper, code
  generation, bridge, runtime archive, and Windows linking with the
  contracts frozen in M0, following the [Nexus plan](../../nexus/README.md).
- Lower one vertical slice that contains: a guard with a consequence, a
  discharged bare guard that leaves no code, a plan built once and awaited
  twice, one scoped file operation through a bound grant, startup
  acquisition, and an `ExitCode` result.
- Produce the portable semantic inputs of that slice directly from a closed
  snapshot, in the form the build manifest of v0.0.3 will record.
- Record, per feature and platform, what the native path does not yet
  support.

Work that depends only on M0's contracts may start before M3 ends. This
milestone's gate is claimed after M3's.

## Exit evidence

- The interpreter, the reference stepper, and the linked Windows executable
  agree on result, exit code, and audit trace for the slice, with the
  scheduler quota at one step and unbounded.
- No host operation is submitted twice.
- The gap inventory.

## Not in this milestone

`vibra build`, Linux and macOS, and the full language on native code.

## Design

The [architecture](architecture.md) says what each native crate is and
becomes, where each mechanism lives, why the three executors agree, how
one case reaches the three, and what can go wrong. The
[questions](spec-questions.md) hold what the chapters leave open, each
with a recommended answer the plan is written against; eight are Hannah's.

Three decisions shape the steps:

- every host operation of every executor passes the one broker, so
  authority is shared code and never compared;
- admission, startup, the entry, release, and the `@targetRun.v2` document
  are one function, parameterised by the executor;
- the stepper and generated code run on one context through one set of
  transfers, and differ only in what implements a step.

## Step table

A step is `planned`, `in progress`, or `landed`. The status column is edited
on the integration branch when a step merges, never on a step's own branch.
"Can run in parallel with" lists the steps that are neither before nor after
this one in the dependency graph; no two of them own one file.

| Id | Name | Kind | Depends on | Can run in parallel with | Crates touched | Files owned | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 01 | [spec-batch](steps/01-spec-batch.md) | infrastructure | — | — | none (`docs/spec`, `docs/roadmap/v0.0.2/m4`) | [list](steps/01-spec-batch.md#files-owned) | planned |
| 02 | [exec-vocabulary](steps/02-exec-vocabulary.md) | infrastructure | 01 | 03, 04, 06, 08 | `vibra-exec`, `vibra-lower`, `vibra-nexus-eval`, `vibra-codegen`, `vibra-build`, `vibra-nexus-bridge` (its tests), `vibra-conformance` | [list](steps/02-exec-vocabulary.md#files-owned) | planned |
| 03 | [launch-seam](steps/03-launch-seam.md) | infrastructure | 01 | 02, 04, 05, 06, 07 | `vibra-ir`, `vibra-host`, `vibra-workspace` | [list](steps/03-launch-seam.md#files-owned) | planned |
| 04 | [harness-seam](steps/04-harness-seam.md) | infrastructure | 01 | 02, 03, 05, 07 | `vibra-conformance`, `conformance` | [list](steps/04-harness-seam.md#files-owned) | planned |
| 05 | [nexus-rebase](steps/05-nexus-rebase.md) | infrastructure | 02 | 03, 04, 06, 08 | `vibra-nexus`, `vibra-nexus-eval`, `vibra-nexus-bridge`, `vibra-codegen`, `vibra-build`, `vibra-conformance` | [list](steps/05-nexus-rebase.md#files-owned) | planned |
| 06 | [slice-fixture](steps/06-slice-fixture.md) | vertical | 04 | 02, 03, 05, 07 | `conformance`, `vibra-workspace` (two tests) | [list](steps/06-slice-fixture.md#files-owned) | planned |
| 07 | [native-graph](steps/07-native-graph.md) | infrastructure | 05 | 03, 04, 06, 08 | `vibra-exec`, `vibra-lower`, `vibra-nexus`, `vibra-nexus-eval`, `vibra-codegen`, `vibra-nexus-bridge`, `vibra-build`, `vibra-conformance`, `vibra-ir-v1`, `vibra-host-v1`, `vibra-native-v1`, `vibra-diagnostics-v1`, `vibra-syntax-v1` | [list](steps/07-native-graph.md#files-owned) | planned |
| 08 | [build-identity](steps/08-build-identity.md) | vertical | 03, 06 | 02, 05, 07 | `vibra-workspace` | [list](steps/08-build-identity.md#files-owned) | planned |
| 09 | [review-rebase](steps/09-review-rebase.md) | evidence | 06, 07, 08 | — | none | [list](steps/09-review-rebase.md#files-owned) | planned |
| 10 | [fix-rebase](steps/10-fix-rebase.md) | evidence | 09 | — | `vibra-exec`, `vibra-lower`, `vibra-nexus`, `vibra-nexus-eval`, `vibra-codegen`, `vibra-nexus-bridge`, `vibra-build`, `vibra-host`, `vibra-workspace`, `vibra-conformance`, `conformance` | [list](steps/10-fix-rebase.md#files-owned) | planned |
| 11 | [lower-core](steps/11-lower-core.md) | vertical | 10 | 12, 13, 14, 15, 16, 17, 18, 20, 21, 22, 23 | `vibra-lower` | [list](steps/11-lower-core.md#files-owned) | planned |
| 12 | [ir-intrinsics](steps/12-ir-intrinsics.md) | vertical | 10 | 11, 13 | `vibra-exec`, `vibra-nexus`, `vibra-nexus-eval` | [list](steps/12-ir-intrinsics.md#files-owned) | planned |
| 13 | [launch-data](steps/13-launch-data.md) | vertical | 10 | 11, 12, 14, 15, 16, 17, 19, 21 | `vibra-host` | [list](steps/13-launch-data.md#files-owned) | planned |
| 14 | [gen-intrinsics](steps/14-gen-intrinsics.md) | vertical | 12 | 11, 13, 15, 17, 21 | `vibra-codegen`, `vibra-nexus-bridge` | [list](steps/14-gen-intrinsics.md#files-owned) | planned |
| 15 | [ir-grants](steps/15-ir-grants.md) | vertical | 12 | 11, 13, 14, 19 | `vibra-ir`, `vibra-exec`, `vibra-nexus`, `vibra-nexus-eval` | [list](steps/15-ir-grants.md#files-owned) | planned |
| 16 | [gen-grants](steps/16-gen-grants.md) | vertical | 14, 15 | 11, 13, 17, 19, 21 | `vibra-codegen`, `vibra-nexus-bridge` | [list](steps/16-gen-grants.md#files-owned) | planned |
| 17 | [ir-plans](steps/17-ir-plans.md) | vertical | 15 | 11, 13, 14, 16, 18, 19, 23 | `vibra-ir`, `vibra-exec`, `vibra-nexus`, `vibra-nexus-eval` | [list](steps/17-ir-plans.md#files-owned) | planned |
| 18 | [descriptor-admission](steps/18-descriptor-admission.md) | vertical | 13, 16 | 11, 17, 19, 21 | `vibra-codegen`, `vibra-nexus-bridge`, `vibra-build` | [list](steps/18-descriptor-admission.md#files-owned) | planned |
| 19 | [lower-guards](steps/19-lower-guards.md) | vertical | 11, 14 | 13, 15, 16, 17, 18, 20, 21, 22, 23 | `vibra-lower` | [list](steps/19-lower-guards.md#files-owned) | planned |
| 20 | [gen-plans](steps/20-gen-plans.md) | vertical | 17, 18 | 11, 19, 21, 23 | `vibra-codegen`, `vibra-nexus-bridge` | [list](steps/20-gen-plans.md#files-owned) | planned |
| 21 | [ir-host](steps/21-ir-host.md) | vertical | 17 | 11, 13, 14, 16, 18, 19, 20, 23, 24 | `vibra-exec`, `vibra-nexus`, `vibra-nexus-eval` | [list](steps/21-ir-host.md#files-owned) | planned |
| 22 | [gen-host](steps/22-gen-host.md) | vertical | 20, 21 | 11, 19, 23, 24 | `vibra-codegen`, `vibra-nexus-bridge` | [list](steps/22-gen-host.md#files-owned) | planned |
| 23 | [launcher](steps/23-launcher.md) | vertical | 18 | 11, 17, 19, 20, 21, 22, 24, 25 | `vibra-nexus-bridge`, `vibra-build` | [list](steps/23-launcher.md#files-owned) | planned |
| 24 | [lower-plans](steps/24-lower-plans.md) | vertical | 19, 20 | 21, 22, 23 | `vibra-lower` | [list](steps/24-lower-plans.md#files-owned) | planned |
| 25 | [lower-host](steps/25-lower-host.md) | vertical | 22, 24 | 23 | `vibra-lower` | [list](steps/25-lower-host.md#files-owned) | planned |
| 26 | [build-pipeline](steps/26-build-pipeline.md) | vertical | 08, 23, 25 | — | `vibra-build` | [list](steps/26-build-pipeline.md#files-owned) | planned |
| 27 | [archive-link](steps/27-archive-link.md) | vertical | 26 | — | `vibra-build` | [list](steps/27-archive-link.md#files-owned) | planned |
| 28 | [review-semantics](steps/28-review-semantics.md) | evidence | 25, 27 | — | none | [list](steps/28-review-semantics.md#files-owned) | planned |
| 29 | [fix-semantics](steps/29-fix-semantics.md) | evidence | 28 | — | `vibra-ir`, `vibra-exec`, `vibra-lower`, `vibra-nexus`, `vibra-nexus-eval`, `vibra-codegen`, `vibra-nexus-bridge`, `vibra-build`, `vibra-host` | [list](steps/29-fix-semantics.md#files-owned) | planned |
| 30 | [stepper-executor](steps/30-stepper-executor.md) | vertical | 29 | — | `vibra-conformance`, `conformance` | [list](steps/30-stepper-executor.md#files-owned) | planned |
| 31 | [native-executor](steps/31-native-executor.md) | vertical | 30 | — | `vibra-conformance`, `conformance` | [list](steps/31-native-executor.md#files-owned) | planned |
| 32 | [submission-evidence](steps/32-submission-evidence.md) | evidence | 31 | 33 | `vibra-conformance` | [list](steps/32-submission-evidence.md#files-owned) | planned |
| 33 | [gap-inventory](steps/33-gap-inventory.md) | evidence | 31 | 32 | `vibra-conformance`, `conformance` | [list](steps/33-gap-inventory.md#files-owned) | planned |
| 34 | [review-breadth](steps/34-review-breadth.md) | evidence | 32, 33 | — | none | [list](steps/34-review-breadth.md#files-owned) | planned |
| 35 | [fix-breadth](steps/35-fix-breadth.md) | evidence | 34 | — | `vibra-exec`, `vibra-lower`, `vibra-nexus`, `vibra-nexus-eval`, `vibra-codegen`, `vibra-nexus-bridge`, `vibra-build`, `vibra-host`, `vibra-conformance`, `conformance` | [list](steps/35-fix-breadth.md#files-owned) | planned |
| 36 | [agreement-registration](steps/36-agreement-registration.md) | evidence | 35 | — | none | [list](steps/36-agreement-registration.md#files-owned) | planned |
| 37 | [agreement-run](steps/37-agreement-run.md) | evidence | 36 | — | none | [list](steps/37-agreement-run.md#files-owned) | planned |
| 38 | [m4-exit](steps/38-m4-exit.md) | evidence | 37 | — | `vibra-conformance` | [list](steps/38-m4-exit.md#files-owned) | planned |

### How the steps run

Step 01 applies the specification batch alone. Then the work runs in five
lanes, at most three implementation steps at a time, between three review
gates.

- **Runtime lane:** the execution IR, its verifier, the runtime, and the
  stepper: the move off the old contracts, then the first half of each
  instruction. Steps 02, 05, 07, 12, 15, 17, 21.
- **Generator lane:** the generator and the bridge: the second half of
  each instruction, the descriptor and admission, the launcher and the
  first link. Steps 14, 16, 18, 20, 22, 23.
- **Lowering lane:** the checked forms of the slice, in four steps. Steps
  11, 19, 24, 25.
- **Launch and build lane:** the launch sequence, the portable semantic
  inputs, the launch record, the pipeline, and the linked fixture. Steps
  03, 08, 13, 26, 27.
- **Harness lane:** the comparison harness, the fixture, the two native
  executors, the submission evidence, and the gap inventory. Steps 04,
  06, 30, 31, 32, 33.
- **Gates and exit:** the rebaseline gate (09, 10), the semantics gate
  (28, 29), the breadth gate (34, 35), and the registered agreement (36,
  37, 38).

Before the first gate nothing native runs: steps 02 and 05 change types
and delete, each landing green alone because it owns every file its
retyping breaks, step 07 deletes the old crates and sets every dependency
edge the two did not, and beside them the launch sequence moves (03), the
harness and its inventory appear with one executor (04), the nine cases
are written and pass on the interpreter (06), and the build identity is
formed (08). The cases exist before any lowering, so no expectation can
follow an executor; the first gate reads each of their hand-derived
fields against its chapter sentence.

Between the first and the second gate each instruction lands in two
steps, runtime half first; the tree stays green between the halves
because the generator rejects, by name, a kind it does not yet emit, and
the lowering emits only kinds both halves hold. The generator's test of
that reads the kinds and one example program of each from `vibra-exec`, so
it covers a kind the runtime half has just added and its source does not
change. A runtime half only adds:
it changes the signature of no public item the generator or the bridge
names, so the generator lane's crates build unchanged beside it. A lane
never edits another lane's files: no step after 07 edits a manifest, the
bridge is split by file between the generator steps and the launcher
(23), which owns the crate's root from step 14 on, and the lowering has a
crate to itself. No step needs, to complete at its own
merge point, anything a later or parallel step provides: the lowering of
guards (19) waits for both halves of the intrinsic it calls, the lowering
of plans (24) and of host members (25) for both halves of theirs, the
launcher (23) for admission (18), and the pipeline (26) for the launcher,
the whole lowering, and the build identity. The first executables link in
step 23, from two hand-built programs, one that returns and one that
traps, so that linking and the trap's status are proven before the
lowering is complete; the fixture links in step 27.

After the second gate the graph is narrow by design: the stepper is
compared first (30), then the executable (31), then the submission
evidence (32) and the gap inventory (33) side by side, then the third
gate. Steps 36 to 38 are serial: the agreement is registered, run, and
recorded.

### Suggested order

A suggested order that respects the table, one triple per line; a slot
takes the next ready step of any lane:

| First | Second | Third |
| --- | --- | --- |
| 01 | — | — |
| 02 | 03 | 04 |
| 05 | 06 | — |
| 07 | 08 | — |
| 09 | — | — |
| 10 | — | — |
| 12 | 11 | 13 |
| 15 | 14 | — |
| 17 | 16 | 19 |
| 21 | 18 | — |
| 20 | 23 | — |
| 22 | 24 | — |
| 25 | — | — |
| 26 | — | — |
| 27 | — | — |
| 28 | — | — |
| 29 | — | — |
| 30 | — | — |
| 31 | — | — |
| 32 | 33 | — |
| 34 | — | — |
| 35 | — | — |
| 36 | — | — |
| 37 | — | — |
| 38 | — | — |

## Scope and steps

| Scope item | Steps |
| --- | --- |
| Reconcile the lowering, the execution IR, the verifier, the stepper, code generation, the bridge, the runtime archive, and Windows linking with the M0 contracts | 02, 05, 07 (the move off the old contracts); 03 (the one launch sequence); 18 (the descriptor and admission); 23 (the launcher, the two archives, the first link); gate 09, 10 |
| The slice: a guard with a consequence | 06 (the cases), 12, 14 (the predicate's intrinsic), 19; gate 28, 29 |
| The slice: a discharged bare guard that leaves no code | 19 |
| The slice: a plan built once and awaited twice | 06, 17, 20, 24; gate 28, 29 |
| The slice: one scoped file operation through a bound grant | 06, 15, 16, 21, 22, 25; gate 28, 29 |
| The slice: startup acquisition | 03, 13, 18, 23, 25 |
| The slice: an `ExitCode` result | 11, 15, 23, 27 |
| The portable semantic inputs, from a closed snapshot | 08; 26 (the symbols compared with the lowered program's) |
| What the native path does not support, per feature and platform | 04 (the parity inventory), 11 (the closed refusal list), 26 (the refusal as a diagnostic), 33 (the gap inventory); gate 34, 35 |
| The exit | 30, 31, 32 (the evidence); 36, 37, 38 (registered, run, recorded) |

| Step | Scope item or purpose |
| --- | --- |
| 01 | the sentences the ruled questions add to chapters 04 to 07 |
| 02 | reconcile: the execution IR, the lowering's skeleton, and their dependants on the vocabulary of `vibra-ir`; the kind lists that let an instruction land in two steps |
| 03 | reconcile: one launch sequence and one writer of `@targetRun.v2`, called by `vibra run` |
| 04 | the comparison harness with one executor, the parity inventory, the M4 table of the coverage audit |
| 05 | reconcile: the runtime and the bridge on the shared arena, the two traps, and `HostContext` |
| 06 | the slice as nine cases, passing on the interpreter; each field derived by hand or recomputed by a test |
| 07 | reconcile: the old crates deleted, every remaining edge of the milestone set |
| 08 | the portable semantic inputs |
| 09, 10 | the review gate of the rebaseline and the seams, and its fixes |
| 11 | the slice: values, bindings, constructions, patterns, direct calls, returns; the closed refusal list |
| 12 | the slice: the intrinsic instruction, runtime half |
| 13 | startup: the launch record and its decoder |
| 14 | the slice: the intrinsic instruction, generator half; the routine table and the closed imports |
| 15 | the slice: an entry with parameters and the sealed grant, runtime half; the run of an entry |
| 16 | the slice: an entry with parameters, generator half |
| 17 | the slice: plans and invocation ordinals, runtime half |
| 18 | reconcile: the descriptor and admission |
| 19 | the slice: guards with a consequence, the discharged bare guard, intrinsic calls |
| 20 | the slice: plans, generator half |
| 21 | the slice: the Host transfer through the broker, runtime half |
| 22 | the slice: the Host transfer, generator half; every kind has its four parts |
| 23 | reconcile: the launcher on the launch sequence, one status table for both profiles, the two archives, the first linked executables, one of which traps |
| 24 | the slice: procedures, plans, and `await` |
| 25 | the slice: host members and the entry's leaves; the fixture lowers whole |
| 26 | the build pipeline and its four diagnostics |
| 27 | the fixture as linked executables; the platform's reason line |
| 28, 29 | the review gate of the instructions, the lowering, the launcher, and the pipeline, and its fixes |
| 30 | the exit: the stepper compared, at both quotas, with the interpreter compared once |
| 31 | the exit: the linked executable compared, at both quotas |
| 32 | the exit: no host operation is submitted twice |
| 33 | the exit: the gap inventory |
| 34, 35 | the review gate of the comparison and the inventories, and its fixes |
| 36 to 38 | the agreement registered, run, and recorded; the exit record |

## Exit clauses

| Exit clause | Steps that produce it | Recorded by |
| --- | --- | --- |
| the interpreter, the reference stepper, and the linked Windows executable agree on result, exit code, and audit trace for the slice | 06 (the nine cases and their expectations), 04 (the comparison), 30 and 31 (`differential::slice_agrees`), 27 (`ATK-native-exit-status-linked`, the process's status) | 37, 38 |
| with the scheduler quota at one step and unbounded | 30 (`ATK-stepper-quota-invariance`), 31 (`ATK-native-quota-invariance`) | 37, 38 |
| no host operation is submitted twice | 21 (`ATK-native-commit-after-advance`), 06 (`V2-RUNTIME-slice-limit-exact`), 32 (`ATK-native-submit-once-quota-one`, `ATK-native-yield-every-checkpoint`) | 37, 38 |
| the gap inventory | 04 (`ATK-parity-inventory-complete`), 33 (`ATK-native-gaps-complete`) | 38 |

## Plan validation

The plan is checked by a script over the guides, the architecture, the
questions, the owner table, this README, the Nexus plan, and the tree. It
reports:

- 38 guides, each with every required section;
- every dependency points to an earlier step, so the graph is acyclic;
- 57 pairs of steps can run in parallel, and no pair owns one file;
- the step table above equals the guides, row by row, and the suggested
  order schedules every step once, at most three to a line, each after
  its dependencies and beside steps it can run with;
- every diagnostic and result code cited is in the registry of the
  diagnostics chapter or the result tables of the tooling chapter; the
  questions propose none;
- each of the 284 `path:line` entries of the entry-point tables exists and
  holds the symbol named beside it;
- every package named with `-p` is known to `cargo metadata --offline`,
  every crate a guide owns a file of is named on its `Crates` line, and no
  guide runs the test suite of the whole workspace;
- each of the 63 case and attack ids is a row of exactly one guide and
  names no case that the corpus already has;
- each of the 31 invariants of the agreement argument has at least one
  case, and each such id is a row of the step the table names;
- every M4 row of the owner table names ids a guide defines;
- every step is named by a scope or exit row above;
- every sentence a guide quotes from a chapter or a roadmap document is in
  it word for word;
- every relative link and its anchor resolve, and every document is in
  the form the roadmap requires.