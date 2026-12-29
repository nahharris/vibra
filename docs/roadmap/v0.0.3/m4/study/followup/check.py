from pathlib import Path
import re

ROOT = Path(__file__).resolve().parent
TARGET = """let ys = (transform xs OP {u: I32} z: I32 do return (norm u) endOP)
fn lift {a: T} b: T do return (apply a OP {i: T} j: T do return i endOP) endfn
let id = OP {x: T} r: T do return x endOP"""


def tokens(line):
    return re.findall(r"\w+|[^\s]", line)


def check(text, op):
    lines = [re.sub(r"^\d+[.:)]?\s+", "", s.strip()).strip(chr(96)) for s in
             text.splitlines() if s.strip() and not s.strip().startswith(chr(96)*3)]
    lines += [""] * (3 - len(lines))
    expected = TARGET.replace("OP", op).splitlines()
    words = ["lambda", "endlambda", "fn", "endfn"]
    pairs = exact = 0
    for ref, line in zip(expected, lines):
        a, b = tokens(ref), tokens(line)
        pairs += all(a.count(w) == b.count(w) for w in words)
        exact += a == b
    return pairs, exact


if __name__ == "__main__":
    for k, op in [("L", "lambda"), ("F", "fn")]:
        gold = TARGET.replace("OP", op)
        assert check(gold, op) == (3, 3)
        assert check(gold.replace("end"+op, "oops"), op) == (0, 0)
        for m in ("luna", "haiku", "deepseek", "hy4"):
            p = ROOT / f"{m}-{k}.txt"
            print(m, k, check(p.read_text(encoding="utf8"), op) if p.exists() else "missing")
