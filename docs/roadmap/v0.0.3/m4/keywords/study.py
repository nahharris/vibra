"""Create notation cards and score first replies. No model access required."""
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent
ORDERS = {"luna": "ABDC", "haiku": "BCAD", "deepseek": "CDBA", "hy4": "DACB"}
WORDS = {"A": ("where", "if", "let"), "B": ("invariant", "if", "let"),
         "C": ("where", "when", "def"), "D": ("invariant", "when", "def")}

CARD = """Notation exercise. Use only this card. The grammar has six roles.
Generic interface requirement: where T: Printable
Type validity predicate: INV (positive raw)
Ordinary conditional: if ready do a else b endif
Guarded match arm: case n GUARD (valid n) do return n endcase
Immutable module binding: MODULE limit: I32 = 4
Immutable local binding: let size: I32 = 2
A generic type can have BOTH a requirement and a predicate, in that order.
A false arm guard skips its arm. Only the six leading or marker words
for these roles and do, else, endif, case, return, endcase, type, of, endtype
are reserved. A reserved word cannot be an identifier. Different roles
may use the same word. Unlisted words are legal identifiers.

Write 18 numbered lines, each number followed by a space and the answer.
No commentary or fences. Use exact names. Each task is independent.
1 Write a module binding for floor of type I32 with value 7.
2 Write just the type predicate clause for (bounded raw).
3 Write a match arm binding z, guarded by (small z), returning z.
4 Write a local binding for cap of type I32 with value 5.
5 Write just the interface requirement for U implementing Ordered.
6 Write an ordinary conditional on ok yielding left if true, right otherwise.
7 Write both clauses for V implementing Sized and (full raw), on one line.
8 Correct this module binding, changing only its first word if needed: let base: I32 = 8
9 Correct the guard word if needed: case x if (large x) do return x endcase
10 Correct the predicate word if needed: where (finite raw)
11 Classify the two clauses below, in order, with B for interface requirement
and P for type predicate. Answer with two space-separated letters.
where K: Hashable INV (ok raw)
12 For this arm, answer with the returned number if good is false, or NEXT if skipped.
case x GUARD (good x) do return 6 endcase
13 Is this a valid module binding? Answer YES or NO: def max: I32 = 3
14 Is this a valid predicate clause? Answer YES or NO: invariant (finite raw)
15 Is this a valid arm? Answer YES or NO: case x when (fits x) do return x endcase
16 Is when a legal local variable name? YES or NO.
17 Is invariant a legal local variable name? YES or NO.
18 Is def a legal local variable name? YES or NO.
"""


def card(k):
    inv, guard, module = WORDS[k]
    return CARD.replace("INV", inv).replace("GUARD", guard).replace("MODULE", module)


def gold(k):
    inv, guard, module = WORDS[k]
    yes = lambda condition: "YES" if condition else "NO"
    return [
        f"{module} floor: I32 = 7", f"{inv} (bounded raw)",
        f"case z {guard} (small z) do return z endcase", "let cap: I32 = 5",
        "where U: Ordered", "if ok do left else right endif",
        f"where V: Sized {inv} (full raw)", f"{module} base: I32 = 8",
        f"case x {guard} (large x) do return x endcase", f"{inv} (finite raw)",
        "B P", "NEXT", yes(module == "def"), yes(inv == "invariant"), yes(guard == "when"),
        yes(guard == "if"), yes(inv == "where"), yes(module == "let")]


def score(k, text):
    results = {}
    for line in text.splitlines():
        m = re.fullmatch(r"(\d+)[.):]?\s+(.+)", line.strip())
        if m:
            i = int(m[1])
            results[i] = m[2].strip(chr(96)) if i not in results else ""
    def tokens(s):
        return re.findall(r"\w+|[^\s]", s)
    return [int(tokens(results.get(i, "")) == tokens(ref))
            for i, ref in enumerate(gold(k), 1)]


def controls():
    for k in WORDS:
        s = "\n".join(f"{i} {v}" for i, v in enumerate(gold(k), 1))
        assert score(k, s) == [1] * 18
        assert sum(score(k, s.replace("floor", "wall"))) == 17
        assert sum(score(k, s + "\n1 extra")) == 17
        assert sum(score(k, "")) == 0
        assert score("A" if k == "D" else "D", s) != [1] * 18
        assert (ROOT / f"{k}.txt").read_text(encoding="utf8") == card(k)
    for x, y in ["AB", "CD"]:
        assert card(y).replace("invariant (positive", "where (positive").replace(
            "Hashable invariant", "Hashable where") == card(x)


def report():
    data = {}
    for m, order in ORDERS.items():
        for k in order:
            path = ROOT / "raw" / f"{m}-{k}.txt"
            if not path.exists():
                print(m, k, "missing")
                continue
            r = score(k, path.read_text(encoding="utf8"))
            data[m, k] = r
            print(m, k, sum(r[:10]), sum(r[10:15]), sum(r[15:]),
                  "miss", [i for i, bit in enumerate(r, 1) if not bit])
    models = [m for m in ORDERS if all((m, k) in data for k in WORDS)]
    print("complete", models)
    for k in WORDS:
        rows = [data[m, k] for m in models]
        print(k, "totals", [sum(sum(r[a:b]) for r in rows)
                             for a, b in [(0, 10), (10, 15), (15, 18)]],
              "by item", list(map(sum, zip(*rows))))
    for factor, pairs, items in [
        ("invariant", ["AB", "CD"], [2, 7, 10, 14]),
        ("markers", ["AC", "BD"], [1, 3, 8, 9, 13, 15]),
        ("package", ["AD"], list(range(1, 16)))]:
        print(factor, [sum(data[m, y][i-1] - data[m, x][i-1]
                           for x, y in pairs for i in items) for m in models])


if __name__ == "__main__":
    if "--generate" in sys.argv:
        for k in WORDS:
            (ROOT / f"{k}.txt").write_text(card(k), encoding="utf8", newline="\n")
    controls()
    report()
