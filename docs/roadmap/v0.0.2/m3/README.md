# v0.0.2 M3: identity and repair loop

**Planned.** The services an agent needs to inspect, change, and retest a
project, over ordinary source files, on Windows, Linux, and macOS.

The design is in the [architecture](architecture.md), which opens with the
principle every edit decision is tested against: the tool restricts nothing
an agent may change; its safety is honesty. What the plan decides where the
specification is silent is in the [specification questions](spec-questions.md),
and the sentences those rulings change in the chapters are listed in the
[specification batch](spec-batch.md), which step 01 applies. Each step has
a guide under [steps/](steps/) that is the whole task of the agent that
implements it.

## Scope

- **Snapshots and identity.** Source files and pinned snapshots are the
  authority. Each declaration has its anchor identity; its claim (signature,
  contracts, effect row, members) and its witness (body) are hashed
  separately. A content-addressed store is at most a derived cache that can
  be deleted.
- **Pinned evidence.** Every captured file except the modules of the
  project's own targets, the entry's claim, the bindings, the selection, and
  the toolchain are pinned by an approval; an approval names what it
  approved and is void when any of them changes. A command presents a
  target's authority in plain terms before a run, so an approval names the
  authority it grants. Every plan reports the approvals it voids; a caller
  that pins an approval is refused what would void it.
- **Queries.** Read-only, bounded, versioned: declaration, references, type,
  contracts, effect row, grant requirements, and diagnostics at a position,
  an entity, or a slot. Results name the snapshot they describe.
- **Bounded evaluation.** Evaluate a pure function against a snapshot under
  stated limits. Exhaustion is an incomplete outcome, not a failure of the
  program.
- **Edits.** Replace, insert, or remove any slot of the tree: a
  declaration, a section, a `use`, a test, an `impl`, a module, a record or
  entry of the project file; several operations in one plan; one
  publication over every document the plan touches, recoverable after a
  crash. A preview reports every change of identity, row, ceiling, and
  approval. A stale revision is rejected.
- **Structured test results.** Failures carry spans, expected and actual
  encodings, and the audit trace; a test item has a work limit.
- **Reference documents.** The grammar tables, the diagnostic registry, the
  command inventory, the schemas, the syntax card, and the checked examples
  are answered by one command from the implementation's own tables; nothing
  generated is committed.

One workspace engine serves the CLI. The command names start from the
existing hierarchy; `query`, `eval`, `edit`, `approve`, `lint`, and
`reference` become available.

## Exit evidence

