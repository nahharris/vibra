# Step 25: review-edits

Kind: evidence. The adversarial review of the focused edit lane: an
independent model reads the code of steps 05, 06, 09, 11, 17, and 19
against the chapters and rows I6 to I11, I13, I17, I28 to I32, and tries
to make the tool write where it must not, write under a name that refers to
a partial document, let a vibra command read a tree between two moves,
report written what is not, begin a write whose report is not returned,
report in a plan less than the result changes, say something false after a
move failed, or refuse what the principle admits. It changes no code.
Depends on: 19.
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

The files of steps 05, 06, 09, 11, 17, 19: `crates/vibra-fs-scope/src/`,
`crates/vibra-syntax/src/slot.rs`, `crates/vibra-workspace/src/slot.rs`,
`crates/vibra-workspace/src/edit/plan.rs`, `staged.rs`, `operations.rs`,
`coordination.rs`, `apply.rs`, `format_plan.rs`,
`crates/vibra-cli/src/edit/replace.rs`, `insert.rs`, `remove.rs`,
`plan.rs`, `write.rs`, `fmt.rs`.

## Files owned

- `docs/roadmap/v0.0.2/m3/evidence/review-edits.md`

## Ordered tasks

1. The reviewer is a model other than the one that wrote the five steps,
   with the chapters, this plan, and the merged tree, on a Windows machine
   with Developer Mode, 8.3 names, and a case-sensitive directory, and
   with the pull request's Linux and macOS logs for the rows it cannot run.
2. Probes it must try, at least: a plan document whose path differs by
   case from the real name; a junction placed between the capture and the
   first move; a leftover reserved file that is a link, a directory, or a
   file with two names; a reader suspended across an entire write, over two
   packages, in the root package and in a `@path` dependency's own
   directory; a dependency-root writer while the parent holds the set; a
   set that grows during discovery; two writers whose discovery orders
   differ; a reader that starts in a package with no coordination file while
   a writer creates it; a writer killed while holding the exclusive locks
   (no file may need removing); a coordination file that is a link, a
   directory, or a file with two names, and one replaced after it was
   opened; a child process of a holder; a failure injected at every point
   before the first move, and a failure injected at each move of a
   three-document plan (the result must say exactly which documents were
   written, the revision must be captured from the tree as it is, and the
   report must be marked as describing the plan), and a kill between two
   moves followed by `check` (it must read the tree as it is and name its
   own revision) and by a pinned command (it must refuse the stale
   approval); a directory flush that fails after a move; a created
   document's name that appears after the preflight (it must not be
   overwritten); a reader holding a destination across its move; a
   destination with two hard links; a destination made read-only after the
   preflight; a read-only destination on each platform against the platform
   table; each of the three exchanges inside the held directory on Linux
   and macOS (the documentation must claim no detection); an unedited
   imported module changed between the capture and the first move; a file
   only the staged capture read changed in the same interval; a plan that
   adds an existing dependency on an unchanged tree (it must apply); a path
   the staged capture found absent that appears before the first move; two
   writers planned from one revision, run in both orders; a text that
   closes the body early, that is a
   section, that holds a second declaration, that holds a `use`, that is
   two operands, that holds an unterminated string, for every slot kind of
   `CONSTRUCTS` and `ADMISSIBLE_SECTIONS`; a body ending in a line comment
   and a `use` under a leading comment (the shape must hold); a `performs
   {}` and a respelled atom part in a fragment (the shape must hold although
   the tokens differ); a section inserted out of canonical order; the only
   case of a variant removed; an `insert` into a directory of modules, and
   one whose module path escapes its unit's root, or names `@std` or `dep/`;
   a project edit that adds a root or a dependency whose modules the report
   must show checked; a case inserted that makes an untouched `match`
   incomplete; a plan that changes a claim, a written ceiling, a performed
   row, a target ceiling, a recipe, a use's target, or a pinned file and
   whose report lacks the entry; a widened `performs` reported as
   `@effects`; a grant edit whose `voids` lacks the `@file` cause; a pinned
   edit that writes anything, and an unpinned one that is refused; a pin of
   another target on `run`; a stale pin admitted because `voids` was empty;
   a `fmt --write` of a pinned module with and without the pin, of
   `project.vibon` with and without the pin (it must void), of a standalone
   `.vibon` under a stale pin (it must refuse), of a file under `dep/`; an
   `approve --write` reached through a plan; an applied result just over the
   output bound (nothing may be written) and just under it; a plan whose
   `resultingDiagnostics` holds a warning only (it applies as
   `@command.ok`) and one with an error (it applies as
   `@command.diagnostics` with `applied: true`); a read-only command run
   with a leftover reserved file, with and without a coordination file,
   compared byte for byte.
3. Each finding with a probe, the observed behaviour, the sentence it
   contradicts, a severity, and the file.
4. Write `evidence/review-edits.md`.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| every probe answered | positive | the probe list | each holds, fails, or is not run with a reason | execution model |
| every invariant read | positive | rows I6 to I11, I13, I17, I28 to I32 | each has a statement | architecture, section 2 |
| the tree after each refusal | positive | each refused probe | a recursive listing and every file's bytes equal those before | 03 rule 4: "Never truncate or create before authorization" |
| the tree after each interrupted write | positive | each failed-move probe | the tree holds exactly the documents the result reports `written`, the others their old bytes; `resultingRevision` equals the revision `check` names | Q15, Q47 |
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

Fixing anything (26); rename, imports, fix, and lint, which gate 37 reads.

## Completion evidence

- [ ] `evidence/review-edits.md` lists every probe with its result and
      every finding with its severity and file.
- [ ] The report names the reviewing model, the machine's capabilities,
      and the commit reviewed.
