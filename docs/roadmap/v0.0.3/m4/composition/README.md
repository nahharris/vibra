# Can smaller models write the proposed syntax?

**2026-12-29 · M4 design evidence.** Keep the assignment and prefix rules.
Teach them with a few complete declarations and calls. All four models
benefited from seeing a generic declaration. None of the comparisons
between alternative spellings or contract policies had a clear winner.
The [decision ledger](../../contracts.md#final-syntax-decisions) keeps the
recommendations separate from approval.

We ran 44 fresh sessions, one first answer each, with no missing runs,
feedback or repair. The four model blocks in every vector below are Luna,
Haiku, DeepSeek Flash free and HY4 Flash free, in that order. The run
ledgers record requested IDs, reported IDs where available, effort, status
and paths to the [first answers](raw). OpenCode did not return an executed
model ID. The names there identify requested routes. Files preserve the
returned text with terminal whitespace normalized. Ledger order is collection
order. Each protocol specifies dispatch order.

| Stage | Frozen before that stage | Sessions | Inputs and scoring | Replies |
| --- | --- | ---: | --- | --- |
| Notation | `0808605b7` | 16 | [Protocol](protocol.md), [cards and keys](signals.py) | [Ledger](runs-signals.csv) |
| Three modules | `3897a8911` | 12 | [Protocol](modules.md), [target](reference.txt), [grader](programs.py) | [Ledger](runs-programs.csv) |
| One added example | `1af038f4f` | 8 | [Protocol](teaching.md), [grader](teaching.py) | [Ledger](runs-teaching.csv) |
| A new small module | `7dacf2612` | 8 | [Protocol](transfer.md), [target](transfer.txt), [grader](transfer.py) | [Ledger](runs-transfer.csv) |

The unit of comparison is the model. A directional result needs at least
three strict improvements and no reversals. Counts from the same prompt
are correlated. Even four wins in four independent fair sign trials have
one-sided probability 1/16. Treat this as a decision aid with a small,
deliberately chosen panel. It gives no population estimate or significance
claim. Later protocols were designed with earlier results in view.

## Enum payloads

| Items | Expanded | One argument | Paired difference |
| --- | ---: | ---: | --- |
| 1–7, all constructions and patterns | 40/56 | 40/56 | −7, −1, +6, +2 |
| 1–4 and 7, different spellings only | 30/40 | 28/40 | −5, 0, +5, +2 |
| 8, reject changed generic arity | 8/8 | 8/8 | 0, 0, 0, 0 |

The main failure was losing the application itself. [Luna A](raw/luna-A.txt),
[B](raw/luna-B.txt), [C](raw/luna-C.txt) and [DeepSeek D](raw/deepseek-D.txt)
omitted the outer parentheses throughout items 1–7. That accounts for
28 of the 32 misses, sometimes with further errors. Haiku A used a colon in
a record value, DeepSeek B inserted type arguments and HY4 C used anonymous
heads without parentheses in two named patterns. All 16 correctly rejected
`(Cell.put x = n)` when the declaration gave `put` one slot of type T.

**S7.2.** Retain the [expanded convention](../enums.md#payload-convention)
for consistency with existing named and nullary library cases. Write
`(Shape.empty)`, `(Shape.rectangle x = w y = h)` and `(Shape.circle r)`.
A type parameter remains one slot after substitution. The tie supplies
no reason to change those choices. S7.3 still needs a charter decision
on structural anonymous enums. Giving models an expected type in these
tasks does not answer questions of identity, inference or representation.

## Associated constants

| Policy | Correct writing, including ERROR | Successful retrieval | Judgments |
| --- | ---: | ---: | ---: |
| S · `Word.bits`, reject collisions | 15/20 | 9/20 | 11/12 |
| Q · `Word.Wire.bits` always | 20/20 | 20/20 | 12/12 |
| H · qualify only on collision | 17/20 | 17/20 | 11/12 |
| R · `(Wire.bits w)` | 20/20 | 20/20 | 12/12 |

S cannot express either requested collision. Six correct rejections add
no retrievals. Q and R tied on every model. Both beat H by (3, 0, 0, 0)
retrievals and (1, 0, 0, 0) judgments. Against S the retrieval differences
were (5, 2, 2, 2). Luna consistently wrote the full path even on S and H.

**S7.6.** Prefer Q. A constant should be readable before a value of its
owner exists, and adding an implementation should leave every old spelling
valid. R needed a value already in scope in every exercise. H would
invalidate an existing short name on a new collision. The simple path
works for a concrete receiver such as `Octet.Packet.width` or a type
parameter `T.Packet.width` with that bound. Require exactly one visible
implementation or bound. Reject a missing owner, ambiguous key or an
erased receiver. Never guess from an expected value type.

The [implementation key](../../../../spec/02-type-system.md#implementations)
includes positional interface arguments. A receiver can implement both
`(From I8)` and `(From I16)`. A path like `Cents.From.width` would lose
that distinction if From declared a constant. The initial recommendation
limited constants to interfaces without positional parameters. After the
study the owner supplied [an applied selector](../surface.md#associated-constant-lookup)
that preserves those arguments. This supersedes that restriction. The
20/20 result covers plain interface names only.

## Contracts

| Task | Ordered / several | Combined / single | Paired difference |
| --- | ---: | ---: | --- |
| 17–21, predict checks and early returns | 40/40 | 34/40 | +6, 0, 0, 0 |
| 22, write runtime checks | 8/8 | 7/8 | +1, 0, 0, 0 |
| 23, write bare postconditions | 3/8 | 4/8 | −1, 0, −1, +1 |
| 24, recognize allowed invariant count | 8/8 | 8/8 | 0, 0, 0, 0 |

Only Luna differed on entry checks. In both combined sessions it predicted
`8, 8, REJECT` for the three calls with a proved static obligation. The
answers were `4, 5, 8`. All models rejected a missing proof and a late
bare precondition. Both alternatives included static obligations first.
The comparison isolates separate runtime checks versus a conjunction
and conditional fallback. It does not test a prohibition on mixing static
and runtime checks.

Seven of nine misses on item 23 inserted `endensures`. The card showed
a consequence-bearing example and gave no worked bare postcondition.
One other answer added punctuation and one repeated the single form.
Item 24 asked for a yes/no judgment only. Neither task tested multiple
runtime consequences on exit or construction.

**S8.** Prefer [ordered requires](../surface.md#contract-guards-s8).
Keep each failure next to its test. First failure returns immediately and
skips the body and postcondition. With one combined check the fallback
has to inspect the first predicate again to choose the error. Keep one
`ensures` and one `invariant` for now. Those limits are scope choices.

## Three modules and a VIBON prediction

Each answer contains CORE (declarations and billing), IO (authority,
callback and output), UTIL (generic type, closures and anonymous enum)
and DATA (predict the results). The grader checks the token sequence of
each complete section against a prescribed algorithm and order. It ignores
layout. A missing label can cost the same as an entirely different program.
A plausible alternative like an explicit `return` inside a consequence
can convey the intended action while failing the stipulated form. Token
agreement cannot prove parsing, binding, execution or byte identity.

| Guidance | Exact modules by model, each /3 | CORE | IO | UTIL | DATA | All four |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| [F · rules and examples](cards/F.txt) | 1, 2, 1, 1 | 1/4 | 4/4 | 0/4 | 4/4 | 0/4 |
| [M · rules](cards/M.txt) | 0, 0, 0, 1 | 0/4 | 1/4 | 0/4 | 3/4 | 0/4 |
| [L · minimal cue](cards/L.txt) | 0, 0, 0, 0 | 0/4 | 0/4 | 0/4 | 0/4 | 0/4 |

**F beat L in all four blocks** (+1, +2, +1, +1). This comparison
changes both rules and examples. L omits arbitrary details. All four L
answers predicted the four scalar results but used colons and `{}` for
the empty dictionary. M gave the spelling. Only Luna M missed DATA,
choosing the second failure. Rules alone often elicited an out-of-line
`impl … for`, angle brackets, commas or an extra `then` after `match`.

With F, all four passed the entire IO section, including the explicit
grant and captured output handle. [Luna](raw/luna-F.txt) and
[HY4](raw/hy4-F.txt) missed CORE only by dropping `scale =`.
[DeepSeek](raw/deepseek-F.txt) added `return` before both consequences.
[Haiku](raw/haiku-F.txt) matched CORE. Every F answer put the bound
before the record representation. In each F answer the rest of UTIL
after the Batch declaration matched. The F guide never demonstrates
a generic declaration and never explicitly states how to override a
default at a call site. These omissions motivated the next two stages.

## One worked example

We repeated F in fresh controls [R](cards/R.txt) and inserted just
one line in [P](cards/P.txt).

```text
type Limits = {low: A high: A} generic {A} where A: Ordered endtype
```

| Guide | Header through bound | Entire Batch | CORE | IO | UTIL | DATA | All four |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| R | 0/4 | 0/4 | 1/4 | 3/4 | 0/4 | 3/4 | 0/4 |
| P | 4/4 | 2/4 | 0/4 | 2/4 | 2/4 | 3/4 | 0/4 |

**Every model improved on the registered header measure.** DeepSeek
and HY4 matched all of UTIL. Luna added grouping around the lambda and
Haiku dropped `invariant`. All P responses lost `scale =`. Total exact
modules stayed at 4/12 in each condition. A local teaching fix can leave
whole-program success unchanged. This experiment reused a known failure.
The R repetitions also show that the same instructions can yield different
answers. Keep F, R and P distinct.

## Transfer to a new small module

With explicit instructions on labels and bare postconditions, give
the same new task with [rules](cards/U.txt) or [rules plus four
examples](cards/V.txt). The examples use different names and operations.

| Guide | Entry | approve | probe | Whole module |
| --- | ---: | ---: | ---: | ---: |
| U | 1/4 | 2/4 | 4/4 | 0/4 |
| V | 4/4 | 4/4 | 4/4 | 4/4 |

**All four models improved on whole-module agreement.** Three U answers
omitted `generic`, Luna dropped both `endrequires` tokens and Haiku
added a comma. Every answer in both conditions supplied the override by
name and left `ensures accepted` bare. This is evidence for a short
worked guide on one selected task. Its scope is much smaller than the
three-module exercise. Do not compare success rates across those tasks.

For [step 05](../steps/05.md), teach the full declaration order, show
a default used and overridden, and put a bare obligation beside a clause
with a consequence. Include a real callback parameter and authority in
procedure examples. Keep these cards out of the unseen evaluation.
Use independently specified behavior, parser diagnostics and one repair
on fresh projects when the compiler supports the approved syntax.

## Replay

From this directory use Python 3.10+ with assertions enabled. The first
command regenerates the short prompts in memory and checks them against
the saved cards. The remaining commands print section differences,
block totals and both follow-ups. No model access is needed.

```text
python -B signals.py
python -B programs.py --diff
python -B totals.py
python -B teaching.py
python -B transfer.py
```

From the repository root with the current CLI on Windows run the
[reference declarations](reference.txt) with [behavior checks](observations.vib) in a [temporary copy](verify.py).

```powershell
cargo build --locked -p vibra-cli
python -B docs/roadmap/v0.0.3/m4/composition/verify.py target/debug/vibra.exe
```

On 2026-12-29 the project check and all ten tests passed, including
seven existing examples. The new tests check default and explicit scale,
both failure paths, failed guards, list absence, construction, captured
output, empty lookup and the transfer result `{true false}`. For the long
task the expected value is `{amount = 23i32 denied = -1i32 tag = "paid" value = 5i32 extra = [=]}`.
The ride costs four times five plus three. With both checks false, the
first failure determines `denied`. The callback writes `paid` for 23.

The [original witness](witness.vib) preserves the design-time workaround.
On 2026-12-30 the CLI checked the combined CORE, IO, UTIL and transfer
declarations directly and passed all ten tests. These exercise the
associated constant, repeated requirements, guard fallthrough, anonymous
enum, captured procedure and output order. The check moves imports to
the beginning and leaves DATA to the document scorer. It does not replace
canonical byte tests or release qualification.
