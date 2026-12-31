"""Build matched notation tasks, verify frozen cards and replay first replies."""
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent
MODELS = ("luna", "haiku", "deepseek", "hy4")
ORDER = ("ABDC", "BCAD", "CDBA", "DACB")
# Four binary combinations crossed with four name policies over the blocks.
POLICIES = {
    "S": "Only Type.member as in Jar.size. If two interfaces supply that name the lookup is ambiguous, answer ERROR.",
    "Q": "Always Type.Interface.member as in Jar.Pack.size. Only the named interface participates.",
    "H": "Type.member as in Jar.size if unique. Only on collision use Type.Interface.member as in Jar.Pack.size.",
    "R": "Always (Interface.member value) as in (Pack.size jar). The value selects the concrete implementation. Only the named interface participates.",
}


def conditions(model, card):
    i, j = MODELS.index(model), "ABCD".index(card)
    # Rotate the mapping per model. Each pair of binary factors occurs once per model.
    return j < 2, "SQHR"[(i+j) % 4], j in (0, 2), (j in (0, 3)) != bool(i % 2)


def make(model, card):
    expand, policy, multi, post = conditions(model, card)
    shape = ("A written {} takes zero arguments. A written record takes its fields as named arguments. Every other payload takes one positional argument. "
             "(Msg.stop) (Msg.at row = r col = c)" if expand else
             "Every case takes one positional argument, including empty tuples and records. "
             "(Msg.stop {}) (Msg.at {row = r col = c})")
    pre = ("Any number of runtime clauses. Put each condition and its fallback in its own clause. First false wins."
           if multi else "At most one runtime clause. Combine two conditions as (Bool.and a b) with a single fallback if a do B else A endif for failures A then B.")
    later = ("Several static ensures and several static invariant clauses are allowed, jointly required."
             if post else "Only one ensures and one invariant allowed. Combine conditions with Bool.and.")
    guards = ("requires online else 4i32 endrequires requires fresh else 5i32 endrequires"
              if multi else "requires (Bool.and online fresh) else if online do 5i32 else 4i32 endif endrequires")
    text = f"""Three independent micro-languages. Use the stipulated rules, even if unfamiliar.
Assume all names, types and values are in scope. No commas or grouping. Prefix calls.
Reply with exactly 24 numbered lines, number space answer. No fences or commentary.

Enums. Declaration fixes arity before generic substitution. A written T stays one
positional slot. Patterns mirror calls. A record pattern may omit fields.
type Msg = enum {{stop: {{}} at: {{row: I32 col: I32}}}}
{shape}
type Job = enum {{idle: {{}} move: {{x: I32 y: I32}} rate: I32}}
type Cell = enum {{put: T}} generic {{T}} endtype
Anonymous case heads use a leading dot with an expected type.
1 Construct Job idle.
2 Construct Job move from a and b in field order.
3 Write only the Job move pattern binding x to first and omitting y.
4 Write only the Job idle pattern.
5 Construct Job rate with n.
6 Construct Cell put at T = {{x: I32}} from a record literal with x set to n.
7 Construct the anonymous case ok of expected enum {{ok: {{value: I32}} err: Str}} with value n.
8 Is (Cell.put x = n) legal at the T from 6? YES or NO.

Associated constants. All examples here refer to constants, never fields.
{POLICIES[policy]}
Word implements Frame (bits 16, tag 2) and Wire (bits 7, port 4).
Byte implements Frame (bits 8, tag 1) only. Values w: Word, b: Byte.
T is a parameter bounded only by Frame, value t: T. For generic code only
that bound is visible. Never infer an unknown receiver. No implementation
is selected by Frame.bits alone. Use ERROR if there is no legal reading.
9 Write the expression for Byte's Frame bits.
10 Write the expression for Word's Wire bits.
11 Write the expression for Word's Frame bits.
12 Write the expression for Word's Wire port.
13 Write the generic expression for T's Frame bits.
14 Give the number from 10, or ERROR if the expression cannot be written.
15 Is Word.bits valid as written? YES or NO.
16 Is Frame.bits valid as written? YES or NO.

Contracts. Any number of bare requires are compile-time proofs, all first.
A missing proof always rejects the call. Runtime requires p else V endrequires
runs on entry (every await for a procedure). Its failure returns V immediately,
skipping later checks, body and ensures. A postcondition with else replaces
a failing body result. {pre}
{later}
fn testFlags {{known: Bool online: Bool fresh: Bool}} r: I32
  requires known
  {guards}
  ensures (Ordered.greater r 9i32) else 8i32 endensures
  do return 3i32
endfn
17 Give the numeric result without suffix for true false false, or REJECT.
18 Same for true true false.
19 Same for true true true.
20 Same for false false true.
21 May a bare requires follow a runtime requires? YES or NO.
22 Write only the runtime clause(s) for p then q, failures 1i32 then 2i32, following the form taught. One line.
23 Write only the bare postconditions for a then b, separate when allowed, otherwise combined in one.
24 Can a type carry two separate static invariant clauses? YES or NO.
"""
    keys = [
        "(Job.idle)" if expand else "(Job.idle {})",
        "(Job.move x = a y = b)" if expand else "(Job.move {x = a y = b})",
        "(Job.move x = first)" if expand else "(Job.move {x = first})",
        "(Job.idle)" if expand else "(Job.idle {})",
        "(Job.rate n)", "(Cell.put {x = n})",
        "(.ok value = n)" if expand else "(.ok {value = n})", "NO",
    ]
    for owner, iface, member, value in [
        ("Byte", "Frame", "bits", "b"), ("Word", "Wire", "bits", "w"),
        ("Word", "Frame", "bits", "w"), ("Word", "Wire", "port", "w"),
        ("T", "Frame", "bits", "t"),
    ]:
        collision = owner == "Word" and member == "bits"
        mode = ("Q" if collision else "S") if policy == "H" else policy
        keys.append({"Q": f"{owner}.{iface}.{member}", "R": f"({iface}.{member} {value})",
                     "S": "ERROR" if collision else f"{owner}.{member}"}[mode])
    keys += ["ERROR" if policy == "S" else "7", "NO", "NO",
             "4", "5", "8", "REJECT", "NO",
             "requires p else 1i32 endrequires requires q else 2i32 endrequires" if multi
             else "requires (Bool.and p q) else if p do 2i32 else 1i32 endif endrequires",
             "ensures a ensures b" if post else "ensures (Bool.and a b)",
             "YES" if post else "NO"]
    return text, keys


