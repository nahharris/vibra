# Step 09: review-rebase

Kind: evidence. The first gate: an independent review of the tree after
the rebaseline and the seams, before any instruction is added. The
reviewer did not write steps 02 to 08.
Depends on: 06, 07, 08.
Crates: none.

## Prerequisites

- Read: [architecture](../architecture.md), whole; the guides and reports
  of steps 02 to 08; [execution model](../../../execution.md).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-conformance/tests/it/architecture_boundary.rs:23` | `const ARCHITECTURE` | the graph as merged |

## Files owned

- `docs/roadmap/v0.0.2/m4/evidence/review-rebase.md`

## Ordered tasks

1. Answer each question below from the merged tree, with the file and
   line of the evidence, and record every defect as a finding with a
   severity and the smallest input that shows it.
2. Questions: does a native crate still decide something the old language
   decided (a trap, a kind, a row)? Is anything of the old suites gone
   without a row in a report? Does `vibra run` behave byte for byte as
   before the launch sequence moved? Can a caller start or release
   outside the sequence? Can the differential driver write a case? Is
   each slice expectation derivable from the chapters alone, and is any
   wrong? Does the build identity read anything outside the snapshot? Is
   there an edge in a manifest that no later step uses?
3. Rule on each finding: fixed in step 10, or tabled with an owner.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| every question is answered | positive | the review document | each question has an answer and its evidence | execution model |
| every finding is ruled | negative | the findings | none without `fix` or `tabled` and an owner | execution model |

## Diagnostics and schema changes

None.

## Validation

```powershell
git diff --check
```

Read: exits 0. Platforms: none; the step writes a document.

## Stays unavailable

The whole native path.

## Excluded

Fixing a finding; reviewing the instruction steps.

## Completion evidence

- [ ] The review document names its reviewer and the commit it read.
- [ ] Every finding has an input, a severity, and a ruling.
