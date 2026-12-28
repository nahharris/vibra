"""Compile once per setting, then time the existing million-iteration tail loop."""
from bench import lab, run, workspace, digest, resources
from variants import arms
import tempfile
import random
import json
import time
import subprocess
from pathlib import Path

dest = lab.parent / "runs-execution"
dest.mkdir()
path = dest / "loop"
workspace("tail-loop",path)
rng = random.Random(524)
with tempfile.TemporaryDirectory(dir=dest) as tmp, (dest / "execution.jsonl").open("x",encoding="utf8") as f:
    programs = {}
    for arm in ("base","single","speed","size","parallel"):
        stage = Path(tmp) / arm
        control = run("backend","tail-loop",arm,0,path,dict(arms[arm], LAB_SCRATCH=str(stage)), "lab-dev")
        image = stage / "pair/program.exe"
        h = digest(image.read_bytes())
        assert control["response"] == digest(('{"labImage": "sha256:' + h + '"}').encode())
        programs[arm] = (image, h)
    for block in range(6):
        order = list(programs)
        rng.shuffle(order)
        for arm in order:
            image, h = programs[arm]
            assert digest(image.read_bytes()) == h
            a = time.perf_counter_ns()
            with subprocess.Popen([image], stdout=subprocess.PIPE, stderr=subprocess.PIPE) as p:
                out, err = p.communicate(timeout=45)
                row = dict(case="tail-loop",arm=arm,block=block,image=h,exit=p.returncode,
                           wall_ns=time.perf_counter_ns()-a,stages={},**resources(p))
            assert p.returncode == 0 and not out and not err
            print(block,arm,row["wall_ns"]//1000000,flush=True)
            f.write(json.dumps(row,separators=(",",":")) + "\n")
            f.flush()
