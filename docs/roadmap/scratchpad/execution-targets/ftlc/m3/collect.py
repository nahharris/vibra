"""Windows x64. Run from tmp/lab, where setup.py and fixtures.py ran."""
from pathlib import Path
import ctypes as c
import hashlib
import json
import os
import random
import subprocess
import sys
import time

assert not Path(".git").exists() and Path("tree.tar").is_file() and __debug__
root = Path("examples/m2-baseline").resolve()
kernel = c.WinDLL("kernel32", use_last_error=True)
u64 = c.c_uint64
out = Path("../measure")
out.mkdir(exist_ok=True)
modes = {"stock": "", "local": "", "scan": "", "index": "i", "std": "is",
         "share": "ia", "bucket": "iab", "order": "iao", "all": "iabo",
         "reread": "iabo", "memo": "iabom"}
invalid = {"duplicate", "syntax", "type", "missing", "signature", "cycle", "conversion"}
runs = {}
digest = lambda data: hashlib.sha256(data).hexdigest()


def resources(proc):
    h = c.c_void_p(int(proc._handle))
    times = [u64() for i in range(4)]
    cycles = u64()
    # PROCESS_MEMORY_COUNTERS as two DWORDs followed by eight SIZE_Ts.
    counters = (u64 * 9)()
    assert kernel.GetProcessTimes(h, *map(c.byref, times))
    assert kernel.QueryProcessCycleTime(h, c.byref(cycles))
    assert kernel.K32GetProcessMemoryInfo(h, counters, c.sizeof(counters))
    return dict(cpu_us=(times[2].value + times[3].value)//10, cycles=cycles.value,
                peak_ws=counters[1])


def trial(case, command, mode, block, counted=False, workspace=None):
    variant = modes[mode]
    binary = mode if mode in ("stock", "local") else "counts" if counted else "timed"
    if mode in ("reread", "memo"):
        binary = "pub"
    exe = (Path("..") / binary / "vibra.exe").resolve()
    env = {k: v for k, v in os.environ.items() if not k.startswith("PROBE_")}
    for switch, name in zip("ibo", ["INDEX", "BUCKET", "ORDER"]):
        if switch in variant:
            env["PROBE_" + name] = "1"
    if "a" in variant or "s" in variant:
        env["PROBE_SHARE"] = "all" if "a" in variant else "std"
    if "m" in variant:
        env["PROBE_MANIFEST"] = "1"
    wd = workspace or root / case
    args = [exe, "--format", "json", "--workspace", wd, command]
    a = time.perf_counter_ns()
    with subprocess.Popen(args, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as p:
        output, err = p.communicate(timeout=45)
        wall = time.perf_counter_ns() - a
        row = dict(case=case, cmd=command, mode=mode, block=block, wall_ns=wall,
                   **resources(p), rc=p.returncode)
    record = json.loads(output)
    result = record["result"]
    row["codes"] = [d["code"] for d in record["diagnostics"]]
    if case in invalid:
        assert result == "@command.diagnostics" and row["codes"] and p.returncode, (case, record)
    elif command == "build" and mode == "stock":
        assert result == "@command.operationalFailure" and row["codes"] == ["@tool.incompatibleToolchain"]
        row["reason"] = record["diagnostics"][0]["message"].splitlines()[0]
    else:
        assert result == "@command.ok" and p.returncode == 0, (case, record)
        if command == "build":
            payload = record["payload"]
            image = (wd / payload["executable"]).resolve()
            assert image.is_relative_to(wd / ".vibra-build") and image.name == "program.exe"
            row["image"] = digest(image.read_bytes())
            assert payload["artifactIdentity"] == "sha256:" + row["image"]
            row["manifest"] = digest(image.with_name("program.build.vibon").read_bytes())
            payload["executable"] = "GENERATION/program.exe"
            result = subprocess.run([image], capture_output=True, timeout=12)
            row["exit"] = result.returncode
            row["io"] = [digest(result.stdout), digest(result.stderr)]
            assert result.returncode == (7 if case == "exit7" else 0), (case, result)
    row["response"] = digest(json.dumps(record, sort_keys=True, separators=(",", ":")).encode())
    key = case, command, mode == "stock" and command == "build"
    observation = [row.get(k) for k in ("rc", "response", "image", "manifest", "exit", "io")]
    assert runs.setdefault(key, observation) == observation, (key, runs[key], observation)
    if binary in ("timed", "counts", "pub"):
        spans = {}
        for line in err.decode().splitlines():
            label, *data = line.split()
            if label == "READ":
                row.setdefault("reads", []).append(list(map(int, data)))
            elif label == "SPAN":
                name, *values = data
                values = list(map(int, values))
                spans[name] = [a+b for a, b in zip(spans.get(name, [0]*5), values)]
            else:
                assert label == "WORK", line
                row["work"] = list(map(int, data))
        assert "work" in row and "exit" in spans, err[:500]
        row["stages"] = {k: v[1:] if counted else v[0] for k, v in spans.items()}
    else:
        assert not err, err[:500]
    return row


def matrix(kind):
    if kind == "publication":
        for name in ["start", "tree511"]:
            yield name, "build", "reread memo"
        return
    if kind == "parity":
        yield "start", "build", "stock"
        for name in sorted(invalid):
            yield name, "check", "stock scan all"
            yield name, "build", "local all"
        for name in ["exit7", "m3-demo-tests", "impl64", "reverse64", "fan16"]:
            yield name, "build", "local all"
        return
    if kind == "alloc":
        for name in ["start", "tree511"]:
            yield name, "build", "scan index std share all"
        for name in ["impl1024", "reverse512", "forward512", "fan128"]:
            yield name, "check", "share all"
        return
    for name in ["start", "tree511"]:
        yield name, "check", "stock scan index std share all"
        yield name, "build", "local all"
    for name in ["tree31", "tree127", "tree1023", "m3-demo-tests", "fan16", "fan128"]:
        yield name, "check", "std share"
    for n in [64, 256, 512, 1024]:
        yield f"impl{n}", "check", "share bucket"
    for n in [64, 256, 512]:
        for direction in ["forward", "reverse"]:
            yield f"{direction}{n}", "check", "share order"


def run(kind):
    rng = random.Random(520)
    groups = list(matrix(kind))
    with (out / f"{kind}.jsonl").open("x", encoding="utf-8") as f:
        for block in range({"parity": 1, "alloc": 1, "times": 10, "publication": 8}[kind]):
            rng.shuffle(groups)
            for case, cmd, variants in groups:
                modes_to_run = variants.split()
                rng.shuffle(modes_to_run)
                for mode in modes_to_run:
                    print(kind, block, case, cmd, mode, flush=True)
                    row = trial(case, cmd, mode, block, kind == "alloc")
                    f.write(json.dumps(row, separators=(",", ":")) + "\n")
                    f.flush()


if __name__ == "__main__":
    run(sys.argv[1])
