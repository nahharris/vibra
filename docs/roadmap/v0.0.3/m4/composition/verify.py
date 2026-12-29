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
    shutil.copyfile(root / "witness.vib", project / "tests" / "composition.vib")
    for command in ("check", "test"):
        subprocess.run([cli, command], cwd=project, check=True)
