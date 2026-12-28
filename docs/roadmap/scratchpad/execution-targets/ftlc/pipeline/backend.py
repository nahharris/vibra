"""Compare release backend probes for two independent builds."""
import csv
import random
import subprocess
import sys
import tempfile
from contextlib import ExitStack
from pathlib import Path
from statistics import median

old, new, fixtures, output = [Path(v).resolve() for v in sys.argv[1:]]
rng = random.Random(544)
with tempfile.TemporaryDirectory() as temp, output.open("x", newline="", encoding="utf8") as f:
    writer = csv.writer(f, lineterminator="\n")
    writer.writerow(["case", "block", "arm", "verify", "emit"])
    for count in (31, 127, 511, 1023):
        case = f"tree{count}"
        with ExitStack() as stack:
            probes = {}
            for arm, exe in (("parent", old), ("current", new)):
                p = stack.enter_context(subprocess.Popen(
                    [exe, fixtures/case, Path(temp)/(case+arm), str(count)],
                    text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE))
                assert p.stdout.readline().strip() == "ready"
                probes[arm] = p
            for version in ("0.obj", "1.obj"):
                a, b = [(Path(temp)/(case+arm)/version).read_bytes() for arm in probes]
                assert a == b, (case, version)
            samples = {arm: [] for arm in probes}
            for block in range(61):
                if block == 0 or block%2:
                    order = list(probes)
                    rng.shuffle(order)
                else:
                    order.reverse()
                for arm in order:
                    p = probes[arm]
                    print(block, file=p.stdin, flush=True)
                    values = list(map(int, p.stdout.readline().strip().split(",")))
                    assert len(values) == 2 and min(values)>0
                    writer.writerow([case, block, arm, *values])
                    if block:
                        samples[arm].append(values)
            for p in probes.values():
                p.stdin.close()
                assert p.wait(timeout=20)==0
            for index, stage in enumerate(("verify", "emit")):
                a,b = [[pair[index]/1e6 for pair in s] for s in samples.values()]
                print(case,stage,round(median(a),3),round(median(b),3),sum(x>y for x,y in zip(a,b)))
