# Type assignments and short declarations

On 2026-12-29 we tested the owner's [type binding rule](../surface.md#type-bindings)
in eight fresh sessions. The [protocol](protocol.md), [cards](E.txt)
and [grader](check.py) were frozen in `0520f6a22` before collection.
The [run ledger](runs.csv) links every first reply. All sessions
completed. The two free model aliases did not report executed snapshots.

| Card | Writing /32 | Reading /16 |
| --- | --- | --- |
| [E, equals for supplied types](E.txt) | 32 | 16 |
| [C, colon for supplied types](C.txt) | 32 | 16 |

Luna, Haiku, DeepSeek and HY4 each scored 8/8 writing and 4/4 reading on
each card. All four paired differences were zero. Responses within each
card were identical. The grader ignores spacing around punctuation.
Every session omitted closers after the placeholder and bare signature
and retained the closer after a generic clause.

This ceiling result gives no empirical preference. Use E to distinguish
a bound from a supplied type within the same expression. The exercises
show immediate use with visible examples. No comparison of body markers,
full programs, retention or parsing was made. The old enum and keyword
cards remain frozen historical inputs.

Run `python -B check.py` here with Python 3.10+ and assertions enabled to
check both card texts and grader controls and score each saved reply.
