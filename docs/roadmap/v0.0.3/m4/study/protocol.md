# First response after one syntax card

Registered 2026-12-29 before dispatch. The [exploration](../pilot/README.md)
informed task design. Its results stay separate. This is a fixed, finite
benchmark for notation fidelity. It measures neither general programming
ability nor long-term learning.

## Hypotheses and design

1. Prefix calls plus explicit value pairs (B) improve total fidelity over
   today's subset (A), especially the boundary between a bare function and
   a call. D tests the competing package of conventional calls, separators
   and precedence. Both comparisons change multiple features.
2. With prefix calls fixed, requiring a pair around every binary operation
   (C) improves writing arithmetic over named arithmetic (B) on tasks 1–2
   without losing comprehension on 10. The other nine tasks are controls.
3. Exploratory endpoints include defaulted signatures, lambdas, conditionals,
   patterns, data, and invocation order. A versus B also changes the anonymous
   opener and closers. They cannot receive individual causal credit.

Use four provider/model blocks, one fresh child per card and block, no history
from another participant. Request gpt-6-luna and claude-haiku-5-5 at low
effort and opencode/deepseek-v4.1-flash-free and opencode/hy4-flash-free at
provider defaults. Dispatch by column of this balanced schedule, within
column in table order. Do not wait for the preceding column to finish.

| Model | 1 | 2 | 3 | 4 |
| --- | --- | --- | --- | --- |
| Luna | A | B | D | C |
| Haiku | B | C | A | D |
| DeepSeek | C | D | B | A |
| HY4 | D | A | C | B |

This balances dispatch position and immediate predecessors, without claiming
random sampling or controlling backend queue times. Fixed task order within a
card. Generate [inputs](prepare.py) with Python 3.10+. Send the following
instruction replacing CARD with its letter. No repair, grading feedback,
retries for inadequate answers, replacement models or adaptive expansion.
Keep every terminal answer. A provider failure, confirmed inability to read,
or cancellation is missing. A partial answer is observed. Record deviations,
including unexpected tool use if observable. Providers can inject different
system context. Do not infer a model snapshot from a requested alias.

> Notation study. Read only C:/Users/jorge/Documents/dev/vibra/.worktrees/syntax-gate/docs/roadmap/v0.0.3/m4/study/CARD.txt once with a read tool or Get-Content -Raw. No other tools, files, delegation or edits. Return the 12 numbered lines as instructed, no explanation.

## Analysis locked before collection

[Grader](grade.py) compares token sequences to hand-written canonical targets.
Layout between tokens, number punctuation, backtick wrappers and fence lines
are ignored. Duplicate or missing numbered answers fail. This does not parse
or run a whole program. Report alternate valid answers and formatting errors
separately without changing the primary score. Task 8 contrasts a deliberate
boundary trap with different trees, 11–12 include different truth values.
Task 10 uses small integers. No overflow or division inference is tested.

Report writing /7 and reading /5 by session, paired totals and per-item
counts in complete blocks. Report missing sessions separately. With fewer
than three complete blocks give no preference from this study. For a clear
package win require strictly higher total than every other arm in every
complete block and no aggregate reading or writing regression versus A.
For the arithmetic hypothesis require higher 1–2 total in at least three
blocks, no losses in the others and no aggregate loss on 10. Otherwise
report inconclusive and reason about grammar separately. Never pool these
tasks as independent trials. Four blocks give a minimum two-sided sign-test
p of 0.125 even with unanimous direction and independent fair signs. Report
descriptive differences, no population superiority claim. Keep the controls
and measurements even if every score ties.
