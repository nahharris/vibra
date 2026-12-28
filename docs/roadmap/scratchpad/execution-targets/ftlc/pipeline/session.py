"""Compare two release versions using only trusted generated, grant-free fixtures."""
import csv
import json
import random
import shutil
import subprocess
import sys
import tempfile
import time
from contextlib import ExitStack
from pathlib import Path

parent, current, fixtures, output = (Path(arg).resolve() for arg in sys.argv[1:5])
mode = sys.argv[5]
assert __debug__ and mode in ("session", "edit", "native", "worker")
rng = random.Random(533)
with output.open("x", newline="", encoding="utf8") as f:
    rows = csv.writer(f, lineterminator="\n")
    rows.writerow(["case","block","arm","request","ns","exit","reused"])
    for case in ("start","tree511"):
        with tempfile.TemporaryDirectory(dir=output.parent) as path, ExitStack() as stack:
            root = Path(path)
            shutil.copytree(fixtures / case / "src", root / "src")
            shutil.copyfile(fixtures / case / "project.vibon", root / "project.vibon")
            file = root / "src/app/main.vib"
            original = file.read_bytes()
            changed = original.replace(b"0u8", b"1u8") if case=="start" else original.replace(b"x 511u64", b"x 510u64")
            assert changed != original
            servers = {}
            for arm, exe in (("parent", parent),("current", current)):
                if mode == "session" and arm=="parent":
                    continue
                servers[arm] = stack.enter_context(subprocess.Popen(
                    [exe, "--session", "@app"], cwd=root, stdin=subprocess.PIPE, stdout=subprocess.PIPE))
            for block in range(int(sys.argv[6]) + 1 if len(sys.argv) > 6 else 12):
                expected = 0 if mode=="session" else block%2
                if block:
                    if mode!="session":
                        file.write_bytes(changed if expected else original)
                order = ["parent", "current"]
                rng.shuffle(order)
                revisions = set()
                for arm in order:
                    if arm in servers:
                        server = servers[arm]
                        operation = "interpret" if mode in ("edit","session") else "native"
                        if mode=="worker" and arm=="current":
                            operation = "worker"
                        cmd = (operation+"\n").encode()
                        start = time.perf_counter_ns()
                        server.stdin.write(cmd)
                        server.stdin.flush()
                        line = server.stdout.readline()
                        elapsed = time.perf_counter_ns()-start
                        response = json.loads(line)
                        assert response["ok"] and response["exit"]==expected, response
                        reused = response["reused"]
                        assert reused == (mode=="session" and block>0)
                        revisions.add(response["revision"])
                    else:
                        operation = "run"
                        start = time.perf_counter_ns()
                        p = subprocess.run([parent, "run", "@app"], cwd=root, capture_output=True, timeout=60)
                        elapsed = time.perf_counter_ns()-start
                        assert p.returncode==0 and not p.stdout and not p.stderr, p
                        reused = False
                    rows.writerow([case,block,arm,operation,elapsed,expected,int(reused)])
                assert len(revisions)==1 and not (root/".vibra-build").exists()
                f.flush()
            for server in servers.values():
                server.stdin.close()
                assert server.wait(timeout=20)==0
