"""Regenerate the cards and score the saved first replies offline."""
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent
CARD = """Use this proposed notation only. Treat each question independently.
Type definitions and named associated choices use SIGN. At module scope
a type definition creates a distinct nominal type. Inside an impl it
selects the existing type. Bounds use colon. Value annotations use colon,
initializers use equals. Generic parameters are positional.
A declaration ends after its fixed operands. Adding a named clause
(such as generic) or a do body requires end plus the opener. Whitespace
including newlines does not decide nesting.
type Age SIGN U8
type Bag SIGN (List T) generic {T} endtype
interface Source do type Item fn get {s: Self} r: Item endinterface
type Sample SIGN U8 do
  impl Source do
    type Item SIGN U8
    fn get {s: Self} r: Item do return 1u8 endfn
  endimpl
endtype
where S: (Source Item SIGN U8)
let age: Age = (Age 1u8)

Assume all referenced names exist. Write only the requested form.
1 Define a nominal wrapper Score over I32 with no members.
2 Declare the associated type Output inside an interface.
3 Supply the existing type Str for Output in an impl.
4 Write a bound clause requiring F to implement Feed with Element fixed to T.
5 Declare generic Box over record {value: T} with parameter T.
6 Bind total explicitly typed Score to Score constructed from 7i32.
7 Write a bodyless interface function take with parameter x of type Self and result r of type Output.
8 Write just the type of an Iter interface value with Item fixed to U8.
Answer YES or NO.
9 Can a bare I32 be used directly as a nominal Score defined over I32?
10 After the choice in 3 does Output have exactly Str identity?
11 Does the next fn after the short definition in 1 belong to Score?
12 Does the declaration in 5 require endtype?
Return 12 numbered lines, number space answer. No commentary or fences.
"""
KEY = """type Score SIGN I32
type Output
type Output SIGN Str
where F: (Feed Element SIGN T)
type Box SIGN {value: T} generic {T} endtype
let total: Score = (Score 7i32)
fn take {x: Self} r: Output
(Iter Item SIGN U8)
NO
YES
NO
YES"""


def grade(sign, text):
    answers = {}
    for line in text.splitlines():
        m = re.fullmatch(r"(\d+)[.):]?\s+(.+)", line.strip())
        if m:
            i = int(m[1])
            answers[i] = m[2].strip(chr(96)) if i not in answers else ""

    def tokens(s):
        return re.findall(r"\w+|[^\s]", s)

    key = KEY.replace("SIGN", sign).splitlines()
    return [tokens(answers.get(i, "")) == tokens(v) for i, v in enumerate(key, 1)]


if __name__ == "__main__":
    for card, sign in [("E", "="), ("C", ":")]:
        path = ROOT / f"{card}.txt"
        expected = CARD.replace("SIGN", sign)
        if "--generate" in sys.argv:
            path.write_text(expected, encoding="utf8", newline="\n")
        assert path.read_text(encoding="utf8") == expected
        assert sum(grade(sign, "1 type Score = I32\n2 type Output endtype\n9 NO")) == 1 + (sign == "=")
        assert not any(grade(sign, "2 type Output\n2 type Output\n7 fn take {x: Self} r: Output endfn"))
        for model in ["luna", "haiku", "deepseek", "hy4"]:
            file = ROOT / "raw" / f"{model}-{card}.txt"
            if not file.exists():
                print(model, card, "missing")
                continue
            r = grade(sign, file.read_text(encoding="utf8"))
            print(model, card, sum(r[:8]), sum(r[8:]), "miss", [i for i, v in enumerate(r, 1) if not v])
