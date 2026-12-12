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
   outside the sequence? Is any `@targetRun.v2` document, of an ending
   before a launch too, written outside the one writer? Can the
   differential driver write a case? Does the build identity read
   anything outside the snapshot? Is there an edge in a manifest that no
   later step uses?
3. The nine expectations, field by field. For every field step 06
   derived by hand, in every case, read the chapter sentence its report
   cites and decide whether the sentence fixes that value; a field with
   no sentence, or whose sentence allows another value, is a finding. For
   every computed field, confirm it is one of the three kinds step 06
   names and that its test recomputes it. This is the check that sees a
   defect of `vibra-host`, which the three executors share and therefore
   agree on.
4. Rule on each finding: fixed in step 10, or tabled with an owner.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| every question is answered | positive | the review document | each question has an answer and its evidence | execution model |
| every hand-derived field has its sentence | negative | the fields of the nine expectations against the review document | each hand-derived field of each case is listed with one sentence and a verdict; none is listed as computed outside the three kinds | 06: "Expected results MUST be written from this specification and MUST NOT be regenerated from a backend's output." |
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
