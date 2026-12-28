"""Apply once to the unpacked M3 copy after building the local-pin control."""
from pathlib import Path

here = Path(__file__).resolve().parent
assert not Path(".git").exists() and Path("tree.tar").exists()
src = Path("crates")
diag = src / "vibra-diagnostics/src/lib.rs"
with diag.open("a") as f:
    f.write("""
use std::time::Instant as ProbeTime;
static EVENTS: std::sync::Mutex<Vec<(&'static str, ProbeTime, [usize; 4])>> =
    std::sync::Mutex::new(Vec::new());
pub static PAIRS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static UNIFY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static PARSES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static HITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn mark(key: &'static str) {
    let mut events = EVENTS.lock().unwrap();
    if events.is_empty() { events.reserve(256); }
    let counts = [0; 4]; // allocation run replaces this line
    events.push((key, ProbeTime::now(), counts));
}
pub fn report() {
    use std::sync::atomic::Ordering::Relaxed;
    let events = EVENTS.lock().unwrap();
    for w in events.windows(2) {
        let d = |i: usize| w[1].2[i] - w[0].2[i];
        eprintln!("SPAN {} {} {} {} {} {}", w[1].0, (w[1].1-w[0].1).as_nanos(),
            d(0), d(1), d(2), d(3));
    }
    eprintln!("WORK {} {} {} {}", PAIRS.load(Relaxed), UNIFY.load(Relaxed),
        PARSES.load(Relaxed), HITS.load(Relaxed));
}
""")
p = src / "vibra-cli/src/main.rs"
p.write_text(p.read_text().replace("fn main() {", 'fn main() {\n    vibra_diagnostics::mark("begin");')
             .replace("std::process::exit", 'vibra_diagnostics::mark("exit");\n    vibra_diagnostics::report();\n    std::process::exit'))
# Reuse exactly the front-end marker definitions from the earlier experiment.
trace_file = (here.parent / "profile/trace.py").read_text()
exec(trace_file[trace_file.index("def trace("):trace_file.index('trace("workspace/src/run.rs"')])
trace("types/src/check/declare.rs", "program.function_headers();", [
    ("impl", "program.overlaps();"), ("overlaps", "program.str_type = inputs")])
trace("types/src/stdlib.rs", "pub fn load_stdlib_from(", [
    ("read_manifest", "let mut faults = manifest_faults"),
    ("manifest_checks", "let mut admitted = Vec::new()"),
    ("builtins", "faults.extend(binding_faults"), ("externals", "let (claims, role_faults)")])
trace("cli/src/check.rs", "pub fn run(invocation", [
    ("dispatch", "let (target, capture)"), ("capture", "let check = check_snapshot"),
    ("checked", "let obligations = check")])
trace("cli/src/build.rs", "let format = invocation", [
    ("dispatch", "let capture = check::capture"), ("capture", "let result = prepare_observing"),
    ("checked", "let prepared = match result"), ("prepared", "let result = service")])
trace("build/src/pipeline.rs", "fn target_object(", [
    ("target", "let program ="), ("lower", "let proof = verified"),
    ("verify", "let lowered = program.host_symbols"), ("descriptor", "let object = emit"),
    ("emit", "Ok((object, inputs))")])
trace("build/src/pair.rs", "fn plan_link", [
    ("object_return", "let sources = LinkSources"), ("discovery", "let profile = sources.profile"),
    ("select", "Ok(LinkPlan"), ("staging", "let (identity, evidence)"),
    ("evidence", "let installed = files.installation"), ("paths", "let archive_hash ="),
    ("read_archive", "let hash = checked_archive"), ("check_archive", "files.create_file(&archive"),
    ("copy_archive", "let options = BuildOptions"), ("return_link", "let bytes = files.read(&output)"),
    ("read_image", "let provenance = platform"), ("manifest_write", "let read_back = files.read"),
    ("manifest_read", "let canonical = manifest::verify"), ("manifest_verify", "let cleanup = files.remove_file")])
trace("build/src/pipeline.rs", "fn write_and_link(", [
    ("write_object", "let found = files.archive"), ("inspect_archive", "let link_output = run_link"),
    ("link", "Ok(Built {")])
trace("build/src/system/publication.rs", "pub fn publish(", [
    ("cleanup_archive", "let stage = pair"), ("read_pair", "self.publish_bytes("),
    ("admit_pair", "let dir = self"), ("sync_pair", 'before("pair.verified")'),
    ("verify_pair", 'before("budget.checked")'), ("budget", "let lock = self.writer")])
trace("build/src/system.rs", "pub fn publish_target(", [("commit", "let cleanup = files.clear_stage")])

