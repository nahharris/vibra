"""Recompute all medians in milliseconds. Use Python 3.10+ with assertions on."""
import csv
from pathlib import Path
from statistics import median

assert __debug__
root = Path(__file__).resolve().parent


def load(name, blocks, modes):
    with (root / (name + ".csv")).open() as f:
        rows = list(csv.DictReader(f))
    cases = ["start", "tree511"] if name in ("resident", "devpairs") else ["start", "tree31", "tree127", "tree511"]
    expected = {(case, mode, block) for case in cases for mode in modes for block in range(blocks)}
    data = {}
    for r in rows:
        case, block = r["case"], int(r["block"])
        mode = "/".join(r[k] for k in ("phase", "mode", "arm") if k in r)
        key = (case, mode, block)
        assert key in expected and key not in data
        if name == "resident":
            assert int(r["exit"]) == block % 2
            assert sum(int(r[k]) for k in ("capture_ns", "prepare_ns", "execute_ns")) <= int(r["total_ns"])
        else:
            assert int(r.get("exit", 0)) == 0
        data[key] = r
    assert set(data) == expected
    for case in cases:
        def series(mode, col="ns"):
            return [int(data[case, mode, i][col]) / 1e6 for i in range(1, blocks)]
        if name in ("launch", "pairs"):
            for arm in (["control", "reader"] if name == "pairs" else [""]):
                assert len({(r["digest"], r["bytes"]) for r in rows
                            if r["case"] == case and r.get("arm", "") == arm}) == 1
        if name == "resident":
            for mode in modes:
                print(case, mode, [round(median(series(mode, col)), 3) for col in
                      ("capture_ns", "prepare_ns", "execute_ns", "total_ns")])
        elif name == "launch":
            print(case, [round(median(series(mode)), 3) for mode in modes])
        else:
            for prefix in (["existing/", "copy/"] if name == "pairs" else [""]):
                a, b = series(prefix+"control"), series(prefix+"reader")
                diffs = [x-y for x, y in zip(a, b)]
                saving = median(100*(1-y/x) for x, y in zip(a, b))
                print(case, prefix, *(round(x, 3) for x in (median(a), median(b), median(diffs), saving)),
                      sum(x > 0 for x in diffs), "of", len(a))


load("resident", 12, ["edit", "full", "hit"])
load("launch", 12, ["existing", "copy", "run"])
load("pairs", 12, ["existing/control", "existing/reader", "copy/control", "copy/reader"])
load("devpairs", 10, ["control", "reader"])
