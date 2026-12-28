"""Use the identical dev endpoint, linker and library. Benchmark only generated test programs."""
from bench import measure, root, workspace, run
from dev import development

arms = {"base": {}, "parallel":{"LAB_PARALLEL":"1"}, "single":{"LAB_CODEGEN":"single"},
        "fast":{"LAB_PARALLEL":"1","LAB_CODEGEN":"single"},
        "speed":{"LAB_CODEGEN":"speed"}, "size":{"LAB_CODEGEN":"size"},
        "noverify":{"LAB_CODEGEN":"noverify"}}


def trial(case, arm, block, path, flags):
    return development("backend", case, arm, block, path, flags)


if __name__ == "__main__":
    path = root / "spin"
    workspace("tail-loop", path)
    p = path / "src/app/main.vib"
    s = p.read_bytes()
    assert s.count(b"1000000u64") == 2
    p.write_bytes(s.replace(b"1000000u64", b"100000u64"))
    measure("variants", ["start", "tree511", "spin"], arms, 6, trial, ["exit7"])
