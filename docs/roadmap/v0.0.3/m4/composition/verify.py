"""Check the intended computations in the current language in a disposable project."""
from pathlib import Path
from tempfile import TemporaryDirectory
import shutil
import subprocess
import sys

root = Path(__file__).resolve().parent
cli = Path(sys.argv[1]).resolve(strict=True)
with TemporaryDirectory() as temp:
    project = Path(temp) / "project"
    shutil.copytree(root.parent / "examples", project)
    # Keep the design-time witness intact. Exercise the original reference
    # declarations directly, moving imports to the beginning of the file.
    reference = (root / "reference.txt").read_text(encoding="utf8")
    core, rest = reference.removeprefix("CORE\n").split("\nIO\n")
    io, rest = rest.split("\nUTIL\n")
    imports, procedures = io.split("\n\n", 1)
    utilities, _ = rest.split("\nDATA\n")
    source = "\n\n".join([
        "use @std.assert\nuse @std.test.TestWorld", imports, core, procedures,
        utilities, (root / "transfer.txt").read_text(encoding="utf8"),
        (root / "observations.vib").read_text(encoding="utf8"),
    ])
    (project / "tests" / "composition.vib").write_text(source, encoding="utf8", newline="\n")
    for command in ("check", "test"):
        subprocess.run([cli, command], cwd=project, check=True)
