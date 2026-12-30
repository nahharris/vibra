"""Run the parcel study with a supplied Vibra CLI. Inspect source separately."""
from pathlib import Path
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
cli = Path(sys.argv[1]).resolve(strict=True)
with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    source = root / "src" / "hello" / "route.vib"
    source.parent.mkdir(parents=True)
    tests = root / "tests" / "observations.vib"
    tests.parent.mkdir()
    (root / "project.vibon").write_text("""{format = @project.v2
package = {name = "hello" version = "0.1.0"}
targets = [{name = @hello kind = @lib root = "src/hello"}]
dependencies = [=]}
""", encoding="utf8", newline="\n")
    tests.write_text("""use @std.assert
use @hello.route
test "parcel" {} do
  (assert.equal "A/A/B" (route.stamp "A" "B"))
  (assert.equal "XY+XY+9" (route.stamp "XY" "9" separator = "+"))
  (assert.equal "abab!" (route.stamp "ab" "!" separator = ""))
endtest
""", encoding="utf8", newline="\n")
    # A well-typed single application violates the behavior check.
    control = (here / "D2.txt").read_text(encoding="utf8").replace("return (f inner)", "return inner")
    source.write_text(control, encoding="utf8", newline="\n")
    subprocess.run([cli, "check"], cwd=root, check=True, capture_output=True, timeout=30)
    rejected = subprocess.run([cli, "test"], cwd=root, capture_output=True, timeout=30)
    if not rejected.returncode or b"@test.assertionFailed" not in rejected.stdout + rejected.stderr:
        raise RuntimeError(rejected)
    for path in sorted(here.glob("[LHD][12]*.txt")):
        if path.stem == "H1":
            continue  # refusal, no source to compile
        source.write_bytes(path.read_bytes().replace(b"\r\n", b"\n"))
        run = subprocess.run([cli, "test"], cwd=root, capture_output=True, timeout=30)
        print(path.stem, run.returncode, (run.stdout + run.stderr).decode().strip())
