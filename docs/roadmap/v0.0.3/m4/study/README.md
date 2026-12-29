# What the models wrote and understood

2026-12-29. **No clear winner by the registered rule.** The current notation
had the highest total. A single anonymous-function exercise explains most
of the gap. Use these results to improve the candidate and the teaching
examples. They do not justify a claim that models generally prefer Lisp or C.

## First study

The [protocol](protocol.md), four cards and grader were frozen at
`315e5291` before dispatch. [Run ledger](runs.csv) gives UTC, settings,
reported alias where available, observed tool event count and raw file.
Each answer file preserves the returned text with normalized file endings.
All 16 assigned sessions returned, 14 supplied answers. Luna [C](missing/luna-C.txt)
and [D](missing/luna-D.txt) reported inability to read the file. Neither
showed a tool event. They count as missing and were never retried.
The other sessions each show one tool event. OpenCode did not confirm
an executed snapshot. Some responses coincide exactly, including all
three complete-block B responses. Do not assume independent samples.

Each cell is writing out of 7 plus reading out of 5. Totals include only
the three complete model blocks. The last column applies one reference
correction after scoring.

| Card | Luna | Haiku | DeepSeek | HY4 | Frozen /36 | Corrected /36 |
| --- | --- | --- | --- | --- | --- | --- |
| [A · current subset](A.txt) | [5+4](raw/luna-A.txt) | [7+5](raw/haiku-A.txt) | [6+5](raw/deepseek-A.txt) | [7+5](raw/hy4-A.txt) | 35 | 35 |
| [B · prefix, named math](B.txt) | [3+3](raw/luna-B.txt) | [6+5](raw/haiku-B.txt) | [6+5](raw/deepseek-B.txt) | [6+5](raw/hy4-B.txt) | 33 | 33 |
| [C · prefix, paired infix](C.txt) | missing | [5+5](raw/haiku-C.txt) | [6+5](raw/deepseek-C.txt) | [6+5](raw/hy4-C.txt) | 32 | 32 |
| [D · commas and precedence](D.txt) | missing | [5+5](raw/haiku-D.txt) | [5+5](raw/deepseek-D.txt) | [5+5](raw/hy4-D.txt) | 30 | 32 |

**Correction.** I omitted a comma after `[3, 8]` in D6's frozen answer.
The card requires commas. [Audit](audit.py) restores the comma for a
separate calculation. DeepSeek and HY4 each gain one. Haiku also wrote
`Data record` in front of the value. The frozen scores stand alongside
the corrected scores. Neither method selects a winner. In particular A
ties DeepSeek B and C. A corrected D also ties them on that model.

**Error review.** The three complete blocks together got 15/15 reading per arm.
The traps and simple yes/no questions left little room to distinguish them.

- A lost one data answer to a trailing `endlet`. B/C/D lost all nine
  anonymous-function answers in complete blocks. They printed `endlambda`
  without `lambda`. Haiku also renamed the result in C and D. Removing
  exercise 3 *after the fact* gives A 32, B 33, C 32, D 32 out of 33
  corrected. That reversal shows sensitivity to the task mix.
- Arithmetic writing was B 6/6 and C 5/6. For `x + y * 4` Haiku's C
  grouped the sum first. At x=1, y=2 that gives 12 instead of 9. Both
  got 3/3 on arithmetic reading. C improved in zero blocks. No measured
  reason here to add operators. The experiment did not test bare infix
  among space-separated arguments or symbolic prefix operators.
- Luna A used `tick` for `step`, split 7 across lines and got the call
  order wrong. Its two lines for 7 together give the requested program.
  Luna B changed the binding and callee, lost the anonymous opener,
  substituted `field` for `value` twice, inserted a semicolon, miscounted
  invocations and reordered the calls. Its available pair favors A 9–6.
  Keep that adverse result visible even though the block is incomplete.

## Anonymous opener follow-up

[Registered](followup/protocol.md) at `5a1a6eb0` after observing the errors
above, before eight new sessions. Explicitly demonstrate an anonymous
function as an argument, then contrast only the two spellings. All four
models got all three opener/closer counts and all three exact targets
right in each condition. **12/12 for lambda and 12/12 for anonymous fn.**
This is evidence that the distinct keyword can work in context. It cannot
explain which part of the shorter prompt removed the problem. Teach with
a complete call, keep the distinct opener for grammar regularity, and test
again on longer programs without an adjacent template.

## Reproduction and limits

From this directory run `python -B prepare.py`, `python -B grade.py`,
`python -B audit.py` and `python -B followup/check.py`. The first recreates
the cards. The others score stored answers offline with built-in positive
and negative controls. Use Python 3.10 or later with assertions enabled.
For replication use the exact protocol prompts with a local path substituted
and save new runs separately. There is no claim of deterministic generation.
The [initial exploration](../pilot/README.md) and the earlier
[X1b study](../../../scratchpad/blue-sky/debate/experiments/x1b/report-codex.md)
used different tasks and grammars. Never add their denominators here.

These are constrained transcriptions and short reading questions. A token
match cannot establish parsing, type checking, execution or retention.
The template, example names, provider context and direct English phrasing
can dominate. There is one session per cell. For a release decision require
fresh untemplated edits, independent expected trees and behavior, recovery
on wrong closers, graded diagnostics, and held-out projects under the
approved specification. Keep writing and comprehension separate.
