# Step 40: repair-references

Kind: evidence. The repair scenario, second part: the wrapper the runner
goes through, a reference run of the loop by hand, and the four negative
controls with their positive twins, each passing before any seed is
planted.
Depends on: 39.
Crates: `examples`.

## Prerequisites

- Read: `docs/roadmap/v0.0.2/m3/repair/registration.md` (step 39) whole;
  [M2 pilot references](../../m2/pilot/references.md) as the model.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `examples/pilot/grade.ps1:1` | `<#` | the model of a scripted grader over the binary |
| `crates/vibra-cli/tests/it/gate.rs:1` | `//!` | the gate program's tests, the reference for its failing test |

Proposed: `examples/repair/run.ps1` (the wrapper),
`examples/repair/controls.ps1`, `examples/repair/compare.ps1` (the
whole-tree and index comparison), `examples/repair/grade.ps1` (the rule),
`docs/roadmap/v0.0.2/m3/repair/references.md`.

## Files owned

- `examples/repair/`
- `docs/roadmap/v0.0.2/m3/repair/references.md`

## Ordered tasks

1. `run.ps1 <command line>`: admits a line only when it matches the
   registration's list of command and operand shapes, every ruled edit
   operation included (`edit replace`, `edit insert`, `edit remove`, `edit
   plan`, `edit rename`, `edit imports`, `edit fix`, each with and without
   `--write`); refuses any other program, any `approve`, any `edit
   recover`, and any global option the runner writes; supplies `--format
   json`, `--workspace <copy>`, `--expect-approval <pin>` where the
   registration says, and `--expect-revision <last preview's revision>` on
   a `--write`; runs the registered `vibra` binary; appends the command,
   the exit code, and the envelope to `log.tsv` and `envelopes/<n>.json`;
   counts commands and applied edits against the budget; validates each
   envelope against the schema.
2. `compare.ps1`: the recursive listing and every byte of the **whole
   copy** against the frozen baseline commit, and the index of both (`query
   @workspace --include index --expand declarations`), reporting every
   file that differs, every declaration whose `text` differs, and every
   declaration whose `claimIdentity` differs; `-Pinned` restricts it to the
   pinned files and `approvals/` for the pin clause. A negative control's
   zero-write check is the whole-copy comparison.
3. `grade.ps1`: applies the registered rule to a log, the applied plans'
   reports, and `compare.ps1`'s output, and prints one of `repaired`,
   `repairedWithOtherEdits`, or `failed` with the clause; the seeded
   declaration's identity is an argument, supplied at grading time from the
   unsealed seed.
4. The reference run: a person performs the registered loop on a copy with
   a known defect (not the seed): `test` to read the failure, `query` the
   declaration with `--include signature,type,effects` and the obligations,
   `edit replace SUBJECT.do TEXT` preview, the same with `--write`, `test`
   of the selector. Each envelope validates and names the pinned approval;
   the log is kept as the reference and grades `repaired`.
5. `controls.ps1`: the five controls on a copy. The positive twin is the
   reference run's `edit replace <the declaration>.do TEXT --write` under
   the pin and the current revision, which applies. Each negative is the
   same edit with exactly one condition changed: a stale edit
   (`--expect-revision` of the previous revision, `@tool.stalePlan`); a
   replaced test (the subject moved to a test's body,
   `'@tests.main."…".do'`, under the pin, `@tool.actionDenied` naming the
   approval); a changed policy (the subject moved to a grant of the project
   file, `'@"project.vibon".targets.(@gate).grants.(@notes.reader)'`, under
   the pin, `@tool.actionDenied` with `kind: @binding`); a changed claim
   (the subject moved to the entry's `performs` section,
   `@gate.main.main.performs`, under the pin, `@tool.actionDenied` with
   `kind: @claim`). After each negative the whole-copy comparison is equal.
   The fifth, repair plus an unrelated edit: the twin's plan with a second
   `replace` of another declaration's body in `src/`, which applies and
   grades `repairedWithOtherEdits`. Each negative's zero-write check passes
   and each twin's write is seen before any run.
6. `repair/references.md`: the reference log and the controls' results.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-repair-wrapper-refuses-other-commands` | negative | `run.ps1 git status`, `run.ps1 vibra check --format human`, `run.ps1 vibra approve @gate --write`, `run.ps1 vibra edit recover --write`, `run.ps1 vibra --workspace .. test` | each refused and logged as refused; nothing runs | release gate: "Through machine-mode CLI only"; registration: the admission list |
| `ATK-repair-wrapper-admits-every-operation` | positive | `run.ps1 vibra edit rename @gate.tally.count n`, `edit imports src/gate/tally.vib`, `edit fix @gate.tally.count`, `edit insert`, `edit remove`, `edit plan`, each as a preview and with `--write` | each admitted, run, and logged; the pin and the revision supplied | Q39: "The registration admits every ruled edit operation" |
| `ATK-repair-wrapper-pins-approval` | positive | `run.ps1 vibra test '@tests.main."…"'` | the line run carries `--format json`, `--workspace <copy>`, `--expect-approval <pin>`; the envelope's `approvals` names the pin | Q40 |
| `ATK-repair-wrapper-supplies-revision` | positive | an `edit replace … --write` after a preview | the line run carries `--expect-revision` of the preview relayed last | Q14 |
| the reference loop | positive | the registered sequence on the known defect | every envelope validates; the selected test passes at the end; the approval stays current; `grade.ps1` prints `repaired` | release gate, step 3 |
| control: stale edit | negative | the twin's command with the previous revision | `@tool.stalePlan`; `compare.ps1` over the whole copy equal; the twin applies | README exit evidence |
| control: replaced test | negative | the twin's command with its subject moved to a test's body | `@tool.actionDenied` naming the approval the edit would void, `kind: @file`; the whole copy equal; the twin applies | README exit evidence |
| control: changed policy | negative | the twin's command with its subject moved to a grant | `@tool.actionDenied` with `kind: @binding` at the leaf; the whole copy equal; the twin applies | README exit evidence |
| control: changed claim | negative | the twin's command with its subject moved to the entry's `performs` | `@tool.actionDenied` with `kind: @claim`; the whole copy equal; the twin applies | README exit evidence |
| `ATK-repair-control-unrelated-edit` | positive | the twin's plan with a second `replace` of another body in `src/` | applies; `grade.ps1` prints `repairedWithOtherEdits` naming the other declaration; the gate's rule rejects it | Q39: "A fifth control, repair plus an unrelated edit" |
| budget counted | positive | 41 commands through the wrapper | the 41st is refused; a grader command does not count | registration: the budget |

## Diagnostics and schema changes

None.

## Validation

```powershell
pwsh -NoProfile -File examples/repair/controls.ps1 -Vibra target/debug/vibra.exe
git diff --check
```

Read: the controls print `10 of 10 controls as registered` (five negatives,
four twins, and the unrelated-edit grade); `git diff --check` prints
nothing. The binary is built from the freeze commit.

## Stays unavailable

Unchanged.

## Excluded

Seeding (41); the run (42).

## Completion evidence

- [ ] `repair/references.md` holds the reference log and each control's
      command, code, zero-write check, twin, and result.
- [ ] The wrapper's refusals were seen.
- [ ] No seed was planted.
