//! Validates the embedded standard library while the toolchain is built.
//!
//! The script compiles this crate's own loader and checker, from the same
//! sources the library is compiled from, and runs the whole load over the
//! embedded bytes, the contract review of every declaration included. When it
//! passes, the library is built with `stdlib_prevalidated`, and
//! `load_stdlib` does not repeat that review in every process. When it does
//! not, the flag stays unset and the library reports the defect at load, as
//! `load_stdlib_from` does.
//!
//! Nothing is stored between builds, so there is no verdict to go stale: a
//! change of the checker, of a crate it uses, or of a standard-library file
//! runs the validation again.

// The library's sources, compiled a second time as modules of this script.
// What the script does not call is not dead there, and the lints run on the
// library's own compilation.
#[allow(dead_code, unused_imports, unreachable_pub, missing_docs, clippy::all)]
#[path = "src/check/mod.rs"]
mod check;
// `unexpected_cfgs`: the flag this script sets is not declared to the script
// itself, and the loader reads it.
#[allow(dead_code, unused_imports, unreachable_pub, missing_docs, clippy::all)]
#[allow(unexpected_cfgs)]
#[path = "src/stdlib.rs"]
mod stdlib;

// The sources name each other through the crate root, as `lib.rs` exports them.
#[allow(unused_imports)]
use check::*;
#[allow(unused_imports)]
use stdlib::*;

/// The review recurses over the library's syntax and types, and a build script
/// is compiled unoptimized, so it needs more than a main thread's stack.
const STACK: usize = 64 * 1024 * 1024;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(stdlib_prevalidated)");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src");
    println!("cargo::rerun-if-changed=../../stdlib");
    let validated = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(|| {
            stdlib::load_stdlib_from(&stdlib::StdlibInputs::embedded())
                .map(drop)
                .map_err(|error| error.to_string())
        })
        .map_err(|error| error.to_string())
        .and_then(|thread| {
            thread
                .join()
                .map_err(|_| "the validation panicked".to_owned())?
        });
    match validated {
        Ok(()) => println!("cargo::rustc-cfg=stdlib_prevalidated"),
        Err(fault) => {
            let fault = fault.replace('\n', " ");
            println!(
                "cargo::warning=the standard library was not prevalidated: {fault}"
            );
        }
    }
}
