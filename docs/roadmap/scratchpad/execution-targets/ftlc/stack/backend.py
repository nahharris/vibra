"""Dev-only settings probe. Never attach changed flags to a normal build."""
from schedule import patch, Path

here = Path(__file__).resolve().parent
# Both target.flags() and isa() consume the same settings for this invocation.
patch("codegen/src/target.rs", [
    ("""pub const fn flags(&self) -> &'static [(&'static str, &'static str)] {
        FLAGS
""", """pub fn flags(&self) -> &'static [(&'static str, &'static str)] {
        static SELECTED: std::sync::OnceLock<Vec<(&'static str, &'static str)>> =
            std::sync::OnceLock::new();
        SELECTED.get_or_init(|| {
            let mut flags = FLAGS.to_vec();
            if std::env::args_os().last().is_some_and(|s| s == "lab-dev") {
                let mode = std::env::var("LAB_CODEGEN").unwrap_or_default();
                for (name, value) in &mut flags {
                    match (*name, mode.as_str()) {
                        ("opt_level", "speed") => *value = "speed",
                        ("opt_level", "size") => *value = "speed_and_size",
                        ("regalloc_algorithm", "single") => *value = "single_pass",
                        ("enable_verifier", "noverify") => *value = "false",
                        _ => {}
                    }
                }
            }
            flags
        })
"""),
    ("for (name, value) in FLAGS {", "for (name, value) in self.flags() {")])
parallel = (here.parent / "parallel.rs").read_text()
parallel = parallel.replace("    for (id, ctx) in pending {", """
    eprintln!("LAB backend_ns {}", compile.elapsed().as_nanos());
    for (id, ctx) in pending {""")
patch("codegen/src/emit.rs", [
    ("    for (function, id) in program.functions", """
    let workers = if !keep_listing && std::env::args_os().last().is_some_and(|s| s == "lab-dev")
        && std::env::var_os("LAB_PARALLEL").is_some() && steps.len() >= 32 { 4 } else { 0 };
    eprintln!("LAB functions {}", steps.len());
    eprintln!("LAB workers {workers}");
    let mut pending = Vec::new();
    let mut serial = 0u128;
    for (function, id) in program.functions"""),
    ("        services\n            .module\n            .define_function", """
        if workers > 0 {
            pending.push((*id, context));
            continue;
        }
        let timer = std::time::Instant::now();
        services
            .module
            .define_function"""),
    ("            .map_err(function_error)?;", """            .map_err(function_error)?;
        serial += timer.elapsed().as_nanos();"""),
    ("    drop(services);", """
    let compile = std::time::Instant::now();
    if workers == 0 { eprintln!("LAB backend_ns {serial}"); }
""" + parallel + "\n    drop(services);"),
    ("    let listing = keep_listing", """    eprintln!("LAB object_bytes {}", bytes.len());
    let listing = keep_listing""")])
