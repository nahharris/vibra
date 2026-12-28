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
assert __debug__ and mode in ("session", "edit", "native", "worker", "stack", "edited-run", "direct")
rng = random.Random(533)
with output.open("x", newline="", encoding="utf8") as f:
    rows = csv.writer(f, lineterminator="\n")
    rows.writerow(["case","block","arm","request","ns","exit","reused"])
    for case in (sys.argv[8:] or ["start","tree511"]):
        assert case in ("start","tree31","tree127","tree511","tree1023")
        with tempfile.TemporaryDirectory(dir=output.parent) as path, ExitStack() as stack:
            root = Path(path)
            shutil.copytree(fixtures / case / "src", root / "src")
            shutil.copyfile(fixtures / case / "project.vibon", root / "project.vibon")
            file = root / "src/app/main.vib"
            original = file.read_bytes()
            if case=="start":
                changed = original.replace(b"0u8", b"1u8")
            else:
                leaf = int(case[4:])
                changed = original.replace(f"x {leaf}u64".encode(), f"x {leaf-1}u64".encode())
            assert changed != original
            servers = {}
            for arm, exe in (("parent", parent),("current", current)):
                if mode in ("session","stack","edited-run") and arm=="parent":
                    continue
                servers[arm] = stack.enter_context(subprocess.Popen(
                    [exe, "--session", "@app"], cwd=root, stdin=subprocess.PIPE, stdout=subprocess.PIPE))
            for block in range(int(sys.argv[6]) + 1 if len(sys.argv) > 6 else 12):
                expected = 0 if mode=="session" else block%2
                if block:
                    if mode!="session":
                        file.write_bytes(changed if expected else original)
                order = ["parent", "current"]
                # Optional counterbalance for noisy short requests. Reverse
                # order for the second pair in each randomized two-pair block.
                if sys.argv[7:8] == ["balanced"] and block:
                    if block % 2:
                        reverse = rng.choice((True, False))
                    if reverse == bool(block % 2):
                        order.reverse()
                else:
                    rng.shuffle(order)
                revisions = set()
                for arm in order:
                    if arm in servers:
                        server = servers[arm]
                        operation = "interpret" if mode in ("edit","session","edited-run") else "native"
                        if mode=="direct" or (mode in ("worker","stack") and arm=="current"):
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
                        operation = "development" if mode=="stack" else "run"
                        argv = [parent,"@app"] if mode=="stack" else [parent,"run","@app"]
                        if mode=="edited-run":
                            argv = [parent,"--format","json","run","@app"]
                        start = time.perf_counter_ns()
                        p = subprocess.run(argv, cwd=root, capture_output=True, timeout=60)
                        elapsed = time.perf_counter_ns()-start
                        if mode=="edited-run":
                            reply = json.loads(p.stdout)
                            assert p.returncode == (6 if expected else 0) and not p.stderr, p
                            assert reply["payload"]["applicationCode"] == expected, reply
                            assert not reply["diagnostics"] and reply["payload"]["trap"] is None
                            revisions.add(reply["workspaceRevision"])
                        else:
                            assert p.returncode==expected and not p.stdout and not p.stderr, p
                        reused = False
                    rows.writerow([case,block,arm,operation,elapsed,expected,int(reused)])
                assert len(revisions)==1 and not (root/".vibra-build").exists()
                f.flush()
            for server in servers.values():
                server.stdin.close()
                assert server.wait(timeout=20)==0
