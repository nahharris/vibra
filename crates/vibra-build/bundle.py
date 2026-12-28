"""Assemble one distribution from the release binaries on their target host."""

import argparse
import hashlib
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tempfile
import tomllib

from package_archive import HOSTS, package


def sha256(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def assemble(tag, system, binaries, output):
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9.-]+)?", tag):
        raise ValueError(f"expected a release tag, got {tag!r}")
    manifest = Path(__file__).resolve().parents[2] / "Cargo.toml"
    release = tomllib.loads(manifest.read_text("utf-8"))["workspace"]["package"]["version"]
    if tag.partition("-")[0] != f"v{release}":
        raise ValueError(f"package tag {tag!r} disagrees with toolchain {release}")
    triple, _ = HOSTS[platform.system(), platform.machine().lower()]
    suffix = ".exe" if os.name == "nt" else ""
    name = f"vibra-{tag}-{triple}"
    output.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="vibra-package-") as tmp:
        root = Path(tmp) / name
        root.mkdir()
        for command in ("vibra", "vibra-install"):
            shutil.copy2(binaries / (command + suffix), root)
        shutil.copy2(Path(__file__).resolve().parents[2] / "LICENSE", root)
        package(system, root)
        requirements = subprocess.run(
            [root / ("vibra-install" + suffix), "--requirements"],
            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, cwd=root,
            check=True, timeout=30,
        ).stdout
        if triple.encode() not in requirements:
            raise ValueError("installer targets a different platform")
        (root / "REQUIREMENTS.txt").write_bytes(requirements)
        for item in sorted(root.rglob("*")):
            if item.is_file():
                print(f"{sha256(item)}  {item.relative_to(root).as_posix()}")
        asset = Path(shutil.make_archive(
            str(output.resolve() / name), "zip" if suffix else "gztar",
            root_dir=tmp, base_dir=name,
        ))
    line = f"{sha256(asset)}  {asset.name}\n"
    asset.with_name(asset.name + ".sha256").write_bytes(line.encode("ascii"))
    print(line, end="")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag")
    parser.add_argument("--system", type=Path, default=Path("target/nexus-system/release"))
    parser.add_argument("--binaries", type=Path, default=Path("target/release"))
    parser.add_argument("--output", type=Path, default=Path("dist"))
    args = parser.parse_args()
    assemble(args.tag, args.system, args.binaries, args.output)
