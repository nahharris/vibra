# How many words should the grammar reserve?

**2026-12-29 · 36 fresh sessions.** Use `where T: I` for a bound,
`invariant` for a construction predicate, `when` for a guard, and `let` in
both binding scopes. Give different checks distinct clause names while
leaving those names usable outside unambiguous clause positions. The
owner delegated these vocabulary choices. [Decision record](../../contracts.md#keyword-decisions).

These are design judgments informed by the results. No directional
comparison met its three-model threshold. The same four models participated
in all three studies, with separate sessions and no correction round.
All 36 returned answers. Requested models were gpt-6-luna and
claude-haiku-5-5 at low effort, opencode/deepseek-v4.1-flash-free and
opencode/hy4-flash-free at defaults. The OpenCode runs did not report
an executed snapshot. Some answers are identical. Do not count the
individual items as independent replicates. Cards were visible throughout.
This measures immediate notation use. Delayed learning, human readability
and actual compiled behavior remain unmeasured.

## Shared and distinct words

[Protocol](protocol.md) and [grader](study.py) frozen at `e53c5be89`.
[Run metadata and answer paths](runs.csv). Each cell has four sessions.
All cards use `where` for bounds, `if` for ordinary conditionals and
`let` for locals. The table lists predicate, guard and module binding.

| Card | Other three roles | Write /28 | Repair /12 | Read /20 | Legal names /12 |
| --- | --- | --- | --- | --- | --- |
| [A](A.txt) | where, if, let | 28 | 12 | 20 | 11 |
| [B](B.txt) | invariant, if, let | 28 | 10 | 20 | 11 |
| [C](C.txt) | where, when, def | 28 | 12 | 20 | 10 |
| [D](D.txt) | invariant, when, def | 28 | 10 | 20 | 10 |

In Luna, Haiku, DeepSeek and HY4 order the preregistered invariant
differences were −2, 0, 0, 0. Splitting guard and module markers gave
0, 0, 0, 0. D minus A was −2, 0, 0, 0. The strict key expects complete
corrected clauses. [Luna B](raw/luna-B.txt) and [Luna D](raw/luna-D.txt)
returned just the right words for items 9–10. Crediting those words in
a separate sensitivity check makes all repair scores 12/12. All generation
scores already tied. The difference cannot justify adding `def`, and
the two-marker factor cannot isolate its effect.

Name legality gave 42/48. Four errors treated a reserved `when` as a legal
identifier. One each involved `def` and `invariant`. This suggests testing
actual contextual recognition separately from the number of words taught.

## Declaration repair

[Protocol](transfer.md) and [grader](transfer.py) frozen at `14a230d0a`.
[Run metadata and answer paths](transfer.csv). Each answer is one word
or number. The declarations include both a bound and a predicate.

| Bound and predicate | Repair /28 | Complete /8 | Interpret /12 | Total /48 |
| --- | --- | --- | --- | --- |
| [W · where, where](W.txt) | 24 | 7 | 12 | 43 |
| [I · where, invariant](I.txt) | 27 | 8 | 12 | 47 |
| [G · given, where](G.txt) | 25 | 7 | 11 | 43 |

Haiku, DeepSeek and HY4 scored 12/12 on each card.
[Luna I](raw/luna-I.txt) kept one stray
`given`. [Luna W](raw/luna-W.txt) and [Luna G](raw/luna-G.txt) each
missed five items. I minus G was +4, 0, 0, 0. Always answering `where`
on the first nine would score W 9, I 5 and G 4. W's simplicity makes the
reading questions important. The registered description of balanced roles
means identical role positions across cards, with five bound slots and
four predicates. There are three reading probes, two about predicates.

Select I on its observed total and the ability to identify the two checks
from the clause head alone. It replaces `given` with `invariant`, keeping
the same number of clause words as today. Shared `where` saves one word but
needs a second rule to distinguish a named predicate from a bound. Reuse
`let` because both scopes perform the same binding operation.

## Contextual markers

[Protocol](context.md) and [grader](context.py) frozen at `5bc59eb8d`.
[Run metadata and answer paths](context.csv). The comparison includes
a deliberately repeated `case when when (ok when) …` and a `variant`
data field. The proposed enum syntax removes the need for a declaration
marker called `variant` entirely.

| Rule | Controls /16 | Name-sensitive items /16 | Total /32 |
| --- | --- | --- | --- |
| [Global reservation](policyH.txt) | 16 | 12 | 28 |
| [Contextual](policyC.txt) | 16 | 16 | 32 |

[Luna](raw/luna-policyH.txt) gave the contextual answers under both rules.
All remaining models changed all four affected answers correctly. Always
saying yes gives 7/8 on contextual and 3/8 on global. This is one model's
difference, so apply the registered name-availability tie-break. A marker
is contextual only after a completed operand in a unique clause position.
No lexer guessing, case heuristics or optional alternate spellings.
Openers and typed closers remain reserved. Keep VIBON fields outside source
clause recognition.

## Enum probe

The same eight sessions tried the [proposed enum](../enums.md) following
the policy tasks. One worked example per card, no rival grammar. The
eight replies are four models seeing each task twice in fresh contexts.

| Item | Correct /8 |
| --- | --- |
| 9 · declare Shape | 8 |
| 10 · construct circle | 6 |
| 11 · construct rectangle | 6 |
| 12 · match empty | 7 |
| 13 · annotated anonymous value | 8 |
| 14 · reject missing expected type | 8 |
| 15 · preserve generic payload arity | 8 |

Both [Luna H](raw/luna-policyH.txt) and [Luna C](raw/luna-policyC.txt)
dropped the call parentheses in 10 and 11, and C dropped them in 12.
The 51/56 total is a feasibility observation. It cannot establish type
identity, ABI safety or superiority over an untested alternative.

## Identifier cost

[Inventory](names.rs) uses the real `vibra-syntax` lexer at the
`c40049505` baseline. From 3,429 tracked source and 2,742 data files
outside docs and archive, it skipped two deliberate non-UTF-8 fixtures.
It inspected 195,656 source and 58,176 data identifier tokens with 4,391
distinct spellings combined. Lexing excludes comments, literal text and
whole atom tokens. This includes negative fixtures and repeated snapshots.
It cannot estimate external usage or inspect embedded source strings,
schema-specific names inside atoms or nested atom data.

The current lexer reserves 47 words. Of the 23 candidate spellings scanned,
only `variant` was already an identifier. All 489 occurrences were VIBON
fields followed by a colon across 185 files. See a [real value](../../../../../conformance/cases/CONTRACT/V2-CONTRACT-ingress-constructor/result.vibon)
and the [runtime schema](../../../../spec/06-runtime.md#values). Global
reservation would conflict with the [data field rule](../../../../spec/04-programs-and-packages.md#vibon-data-documents).
`enum`, `when`, `invariant` and `def` had zero hits. Future naming freedom
still matters. The measured counts are tokens and files, not distinct users.

## Reproduce

From this directory run `python -B study.py`, `python -B transfer.py` and
`python -B context.py` with Python 3.10+ and assertions enabled. Each
checks its input cards and grader controls, then scores saved replies.
Use `--generate` to regenerate cards. The three CSVs identify the raw
text under `raw/`, with normalized file endings. Keep replications separate.

From the repository root with the standard Cargo target directory, run
the following on Windows. This builds a standalone research executable
outside the production crate graph.

```powershell
cargo build --locked --offline -p vibra-syntax
rustc --edition 2024 docs/roadmap/v0.0.3/m4/keywords/names.rs --extern vibra_syntax=target/debug/libvibra_syntax.rlib -L dependency=target/debug/deps -o target/debug/m4-names.exe
& target/debug/m4-names.exe
```
