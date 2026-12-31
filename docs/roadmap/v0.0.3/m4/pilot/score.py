"""Score the requested spellings. Ignore layout between tokens only."""
from pathlib import Path
import re
from pilot import ORDERS, HERE

A = """fn fee takes {x: I32} labelled {rate: I32 be 2} returns r: I32 do return I32.mul(I32.add(x 1) rate) endfn
let v: List(I32) be load(choose(true)(x) next() limit: I32.add(y I32.mul(z 2))) endlet
{costs: ["a": 1 "b": 2] spare: [:]}
use @net enduse use @io as io2 enduse let Box.some(value: n) be read() else return 0 endlet if p then return n else if q then return 2 else return 3 endif endif
match item case Box.some(value: t) return fee(t rate: 4) case Box.none() return 0 endmatch
pick,chosen,tick,add,send
2 YES
NO"""
B = """fn fee {x: I32 rate: I32 = 2} r: I32 do return (I32.mul (I32.add x 1) rate) endfn
let v: (List I32) = (load ((choose true) x) (next) limit = (I32.add y (I32.mul z 2)))
{costs = ["a" = 1 "b" = 2] spare = [=]}
use @net use @io as io2 enduse let (Box.some value = n) = (read) otherwise return 0 endlet if p do return n elseif q do return 2 else return 3 endif
match item case (Box.some value = t) do return (fee t rate = 4) endcase case (Box.none) do return 0 endcase endmatch
pick,chosen,tick,add,send
3 NO
NO"""
C = B.replace("(I32.mul (I32.add x 1) rate)", "((x + 1) * rate)").replace(
    "(I32.add y (I32.mul z 2))", "(y + (z * 2))")
D = """fn fee {x: I32, rate: I32 = 2} r: I32 do return (x + 1) * rate endfn
let v: List(I32) = load(choose(true)(x), next(), limit = y + z * 2)
{costs = ["a" = 1, "b" = 2], spare = [=]}
use @net use @io as io2 enduse let Box.some(value = n) = read() otherwise return 0 endlet if p do return n elseif q do return 2 else return 3 endif
match item case Box.some(value = t) do return fee(t, rate = 4) endcase case Box.none() do return 0 endcase endmatch
pick,chosen,tick,add,send
2 YES
NO"""
GOLD = {k + str(i): line for k, card in zip("ABCD", (A, B, C, D))
        for i, line in enumerate(card.splitlines(), 1)}


def tokens(s):
    return re.findall(r'"[^"]*"|\w+|[^\s]', s)


def score(lines):
    answers = {}
    for line in lines:
        if not line.strip():
            continue
        key, answer = line.split(maxsplit=1)
        if key not in GOLD or key in answers:
            raise ValueError(line)
        answers[key] = answer
    return [k for k, v in GOLD.items() if tokens(answers.get(k, "")) != tokens(v)]


if __name__ == "__main__":
    assert score([k + " " + v for k, v in GOLD.items()]) == []
    assert len(score([k + " " + v + "," for k, v in GOLD.items()])) == 32
    for name in ORDERS:
        path = HERE / "responses" / f"{name}.txt"
        if not path.exists():
            print(name, "missing")
            continue
        lines = path.read_text(encoding="utf8").splitlines()
        if name == "luna" and [s.split()[0] for s in lines] == [f"Q{i}" for i in range(1, 9)]:
            print(name, "incomplete, Q1 through Q8 only, no labelled card")
            continue
        missed = score(lines)
        print(name, "misses", missed)
        for k in "ABCD":
            print(k, [sum(k + str(i) not in missed for i in group)
                      for group in (range(1, 6), range(6, 9))])
