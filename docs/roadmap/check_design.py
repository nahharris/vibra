"""Check release design handoffs with Python 3.10+ and no dependencies."""

import re
from graphlib import CycleError, TopologicalSorter
from pathlib import Path


def require(ok, path, message):
    if not ok:
        raise ValueError(f"{path}: {message}")


def load(path):
    return path.read_text(encoding="utf-8")


def check_milestone(folder):
    path = folder / "README.md"
    text = load(path)
    require("## Step table" in text, path, "missing step table")
    graph, landed, guides = {}, set(), set()
    table = text.split("## Step table", 1)[1].split("\n## ", 1)[0]
    for line in table.splitlines():
        if not line.startswith("|") or line.startswith(("| Step |", "| ---")):
            continue
        fields = [v.strip() for v in line.strip("|").split("|")]
        require(len(fields) == 6, path, f"expected six fields in {line}")
        key, _, link, blockers, state, evidence = fields
        require(re.fullmatch(r"[0-9]{2,}", key) and key not in graph,
                path, f"invalid or repeated step {key}")
        match = re.fullmatch(r"\[(.+?)\]\((steps/[\w.-]+\.md)\)", link)
        require(match, path, f"step {key} needs a local brief")
        title, name = match.groups()
        guide = folder / name
        guides.add(guide)
        body = load(guide)
        require(body.splitlines()[:1] == [f"# {key} {title}"], guide,
                "brief title differs from tracker")
        require("## Work\n" in body and "## Acceptance\n" in body
                and re.search(r"^- \[[ x]\] .+", body.split("## Acceptance\n", 1)[1], re.M),
                guide, "expected work and acceptance checklist")
        deps = [] if blockers == "—" else [x.strip() for x in blockers.split(",")]
        require(len(set(deps)) == len(deps), path, f"duplicate blocker for {key}")
        graph[key] = set(deps)
        require(state in {"not started", "in progress", "landed"}, path,
                f"invalid status for {key}")
        if state == "landed":
            require(evidence not in {"", "—"}, path, f"no evidence for {key}")
            landed.add(key)

    require(graph, path, "no steps")
    require(guides == set((folder / "steps").glob("*.md")), path, "untracked brief")
    for key, deps in graph.items():
        require(deps <= graph.keys(), path, f"{key} has unknown blockers {deps - graph.keys()}")
        if key in landed:
            require(deps <= landed, path, f"{key} landed ahead of {deps - landed}")
    try:
        list(TopologicalSorter(graph).static_order())
    except CycleError as error:
        raise ValueError(f"{path}: blocker cycle {error.args[1]}") from error
    # In an acyclic graph every step reaches the exit iff it is the only sink.
    ends = graph.keys() - set().union(*graph.values())
    require(ends == {next(reversed(graph))}, path, f"disconnected exit, final steps {ends}")
    return len(graph)


def check(root):
    index = load(root / "README.md")
    require("(docs/roadmap/design.md)" in load(root.parent.parent / "AGENTS.md"),
            root, "restore the design workflow pointer in AGENTS.md")
    require("(design.md)" in index and (root / "design.md").is_file(), root,
            "restore the shared workflow link")
    count = 0
    for release in sorted(root.glob("v[0-9]*")):
        if not release.is_dir() or release.name in {"v0.0.1", "v0.0.2"}:
            continue
        milestones = list(release.glob("m[0-9]*"))
        # Existing future roadmaps contain scope sketches only.
        if release.name in {"v0.0.4", "v0.0.5"} and not any(
            (release / name).exists() for name in ("design.md", "contracts.md", "handoff.md")
        ) and not any((m / "steps").exists() or "## Step table" in load(m / "README.md")
                      for m in milestones):
            continue
        require(f"({release.name}/README.md)" in index, release, "unindexed release")
        summary = load(release / "README.md")
        for name in ("design.md", "contracts.md", "handoff.md"):
            require(f"({name})" in summary and load(release / name).strip(),
                    release, f"missing or unlinked {name}")
        require(milestones, release, "missing milestones")
        for name in re.findall(r"\((m[0-9]+)/README\.md\)", summary):
            require((release / name / "README.md").is_file(), release, f"missing {name}")
        for section in ("User stories", "Implementation decisions", "Testing decisions"):
            require(f"## {section}\n" in load(release / "design.md"), release,
                    f"missing design section {section}")
        for folder in sorted(milestones):
            require(f"({folder.name}/README.md)" in summary, release,
                    f"unlinked milestone {folder.name}")
            count += check_milestone(folder)
    for name in re.findall(r"\((v[0-9]+\.[0-9]+\.[0-9]+)/README\.md\)", index):
        require((root / name / "README.md").is_file(), root, f"missing release {name}")
    require(count, root, "no release designs found")
    return count


if __name__ == "__main__":
    try:
        print(f"Verified {check(Path(__file__).resolve().parent)} step briefs and blockers")
    except (OSError, ValueError) as error:
        raise SystemExit(str(error)) from error
