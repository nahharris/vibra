# Step 23: review-edits

Kind: evidence. The adversarial review of the focused edit lane: an
independent model reads the code of steps 03, 04, 09, 15, and 17 against
the chapters and rows I6 to I11, I13, I17, I28 to I30, and tries to make
the tool write where it must not, write under a name that refers to a
partial document, leave a tree a vibra command reads half-published, report
applied what is not, report in a plan less than the result changes, or
refuse what the principle admits. It changes no code.
Depends on: 17.
Crates: none.

## Prerequisites

- Read: [05 Transactional edit plans](../../../../spec/05-tooling.md#transactional-edit-plans);
  [03 Filesystem policies](../../../../spec/03-effects.md#filesystem-policies) rules 1 to 6;
  [architecture](../architecture.md) "The principle", sections 2 and 3;
  [questions](../spec-questions.md) Q1, Q10, Q12 to Q18, Q42, Q44 to Q52,
  Q54; [review-drivers](../../m2/evidence/review-drivers.md) as the model
  of a review with probes on a real filesystem.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-fs-scope/src/windows.rs:366` | `pub fn create_new` | the one creation primitive |

The files of steps 03, 04, 09, 15, 17: `crates/vibra-fs-scope/src/`,
`crates/vibra-syntax/src/slot.rs`, `crates/vibra-workspace/src/edit/plan.rs`,
`slot.rs`, `operations.rs`, `apply.rs`, `journal.rs`, `recover.rs`,
`format_plan.rs`, `crates/vibra-cli/src/edit/replace.rs`, `insert.rs`,
`remove.rs`, `plan.rs`, `write.rs`, `recover.rs`, `fmt.rs`.

## Files owned

- `docs/roadmap/v0.0.2/m3/evidence/review-edits.md`

## Ordered tasks

1. The reviewer is a model other than the one that wrote the five steps,
   with the chapters, this plan, and the merged tree, on a Windows machine
   with Developer Mode, 8.3 names, and a case-sensitive directory, and
   with the pull request's Linux and macOS logs for the rows it cannot run.
2. Probes it must try, at least: a plan document whose path differs by
   case from the real name; a junction placed between the first capture
   and the lock, and between the second capture and the first move; a
   leftover reserved file that is a link, a directory, or a file with two
   names; a lock left by a crash, a lock that is a link, a lock created
   between the writer's check and its `create_new`; a failure injected at
   every point before the journal exists, and a crash injected after each
   move of a three-document plan, each followed by `check` (it must answer
   `@project.pendingPublication` and read nothing) and by `edit recover
   --write` (the tree must equal the plan's result); a journal altered by
   hand in each field, and one naming `approvals/`, `dep/`, the lock, or
   `..`; a reader holding a destination across its move; a destination
   with two hard links; a read-only destination on each platform against
   the platform table; an unedited imported module changed between the
   first capture and the lock, and between the lock and the second capture;
   two writers planned from one revision, run in both orders; a text that
   closes the body early, that is a section, that holds a second
   declaration, that holds a `use`, that is two operands, for every slot
   kind of `CONSTRUCTS` and `ADMISSIBLE_SECTIONS`; a section inserted out
   of canonical order; an `insert` whose module path escapes its unit's
   root, or names `@std` or `dep/`; a plan that changes a claim, a row, a
   ceiling, or a pinned file and whose report lacks the entry; a pinned
   edit that writes anything, and an unpinned one that is refused; a `fmt
   --write` of a pinned module with and without the pin, of `project.vibon`,
   of a file under `dep/`; an `approve --write` reached through a plan; an
   envelope just over and just under the output bound for an applied edit;
   a plan whose `resultingDiagnostics` holds a warning only (it applies
   as `@command.ok`) and one with an error (it applies as
   `@command.diagnostics` with `applied: true`); a read-only command run
   with a leftover reserved file, a stale lock, and a pending journal
   present, compared byte for byte; `edit recover --write` run twice.
3. Each finding with a probe, the observed behaviour, the sentence it
   contradicts, a severity, and the file.
4. Write `evidence/review-edits.md`.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| every probe answered | positive | the probe list | each holds, fails, or is not run with a reason | execution model |
| every invariant read | positive | rows I6 to I11, I13, I17, I28, I29, I30 | each has a statement | architecture, section 2 |
| the tree after each refusal | positive | each refused probe | a recursive listing and every file's bytes equal those before | 03 rule 4: "Never truncate or create before authorization" |
| the tree after each recovery | positive | each crash probe | the recovered tree equals the plan's result byte for byte and its revision equals the journal's `resultingRevision` | Q15, Q47 |
| the assumption named | positive | the review's statement on the rename | it separates what holds by construction, what each platform documents, and what the release assumes | architecture, section 3 |
| the principle held | positive | the review's statement on refusals | every refusal the probes met is one of the four the principle admits | architecture, "The principle" |

## Diagnostics and schema changes

None.

## Validation

```powershell
git diff --check
```

Read: prints nothing.

## Stays unavailable

Unchanged.

## Excluded

Fixing anything (24); rename, imports, fix, and lint, which gate 35 reads.

## Completion evidence

- [ ] `evidence/review-edits.md` lists every probe with its result and
      every finding with its severity and file.
- [ ] The report names the reviewing model, the machine's capabilities,
      and the commit reviewed.