def tokens(text):
    return re.findall(r'"(?:[^"\\]|\\.)*"|\w+|[^\s]', text)


def grade(keys, reply):
    values = {}
    for line in reply.splitlines():
        m = re.fullmatch(r"(\d+)[.):]?\s+(.+)", line.strip())
        if m:
            n = int(m[1])
            values[n] = m[2].strip(chr(96)) if n not in values else ""
    return [int(tokens(values.get(i, "")) == tokens(k)) for i, k in enumerate(keys, 1)]


def main():
    assert sum(grade(["NO", "T.x", "1"], "1 NO\n1 NO\n2 T.x\n3 1i32")) == 1
    for model, order in zip(MODELS, ORDER):
        for card in order:
            name = f"{model}-{card}"
            text, keys = make(model, card)
            path = ROOT / "cards" / f"{name}.txt"
            if "--generate" in sys.argv:
                path.parent.mkdir(exist_ok=True)
                path.write_text(text, encoding="utf8", newline="\n")
            assert path.read_text(encoding="utf8") == text
            gold = "\n".join(f"{i} {v}" for i, v in enumerate(keys, 1))
            assert sum(grade(keys, gold)) == len(keys) == 24
            raw = ROOT / "raw" / f"{name}.txt"
            if not raw.exists():
                print(name, "missing")
                continue
            r = grade(keys, raw.read_text(encoding="utf8"))
            print(name, conditions(model, card), [sum(r[i:j]) for i, j in
                  [(0,7),(7,8),(8,13),(13,16),(16,21),(21,22),(22,24)]],
                  "miss", [i for i, v in enumerate(r, 1) if not v])


if __name__ == "__main__":
    main()
