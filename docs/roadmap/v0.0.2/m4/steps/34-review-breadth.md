# Step 34: review-breadth

Kind: evidence. The third gate: an independent review of the comparison
itself, the submission evidence, and the two inventories, before the
agreement is registered. The reviewer did not write steps 30 to 33.
Depends on: 32, 33.
Crates: none.

## Prerequisites

- Read: [architecture](../architecture.md) sections 3 and 4; the guides
  and reports of steps 30 to 33; the nine cases of step 06 with their
  expectations;
  [07 Differential execution](../../../../spec/07-diagnostics-and-conformance.md#differential-execution).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-conformance/src/workspace_run.rs:33` | `pub struct WorkspaceRunHandler` | the handler the expectations already pass under |

## Files owned

- `docs/roadmap/v0.0.2/m4/evidence/review-breadth.md`

## Ordered tasks

1. Attack each invariant I13, I19 to I21, I28, I29, and I31 of the
   architecture with an input its rows do not hold.
2. Questions: can the three executors agree while all are wrong, on any
   of the nine cases; is each expectation what the chapters require?
   Does the comparison compare everything the exit names: result, exit
   code, trace? Is anything excused from it? Can a `matched` cell be
   true by accident of an empty document? Does `Watched` see every
   dispatch of each executor, and can a request reach the broker around
   it? Is any gap missing from
   the inventory: take five constructs of the chapters at random and
   find each a row. Does any row run on Windows only without saying so
   elsewhere?
3. Rule on each finding: fixed in step 35, or tabled with an owner.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| every invariant was attacked | positive | the review document | each listed invariant has an input and an outcome | architecture, section 3 |
| five constructs were sampled | positive | the review document | each named, with its row of the gap inventory or a finding | M4 README, "Exit evidence" |
| every finding is ruled | negative | the findings | none without `fix` or `tabled` and an owner | execution model |

## Diagnostics and schema changes

None.

## Validation

```powershell
git diff --check
```

Read: exits 0. Platforms: none; the step writes a document.

## Stays unavailable

The registered agreement.

## Excluded

Fixing a finding.

## Completion evidence

- [ ] The review document names its reviewer and the commit it read.
- [ ] Every finding has an input, a severity, and a ruling.
