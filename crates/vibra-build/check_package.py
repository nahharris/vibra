"""Hosted checks for the exact distribution asset, including failed installs."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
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


def check_help(cli, work):
    help_text = run(cli, work, "--help").stdout.splitlines()
    require(b"  vibra [GLOBAL...] build [TARGET] [--target TRIPLE]" in help_text, help_text)
    doc = json.loads(run(cli, work, "--format", "json", "help").stdout)
    require(doc["result"] == "@command.ok" and doc["limits"]["complete"], doc)
    rows = doc["payload"]["capabilities"]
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
