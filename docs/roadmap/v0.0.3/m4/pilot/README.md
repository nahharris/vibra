# Exploration, 2026-12-29

Four exercises in fresh sessions, with multiple alternatives visible in
each. No repair. Requested Luna and Haiku at low effort, DeepSeek and
Flint at provider defaults (OpenCode free aliases `deepseek-v4.1-flash-free`
and `flint-v1.1-free`, no returned snapshot). Different prompts and models
make these observations exploratory. The subsequent [single-card study](../study/README.md)
keeps its own hypotheses and scores.

## Exercise 1

[Generator](pilot.py) and [answer key](score.py) frozen at `0a039e34`.
Run `python -B pilot.py` then `python -B score.py` here. The latter now
reports the unlabelled response separately. We asked each participant
to read only its own generated file once and return 32 lines. Card order
is assigned, the grader uses the labels in the replies. Whitespace between
tokens is ignored. Report writing /5 then reading /3.

| Input | Response | A current | B prefix | C paired infix | D conventional |
| --- | --- | --- | --- | --- | --- |
| [Luna](luna.txt) | [8 Q-labelled lines](responses/luna.txt) | incomplete | — | — | — |
| [Haiku](haiku.txt) | [32 lines](responses/haiku.txt) | 5+1 | 3+3 | 3+3 | 4+3 |
| [DeepSeek](deepseek.txt) | [32 lines](responses/deepseek.txt) | 5+3 | 5+3 | 5+3 | 5+3 |
| [Flint](flint.txt) | [32 lines](responses/flint.txt) | 2+1 | 1+2 | 1+2 | 2+2 |

Luna's lines resemble A but do not identify a card. Haiku read the current
`f(g (x) h())` as three arguments without invoking g. It dropped type
parentheses in B and C, and copied an illustrative slash between imports
in B/C/D. Flint mixed syntax across cards. Probe 8 always expected NO.
These are reasons to isolate cards and balance answer polarity.

## Short independent prompts

These are qualitative checks. Each linked input is the inline participant
message. Read answers in question order where labels are omitted.

| Input | First responses | Observation |
| --- | --- | --- |
| [2 · transfer](exercise2.txt) | [Luna](responses/luna2.txt), [Haiku](responses/haiku2.txt), [DeepSeek](responses/deepseek2.txt), [Flint](responses/flint2.txt) | Current `h(f (x) f(y))` has two arguments and invokes f twice. Haiku and DeepSeek answered 3 and 1. All four answered the prefix B count correctly. Luna and Flint lost call structure when writing. |
| [3 · conditionals](exercise3.txt) | [Luna](responses/luna3.txt), [Haiku](responses/haiku3.txt), [DeepSeek](responses/deepseek3.txt) | DeepSeek handled all three forms. Luna inserted an unwanted binding in every nested task and crossed forms in K. Haiku bound inside each arm and reverted to postfix calls. No demonstrated winner. |
| [4 · anonymous functions](exercise4.txt) | [Luna](responses/luna4.txt), [Haiku](responses/haiku4.txt), [DeepSeek](responses/deepseek4.txt) | Luna wrote both spellings but accepted anonymous fn under the lambda-only rule. Haiku dropped type parentheses and used postfix map with a comma under both rules. DeepSeek handled both. |

The 14 exploratory sessions test fragments. No result claims compiled
behavior. Reuse the examples of errors as regression cases, never as
unseen test data.
