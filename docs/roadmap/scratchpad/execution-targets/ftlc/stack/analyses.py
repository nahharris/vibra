"""Measure full checks. No diagnostics are suppressed."""
from bench import lab, workspace, run, invalid
import json
import random

dest = lab.parent / "runs-analyses"
dest.mkdir()
cases = ["start", "tree511", "impl1024", "plain256", "guard256", "open256", "refuted", "unknown", "limit"]
invalid.update(["refuted", "unknown", "limit", "open256"])
for case in cases:
    path = dest / case
    if case in cases[:3]:
        workspace(case, path)
        continue
    workspace("start", path)
    p = path / "src/app/main.vib"
    if case in ["plain256", "guard256", "open256"]:
        guard = {"plain256":"", "guard256":"ensures Ordered.greater(r 0i32) ",
                 "open256":"ensures Equatable.equal(r x) "}[case]
        value = "x" if case == "open256" else "1i32"
        code = "".join(f"fn f{i} takes {{x: I32}} returns r: I32 {guard}do return {value} endfn\n" for i in range(256))
    elif case == "limit":
        code = "fn guarded takes {x: I32} returns r: I32 requires f30(1i32) else 0i32 do return x endfn\n"
        code += "fn f0 takes {x: I32} returns r: Bool do return Ordered.greater(x 0i32) endfn\n"
        code += "".join(f"fn f{i} takes {{x: I32}} returns r: Bool do return Bool.and(f{i-1}(x) f{i-1}(x)) endfn\n" for i in range(1,31))
    elif case == "unknown":
        code = ("fn f takes {x: I32} returns r: I32 requires Ordered.greater(x 0i32) do return x endfn\n"
                "fn g takes {x: I32} returns r: I32 do return f(x) endfn\n")
    else:
        code = "fn f takes {x: I32} returns r: I32 ensures Ordered.greater(r 0i32) do return 0i32 endfn\n"
    p.write_bytes(p.read_bytes().replace(b"proc main", code.encode() + b"proc main"))

rng = random.Random(522)
with (dest / "analyses.jsonl").open("x", encoding="utf8") as f:
    for block in range(8):
        rng.shuffle(cases)
        for case in cases:
            row = run("dev", case, "full", block, dest / case, {}, "check")
            print(case, row["codes"][:2], row["stages"].get("contracts"), flush=True)
            f.write(json.dumps(row, separators=(",",":")) + "\n")
