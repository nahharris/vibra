"""Paired fresh process trials for the standard-library syntax experiment."""
import csv
from pathlib import Path
import random
import subprocess
import sys

archive, lld = sys.argv[1:]
rng = random.Random(887)
probe = Path("target/release/examples/probe.exe").resolve()
controls = {}
with open("reuse.csv", "w", newline="") as f:
    out = csv.writer(f)
    out.writerow("case,round,arm,first_us,again_us,object_sha256,document_sha256,counters_sha256".split(","))
    for n in range(12):
        cases = ["start", "tree511", "effectful-walk", "array-fold"]
        rng.shuffle(cases)
        for case in cases:
            arms = ["control", "reuse"]
            rng.shuffle(arms)
            for arm in arms:
                p = subprocess.run([probe, archive, lld, arm, case], text=True, capture_output=True)
                if p.returncode:
                    raise RuntimeError(p.stderr)
                first, again, *hashes = p.stdout.strip().split(",")
                assert len(hashes) == 3 and controls.setdefault(case, hashes) == hashes
                out.writerow([case, n, arm, first, again, *hashes])
            f.flush()
