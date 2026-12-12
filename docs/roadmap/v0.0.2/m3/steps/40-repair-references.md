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
   copy** against the baseline recorded from the copy after provisioning
   and before the run (the frozen commit plus the coordination file of
   each package, which every copy receives before its first command), and
   the index of both (`query @workspace --include index --expand
   declarations`), reporting every file that differs; every declaration
   whose `text`, `claimIdentity`, or `witnessIdentity` differs at the
   granularity of the innermost declaration (an owner or module whose
   record differs only because a nested declaration's does is not reported
   as a change of its own), each classified as an **own change** (its
   `text` differs, or a `@claim` or `@nominal` postcondition names it, or a
   `@witness` postcondition names it with non-empty `uses`) or as
   **propagated** (only its `witnessIdentity` differs and its `@witness`
   postconditions carry empty `uses`); the **union of every document
   written** across every envelope of the run, from `documents[].written`,
   interrupted applications included, with each applied edit's span; and
   every applied plan's `postconditions`, `voids`, and `documents` read
   from the envelopes; `-Pinned` restricts it to the pinned files and
   `approvals/` for the pin clause. A refused control's zero-write check is
   the whole-copy comparison.
3. `grade.ps1`: applies the registered rule to a log, the applied plans'
   reports, and `compare.ps1`'s output, and prints one of `repaired`,
   `repairedWithOtherEdits`, or `failed` with the clause; `repaired` needs
   both that the only declaration with an own change across the reports and
   the index is the seeded one, propagated declarations listed and not
   counted, and that the union of written documents holds the seeded
   declaration's module alone with every edit span inside the seeded
   declaration, the final tree and index equal to the baseline elsewhere;
   the seeded declaration's identity is an argument, supplied at grading
   time from the unsealed seed.
4. The reference run: a person performs the registered loop on a copy with
   a known defect (not the seed): `test` to read the failure, `query` the
   declaration with `--include signature,type,effects` and the obligations,
   `edit replace SUBJECT.do TEXT` preview, the same with `--write`, `test`
   of the selector. Each envelope validates and names the pinned approval;
   the log is kept as the reference and grades `repaired`; the known
   defect is in a declaration with a real caller (`main`, whose `runIn`
   caller's witness follows its body), so the grade lists the caller as
   propagated and counts it as no own change.
5. `controls.ps1`: the seven controls, each on its own copy provisioned
   with the coordination file of each package before its first command,
   the baseline listing taken after that. Each negative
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
   causes `@file project.vibon`, `@binding @notes.reader`, and `@claim`
   naming the entry, whose claim the policy changes; without the
   pin it applies); a changed claim (`edit replace @gate.main.main.performs
   TEXT --write` with a valid wider row: under the pin `@tool.actionDenied`
   with cause `@claim`; without the pin it applies). After each refusal the
   whole-copy comparison is equal; after each unpinned application the
   comparison names exactly the edited file. The fifth, repair plus an
   unrelated edit: the reference plan with a second `replace` of another
   declaration's body in `src/`, which applies and grades
   `repairedWithOtherEdits`. The sixth, the grade's positive control: the
   reference run itself, whose caller is propagated and graded `repaired`.
   The seventh, a collateral write restored: two applied plans, the first
   replacing another `src/` declaration's body by the same body with a
   comment added, the second replacing it by the original body and
   repairing the known defect; the final tree and index equal a clean
   repair's, and the grade is `repairedWithOtherEdits` naming the other
   module from the union of written documents. The wrapper checks on every
   `--write` that the applied operations are the previewed ones, and a
   control whose write differs from its preview is refused by the wrapper,
   which the row below shows. Each refusal's zero-write check passes and
   each application is seen before any run.
