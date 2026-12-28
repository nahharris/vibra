"""Run only in a fresh git archive of the pinned Vibra tree, never a working tree."""
from pathlib import Path
import shutil

here = Path(__file__).resolve().parent
assert not Path(".git").exists() and Path("tree.tar").is_file()
emit = Path("crates/vibra-codegen/src/emit.rs")
pipeline = Path("crates/vibra-build/src/pipeline.rs")
base = Path("crates/vibra-conformance/src/bin/baseline.rs")
example = base.parents[2] / "examples/probe.rs"


def change(text, old, new):
    assert old in text, old
    return text.replace(old, new, 1)


src = change(emit.read_text(), "    for (function, id)", """
    let workers = if keep_listing { 0 } else { crate::WORKERS.load(std::sync::atomic::Ordering::Relaxed) };
    let mut pending: Vec<(FuncId, cranelift_codegen::Context)> = Vec::new();
    for (function, id)""")
src = change(src, "        services\n            .module\n            .define_function", """
        if workers > 0 {
            pending.push((*id, context));
            continue;
        }
        services
            .module
            .define_function""")
emit.write_text(change(src, "    drop(services);", (here / "parallel.rs").read_text() + "\n    drop(services);"))
with (emit.parent / "lib.rs").open("a") as f:
    f.write("\npub static WORKERS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);\n")
with (pipeline.parent / "lib.rs").open("a") as f:
    f.write("""
pub use vibra_codegen::WORKERS;
thread_local! { pub static TIMES: std::cell::Cell<[u128;4]> = const { std::cell::Cell::new([0;4]) }; }
""")
src = pipeline.read_text()
for var, mark in [("a", "let program =\n        lower_with_leaves"), ("b", "let proof = verified"),
                  ("c", "let lowered = program.host_symbols()")]:
    src = change(src, mark, f"let {var} = std::time::Instant::now();\n    " + mark)
pipeline.write_text(change(src, "emit(proof, &target, &inputs).map_err(BuildError::Emit)", """
    let d = std::time::Instant::now();
    let result = emit(proof, &target, &inputs).map_err(BuildError::Emit);
    crate::TIMES.set([(b-a).as_micros(), (c-b).as_micros(), (d-c).as_micros(), d.elapsed().as_micros()]);
    result"""))
example.parent.mkdir(exist_ok=True)
example.write_text(base.read_text().split("fn median(")[0] + (here / "probe.rs").read_text())

root = Path("examples/m2-baseline")
Path("start.c").write_text("int main(void) { return 0; }\n")
for n in [31, 511]:
    out = root / f"tree{n}"
    shutil.copytree(root / "start", out)
    vib = "use @std.process.ExitCode enduse\n\n"
    c = "typedef unsigned long long U;\n"
    for i in range(n, 0, -1):
        vib += f"fn f{i}\n  takes {{x: U64}}\n  returns r: U64\n  do\n"
        c += f"static U f{i}(U x) {{ "
        if 2*i <= n:
            expr = f"f{2*i+1}(f{2*i}(x))"
            vib += f"    return {expr}\n"
            c += f"return {expr};"
        else:
            vib += f"    let Result.ok(value: v) be U64.addChecked(x {i}u64) else return 0u64 endlet\n    return v\n"
            c += f"return x > ~0ULL - {i} ? 0 : x + {i};"
        vib += "endfn\n\n"
        c += " }\n"
    answer = sum(range(n//2+1, n+1))
    vib += f"""proc main
  returns code: ExitCode
  visibility @public
  do
    if Equatable.equal(f1(0u64) {answer}u64) then
      return ExitCode(0u8)
    else
      return ExitCode(1u8)
    endif
endproc
"""
    (out / "src/app/main.vib").write_bytes(vib.encode())
    Path(f"tree{n}.c").write_bytes((c + f"int main(void) {{ return f1(0) != {answer}; }}\n").encode())
