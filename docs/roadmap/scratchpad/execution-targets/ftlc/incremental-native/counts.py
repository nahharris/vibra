"""Instrument only the disposable source copy for a separate retention run."""
from pathlib import Path

assert not Path(".git").exists() and Path("Cargo.toml").exists()
path = Path("crates/vibra-codegen/src/cache.rs")
src = path.read_text()
for old, new in [
    ("thread_local! {", """thread_local! {
    static HITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };"""),
    ("return Reuse::Hit(", """HITS.set(HITS.get() + 1);
            return Reuse::Hit("""),
    ("            emit(slots)", """            HITS.set(0);
            let value = emit(slots);
            let mut totals = [0usize; 4];
            for e in slots.iter().filter_map(|s| s.0.as_ref()) {
                totals[0] += 1;
                totals[1] += e.key.function.dfg.num_insts();
                totals[2] += e.bytes.len();
                totals[3] += e.relocs.len();
            }
            let [entries, insts, bytes, relocs] = totals;
            eprintln!("{count},{},{entries},{insts},{bytes},{relocs}", HITS.get());
            value"""),
]:
    assert src.count(old) == 1
    src = src.replace(old, new)
path.write_text(src)
