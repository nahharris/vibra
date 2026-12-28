"""Each public build starts with no published generations. Keep every result."""
from collect import root, trial, out
import json
import random
import shutil

rng = random.Random(521)
with (out / "empty.jsonl").open("x", encoding="utf-8") as f:
    for block in range(8):
        cases = ["start", "tree511"]
        rng.shuffle(cases)
        for case in cases:
            modes = ["local", "reread", "memo"]
            rng.shuffle(modes)
            for mode in modes:
                path = root / f"empty-{case}-{mode}-{block}"
                path.mkdir()
                shutil.copytree(root / case / "src", path / "src")
                shutil.copyfile(root / case / "project.vibon", path / "project.vibon")
                assert not (path / ".vibra-build").exists()
                row = trial(case, "build", mode, block, workspace=path)
                print(case, mode, block, row["wall_ns"], flush=True)
                f.write(json.dumps(row, separators=(",", ":")) + "\n")
                f.flush()
