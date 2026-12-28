"""Recompute medians and round-paired effects from any of the three raw files."""
import csv
from collections import defaultdict
from pathlib import Path
from statistics import median


def ms(x):
    return f"{x/1000:.2f}"


def report(path, contrasts, fields):
    if not Path(path).exists():
        return
    cases = defaultdict(lambda: defaultdict(dict))
    with open(path, newline="") as f:
        for row in csv.DictReader(f):
            n = int(row["round"])
            if not n:
                continue
            arm = row.get("arm") or row["linker"] + row["workers"]
            assert n not in cases[row["case"]][arm]
            cases[row["case"]][arm][n] = {k: int(v) for k, v in row.items() if k.endswith("_us") and v}
    print(path, "medians in ms", *fields)
    for case, arms in cases.items():
        print(case)
        for arm, runs in sorted(arms.items()):
            assert set(runs) == set(range(1, 12))
            print(arm, *(ms(median(r[k] for r in runs.values())) if k in runs[1] else "-" for k in fields))
        for a, b, key in contrasts:
            pairs = [(arms[a][n][key], arms[b][n][key]) for n in range(1, 12)]
            saved = sorted(x-y for x, y in pairs)
            print(a, "to", b, key, "paired ms saved", ms(median(saved)),
                  "range of central 7", ms(saved[2]), ms(saved[8]),
                  "wins", sum(v > 0 for v in saved),
                  "paired %", round(median(100*(x-y)/x for x, y in pairs), 1))


report("fresh.csv", [("source", "default", "total_us"), ("one", "six", "total_us")],
       ["lex_us", "parse_us", "lower_us", "opt_emit_us", "write_us", "total_us", "prepare_us"])
report("paired.csv", [("msvc0", "msvc6", "emit_us"), ("msvc0", "msvc6", "total_us"),
                      ("msvc0", "lld0", "link_us"), ("msvc0", "lld0", "total_us"),
                      ("msvc0", "lld6", "total_us")],
       ["prepare_us", "lower_us", "verify_us", "metadata_us", "emit_us", "object_us", "link_us", "total_us"])
report("reuse.csv", [("control", "reuse", k) for k in ("first_us", "again_us")], ["first_us", "again_us"])
report("combined.csv", [("control", "msvc", "total_us"), ("control", "lld", "total_us")],
       ["prepare_us", "object_us", "link_us", "total_us"])
