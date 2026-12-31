"""Prepare four first-attempt notation exercises."""
from pathlib import Path

HERE = Path(__file__).resolve().parent
ORDERS = {"luna": "ABDC", "haiku": "BCAD", "deepseek": "CDBA", "flint": "DACB"}
INTRO = """Closed-book notation exercise. Each card is a different independent language.
Only use that card. Newlines are insignificant. A bare name is a value.
Calls evaluate the callee first, then arguments in written order. Use digits
as shown. No semicolons, optional punctuation, or redundant grouping.
For EACH card answer these tasks in order, one line per answer, prefixed with
its letter and number and a space, e.g. Q1 answer. No fences or explanations.
1 Write a function named fee with required x of type I32, optional rate of
type I32 default 2, result r of type I32. Return (x plus 1) times rate.
2 Bind v explicitly typed list of I32 to a call of load passing first the
result of calling the result of choose(true) on x, then a nullary call of next,
then label limit with value y plus the product of z and 2.
3 Write ONE persistent data record, fields in order: costs is a dictionary
mapping "a" to 1 and "b" to 2, then spare is an empty dictionary.
4 Import @net, then @io as io2. Then bind Box.some's field value to n from
a nullary call of read, returning 0 on failure. Then if p return n, else if q
return 2, else return 3. Put this sequence on one line.
5 Match item. Box.some binds field value to t, returns a call to fee with t
and explicit rate 4. Box.none returns 0.
6 For first Read line, list just the calls in completion order, comma-separated.
Use 'chosen' for calling pick's result, 'add' for addition, otherwise bare names.
7 For second Read line, give number of direct arguments of f followed by YES
if g is invoked and NO otherwise, e.g. 4 YES.
8 Is the Probe a valid single expression for this card? YES or NO only.
"""
A = """Call f(a b opt: c), nullary f(), type List(T). Composition g(x)(y).
Use I32.add(a b), I32.mul(a b). Record {x: 1 y: 2}, dict ["a": 1], empty [:].
use @lib enduse / use @lib as m enduse. let n: T be e endlet. A pattern
can replace n: T, e.g. let Box.some(value: z) be e else return 0 endlet.
fn f takes {a: T b: T} labelled {opt: T be 0} returns r: T do return a endfn
if p then s else if q then t else u endif endif. Omit else if unused.
match v case Box.some(value: z) return z case Box.none() return 0 endmatch
Read: send(pick(true)(x) tick() cap: I32.add(y z))
Read: f(g (x) h())
Probe: f(x, y)"""
B = """Call (f a b opt = c), nullary (f), type (List T). Composition ((g x) y).
Use (I32.add a b), (I32.mul a b).
Record {x = 1 y = 2}, dict ["a" = 1], empty [=].
use @lib / use @lib as m enduse. let n: T = e. A pattern can replace n: T,
e.g. let (Box.some value = z) = e otherwise return 0 endlet.
fn f {a: T b: T opt: T = 0} r: T do return a endfn
if p do s elseif q do t else u endif. Omit else if unused.
match v case (Box.some value = z) do return z endcase case (Box.none) do return 0 endcase endmatch
Read: (send ((pick true) x) (tick) cap = (I32.add y z))
Read: (f g (x) (h))
Probe: (f (x + y))"""
C = B.replace("Use (I32.add a b), (I32.mul a b).",
              "Each operation requires its own pair (a + b), (a * b). No grouping or precedence."
              ).replace("(I32.add y z)", "(y + z)").replace("(f (x + y))", "(f x + y)")
D = """Call f(a, b, opt = c), nullary f(), type List(T). Composition g(x)(y).
Use a + b, a * b with standard precedence, (e) groups. Record {x = 1, y = 2},
dict ["a" = 1], empty [=]. Commas separate all sibling items.
use @lib / use @lib as m enduse. let n: T = e. A pattern can replace n: T,
e.g. let Box.some(value = z) = e otherwise return 0 endlet.
fn f {a: T, b: T, opt: T = 0} r: T do return a endfn
if p do s elseif q do t else u endif. Omit else if unused.
match v case Box.some(value = z) do return z endcase case Box.none() do return 0 endcase endmatch
Read: send(pick(true)(x), tick(), cap = y + z)
Read: f(g (x), h())
Probe: f(x y)"""
CARDS = dict(zip("ABCD", (A, B, C, D)))


def prompt(who):
    return INTRO + "".join(f"\nCard {k}\n{CARDS[k]}\n" for k in ORDERS[who])


if __name__ == "__main__":
    for name in ORDERS:
        (HERE / f"{name}.txt").write_text(prompt(name), encoding="utf8", newline="\n")
