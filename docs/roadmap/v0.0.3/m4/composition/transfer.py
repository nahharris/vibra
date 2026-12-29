"""Compare a new three-declaration module against a fixed token key."""
from signals import ROOT, MODELS, tokens


def read(path):
    return (ROOT / path).read_text(encoding="utf8")


def declarations(ts):
    positions = [i for i,x in enumerate(ts) if x == "fn"]
    if len(positions) != 2:
        return [[], [], []]
    a,b = positions
    return [ts[:a], ts[a:b], ts[b:]]


key = tokens(read("transfer.txt"))
parts = declarations(key)
assert all(parts)
assert read("cards/V.txt").split("Independent examples")[0] + "Task\n" + read(
    "cards/V.txt").split("Task\n")[1] == read("cards/U.txt")


def grade(text):
    ts = tokens(text)
    return [int(ts == key), *(int(a == b) for a,b in zip(parts, declarations(ts)))]


assert grade(read("transfer.txt")) == [1,1,1,1]
assert grade(read("transfer.txt").replace("enabled = false", "false")) == [0,1,1,0]
assert grade(read("transfer.txt").replace("ensures accepted", "ensures accepted endensures")) == [0,1,0,1]
pairs = []
for m in MODELS:
    try:
        pair = [grade(read(f"raw/{m}-{c}.txt")) for c in "UV"]
    except FileNotFoundError:
        print(m, "missing pair")
        continue
    print(m, "U/V [all, Entry, approve, probe]", pair)
    pairs.append(pair)
print("V - U module", [v[0]-u[0] for u,v in pairs])
for i,c in enumerate("UV"):
    print(c, [sum(v) for v in zip(*(p[i] for p in pairs))])
