"""Prepare only the inputs needed by the two checkout-free Windows jobs."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil

RUN = Path("docs/roadmap/v0.0.2/m3/repair/runs")
SCRIPTS = Path(__file__).resolve().parent
LOCKS = {".vibra-lock", "gate-pure/.vibra-lock"}


def listing(name, tree, kit):
    original = RUN / "listings" / f"{name}.json"
    expected = json.loads(original.read_bytes())
    actual = {p.relative_to(tree).as_posix(): p for p in tree.rglob("*") if p.is_file()}
    if len(expected) != 15 or set(actual) != {e["path"] for e in expected} - LOCKS:
        raise ValueError(f"{tree} does not match the registered project inventory")
    for entry in expected:
        relative = entry["path"]
        # The release number changes the approval's toolchain digest.
        # Both states use the independent M3 pin. All other bytes and
        # the approval length stay bound to the earlier repair exercise.
        if relative == "approvals/gate.vibon":
            if entry["sha256"] != "586a4b19684d51479962490d4a971d99d14a64ac831ffc2742fd69ef2c963a87":
                raise ValueError("unexpected historical approval")
            entry["sha256"] = "e9b7f0bd79174188247ee83c02bcd7d6fc11a63ae83936f7a2b3a691fae6f84e"
        raw = b"" if relative in LOCKS else actual[relative].read_bytes()
        if len(raw) != entry["length"] or hashlib.sha256(raw).hexdigest() != entry["sha256"]:
            raise ValueError(f"{tree}/{relative} differs from the registered {name}")
        if name == "baseline" and relative not in LOCKS:
            target = kit / "examples/repair/seeded" / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(raw)
    (kit / "oracle" / original.name).write_text(json.dumps(expected), encoding="utf-8")


def preview(kit):
    rows = (RUN / "log.tsv").read_text(encoding="utf-8").splitlines()
    row, = (line.split("\t") for line in rows if line.startswith("7\t"))
    args = json.loads(row[3])
    if args[5:8] != ["edit", "replace", "@gate.tally.readNote.do"]:
        raise ValueError("registered preview has changed")
    # Transfer one quoted literal, never a shell command or a session log.
    operand = args[8]
    if not isinstance(json.loads(operand), str):
        raise ValueError("expected the replacement text as a quoted string")
    (kit / "oracle/operand.txt").write_bytes(operand.encode("utf-8"))


def prepare(destination):
    destination.mkdir()
    kit = destination / "install"
    (kit / "oracle").mkdir(parents=True)
    listing("baseline", Path("examples/repair/seeded"), kit)
    listing("final", Path("examples/gate"), kit)
    preview(kit)
    shutil.copyfile("examples/repair/common.ps1", kit / "examples/repair/common.ps1")
    for name in ("repair.ps1", "install-child.ps1", "install.ps1", "offline-user.ps1"):
        shutil.copyfile(SCRIPTS / name, kit / name)
    runtime = destination / "runtime"
    runtime.mkdir()
    shutil.copyfile(SCRIPTS / "runtime.ps1", runtime / "runtime.ps1")
    for folder in (kit, runtime):
        shutil.copyfile(SCRIPTS / "clean-host.ps1", folder / "clean-host.ps1")
        for item in sorted(folder.rglob("*")):
            if item.is_file():
                print(hashlib.sha256(item.read_bytes()).hexdigest(), item.relative_to(destination))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    prepare(parser.parse_args().destination)
