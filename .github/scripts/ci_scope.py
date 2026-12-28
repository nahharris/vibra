"""Select PR work from the actual merge tree. Unrecognized inputs run full CI."""

import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys

# A test module is eligible only if its crate needs no installed CLI or runtime
# archive. Shared test helpers and alternate module roots fall back to full CI.
FOCUSED = frozenset(
    ("actors codegen exec fmt fs-scope host interp ir lower native nexus-bridge "
     "nexus-eval resolve schema syntax types workspace").split()
)
# These tests use installed binaries, archives or platform-specific controls.
# They require the normal host setup but are not inputs of a shipped bundle
# or the independent language runner.
HOST = frozenset("build cli conformance".split())
# CLI imports the workspace probes. The host publication step requires the
# retirement controls by name and records their per-volume observations.
HOST_MODULES = {("workspace", "probes"), ("fs-scope", "retire")}
HOST_FIXTURE = re.compile(
    r"crates/vibra-conformance/tests/(?:it/differential/exhausted\.vibon|"
    r"fixtures/build/(?:(?:first|second|third)\.vibon|(?:first|second)/program\.(?:exe|build\.vibon)))"
)
PROSE = re.compile(
    r"(?:AGENTS|CLAUDE|GLOSSARY|docs/index|docs/roadmap/(?:README|execution|design|ci|"
    r"(?:scratchpad|v0\.0\.[45])/.+))\.md"
)
MODULE = re.compile(r"crates/vibra-([a-z-]+)/tests/it/([a-z0-9_]+)\.rs")
RESEARCH = re.compile(
    r"docs/roadmap/scratchpad/execution-targets/ftlc/(?:[a-z0-9_-]+/)*"
    r"[a-zA-Z0-9_-]+\.(?:py|jsonl|rs|ps1|txt|csv)"
)
TOOLING = "docs/spec/05-tooling.md"
# All specification chapters have fenced example checks. Other readers
# check grammar, diagnostic coverage, the approval prompt and CLI tables.
READERS = {
    "README.md": {"cli"},
    "docs/reference/README.md": {"cli"},
    "docs/manual/tooling.md": {"cli"},
    "docs/spec/00-charter.md": {"conformance"},
    "docs/spec/01-source-language.md": {"conformance", "syntax"},
    "docs/spec/02-type-system.md": {"conformance"},
    "docs/spec/03-effects.md": {"conformance", "workspace"},
    "docs/spec/04-programs-and-packages.md": {"conformance"},
    TOOLING: {"conformance", "cli", "schema"},
    "docs/spec/06-runtime.md": {"conformance"},
    "docs/spec/07-diagnostics-and-conformance.md": {"conformance", "cli"},
    "docs/roadmap/v0.0.2/m0/owners.md": {"conformance"},
    "docs/roadmap/v0.0.2/m4/README.md": {"conformance"},
    "docs/roadmap/v0.0.2/m4/architecture.md": {"conformance"},
}
PLANNING = re.compile(
    r"docs/(?:manual/(?:README|contracts|effects|features|getting-started|language|projects|standard-library)"
    r"|roadmap/(?:nexus/plan-v0\.0\.2|v0\.0\.2/m4/spec-questions)"
    r"|roadmap/v0\.0\.3/(?:README|contracts|design|handoff|m3/README|m3/(?:steps|evidence)/[a-z0-9-]+))\.md"
)


def unchanged_commands(revisions):
    # check_package.py checks the first text block after this heading
    # against the real installed binary. Keep packaging on any ambiguity.
    if not revisions:
        return False
    blocks = []
    for revision in revisions:
        chapter = git("show", f"{revision}:{TOOLING}").decode("utf-8")
        if chapter.count("## Command surface") != 1:
            return False
        section = chapter.split("## Command surface")[1]
        _, opening, rest = section.partition("```text")
        block, closing, _ = rest.partition("```")
        if not opening or not closing or "vibra [GLOBAL...] " not in block:
            return False
        blocks.append(block)
    return len(blocks) == 2 and blocks[0] == blocks[1]


def validate_research(path, text):
    """Parse standalone experiment scripts and data without running the experiments."""
    if path.endswith(".py"):
        compile(text, path, "exec")
    elif path.endswith(".jsonl"):
        for line, record in enumerate(io.StringIO(text), 1):
            try:
                json.loads(record)
            except json.JSONDecodeError as error:
                raise ValueError(f"{path}:{line}: {error.msg}") from error


