"""Run after the parent prepare.py and reuse.py in a disposable git archive."""
from pathlib import Path
import shutil

here = Path(__file__).resolve().parent
assert not Path(".git").exists() and Path("tree.tar").exists()
src = Path("crates")
gen = (here.parent / "prepare.py").read_text().split("root = Path(\"examples/m2-baseline\")")[1]
root = Path("examples/m2-baseline")
exec(gen.replace("[31, 511]", "[127, 255, 1023]"))

with (src / "vibra-diagnostics/src/lib.rs").open("a") as f:
    f.write("""
thread_local! {
    pub static MARKS: std::cell::RefCell<Vec<(&'static str, std::time::Instant)>> =
        std::cell::RefCell::new(Vec::with_capacity(128));
}
pub fn mark(name: &'static str) {
    MARKS.with_borrow_mut(|events| events.push((name, std::time::Instant::now())));
}
""")


def trace(path, after, marks):
    path = src / ("vibra-" + path)
    s = path.read_text()
    idx = s.index(after)
    for name, before in marks:
        idx = s.index(before, idx)
        tag = f'vibra_diagnostics::mark("{name}");\n    '
        s = s[:idx] + tag + s[idx:]
        idx += len(tag)
    path.write_text(s)


trace("types/src/stdlib.rs", "pub fn load_stdlib_from(", [
    ("before_library", "let manifest = manifest::read"),
    ("manifest", "let documents = admitted"),
    ("library_parse", "let mut parsed = Vec::new()"),
    ("bindings", "let faults = crate::check::library_faults"),
    ("library_end", "Ok(stdlib)")])
trace("types/src/check/mod.rs", "fn check_with(", [
    ("inputs", "let resolution = resolve(input)"),
    ("resolve_tail", "let mut diagnostics = resolution"),
    ("copy_sources", "let documents = parse_all"),
    ("parse", "let inputs = build_inputs"),
    ("build_inputs", "let program = Program::build"),
    ("declarations", "recording.index(&program)"),
    ("entry_index", "let mut result = lower::check_program"),
    ("checked_tail", "result.targets = targets"),
    ("facts", "if unresolved {"),
    ("types_document", "result.facts = Arc::new")])
trace("types/src/check/lower.rs", "pub(crate) fn check_program(", [
    ("layout", "let first = check_bodies"),
    ("bodies_first", "skip_faulty_stdlib(&mut program"),
    ("constants_relayout", "let mut pass = check_bodies"),
    ("bodies_final", "let warnings = effects"),
    ("effects", "let reviewed = contract::review"),
    ("contracts", "let test_faults = testing"),
    ("diagnostics", "diagnostics.extend(written_bounds"),
    ("bounds_cycles_depth", "let mut result = CheckResult"),
    ("records", "if result.has_errors()"),
    ("assemble", "    result\n}")])
trace("resolve/src/lib.rs", "pub fn resolve(input:", [
    ("resolve_parse", "let mut graph = Graph::collect"),
    ("collect", "namespaces::module_scopes"),
    ("scope_headers", "let mut references = Vec::new()"),
    ("paths", "let import_uses = uses"),
    ("resolution_records", "resolution.sort()"),
    ("resolution_sort", "    resolution\n}")])
trace("workspace/src/semantic.rs", "fn check_covered(", [
    ("check_return", "let mut entries = Vec::new()")])
trace("workspace/src/run.rs", "pub fn prepare_target(", [
    ("workspace", "let diagnostics = check.diagnostics()"),
    ("target", "Ok(PreparedTarget {")])
trace("build/src/pipeline.rs", "fn write_and_link(", [
    ("write", "let found = files.archive"),
    ("archive", "let link_output = run_link")])
codegen = src / "vibra-codegen/src"
with (codegen / "lib.rs").open("a") as f:
    f.write("""
pub static MEMO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
thread_local! { pub static BACK: std::cell::Cell<[u128;6]> = const { std::cell::Cell::new([0;6]) }; }
""")
with (src / "vibra-build/src/lib.rs").open("a") as f:
    f.write("\npub use vibra_codegen::{MEMO, BACK};\n")
emit = codegen / "emit.rs"
s = emit.read_text().replace("let program = verified.program();",
                            "let clock = std::time::Instant::now();\n    let program = verified.program();")
s = s[:s.index("// Inserted only")] + (here / "cache.rs").read_text() + s[s.index("    drop(services);"):]
emit.write_text(s)
probe = src / "vibra-conformance/examples/probe.rs"
s = probe.read_text().split("    let reuse =")[0]
s = s.replace("    prepare_target(&snapshot", '    vibra_diagnostics::mark("capture");\n    prepare_target(&snapshot')
s = s.replace("if outcome.application_code != Some(0)", "if outcome.application_code != Some(EXPECTED.load(std::sync::atomic::Ordering::Relaxed))")
probe.with_name("profile.rs").write_text(s + (here / "profile.rs").read_text())
