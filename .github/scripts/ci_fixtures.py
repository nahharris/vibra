"""Stage only existing reader fixtures. A partial corpus never qualifies a target."""

from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib

from ci_corpus import entries, qualify

ROOT = Path("conformance")
CASE = re.compile(r"(SRC-(?:DECL|EXPR|FMT|READER))/(V2-\1-[a-zA-Z0-9-]+)")
FILE = re.compile(r"(?:input|formatted)\.vib(?:on)?|tree\.vibon")


def documents(root, case):
    match = CASE.fullmatch(case)
    if not match:
        raise ValueError("unexpected reader case path")
    folder = root / "cases" / case
    files = {file.name for file in entries(folder) if file != folder}
    manifest = tomllib.loads((folder / "case.toml").read_text(encoding="utf-8"))
    if (manifest["id"] != match[2] or manifest["operation"] != "reader"
            or manifest["profile"] != "readerV2"):
        raise ValueError("not an independent reader case")
    inputs = manifest["inputs"]
    if inputs == {"source": "input.vib"}:
        names = {"input.vib"}
    elif inputs in ({"data": ["input.vibon"]}, {"data": ["input.vib"]}):
        names = set(inputs["data"])
    else:
        raise ValueError("unrecognized reader inputs")
    expect = manifest["expect"]
    for key in ("tree", "formatted"):
        if key in expect:
            names.add(expect[key])
    if (files != names | {"case.toml"} or not all(FILE.fullmatch(name) for name in names)
            or not all((folder / name).is_file() for name in names)):
        raise ValueError("unrecognized reader case layout")
    return names


def check_parity(root, cases):
    inventory = (root / "native-parity.tsv").read_text(encoding="utf-8")
    executable = {row.split("\t", 1)[0] for row in inventory.splitlines()}
    if any(Path(case).name in executable for case in cases):
        raise ValueError("case participates in native parity")


def affected(changes, root=ROOT):
    """All paths must modify existing declared inputs or snapshots."""
    cases = {}
    try:
        for status, path in changes:
            prefix = "conformance/cases/"
            if status != "M" or not path.startswith(prefix):
                return []
            case, _, name = path[len(prefix):].rpartition("/")
            if not FILE.fullmatch(name):
                return []
            if case not in cases:
                cases[case] = documents(root, case)
            if name not in cases[case]:
                return []
        check_parity(root, cases)
    except (KeyError, TypeError, OSError, ValueError):
        return []
    return sorted(cases)


def run(cases, command, root=ROOT):
    if not cases or len(set(cases)) != len(cases):
        raise ValueError("expected distinct reader cases")
    check_parity(root, cases)
    with tempfile.TemporaryDirectory() as temp:
        staged = Path(temp)
        shutil.copyfile(root / "rules.tsv", staged / "rules.tsv")
        if (root / "rules").exists():
            shutil.copytree(root / "rules", staged / "rules")
        for case in cases:
            names = documents(root, case)
            dest = staged / "cases" / case
            dest.mkdir(parents=True)
            for name in names | {"case.toml"}:
                shutil.copyfile(root / "cases" / case / name, dest / name)
        with tempfile.TemporaryFile() as output:
            status = qualify(staged, [*command, "--no-cache", "--root", str(staged / "cases")],
                             stdout=output)
            output.seek(0)
            lines = output.read().decode("utf-8")
        print(lines, end="")
        if status:
            raise subprocess.CalledProcessError(status, command)
        passed = [line[5:] for line in lines.splitlines() if line.startswith("PASS ")]
        if sorted(passed) != sorted(Path(case).name for case in cases):
            raise ValueError("passing case IDs differ from selection")


if __name__ == "__main__":
    run(sys.argv[1:], ["target/debug/vibra-conformance"])
