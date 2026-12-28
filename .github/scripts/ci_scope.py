"""Select PR work from the actual merge tree. Unrecognized inputs run full CI."""

import json
import os
from pathlib import Path
import re
import subprocess
import sys

# A test module is eligible only if its crate needs no installed CLI or runtime
# archive. Shared test helpers and alternate module roots fall back to full CI.
FOCUSED = frozenset(
    "actors codegen exec fmt interp ir lower native nexus-eval resolve schema syntax types".split()
)
# These tests use installed binaries, archives or platform-specific controls.
# They require the normal host setup but are not inputs of a shipped bundle
# or the independent language runner.
HOST = frozenset("build cli conformance fs-scope host nexus-bridge workspace".split())
PROSE = re.compile(
    r"(?:AGENTS|CLAUDE|GLOSSARY|docs/index|docs/roadmap/(?:README|execution|design|ci|"
    r"(?:scratchpad|v0\.0\.[45])/.+))\.md"
)
MODULE = re.compile(r"crates/vibra-([a-z-]+)/tests/it/([a-z0-9_]+)\.rs")


def select(changes):
    """Classify every old and new path. Renames arrive as delete/add pairs."""
    if not changes:
        return "full", [], "empty comparison"
    packages = set()
    host = False
    for status, path in changes:
        if PROSE.fullmatch(path):
            continue
        if status == "M" and re.fullmatch(r"crates/vibra-actors/src/[a-z0-9_/]+\.rs", path):
            # The actor kernel has no workspace consumers. Validate this
            # invariant against Cargo metadata before using a narrow plan.
            packages.add("vibra-actors")
            continue
        test = MODULE.fullmatch(path)
        if status == "M" and test and test[2] not in {"main", "mod", "support", "fixtures"}:
            if test[1] in FOCUSED:
                packages.add("vibra-" + test[1])
                continue
            if test[1] in HOST:
                host = True
                continue
        return "full", [], "input outside the independent sets"
    if host:
        return "host", [], "all host tests including installed and platform controls"
    if packages:
        return "focused", sorted(packages), "crate suites and workspace source audits"
    return "docs", [], "planning or contributor prose and roadmap checks"


def git(*args):
    return subprocess.check_output(["git", *args])


def changed_files(base, head, revision):
    # Require the merge that actions/checkout actually tested. Fetching two
    # generations is enough to diff its tree against its first parent, even
    # after a force push or a PR with hundreds of commits.
    if not all(re.fullmatch("[0-9a-f]{40}", sha) for sha in (base, head, revision)):
        raise ValueError("invalid revision")
    parents = git("rev-list", "--parents", "-1", "HEAD").decode().split()
    if parents != [revision, base, head]:
        raise ValueError("checkout does not match PR parents")
    data = git("diff", "--raw", "--no-renames", "--no-ext-diff", "-z", base, revision, "--")
    fields = data.decode("utf-8").split("\0")
    if fields.pop() or len(fields) % 2:
        raise ValueError("incomplete diff")
    changes = []
    for header, path in zip(fields[::2], fields[1::2]):
        old, new, _, _, status = header.removeprefix(":").split()
        if (old, new) not in {("100644", "100644"), ("000000", "100644"), ("100644", "000000")}:
            raise ValueError("file mode outside reviewed set")
        if status not in {"A", "M", "D"} or not path or not path.isprintable():
            raise ValueError("unsupported change")
        changes.append((status, path))
    return changes


def plan(env):
    if env["GITHUB_EVENT_NAME"] != "pull_request":
        return "full", [], "integrated revision"
    try:
        changes = changed_files(env["BASE_SHA"], env["HEAD_SHA"], env["GITHUB_SHA"])
        print(f"Compared {env['BASE_SHA']} with {env['GITHUB_SHA']} (head {env['HEAD_SHA']})")
        for status, path in changes:
            print(f"  {status} {path!r}")
        return select(changes)
    except (KeyError, ValueError, OSError, subprocess.CalledProcessError) as error:
        return "full", [], f"comparison unavailable ({type(error).__name__})"


def check_graph(metadata):
    """Check assumptions about the active Cargo workspace on every code run."""
    if "archive/pre-v1" in metadata.replace("\\\\", "/"):
        raise ValueError("archived package in active workspace")
    packages = json.loads(metadata)["packages"]
    if not any(crate["name"] == "vibra-actors" for crate in packages):
        raise ValueError("actor crate missing from workspace")
    for crate in packages:
        if any(dep["name"] == "vibra-actors" for dep in crate["dependencies"]):
            raise ValueError("update selection for the new actor consumer " + crate["name"])


def main():
    if len(sys.argv) == 2:
        check_graph(Path(sys.argv[1]).read_text(encoding="utf-8"))
        return
    scope, packages, reason = plan(os.environ)
    names = " ".join(packages)
    message = f"CI scope **{scope}** — {reason}. {names}"
    print(message)
    with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a", encoding="utf-8") as summary:
        print(message, file=summary)
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
        print(f"scope={scope}", file=output)
        print(f"packages={names}", file=output)


if __name__ == "__main__":
    main()
