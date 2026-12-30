"""Hosted checks for the exact distribution asset, including failed installs."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tempfile

from package_archive import HOSTS


# Frozen observations for this release. A consistently wrong package and
# --requirements transcript must fail even if they agree with one another.
EXPECTED = {
    "x86_64-pc-windows-msvc": (
        "Visual Studio C++ tools for x64 (MSVC link.exe) and Windows SDK",
        "10.0.26100.0", "14.52.37025", "14.52.37025",
    ),
    "x86_64-unknown-linux-gnu": (
        "GNU C compiler, linker and glibc development files",
        "glibc 2.43", "cc (Ubuntu 15.2.0-16ubuntu1) 15.2.0",
        "GNU ld (GNU Binutils for Ubuntu) 2.46",
    ),
    "aarch64-apple-darwin": (
        "Apple developer tools (clang, ld, xcrun) and macOS SDK",
        "26.5", "Apple clang version 21.0.0 (clang-2100.1.1.101)",
        "@(#)PROGRAM:ld PROJECT:ld-1267",
    ),
}


def require(condition, reason):
    if not condition:
        raise RuntimeError(reason)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def inventory(directory):
    return {p.relative_to(directory).as_posix(): digest(p)
            for p in directory.rglob("*") if p.is_file()}


def run(executable, cwd, *args, env=None, exit_code=0):
    child = subprocess.run(
        [executable, *args], cwd=cwd, env=env, stdin=subprocess.DEVNULL,
        capture_output=True, timeout=90, check=False,
    )
    require(child.returncode == exit_code, f"{executable} {args}: {child!r}")
    require(bool(child.stderr) == bool(exit_code), child)
    print(executable.name, *args, "exit", child.returncode)
    return child


def check_inventory(rows, usage, reference):
    surface = (Path(__file__).resolve().parents[2] / "docs/spec/05-tooling.md").read_text("utf8")
    syntax = surface.split("## Command surface", 1)[1].split("```text", 1)[1].split("```", 1)[0]
    prefix = "vibra [GLOBAL...] "
    lines = [line for line in syntax.splitlines() if line.startswith(prefix)]
    require(len(rows) == len(lines) == 24 and sum(r["supported"] for r in rows) == 18, rows)
    expected = []
    for line, row in zip(lines, rows, strict=True):
        words = line.removeprefix(prefix).split()
        command = " ".join(words[:2]) if words[0] in ("edit", "project") else words[0]
        supported = words[0] not in ("project", "mcp")
        require(row["command"] == command and row["supported"] is supported, row)
        expected.append("  " + line + ("" if supported else " (unavailable)"))
    require([line for line in usage if line.startswith("  " + prefix)] == expected, usage)
    # Every token in this document is fixed ASCII except the space inside
    # a two-word command. Compare tokens to ignore VIBON layout only.
    def strings(values):
        return "[" + " ".join(map(json.dumps, values)) + "]"

    entries = [
        "{command = " + json.dumps(row["command"]) +
        " operations = " + strings(row["operations"]) +
        " profiles = " + strings(row["profiles"]) +
        " supported = " + json.dumps(row["supported"]) +
        " schemaIds = " + strings(row["schemaIds"]) + "}"
        for row in rows
    ]
    document = "{format = @referenceCommands.v2 commands = [" + " ".join(entries) + "]}"
    tokens = r'"[^"]*"|[{}\[\]:]|[^\s"{}\[\]:]+'
    require(re.findall(tokens, document) == re.findall(tokens, reference), reference)
    print("installed help, reference and command surface agree on 24 commands")


def successful_payload(cli, project, *args):
    # Human commands can log success on stderr. Check the machine verdict
    # and the command's own result instead of matching a human notice.
    doc = json.loads(run(cli, project, "--format", "json", *args).stdout)
    require(doc["result"] == "@command.ok" and doc["status"] == "passed"
            and doc["limits"]["complete"], doc)
    return doc["payload"]


def check_examples(cli, work):
    hello = work / "hello"
    shutil.copytree(Path(__file__).resolve().parents[2] / "examples/hello", hello)
    checked = successful_payload(cli, hello, "check")
    require(checked["accepted"], checked)
    source = hello / "src/hello/greeting.vib"
    before = source.read_bytes()
    preview = successful_payload(cli, hello, "fmt", "src/hello/greeting.vib")
    require(not preview["written"] and not preview["durable"]
            and preview["text"] and source.read_bytes() == before, preview)
    for operands, count in [((), 2), (('@tests.greeting."greets by name"',), 1)]:
        tests = successful_payload(cli, hello, "test", *operands)
        require(tests["passed"] == tests["selected"] == count, tests)
    unavailable = subprocess.run(
        [cli, "--format", "json", "project", "inspect"], cwd=hello,
        stdin=subprocess.DEVNULL, capture_output=True, check=False, timeout=90,
    )
    require(unavailable.returncode == 4 and not unavailable.stderr
            and json.loads(unavailable.stdout)["result"] == "@command.unavailable", unavailable)

    # Use the complete source shipped with the plugin. The caller gives
    # the program a directory and a single name, never the whole workspace.
    plugin = Path(__file__).resolve().parents[2] / "plugins/vibra"
    project = work / "word stats"
    shutil.copytree(plugin / "skills/vibra-language/examples/word-stats", project)
    checked = successful_payload(cli, project, "check")
    require(checked["accepted"], checked)
    tested = successful_payload(cli, project, "test")
    require(tested["selected"] == tested["passed"] == 6, tested)
    notes = project / "notes"
    notes.mkdir()
    (notes / "sample.txt").write_bytes(b"the quick fox\njumps over\n")
    (notes / "denied.csv").write_bytes(b"must not read")
    expected = b"lines: 2\nwords: 5\nlongest: 13\n"
    require(run(cli, project, "run", "@app", "--", "notes", "sample.txt").stdout == expected,
            "unexpected interpreter report")
    built = successful_payload(cli, project, "build", "@app")
    binary = (project / built["executable"]).resolve(strict=True)
    require(binary.is_relative_to((project / ".vibra-build").resolve(strict=True)), binary)
    require(run(binary, project, "notes", "sample.txt").stdout == expected,
            "unexpected native report")
    denied = subprocess.run([binary, "notes", "denied.csv"], cwd=project, timeout=30,
                            stdin=subprocess.DEVNULL, capture_output=True, check=False)
    require(denied.returncode == 1 and not denied.stdout, denied)
    print("word statistics: six tests, interpreter and native output, denied file")


def check_help(cli, work):
    help_text = run(cli, work, "--help").stdout.splitlines()
    require(b"  vibra [GLOBAL...] build [TARGET] [--target TRIPLE]" in help_text, help_text)
    doc = json.loads(run(cli, work, "--format", "json", "help").stdout)
    require(doc["result"] == "@command.ok" and doc["limits"]["complete"], doc)
    rows = doc["payload"]["capabilities"]
    require(doc["toolVersion"] == "0.0.3", doc["toolVersion"])
    reference = json.loads(run(cli, work, "--format", "json", "reference", "commands").stdout)
    check_inventory(rows, [line.decode("utf-8") for line in help_text], reference["payload"]["text"])
    build, = [row for row in rows if row["command"] == "build"]
    require(build["supported"] is True and build["profiles"] == ["nativeV1"]
            and build["operations"] == ["workspaceBuild"], build)
    require([row for row in rows if "workspaceBuild" in row["operations"]] == [build], rows)
    print("installed build inventory", json.dumps(build, sort_keys=True))


def verify(asset, work, install):
    triple, archive_name = HOSTS[platform.system(), platform.machine().lower()]
    windows = os.name == "nt"
    suffix = ".exe" if windows else ""
    extension = ".zip" if windows else ".tar.gz"
    name = asset.name.removesuffix(extension)
    require(name.endswith("-" + triple) and name != asset.name, asset)
    checksum = asset.with_name(asset.name + ".sha256").read_bytes()
    require(checksum == f"{digest(asset)}  {asset.name}\n".encode(), "wrong package checksum")
    if windows:
        shutil.unpack_archive(asset, work)
    else:
        shutil.unpack_archive(asset, work, filter="data")
    root = work / name
    installer = root / ("vibra-install" + suffix)
    cli = "vibra" + suffix
    tools = f"vibra-toolchain/{triple}/"
    archive = root / tools / archive_name
    requirements = (root / "REQUIREMENTS.txt").read_bytes()
    tools_line, sdk, compiler, linker = EXPECTED[triple]
    expected_text = (f"Vibra native build requirements for {triple}\n{tools_line}\n"
                     f"SDK: {sdk}\nCompiler: {compiler}\nLinker: {linker}\n").encode()
    require(requirements == expected_text, (requirements, expected_text))
    print(requirements.decode(), end="")
    files = inventory(root)
    require(files.keys() == {installer.name, "REQUIREMENTS.txt", cli, "LICENSE",
                             tools + "archive.vibon", tools + archive_name}, files)
    require(run(installer, work, "--requirements").stdout == requirements, requirements)
    destination = work / "user installation"
    if windows:
        # os.environ exposes uppercase Windows keys. A normal dict would
        # otherwise preserve the host locator alongside a mixed-case copy.
        missing = os.environ.copy()
        missing["PROGRAMFILES(X86)"] = str(work / "unavailable")
        require(run(installer, work, "--requirements", env=missing).stdout == requirements,
                "inspection requires installed Visual Studio")
        failed = run(installer, work, destination, env=missing, exit_code=1)
        require(b"no usable MSVC linker" in failed.stderr and failed.stdout == requirements,
                failed)
        require(not destination.exists(), "wrote before checking the linker")
    pin = root / tools / "archive.vibon"
    original_pin = pin.read_bytes()
    require(original_pin.count(triple.encode()) == 1, "missing or repeated pin target")
    retry = work / "after pin restoration"
    pin.write_bytes(original_pin.replace(triple.encode(), b"other-platform"))
    failed = run(installer, work, retry, exit_code=1)
    require(b"system archive disagrees with the installed pin" in failed.stderr
            and failed.stdout == requirements, failed)
    require(not retry.exists(), "wrote before checking the pin target")
    pin.write_bytes(original_pin)
    require(inventory(root) == files, "restoring the pin changed the package")
    run(installer, work, retry)
    expected = {k: v for k, v in files.items() if k not in {installer.name, "REQUIREMENTS.txt"}}
    require(inventory(retry) == expected, "pin restoration did not recover installation")
    # Alter only the final archive byte. Check the digest against the
    # packaged pin before restoring the byte and retrying the same path.
    with archive.open("r+b") as stream:
        stream.seek(-1, os.SEEK_END)
        original = stream.read(1)
        stream.seek(-1, os.SEEK_END)
        stream.write(bytes([original[0] ^ 1]))
    failed = run(installer, work, destination, exit_code=1)
    require(b"system archive disagrees with the installed pin" in failed.stderr
            and failed.stdout == requirements, failed)
    require(not destination.exists(), "wrote before verifying the pin")
    with archive.open("r+b") as stream:
        stream.seek(-1, os.SEEK_END)
        stream.write(original)
    require(inventory(root) == files, "did not restore the exact package")
    run(installer, work, destination)
    require(inventory(destination) == expected, "installed files differ")
    (destination / "sentinel").write_bytes(b"preserve the previous installation")
    before = inventory(destination)
    run(installer, work, destination, exit_code=1)
    require(inventory(destination) == before, "overwrote an existing installation")
    check_help(destination / cli, work)
    check_examples(destination / cli, work)
    if install is not None:
        # Keep the extra sentinel confined to the overwrite test above.
        # The comparison takes its inputs from a second, clean installation.
        run(installer, work, install.resolve())
        require(inventory(install) == expected, "different offline comparison inputs")
        check_help(install.resolve() / cli, work)
        print(f"comparison CLI {expected[cli]} system archive {expected[tools + archive_name]}")
    print(f"verified packaged installer and command {triple} {digest(asset)}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("asset", type=Path)
    parser.add_argument("--install", type=Path, help="fresh destination for offline comparisons")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="vibra-bundle-") as folder:
        verify(args.asset.resolve(strict=True), Path(folder), args.install)
