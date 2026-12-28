"""Read the raw JSON lines from the current directory. Timing fields are microseconds."""
from collections import defaultdict
from pathlib import Path
import json
import re
from statistics import median


def read(name):
    path = Path(name + ".jsonl")
    if path.exists():
        yield from map(json.loads, path.read_text().splitlines())


def values(rows, key):
    return [r[key] for _, r in sorted(rows.items())]


def table(rows, cols):
    print(" ".join(str(median(values(rows,k))) if k in ("calls", "functions", "misses")
                   else f"{median(values(rows,k))/1000:.2f}" for k in cols.split()))


def compare(control, test, field):
    assert sorted(control) == sorted(test)
    pairs = list(zip(values(control, field), values(test, field)))
    diff = [x-y for x, y in pairs]
    print(field, f"{median(diff)/1000:.2f} ms saved, {median([100*(x-y)/x for x,y in pairs]):.1f}%,",
          f"{sum(d>0 for d in diff)}/{len(diff)} wins")


checks = {}
stages = defaultdict(dict)
edits = defaultdict(dict)
for file, target in (("stages", stages), ("edits", edits)):
    for r in read(file):
        case, n, arm, mode = r["case"], r["round"], r["arm"], r["mode"]
        assert checks.setdefault((case, r["exit"]), r["object_sha256"]) == r["object_sha256"]
        if not n or (file=="edits" and n==1):
            continue
        m = r["metrics"]
        m["stdlib"] = sum(v for k, v in m.items() if k.startswith("std_"))
        m["project"] = m["prepare"]-m["stdlib"]-m["capture"]
        m["bodies"] = m["bodies_first"] + m["bodies_final"]
        m["local_parse"] = m["resolve_parse"] + m["parse"]
        m["before_link"] = m["total"] - m["link"]
        m["registry_phases"] = sum(m.get(k,0) for k in (
            "std_manifest_rows", "std_external", "std_function_headers", "function_headers"))
        key = (case, arm, mode) if file=="stages" else arm
        assert n not in target[key]
        target[key][n] = m

cols = "calls registry_phases capture stdlib project prepare lower verify emit object linker link total"
print(cols)
for key,rows in sorted(stages.items()):
    print(*key, len(rows), end=" ")
    table(rows, cols)
    if key[2]=="scan":
        other = stages.get((key[0], key[1], "index"))
        if other and other.keys()==rows.keys():
            for k in ("prepare", "total"):
                compare(rows, other, k)

cols = "local_parse paths bodies_first bodies_final bodies contracts overlaps assemble translate backend define"
print(cols)
for (case, arm, mode), rows in sorted(stages.items()):
    if arm=="warm" and mode=="index":
        print(case, end=" ")
        table(rows, cols)

if edits:
    cols = "functions misses prepare lower verify translate lookup backend define emit object before_link link total"
    print(cols)
    for arm, rows in sorted(edits.items()):
        print(arm, end=" ")
        table(rows, cols)
    for k in ("emit", "object", "before_link", "total"):
        compare(edits["full"], edits["memo"], k)
    assert checks["tree511", 0] != checks["tree511", 1]

links = defaultdict(list)
for r in read("links"):
    if r["round"] and r["arm"]=="fresh":
        links[r["case"]].append(r)
for case, rows in links.items():
    print(case, "images", len({r["image"] for r in rows}), "wall ms", median(r["lld_us"] for r in rows)/1000)
    phases = defaultdict(list)
    for r in rows:
        for key, ms in re.findall(r"^\s*([^:\n]+):\s+(\d+) ms", r["report"], re.M):
            phases[key].append(int(ms))
    print({k:median(v) for k,v in phases.items()})
