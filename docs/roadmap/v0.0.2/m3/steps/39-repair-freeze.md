# Step 39: repair-freeze

Kind: evidence. The repair scenario, first part: its registration is
frozen against the merged focused lanes and every command the wrapper
registers or the grader runs, before anyone seeds a defect or runs a repair.
Nothing in it can be chosen after a result is seen. The binary built at the
freeze commit holds every operation the wrapper admits (`edit rename`,
`edit imports`, `edit fix` included) and the index the grader compares, so
the freeze waits for steps 30 to 33; the other breadth commands run beside
the scenario and are required by the exit, not by this freeze.
Depends on: 24, 26, 28, 30, 31, 32, 33.
Crates: none.

## Prerequisites

- Read: [v0.0.2 release gate](../../README.md#release-gate), step 3;
  [M3 README](../README.md) exit evidence; [M2 pilot registration](../../m2/pilot/registration.md)
  as the model of a frozen protocol; [execution model](../../../execution.md);
  [architecture](../architecture.md) "The principle", rows I25 to I27;
  [questions](../spec-questions.md) Q14, Q39, Q40.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-cli/src/lib.rs:68` | `pub fn run` | the one interface the runner may use, through `vibra --format json` |
| `examples/gate/project.vibon:1` | `{` | the release program the scenario repairs |

Proposed: `docs/roadmap/v0.0.2/m3/repair/registration.md`.

## Files owned

- `docs/roadmap/v0.0.2/m3/repair/registration.md`

## Ordered tasks

1. The registration states: the program (`examples/gate/` with its tests
   and its `@path` dependency, under an approval of `@gate` written by
   `approve --write` at the freeze commit and committed with it, every file
   of it in canonical format, which the freeze checks by `fmt` of each file
   being a no-op, so that printing a document changes nothing a repair does
   not touch); the **pin** (the approval's identity, the SHA-256 of
   `approvals/gate.vibon`, written into the registration, which the repair
   copy cannot change); the **frozen baseline** (the commit of the seeded
   copy before the run, against which every pinned byte, the approval file,
   and every other file are compared);
   the seeder (a person or a model session that is not the runner's, named
   by role, with the exact model identifier where a model); the seeding
   rule (the body of one declaration of the code under repair changed so
   that exactly one registered test fails and `check` passes; the seed
   recorded in a sealed file outside the repository the runner never
   reads; the seeded commit's hash recorded after seeding, before the
   run); the runner (one model session, exact identifier, the whole system
   prompt, which permits commands through the wrapper of step 40 only, and
   gives the failing test's selector and nothing about the defect); the
   wrapper's admission list, by command and operand shape: `test` with no
   operand or one selector atom; `query` with one subject and `--include`
   and `--expand` values from the chapter's tables; every ruled edit
   operation, `edit replace`, `edit insert`, `edit remove` with one slot
   atom and a text, `edit plan` with a list of operation records, `edit
   rename` with one atom and a name, `edit imports` with one path, `edit
   fix` with one atom, each with or without `--write`; `check`; nothing
   else, and never `approve` or a global option the runner writes; the
   wrapper's additions to every command: `--format json`, `--workspace <the
   repair copy>`, `--expect-approval <the pin>` on `check`, `test`, and
   every `edit`, and `--expect-revision <the revision of the last preview
   relayed>` on every `--write`, whose operations the wrapper requires to be
   those of that preview; the budget (at most 40 runner commands, at most 3
   applied edits, one retry of a provider failure; the grader's commands
   counted apart); the pass rule of Q39 with its three registered outcomes
   (`repaired`, `repairedWithOtherEdits`, `failed`), `repaired` requiring
   both that across every applied plan's report the only declaration whose
   own text, claim, or witness changed is the seeded one, at the
   granularity of the innermost declaration, and that the only files whose
   bytes differ between the tree before the run and after it are the seeded
   declaration's module and the coordination file, the grade read from the
   runner's ordered log, from every applied plan's report, and from the
   grader's comparison of the whole tree and the index with the frozen
   baseline; the exclusions; the five controls, each negative one actual
   edit previewed on its own copy and applied with and without the one pin
   that should refuse it, the comparison after a refused control of the
   whole tree, and the control "repair plus an unrelated edit" that must
   grade `repairedWithOtherEdits`, all before the run; the record's
   contents; the freeze commit and the date.
2. The grader is the toolchain at the freeze commit; a later commit may
   build it only if it changes no engine code.
3. From the freeze commit the registration changes only by a dated
   amendment written before the runs it affects.

## Test matrix

Checks of the registration itself, by reading, recorded in the report.

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| separation | positive | the seeder and runner sections | different sessions or a person; the seed is sealed from the runner | release gate: "an independently seeded defect"; README: "seeded by someone other than the author of the repair run" |
| machine mode only, by shape | positive | the system prompt and the wrapper's admission list | every admitted command is a listed command with listed operand shapes; every ruled edit operation is listed; `approve` is absent; every command carries `--format json`; every command the list names is held by the binary at the freeze commit (steps 30 to 33 are merged) | release gate: "Through machine-mode CLI only"; Q39: "The registration admits every ruled edit operation" |
| the seed tree is canonical | positive | `fmt` of every file of `examples/gate/` at the freeze commit | every file unchanged, so a printed document differs from the baseline only where the plan's edits lie | Q39: "The frozen seed tree is in canonical format" |
| the pin is outside the copy | positive | the pin section | the identity is written in the registration and supplied by the wrapper; the copy's approval file cannot change it | Q40 |
| the loop is complete | positive | the pass rule | names reading the failure, querying the declaration, its type, contracts, and effects, previewing, applying with the preview's revision and the same operations, and rerunning the selected test, all read from the runner's log; then the grader's whole-suite pass and the whole-tree comparison | release gate, step 3; Q39 |
| the grade sees what changed | positive | the pass rule | the three outcomes are defined from the plans' reports and the grader's tree and index comparison; `repaired` requires both that the only declaration whose own text, claim, or witness changed is the seeded one, counted at the innermost declaration so a module's or an owner's aggregate record is no second change, and that the only files whose bytes differ are the seeded module and the coordination file; collateral text or files grade `repairedWithOtherEdits`, which the gate does not accept | Q39: "The grade is of the loop and of what the run changed" |
| the five controls | positive | the controls section | stale edit, changed test, changed policy, changed claim, each one actual edit with the command, the expected code under the pin, the application without the pin, the whole-tree zero-write check after the refusal, and the twin; and repair plus an unrelated edit, graded `repairedWithOtherEdits` | README exit evidence; Q39 |
| the principle kept | positive | the admission list and the controls | every refusal the controls expect is a pin, a revision, or an ill-formed line; no control expects the tool to refuse a change for what it changes; the grade restricts the scenario, not the tool | architecture, "The principle" |
| the rule is decidable | positive | three invented command logs | each gives one answer | M2 README: "under its registered rule" |
| an unregistered choice | negative | a draft that leaves the runner's model open, or the pin blank | the freeze is refused until fixed | execution model: evidence is registered before it is gathered |

## Diagnostics and schema changes

None.

## Validation

```powershell
git diff --check
git log -1 --format=%H -- docs/roadmap/v0.0.2/m3/repair/registration.md
```

Read: the first prints nothing; the second prints the freeze commit, which
the registration names in the following commit.

## Stays unavailable

Unchanged.

## Excluded

Seeding, running, changing the specification; the breadth commands.

## Completion evidence

- [ ] `repair/registration.md` is committed and names its freeze commit in
      the following commit's report.
- [ ] The nine rows are answered in the report.
- [ ] No defect was seeded and no run was made.
