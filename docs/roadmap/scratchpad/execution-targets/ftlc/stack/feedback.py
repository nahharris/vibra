"""Compare full and explicitly incomplete checks of the exact same workspaces."""
from bench import lab, root, resources, digest, invalid
from pathlib import Path
import json
import os
import random
import subprocess
import time

dest = lab.parent / "runs-feedback"
dest.mkdir()
cases = ["start", "tree511", "plain256", "guard256", "open256", "refuted", "unknown", "limit"]
rng = random.Random(523)
env = {k:v for k,v in os.environ.items() if not k.startswith(("PROBE_", "LAB_"))}
env.update(PROBE_INDEX="1", PROBE_SHARE="all", PROBE_BUCKET="1", PROBE_ORDER="1")
with (dest / "feedback.jsonl").open("x", encoding="utf8") as f:
    for block in range(6):
        rng.shuffle(cases)
        for case in cases:
            wd = lab.parent / "runs-analyses" / case
            arms = ["check","lab-feedback"]
            rng.shuffle(arms)
            for arm in arms:
                args = [lab.parent / "feedback/vibra.exe", "--format", "json", "--workspace", wd, arm]
                start = time.perf_counter_ns()
                with subprocess.Popen(args, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as p:
                    stdout, stderr = p.communicate(timeout=60)
                    row = dict(case=case, arm=arm, block=block, wall_ns=time.perf_counter_ns()-start,
                               rc=p.returncode, **resources(p), stages={})
                for line in stderr.decode().splitlines():
                    tag, key, ns, *_ = line.split()
                    if tag == "SPAN":
                        row["stages"][key] = row["stages"].get(key,0) + int(ns)
                record = json.loads(stdout)
                if arm == "lab-feedback":
                    assert p.returncode == 80 and record["complete"] is False and record["runnable"] is False
                    assert record["deferred"] == ["constant guard folding"] and "result" not in record
                else:
                    assert bool(p.returncode) == (case in ["refuted", "unknown", "limit", "open256"])
                assert not (wd / ".vibra-build").exists()
                row["diagnostics"] = digest(json.dumps(record["diagnostics"],sort_keys=True).encode())
                row["revision"] = record["workspaceRevision"]
                row["codes"] = [d["code"] for d in record["diagnostics"]]
                f.write(json.dumps(row,separators=(",",":")) + "\n")
                f.flush()
                print(block,case,arm,row["codes"][:1],row["wall_ns"]//1000000,flush=True)

# The same binary must still refuse the runnable development request.
from dev import development
invalid.add("limit")
control = development("feedback", "limit", "dev", 0, lab.parent / "runs-analyses/limit", {})
assert control["codes"] == ["@tool.limitExceeded"]
(dest / "control.jsonl").write_text(json.dumps(control) + "\n")
