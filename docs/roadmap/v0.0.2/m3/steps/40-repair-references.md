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
   `--write`); refuses any other program, any `approve`, and any global
   option the runner writes; supplies `--format json`, `--workspace <copy>`,
   `--expect-approval <pin>` where the registration says, and
   `--expect-revision <last preview's revision>` on a `--write`, and refuses
   a `--write` whose operations and subjects are not those of the last
   preview relayed; runs the registered `vibra` binary; appends the
   command, the exit code, and the envelope to `log.tsv` and
   `envelopes/<n>.json`; counts commands and applied edits against the
   budget; validates each envelope against the schema.
2. `compare.ps1`: the recursive listing and every byte of the **whole
   copy** against the frozen baseline commit, and the index of both (`query
   @workspace --include index --expand declarations`), reporting every file
   that differs, every declaration whose `text`, `claimIdentity`, or
   `witnessIdentity` differs at the granularity of the innermost
   declaration (an owner or module whose record differs only because a
   nested declaration's does is not reported as a change of its own), and
   every applied plan's `postconditions`, `voids`, and `documents` read from
   the envelopes; `-Pinned` restricts it to the pinned files and
   `approvals/` for the pin clause. A refused control's zero-write check is
   the whole-copy comparison.
3. `grade.ps1`: applies the registered rule to a log, the applied plans'
   reports, and `compare.ps1`'s output, and prints one of `repaired`,
   `repairedWithOtherEdits`, or `failed` with the clause; `repaired` needs
   both that the only declaration changed across the reports and the index
   is the seeded one and that the only files whose bytes differ are the
   seeded declaration's module and `.vibra-lock`; the seeded declaration's
   identity is an argument, supplied at grading time from the unsealed
   seed.
4. The reference run: a person performs the registered loop on a copy with
   a known defect (not the seed): `test` to read the failure, `query` the
   declaration with `--include signature,type,effects` and the obligations,
   `edit replace SUBJECT.do TEXT` preview, the same with `--write`, `test`
   of the selector. Each envelope validates and names the pinned approval;
   the log is kept as the reference and grades `repaired`.
5. `controls.ps1`: the five controls, each on its own copy. Each negative
   is one actual edit, previewed on its copy, then applied with the one pin
   that should refuse it and, on a fresh copy, without it: a stale edit (the
   reference run's `edit replace <the declaration>.do TEXT --write` with
   the `--expect-revision` of the revision before the preview's,
   `@tool.stalePlan`; the same line with the preview's revision applies); a
   changed test (`edit replace '@tests.main."…".do' TEXT --write` with a
   valid test body: under the pin `@tool.actionDenied` with cause `@file`
   naming the test module; without the pin it applies and `check` states
   the approval `@stale`); a changed policy (`edit replace
   '@"project.vibon".targets.(@gate).grants.(@notes.reader).policy' TEXT
   --write` with a valid policy: under the pin `@tool.actionDenied` with
   causes `@file project.vibon` and `@binding @notes.reader`; without the
   pin it applies); a changed claim (`edit replace @gate.main.main.performs
   TEXT --write` with a valid wider row: under the pin `@tool.actionDenied`
   with cause `@claim`; without the pin it applies). After each refusal the
   whole-copy comparison is equal; after each unpinned application the
   comparison names exactly the edited file. The fifth, repair plus an
   unrelated edit: the reference plan with a second `replace` of another
   declaration's body in `src/`, which applies and grades
   `repairedWithOtherEdits`. The wrapper checks on every `--write` that the
   applied operations are the previewed ones, and a control whose write
   differs from its preview is refused by the wrapper, which the row below
   shows. Each refusal's zero-write check passes and each application is
   seen before any run.
6. `repair/references.md`: the reference log and the controls' results.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-repair-wrapper-refuses-other-commands` | negative | `run.ps1 git status`, `run.ps1 vibra check --format human`, `run.ps1 vibra approve @gate --write`, `run.ps1 vibra --workspace .. test` | each refused and logged as refused; nothing runs | release gate: "Through machine-mode CLI only"; registration: the admission list |
| `ATK-repair-wrapper-admits-every-operation` | positive | `run.ps1 vibra edit rename @gate.tally.count n`, `edit imports src/gate/tally.vib`, `edit fix @gate.tally.count`, `edit insert`, `edit remove`, `edit plan`, each as a preview and with `--write` | each admitted, run, and logged; the pin and the revision supplied; the binary at the freeze commit answers each as supported | Q39: "The registration admits every ruled edit operation" |
| `ATK-repair-wrapper-pins-approval` | positive | `run.ps1 vibra test '@tests.main."…"'` | the line run carries `--format json`, `--workspace <copy>`, `--expect-approval <pin>`; the envelope's `approvals` names the pin | Q40 |
| `ATK-repair-wrapper-supplies-revision` | positive | an `edit replace … --write` after a preview | the line run carries `--expect-revision` of the preview relayed last | Q14 |
| `ATK-repair-wrapper-checks-operations` | negative | an `edit replace … --write` whose subject or text differs from the last preview relayed | refused by the wrapper and logged as refused; the tool is never asked | Q39: "the wrapper checks that the applied operations are the previewed ones" |
| the reference loop | positive | the registered sequence on the known defect | every envelope validates; the selected test passes at the end; the approval stays current; `compare.ps1` names the one module and `.vibra-lock` and no other file; `grade.ps1` prints `repaired` | release gate, step 3 |
| control: stale edit | negative | the reference edit with the revision before the preview's | `@tool.stalePlan`; `compare.ps1` over the whole copy equal; with the preview's revision it applies | README exit evidence |
| control: changed test | negative | `edit replace` of a pinned test's body with a valid body, under the pin and without | under the pin `@tool.actionDenied` with the cause `@file` naming the test module and the whole copy equal; without the pin it applies, `compare.ps1` names the test module, and `check` states the approval `@stale` | README exit evidence; Q39 |
| control: changed policy | negative | `edit replace` of the `@notes.reader` grant's policy with a valid policy, under the pin and without | under the pin `@tool.actionDenied` with the causes `@file project.vibon` and `@binding @notes.reader` and the whole copy equal; without the pin it applies and `compare.ps1` names `project.vibon` | README exit evidence; Q39 |
| control: changed claim | negative | `edit replace @gate.main.main.performs` with a valid wider row, under the pin and without | under the pin `@tool.actionDenied` with the cause `@claim` and the whole copy equal; without the pin it applies and the report holds `@ceiling` and `@claim` | README exit evidence; Q39 |
| `ATK-repair-control-unrelated-edit` | positive | the reference plan with a second `replace` of another body in `src/` | applies; `grade.ps1` prints `repairedWithOtherEdits` naming the other declaration; the gate's rule rejects it | Q39: "A fifth control, repair plus an unrelated edit" |
| budget counted | positive | 41 commands through the wrapper | the 41st is refused; a grader command does not count | registration: the budget |

## Diagnostics and schema changes

None.

## Validation

```powershell
pwsh -NoProfile -File examples/repair/controls.ps1 -Vibra target/debug/vibra.exe
git diff --check
```

Read: the controls print `9 of 9 controls as registered` (the stale edit
refused and its twin applied; the three pinned edits refused and applied
without the pin; the unrelated-edit grade); `git diff --check` prints
nothing. The binary is built from the freeze commit.

## Stays unavailable

Unchanged.

## Excluded

Seeding (41); the run (42).

## Completion evidence

- [ ] `repair/references.md` holds the reference log and each control's
      command, preview, code under the pin, zero-write check, application
      without the pin, and result.
- [ ] The wrapper's refusals were seen.
- [ ] No seed was planted.