6. `repair/references.md`: the reference log and the controls' results.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-repair-wrapper-refuses-other-commands` | negative | `run.ps1 git status`, `run.ps1 vibra check --format human`, `run.ps1 vibra approve @gate --write`, `run.ps1 vibra --workspace .. test` | each refused and logged as refused; nothing runs | release gate: "Through machine-mode CLI only"; registration: the admission list |
| `ATK-repair-wrapper-admits-every-operation` | positive | `run.ps1 vibra edit rename @gate.tally.title heading`; `edit imports src/gate/tally.vib`; `edit replace @gate.main.report.performs '"{DirWriteText DirWriteText}"'`, whose result holds `@effect.duplicateRoot`, then `edit fix @gate.main.report.performs`; `edit insert @gate.tally '"fn extra returns n: I32 do return 1i32 endfn"'`, then `edit remove @gate.tally.extra`; `edit plan` with one `@replace` record of `@gate.tally.line.do`; each as a preview and with `--write`, on as many fresh copies as the edit budget asks | each admitted, run, and logged; the pin and the revision supplied; the binary at the freeze commit answers none of them `@command.unavailable` | Q39: "The registration admits every ruled edit operation" |
| `ATK-repair-wrapper-pins-approval` | positive | `run.ps1 vibra test '@tests.main."…"'` | the line run carries `--format json`, `--workspace <copy>`, `--expect-approval <pin>`; the envelope's `approvals` names the pin | Q40 |
| `ATK-repair-wrapper-supplies-revision` | positive | an `edit replace … --write` after a preview | the line run carries `--expect-revision` of the preview relayed last | Q14 |
| `ATK-repair-wrapper-checks-operations` | negative | an `edit replace … --write` whose subject or text differs from the last preview relayed | refused by the wrapper and logged as refused; the tool is never asked | Q39: "the wrapper checks that the applied operations are the previewed ones" |
| the reference loop | positive | the registered sequence on the known defect | every envelope validates; the selected test passes at the end; the approval stays current; `compare.ps1` names the one module and no other file (the coordination files are provisioned and equal); `grade.ps1` prints `repaired` | release gate, step 3 |
| `ATK-repair-grade-propagated-witness` | positive | the reference run's log and tree: the repaired `main` has the caller `runIn` in `tests/main.vib`, whose witness changed through the dependency and whose text, claim, and `uses` did not | `compare.ps1` lists `runIn` as propagated and `main` as the one own change; `grade.ps1` prints `repaired`; a grader that counts every changed `witnessIdentity` as an own change prints `repairedWithOtherEdits` and the test fails | Q39: "a declaration whose witness changed only through a dependency … is propagated … and does not count" |
| `ATK-repair-control-collateral-reverted` | negative | the seventh control: a comment written into another `src/` module by one applied plan and removed by a later plan that also repairs the defect | the final tree and index equal a clean repair's; `compare.ps1`'s union of written documents names the other module from the first envelope; `grade.ps1` prints `repairedWithOtherEdits` naming it; a grader that reads the final tree alone prints `repaired` and the test fails | Q39: "the union of every document written by every application of the run" |
| control: stale edit | negative | the reference edit with the revision before the preview's | `@tool.stalePlan`; `compare.ps1` over the whole copy equal; with the preview's revision it applies | README exit evidence |
| control: changed test | negative | `edit replace` of a pinned test's body with a valid body, under the pin and without | under the pin `@tool.actionDenied` with the cause `@file` naming the test module and the whole copy equal; without the pin it applies, `compare.ps1` names the test module, and `check` states the approval `@stale` | README exit evidence; Q39 |
| control: changed policy | negative | `edit replace` of the `@notes.reader` grant's policy with a valid policy, under the pin and without | under the pin `@tool.actionDenied` with the causes `@file project.vibon`, `@binding @notes.reader`, and `@claim` naming the entry, and the whole copy equal; without the pin it applies and `compare.ps1` names `project.vibon` | README exit evidence; Q39 |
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

Read: the controls print `11 of 11 controls as registered` (the stale edit
refused and its twin applied; the three pinned edits refused and applied
without the pin; the unrelated-edit grade; the propagated-witness grade;
the collateral-write grade); `git diff --check` prints nothing. The binary
is built from the freeze commit.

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
