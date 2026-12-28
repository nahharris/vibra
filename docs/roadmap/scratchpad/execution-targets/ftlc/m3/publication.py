"""A second timed executable after count.py. Restore the uncounted allocator."""
from pathlib import Path
import tarfile

here = Path(__file__).resolve().parent
assert not Path(".git").exists() and Path("tree.tar").exists()
src = Path("crates")
d = src / "vibra-diagnostics"
with tarfile.open("tree.tar") as tree:
    for name in ["Cargo.lock", (d / "Cargo.toml").as_posix()]:
        Path(name).write_bytes(tree.extractfile(name).read())
p = d / "src/lib.rs"
s = p.read_text().split("#[global_allocator]")[0]
a = s.index("    let stats = GLOBAL.stats();")
b = s.index("    events.push", a)
p.write_text(s[:a] + "    let counts = [0; 4];\n" + s[b:])
trace_file = (here.parent / "profile/trace.py").read_text()
exec(trace_file[trace_file.index("def trace("):trace_file.index('trace("types/src/stdlib.rs"')])
trace("workspace/src/identity/evidence.rs", "fn closure(", [
    ("ev_identity", "let input = resolve_input_of"), ("ev_inputs", "let resolution = vibra_resolve::resolve"),
    ("ev_resolution", "let witnesses ="), ("ev_settle", "let inputs = ClaimInputs::new"),
    ("ev_claim_inputs", "let resolved = resolution"), ("ev_index", "let mut listed"),
    ("ev_closure", "listed.sort()")])
trace("workspace/src/identity/witness.rs", "pub fn witnesses(", [
    ("ev_graph", "let (groups, group_of) = grouped"), ("ev_groups", "let nodes = cst_nodes"),
    ("ev_syntax", "let mut records ="), ("ev_records", "let group_of = graph")])
trace("build/src/system/publication.rs", "let lock = self.writer(&dir, true)?;", [
    ("locked_pair", "let current = dir.selected"), ("old_pairs", "if let Some(current) = current"),
    ("retirement", "pair.check()?"), ("final_pair", "dir.install(&next"),
    ("install", 'before("writer.reopened")'), ("reopen", 'event("writer.reopened")')])
p = src / "vibra-build/src/manifest.rs"
s = p.read_text()
a = s.index("    let manifest = read(file)?;", s.index("pub fn verify("))
b = s.index("    holds(manifest.text", a)
s = s[:a] + """
    use std::sync::Arc;
    thread_local! {
        static LAST: std::cell::RefCell<Option<(Vec<u8>, Arc<Manifest>)>> =
            const { std::cell::RefCell::new(None) };
    }
    let enabled = std::env::var_os("PROBE_MANIFEST").is_some();
    let start = std::time::Instant::now();
    let prior = if enabled {
        LAST.with_borrow(|slot| slot.as_ref()
            .filter(|(bytes, _)| bytes.as_slice() == file)
            .map(|(_, parsed)| Arc::clone(parsed)))
    } else { None };
    let hit = prior.is_some();
    let manifest = match prior {
        Some(parsed) => parsed,
        None => {
            let parsed = Arc::new(read(file)?);
            if enabled {
                LAST.with_borrow_mut(|slot| *slot = Some((file.to_vec(), Arc::clone(&parsed))));
            }
            parsed
        }
    };
    eprintln!("READ {} {}", u8::from(hit), start.elapsed().as_nanos());
""" + s[b:]
s = s[:a] + s[a:].replace("Ok(manifest.canonical)", "Ok(manifest.canonical.clone())", 1)
p.write_text(s)
