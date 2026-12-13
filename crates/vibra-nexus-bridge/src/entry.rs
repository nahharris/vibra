//! The launcher's `main` (decision N13): the process entry point that lives in
//! the static archive. It reads nothing of the process but the program's
//! descriptor, and writes to standard error.
//!
//! The feature `library` leaves it out: a Rust binary that links this crate as
//! a library has its own `main` and defines no `vibra_program`.

#[cfg(not(feature = "library"))]
use std::ffi::{c_char, c_int};

#[cfg(not(feature = "library"))]
use crate::abi::VibraProgram;

#[cfg(not(feature = "library"))]
unsafe extern "C" {
    /// Defined by the generated object.
    static vibra_program: VibraProgram;
}

/// Which launcher profile this build contains.
pub const PROFILE: &str = if cfg!(feature = "harness") {
    "harness"
} else {
    "system"
};

/// The process entry point of both profiles. It has no host context to give a
/// program, so it runs none of it: it admits the descriptor, writes the
/// diagnostic of a refusal to standard error, and exits with the code of a
/// refused admission.
#[cfg(not(feature = "library"))]
#[unsafe(no_mangle)]
#[inline(never)]
pub extern "C" fn main(_argc: c_int, _argv: *const *const c_char) -> c_int {
    // SAFETY: the generated object defines `vibra_program` as a read-only
    // `VibraProgram` that lives as long as the process; the link fails if it
    // does not.
    let program = unsafe { &vibra_program };
    // SAFETY: the code generator emitted the descriptor and its tables as
    // read-only data, which is the contract of `launch_without_host`.
    unsafe { crate::launcher::launch_without_host(program, &mut std::io::stderr()) }
}
