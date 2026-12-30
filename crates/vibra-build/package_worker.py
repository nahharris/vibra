"""Package a private Windows x64 runtime beside a source-built vibra-dev."""
import hashlib
from pathlib import Path
import subprocess
import sys
import tempfile


def digest(data):
    return "sha256:" + hashlib.sha256(data).hexdigest()


def package(release, bin_dir):
    triple = "x86_64-pc-windows-msvc"
    installed = bin_dir / "vibra-toolchain" / triple
    archive = (installed / "archive.vibon").read_bytes()
    bridge = Path(__file__).resolve().parents[1] / "vibra-nexus-bridge"
    dll = "vibra_nexus_bridge.dll"
    artifacts = {name: (release / name).read_bytes() for name in (dll, dll + ".lib")}
    with tempfile.TemporaryDirectory() as work:
        shim = Path(work) / "entry.obj"
        subprocess.run(["rustc", "--edition=2024", "--target", triple,
                        "--crate-type=lib", "--emit=obj", "-Cpanic=abort", "-O",
                        str(bridge / "worker_main.rs"), "-o", str(shim)], check=True)
        artifacts["entry.obj"] = shim.read_bytes()
    pin = ('{\n  format = @developmentRuntime.v1\n'
           f'  archivePin = "{digest(archive)}"\n'
           f'  runtime = "{digest(artifacts[dll])}"\n'
           f'  imports = "{digest(artifacts[dll + ".lib"])}"\n'
           f'  entry = "{digest(artifacts["entry.obj"])}"\n}}\n')
    root = installed / "worker"
    root.mkdir()
    for name, data in artifacts.items():
        (root / name).write_bytes(data)
    (root / "runtime.vibon").write_bytes(pin.encode())


if __name__ == "__main__":
    package(*(Path(arg).resolve() for arg in sys.argv[1:]))
