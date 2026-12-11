# Step 01: spec-batch

Kind: infrastructure. The sentences the ruled questions add to chapters 04
to 07, written before any step relies on them, and the state of each
question recorded. A question Hannah has not ruled keeps its recommended
answer, stays open, and writes no sentence; the steps that depend on it say
so in their reports.
Depends on: —.
Crates: none (`docs/spec`, `docs/roadmap/v0.0.2/m4`).

## Prerequisites

- Read: [questions](../spec-questions.md), whole; the
  [architecture](../architecture.md); Hannah's replies to the eight
  questions of "For Hannah".
- Read the six sections the **Text** entries name:
  [04 Build products](../../../../spec/04-programs-and-packages.md#build-products),
  [06 Entry outcome](../../../../spec/06-runtime.md#entry-outcome),
  [06 Native execution](../../../../spec/06-runtime.md#native-execution),
  [07 Differential execution](../../../../spec/07-diagnostics-and-conformance.md#differential-execution).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-conformance/tests/it/coverage.rs:1` | `//!` | the audit engine reads the chapters; a changed anchor must still resolve |

The questions with a **Text** entry are Q1, Q2, Q3, Q4, Q5, and Q6, all
Hannah's; no question the integrator ruled changes a chapter.

## Files owned

- `docs/spec/04-programs-and-packages.md`
- `docs/spec/05-tooling.md`
- `docs/spec/06-runtime.md`
- `docs/spec/07-diagnostics-and-conformance.md`
- `docs/roadmap/v0.0.2/m4/spec-questions.md`

## Ordered tasks

1. For each question Hannah or the integrator has ruled, replace
   "Recommended answer" by "Ruling" with who ruled, and rewrite the rows
   under **Depends** if the ruling differs from the recommendation.
   Invariant: a ruling that differs lists every step guide it changes.
2. Write each ruled question's **Text** sentence into its chapter, at the
   paragraph the question's anchor names. Invariant: a chapter gains no
   sentence for an open question, and no sentence a question does not hold.
3. Q3, if ruled as recommended: remove `triple` from the field list of the
   build identity in chapter 04, keep it in the build record, and change
   the worked example beside it. Invariant: the two field lists and the
   example agree.
4. Where a ruling removes a recommendation that a later guide is written
   against, edit that guide's rows in the same commit.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| every ruled Text is in its chapter | positive | the ruled questions | each sentence found once, at its anchor | [questions](../spec-questions.md) |
| no open question wrote a sentence | negative | the open questions | none of their sentences is in a chapter | execution model, "Design decisions" |
| links and anchors | positive | the six chapters and this directory | every relative link resolves | execution model |
| the registry is unchanged | negative | chapter 07's code table before and after | equal: no question adds a code | [questions](../spec-questions.md) |

## Diagnostics and schema changes

None. No question adds a diagnostic code or a schema field; Q3 removes one
field of the build identity record.

## Validation

```powershell
git diff --check
cargo test --locked --offline -p vibra-conformance --all-features
```

Read: both exit 0. The conformance tests read the chapters' examples and the
diagnostic registry. Platforms: any one; the step changes no code.

## Stays unavailable

Everything: the step changes documents only.

## Excluded

Deciding an open question; the status banners of the chapters, which the
release's exit owns.

## Completion evidence

- [ ] The report lists each question with its state and, for a ruled one,
      the chapter and paragraph that changed.
- [ ] The validation commands exit 0.
