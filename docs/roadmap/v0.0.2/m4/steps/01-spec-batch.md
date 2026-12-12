# Step 01: spec-batch

Kind: infrastructure. The sentences the ruled questions add to chapters 04
to 07, written before any step relies on them.
Depends on: —.
Crates: none (`docs/spec`, `docs/roadmap/v0.0.2/m4`).

## Prerequisites

- Read: [questions](../spec-questions.md), whole; the
  [architecture](../architecture.md).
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

1. Write each question's **Text** sentence into its chapter, at the
   paragraph the question's anchor names. Invariant: a chapter gains no
   sentence a question does not hold.
2. Q3: remove `triple` from the field list of the build identity in
   chapter 04, keep it in the build record, and change the worked example
   beside it. Invariant: the two field lists and the example agree.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| every ruled Text is in its chapter | positive | the ruled questions | each sentence found once, at its anchor | [questions](../spec-questions.md) |
| no chapter gained another sentence | negative | the chapters before and after | every added sentence is a **Text** of a question | execution model, "Design decisions" |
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

Changing a ruling; the status banners of the chapters, which the
release's exit owns.

## Completion evidence

- [ ] The report lists each question with a **Text** and the chapter and
      paragraph that changed.
- [ ] The validation commands exit 0.
