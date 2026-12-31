"""Check the single intervention and replay the fresh paired controls."""
from programs import ROOT, MODELS, score, split

example = "type Limits = {low: A high: A} generic {A} where A: Ordered endtype\n"
cards = ROOT / "cards"
full = (cards / "F.txt").read_text(encoding="utf8")
assert (cards / "R.txt").read_bytes() == (cards / "F.txt").read_bytes()
assert (cards / "P.txt").read_text(encoding="utf8") == full.replace("fn report ", example+"fn report ")
ref = split((ROOT / "reference.txt").read_text(encoding="utf8"))
util = ref["UTIL"]
n = util.index("invariant")
assert util[n-1] == "Ordered"


def measure(text):
    items = split(text).get("UTIL", [])
    decl = items[:items.index("fn")] if "fn" in items else items
    return [int(items[:n] == util[:n]), int(decl == util[:util.index("fn")]),
            *score(ref, text)]


key = (ROOT / "reference.txt").read_text(encoding="utf8")
assert measure(key) == [1]*6
assert measure(key.replace("generic {T}", "{T}")) == [0,0,1,1,0,1]
assert measure(key.replace("endlambda\nendtype", "endlambda")) == [1,0,1,1,0,1]
assert measure(key+"\nUTIL\n") == [0,0,1,1,0,1]
pairs = []
for model in MODELS:
    paths = [ROOT / "raw" / f"{model}-{c}.txt" for c in "RP"]
    if not all(p.exists() for p in paths):
        print(model, "missing pair")
        continue
    pair = [measure(p.read_text(encoding="utf8")) for p in paths]
    print(model, "R/P [head, declaration, CORE, IO, UTIL, DATA]", pair)
    pairs.append(pair)
print("P - R head", [p[0]-r[0] for r,p in pairs])
for i,c in enumerate("RP"):
    print(c, [sum(v) for v in zip(*(pair[i] for pair in pairs))],
          "bundles", sum(all(pair[i][2:]) for pair in pairs))
