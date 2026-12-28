"""Windows only. Fresh projects, two release system archives, the same release CLI."""
import csv
import hashlib
import json
import random
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

base, experiment, inputs, output = (Path(p).resolve() for p in sys.argv[1:])
assert __debug__ and base.read_bytes() == experiment.read_bytes()
rng = random.Random(530)
with output.open("x", newline="", encoding="utf8") as raw:
    rows = csv.writer(raw, lineterminator="\n")
    rows.writerow(["case", "block", "mode", "arm", "ns", "bytes", "digest", "exit"])
    for case in ("start", "tree31", "tree127", "tree511"):
        with tempfile.TemporaryDirectory(dir=output.parent) as parent:
            work = Path(parent).resolve()
            images = {}
            for arm, cli in [("control", base), ("reader", experiment)]:
                root = work / arm
                shutil.copytree(inputs / case / "src", root / "src")
                shutil.copyfile(inputs / case / "project.vibon", root / "project.vibon")
                response = json.loads(subprocess.check_output(
                    [cli, "--format", "json", "build"], cwd=root, timeout=60))
                payload = response["payload"]
                image = (root / payload["executable"]).resolve()
                assert image.is_relative_to(root / ".vibra-build") and image.name == "program.exe"
                data = image.read_bytes()
                digest = hashlib.sha256(data).hexdigest()
                assert payload["artifactIdentity"] == "sha256:" + digest
                if arm == "control":
                    semantic = payload["semanticIdentity"]
                assert payload["semanticIdentity"] == semantic
                images[arm] = (image, data, digest)
            for block in range(12):
                jobs = [(mode, arm) for mode in ("existing", "copy") for arm in images]
                rng.shuffle(jobs)
                for mode, arm in jobs:
                    image, data, digest = images[arm]
                    if mode == "copy":
                        image = work / f"{arm}{block}.exe"
                        image.write_bytes(data)
                    start = time.perf_counter_ns()
                    p = subprocess.run([image], cwd=work, capture_output=True, timeout=60)
                    duration = time.perf_counter_ns() - start
                    assert p.returncode == 0 and not p.stdout and not p.stderr, p
                    rows.writerow([case, block, mode, arm, duration, len(data), digest, p.returncode])
                    if mode == "copy":
                        image.unlink()
            raw.flush()
            print(case, flush=True)
