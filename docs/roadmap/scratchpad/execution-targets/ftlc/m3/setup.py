"""Prepare the disposable M3 experiment. Run once at its root, before instrument.py."""
from pathlib import Path
import shutil

assert not Path(".git").exists() and Path("tree.tar").is_file()
here = Path(__file__).resolve().parent
profile = Path("crates/vibra-build/src/profile.rs")
s = profile.read_text()
pins = '"10.0.26100.0", "14.52.37025", "14.52.37025"'
assert s.count(pins) == 1
profile.write_text(s.replace(pins, '"10.0.22621.0", "14.43.34808", "14.43.34808"'))
root = Path("examples/m2-baseline")
gen = (here.parent / "prepare.py").read_text().split('root = Path("examples/m2-baseline")')[1]
exec(gen.replace("[31, 511]", "[31, 127, 511, 1023]"))
