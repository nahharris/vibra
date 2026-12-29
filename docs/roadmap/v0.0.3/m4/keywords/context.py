"""Two marker policies, identical enum transfer tasks. Offline, Python 3.10+."""
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent
POLICY = {
    "H": "when, invariant and variant are globally reserved, including as field names.",
    "C": "when, invariant and variant are markers only in their clause positions. They remain legal names everywhere else, including fields.",
}
TEXT = """Notation exercise. Assume all types and functions exist. Use only these rules.
In the following three examples, marker positions are after a case pattern,
after a representation type and at a legacy alternative boundary respectively:
case n when (ok n) do return n endcase
type Age of I32 invariant positive endtype
type Old variant ready {} endtype
POLICY
let, case, do, endcase, return, type, of, endtype are always reserved.
Questions 1-8 are independent. Say YES if the fragment is legal, NO if not.
1 let when = 1
2 case x when (ok x) do return x endcase
3 let invariant = 4
4 {variant = 3}
5 let case = 2
6 type Weight of I32 invariant positive endtype
7 case when when (ok when) do return when endcase
8 let count = 1

Separate proposed enum notation. In this section the old alternative syntax
is unavailable. A case type written {} means no arguments, a written record
takes named arguments, everything else takes one positional argument.
The syntax is fixed before generic substitution. Use the same argument
shapes in patterns. A leading dot requires an expected anonymous enum type.
type Event of enum {ping: {} data: Str at: {t: I32}} endtype
(Event.ping)   (Event.data s)   (Event.at t = i)
let e: enum {ping: {} data: Str} = (.data s)
9 Declare Shape with alternatives in order: circle takes one I32,
rectangle has fields x and y of type I32 in order, empty takes nothing.
10 Construct Shape circle with argument 4.
11 Construct Shape rectangle with x set to 3 and y set to 7, in that order.
12 Write only the pattern for Shape empty.
13 Bind a to the anonymous alternative hit with payload 6. Give a the
explicit anonymous type with hit taking one I32 and miss taking nothing.
14 Is let a = (.hit 6) valid without an expected type? YES or NO.
15 For type Box of enum {some: T} endtype with T instantiated to a record,
is (Box.some x = 1) a valid construction? YES or NO.
Return exactly 15 numbered lines, one answer per line, number space answer.
No commentary or code fences.
"""


def score(k, text):
    v = "YES" if k == "C" else "NO"
    ref = [v, "YES", v, v, "NO", "YES", v, "YES",
           "type Shape of enum {circle: I32 rectangle: {x: I32 y: I32} empty: {}} endtype",
           "(Shape.circle 4)", "(Shape.rectangle x = 3 y = 7)", "(Shape.empty)",
           "let a: enum {hit: I32 miss: {}} = (.hit 6)", "NO", "NO"]
    answers = {}
    for line in text.splitlines():
        m = re.fullmatch(r"(\d+)[.):]?\s+(.+)", line.strip())
        if m:
            n = int(m[1])
            answers[n] = m[2].strip(chr(96)) if n not in answers else ""
    def tokens(s):
        return re.findall(r"\w+|[^\s]", s)
    return [int(tokens(answers.get(i, "")) == tokens(v)) for i, v in enumerate(ref, 1)]


if __name__ == "__main__":
    for k in POLICY:
        file = ROOT / f"policy{k}.txt"
        expected = TEXT.replace("POLICY", POLICY[k])
        if "--generate" in sys.argv:
            file.write_text(expected, encoding="utf8", newline="\n")
        assert file.read_text(encoding="utf8") == expected
        assert sum(score(k, "1 YES\n5 NO\n12 (Shape.empty)\n14 YES")) == 2 + (k == "C")
        for m in ["luna", "haiku", "deepseek", "hy4"]:
            path = ROOT / "raw" / f"{m}-policy{k}.txt"
            if path.exists():
                r = score(k, path.read_text(encoding="utf8"))
                print(m, k, sum(r[:8]), sum(r[8:]), [i for i, v in enumerate(r, 1) if not v])
            else:
                print(m, k, "missing")
