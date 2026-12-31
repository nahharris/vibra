"""Bundle a completed system archive beside the toolchain, before distribution.

Run on the packaging host, never at project build time. The caller supplies
the system build directory and the package's binary directory. A fresh
platform directory is required so packaging cannot refresh an installed pin.
"""

import argparse
import hashlib
import platform
from pathlib import Path


HOSTS = {
    ("Windows", "amd64"): ("x86_64-pc-windows-msvc", "vibra_nexus_bridge.lib"),
    ("Linux", "x86_64"): ("x86_64-unknown-linux-gnu", "libvibra_nexus_bridge.a"),
    ("Darwin", "arm64"): ("aarch64-apple-darwin", "libvibra_nexus_bridge.a"),
}


def package(system: Path, destination: Path) -> None:
    host = platform.system(), platform.machine().lower()
    if host not in HOSTS:
        raise SystemExit(f"unsupported packaging host {host}")
    triple, filename = HOSTS[host]
    source = system / filename
    directory = destination / "vibra-toolchain" / triple
    directory.mkdir(parents=True, exist_ok=False)
    installed = directory / filename
    digest = hashlib.sha256()
    with source.open("rb") as stream, installed.open("xb") as archive:
        while chunk := stream.read(1024 * 1024):
            digest.update(chunk)
            archive.write(chunk)
    identity = f"sha256:{digest.hexdigest()}"
    record = (
        "{\n"
        "  format = @archivePin.v1\n"
        f'  triple = "{triple}"\n'
        f'  digest = "{identity}"\n'
        "}\n"
    )
    with (directory / "archive.vibon").open("xb") as pin:
        pin.write(record.encode("utf-8"))
    print(f"system archive {triple} {identity}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("system", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    package(args.system, args.destination)
