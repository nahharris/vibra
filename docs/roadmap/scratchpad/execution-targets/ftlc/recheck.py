"""Windows x64. See implementation.md. Only run on trusted, generated fixtures."""
import hashlib
import json
from pathlib import Path
from random import Random
import shutil
import subprocess
import sys
import tempfile
import time

base, head, examples, output = (Path(arg).resolve() for arg in sys.argv[1:])
assert __debug__
rng = Random(520)
sha = lambda data: hashlib.sha256(data).hexdigest()
for binary in [base, head, head.with_name("vibra-dev.exe")]:
    print(binary.name, sha(binary.read_bytes()))
pins = [next(exe.parent.glob("vibra-toolchain/*/archive.vibon")).read_bytes()
        for exe in (base, head)]
assert pins[0] == pins[1]


def fixture(case, work):
    source = examples / (case if case == "tree511" else "start")
    shutil.copytree(source / "src", work / "src")
    shutil.copyfile(source / "project.vibon", work / "project.vibon")
    if case == "limit":
        main = work / "src/app/main.vib"
        code = "fn guarded takes {x: I32} returns r: I32 requires f30(1i32) else 0i32 do return x endfn\n"
        code += "fn f0 takes {x: I32} returns r: Bool do return Ordered.greater(x 0i32) endfn\n"
        code += "".join(f"fn f{i} takes {{x: I32}} returns r: Bool do return Bool.and(f{i-1}(x) f{i-1}(x)) endfn\n"
                        for i in range(1, 31))
        main.write_bytes(main.read_bytes().replace(b"proc main", code.encode() + b"proc main"))


def trial(case, arm, work):
    command = [base if arm == "base" else head, "--format", "json", "build"]
    if arm == "dev":
        command = [head.with_name("vibra-dev.exe")]
    elif case == "limit":
        command[-1] = "check"
        if arm == "feedback":
            command.append("--feedback")
    start = time.perf_counter_ns()
    result = subprocess.run(command, cwd=work, capture_output=True, timeout=90)
    ns = time.perf_counter_ns() - start
    assert result.returncode == int(case == "limit"), (result.stderr, result.stdout[:800])
    assert not result.stderr, result.stderr
    row = dict(block=block, case=case, arm=arm, ns=ns, exit=result.returncode)
    if arm == "dev":
        assert not result.stdout and not (work / ".vibra-build").exists()
        return row
    response = json.loads(result.stdout)
    if case == "limit":
        row["limits"] = response["limits"]["reached"]
        row["codes"] = [d["code"] for d in response["diagnostics"]]
        assert row["codes"] == ["@tool.limitExceeded"]
        assert row["limits"] == (["feedbackGuardFolds"] if arm == "feedback" else ["compileTimeReductions"])
        assert not response["payload"]["accepted"] and not response["limits"]["complete"]
    else:
        payload = response["payload"]
        image = (work / payload["executable"]).resolve()
        assert image.is_relative_to(work / ".vibra-build") and image.name == "program.exe"
        row["image"] = sha(image.read_bytes())
        row["manifest"] = sha(image.with_name("program.build.vibon").read_bytes())
        payload["executable"] = "GENERATION/program.exe"
        ran = subprocess.run([image], cwd=work, capture_output=True, timeout=30)
        assert not ran.returncode and not ran.stdout and not ran.stderr
    row["response"] = sha(json.dumps(response, sort_keys=True).encode())
    return row


with output.open("x", encoding="utf8") as stream:
    for block in range(6):
        for case in ("start", "tree511", "limit"):
            arms = ["full", "feedback"] if case == "limit" else ["base", "stack", "dev"]
            rng.shuffle(arms)
            rows = {}
            for arm in arms:
                with tempfile.TemporaryDirectory(dir=output.parent) as name:
                    work = Path(name)
                    fixture(case, work)
                    row = rows[arm] = trial(case, arm, work)
                    print(json.dumps(row, separators=(",", ":")), file=stream, flush=True)
                    print(block, case, arm, round(row["ns"]/1e6, 1), flush=True)
            if case != "limit":
                for key in ("image", "manifest", "response"):
                    assert rows["base"][key] == rows["stack"][key], key