def select(changes, revisions=None):
    """Classify every old and new path. Renames arrive as delete/add pairs."""
    if not changes:
        return "full", [], "empty comparison"
    if any(path.startswith("conformance/cases/") for _, path in changes):
        from ci_fixtures import affected
        cases = affected(changes)
        if cases:
            return "fixtures", cases, "reader cases, host consumers and fuzz smoke"
        return "full", [], "unrecognized or mixed conformance changes"
    packages = set()
    readers = set()
    host = False
    for status, path in changes:
        if PROSE.fullmatch(path) or RESEARCH.fullmatch(path):
            continue
        if PLANNING.fullmatch(path) and status in {"A", "M"}:
            continue
        if status in {"A", "M"} and re.fullmatch(r"docs/roadmap/v0\.0\.2/m4/steps/[a-z0-9-]+\.md", path):
            readers.add("vibra-conformance")
            continue
        if status in {"A", "M"} and path in READERS:
            if path == TOOLING and (status != "M" or not unchanged_commands(revisions)):
                return "full", [], "packaged command surface changed or unavailable"
            readers.update("vibra-" + crate for crate in READERS[path])
            continue
        if status == "M" and path == "crates/vibra-host/tests/it/names.tsv":
            # The broker and the interpreter both read these test vectors.
            packages.update(("vibra-host", "vibra-interp"))
            continue
        if status == "M" and HOST_FIXTURE.fullmatch(path):
            host = True
            continue
        if status == "M" and re.fullmatch(r"crates/vibra-actors/src/[a-z0-9_/]+\.rs", path):
            # The Linux job validates this assumption against Cargo metadata.
            packages.add("vibra-actors")
            continue
        test = MODULE.fullmatch(path)
        if status == "M" and test and test[2] not in {"main", "mod", "support", "fixtures"}:
            # The focused job can prepare the installed CLI for this package
            # alone. Mixed edits keep all normal host controls.
            if len(changes) == 1 and test[1] == "conformance":
                return "focused", ["vibra-conformance"], "conformance host tests and source audits"
            if test[1] in HOST or test.groups() in HOST_MODULES:
                host = True
                continue
            if test[1] in FOCUSED:
                packages.add("vibra-" + test[1])
                # These edges do not appear in Cargo metadata. The bridge's
                # no_error_variant_flag_is_left scans all codegen tests.
                if test[1] == "codegen":
                    packages.add("vibra-nexus-bridge")
                # vibra-host/tests/it/fs.rs imports this adapter by path.
                if test.groups() == ("fs-scope", "windows"):
                    packages.add("vibra-host")
                continue
        return "full", [], "input outside the independent sets"
    if readers:
        if host or packages:
            return "full", [], "executable documentation and code changed together"
        return "readers", sorted(readers), "tests consuming documentation"
    if host:
        return "host", [], "all host tests including installed and platform controls"
    if packages:
        return "focused", sorted(packages), "crate suites and workspace source audits"
    return "docs", [], "documentation, roadmap and independent research checks"


def git(*args):
    return subprocess.check_output(["git", *args])


def changed_files(base, head, revision):
    # Depth three includes the prior synthetic merge and both its parents.
    if not all(re.fullmatch("[0-9a-f]{40}", sha) for sha in (base, head, revision)):
        raise ValueError("invalid revision")
    parents = git("rev-list", "--parents", "-1", "HEAD").decode().split()
    if len(parents) != 3 or parents[0] != revision or parents[2] != head:
        raise ValueError("checkout does not match PR parents")
    if parents[1] != base:
        # Native stacks test against the preceding PR's merge. Only accept
        # it when it actually merges the advertised base and adds no content.
        previous = parents[1]
        prior = git("rev-list", "--parents", "-1", previous).decode().split()
        if len(prior) != 3 or prior[0] != previous or prior[2] != base:
            raise ValueError("stack parent does not merge the advertised base")
        if git("rev-parse", previous + "^{tree}") != git("rev-parse", base + "^{tree}"):
            raise ValueError("stack parent differs from advertised base tree")
        print(f"Verified native stack parent {previous} against {base}")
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


