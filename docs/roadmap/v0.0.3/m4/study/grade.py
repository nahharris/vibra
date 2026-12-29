"""Canonical notation test, no evaluation of participant text."""
import re
from pathlib import Path
from prepare import ROOT, prompt

ORDERS = {"luna": "ABDC", "haiku": "BCAD", "deepseek": "CDBA", "hy4": "DACB"}
A = """fn adjust takes {n: I32} labelled {scale: I32 be 3} returns r: I32 do return I32.mul(I32.sub(n 2) scale) endfn
let jobs: List(I32) be queue(step step() cap: I32.add(x I32.mul(y 4))) endlet
let ys be transform(xs fn takes {u: I32} returns z: I32 do return norm(u) endfn) endlet
let label be if fast then 7 else if safe then 5 else 0 endif endif endlet
match data case Box.some(value: a) return adjust(a scale: 6) case Box.none() return 1 endmatch
{ids: [3 8] sizes: ["s": 4 "m": 9] rest: [:]}
let Box.some(value: t) be fetch() else return 9 endlet return pick(t)(b)
2 2
get,chosen,stamp,calc,put
8
YES
NO"""
B = """fn adjust {n: I32 scale: I32 = 3} r: I32 do return (I32.mul (I32.sub n 2) scale) endfn
let jobs: (List I32) = (queue step (step) cap = (I32.add x (I32.mul y 4)))
let ys = (transform xs lambda {u: I32} z: I32 do return (norm u) endlambda)
let label = if fast do 7 elseif safe do 5 else 0 endif
match data case (Box.some value = a) do return (adjust a scale = 6) endcase case (Box.none) do return 1 endcase endmatch
{ids = [3 8] sizes = ["s" = 4 "m" = 9] rest = [=]}
let (Box.some value = t) = (fetch) otherwise return 9 endlet return ((pick t) b)
3 1
get,chosen,stamp,calc,put
8
NO
YES"""
C = B.replace("(I32.mul (I32.sub n 2) scale)", "((n - 2) * scale)").replace(
    "(I32.add x (I32.mul y 4))", "(x + (y * 4))")
D = """fn adjust {n: I32, scale: I32 = 3} r: I32 do return (n - 2) * scale endfn
let jobs: List(I32) = queue(step, step(), cap = x + y * 4)
let ys = transform(xs, lambda {u: I32} z: I32 do return norm(u) endlambda)
let label = if fast do 7 elseif safe do 5 else 0 endif
match data case Box.some(value = a) do return adjust(a, scale = 6) endcase case Box.none() do return 1 endcase endmatch
{ids = [3, 8] sizes = ["s" = 4, "m" = 9], rest = [=]}
let Box.some(value = t) = fetch() otherwise return 9 endlet return pick(t)(b)
2 2
get,chosen,stamp,calc,put
8
NO
YES"""
GOLD = {k: s.splitlines() for k, s in zip("ABCD", (A, B, C, D))}


def tokens(s):
    return re.findall(r'"[^"]*"|\w+|[^\s]', s)


def grade(k, text):
    answers = {}
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith("\x60\x60\x60"):
            continue
        match = re.fullmatch(r"(\d+)[.):]?\s+(.+)", line)
        if match:
            i, answer = match.groups()
            i = int(i)
            answers[i] = answer.strip("\x60") if i not in answers else ""
    return [int(tokens(answers.get(i, "")) == tokens(ref))
            for i, ref in enumerate(GOLD[k], 1)]


def controls():
    for k, lines in GOLD.items():
        assert len(lines) == 12
        assert (ROOT / f"{k}.txt").read_text(encoding="utf8") == prompt(k)
        sample = "\n".join(f"{i}. {s}" for i, s in enumerate(lines, 1))
        assert grade(k, sample) == [1] * 12
        assert grade(k, sample.replace("step", "step2")) == [1, 0] + [1] * 10
        assert grade(k, sample.replace("endfn", "endwrong"))[0] == 0
        assert grade(k, sample + "\n8 2 2")[7] == 0
        assert grade(k, "") == [0] * 12
    assert [i for i, (a, b) in enumerate(zip(GOLD["B"], GOLD["C"]), 1) if a != b] == [1, 2]


def report():
    cells = {}
    for m, order in ORDERS.items():
        for k in order:
            p = ROOT / "raw" / f"{m}-{k}.txt"
            if not p.is_file():
                print(m, k, "missing")
                continue
            g = grade(k, p.read_text(encoding="utf8"))
            cells[m, k] = g
            print(m, k, sum(g[:7]), sum(g[7:]), "miss", [i for i, x in enumerate(g, 1) if not x])
    complete = [m for m in ORDERS if all((m, k) in cells for k in "ABCD")]
    print("complete blocks", complete)
    for k in "ABCD":
        rows = [cells[m, k] for m in complete]
        print(k, "write", sum(sum(r[:7]) for r in rows), "read", sum(sum(r[7:]) for r in rows),
              "by task", list(map(sum, zip(*rows))), "gold tokens", sum(len(tokens(s)) for s in GOLD[k][:7]))
        print("paired total vs A", [sum(cells[m, k]) - sum(cells[m, "A"]) for m in complete])


if __name__ == "__main__":
    controls()
    report()
