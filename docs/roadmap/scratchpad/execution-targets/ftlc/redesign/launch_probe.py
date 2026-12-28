"""Windows. Only run with the trusted stack release CLI and generated projects."""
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

cli, inputs, output = (Path(p).resolve() for p in sys.argv[1:])
assert __debug__
rng = random.Random(529)
with output.open("x", newline="", encoding="utf8") as raw:
    rows = csv.writer(raw, lineterminator="\n")
    rows.writerow(["case", "block", "mode", "ns", "bytes", "digest"])
    for case in ("start", "tree31", "tree127", "tree511"):
        with tempfile.TemporaryDirectory(dir=output.parent) as parent:
            work = Path(parent).resolve()
            shutil.copytree(inputs / case / "src", work / "src")
            shutil.copyfile(inputs / case / "project.vibon", work / "project.vibon")
            response = json.loads(subprocess.check_output(
                [cli, "--format", "json", "build"], cwd=work, timeout=60))
            payload = response["payload"]
            image = (work / payload["executable"]).resolve()
            assert image.is_relative_to(work / ".vibra-build") and image.name == "program.exe"
            data = image.read_bytes()
            digest = hashlib.sha256(data).hexdigest()
            assert payload["artifactIdentity"] == "sha256:" + digest
            for block in range(12):
                modes = ["existing", "copy", "run"]
                rng.shuffle(modes)
                for mode in modes:
                    cmd = [image]
                    if mode == "copy":
                        new = work / f"copy{block}.exe"
                        new.write_bytes(data)
                        cmd = [new]
                    if mode == "run":
                        cmd = [cli, "run"]
                    start = time.perf_counter_ns()
                    p = subprocess.run(cmd, cwd=work, capture_output=True, timeout=60)
                    duration = time.perf_counter_ns() - start
                    assert p.returncode == 0 and not p.stdout and not p.stderr, p
                    rows.writerow([case, block, mode, duration, len(data), digest])
                    if mode == "copy":
                        new.unlink()
            raw.flush()
            print(case, flush=True)
