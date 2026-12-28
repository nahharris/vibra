"""Select the long host suites without installing Rust in the planner."""

import json
import os
from pathlib import Path
import re
import subprocess
import tomllib

ALL = ("vibra-cli", "vibra-workspace", "vibra-conformance", "vibra-types")
# CLI and conformance have repository-wide source readers and installed
# binary checks. The other two have a bounded set of extra source readers.
PRUNABLE = {"vibra-workspace", "vibra-types"}
# The installed CLI, installer and runtime have no production dependency
# on either test tool. Verify the boundary against real Cargo metadata.
TEST_TOOLS = {"vibra-conformance", "vibra-nexus-eval"}
SOURCE = re.compile(r"crates/(vibra-[a-z-]+)/src/[a-zA-Z0-9_/]+\.rs")
TEST = re.compile(r"crates/(vibra-[a-z-]+)/tests/it/(?:[a-z0-9_]+/)*([a-z0-9_]+)\.rs")
# Accompanying files checked by handoff, CLI or conformance, with no
# readers in the two prunable suites. A fixture or a contract stays broad.
EVIDENCE = re.compile(
    r"(?:docs/manual/[a-z-]+\.md|docs/roadmap/v0\.0\.3/(?:README|handoff|m[123]/.+)\.md"
    r"|docs/roadmap/v0\.0\.3/m[123]/evidence/(?:[a-zA-Z0-9-]+-logs\.zip|runs/.+\.txt)"
    r"|conformance/(?:native-parity|native-gaps|rules)\.tsv)"
)


def locked_graph():
    # Cargo.lock includes build, development and target-specific dependencies.
    graph = {}
    for package in tomllib.loads(Path("Cargo.lock").read_text(encoding="utf-8"))["package"]:
        name = package["name"]
        if not name.startswith("vibra-"):
            continue
        if name in graph or "source" in package:
            raise ValueError(f"ambiguous workspace crate {name}")
        graph[name] = {dep.split()[0] for dep in package.get("dependencies", [])
                       if dep.startswith("vibra-")}
    if not set(ALL) <= graph.keys() or any(not deps <= graph.keys() for deps in graph.values()):
        raise ValueError("incomplete workspace graph")
    return graph


def verify_graph(metadata):
    """Ensure every Cargo workspace edge is present, including renamed deps."""
    graph = locked_graph()
    names = {p["name"] for p in metadata["packages"]}
    if graph.keys() != names:
        raise ValueError("update the locked workspace inventory")
    for package in metadata["packages"]:
        for dep in package["dependencies"]:
            if dep["name"] in names and dep["name"] not in graph[package["name"]]:
                raise ValueError(f"missing edge from {package['name']} to {dep['name']}")
            if (dep["name"] in TEST_TOOLS and package["name"] not in TEST_TOOLS
                    and dep.get("kind") != "dev"):
                raise ValueError(f"review package checks for {package['name']} -> {dep['name']}")


def only_test_tools(changes, graph):
    """Keep both corpus runs, omit packaging only for known test tool edits."""
    tool = False
    for status, path in changes:
        if status in {"A", "M"} and EVIDENCE.fullmatch(path):
            continue
        source = SOURCE.fullmatch(path)
        test = TEST.fullmatch(path)
        if status != "M":
            return False
        if source and source[1] in TEST_TOOLS and source[1] in graph:
            tool = True
        elif not (test and test[1] in TEST_TOOLS and test[1] in graph):
            return False
    return tool


def suites(changes, graph):
    if not changes:
        return ALL
    sources, tests = set(), set()
    for status, path in changes:
        if status in {"M", "A"} and EVIDENCE.fullmatch(path):
            continue
        # Restrict the fast path to edits in already registered crates.
        source = SOURCE.fullmatch(path)
        test = TEST.fullmatch(path)
        if status != "M" or not (source or test):
            return ALL
        if source:
            sources.add(source[1])
        else:
            if test[2] in {"main", "mod", "support", "fixtures"}:
                return ALL
            tests.add(test[1])
    if not (sources or tests) or not (sources | tests) <= graph.keys():
        return ALL
    # Reverse transitive closure. Dev edges may over-select consumers.
    # Edits inside test targets affect the owning suite only.
    while new := {name for name, deps in graph.items() if deps & sources} - sources:
        sources.update(new)
    return tuple(name for name in ALL if name not in PRUNABLE or name in sources | tests)


def main():
    from ci_scope import changed_files

    selected = ALL
    skip_bundle = False
    if os.environ["GITHUB_EVENT_NAME"] == "pull_request":
        try:
            changes = changed_files(os.environ["BASE_SHA"], os.environ["HEAD_SHA"],
                                    os.environ["GITHUB_SHA"])
            graph = locked_graph()
            selected = suites(changes, graph)
            skip_bundle = only_test_tools(changes, graph)
        except (KeyError, ValueError, OSError, subprocess.CalledProcessError) as error:
            print(f"Keeping every long suite ({type(error).__name__})")
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as out:
        print("suites=" + json.dumps(selected), file=out)
        if skip_bundle:
            print("skip_bundle=true", file=out)
    with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a", encoding="utf-8") as out:
        print("Long host suites: " + ", ".join(selected), file=out)
        if skip_bundle:
            print("Test tool edits only. Keep both language runs and skip packaging.", file=out)
        if "vibra-workspace" not in selected:
            print("Workspace source audits run with the Linux CLI suite.", file=out)


if __name__ == "__main__":
    main()
