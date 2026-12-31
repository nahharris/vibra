# Final design experiments · 2026-12-29

## Part 1 · notation and comprehension

Before collecting replies freeze [signals.py](signals.py), which produces the
exact cards and answer keys. From this directory use Python 3.10+ with assertions
enabled. Run `python -B signals.py --generate` to write the cards and
`python -B signals.py` for offline scoring. Changes to the cards invalidate
the comparison. Correct a bad key only in a separate sensitivity analysis.

Model blocks are Luna and Haiku at low effort, DeepSeek and HY4 free at
OpenCode defaults as in the [earlier run](../type-slots/runs.csv). Each gets
one fresh child context per card with no retries, repair or other material.
Save the first returned text, requested and reported models, settings and
missing sessions. Replace CELL in the following task with model-letter.

> Notation study. Read only C:/Users/jorge/Documents/dev/vibra/.worktrees/syntax-gate/docs/roadmap/v0.0.3/m4/composition/cards/CELL.txt once using a read tool or Get-Content -Raw. No other tools, files, delegation or edits. Return only the requested answers.

Dispatch in four waves by column of Luna ABDC, Haiku BCAD, DeepSeek CDBA
and HY4 DACB. Per model cross expanded vs uniform payloads with ordered
vs consolidated entry checks. Rotate four lookup policies through these
cells so each coincides once with each combination. Counterbalance
repeatable vs single static postconditions and invariants across models
within a card. The order of the three sections is fixed. Each treatment
is a package including the examples needed to teach it. Do not infer
interactions from this small design.

1. Does expanding named fields and empty cases reduce errors? Score token
   matches 1–7 and legality 8 separately. Also inspect 1–4 and 7 alone.
2. Which constant access policy supports unambiguous retrieval? Score
   expressions 9–13 separately from judgments 14–16. Record whether 10–11
   can express the requested selections at all. S rejects both collisions.
   Q always qualifies. H qualifies only collisions. R dispatches through a
   value. A policy unable to express both choices cannot win on retrieval.
   Report successful retrieval as well as correct rejection.
3. Does ordering repeated checks improve entry/exit predictions (17–21)?
   Compare production (22) separately. Score 23 and 24 separately by
   repetition policy. They test notation and legality only, not the
   runtime semantics of several consequences on exit or construction.

A model is one block. Average over that model's cells under each policy
using only complete blocks. Report paired differences and item errors.
Require at least three strictly favorable models and none opposed to call
a directional result. For multiple lookup policies require this against
every other eligible policy. Otherwise report inconclusive. Never pool
answers as independent replications. Token comparison ignores layout,
wrapping backticks and numbering punctuation. Missing or duplicate item
numbers fail. Missing runs stay missing. Cards remain visible.

## Part 2 · composition

Register separate module tasks, reducing instruction levels, grading,
limitations and expected outcomes before dispatching any program work.
Use expanded cases, always-qualified constants and ordered checks as a
fixed candidate regardless of part 1 results. Do not rank the component
alternatives by performance on that one candidate. This is a design
experiment, independent of release qualification and future held-out tasks.
