# Step 38: m4-exit

Kind: evidence. The exit record of the milestone: each clause of the exit
evidence with the step, the test, and the recorded output that meets it;
the coverage audit of the M4 rows; what stays unavailable and who owes
it. The step claims the gate only if the recorded verdict is `agrees`.
Depends on: 37.
Crates: `vibra-conformance`.

## Prerequisites

- Read: the milestone's [README](../README.md);
  `docs/roadmap/v0.0.2/m4/evidence/agreement-run.md`, which step 37
  writes; the [owner table](../../m0/owners.md);
  the [M3 exit](../../m3/exit.md), for the record's form;
  [v0.0.3](../../../v0.0.3/README.md), which this record hands to.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-conformance/tests/it/coverage.rs:313` | `pub(super) fn audit(milestone: &Milestone) -> Findings {` | the audit over the M4 table, with every step landed |
| `crates/vibra-conformance/tests/it/coverage/m3.rs:1` | `//!` | the model of a milestone's exit audit |

## Files owned

- `docs/roadmap/v0.0.2/m4/exit.md`
- `docs/roadmap/v0.0.2/m4/README.md`
- `docs/roadmap/v0.0.2/README.md`
- `docs/roadmap/v0.0.2/m0/owners.md`
- `crates/vibra-conformance/tests/it/coverage/m4.rs`

## Ordered tasks

1. Run the audit with every step marked landed: every row of the
   architecture's table and every M4 row of the owner table has its test
   or case; a row that does not is fixed by its owning step's files or
   recorded as unmet.
2. Write the exit record: one section per clause of the exit evidence,
   with the step, the row, and the path of the recorded output; the gap
   inventory's counts by kind and owner; the open questions with their
   state; the non-claims of the registration, unchanged.
3. Write the handoff: what v0.0.3 M1 inherits (the inventories, the
   launch record, the admission table, the differential harness, the two
   archives, the written reviews it still owes), by file.
4. Set the milestone's status in the two READMEs, and in the owner table
   only what the audit shows.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| the audit passes with every step landed | positive | the M4 table against the tree | no row without a test or case | execution model, "Definition of done for a step" |
| every exit clause has its evidence | positive | the exit record against the README's three clauses | each clause names a step, a row, and a recorded output that exists | M4 README, "Exit evidence" |
| nothing is claimed beyond the record | negative | the record's claims against the registration's non-claims and the gap inventory | no claim for a row marked `gap` or a platform that printed a reason | M4 README, "Not in this milestone" |
| `build` stays unavailable | negative | the CLI's command table | `build` answers unavailable, as before the milestone | 05 Command surface |

## Diagnostics and schema changes

None.

## Validation

```powershell
cargo test --locked --offline -p vibra-conformance --all-features coverage
git diff --check
```

Read: both exit 0. Platforms: any one; the audit reads the tree.

## Stays unavailable

`build`; Linux and macOS executables; the full language on native code;
every row the gap inventory marks.

## Excluded

Any change under `crates` but the audit's table; claiming the release.

## Completion evidence

- [ ] The exit record exists, links every recorded output, and states the
      verdict.
- [ ] The audit passes.
- [ ] The READMEs and the owner table say what the record shows.
