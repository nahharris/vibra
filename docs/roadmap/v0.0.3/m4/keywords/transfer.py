"""Blind repairs and role reading after one worked declaration per role."""
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parent
ORDERS = dict(luna="WIG", haiku="IGW", deepseek="GWI", hy4="GIW")
PAIRS = {"W": ("where", "where"), "I": ("where", "invariant"), "G": ("given", "where")}
PROMPT = """Use only these worked examples for a small language. Infer how to
mark an interface requirement on a type parameter versus a predicate
checked at construction. All other syntax and scope are correct by stipulation.

type Box of T
  generic {T}
  BOUND T: Printable
endtype

type Positive of I32
  CHECK lambda {raw: I32} ok: Bool do return (aboveZero raw) endlambda
endtype

Read these 3 new declarations. Only the numbered slots may need repair.
A slot's number in square brackets is an annotation. Replace the following
keyword or leave it unchanged. Every clause must express the indicated
kind of constraint. Do not remove a clause or change its operand.
Type predicates may also be named functions. Each parameter has at most
one bound. Each type has at most one predicate.

type Index of {key: K value: V}
  generic {K V}
  [1] where K: Hashable
  [2] given V: Printable
  [3] invariant validIndex
endtype

type Container of X
  generic {X}
  [4] invariant X: Sized
  [5] where lambda {a: X} ok: Bool do return (fits a) endlambda
endtype

type Interval of T
  generic {T}
  [6] given T: Ordered
  [7] given orderedEnds
endtype

Now complete the missing two keywords in a fourth declaration.
type Cache of Entry
  generic {Entry}
  [8] ___ Entry: Storable
  [9] ___ withinBudget
endtype

For the final three questions, consider the declarations after repair.
10 Which numbered clause tests a constructed Index value?
11 Which numbered clause restricts which X types can be used in Container?
12 Which numbered clause can reject one Interval value without rejecting its type?

Return exactly twelve numbered lines. For 1-9 give ONLY the correct keyword
even when unchanged. For 10-12 give ONLY the clause number. Format each line
as the question number, a space and the answer. No code fences or commentary.
"""


def make(k):
    bound, predicate = PAIRS[k]
    return PROMPT.replace("BOUND", bound).replace("CHECK", predicate)


def grade(k, text):
    b, p = PAIRS[k]
    ref = [b, b, p, b, p, b, p, b, p, "3", "4", "7"]
    answers = {}
    for line in text.splitlines():
        m = re.fullmatch(r"(\d+)[.):]?\s+(.+)", line.strip())
        if m:
            n = int(m[1])
            answers[n] = m[2].strip(chr(96)) if n not in answers else ""
    return [int(answers.get(i) == v) for i, v in enumerate(ref, 1)]


if __name__ == "__main__":
    import sys
    for k in PAIRS:
        path = ROOT / f"{k}.txt"
        if "--generate" in sys.argv:
            path.write_text(make(k), encoding="utf8", newline="\n")
        assert path.read_text(encoding="utf8") == make(k)
    constant = "\n".join(f"{i} where" for i in range(1, 10))
    assert [sum(grade(k, constant)) for k in PAIRS] == [9, 5, 4]
    assert sum(grade("I", "1 where\n3 invariant\n5 where\n11 4\n12 6")) == 3
    data = {}
    for m, order in ORDERS.items():
        for k in order:
            path = ROOT / "raw" / f"{m}-{k}.txt"
            if path.exists():
                r = grade(k, path.read_text(encoding="utf8"))
                print(m, k, sum(r[:7]), sum(r[7:9]), sum(r[9:]),
                      "miss", [i for i, v in enumerate(r, 1) if not v])
                data[m, k] = r
            else:
                print(m, k, "missing")
    blocks = [m for m in ORDERS if all((m, k) in data for k in PAIRS)]
    for k in PAIRS:
        print(k, "by task", list(map(sum, zip(*(data[m, k] for m in blocks)))))
    print("I minus G", [sum(data[m, "I"]) - sum(data[m, "G"]) for m in blocks])
