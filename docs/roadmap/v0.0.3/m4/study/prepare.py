"""Materialize participant inputs only. Python 3.10+, standard library."""
from pathlib import Path

ROOT = Path(__file__).resolve().parent
START = """Closed-book exercise. Use ONLY the notation on this card. Whitespace including
line breaks is layout. Bare names are values. No optional punctuation. All calls
evaluate their callee first and then arguments from left to right. Use the exact
names, numbers and order requested. A conditional yields its chosen branch.
Examples are independent fragments, and illustrative names are placeholders.
"""
A = """Call send(a b flag: v), zero arguments tick(), returned function pick(p)(x).
Whitespace before ( still calls the preceding expression. Type List(T).
Arithmetic I32.add(a b), I32.sub(a b), I32.mul(a b). No grouping or commas.
fn foo takes {x: T} labelled {k: T be 1} returns r: T do return x endfn
Anonymous fn takes {x: T} returns r: T do return x endfn
let x be e endlet
let x: T be e endlet
let Box.some(value: x) be e else return 0 endlet
if p then a else if q then b else c endif endif
match e case Box.some(value: x) return x case Box.none() return 0 endmatch
Data record {x: 1 y: 2}, dictionary ["k": 1 "j": 2], empty [:], list [1 2].
"""
B = """Call (send a b flag = v), zero arguments (tick), returned function ((pick p) x).
Each opening ( starts a new expression. Type (List T).
Arithmetic (I32.add a b), (I32.sub a b), (I32.mul a b). No grouping or commas.
fn foo {x: T k: T = 1} r: T do return x endfn
Anonymous lambda {x: T} r: T do return x endlambda
let x = e
let x: T = e
let (Box.some value = x) = e otherwise return 0 endlet
if p do a elseif q do b else c endif
match e case (Box.some value = x) do return x endcase case (Box.none) do return 0 endcase endmatch
Data record {x = 1 y = 2}, dictionary ["k" = 1 "j" = 2], empty [=], list [1 2].
"""
C = B.replace("Arithmetic (I32.add a b), (I32.sub a b), (I32.mul a b).",
              "Arithmetic (a + b), (a - b), (a * b). Each binary operation needs its own pair.")
D = """Call send(a, b, flag = v), zero arguments tick(), returned function pick(p)(x).
Whitespace before ( still calls the preceding expression. Type List(T).
Arithmetic a + b, a - b, a * b. Usual precedence. Group only where needed.
fn foo {x: T, k: T = 1} r: T do return x endfn
Anonymous lambda {x: T} r: T do return x endlambda
let x = e
let x: T = e
let Box.some(value = x) = e otherwise return 0 endlet
if p do a elseif q do b else c endif
match e case Box.some(value = x) do return x endcase case Box.none() do return 0 endcase endmatch
Data record {x = 1, y = 2}, dictionary ["k" = 1, "j" = 2], empty [=], list [1, 2].
"""
TASKS = """
Reply with exactly 12 lines, numbered 1 through 12, each number followed by a
space and the answer. No commentary. Each task is independent.
1 Define fn adjust, required n of type I32, optional scale of type I32 default
3, result r of type I32. Return the product of (n minus 2) and scale.
2 Bind jobs explicitly typed list of I32 to queue applied to the function
value step, a nullary call to step, and labelled cap equal to x plus y times 4.
3 Bind ys to transform applied to xs and an anonymous function with parameter
u of type I32 and result z of type I32 returning a call of norm on u.
4 Bind label once to a conditional that yields 7 if fast, else 5 if safe,
else 0. Use the illustrated conditional form.
5 Match data. Bind Box.some field value to a, return adjust applied to a
with explicit scale 6. Box.none returns 1.
6 Persistent data record. First field ids is a list containing 3 then 8,
second field sizes maps "s" to 4 and "m" to 9, last field rest is an empty dict.
7 Bind Box.some field value to t from calling a nullary function fetch,
returning 9 on failure. Then return the result of calling the result of
pick on t with argument b (first pick takes t, its result takes b).
8 Give number of direct arguments to sink and number of invocations of run,
as two digits separated by a space, for:
"""
READ = {
    "A": ["sink(run (x) run(y))", "put(get()(x) stamp() k: calc(2))",
          "I32.sub(20 I32.mul(4 3))", "fn takes {x: T} returns r: T do return x endfn", "go(a, b)"],
    "B": ["(sink run (x) (run y))", "(put ((get) x) (stamp) k = (calc 2))",
          "(I32.sub 20 (I32.mul 4 3))", "fn {x: T} r: T do return x endfn", "(go a b)"],
    "D": ["sink(run (x), run(y))", "put(get()(x), stamp(), k = calc(2))",
          "20 - 4 * 3", "fn {x: T} r: T do return x endfn", "go(a, b)"],
}
READ["C"] = READ["B"].copy()
READ["C"][2] = "(20 - (4 * 3))"


def prompt(k):
    x, y, z, anon, call = READ[k]
    return START + dict(A=A, B=B, C=C, D=D)[k] + TASKS + x + f"""
9 List calls in completion order, comma separated. Use chosen for calling
the result of get. Otherwise use bare names.
{y}
10 Give numeric result only: {z}
11 Is this a valid anonymous function? YES or NO: {anon}
12 Is this a valid two-argument call? YES or NO: {call}
"""


if __name__ == "__main__":
    for key in "ABCD":
        (ROOT / f"{key}.txt").write_text(prompt(key), encoding="utf8", newline="\n")
