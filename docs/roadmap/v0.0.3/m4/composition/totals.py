"""Print per-model numerators, totals and paired differences from the two ledgers."""
from collections import defaultdict
import csv

from signals import ROOT, MODELS, conditions, grade, make
from programs import split, score


def rows(file, cells):
    with (ROOT / file).open(encoding="utf8") as f:
        runs = list(csv.DictReader(f))
    assert sorted(r["cell"] for r in runs) == sorted(m+"-"+c for m in MODELS for c in cells)
    for row in runs:
        model, card = row["cell"].split("-")
        if row["status"] == "completed":
            assert row["answer"] == f"raw/{model}-{card}.txt"
            yield model, card, (ROOT / row["answer"]).read_text(encoding="utf8")


def report(data, n):
    for name, by_model in data.items():
        samples = [by_model.get(m, []) for m in MODELS]
        assert all(len(s) == n for s in samples), "incomplete block, review missing data"
        hits = [sum(s) for s in samples]
        print(name, hits, sum(hits), "/", n * len(samples))


def signals():
    data = defaultdict(lambda: defaultdict(list))
    for m, c, text in rows("runs-signals.csv", "ABCD"):
        expanded, access, ordered, several = conditions(m, c)
        r = grade(make(m, c)[1], text)
        en = "expanded" if expanded else "uniform"
        pre = "ordered" if ordered else "combined"
        post = "multiple" if several else "single"
        data[en][m] += r[:7]
        data[en+" specific"][m] += r[:4]+r[6:7]
        data[en+" legality"][m] += r[7:8]
        data[access+" writing"][m] += r[8:13]
        data[access+" retrieval"][m] += [int(hit and not (access == "S" and i in (10,11)))
                                         for i, hit in enumerate(r[8:13],9)]
        data[access+" reading"][m] += r[13:16]
        data[pre+" reading"][m] += r[16:21]
        data[pre+" writing"][m] += r[21:22]
        data[post+" post"][m] += r[22:23]
        data[post+" invariant"][m] += r[23:]
    for name in sorted(data):
        report({name:data[name]},len(data[name][MODELS[0]]))
    for a,b in [("expanded","uniform"),("expanded specific","uniform specific"),
                ("ordered reading","combined reading"),("ordered writing","combined writing"),
                ("multiple post","single post"),("multiple invariant","single invariant")]:
        print(a, "-", b, [sum(data[a][m])-sum(data[b][m]) for m in MODELS])


def programs():
    ref = split((ROOT/"reference.txt").read_text(encoding="utf8"))
    data = defaultdict(lambda: defaultdict(list))
    for m, c, text in rows("runs-programs.csv", "FML"):
        r = score(ref, text)
        data[c][m] = r[:3]
        print(m, c, *r, "all", int(all(r)))
    report(data, 3)
    for c in "FML":
        print(c, "module totals", [sum(v) for v in zip(*data[c].values())])
    print("F - L", [sum(data["F"][m])-sum(data["L"][m]) for m in MODELS])


if __name__ == "__main__":
    signals()
    programs()