# Reuse the M2 registry and shared-document prototypes with fresh-process flags.
index = (here.parent / "profile/index.py").read_text().split('probe = Path(')[0]
exec(index.replace("INDEX.load(std::sync::atomic::Ordering::Relaxed)",
                   '*ACTIVE.get_or_init(|| std::env::var_os("PROBE_INDEX").is_some())')
     .replace("pub static INDEX: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);",
              "static ACTIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();"))
reuse = (here.parent / "reuse.py").read_text().split("with (doc.parent")[0]
reuse = reuse[reuse.index('doc = Path('):].replace('(here / "reuse.rs")', '(here.parent / "reuse.rs")')
exec(reuse)
s = doc.read_text()
a = s.index("// Research-only cache")
b = s.index("    use std::collections::BTreeMap;", a)
s = s[:a] + """
    static MODE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let mode = MODE.get_or_init(|| std::env::var("PROBE_SHARE").unwrap_or_default());
    vibra_diagnostics::PARSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if mode == "all" || (mode == "std" && options.standard_library) {
""" + s[b:]
s = s.replace("BTreeMap<String, (String, Arc<CstNode>)>", "BTreeMap<(bool, String), (String, Arc<CstNode>)>")
s = s.replace("let cache = CACHE.get_or_init", "let key = (options.standard_library, id.to_owned());\n        let cache = CACHE.get_or_init")
s = s.replace("unwrap().get(id)", "unwrap().get(&key)").replace("unwrap().insert(id.to_owned(),", "unwrap().insert(key,")
s = s.replace("            return Document {", "            vibra_diagnostics::HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);\n            return Document {", 1)
doc.write_text(s)
p = src / "vibra-types/src/check/interfaces.rs"
s = p.read_text()
a = s.index("        let mut faults =", s.index("pub(crate) fn overlaps("))
b = s.index("                let Some(early)", a)
s = s[:a] + (here / "buckets.rs").read_text() + "\n" + s[b:]
s = s[:a] + s[a:].replace("                if !unifiable(", "                unifications += 1;\n                if !unifiable(", 1)
s = s.replace("        for (later, module, diagnostic) in faults {", """
        vibra_diagnostics::PAIRS.fetch_add(candidates, std::sync::atomic::Ordering::Relaxed);
        vibra_diagnostics::UNIFY.fetch_add(unifications, std::sync::atomic::Ordering::Relaxed);
        for (later, module, diagnostic) in faults {""")
p.write_text(s)

p = src / "vibra-types/src/check/lower.rs"
s = p.read_text()
a = s.index("    loop {", s.index("fn constants("))
b = s.index("            let Some(global)", a)
s = s[:a] + """
    // Only reorder chains of direct aliases. Preserve the original fixed
    // point including cycles, composite expressions and unresolved values.
    let mut order = first.values.iter().collect::<Vec<_>>();
    if std::env::var_os("PROBE_ORDER").is_some() {
        let mut waiting = BTreeMap::<usize, Vec<usize>>::new();
        let mut queue = Vec::new();
        for (i, (_, checked)) in order.iter().enumerate() {
            if let Some(Expr::Global(key)) = checked.node.as_ref().map(|n| &n.expr) {
                waiting.entry(*key).or_default().push(i);
            } else {
                queue.push(i);
            }
        }
        let mut i = 0;
        while let Some(&at) = queue.get(i) {
            i += 1;
            if let Some(Some(g)) = provisional.globals.get(*order[at].0)
                && let Some(more) = waiting.remove(g) {
                    queue.extend(more);
                }
        }
        queue.extend(waiting.into_values().flatten());
        assert_eq!(queue.len(), order.len());
        order = queue.into_iter().map(|at| order[at]).collect();
    }
    let mut attempts = 0;
    let mut rounds = 0;
    loop {
        rounds += 1;
        let mut grew = false;
        for &(index, checked) in &order {
""" + s[b:]
s = s[:a] + s[a:].replace("            match fold(node,", "            attempts += 1;\n            match fold(node,", 1)
s = s.replace("    let remap = |index: &usize| {", """
    vibra_diagnostics::FOLDS.fetch_add(attempts, std::sync::atomic::Ordering::Relaxed);
    vibra_diagnostics::ROUNDS.fetch_add(rounds, std::sync::atomic::Ordering::Relaxed);
    let remap = |index: &usize| {""", 1)
p.write_text(s)
s = diag.read_text().replace('eprintln!("WORK {} {} {} {}",', 'eprintln!("WORK {} {} {} {} {} {}", FOLDS.load(Relaxed), ROUNDS.load(Relaxed),')
diag.write_text(s + """
pub static FOLDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static ROUNDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
""")
trace("build/src/pair.rs", "let built = link_object(", [
    ("image", "embedded(&bytes, &inputs)"), ("embedded", "if files.read(&built.object)")])
