"""Run after copying out the timed executable. Count allocations in a separate binary."""
from pathlib import Path

assert not Path(".git").exists() and Path("tree.tar").exists()
d = Path("crates/vibra-diagnostics")
p = d / "Cargo.toml"
p.write_text(p.read_text().replace('[dependencies]', '[dependencies]\nstats_alloc = "=0.1.10"'))
p = d / "src/lib.rs"
s = p.read_text().replace("let counts = [0; 4];", """
    let stats = GLOBAL.stats();
    let counts = [stats.allocations, stats.reallocations, stats.bytes_allocated, stats.bytes_deallocated];
""")
p.write_text(s + """
#[global_allocator]
static GLOBAL: &stats_alloc::StatsAlloc<std::alloc::System> = &stats_alloc::INSTRUMENTED_SYSTEM;
""")
