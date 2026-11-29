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
  contracts, effect row, members) and its witness (body, and which identity
  every name of the body binds to) are hashed separately. A
  content-addressed store is at most a derived cache that can be deleted.
- **Pinned evidence.** The pinned set, decided by source kind (the project
  files, the lock when it is read, the modules of `@tests` and of every
  dependency), the entry's claim, the bindings, the selection, and the
  toolchain are pinned by an approval; an approval names what it approved
  and is stale when any of them changes, which every command states as a
  fact. A command presents a target's authority in plain terms before a
  run, so an approval names the authority it grants. Every plan reports the
  approvals it voids; a caller that pins an approval is refused what would
  void it, and the pin is admitted by one decision before anything else.
- **Queries.** Read-only, bounded, versioned: declaration, references, type,
  contracts, effect row, grant requirements, and diagnostics at a position,
  an entity, or a slot named by an ordinary atom. Results name the snapshot
  they describe.
- **Bounded evaluation.** Evaluate a pure function against a snapshot under
  stated limits. Exhaustion is an incomplete outcome, not a failure of the
  program.
- **Edits.** Replace, insert, or remove any slot of the tree: a
  declaration, a section, a `use`, a test, an `impl`, a module, a record or
  entry of the project file; several operations in one plan; the proposed
  workspace captured through a staged tree and checked whole; the documents
  written one by one under one exclusive hold over every package the
  command reads, each replacement atomic, coordinated with every reader
  through a lock that dies with its process. The report states every change
  of identity, row, ceiling, recipe, and approval, and which documents were
  written; a write is never begun without it. A stale revision is rejected.
- **Structured test results.** Failures carry spans, expected and actual
  encodings, and the audit trace; a test item has a work limit; a selector
  is an atom.
- **Reference documents.** The grammar tables, the diagnostic registry, the
  command inventory, the schemas, the syntax card, and the checked examples
  are answered by one command from the implementation's own tables; nothing
  generated is committed.

One workspace engine serves the CLI. The command names start from the
existing hierarchy; `query`, `eval`, `edit`, `approve`, `lint`, and
`reference` become available. The atom of the language gains string and
parenthesised-value parts, so that a subject is an ordinary atom.

## Exit evidence

