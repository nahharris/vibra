//! One cold library load, or one cold check of an empty source, timed inside
//! the process. Copy to `crates/vibra-types/examples/libimg_probe.rs`.

use std::time::Instant;

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let start = Instant::now();
    if mode == "load" {
        let library = vibra_types::load_stdlib();
        println!("{} {}", start.elapsed().as_nanos(), library.is_ok());
    } else {
        let result = vibra_types::check_source("main.vib", "");
        let elapsed = start.elapsed().as_nanos();
        println!("{elapsed} {}", result.diagnostics().len());
    }
}