def plan(env, *, lower=False):
    if env["GITHUB_EVENT_NAME"] != "pull_request":
        return "full", [], "integrated revision"
    try:
        changes = changed_files(env["BASE_SHA"], env["HEAD_SHA"], env["GITHUB_SHA"])
        print(f"Compared {env['BASE_SHA']} with {env['GITHUB_SHA']} (head {env['HEAD_SHA']})")
        selected = select(changes, (env["BASE_SHA"], env["GITHUB_SHA"]))
    except (KeyError, ValueError, OSError, subprocess.CalledProcessError) as error:
        print(f"Comparison failed: {error}")
        return "full", [], f"comparison unavailable ({type(error).__name__})"
    # Bad experiment data should fail here. Running compiler tests cannot
    # detect or repair that error.
    for status, path in changes:
        print(f"  {status} {path!r}")
        if status != "D" and RESEARCH.fullmatch(path):
            validate_research(path, Path(path).read_text(encoding="utf-8-sig"))
    if lower and selected[0] == "full":
        from ci_suites import layer_packages, locked_graph
        try:
            packages = layer_packages(changes, locked_graph())
        except (KeyError, ValueError, OSError) as error:
            return "full", [], f"workspace graph unavailable ({type(error).__name__})"
        if packages:
            return "layer", packages, "changed crates here, full integration at verified tip"
    return selected


def check_graph(metadata):
    """Check assumptions about the active Cargo workspace on every code run."""
    normalized = metadata.replace("\\\\", "/")
    if "archive/pre-v1" in normalized:
        raise ValueError("archived package in active workspace")
    if "docs/roadmap/scratchpad/" in normalized:
        raise ValueError("scratchpad input in active workspace")
    packages = json.loads(metadata)["packages"]
    if not any(crate["name"] == "vibra-actors" for crate in packages):
        raise ValueError("actor crate missing from workspace")
    for crate in packages:
        if any(dep["name"] == "vibra-actors" for dep in crate["dependencies"]):
            raise ValueError("update selection for the new actor consumer " + crate["name"])


def check_test_consumers(consumer, source):
    """Catch new literal cross-crate test paths, including #[path] and include_str!."""
    # Other strings include the list of permitted launchers in the CLI's
    # source audit. Those paths are checked by the separate source-audits job.
    literal = (r'(?:#\s*\[\s*path\s*=|\binclude(?:_str|_bytes)?!\s*\()\s*'
               r'"[^"\n]*?\b(vibra-[a-z-]+/tests/it/[^"\n]+)"')
    for relative in re.findall(literal, source):
        path = "crates/" + relative
        scope, packages, _ = select([("M", path)])
        if scope == "focused" and consumer not in packages:
            raise ValueError(f"{consumer} reads {path} outside its selected test suites")


def stack_plan(env):
    # Always evaluate the normal plan first, including input validation.
    role = env.get("STACK_ROLE")
    selected = plan(env, lower=role == "lower")
    if role not in {"standalone", "lower"}:
        return "full", [], "unpruned integration matrix"
    return selected


def main():
    if sys.argv[1:] == ["--check-graph"]:
        from ci_suites import check_host_inputs, verify_graph
        metadata = subprocess.check_output(
            ["cargo", "metadata", "--locked", "--offline", "--format-version", "1", "--no-deps"]
        ).decode("utf-8")
        check_graph(metadata)
        graph = verify_graph(json.loads(metadata))
        for file in git("ls-files", "-z", "--", "crates/*/*.rs").decode().split("\0"):
            if file:
                path = Path(file)
                source = path.read_text(encoding="utf-8")
                check_test_consumers(path.parts[1], source)
                check_host_inputs(path, source, graph)
        return
    if sys.argv[1:]:
        raise SystemExit("expected no arguments or --check-graph")
    scope, packages, reason = stack_plan(os.environ)
    names = " ".join(packages)
    message = f"CI scope **{scope}** — {reason}. {names}"
    print(message)
    with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a", encoding="utf-8") as summary:
        print(message, file=summary)
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
        print(f"scope={scope}", file=output)
        key = "cases" if scope == "fixtures" else "packages"
        print(f"{key}={names}", file=output)


if __name__ == "__main__":
    main()
