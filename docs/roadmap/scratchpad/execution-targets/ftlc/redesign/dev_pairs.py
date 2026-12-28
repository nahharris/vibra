"""Measure the two matching vibra-dev installations with the generated fixtures."""
import csv
import random
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path
base, fast, inputs, output = (Path(p).resolve() for p in sys.argv[1:])
assert __debug__ and base.read_bytes() == fast.read_bytes()
rng = random.Random(531)
with output.open("x", newline="", encoding="utf8") as raw:
    rows = csv.writer(raw, lineterminator="\n")
    rows.writerow(["case", "block", "arm", "ns", "exit"])
    for block in range(10):
        for case in ("start", "tree511"):
            with tempfile.TemporaryDirectory(dir=output.parent) as parent:
                work = Path(parent).resolve()
                shutil.copytree(inputs / case / "src", work / "src")
                shutil.copyfile(inputs / case / "project.vibon", work / "project.vibon")
                arms = [("control", base), ("reader", fast)]
                rng.shuffle(arms)
                for arm, dev in arms:
                    start = time.perf_counter_ns()
                    p = subprocess.run([dev], cwd=work, capture_output=True, timeout=60)
                    duration = time.perf_counter_ns() - start
                    assert p.returncode == 0 and not p.stdout and not p.stderr, p
                    assert not (work / ".vibra-build").exists()
                    rows.writerow([case, block, arm, duration, p.returncode])
            raw.flush()
