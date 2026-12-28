"""Audit the stored samples, then print the paired comparisons. No Rust build needed."""
from pathlib import Path
from statistics import median as med
from collections import defaultdict
import json

assert __debug__
here = Path(__file__).resolve().parent
seen = {}
data = defaultdict(dict)
images = 0


def read(name, count):
    global images
    rows = list(map(json.loads, (here / (name + ".jsonl")).read_text().splitlines()))
    assert len(rows) == count, (name, len(rows))
    for r in rows:
        k = r["case"], r["cmd"], r["mode"] == "stock" and r["cmd"] == "build"
        obs = tuple(r.get(f) for f in ("response", "rc", "codes", "image", "manifest", "exit", "io"))
        assert seen.setdefault(k, obs) == obs, (name, k)
        if r["cmd"] == "build" and r["rc"] == 0:
            assert r["exit"] == (7 if r["case"] == "exit7" else 0)
            assert len(r["image"]) == len(r["manifest"]) == 64
            images += 1
        if "stages" in r and name != "alloc":
            assert 0 < sum(r["stages"].values()) <= r["wall_ns"]
        if name in ("times", "publication", "empty") and r["block"]:
            group = data[r["case"], "empty" if name == "empty" else r["cmd"], r["mode"]]
            assert r["block"] not in group
            group[r["block"]] = r
    return rows


parity = read("parity", 46)
alloc = read("alloc", 18)
times = read("times", 480)
pub = read("publication", 32)
changes = read("changes", 10)
empty = read("empty", 48)
for mode in ("reread", "memo"):
    arm = [r for r in changes if r["mode"] == mode]
    assert [r.get("exit") for r in arm] == [0, 7, None, 7, 0]
    assert arm[2]["codes"] == ["@type.argumentMismatch"]
    assert arm[0]["manifest"] != arm[1]["manifest"]
    if mode == "memo":
        assert sum(hit == 0 for hit, _ in arm[1]["reads"]) > 1
assert sum(bool(r["codes"]) for r in parity) == 36
print("Matched outputs across arms and runs. Executables launched:", images)


def report(case, cmd, a, b, phase=None):
    x, y = [data[case, cmd, v] for v in (a, b)]
    assert x.keys() == y.keys() == set(range(1, 8 if a == "reread" or cmd == "empty" else 10))

    def metric(r):
        if phase == "reads":
            return sum(ns for hit, ns in r["reads"])/1e6
        return (r["stages"][phase] if phase else r["wall_ns"])/1e6

    xs, ys = [[metric(t[i]) for i in sorted(x)] for t in (x, y)]
    ds = [p-q for p, q in zip(xs, ys)]
    pct = med([100*(p-q)/p for p, q in zip(xs, ys)])
    print(f"{case:12} {cmd:5} {a:6} {b:6} {phase or 'wall':18} {med(xs):7.2f} {med(ys):7.2f}"
          f"  save {med(ds):7.2f} ms {pct:6.1f}% {sum(d>0 for d in ds)}/{len(ds)}")


def profile(case, cmd, mode):
    group = list(data[case, cmd, mode].values())
    cpu = med(r["cpu_us"]/1000 for r in group)
    ws = med(r["peak_ws"]/2**20 for r in group)
    cycles = med(r["cycles"]/1e6 for r in group)
    print(case, cmd, mode, f"CPU {cpu:.1f} ms {cycles:.0f} Mcycles peak {ws:.1f} MiB", group[0].get("work"))
    if cmd in ("build", "empty") and mode in ("all", "memo"):
        s = {k: med(r["stages"][k] for r in group)/1e6 for k in group[0]["stages"]}
        print(" ".join(f"{k} {v:.1f}" for k, v in sorted(s.items(), key=lambda x: -x[1])[:14]))
        def total(keys):
            return med(sum(r["stages"][k] for k in keys)/1e6 for r in group)
        keys = list(s)
        print("After link", round(total(keys[keys.index("return_link"):]), 1),
              "publish", round(total(keys[keys.index("read_pair"):keys.index("exit")]), 1))
        if mode == "memo":
            print("manifest hits, reads", set((sum(x for x, _ in r["reads"]), len(r["reads"])) for r in group))


for case in ["start", "tree511"]:
    for a, b in [("stock", "all"), ("scan", "index"), ("index", "std"), ("std", "share"), ("share", "all")]:
        report(case, "check", a, b)
    report(case, "build", "local", "all")
    report(case, "build", "reread", "memo")
    report(case, "build", "reread", "memo", "reads")
    report(case, "empty", "local", "memo")
    report(case, "empty", "reread", "memo")
    report(case, "empty", "reread", "memo", "reads")
    print("Empty-slot hits, reads", set((sum(x for x, _ in r["reads"]), len(r["reads"]))
                                        for r in data[case, "empty", "memo"].values()))
    for v in ["stock", "all"]:
        profile(case, "check", v)
    for v in ["local", "all", "memo"]:
        profile(case, "build", v)
    for v in ["local", "memo"]:
        profile(case, "empty", v)
for case in ["tree31", "tree127", "tree1023", "m3-demo-tests", "fan16", "fan128"]:
    report(case, "check", "std", "share")
for name, sizes, mode, phase in [("impl", [64, 256, 512, 1024], "bucket", "overlaps"),
                                ("forward", [64, 256, 512], "order", "constants_relayout"),
                                ("reverse", [64, 256, 512], "order", "constants_relayout")]:
    for n in sizes:
        case = name + str(n)
        report(case, "check", "share", mode)
        report(case, "check", "share", mode, phase)
    for v in ["share", mode]:
        profile(case, "check", v)
print("Counted runs, allocations / reallocations / allocated bytes / freed bytes")
for r in alloc:
    totals = list(map(sum, zip(*r["stages"].values())))
    print(r["case"], r["mode"], totals, "work", r["work"])
