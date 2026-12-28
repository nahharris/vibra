"""Fresh slots. Windows x64 only. Run from the disposable lab after M3."""
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
import time

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parent / "m3"))
from collect import digest, resources, root, invalid

lab = Path.cwd().resolve()
assert __debug__ and (lab / "tree.tar").is_file() and not (lab / ".git").exists()


def workspace(case, path):
    source = root / ("start" if case == "filtered" else case)
    path.mkdir()
    shutil.copytree(source / "src", path / "src")
    project = (source / "project.vibon").read_bytes()
    if case == "filtered":
        other = path / "src/other"
        other.mkdir()
        shutil.copyfile(source / "src/app/main.vib", other / "main.vib")
        project = project.replace(b"}]\n  dependencies", b"} {name: @other kind: @bin root: \"src/other\" entry: @other.main.main effects: [] grants: [:]}]\n  dependencies")
        assert b"@other" in project
    (path / "project.vibon").write_bytes(project)


def run(binary, case, arm, block, path, flags, cmd="build"):
    env = {k:v for k,v in os.environ.items() if not k.startswith(("PROBE_", "LAB_"))}
    env.update(PROBE_INDEX="1", PROBE_SHARE="all", PROBE_BUCKET="1", PROBE_ORDER="1", PROBE_MANIFEST="1")
    env.update(flags)
    exe = lab.parent / binary / "vibra.exe"
    args = [exe, "--format", "json", "--workspace", path, cmd]
    if case == "filtered":
        args.append("@app")
    start = time.perf_counter_ns()
    with subprocess.Popen(args, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as p:
        stdout, stderr = p.communicate(timeout=60)
        row = dict(case=case, arm=arm, block=block, wall_ns=time.perf_counter_ns()-start,
                   rc=p.returncode, **resources(p))
    stages = {}
    for line in stderr.decode().splitlines():
        tag, key, *v = line.split()
        if tag == "SPAN":
            stages[key] = stages.get(key, 0) + int(v[0])
        elif tag == "LAB":
            row[key] = int(v[0]) if v[0].isdigit() else v[0]
        else:
            assert tag in ("WORK", "READ"), line
    row["stages"] = stages
    record = json.loads(stdout)
    if cmd == "lab-dev" and case not in invalid:
        assert set(record) == {"labImage"} and not p.returncode
        row.update(codes=[], response=digest(json.dumps(record, sort_keys=True).encode()))
        return row
    row["codes"] = [d["code"] for d in record["diagnostics"]]
    slot = path / ".vibra-build"
    if case in invalid:
        assert row["codes"] and record["result"] == "@command.diagnostics" and p.returncode
        assert not slot.exists()
    else:
        assert record["result"] == "@command.ok" and not p.returncode, str(record)[:500]
        if cmd == "build":
            payload = record["payload"]
            image = (path / payload["executable"]).resolve()
            assert image.is_relative_to(slot) and image.name == "program.exe"
            row["image"] = digest(image.read_bytes())
            assert payload["artifactIdentity"] == "sha256:" + row["image"]
            manifest = image.with_name("program.build.vibon").read_bytes()
            row["manifest"] = digest(manifest)
            row["semantic"] = payload["semanticIdentity"]
            payload["executable"] = "GENERATION/program.exe"
            run_image(image, row)
    row["response"] = digest(json.dumps(record, sort_keys=True).encode())
    return row


def run_image(image, row):
    start = time.perf_counter_ns()
    p = subprocess.run([image], capture_output=True, timeout=45)
    row.update(exit=p.returncode, run_ns=time.perf_counter_ns()-start,
               io=[digest(p.stdout), digest(p.stderr)], image_size=image.stat().st_size)
    assert p.returncode == (7 if row["case"] == "exit7" else 0) and not p.stdout and not p.stderr


def measure(name, cases, arms, blocks, runner, extras=()):
    dest = lab.parent / ("runs-" + name)
    dest.mkdir()
    rng = random.Random(520)
    with (dest / (name + ".jsonl")).open("x", encoding="utf8") as f:
        for block in range(blocks):
            order = list(cases) + (list(extras) if not block else [])
            rng.shuffle(order)
            for case in order:
                variants = list(arms)
                rng.shuffle(variants)
                for arm in variants:
                    path = dest / f"{case}-{block}-{arm}"
                    workspace(case, path)
                    row = runner(case, arm, block, path, arms[arm])
                    f.write(json.dumps(row, separators=(",", ":")) + "\n")
                    f.flush()
                    print(block, case, arm, round(row["wall_ns"]/1e6), flush=True)


if __name__ == "__main__":
    arms = {"serial": {}, "reuse": {"LAB_RETAIN":"1"}, "overlap": {"LAB_OVERLAP":"1"},
            "both": {"LAB_RETAIN":"1", "LAB_OVERLAP":"1"}}
    measure("schedule", ["start", "tree511"], arms, 8, lambda *args: run("schedule", *args),
            ["filtered", "exit7", "duplicate", "type"])
