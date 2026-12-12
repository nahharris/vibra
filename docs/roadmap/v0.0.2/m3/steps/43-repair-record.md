# Step 43: repair-record

Kind: evidence. The repair scenario, last part: the registered rule applied
to the runner's log and the grader's results, the dated record, and what
the scenario does not show.
Depends on: 42.
Crates: none.

## Prerequisites

- Read: `docs/roadmap/v0.0.2/m3/repair/registration.md` "Pass rule",
  "Exclusions", "What the record reports", and `repair/run.md`, written by
  steps 39 and 42; [M2 pilot observation](../../m2/pilot/observation.md) as
  the model.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `docs/roadmap/v0.0.2/m2/pilot/observation.md:1` | `# Model-writing pilot: observation` | the shape of a dated record |

Proposed: `docs/roadmap/v0.0.2/m3/repair/observation.md`.

## Files owned

- `docs/roadmap/v0.0.2/m3/repair/observation.md`

## Ordered tasks

1. Apply the registered pass rule to `run.md` with `grade.ps1`, each
   clause answered with the command or comparison that shows it: from the
   runner's ordered log, the failure read, the declaration queried with its
   type, contracts, and effects, a preview, an apply carrying the preview's
   revision and the same operations, and the selected test rerun and
   passed; from the grader, the whole suite passed, every pinned file and
   `approvals/` equal to the frozen baseline byte for byte, the approval
   named in every envelope equal to the pin, the declarations with an own
   change (text, claim, or own use and choice facts) across every applied
   plan's report and the index, counted at the innermost declaration, with
   the propagated witnesses listed apart, and the union of every document
   written by every application, interrupted ones included, with each
   applied edit's span, beside the files whose bytes differ between the
   tree before the run and after it; every envelope valid; the controls
   passed before the run; the budget kept. The two clauses "the only
   declaration with an own change is the seeded one" and "the only document
   written is the seeded declaration's module, every edit span inside the
   seeded declaration" need the seed, so the seed is unsealed first, by the
   grader, after every other clause is answered and before these; the
   outcome is `repaired`, `repairedWithOtherEdits` (with the other
   declarations or documents listed), or `failed` (with the clause).
2. Record the deviations from the registration, if any, and what the
   scenario does not show: one program, one seed, one model, one run.
3. The record is dated. If the outcome is not `repaired`, the record says
   so and names the clause or the other declarations; the exit step then
   records the gate as not met and the milestone does not exit. A second
   run needs a dated amendment and a new seed.
4. The unsealed seed is written into the record after the outcome.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| every clause answered | positive | the pass rule | each clause has its command and result, read from the log or the grader | registration; Q39 |
| the controls precede the run | positive | the commits of steps 40 and 42 | 40's commit is an ancestor of 42's | execution model: evidence registered before gathered |
| the seed unsealed last | positive | the record | every clause but the two seeded-declaration clauses is answered before the seed is unsealed; the seed appears after the outcome | registration |
| the end state alone decides nothing | negative | an invented log in which the selected test passes and the approval is current but a pinned byte differs from the baseline | the rule answers `failed` | Q39 |
| collateral edits are graded | negative | an invented log and tree in which the suite passes, the pins hold, and a second declaration's text differs from the baseline; then one in which only a second file's bytes differ while no declaration record does; then one in which the final tree and index equal the baseline but for the seed while an earlier envelope's `documents` lists another module as written | the rule answers `repairedWithOtherEdits` naming the declaration, then naming the file, then naming the module from the union of written documents, and the gate is not met | Q39: the three outcomes, both conditions; "the union of every document written by every application" |
| aggregates are no second change | positive | an invented index in which the seeded declaration's text and its module's aggregate record differ and nothing else | the rule answers `repaired`: the module's record differs only because the nested declaration's does | Q39: the granularity |
| propagated witnesses do not count | positive | an invented log in which a caller's `witnessIdentity` differs while its text is equal and its `@witness` postcondition carries empty `uses`; then one in which the caller's `uses` is not empty | the rule answers `repaired` with the caller listed as propagated, then `repairedWithOtherEdits` naming the caller | Q39: "a declaration whose witness changed only through a dependency … does not count" |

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

Changing the rule after the run.

## Completion evidence

- [ ] `repair/observation.md` is dated, answers the rule, and names the
      freeze, seeding, and run commits.
