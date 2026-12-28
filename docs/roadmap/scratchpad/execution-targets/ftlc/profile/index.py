"""Additional counters and two registry implementations in the same process image."""
from pathlib import Path

assert not Path(".git").exists() and Path("tree.tar").exists()
registry = Path("crates/vibra-ir/src/external/compiler.rs")
s = registry.read_text()
needle = "    pub fn from_symbol(symbol: &str) -> Option<Self> {"
assert s.count(needle) == 1
registry.write_text(s.replace(needle, needle + """
        CALLS.with(|n| n.set(n.get() + 1));
        if INDEX.load(std::sync::atomic::Ordering::Relaxed) {
            static ROWS: std::sync::OnceLock<std::collections::BTreeMap<String, CompilerIntrinsic>> =
                std::sync::OnceLock::new();
            return ROWS.get_or_init(|| {
                let mut by_symbol = std::collections::BTreeMap::new();
                for row in Self::all() {
                    assert!(by_symbol.insert(row.symbol(), row).is_none());
                }
                by_symbol
            }).get(symbol).copied();
        }""") + """
pub static INDEX: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
thread_local! { pub static CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
""")
probe = Path("crates/vibra-conformance/examples/profile.rs")
s = probe.read_text().replace("    let name = &args[2];", """
    use vibra_ir::external::compiler::{CompilerIntrinsic, CALLS, INDEX};
    INDEX.store(args[2] != "scan", Relaxed);
    if args[2] == "check" {
        let rows = CompilerIntrinsic::all();
        for row in &rows {
            let key = row.symbol();
            for indexed in [false, true] {
                INDEX.store(indexed, Relaxed);
                assert_eq!(CompilerIntrinsic::from_symbol(&key), Some(*row));
                for invalid in [String::new(), format!("{key}!"), format!(" {key}")] {
                    assert_eq!(CompilerIntrinsic::from_symbol(&invalid), None);
                }
            }
        }
        println!("{} rows",rows.len());
        return Ok(());
    }
    let name = &args[3];""").replace("args[3].parse()", "args[4].parse()").replace("args.get(4)", "args.get(5)")
s = s.replace('mark("start");','CALLS.set(0);\n            mark("start");')
s = s.replace('let a = Instant::now();','let a = Instant::now();\n            let calls = CALLS.get();')
s = s.replace('("prepare", (a-t)', '("calls",calls as u128), ("prepare", (a-t)')
probe.write_text(s)
for file, marks in [
    ("stdlib.rs", [
        ("manifest_read", "let mut faults = manifest_faults(&manifest)"),
        ("manifest_rows", "let mut admitted = Vec::new()"),
        ("builtin", "faults.extend(binding_faults"),
        ("external", "let (claims, role_faults)")]),
    ("check/declare.rs", [
        ("modules", "program.imports();"),
        ("headers", "program.function_headers();"),
        ("function_headers", "program.value_headers();"),
        ("impl", "program.overlaps();"),
        ("overlaps", "program.str_type = inputs")])]:
    p = Path("crates/vibra-types/src") / file
    text = p.read_text()
    for key, before in marks:
        assert text.count(before) == 1, before
        text = text.replace(before, f'vibra_diagnostics::mark("{key}");\n        '+before)
    p.write_text(text)
