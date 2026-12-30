"""Run the installed CLI on Linux with no compiler driver or static linker."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def require(condition, detail):
    if not condition:
        raise RuntimeError(detail)


def stage(root):
    cli = Path("target/debug/vibra")
    shutil.copy2(cli, root / "vibra")
    # Copy just the ELF interpreter and libraries named by the host loader.
    # No /usr/bin, SDK, toolchain, shell, /proc or host filesystem mounts.
    libraries = subprocess.check_output(["ldd", cli], text=True)
    for line in libraries.splitlines():
        fields = line.split()
        if not fields or fields[0].startswith("linux-vdso"):
            continue
        path = Path(fields[2] if "=>" in fields else fields[0])
        require(path.is_absolute() and path.is_file() and ".so" in path.name, line)
        destination = root / path.relative_to("/")
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, destination)
        print("runtime library", path)
    project = root / "project"
    shutil.copytree("conformance/cases/TOOL/V2-TOOL-build-default/tree", project)
    (project / "src/app/math.vib").write_text(
        "fn answer returns n: I32 visibility @public do return 42i32 endfn\n",
        encoding="utf-8",
    )
    (project / "tests").mkdir()
    (project / "tests/math.vib").write_text(
        'use @std.assert enduse\n\nuse @app.math enduse\n\n'
        'test "answer" do assert.equal(42i32 math.answer()) endtest\n',
        encoding="utf-8",
    )


# The runner's coreutils layout varies. Use the kernel operation directly
# from isolated system Python. Replace the helper with the CLI only after
# dropping all supplementary groups and returning to the runner's IDs.
ENTER = """
import os, sys
root, uid, gid, *command = sys.argv[1:]
uid, gid = int(uid), int(gid)
os.chroot(root)
os.chdir("/")
os.setgroups([])
os.setgid(gid)
os.setuid(uid)
if not uid or os.getresuid() != (uid,) * 3 or os.getresgid() != (gid,) * 3 or os.getgroups():
    raise RuntimeError("failed to drop privileges")
os.execve(command[0], command, {"PATH": "", "LC_ALL": "C"})
"""


def exercise(root):
    command = [
        "sudo", "-n", "/usr/bin/python3", "-I", "-S", "-B", "-c", ENTER,
        str(root), str(os.getuid()), str(os.getgid()),
        "/vibra", "--format", "json", "--workspace", "/project",
    ]
    revisions = set()

    def observe(*args, status=0):
        child = subprocess.run(command + list(args), stdin=subprocess.DEVNULL,
                               capture_output=True, timeout=90, check=False)
        require(child.returncode == status and not child.stderr,
                (args, child.returncode, child.stdout, child.stderr))
        doc = json.loads(child.stdout)
        require(doc["command"] == args[0] and doc["limits"]["complete"], doc)
        revisions.add(doc["workspaceRevision"])
        if status == 0:
            require(doc["result"] == "@command.ok" and doc["status"] == "passed", doc)
        require(not (root / "project/.vibra-build").exists(), "unexpected build output")
        return doc

    refused = observe("build", status=3)
    require(refused["result"] == "@command.operationalFailure" and
            [d["code"] for d in refused["diagnostics"]] == ["@tool.missingLinkTool"], refused)
    for key in ("executable", "manifest", "semanticIdentity", "artifactIdentity"):
        require(refused["payload"][key] is None, refused)
    run = observe("run")["payload"]
    require(run["target"] == "@app" and run["applicationCode"] == 0, run)
    tests = observe("test")["payload"]
    require(tests["selected"] == tests["passed"] == 1 and tests["failed"] == 0, tests)
    value = observe("eval", "@app.math.answer")["payload"]["value"]
    require(value == "{format = @value.v2 typeInfo = @i32 value = 42i32}", value)
    require(len(revisions) == 1 and None not in revisions, revisions)
    print("No linker: @tool.missingLinkTool, run exit 0, one test passed, eval 42i32",
          revisions.pop())


if __name__ == "__main__":
    require(os.environ.get("RUNNER_ENVIRONMENT") == "github-hosted" and
            os.environ.get("RUNNER_OS") == "Linux" and os.getuid() != 0, "hosted Linux only")
    with tempfile.TemporaryDirectory(dir=os.environ["RUNNER_TEMP"]) as directory:
        root = Path(directory)
        stage(root)
        exercise(root)
