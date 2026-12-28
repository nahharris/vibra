"""Select host suites without installing Rust in the planner."""

import json
import os
from pathlib import Path
import posixpath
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
# Only reviewed owners can drop out of the shared Linux/Windows host job.
# The rest include installed probes, publication checks and corpus readers.
HOST_CANDIDATES = frozenset("vibra-" + name for name in
                            "actors codegen diagnostics exec lower native resolve syntax".split())
HOST_TEST = re.compile(r"crates/(vibra-[a-z-]+)/tests/[a-zA-Z0-9_/]+\.rs")
CASE = re.compile(r"conformance/cases/([A-Z-]+)/[a-zA-Z0-9_./-]+\.(?:vib|vibon|toml)")
DOCUMENT = re.compile(r"(?:README|docs/(?:index|(?:spec|roadmap|manual)/[a-zA-Z0-9_./-]+))\.md")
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
        if package["name"] in HOST_CANDIDATES and package.get("features"):
            raise ValueError(f"review host feature selection for {package['name']}")
        for dep in package["dependencies"]:
            if dep["name"] in names and dep["name"] not in graph[package["name"]]:
                raise ValueError(f"missing edge from {package['name']} to {dep['name']}")
            if (dep["name"] in TEST_TOOLS and package["name"] not in TEST_TOOLS
                    and dep.get("kind") != "dev"):
                raise ValueError(f"review package checks for {package['name']} -> {dep['name']}")
    return graph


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


def consumers(sources, graph):
    """Reverse transitive closure including development and platform edges."""
    affected = set(sources)
    while new := {name for name, deps in graph.items() if deps & affected} - affected:
        affected.update(new)
    return affected


def layer_packages(changes, graph):
    """Select owners of compiler edits only under a verified integration tip."""
    from ci_scope import PROSE, RESEARCH

    packages = set()
    required = set()
    production = set()
    for status, path in changes:
        if status not in {"A", "M"}:
            return None
        if PROSE.fullmatch(path) or RESEARCH.fullmatch(path):
            continue
        if match := SOURCE.fullmatch(path):
            production.add(match[1])
            packages.add(match[1])
        elif match := HOST_TEST.fullmatch(path):
            packages.add(match[1])
            if match[1] == "vibra-codegen":
                packages.add("vibra-nexus-bridge")
            if path == "crates/vibra-fs-scope/tests/it/windows.rs":
                packages.add("vibra-host")
            if path == "crates/vibra-ir/tests/it/fixtures.rs":
                packages.add("vibra-lower")
        elif match := re.fullmatch(r"crates/(vibra-[a-z-]+)/(?:Cargo\.toml|build\.rs)", path):
            required.add(match[1])
        elif path in {"crates/vibra-build/worker.md", "crates/vibra-build/worker_test.py",
                      "crates/vibra-build/package_worker.py"}:
            required.add("vibra-build")
        elif path == "crates/vibra-nexus-bridge/worker_main.rs":
            required.add("vibra-nexus-bridge")
        elif path == ".github/scripts/install-cli.sh":
            required.add("vibra-cli")
        elif path == "crates/vibra-schema/schemas/v2/command-result.json":
            packages.add("vibra-schema")
        elif (DOCUMENT.fullmatch(path) or path in {"conformance/rules.tsv", "docs/spec/session.schema.json"}
              or re.fullmatch(r"conformance/cases/TOOL/[A-Za-z0-9_./-]+\.(?:toml|vib|vibon)", path)):
            # These cases and contract readers are checked by the CLI and
            # conformance suites. The tip also runs the language corpus.
            packages.update(("vibra-cli", "vibra-conformance"))
        else:
            return None
    if not production or not required <= production or not packages <= graph.keys():
        return None
    return sorted(packages)


def host_exclusions(changes, graph):
    """Skip only reviewed test targets. Dependencies still build as libraries."""
    if not changes or not HOST_CANDIDATES <= graph.keys():
        return set()
    sources, tests = set(), set()
    for status, path in changes:
        if status not in {"A", "M"}:
            return set()
        if source := SOURCE.fullmatch(path):
            sources.add(source[1])
        elif test := HOST_TEST.fullmatch(path):
            tests.add(test[1])
            if path == "crates/vibra-ir/tests/it/fixtures.rs":
                tests.add("vibra-lower")
        elif case := CASE.fullmatch(path):
            # Lowering discovers runtime projects and embeds interface examples.
            if case[1] in {"RUNTIME", "TYPE-INTERFACE"}:
                tests.add("vibra-lower")
        elif path == "docs/spec/01-source-language.md":
            tests.add("vibra-syntax")
        elif path == "stdlib/manifest.vibon" or re.fullmatch(r"stdlib/src/std/[a-z_]+\.vib", path):
            # Resolver tests embed library sources. The checker embeds the library
            # in production, so its consumers are affected as well.
            tests.add("vibra-resolve")
            sources.add("vibra-types")
        elif not (DOCUMENT.fullmatch(path) or EVIDENCE.fullmatch(path)):
            return set()
    if not (sources | tests) <= graph.keys():
        return set()
    return HOST_CANDIDATES - tests - consumers(sources, graph)


def check_host_inputs(file, source, graph):
    """Check literal imports and includes in the reviewed host targets."""
    owner = file.parts[1]
    if owner not in HOST_CANDIDATES:
        return
    pattern = r'(?:#\s*\[\s*path\s*=|\binclude(?:_str|_bytes)?!\s*\()\s*(?:"([^"\\\n]+)")?'
    for match in re.finditer(pattern, source):
        if not match[1]:
            raise ValueError(f"review nonliteral test input in {file}")
        path = posixpath.normpath((file.parent / match[1]).as_posix())
        if path.startswith(f"crates/{owner}/"):
            continue
        if owner in host_exclusions([("M", path)], graph):
            raise ValueError(f"{file} reads {path} outside selected host tests")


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
    # Edits inside test targets affect the owning suite only.
    affected = consumers(sources, graph) | tests
    return tuple(name for name in ALL if name not in PRUNABLE or name in affected)


def main():
    from ci_scope import changed_files

    selected = ALL
    skip_bundle = False
    excluded = set()
    if (os.environ["GITHUB_EVENT_NAME"] == "pull_request"
            and os.environ.get("STACK_ROLE") in {"lower", "standalone"}):
        try:
            changes = changed_files(os.environ["BASE_SHA"], os.environ["HEAD_SHA"],
                                    os.environ["GITHUB_SHA"])
            graph = locked_graph()
            selected = suites(changes, graph)
            skip_bundle = only_test_tools(changes, graph)
            excluded = host_exclusions(changes, graph)
        except (KeyError, ValueError, OSError, subprocess.CalledProcessError) as error:
            print(f"Keeping every long suite ({type(error).__name__})")
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as out:
        print("suites=" + json.dumps(selected), file=out)
        if excluded:
            print("exclude=" + " ".join(sorted(excluded)), file=out)
        if skip_bundle:
            print("skip_bundle=true", file=out)
    with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a", encoding="utf-8") as out:
        print("Long host suites: " + ", ".join(selected), file=out)
        if excluded:
            print("Unaffected host test targets: " + ", ".join(sorted(excluded)), file=out)
        if skip_bundle:
            print("Test tool edits only. Keep both language runs and skip packaging.", file=out)
        if "vibra-workspace" not in selected:
            print("Workspace source audits run with the Linux CLI suite.", file=out)


if __name__ == "__main__":
    main()
