from audit import load, report, same
from statistics import median

rows = load("dev", 48)
same(rows, "rc codes image exit io")
same([r for r in rows if r["rc"]], "response")
assert sum(r["rc"] != 0 for r in rows) == 14
for r in rows:
    if not r["rc"]:
        assert r["image"] and r["exit"] == (7 if r["case"] == "exit7" else 0)
        assert ("manifest" in r) == (r["arm"] == "build")
    else:
        assert r["codes"] and "image" not in r
report(rows, "build")
checks = load("analyses", 72)
same(checks, "rc codes response")
for case in sorted({r["case"] for r in checks}):
    group = [r for r in checks if r["case"] == case and r["block"]]
    assert len(group) == 7
    print(case, round(median(r["wall_ns"] for r in group)/1e6,2),
          *[round(median(r["stages"][key] for r in group)/1e6,2)
            for key in ("contracts","effects","bounds_cycles_depth")],
          sorted(set(group[0]["codes"])), len(group[0]["codes"]))
