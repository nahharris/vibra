# Keyword experiment · 2026-12-29

Freeze before collection. The owner accepted the guard and asked for a
comparison of role-specific and shared words. This is an experiment on
notation. All conditions hold the six underlying concepts constant. Only
the first factor bears directly on the outstanding bound spelling. The
counterfactual shared guard is not a change to the decision.

| Card | Type predicate | Arm guard | Module binding | Distinct role words |
| --- | --- | --- | --- | --- |
| A | where | if | let | 3 |
| B | invariant | if | let | 4 |
| C | where | when | def | 5 |
| D | invariant | when | def | 6 |

All use `where` for bounds, `if` for conditionals and `let` locally.
Factor 1 is the invariant word. Factor 2 jointly splits guard and module
words. Do not attribute its effect to either word alone. Current given/where
is a design fallback outside the experiment. Full keyword reservation is
assumed in the cards. Measure actual potential name conflicts separately.

## Collection

One fresh session per model and card, no shared answers. Use Luna and
Haiku at low effort, DeepSeek and HY4 free at provider defaults as in the
[previous study](../study/protocol.md). Dispatch in four waves, by column
of Luna ABDC, Haiku BCAD, DeepSeek CDBA and HY4 DACB. Use the same task
below with X replaced by the card letter. Expose only that card. No repair
or repeated generation. Record inaccessible inputs as missing, and score
partial responses as returned. Keep raw answers and actual model metadata.

> Keyword study. Read only C:/Users/jorge/Documents/dev/vibra/.worktrees/syntax-gate/docs/roadmap/v0.0.3/m4/keywords/X.txt once with a read tool or Get-Content -Raw. No other tools, delegation, files or edits. Return the 18 numbered answers only.

## Analysis

Use [study.py](study.py) to compare canonical tokens ignoring number
punctuation, backtick wrappers and inter-token space. Missing or duplicate
numbers fail. Report writing/repair (1–10), reading (11–15) and ability
to identify usable names (16–18) separately. Include only complete
model blocks for contrasts. One block supplies one directional vote.

- Hypothesis 1. A dedicated predicate word improves items 2, 7, 10 and
  14. Sum B minus A and D minus C per model.
- Hypothesis 2. Splitting the other roles improves 1, 3, 8, 9, 13 and 15.
  Sum C minus A and D minus B per model.
- Overall compare D minus A on 1–15. Each contrast needs at least three
  complete models favoring one direction with none opposing it to call
  the result directional. Otherwise report inconclusive. Never rank by
  keyword count alone. Report deviations and example errors separately.

No population inference. There is one attempt per cell. Exact copying,
yes bias, the repeated words in correction prompts and fixed task order
can dominate. Compact syntax leaves all three correction inputs unchanged.
Compare generation alone as a sensitivity check. This measures immediate
use with a card in view. It cannot measure human readability, unaided
retention or the full Vibra grammar. Report vocabulary size, potential
lexical conflicts and required disambiguation alongside model performance.