- The repair scenario of the [release gate](../README.md#release-gate), from
  a defect seeded by someone other than the author of the repair run.
- Rejections: stale edit, replaced test, changed policy, changed claim under
  an old approval.
- Every machine output validates against its schema, on the three platforms
  of the workflow.

## Not in this milestone

An authoritative code database, a publication workflow, persistent sessions
with live redefinition, MCP, and editor integrations.

## Design decisions

Each is recorded with its reason in the [architecture](architecture.md);
the list here is the index.

- The tool restricts nothing an agent may change. It computes and states
  what a change does, and refuses only a pin or an expected revision that no
  longer holds, a workspace state it cannot read, and an ill-formed
  operation ([the principle](architecture.md#the-principle);
  [Q1](spec-questions.md#q1-how-an-agent-changes-code),
  [Q10](spec-questions.md#q10-what-an-approval-refuses)).
- The edit surface is complete: every slot of the tree is a subject of
  `edit replace`, `edit insert`, and `edit remove`, and `edit plan` applies
  several operations as one; the project file and `@path` dependencies are
  editable ([Q1](spec-questions.md#q1-how-an-agent-changes-code),
  [Q44](spec-questions.md#q44-the-project-file-and-path-dependencies-under-the-tool),
  [Q48](spec-questions.md#q48-the-slot-subject-grammar)).
- The report is the tool's: `postconditions`, `voids`, and `documents` are
  computed from the snapshots before and after, never from the operations'
  text; a plan whose result the checker rejects is written with its
  diagnostics when the caller asks ([Q45](spec-questions.md#q45-writing-a-plan-the-checker-rejects),
  [Q49](spec-questions.md#q49-the-shape-of-the-report)).
- No new crate; one new edge, `vibra-workspace` → `vibra-fs-scope`, so the
  edit engine writes through the held workspace directory with the
  guarantees of the M2 drivers (architecture, section 1).
- Every shared file gets its seam in step 02; after it no M3 step owns a
  file another M3 step owns while both may run (section 1).
- Identities hash canonical content through the formatter's token stream
  and promise the equivalences of that normal form alone; the witness graph
  joins the resolver's references and the checker's checked edges; the
  revision alone hashes exact bytes (section 2, I1 to I4;
  [Q5](spec-questions.md#q5-which-references-make-a-witness-dependency),
  [Q6](spec-questions.md#q6-what-each-hash-survives)).
- An approval is one `@approval.v2` document per target under `approvals/`,
  pinning every captured file except the modules of the project's own
  targets, written by `approve --write` and admitted at every `check` and
  every test run; its identity is pinned outside the tree by
  `--expect-approval` and named in every envelope
  ([Q7](spec-questions.md#q7-the-approval-document-and-who-writes-it),
  [Q8](spec-questions.md#q8-the-command-that-presents-authority),
  [Q40](spec-questions.md#q40-the-approval-pin-and---expect-approval)).
- A plan over several documents is one publication: every document is
  staged under a reserved name, a journal is written, and the moves follow;
  a command that meets a pending journal reports it and reads nothing;
  `edit recover --write` completes the moves
  ([Q15](spec-questions.md#q15-an-edit-over-several-documents),
  [Q47](spec-questions.md#q47-the-recovery-command);
  [section 3](architecture.md#3-the-edit-path-on-real-files)).
- The scoped adapter has a POSIX implementation in this milestone, so
  `--write` and the directory driver work on Linux and macOS, with the
  differences between the three platforms recorded
  ([Q16](spec-questions.md#q16---write-on-linux-and-macos);
  [platform differences](architecture.md#platform-differences)).
- Every service has a work and memory limit and every command an output
  bound with a frozen exhausted envelope; none has a time limit
  ([Q26](spec-questions.md#q26-the-limits-of-eval-and-their-names)
  to [Q29](spec-questions.md#q29-a-time-limit)).
- The reference documents are answered by `vibra reference KIND` from the
  toolchain's tables; `docs/reference/` holds a README and nothing generated
  ([Q38](spec-questions.md#q38-the-reference-command)).
- The repair scenario's freeze depends on the focused lanes only (queries,
  the edit operations and the publisher, approvals, test limits, and their
  gates); the breadth commands run beside it and are required by the exit
  (section 2, I25).

## Step table

A step is `planned`, `in progress`, or `landed`. The status column is edited
on the integration branch when a step merges, never on a step's own branch.
"Can run in parallel with" lists the steps that are neither before nor after
this one in the dependency graph; no two of them own one file.

| Id | Name | Kind | Depends on | Can run in parallel with | Crates touched | Files owned | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 01 | [spec-batch](steps/01-spec-batch.md) | infrastructure | — | — | `vibra-diagnostics`, `vibra-cli` | [list](steps/01-spec-batch.md#files-owned) | planned |
| 02 | [seams](steps/02-seams.md) | infrastructure | 01 | 03 | `vibra-workspace`, `vibra-types`, `vibra-syntax`, `vibra-fmt`, `vibra-cli`, `vibra-schema`, `vibra-conformance` | [list](steps/02-seams.md#files-owned) | planned |
| 03 | [publish-primitive](steps/03-publish-primitive.md) | infrastructure | 01 | 02, 05, 06, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 19, 20, 25, 26, 27, 33, 34 | `vibra-fs-scope` | [list](steps/03-publish-primitive.md#files-owned) | planned |
| 04 | [posix-adapter](steps/04-posix-adapter.md) | infrastructure | 02, 03 | 05, 06, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 19, 20, 25, 26, 27, 33, 34 | `vibra-fs-scope`, `vibra-host`, `vibra-workspace`, `vibra-cli`, `vibra-conformance` | [list](steps/04-posix-adapter.md#files-owned) | planned |
| 05 | [canonical-text](steps/05-canonical-text.md) | vertical | 02 | 03, 04, 07, 08, 09, 10, 13, 14, 19, 20, 25, 26, 33, 34 | `vibra-fmt` | [list](steps/05-canonical-text.md#files-owned) | planned |
| 06 | [claim-identity](steps/06-claim-identity.md) | vertical | 05 | 03, 04, 07, 08, 09, 10, 11, 13, 14, 19, 20, 25, 26, 33, 34 | `vibra-workspace`, `conformance/cases` | [list](steps/06-claim-identity.md#files-owned) | planned |
| 07 | [query-subjects](steps/07-query-subjects.md) | vertical | 02 | 03, 04, 05, 06, 09, 10, 11, 12, 13, 15, 16, 17, 18, 20, 21, 22, 23, 24, 29, 30, 32, 33, 34 | `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`, `conformance/cases`, `conformance/tools` | [list](steps/07-query-subjects.md#files-owned) | planned |
| 08 | [structural-position](steps/08-structural-position.md) | vertical | 07 | 03, 04, 05, 06, 09, 10, 11, 12, 13, 15, 16, 17, 18, 20, 21, 22, 23, 24, 29, 30, 32, 33, 34 | `vibra-syntax`, `vibra-workspace`, `vibra-schema`, `conformance/cases` | [list](steps/08-structural-position.md#files-owned) | planned |
| 09 | [edit-plan-data](steps/09-edit-plan-data.md) | infrastructure | 02 | 03, 04, 05, 06, 07, 08, 10, 11, 12, 13, 14, 16, 19, 20, 25, 26, 27, 33, 34 | `vibra-workspace`, `vibra-schema` | [list](steps/09-edit-plan-data.md#files-owned) | planned |
| 10 | [semantic-facts](steps/10-semantic-facts.md) | vertical | 02 | 03, 04, 05, 06, 07, 08, 09, 13, 20, 33, 34 | `vibra-types` | [list](steps/10-semantic-facts.md#files-owned) | planned |
| 11 | [witness-identity](steps/11-witness-identity.md) | vertical | 05, 10 | 03, 04, 06, 07, 08, 09, 13, 14, 19, 20, 25, 26, 33, 34 | `vibra-workspace`, `conformance/cases` | [list](steps/11-witness-identity.md#files-owned) | planned |
| 12 | [approvals](steps/12-approvals.md) | vertical | 06, 11 | 03, 04, 07, 08, 09, 13, 14, 19, 20, 25, 26, 27, 33, 34 | `vibra-workspace`, `conformance/cases` | [list](steps/12-approvals.md#files-owned) | planned |
| 13 | [eval](steps/13-eval.md) | vertical | 02 | 03, 04, 05, 06, 07, 08, 09, 10, 11, 12, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 37, 38, 39, 40, 41 | `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`, `conformance/cases` | [list](steps/13-eval.md#files-owned) | planned |
| 14 | [semantic-envelope](steps/14-semantic-envelope.md) | vertical | 07, 08, 10 | 03, 04, 05, 06, 09, 11, 12, 13, 15, 16, 17, 18, 20, 21, 22, 23, 24, 29, 30, 32, 33, 34 | `vibra-workspace`, `vibra-schema`, `conformance/cases` | [list](steps/14-semantic-envelope.md#files-owned) | planned |
| 15 | [edit-operations](steps/15-edit-operations.md) | vertical | 06, 09, 11, 12 | 03, 04, 07, 08, 13, 14, 16, 19, 20, 25, 26, 27, 33, 34 | `vibra-syntax`, `vibra-workspace`, `vibra-cli`, `vibra-conformance`, `conformance/cases` | [list](steps/15-edit-operations.md#files-owned) | planned |
| 16 | [present](steps/16-present.md) | vertical | 12 | 03, 04, 07, 08, 09, 13, 14, 15, 17, 19, 20, 23, 24, 25, 26, 27, 28, 29, 30, 32, 33, 34 | `vibra-workspace`, `vibra-cli`, `vibra-schema`, `conformance/cases` | [list](steps/16-present.md#files-owned) | planned |
| 17 | [edit-apply](steps/17-edit-apply.md) | vertical | 03, 04, 15 | 07, 08, 13, 14, 16, 19, 20, 25, 26, 27, 33, 34 | `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance` | [list](steps/17-edit-apply.md#files-owned) | planned |
| 18 | [approve-write](steps/18-approve-write.md) | vertical | 16, 17 | 07, 08, 13, 14, 19, 20, 23, 24, 25, 26, 27, 28, 29, 30, 32, 33, 34 | `vibra-workspace`, `vibra-cli` | [list](steps/18-approve-write.md#files-owned) | planned |
| 19 | [effects-projection](steps/19-effects-projection.md) | vertical | 14 | 03, 04, 05, 06, 09, 11, 12, 13, 15, 16, 17, 18, 20, 21, 22, 23, 24, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36 | `vibra-workspace`, `vibra-schema`, `conformance/cases` | [list](steps/19-effects-projection.md#files-owned) | planned |
| 20 | [test-limits](steps/20-test-limits.md) | vertical | 02 | 03, 04, 05, 06, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 21, 22, 23, 24, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36 | `vibra-interp`, `vibra-workspace`, `vibra-cli`, `vibra-schema`, `conformance/cases` | [list](steps/20-test-limits.md#files-owned) | planned |
| 21 | [review-identity](steps/21-review-identity.md) | evidence | 18 | 07, 08, 13, 14, 19, 20, 23, 24, 25, 26, 27, 28, 29, 30, 32, 33, 34 | none | [list](steps/21-review-identity.md#files-owned) | planned |
| 22 | [fix-identity](steps/22-fix-identity.md) | evidence | 21 | 07, 08, 13, 14, 19, 20, 23, 24, 25, 26, 27, 28, 29, 30, 32, 33, 34 | `vibra-fmt`, `vibra-workspace`, `vibra-cli`, `conformance/cases` | [list](steps/22-fix-identity.md#files-owned) | planned |
| 23 | [review-edits](steps/23-review-edits.md) | evidence | 17 | 07, 08, 13, 14, 16, 18, 19, 20, 21, 22, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36 | none | [list](steps/23-review-edits.md#files-owned) | planned |
| 24 | [fix-edits](steps/24-fix-edits.md) | evidence | 23 | 07, 08, 13, 14, 16, 18, 19, 20, 21, 22, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36 | `vibra-fs-scope`, `vibra-syntax`, `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`, `conformance/cases` | [list](steps/24-fix-edits.md#files-owned) | planned |
| 25 | [review-queries](steps/25-review-queries.md) | evidence | 19, 20 | 03, 04, 05, 06, 09, 11, 12, 13, 15, 16, 17, 18, 21, 22, 23, 24, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36 | none | [list](steps/25-review-queries.md#files-owned) | planned |
| 26 | [fix-queries](steps/26-fix-queries.md) | evidence | 25 | 03, 04, 05, 06, 09, 11, 12, 13, 15, 16, 17, 18, 21, 22, 23, 24, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36 | `vibra-syntax`, `vibra-types`, `vibra-interp`, `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`, `conformance/cases` | [list](steps/26-fix-queries.md#files-owned) | planned |
| 27 | [expansions](steps/27-expansions.md) | vertical | 06, 11, 14 | 03, 04, 09, 12, 13, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 29, 30, 32, 33, 34, 37, 38, 39, 40, 41 | `vibra-workspace`, `vibra-schema`, `conformance/cases` | [list](steps/27-expansions.md#files-owned) | planned |
| 28 | [edit-rename](steps/28-edit-rename.md) | vertical | 17, 27 | 13, 16, 18, 19, 20, 21, 22, 23, 24, 25, 26, 29, 30, 31, 32, 33, 34, 37, 38, 39, 40, 41 | `vibra-workspace`, `vibra-cli`, `conformance/cases` | [list](steps/28-edit-rename.md#files-owned) | planned |
| 29 | [edit-imports](steps/29-edit-imports.md) | vertical | 17 | 07, 08, 13, 14, 16, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 30, 31, 32, 33, 34, 37, 38, 39, 40, 41 | `vibra-workspace`, `vibra-cli`, `conformance/cases` | [list](steps/29-edit-imports.md#files-owned) | planned |
| 30 | [edit-fix](steps/30-edit-fix.md) | vertical | 17 | 07, 08, 13, 14, 16, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 31, 33, 34, 37, 38, 39, 40, 41 | `vibra-diagnostics`, `vibra-workspace`, `vibra-cli`, `conformance/cases` | [list](steps/30-edit-fix.md#files-owned) | planned |
| 31 | [index](steps/31-index.md) | vertical | 22, 27 | 13, 19, 20, 23, 24, 25, 26, 28, 29, 30, 32, 33, 34, 37, 38, 39, 40, 41 | `vibra-workspace`, `vibra-schema`, `conformance/cases` | [list](steps/31-index.md#files-owned) | planned |
| 32 | [lint](steps/32-lint.md) | vertical | 30 | 07, 08, 13, 14, 16, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 31, 33, 34, 37, 38, 39, 40, 41 | `vibra-workspace`, `vibra-cli`, `vibra-schema`, `conformance/cases` | [list](steps/32-lint.md#files-owned) | planned |
| 33 | [reference-data](steps/33-reference-data.md) | vertical | 02 | 03, 04, 05, 06, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 37, 38, 39, 40, 41 | `vibra-cli`, `vibra-schema`, `docs/reference` | [list](steps/33-reference-data.md#files-owned) | planned |
| 34 | [syntax-card](steps/34-syntax-card.md) | vertical | 33 | 03, 04, 05, 06, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 37, 38, 39, 40, 41 | `vibra-cli`, `docs/reference` | [list](steps/34-syntax-card.md#files-owned) | planned |
| 35 | [review-breadth](steps/35-review-breadth.md) | evidence | 13, 28, 29, 31, 32, 34 | 19, 20, 23, 24, 25, 26, 37, 38, 39, 40, 41 | none | [list](steps/35-review-breadth.md#files-owned) | planned |
| 36 | [fix-breadth](steps/36-fix-breadth.md) | evidence | 35 | 19, 20, 23, 24, 25, 26, 37, 38, 39, 40, 41 | `vibra-diagnostics`, `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`, `conformance/cases`, `docs/reference` | [list](steps/36-fix-breadth.md#files-owned) | planned |
| 37 | [repair-freeze](steps/37-repair-freeze.md) | evidence | 22, 24, 26 | 13, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36 | none | [list](steps/37-repair-freeze.md#files-owned) | planned |
| 38 | [repair-references](steps/38-repair-references.md) | evidence | 37 | 13, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36 | `examples` | [list](steps/38-repair-references.md#files-owned) | planned |
| 39 | [repair-seeding](steps/39-repair-seeding.md) | evidence | 38 | 13, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36 | `examples` | [list](steps/39-repair-seeding.md#files-owned) | planned |
| 40 | [repair-run](steps/40-repair-run.md) | evidence | 39 | 13, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36 | none | [list](steps/40-repair-run.md#files-owned) | planned |
| 41 | [repair-record](steps/41-repair-record.md) | evidence | 40 | 13, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36 | none | [list](steps/41-repair-record.md#files-owned) | planned |
| 42 | [m3-exit](steps/42-m3-exit.md) | evidence | 36, 41 | — | `vibra-conformance`, `vibra-cli`, `conformance/cases` | [list](steps/42-m3-exit.md#files-owned) | planned |

### How the steps run

Step 01 applies the specification batch alone, since every later step
cites the chapters as it leaves them. Then three lanes, and at most three
implementation steps at a time. The three focused lanes lead to the freeze
of the repair scenario; the breadth steps run beside them and are required
by the exit.

- **Identity and approvals lane:** canonical text, claims, witnesses,
  approvals, the presentation of authority, the approval writer, the
  identity gate and its fixes. Steps 05, 06, 11, 12, 16, 18, 21, 22.
- **Query lane:** subjects, the structural record, the checker's facts,
  the semantic envelope, effects, the queries gate and its fixes, with the
  test limits beside it. Steps 07, 08, 10, 14, 19, 20, 25, 26.
- **Edit lane:** the publish primitive, the POSIX adapter, plan data, the
  edit operations, the publisher with its journal, the edit gate and its
  fixes. Steps 03, 04, 09, 15, 17, 23, 24.
- **Breadth, beside the lanes:** evaluation, expansions, rename, imports,
  fix, the index, lint, the reference command, and their gate and fixes.
  Steps 13, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36.
- **The scenario and the exit:** steps 37 to 42.

Steps 02 and 03 share no file and start together after 01. From step 04
to step 36 the graph is at least three wide: after step 02 eight steps are
ready at once (04, 05, 07, 09, 10, 13, 20, 33), and the three lanes stay
independent, with the breadth steps filling a lane whenever one waits. The
graph narrows where it must: each review gate (21, 23, 25, 35) reads a
merged tree, and the fix step after it owns the files the findings can
touch, so nothing that shares those files runs beside it (the table shows
what still may). The freeze (37) waits for the three focused fix steps
(22, 24, 26) and for nothing else; the index (31) waits for the identity
fixes, since it shows the identities. Steps 37 to 41 are serial: a
registered protocol is frozen, then referenced, seeded, run, and recorded.
The exit (42) waits for the record and for the breadth fixes (36).

A suggested order that respects the table, one triple per line; a slot
takes the next ready step of any lane:

| First | Second | Third |
| --- | --- | --- |
| 01 | — | — |
| 02 | — | 03 |
| 05 | 07 | 04 |
| 10 | 08 | 09 |
| 06 | 14 | 13 |
| 11 | 19 | 20 |
| 12 | 25 | 33 |
| 15 | 26 | 34 |
| 16 | 27 | 17 |
| 18 | 23 | 29 |
| 21 | 24 | 30 |
| 22 | 28 | 32 |
| 31 | 37 | — |
| 35 | 38 | — |
| 36 | 39 | — |
| 40, 41, 42 | — | — |

## Scope and steps

| Scope item | Steps |
| --- | --- |
| Snapshots and identity | 05, 06, 11 (identities); 31 (the index shows them); gate 21, 22 |
| Pinned evidence | 12 (approvals, the pinned set, the pin, test-run admission, the voiding report), 16 (the presentation of authority), 18 (the approval writer), 15 and 17 (the report and the pin in the edit engine); gate 21, 22 |
| Queries | 07, 08, 10, 14, 19, 27, 31; gate 25, 26, 35, 36 |
| Bounded evaluation | 13; gate 35, 36 |
| Edits | 03, 04, 09, 15, 17, 28, 29, 30, 32; gate 23, 24, 35, 36 |
| Structured test results | 20; gate 25, 26 |
| Reference documents | 33, 34; gate 35, 36 |
| One workspace engine for the CLI; the commands available | 01 (the chapters as the rulings leave them), 02 (the seams and the output bound), 07, 15, and every command step |
| The repair scenario and the exit | 37, 38, 39, 40, 41, 42 |

| Step | Scope item or purpose |
| --- | --- |
| 01 | the specification batch applied to chapters 03, 04, 05, and 07, with the registry and inventory the host tests compare against them |
| 02 | the seams of every shared file, the output bound and the exhausted envelope, the case operations, the VIBON projection |
| 03 | edits: the publish primitive of the scoped adapter on Windows |
| 04 | edits: the scoped adapter on Linux and macOS |
| 05 | identity: canonical source text |
| 06 | identity: claims |
| 07 | queries: subjects, the slot subjects, and the `query` command |
| 08 | queries: the structural record |
| 09 | edits: the plan data and schema |
| 10 | queries: the checker's facts, checked edges, body verdicts |
| 11 | identity: witnesses |
| 12 | pinned evidence: approvals, the pin, test-run admission, the voiding report |
| 13 | bounded evaluation |
| 14 | queries: the semantic envelope |
| 15 | edits: `edit replace`, `edit insert`, `edit remove`, `edit plan`, the slots, the report |
| 16 | pinned evidence: `approve`, the presentation of authority |
| 17 | edits: the publisher, the commit point, the journal, recovery, confinement |
| 18 | pinned evidence: `approve --write` |
| 19 | queries: effects and witnesses |
| 20 | structured test results and the test work limit |
| 21, 22 | the review gate of identity and pinned evidence and its fixes |
| 23, 24 | the review gate of the focused edit lane and its fixes |
| 25, 26 | the review gate of the focused queries and the test limits, and its fixes |
| 27 | queries: expansions |
| 28 | edits: `edit rename` |
| 29 | edits: `edit imports` |
| 30 | edits: `edit fix` |
| 31 | identity and queries: the index |
| 32 | edits: `lint` |
| 33 | reference documents: the four data kinds and the README |
| 34 | reference documents: the card and the checked examples |
| 35, 36 | the review gate of evaluation, the breadth edits, the index, and the references, and its fixes |
| 37 to 41 | the repair scenario: freeze, references and controls, seeding, run, record |
| 42 | the exit record |

## Exit clauses

| Exit clause | Steps that produce it | Recorded by |
| --- | --- | --- |
| the repair scenario of the release gate, from a defect seeded by someone other than the author of the repair run | 37 (the registration), 38 (the references and controls), 39 (the seed), 40 (the run), 41 (the record); the mechanisms it uses: 03, 04, 07, 08, 10, 12, 14, 15, 16, 17, 18, 19, 20 | 41, 42 |
| rejected: a stale edit | 17 (`ATK-edit-apply-expect-revision`, `ATK-edit-apply-stale-document`, `ATK-edit-apply-unedited-input-changed`), 38 (the control) | 41, 42 |
| rejected: a replaced test | 12 (`V2-GRANT-approval-stale-test`, `ATK-approval-expected-replaced`), 17 (`ATK-edit-apply-pinned-approval-denied`), 38 | 41, 42 |
| rejected: a changed policy | 12 (`V2-GRANT-approval-unapproved-binding`), 38 | 41, 42 |
| rejected: a changed claim under an old approval | 12 (`V2-GRANT-approval-stale-claim`), 15 (`V2-TOOL-edit-replace-performs-postcondition-effects`, the report of the claim change), 17 (`ATK-edit-apply-pinned-approval-denied`), 38 | 41, 42 |
| every machine output validates against its schema | 02 (the bound and the exhausted envelope), 07, 09, 13, 16, 20, 31, 32, 33 (each payload's schema), 42 (`ATK-schema-every-ending`) | 42 |

## Plan validation

The plan is checked by a script over the guides, the architecture, the
questions, the owner table, the README, and the tree. It reports:

- 42 guides, each with every required section;
- every dependency points to an earlier step, so the graph is acyclic;
- 387 pairs of steps can run in parallel, and no pair owns one file;
- every diagnostic and result code cited is in the registry of the
  diagnostics chapter or the result tables of the tooling chapter, except
  `@project.staleApproval`, `@project.pendingPublication`, and
  `@tool.invalidPlan`, which
  [Q9](spec-questions.md#q9-the-code-of-a-void-approval),
  [Q46](spec-questions.md#q46-the-code-of-a-pending-journal), and
  [Q42](spec-questions.md#q42-a-code-for-an-invalid-plan) propose, step 01
  writes into the registry, and the script reports as proposed;
- every `path:line` of an entry-point table exists and holds the symbol
  named beside it;
- every package named with `-p` is known to `cargo metadata --offline`,
  and no guide runs the test suite of the whole workspace;
- every case and attack id is a row of exactly one guide and names no
  case that the corpus already has;
- each of the 30 invariants of the identity and evidence argument has at
  least one attack case, and each such id is a row of the step the table
  names;
- every case id that a question binds is a row of a guide;
- every M3 row of the owner table names ids a guide defines;
- every step is named by a scope or exit row above;
- every relative link and its anchor resolve.
