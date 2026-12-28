"""Audit stored data. Only Python needed. Run in the stack folder."""
from collections import defaultdict
from pathlib import Path
from statistics import median
import json

here = Path(__file__).resolve().parent
assert __debug__


def load(name, n):
    rows = list(map(json.loads, (here / (name + ".jsonl")).read_text().splitlines()))
    assert len(rows) == n and len({(r["case"], r["arm"], r["block"]) for r in rows}) == n
    return rows


def same(rows, keys, group=lambda r: r["case"]):
    seen = {}
    for r in rows:
        obs = tuple(r.get(k) for k in keys.split())
        assert seen.setdefault(group(r), obs) == obs, (r["case"], r["arm"])


def report(rows, base, n=7, fields=("wall_ns", "cpu_us", "peak_ws")):
    groups = defaultdict(lambda: defaultdict(dict))
    for r in rows:
        if r["block"]:
            groups[r["case"]][r["arm"]][r["block"]] = r
    for case, arms in sorted(groups.items()):
        for name, arm in sorted(arms.items()):
            assert set(arm) == set(range(1, n+1))
            def values(g, key):
                return [g[i].get(key, g[i]["stages"].get(key, 0)) for i in sorted(g)]
            a, b = (values(g, "wall_ns") for g in [arms[base], arm])
            pairs = [x-y for x,y in zip(a,b)]
            print(case, name, *(f"{key}={median(values(arm,key))/dict(cpu_us=1000,peak_ws=2**20,image_size=1).get(key,1e6):.2f}" for key in fields),
                  f"save={median(pairs)/1e6:.2f}", f"pct={median([100*d/x for d,x in zip(pairs,a)]):.1f}",
                  f"wins={sum(d>0 for d in pairs)}/{n}")


if __name__ == "__main__":
    rows = load("schedule", 80)
    same(rows, "response rc codes image manifest semantic exit io")
    for r in rows:
        if r["case"] in {"type", "duplicate"}:
            assert r["codes"] and r["rc"] and "image" not in r
        else:
            assert r["reuse"] == (r["case"] != "filtered" and r["arm"] in {"reuse","both"})
            assert r["overlapped"] == (r["arm"] in {"overlap","both"})
            assert r["exit"] == (7 if r["case"] == "exit7" else 0)
    report(rows, "serial")
