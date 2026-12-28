"""Fresh processes. Run from the disposable tree after building probe."""
import csv
import json
import os
from pathlib import Path
import random
import subprocess
import sys

ftlc, archive, lld = sys.argv[1:]
rng = random.Random(401)
env = {k: v for k, v in os.environ.items() if not k.upper().startswith("FTLC_")}
cases = ["start", "tree31", "tree511"]
arms = {
    "default": ["-O3"],
    "one": ["-O3", "-j", "1"],
    "six": ["-O3", "-j", "6"],
    "plain": ["-O0"],
    "source": ["-O3"],
    "vibra": [],
}
exe = Path("case.exe").resolve()
with open("fresh.csv", "w", newline="") as f:
    out = csv.writer(f)
    out.writerow("case,round,arm,lex_us,parse_us,lower_us,opt_emit_us,write_us,total_us,prepare_us".split(","))
    for n in range(12):
        order = [(case, arm) for case in cases for arm in arms]
        rng.shuffle(order)
        for case, arm in order:
            if arm == "vibra":
                p = subprocess.run([Path("target/release/examples/probe.exe").resolve(), archive, lld, "fresh", case],
                                   capture_output=True, text=True, check=True)
                prepare, total = p.stdout.strip().split(",")
                out.writerow([case, n, arm, "", "", "", "", "", total, prepare])
            else:
                exe.unlink(missing_ok=True)
                e = env | ({"FTLC_LIBIMAGE": "missing.img"} if arm == "source" else {})
                p = subprocess.run([ftlc, "--cache=off", "--time=json", *arms[arm], case + ".c", "-o", exe.name],
                                   capture_output=True, text=True, check=True, env=e)
                t = json.loads(p.stderr)
                subprocess.run([exe], check=True, timeout=10)
                out.writerow([case, n, arm, *(round(t[k]*1e6) for k in
                              ("lex", "parse", "lower", "optimize", "codegen", "total")), ""])
        f.flush()
for case in cases:
    subprocess.run([ftlc, "--cache=off", "-O3", "--facts=" + case + ".json",
                    case + ".c", "-o", exe.name], env=env, check=True)
    subprocess.run([exe], check=True, timeout=10)
    funcs = [v for v in json.loads(Path(case + ".json").read_text())["functions"] if not v["runtime"]]
    print(case, len(funcs), sum(v["code_bytes"] for v in funcs), sum(len(v["inlined"]) for v in funcs))
