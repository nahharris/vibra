# Step 41: repair-seeding

Kind: evidence. The repair scenario, third part: the seeder plants the
defect in a body as the registration says, records it in the sealed file,
and commits the seeded program; the seed is verified to fail exactly one
registered test without anyone else reading it; the seeded commit is the
frozen baseline.
Depends on: 40.
Crates: `examples`.

## Prerequisites

- Read: `docs/roadmap/v0.0.2/m3/repair/registration.md` "Seeding" and
  `repair/references.md`, written by steps 39 and 40.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `examples/gate/src/gate/tally.vib:1` | `//` | the code under repair the seeder may change |
| `examples/gate/tests/main.vib:1` | `//` | the pinned tests the seeder may not change |

Proposed: `examples/repair/seeded/` (a copy of the gate program with the
seed), `docs/roadmap/v0.0.2/m3/repair/seeding.md`.

## Files owned

- `examples/repair/seeded/`
- `docs/roadmap/v0.0.2/m3/repair/seeding.md`

## Ordered tasks

1. The seeder, as registered, copies `examples/gate/` to
   `examples/repair/seeded/`, changes the body of exactly one declaration
   of the code under repair, runs `check` (accepted, the approval in force)
   and `test` (exactly one item `@test.assertionFailed`, the others
   passed) through the wrapper, and writes the sealed file outside the
   repository with the declaration, the change, and the failing selector.
2. The seeder commits the seeded copy with the message
   `M3 step 41: repair seeding` and records the commit hash and the
   failing selector in `repair/seeding.md`, and nothing about the change.
   That commit is the frozen baseline the grader compares against.
3. The integrator verifies, without reading the seed: the approval of the
   seeded copy is current with the pinned identity (`check` has no
   diagnostic and states the pin `@current`), `test` fails exactly one
   item, the diff against `examples/gate/` touches one file under `src/`
   and only a body in it (the index of the seeded copy has the same
   `claimIdentity` for every declaration as the original's and one
   declaration's `text` differs; `compare.ps1` of step 40 prints that), and
   every file of the seeded copy is in canonical format (`fmt` of each is a
   no-op), so the baseline the grader compares against has no formatting
   a repair's print could change.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-repair-seed-sealed` | positive | the seeded copy and the sealed file | the sealed file is outside the repository; `repair/seeding.md` names the selector and the commit and no declaration; the runner's prompt names only the selector | release gate: "an independently seeded defect"; registration |
| one failing test | positive | `test` through the wrapper | exactly one `@test.assertionFailed` | registration: "exactly one registered test fails" |
| check passes under the pin | positive | `check` through the wrapper | accepted; `approvals` states the pin `@current` | release gate: "Start from an independently seeded defect and a failing test" |
| one body under `src/` | positive | `compare.ps1` of step 40 between `examples/gate` and `examples/repair/seeded` | one source file differs; no pinned file differs; every `claimIdentity` equal; exactly one declaration's `text` differs, whose identity the integrator does not read | registration: the seeding rule, the body of one declaration of the code under repair |
| the seeded copy is canonical | positive | `fmt` of every file of the seeded copy | every file unchanged | Q39: "The frozen seed tree is in canonical format" |

## Diagnostics and schema changes

None.

## Validation

```powershell
pwsh -NoProfile -File examples/repair/run.ps1 check
pwsh -NoProfile -File examples/repair/run.ps1 test
git diff --check
```

Read: `@command.ok`; `@command.testFailed` with one failed item; nothing.

## Stays unavailable

Unchanged.

## Excluded

The run (42).

## Completion evidence

- [ ] `repair/seeding.md` names the seeder's role, the commit, and the
      selector.
- [ ] The four verifications are in the report, by the integrator, who
      states that the seed was not read.
