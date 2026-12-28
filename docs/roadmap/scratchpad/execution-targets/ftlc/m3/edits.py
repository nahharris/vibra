"""Change the same slot between publishes to exercise misses on previous bytes."""
from collect import root, trial, out, runs
import json
import shutil

with (out / "changes.jsonl").open("x", encoding="utf-8") as f:
    for mode in ["reread", "memo"]:
        path = root / "changed"
        if mode == "memo":
            path.rename(root / "control_history")
        path.mkdir()
        shutil.copyfile(root / "start/project.vibon", path / "project.vibon")
        source = path / "src/app/main.vib"
        source.parent.mkdir(parents=True)
        for i, case in enumerate(["start", "exit7", "type", "exit7", "start"]):
            source.write_bytes((root / case / "src/app/main.vib").read_bytes())
            row = trial(case, "build", mode, i, workspace=path)
            row["step"] = i
            f.write(json.dumps(row, separators=(",", ":")) + "\n")
            print(mode, case, row.get("exit"), row.get("codes"), [hit for hit, _ in row.get("reads", [])])
