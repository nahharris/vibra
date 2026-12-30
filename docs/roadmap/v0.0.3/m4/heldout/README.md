# One worked example helped with the declaration header

The [protocol](protocol.md) and prompts were committed at `6fd98d55e` before
dispatch. The two models with complete pairs each failed the [rules](rules.txt)
condition and passed with the [worked example](worked.txt). Haiku declined one
prompt, so the decision threshold of three paired improvements was unreachable.
Two discordant pairs give a two-sided exact sign probability of 0.50 under
independent equiprobable directions. One common task limits generalization.

| Requested model | Rules | Worked | One repair of failed source |
| --- | --- | --- | --- |
| GPT-6 Luna | [invalid](L1.txt) | [passed](L2.txt) | [invalid](L1-repair.txt) |
| Claude Haiku 5.5 | [invalid](H2.txt) | [declined](H1.txt) | [invalid](H2-repair.txt) |
| DeepSeek V4.1 Flash free | [invalid](D1.txt) | [passed](D2.txt) | [invalid](D1-repair.txt) |

The first two routes reported the requested model. OpenCode did not report
an executed ID. All returned sources fit the budget. Each rules-only answer
omitted `visibility` before `@public`. Haiku also inserted `optional`. DeepSeek
kept labels on required inputs after fixing visibility. The repairs received
only the original session context and the first CLI output, one turn each.
A refusal was recorded separately and received no repair.

Both passing programs capture station and separator, use a private generic
helper and apply its argument twice. Luna nests the calls and DeepSeek stores
the intermediate result. From the repository root run `python
docs/roadmap/v0.0.3/m4/heldout/replay.py target/debug/vibra.exe`. Compare
[observations](observations.txt). The negative control type-checks but returns
A/B instead of A/A/B. The CLI checks behavior. The structural review above
is manual. This developer build study does not qualify the installed package,
effect ordering or cross-platform operation.
