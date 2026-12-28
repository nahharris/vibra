"""Measure an ephemeral executable on isolated inputs. One private stage per run."""
from bench import measure, run, run_image, digest, lab
import tempfile
from pathlib import Path


def development(binary, case, arm, block, path, flags):
    with tempfile.TemporaryDirectory(dir=lab.parent) as temp:
        stage = Path(temp) / "stage"
        row = run(binary, case, arm, block, path, dict(flags, LAB_SCRATCH=str(stage)), "lab-dev")
        assert not (path / ".vibra-build").exists()
        if not row["rc"]:
            image = stage / "pair/program.exe"
            assert image.is_file() and not image.is_symlink() and image.resolve().is_relative_to(stage)
            row["image"] = digest(image.read_bytes())
            assert row["response"] == digest(('{"labImage": "sha256:' + row["image"] + '"}').encode())
            assert not (image.parent / "program.build.vibon").exists()
            run_image(image, row)
        else:
            assert not stage.exists()
    assert not Path(temp).exists()
    return row


def trial(case, arm, block, path, flags):
    if arm == "dev":
        return development("dev", case, arm, block, path, flags)
    return run("dev", case, arm, block, path, flags)


if __name__ == "__main__":
    measure("dev", ["start", "tree511"], {"build":{"LAB_OVERLAP":"1"}, "dev":{}}, 8, trial,
            ["exit7", "duplicate", "conversion", "cycle", "missing", "syntax", "signature", "type"])
