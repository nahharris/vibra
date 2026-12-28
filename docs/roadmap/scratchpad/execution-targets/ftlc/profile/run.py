"""Run from the disposable tree. The third argument is an optional round count."""
import json
from pathlib import Path
import random
import subprocess
import sys

archive, lld = sys.argv[1:3]
samples = int(sys.argv[3]) if len(sys.argv) > 3 else 7
exe = Path("target/release/examples/profile.exe").resolve()
rng = random.Random(1042)
checks = {}


def run(case, edits, link=False, mode="index"):
    args = [exe, archive, mode, case, str(edits)]
    if link:
        args.append(lld)
    p = subprocess.run(args, capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr)
    rows = [json.loads(line) for line in p.stdout.splitlines()]
    assert len(rows) == (1+2*edits if edits else 2)
    for r in rows:
        r["mode"] = mode
        key = (case, r["exit"])
        assert checks.setdefault(key, r["object_sha256"]) == r["object_sha256"]
    return rows, [json.loads(s) for s in p.stderr.splitlines() if s.startswith("{")]


def save(f, row):
    print(json.dumps(row, separators=(",", ":")), file=f, flush=True)


with open("stages.jsonl", "w") as f:
    for n in range(samples+1):
        cases = ["start", "m3-demo-tests", "array-fold", "tree31", "tree127", "tree255", "tree511", "tree1023"]
        rng.shuffle(cases)
        for case in cases:
            modes = ["index", "scan"] if case in ("start", "tree511", "m3-demo-tests") else ["index"]
            rng.shuffle(modes)
            for mode in modes:
                for row in run(case, 0, mode=mode)[0]:
                    save(f, row | {"round": n})
with open("edits.jsonl", "w") as f:
    for row in run("tree511", 12)[0]:
        save(f, row)
    assert checks["tree511", 0] != checks["tree511", 1]
with open("links.jsonl", "w") as f:
    for n in range(samples+1):
        for case in ("start", "tree511"):
            _, rows = run(case, 0, True)
            assert len(rows) == 2
            for row in rows:
                save(f, row | {"case": case, "round": n})
