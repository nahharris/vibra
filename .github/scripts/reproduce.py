"""Compare the complete output of two offline public builds.

The host job supplies two clean checkouts and runs this process and its
children under the host's network restriction. Reuse one installed release
candidate. Compiling a different compiler or runtime would change an input.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
import sys
import tempfile
import time

CASE = Path("conformance/cases/TOOL/V2-TOOL-build-second/tree")
SEMANTIC = "sha256:485de961d8d234ae274fc9db0b3273c06cc7e5d5029aa07481fdc771c4f386bc"
REVISION = "sha256:231d0f2c760c67ae9ff8801139038bffd9777ecf8ad2b1ef932b3f92a1635ddc"


def require(condition, detail):
    if not condition:
        raise RuntimeError(detail)


def digest(data):
    return "sha256:" + hashlib.sha256(data).hexdigest()


def sources(project):
    files = {p.relative_to(project).as_posix(): digest(p.read_bytes())
             for p in project.rglob("*") if p.is_file()
             and p.relative_to(project).parts[0] != ".vibra-build"}
    require(files.keys() == {"project.vibon", "src/app/main.vib", "src/other/main.vib"},
            f"unexpected starting tree: {files}")
    return files


def inputs(project, install):
    binary, archive, _ = install
    package = {}
    for member in (binary, archive, archive.with_name("archive.vibon")):
        require(member.is_file() and not member.is_symlink(), f"missing package input {member}")
        package[member.name] = digest(member.read_bytes())
    return sources(project), package


def run(command, root, env, code):
    output = subprocess.run(command, cwd=root, env=env, stdin=subprocess.DEVNULL,
                            capture_output=True, timeout=180, check=False)
    require(output.returncode == code and not output.stderr,
            f"{command}: exit {output.returncode}, out={output.stdout[:1024]!r}, err={output.stderr[:1024]!r}")
    return output.stdout


def installed(root, cli, triple):
    """Give the build its own identical installation, temp and cache roots."""
    root.mkdir()
    name = "vibra_nexus_bridge.lib" if os.name == "nt" else "libvibra_nexus_bridge.a"
    toolchain = Path("vibra-toolchain") / triple
    bin_dir = root / "bin"
    bin_dir.mkdir()
    binary = Path(shutil.copy2(cli, bin_dir / cli.name))
    shutil.copytree(cli.parent / toolchain, bin_dir / toolchain)
    archive = bin_dir / toolchain / name
    pin = archive.with_name("archive.vibon")
    for member in (binary, archive, pin):
        require(member.is_file() and not member.is_symlink(), str(member))
        require(member.read_bytes() == (cli.parent / member.relative_to(bin_dir)).read_bytes(),
                f"copy did not preserve {member}")
    env = os.environ.copy()
    for var in ("TMP", "TEMP", "TMPDIR", "CARGO_HOME", "CARGO_TARGET_DIR", "XDG_CACHE_HOME"):
        path = root / var
        path.mkdir()
        env[var] = str(path)
    env["CARGO_NET_OFFLINE"] = "true"
    return binary, archive, env


def build(checkout, install, triple, fixed):
    binary, archive, env = install
    project = checkout / CASE
    output = project / ".vibra-build"
    require(not output.exists() and not output.is_symlink(), f"stale output: {output}")
    require(inputs(project, install) == fixed, f"inputs changed before build in {checkout}")
    args = [binary, "--format", "json", "build", "@other", "--target", triple]
    started = int(time.time())
    raw = run(args, project, env, 0)
    finished = int(time.time())
    print(f"build interval in Unix seconds [{started}, {finished}] for {checkout}")
    require(inputs(project, install) == fixed, f"inputs changed during build in {checkout}")
    require(raw.endswith(b"\n") and raw.count(b"\n") == 1, "expected one envelope")
    reply = json.loads(raw)
    require(reply["result"] == "@command.ok" and reply["status"] == "passed"
            and reply["workspaceRevision"] == REVISION, reply)
    payload = reply["payload"]
    require(reply["toolVersion"] == "0.0.3"
            and 'toolchain = {format = @toolchain.v2 version = "0.0.3" ' in payload["manifest"],
            "package and manifest must identify the same release")
    require(payload["target"] == "@other" and payload["triple"] == triple
            and payload["semanticIdentity"] == SEMANTIC, payload)
    slot = hashlib.sha256(f"vibraBuildSlotV1\0@other\0{triple}".encode()).hexdigest()
    name = "program.exe" if os.name == "nt" else "program"
    relative = payload["executable"]
    expected = rf"\.vibra-build/{slot}/g[0-9a-f]{{32}}/{re.escape(name)}"
    require(re.fullmatch(expected, relative), relative)
    executable = project / PurePosixPath(relative)
    manifest = executable.with_name("program.build.vibon")
    for path in (executable, manifest):
        require(path.is_file() and not path.is_symlink()
                and path.resolve().is_relative_to(project.resolve()), f"bad path: {path}")
    exe, record = executable.read_bytes(), manifest.read_bytes()
    require(exe and record.endswith(b"\n"), "incomplete output pair")
    # The selected name varies per publication. Check it against the exact
    # pair in this checkout before comparing products across checkouts.
    selection = (
        "{\n  format = @buildSelection.v1\n  target = @other\n"
        f'  triple = "{triple}"\n  generation = "{executable.parent.name}"\n'
        f'  executableDigest = "{digest(exe)}"\n  manifestDigest = "{digest(record)}"\n'
        "}\n"
    ).encode()
    current = output / slot / "current.vibon"
    previous = output / slot / "previous.vibon"
    require(not current.is_symlink() and current.read_bytes() == selection,
            "selection disagrees with the generation or one of the raw files")
    require(not previous.exists() and not previous.is_symlink(), "unexpected previous build")
    require(payload["artifactIdentity"] == digest(exe), "wrong executable digest")
    if os.name == "nt":
        options = 'options = ["/NOLOGO" "/MACHINE:X64" "/SUBSYSTEM:CONSOLE" "/Brepro"]'
        require(payload["manifest"].count(options) == 1, "missing reproducible MSVC options")
    runtime = digest(archive.read_bytes())
    archive_input = f'{{kind = @archive profile = @system digest = "{runtime}"}}'
    linked = re.search(r' inputs = \[\{kind = @object digest = "(sha256:[0-9a-f]{64})"\} '
                       + re.escape(archive_input) + r' ', payload["manifest"])
    require(linked is not None, "expected the object followed by the exact system archive")
    output_row = f'outputs = [{{path = "{name}" digest = "{payload["artifactIdentity"]}"}}]'
    require(output_row in payload["manifest"], "embedded manifest does not describe this output")
    print(f"checkout {checkout} length {len(str(checkout))} generation {relative}")
    print(f"executable {len(exe)} bytes {digest(exe)} manifest {len(record)} bytes {digest(record)}")
    print(f"compiler package {digest(binary.read_bytes())} object {linked[1]} runtime {runtime}")
    # Log the complete producer record, including link inputs, object digest,
    # versions, ordered options, launch data digest and origins digest.
    print(payload["manifest"], flush=True)
    return executable, exe, record, payload["manifest"], (started, finished)


def archive_refusal(base, checkout, cli, triple, expected, fixed):
    """An unpinned runtime gets no output. Restore only its changed byte."""
    control = base / "control"
    project = control / CASE
    shutil.copytree(checkout / CASE, project, ignore=shutil.ignore_patterns(".vibra-build"))
    sources(project)
    install = installed(base / "control tools", cli, triple)
    binary, archive, env = install
    require(inputs(project, install) == fixed, "different baseline before archive mutation")
    with archive.open("r+b") as stream:
        stream.seek(-1, os.SEEK_END)
        original = stream.read(1)
        stream.seek(-1, os.SEEK_END)
        stream.write(bytes([original[0] ^ 1]))
    changed = inputs(project, install)
    require(changed[0] == fixed[0] and
            {name for name, value in changed[1].items() if value != fixed[1][name]} == {archive.name},
            "expected only the archive to change")
    args = [binary, "--format", "json", "build", "@other", "--target", triple]
    reply = json.loads(run(args, project, env, 3))
    require(inputs(project, install) == changed, "refused build modified an input")
    require(reply["result"] == "@command.operationalFailure" and reply["status"] == "unknown"
            and reply["workspaceRevision"] == REVISION, reply)
    require([d["code"] for d in reply["diagnostics"]] == ["@tool.incompatibleArtifact"], reply)
    payload = reply["payload"]
    require(payload["target"] == "@other" and payload["triple"] == triple, payload)
    for key in ("executable", "manifest", "artifactIdentity", "semanticIdentity"):
        require(payload[key] is None, payload)
    output = project / ".vibra-build"
    require(not output.exists() and not output.is_symlink(), "archive refusal left build output")
    with archive.open("r+b") as stream:
        stream.seek(-1, os.SEEK_END)
        stream.write(original)
    retry = build(control, install, triple, fixed)
    # Only the image, manifest file and canonical reply must match. Each
    # successful build has a distinct generation path and measurement time.
    require(retry[1:4] == expected[1:4], "restoring the pinned input did not reproduce the pair")
    print("archive refusal: @tool.incompatibleArtifact, no output, identical after repair")


def difference(left, right):
    """The first unequal byte or the start of an unpaired suffix."""
    if left == right:
        return None
    return next((i for i, (a, b) in enumerate(zip(left, right)) if a != b),
                min(len(left), len(right)))


def changed_ranges(left, right):
    """Half-open spans in raw file order. Account for an unpaired suffix."""
    start = None
    for i, (a, b) in enumerate(zip(left, right)):
        if a != b:
            if start is None:
                start = i
        elif start is not None:
            yield start, i
            start = None
    if start is None and len(left) != len(right):
        start = min(len(left), len(right))
    if start is not None:
        yield start, max(len(left), len(right))


def compare(label, left, right):
    offset = difference(left, right)
    if offset is None:
        print(f"{label} identical, {len(left)} bytes")
        return True
    print(f"{label} first difference at {offset:#x} ({offset}), lengths {len(left)} and {len(right)}")
    print(f"left {left[offset:offset+24].hex()} right {right[offset:offset+24].hex()}")
    changed = count = 0
    for start, end in changed_ranges(left, right):
        count += 1
        changed += end - start
        if count <= 32:
            print(f"{label} range [{start:#x}, {end:#x})")
    print(f"{label} {changed} differing byte positions in {count} ranges, first 32 shown at most")
    return False


def keep_pair(directory, product):
    """Keep the exact compared bytes, outside both trees and the temporary install."""
    executable, image, record, _, _ = product
    directory.mkdir(parents=True, exist_ok=False)
    (directory / executable.name).write_bytes(image)
    (directory / "program.build.vibon").write_bytes(record)


def two_clean_offline_builds_from_different_paths_are_byte_identical(cli, triple, left, right):
    if os.name != "nt":
        probe = Path(__file__).with_name("network-control.py")
        subprocess.run([sys.executable, "-I", "-B", probe], check=True, timeout=30)
        import runpy
        reports = runpy.run_path(str(Path(__file__).with_name("images.py")))
    require(left != right and len(str(left)) != len(str(right)), "use different checkout lengths")
    require(not left.is_relative_to(right) and not right.is_relative_to(left), "nested checkouts")
    require(left.parent == right.parent, "expected two checkouts in the same job directory")
    copies = left.parent / "compared-pairs"
    copies.mkdir()
    require(difference(b"xy", b"xyz") == 2 and difference(b"xy", b"xz") == 1,
            "comparison controls failed")
    require(list(changed_ranges(b"abcd", b"Abcd!")) == [(0, 1), (4, 5)]
            and list(changed_ranges(b"abcd", b"ax")) == [(1, 4)]
            and not list(changed_ranges(b"same", b"same")), "range reporting failed")
    with tempfile.TemporaryDirectory(prefix="vibra-repro-") as tmp:
        base = Path(tmp).resolve()
        a = installed(base / "a", cli, triple)
        b = installed(base / "another installation", cli, triple)
        fixed = inputs(left / CASE, a)
        require(inputs(right / CASE, b) == fixed, "unequal project or installation inputs")
        print("fixed project and installation digests", json.dumps(fixed, sort_keys=True), flush=True)
        if sys.platform == "linux":
            driver_inputs = reports["linux_inputs"]()
        first = build(left, a, triple, fixed)
        keep_pair(copies / "first", first)
        if sys.platform == "linux":
            require(driver_inputs == reports["linux_inputs"](), "inputs changed during first link")
            reports["linux_link_order"](first[3])
        elif sys.platform == "darwin":
            reports["macos_link_order"](first[3])
        # Ensure a whole-second timestamp cannot agree by accident.
        time.sleep(2)
        if sys.platform == "linux":
            require(driver_inputs == reports["linux_inputs"](), "Linux toolchain inputs changed")
        second = build(right, b, triple, fixed)
        keep_pair(copies / "second", second)
        if sys.platform == "linux":
            require(driver_inputs == reports["linux_inputs"](), "inputs changed during second link")
            reports["linux_link_order"](second[3])
        elif sys.platform == "darwin":
            reports["macos_link_order"](second[3])
        exe = compare("executable", first[1], second[1])
        manifest = compare("manifest", first[2], second[2])
        if os.name == "nt":
            inspector = Path(__file__).with_name("compare-pe.ps1")
            subprocess.run(["pwsh", "-NoProfile", "-NonInteractive", "-File", inspector,
                            "-Left", first[0], "-Right", second[0],
                            "-LeftStart", str(first[4][0]), "-LeftEnd", str(first[4][1]),
                            "-RightStart", str(second[4][0]), "-RightEnd", str(second[4][1])],
                           check=True, timeout=60)
        else:
            inspect = reports[{"linux": "elf", "darwin": "macho"}[sys.platform]]
            first_info = inspect(first[0])
            second_info = inspect(second[0])
            require(first_info == second_info, "image metadata differs")
        for checkout, install, product in ((left, a, first), (right, b, second)):
            prefixes = {str(checkout), str(install[0].parent), install[2]["TMP"],
                        install[2]["TEMP"], install[2]["TMPDIR"]}
            for prefix in prefixes:
                # VIBON string literals escape each Windows backslash.
                for spelling in {prefix, prefix.replace("\\", "/"), prefix.replace("\\", "\\\\")}:
                    for encoding in ("utf-8", "utf-16-le"):
                        needle = spelling.encode(encoding)
                        require(needle not in product[1] and needle not in product[2],
                                f"embedded local path {spelling!r} in {product[0]}")
        require(exe and manifest, "the two raw output pairs differ")
        require(first[3] == second[3], "different embedded canonical manifests")
        require(first[0].parent.name != second[0].parent.name, "reused generation name")
        for number, product in enumerate((first, second)):
            destination = base / f"standalone-{number}"
            destination.mkdir()
            moved = Path(shutil.copy2(product[0], destination / product[0].name))
            require(moved.read_bytes() == product[1], "relocation changed the bytes")
            if sys.platform == "darwin":
                # Verify the actual standalone file, with the linker's signature intact.
                subprocess.run(["/usr/bin/codesign", "--verify", "--strict", moved],
                               check=True, timeout=60)
            require(run([moved], destination, os.environ.copy(), 7) == b"", "unexpected stdout")
            launched = moved.read_bytes()
            require(launched == product[1], "standalone program changed during launch")
            print(f"standalone {number} {triple} {digest(launched)} exit 7, empty streams")
        archive_refusal(base, left, cli, triple, first, fixed)
        print(f"two_clean_offline_builds_from_different_paths_are_byte_identical {triple}: both exited 7")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("triple", choices=["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "aarch64-apple-darwin"])
    parser.add_argument("left", type=Path)
    parser.add_argument("right", type=Path)
    args = parser.parse_args()
    two_clean_offline_builds_from_different_paths_are_byte_identical(
        args.cli.resolve(strict=True), args.triple,
        args.left.resolve(strict=True), args.right.resolve(strict=True),
    )
