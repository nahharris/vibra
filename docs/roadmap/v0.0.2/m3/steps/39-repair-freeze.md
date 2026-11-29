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
Crates: `examples`.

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

Proposed: `docs/roadmap/v0.0.2/m3/repair/registration.md`;
`examples/gate/approvals/gate.vibon`, written by `approve --write` at the
freeze commit and committed with the registration.

## Files owned

- `docs/roadmap/v0.0.2/m3/repair/registration.md`
- `examples/gate/approvals/`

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
   both that the only declaration with an own change (its own text in the
   index, its claim, or its own use and choice facts, a `@witness`
   postcondition with non-empty `uses`) is the seeded one, at the
   granularity of the innermost declaration, a witness changed only through
   a dependency listed as propagated and not counted, and that the union of
   every document written by every application of the run, read from each
   envelope's `documents[].written`, interrupted applications included,
   holds the seeded declaration's module alone, every applied edit span in
   it inside the seeded declaration, the grade read from the runner's
   ordered log, from every applied plan's report, and from the grader's
   comparison of the whole tree and the index with the frozen baseline; the
   provisioning of every copy (the reference, the controls, the seeded copy)
   with the coordination file of each of its packages before any command,
   so that the baseline and a refused edit's tree compare equal and the file
   clause has no exception; the exclusions; the seven controls, each
   negative one actual edit previewed on its own copy and applied with and
   without the one pin that should refuse it, the comparison after a
   refused control of the whole tree, the control "repair plus an unrelated
   edit" that must grade `repairedWithOtherEdits`, and the two controls of
   the grade (a one-body repair with a real caller graded `repaired`, a
   comment written to another module and reverted in a later plan graded
   `repairedWithOtherEdits`), all before the run; the record's contents; the
   freeze commit and the date.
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
| the grade sees what changed | positive | the pass rule | the three outcomes are defined from the plans' reports and the grader's tree and index comparison; `repaired` requires both that the only declaration with an own change (text, claim, or own use and choice facts) is the seeded one, counted at the innermost declaration so a module's or an owner's aggregate record is no second change and a caller's propagated witness is listed and not counted, and that the union of documents written across every application holds the seeded module alone with every edit span inside the seeded declaration; collateral text or files, a write later restored included, grade `repairedWithOtherEdits`, which the gate does not accept | Q39: "The grade is of the loop and of what the run changed" |
| the seven controls | positive | the controls section | stale edit, changed test, changed policy, changed claim, each one actual edit with the command, the expected code under the pin, the application without the pin, the whole-tree zero-write check after the refusal, and the twin; repair plus an unrelated edit, graded `repairedWithOtherEdits`; the one-body repair with a real caller, graded `repaired`; the comment written and reverted, graded `repairedWithOtherEdits` | README exit evidence; Q39 |
| the copies are provisioned | positive | the provisioning section | every copy holds `.vibra-lock` in the root and in `gate-pure/` before its first command, the committed approval `examples/gate/approvals/gate.vibon` is the one the pin names, and the baseline listing is taken after provisioning, so a refused edit's whole-tree comparison sees no difference | Q39; Q56 |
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

- [ ] `repair/registration.md` and `examples/gate/approvals/gate.vibon`
      are committed, the approval's identity equals the registration's pin,
      and the registration names its freeze commit in the following
      commit's report.
- [ ] The ten rows are answered in the report.
- [ ] No defect was seeded and no run was made.
