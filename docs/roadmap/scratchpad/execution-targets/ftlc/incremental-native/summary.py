"""Check the raw records and print paired emission medians."""
import csv
from pathlib import Path
from statistics import median

with Path(__file__).with_name("timings.csv").open(encoding="utf-8-sig") as stream:
    rows = list(csv.DictReader(stream))

assert len(rows) == 2 * 17 * 3
for case in ("start", "tree511"):
    blocks = []
    for n in range(17):
        group = [r for r in rows if r["case"] == case and int(r["block"]) == n]
        assert len(group) == 3 and all(int(r["version"]) == n % 2 for r in group)
        assert len({(r["functions"], r["bytes"]) for r in group}) == 1
        measurements = {r["arm"]: int(r["emit_ns"]) / 1e6 for r in group}
        assert measurements.keys() == {"full", "fill", "edit"}
        assert min(measurements.values()) > 0
        if n:
            blocks.append(measurements)
    print(case, "functions", group[0]["functions"])
    for arm in ("full", "fill", "edit"):
        saved = [b["full"] - b[arm] for b in blocks]
        reductions = [100 * (1 - b[arm] / b["full"]) for b in blocks]
        print(arm, "ms", round(median(b[arm] for b in blocks), 3),
              "saved ms", round(median(saved), 3),
              "saved %", round(median(reductions), 1),
              "wins", sum(t > 0 for t in saved))