- The repair scenario of the [release gate](../README.md#release-gate), from
  a defect seeded by someone other than the author of the repair run, graded
  `repaired` by the registered rule.
- Rejections: stale edit, replaced test, changed policy, changed claim under
  an old approval, each the same edit as its positive twin with one
  condition changed.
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
  longer holds, a workspace state it cannot read, an output the bound cannot
  carry, and an ill-formed operation ([the principle](architecture.md#the-principle);
  [Q1](spec-questions.md#q1-how-an-agent-changes-code),
  [Q10](spec-questions.md#q10-what-an-approval-refuses)).
- A subject is an ordinary atom whose parts are words, strings, or
  parenthesised values, `.` the only separator: each part is a key at the
  node the parts before it reached, and one resolver serves `query` and
  every edit ([Q48](spec-questions.md#q48-the-slot-subject-grammar),
  [Q62](spec-questions.md#q62-the-parts-of-an-atom)); the test selector is
  the same atom everywhere ([Q59](spec-questions.md#q59-one-selector-everywhere)).
- The edit surface is complete: every slot of the tree is a subject of
  `edit replace`, `edit insert`, and `edit remove`, and `edit plan` applies
  several operations as one; the project file and `@path` dependencies are
  editable ([Q1](spec-questions.md#q1-how-an-agent-changes-code),
  [Q44](spec-questions.md#q44-the-project-file-and-path-dependencies-under-the-tool)).
- Every edit composes trees and is checked by reparse in the formatter's
  canonical form: new text is parsed as its slot's kind, placed in the
  tree, printed, and parsed again, and the shape is compared by canonical
  text with comments by attachment, so the formatter's own rewrites are no
  change of shape; a fragment error is a syntax rejection, distinct from a
  checker rejection of the result
  ([Q1](spec-questions.md#q1-how-an-agent-changes-code)).
- The report is the tool's: `postconditions`, `voids`, and `documents` are
  computed from the snapshot before and the staged snapshot after, the
  staged snapshot captured through a staged file tree by the same discovery
  and checks as a real workspace, never from the operations' text; a plan
  whose result the checker rejects is written with its diagnostics when the
  caller asks ([Q45](spec-questions.md#q45-writing-a-plan-the-checker-rejects),
  [Q49](spec-questions.md#q49-the-shape-of-the-report)).
- No write without its report: every writing command renders its result
  before its first move, and a report that does not fit the bound means
  nothing is written
  ([Q58](spec-questions.md#q58-no-write-without-its-report)).
- No new crate; one new edge, `vibra-workspace` → `vibra-fs-scope`, so the
  edit engine writes through the held workspace directory with the
  guarantees of the M2 drivers (architecture, section 1).
- Every shared file gets its seam in step 02; after it no M3 step owns a
  file another M3 step owns while both may run (section 1).
- Identities hash canonical content through the formatter's token stream
  and promise the equivalences of that normal form alone; the witness
  records which identity each name token binds to and which choice the
  checker made at each site, so equal witness implies equal meaning; the
  revision alone hashes exact bytes (section 2, I1 to I4;
  [Q5](spec-questions.md#q5-which-references-make-a-witness-dependency),
  [Q6](spec-questions.md#q6-what-each-hash-survives),
  [Q57](spec-questions.md#q57-the-witness-records-each-use)).
- An approval is one `@approval.v2` document per target under `approvals/`,
  pinning a set decided by source kind, written by `approve --write`; every
  command that takes a snapshot states each approval's state as a fact, and
  `@project.staleApproval` is raised only against a pin, which one function
  admits before anything else and again on a writer's result
  ([Q7](spec-questions.md#q7-the-approval-document-and-who-writes-it),
  [Q8](spec-questions.md#q8-the-command-that-presents-authority),
  [Q40](spec-questions.md#q40-the-approval-pin-and---expect-approval),
  [Q61](spec-questions.md#q61-the-approvals-an-envelope-states)).
- Every local package has one permanent coordination file whose
  operating-system lock dies with its holder; every command locks its whole
  package set before its first read and holds every lock until its capture
  ends, or its last move for a writer, in one order (conservative strict
  two-phase locking), so every vibra command reads the tree before a write
  or after it and no lock is ever stale
  ([Q56](spec-questions.md#q56-the-coordination-file)).
- A plan over several documents is written document by document under that
  hold: each document staged under a reserved name derived from its
  destination, flushed, and put in place by one atomic replacement, in path
  order, each move followed by its directory's flush; a write validates its
  captures by replaying every observation they recorded and renders the
  largest result it can end with before its first move; `written` states
  the move and `durable` the flush, apart; a move or a flush that fails
  after another move succeeded gives a true result that says which
  documents were written and which are durable, and a process that dies
  between two moves is a stated limit, not a transaction manager
  ([Q15](spec-questions.md#q15-an-edit-over-several-documents),
  [Q47](spec-questions.md#q47-the-result-of-a-write-that-fails-between-two-moves),
  [Q51](spec-questions.md#q51-the-observations-a-capture-records-and-the-commit-replays);
  [section 3](architecture.md#3-the-edit-path-on-real-files)).
- The scoped adapter has a Linux and macOS implementation in this
  milestone, selected explicitly for the two platforms behind one
  system-call seam, so `--write` and the directory driver work on Linux and
  macOS, with the differences between the three platforms recorded, the
  three exchanges the by-name calls `renameat` and `unlinkat` cannot detect
  named
  ([Q16](spec-questions.md#q16---write-on-linux-and-macos),
  [Q54](spec-questions.md#q54-what-the-adapter-promises-on-each-platform);
  [platform differences](architecture.md#platform-differences)).
- A subject's `impl."…"` part, the anchor of an `impl` block, and the
  identity a witness choice records come from one derivation, the target's
  canonical text
  ([Q46](spec-questions.md#q46-the-anchor-of-an-impl-block-and-the-subject-key)).
- Every service has a work and memory limit and every command an output
  bound with a frozen exhausted envelope; none has a time limit
  ([Q26](spec-questions.md#q26-the-limits-of-eval-and-their-names)
  to [Q29](spec-questions.md#q29-a-time-limit)).
- The reference documents are answered by `vibra reference KIND` from the
  toolchain's tables; `docs/reference/` holds a README and nothing generated
  ([Q38](spec-questions.md#q38-the-reference-command)).
- The repair scenario admits every ruled edit operation and grades what the
  run changed into three registered outcomes; its freeze depends on the
  focused lanes only, and the breadth commands run beside it and are
  required by the exit (section 2, I25;
  [Q39](spec-questions.md#q39-who-seeds-who-repairs-and-what-the-pass-rule-is)).

## Step table

A step is `planned`, `in progress`, or `landed`. The status column is edited
on the integration branch when a step merges, never on a step's own branch.
"Can run in parallel with" lists the steps that are neither before nor after
this one in the dependency graph; no two of them own one file.

| Id | Name | Kind | Depends on | Can run in parallel with | Crates touched | Files owned | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 01 | [spec-batch](steps/01-spec-batch.md) | infrastructure | — | — | `vibra-diagnostics`, `vibra-cli` | [list](steps/01-spec-batch.md#files-owned) | planned |
| 02 | [seams](steps/02-seams.md) | infrastructure | 01 | 05 | `vibra-workspace`, `vibra-types`, `vibra-syntax`, `vibra-fmt`, `vibra-cli`, `vibra-schema`, `vibra-conformance` | [list](steps/02-seams.md#files-owned) | planned |
| 03 | [atom-parts](steps/03-atom-parts.md) | vertical | 02 | 05, 06, 11, 12, 15, 35, 36 | `vibra-syntax`, `vibra-fmt`, `vibra-resolve`, `vibra-ir`, `vibra-types`, `vibra-workspace`, `vibra-conformance`, `conformance/cases`, `docs/spec` | [list](steps/03-atom-parts.md#files-owned) | planned |
| 04 | [test-selector](steps/04-test-selector.md) | vertical | 03 | 05, 06, 07, 08, 11, 12, 13, 15, 35, 36 | `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`, `conformance/cases`, `conformance/tools` | [list](steps/04-test-selector.md#files-owned) | planned |
| 05 | [publish-primitive](steps/05-publish-primitive.md) | infrastructure | 01 | 02, 03, 04, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 21, 22, 27, 28, 29, 35, 36 | `vibra-fs-scope` | [list](steps/05-publish-primitive.md#files-owned) | planned |
| 06 | [posix-adapter](steps/06-posix-adapter.md) | infrastructure | 02, 05 | 03, 04, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 21, 22, 27, 28, 29, 35, 36 | `vibra-fs-scope`, `vibra-host`, `vibra-workspace`, `vibra-cli`, `vibra-conformance` | [list](steps/06-posix-adapter.md#files-owned) | planned |
| 07 | [canonical-text](steps/07-canonical-text.md) | vertical | 02, 03 | 04, 05, 06, 11, 12, 15, 22, 35, 36 | `vibra-syntax`, `vibra-fmt`, `vibra-resolve`, `vibra-types` | [list](steps/07-canonical-text.md#files-owned) | planned |
| 08 | [claim-identity](steps/08-claim-identity.md) | vertical | 07 | 04, 05, 06, 09, 10, 11, 12, 13, 15, 16, 21, 22, 27, 28, 35, 36 | `vibra-workspace`, `conformance/cases` | [list](steps/08-claim-identity.md#files-owned) | planned |
| 09 | [query-subjects](steps/09-query-subjects.md) | vertical | 02, 03, 04, 07 | 05, 06, 08, 11, 12, 13, 14, 15, 18, 22, 35, 36 | `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`, `conformance/cases`, `conformance/tools` | [list](steps/09-query-subjects.md#files-owned) | planned |
| 10 | [structural-position](steps/10-structural-position.md) | vertical | 09 | 05, 06, 08, 11, 12, 13, 14, 15, 17, 18, 19, 20, 22, 23, 24, 25, 26, 31, 32, 34, 35, 36 | `vibra-syntax`, `vibra-workspace`, `vibra-schema`, `conformance/cases` | [list](steps/10-structural-position.md#files-owned) | planned |
| 11 | [edit-plan-data](steps/11-edit-plan-data.md) | infrastructure | 02 | 03, 04, 05, 06, 07, 08, 09, 10, 12, 13, 14, 15, 16, 18, 21, 22, 27, 28, 29, 35, 36 | `vibra-workspace`, `vibra-schema` | [list](steps/11-edit-plan-data.md#files-owned) | planned |
| 12 | [semantic-facts](steps/12-semantic-facts.md) | vertical | 02 | 03, 04, 05, 06, 07, 08, 09, 10, 11, 15, 22, 35, 36 | `vibra-types` | [list](steps/12-semantic-facts.md#files-owned) | planned |
| 13 | [witness-identity](steps/13-witness-identity.md) | vertical | 07, 12 | 04, 05, 06, 08, 09, 10, 11, 15, 16, 21, 22, 27, 28, 35, 36 | `vibra-workspace`, `conformance/cases`, `docs/spec` | [list](steps/13-witness-identity.md#files-owned) | planned |
| 14 | [approvals](steps/14-approvals.md) | vertical | 04, 08, 13 | 05, 06, 09, 10, 11, 15, 16, 21, 22, 27, 28, 29, 35, 36 | `vibra-workspace`, `conformance/cases` | [list](steps/14-approvals.md#files-owned) | planned |
| 15 | [eval](steps/15-eval.md) | vertical | 02 | 03, 04, 05, 06, 07, 08, 09, 10, 11, 12, 13, 14, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 39, 40, 41, 42, 43 | `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`, `conformance/cases` | [list](steps/15-eval.md#files-owned) | planned |
| 16 | [semantic-envelope](steps/16-semantic-envelope.md) | vertical | 09, 10, 12 | 05, 06, 08, 11, 13, 14, 15, 17, 18, 19, 20, 22, 23, 24, 25, 26, 31, 32, 34, 35, 36 | `vibra-workspace`, `vibra-schema`, `conformance/cases` | [list](steps/16-semantic-envelope.md#files-owned) | planned |
| 17 | [edit-operations](steps/17-edit-operations.md) | vertical | 08, 09, 11, 13, 14 | 05, 06, 10, 15, 16, 18, 21, 22, 27, 28, 29, 35, 36 | `vibra-syntax`, `vibra-workspace`, `vibra-cli`, `vibra-conformance`, `conformance/cases` | [list](steps/17-edit-operations.md#files-owned) | planned |
| 18 | [present](steps/18-present.md) | vertical | 14 | 05, 06, 09, 10, 11, 15, 16, 17, 19, 21, 22, 25, 26, 27, 28, 29, 30, 31, 32, 34, 35, 36 | `vibra-workspace`, `vibra-cli`, `vibra-schema`, `conformance/cases` | [list](steps/18-present.md#files-owned) | planned |
| 19 | [edit-apply](steps/19-edit-apply.md) | vertical | 05, 06, 17 | 10, 15, 16, 18, 21, 22, 27, 28, 29, 35, 36 | `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance` | [list](steps/19-edit-apply.md#files-owned) | planned |
| 20 | [approve-write](steps/20-approve-write.md) | vertical | 18, 19 | 10, 15, 16, 21, 22, 25, 26, 27, 28, 29, 30, 31, 32, 34, 35, 36 | `vibra-workspace`, `vibra-cli` | [list](steps/20-approve-write.md#files-owned) | planned |
| 21 | [effects-projection](steps/21-effects-projection.md) | vertical | 16 | 05, 06, 08, 11, 13, 14, 15, 17, 18, 19, 20, 22, 23, 24, 25, 26, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38 | `vibra-workspace`, `vibra-schema`, `conformance/cases` | [list](steps/21-effects-projection.md#files-owned) | planned |
| 22 | [test-limits](steps/22-test-limits.md) | vertical | 02, 04 | 05, 06, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 23, 24, 25, 26, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38 | `vibra-interp`, `vibra-workspace`, `vibra-cli`, `vibra-schema`, `conformance/cases` | [list](steps/22-test-limits.md#files-owned) | planned |
| 23 | [review-identity](steps/23-review-identity.md) | evidence | 20 | 10, 15, 16, 21, 22, 25, 26, 27, 28, 29, 30, 31, 32, 34, 35, 36 | none | [list](steps/23-review-identity.md#files-owned) | planned |
| 24 | [fix-identity](steps/24-fix-identity.md) | evidence | 23 | 10, 15, 16, 21, 22, 25, 26, 27, 28, 29, 30, 31, 32, 34, 35, 36 | `vibra-fmt`, `vibra-workspace`, `vibra-cli`, `conformance/cases` | [list](steps/24-fix-identity.md#files-owned) | planned |
| 25 | [review-edits](steps/25-review-edits.md) | evidence | 19 | 10, 15, 16, 18, 20, 21, 22, 23, 24, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38 | none | [list](steps/25-review-edits.md#files-owned) | planned |
| 26 | [fix-edits](steps/26-fix-edits.md) | evidence | 25 | 10, 15, 16, 18, 20, 21, 22, 23, 24, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38 | `vibra-fs-scope`, `vibra-syntax`, `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`, `conformance/cases` | [list](steps/26-fix-edits.md#files-owned) | planned |
| 27 | [review-queries](steps/27-review-queries.md) | evidence | 21, 22 | 05, 06, 08, 11, 13, 14, 15, 17, 18, 19, 20, 23, 24, 25, 26, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38 | none | [list](steps/27-review-queries.md#files-owned) | planned |
| 28 | [fix-queries](steps/28-fix-queries.md) | evidence | 27 | 05, 06, 08, 11, 13, 14, 15, 17, 18, 19, 20, 23, 24, 25, 26, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38 | `vibra-syntax`, `vibra-types`, `vibra-interp`, `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`, `conformance/cases` | [list](steps/28-fix-queries.md#files-owned) | planned |
| 29 | [expansions](steps/29-expansions.md) | vertical | 08, 13, 16 | 05, 06, 11, 14, 15, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 31, 32, 34, 35, 36 | `vibra-workspace`, `vibra-schema`, `conformance/cases` | [list](steps/29-expansions.md#files-owned) | planned |
| 30 | [edit-rename](steps/30-edit-rename.md) | vertical | 19, 29 | 15, 18, 20, 21, 22, 23, 24, 25, 26, 27, 28, 31, 32, 33, 34, 35, 36 | `vibra-workspace`, `vibra-cli`, `conformance/cases` | [list](steps/30-edit-rename.md#files-owned) | planned |
| 31 | [edit-imports](steps/31-edit-imports.md) | vertical | 19 | 10, 15, 16, 18, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 32, 33, 34, 35, 36 | `vibra-workspace`, `vibra-cli`, `conformance/cases` | [list](steps/31-edit-imports.md#files-owned) | planned |
| 32 | [edit-fix](steps/32-edit-fix.md) | vertical | 19 | 10, 15, 16, 18, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 33, 35, 36 | `vibra-diagnostics`, `vibra-workspace`, `vibra-cli`, `conformance/cases` | [list](steps/32-edit-fix.md#files-owned) | planned |
| 33 | [index](steps/33-index.md) | vertical | 24, 29 | 15, 21, 22, 25, 26, 27, 28, 30, 31, 32, 34, 35, 36 | `vibra-workspace`, `vibra-schema`, `conformance/cases` | [list](steps/33-index.md#files-owned) | planned |
| 34 | [lint](steps/34-lint.md) | vertical | 32 | 10, 15, 16, 18, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 33, 35, 36, 39, 40, 41, 42, 43 | `vibra-workspace`, `vibra-cli`, `vibra-schema`, `conformance/cases` | [list](steps/34-lint.md#files-owned) | planned |
| 35 | [reference-data](steps/35-reference-data.md) | vertical | 02 | 03, 04, 05, 06, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 39, 40, 41, 42, 43 | `vibra-cli`, `vibra-schema`, `docs/reference` | [list](steps/35-reference-data.md#files-owned) | planned |
| 36 | [syntax-card](steps/36-syntax-card.md) | vertical | 35 | 03, 04, 05, 06, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 39, 40, 41, 42, 43 | `vibra-cli`, `docs/reference` | [list](steps/36-syntax-card.md#files-owned) | planned |
| 37 | [review-breadth](steps/37-review-breadth.md) | evidence | 15, 30, 31, 33, 34, 36 | 21, 22, 25, 26, 27, 28, 39, 40, 41, 42, 43 | none | [list](steps/37-review-breadth.md#files-owned) | planned |
| 38 | [fix-breadth](steps/38-fix-breadth.md) | evidence | 37 | 21, 22, 25, 26, 27, 28, 39, 40, 41, 42, 43 | `vibra-diagnostics`, `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`, `conformance/cases`, `docs/reference` | [list](steps/38-fix-breadth.md#files-owned) | planned |
| 39 | [repair-freeze](steps/39-repair-freeze.md) | evidence | 24, 26, 28, 30, 31, 32, 33 | 15, 34, 35, 36, 37, 38 | `examples` | [list](steps/39-repair-freeze.md#files-owned) | planned |
| 40 | [repair-references](steps/40-repair-references.md) | evidence | 39 | 15, 34, 35, 36, 37, 38 | `examples` | [list](steps/40-repair-references.md#files-owned) | planned |
| 41 | [repair-seeding](steps/41-repair-seeding.md) | evidence | 40 | 15, 34, 35, 36, 37, 38 | `examples` | [list](steps/41-repair-seeding.md#files-owned) | planned |
| 42 | [repair-run](steps/42-repair-run.md) | evidence | 41 | 15, 34, 35, 36, 37, 38 | none | [list](steps/42-repair-run.md#files-owned) | planned |
| 43 | [repair-record](steps/43-repair-record.md) | evidence | 42 | 15, 34, 35, 36, 37, 38 | none | [list](steps/43-repair-record.md#files-owned) | planned |
| 44 | [m3-exit](steps/44-m3-exit.md) | evidence | 38, 43 | — | `vibra-conformance`, `vibra-cli`, `conformance/cases` | [list](steps/44-m3-exit.md#files-owned) | planned |

### How the steps run

Step 01 applies the specification batch alone, since every later step
cites the chapters as it leaves them. Then three lanes, and at most three
implementation steps at a time. The atom (03) and the selector (04) come
before anything that resolves a subject or prints a selector. The three
focused lanes lead to the freeze of the repair scenario; the breadth steps
run beside them and are required by the exit.

- **Identity and approvals lane:** canonical text, claims, witnesses,
  approvals, the presentation of authority, the approval writer, the
  identity gate and its fixes. Steps 07, 08, 13, 14, 18, 20, 23, 24.
- **Query lane:** the atom, the selector, subjects and the one resolver,
  the structural record, the checker's facts, the semantic envelope,
  effects, the queries gate and its fixes, with the test limits beside it.
  Steps 03, 04, 09, 10, 12, 16, 21, 22, 27, 28.
- **Edit lane:** the publish primitive, the POSIX adapter, plan data, the
  edit operations, the publisher with its coordination, the edit gate and
  its fixes. Steps 05, 06, 11, 17, 19, 25, 26.
- **Breadth, beside the lanes:** evaluation, expansions, rename, imports,
  fix, the index, lint, the reference command, and their gate and fixes.
  Steps 15, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38.
- **The scenario and the exit:** steps 39 to 44.

Steps 02 and 05 share no file and start together after 01. After step 02
five steps are ready at once (03, 11, 12, 15, 35) beside 06, and the three
lanes stay independent, with the breadth steps filling a lane whenever one
waits. The graph narrows where it must: each review gate (23, 25, 27, 37)
reads a merged tree, and the fix step after it owns the files the findings
can touch, so nothing that shares those files runs beside it (the table
shows what still may). No step needs, to complete at its own merge point,
anything a later or parallel step provides: the slot resolver (09) precedes
every edit that uses it, the first executable rename is step 30's, and the
rows that need two commands at once (the `query` and `eval` round trip, the
reference and registry parity) are step 38's. The freeze (39) waits for the
three focused fix steps (24, 26, 28) and for every step whose command the
wrapper registers or the grader runs (30, 31, 32, 33): the binary built at
the freeze commit must hold `edit rename`, `edit imports`, `edit fix`, and
the index that `compare.ps1` reads; the index (33) waits for the identity
fixes, since it shows the identities. Steps 39 to 43 are serial: a
registered protocol is frozen, then referenced, seeded, run, and recorded.
The exit (44) waits for the record and for the breadth fixes (38).

A suggested order that respects the table, one triple per line; a slot
takes the next ready step of any lane:

| First | Second | Third |
| --- | --- | --- |
| 01 | — | — |
| 02 | — | 05 |
| 03 | 06 | 11 |
| 04 | 07 | 12 |
| 09 | 08 | 15 |
| 10 | 13 | 22 |
| 16 | 14 | 35 |
| 17 | 18 | 36 |
| 21 | 19 | 29 |
| 27 | 20 | 30 |
| 28 | 23 | 31 |
| 25 | 24 | 32 |
| 26 | 33 | 34 |
| 39 | 37 | — |
| 40 | 38 | — |
| 41, 42, 43, 44 | — | — |

## Scope and steps

| Scope item | Steps |
| --- | --- |
| Snapshots and identity | 07, 08, 13 (identities); 33 (the index shows them); gate 23, 24 |
| Pinned evidence | 14 (approvals, the pinned set, the state in every envelope, the pin, test-run admission, the voiding report), 18 (the presentation of authority), 20 (the approval writer), 17 and 19 (the report and the pin in the edit engine); gate 23, 24 |
| Queries | 03 (the atom's parts), 04 (the selector), 09, 10, 12, 16, 21, 29, 33; gate 27, 28, 37, 38 |
| Bounded evaluation | 15; gate 37, 38 |
| Edits | 05, 06, 11, 17, 19, 30, 31, 32, 34; gate 25, 26, 37, 38 |
| Structured test results | 04 (the selector atom), 22; gate 27, 28 |
| Reference documents | 35, 36; gate 37, 38 |
| One workspace engine for the CLI; the commands available | 01 (the chapters as the rulings leave them), 02 (the seams and the output bound), 09, 17, and every command step |
| The repair scenario and the exit | 39, 40, 41, 42, 43, 44 |

| Step | Scope item or purpose |
| --- | --- |
| 01 | the specification batch applied to chapters 01 to 05 and 07, with the registry and inventory the host tests compare against them |
| 02 | the seams of every shared file, the one file tree with its observations, the coordination and pin hooks, the reserved unit name `workspace`, the layout from captured files, the output bound and the exhausted envelope, the case operations, the VIBON projection |
| 03 | the atom's string and parenthesised-value parts, with one canonical value carried through the checker; the two chapter fences that need the reader |
| 04 | the test selector as an atom, in the corpus too |
| 05 | edits: the publish primitive of the scoped adapter on Windows, the lock, the preflight |
| 06 | edits: the scoped adapter on Linux and macOS, the capability function, the system-call seam |
| 07 | identity: canonical source text, and the one derivation of an `impl` anchor |
| 08 | identity: claims |
| 09 | queries: subjects, the one slot resolver, and the `query` command |
| 10 | queries: the structural record |
| 11 | edits: the plan data and schema |
| 12 | queries: the checker's facts, checked edges, body verdicts |
| 13 | identity: witnesses with their per-use resolutions |
| 14 | pinned evidence: approvals, the pinned set, the state, the pin, test-run admission, the voiding report |
| 15 | bounded evaluation |
| 16 | queries: the semantic envelope |
| 17 | edits: `edit replace`, `edit insert`, `edit remove`, `edit plan`, the composition and reparse, the staged tree, the report |
| 18 | pinned evidence: `approve`, the presentation of authority |
| 19 | edits: the publisher, the coordination over the whole package set, the write path under one hold, the observation replay, the staging and moves, the true result, confinement |
| 20 | pinned evidence: `approve --write` |
| 21 | queries: effects and witnesses |
| 22 | structured test results and the test work limit |
| 23, 24 | the review gate of identity and pinned evidence and its fixes |
| 25, 26 | the review gate of the focused edit lane and its fixes |
| 27, 28 | the review gate of the focused queries and the test limits, and its fixes |
| 29 | queries: expansions |
| 30 | edits: `edit rename` |
| 31 | edits: `edit imports` |
| 32 | edits: `edit fix` |
| 33 | identity and queries: the index |
| 34 | edits: `lint` |
| 35 | reference documents: the four data kinds and the README |
| 36 | reference documents: the card and the checked examples |
| 37, 38 | the review gate of evaluation, the breadth edits, the index, and the references, and its fixes |
| 39 to 43 | the repair scenario: freeze, references and controls, seeding, run, record |
| 44 | the exit record |

## Exit clauses

| Exit clause | Steps that produce it | Recorded by |
| --- | --- | --- |
| the repair scenario of the release gate, from a defect seeded by someone other than the author of the repair run | 39 (the registration), 40 (the references and controls), 41 (the seed), 42 (the run), 43 (the record); the mechanisms it uses: 03, 04, 05, 06, 09, 10, 12, 14, 16, 17, 18, 19, 20, 21, 22 | 43, 44 |
| rejected: a stale edit | 19 (`ATK-edit-apply-expect-revision`, `ATK-edit-apply-stale-document`, `ATK-edit-apply-unedited-input-changed`), 40 (the control) | 43, 44 |
| rejected: a replaced test | 14 (`V2-GRANT-approval-stale-test`, `ATK-approval-expected-replaced`), 19 (`ATK-edit-apply-pinned-approval-denied`), 40 | 43, 44 |
| rejected: a changed policy | 14 (`V2-GRANT-approval-unapproved-binding`, `ATK-approval-expected-binding`), 17 (`V2-TOOL-edit-project-grant-replace`, the report of the binding change), 40 | 43, 44 |
| rejected: a changed claim under an old approval | 14 (`V2-GRANT-approval-stale-claim`), 17 (`V2-TOOL-edit-replace-entry-performs-voids`, the report of the claim change), 19 (`ATK-edit-apply-pinned-approval-denied`), 40 | 43, 44 |
| every machine output validates against its schema | 02 (the bound and the exhausted envelope), 09, 11, 15, 18, 22, 33, 34, 35 (each payload's schema), 44 (`ATK-schema-every-ending`) | 44 |

## Plan validation

The plan is checked by a script over the guides, the architecture, the
questions, the owner table, the README, and the tree. It reports:

- 44 guides, each with every required section;
- every dependency points to an earlier step, so the graph is acyclic;
- 363 pairs of steps can run in parallel, and no pair owns one file;
- every diagnostic and result code cited is in the registry of the
  diagnostics chapter or the result tables of the tooling chapter, except
  `@project.staleApproval`, `@project.busy`, and `@tool.invalidPlan`, which
  [Q9](spec-questions.md#q9-the-code-of-a-void-approval),
  [Q56](spec-questions.md#q56-the-coordination-file), and
  [Q42](spec-questions.md#q42-a-code-for-an-invalid-plan) propose, step 01
  writes into the registry, and the script reports as proposed;
- every `path:line` of an entry-point table exists and holds the symbol
  named beside it;
- every package named with `-p` is known to `cargo metadata --offline`,
  and no guide runs the test suite of the whole workspace;
- every case and attack id is a row of exactly one guide and names no
  case that the corpus already has;
- each of the 32 invariants of the identity and evidence argument has at
  least one attack case, and each such id is a row of the step the table
  names;
- every case id that a question binds is a row of a guide;
- every M3 row of the owner table names ids a guide defines;
- every step is named by a scope or exit row above;
- every relative link and its anchor resolve.
