//! The launcher's `main`: the process entry point that lives in the static
//! archive. This file is the one place of the crate that names the process: it
//! hands the program's descriptor, the arguments, and the streams to the
//! profile the archive was built with, and answers the profile's status.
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

/// The process entry point of both profiles. Its own parameters are not read:
/// on Windows they hold the arguments in the code page of the process, which
/// has no spelling for every argument.
#[cfg(not(feature = "library"))]
#[unsafe(no_mangle)]
#[inline(never)]
pub extern "C" fn main(_argc: c_int, _argv: *const *const c_char) -> c_int {
    // SAFETY: the generated object defines `vibra_program` as a read-only
    // `VibraProgram` that lives as long as the process; the link fails if it
    // does not.
    let program = unsafe { &vibra_program };
    let arguments = || std::env::args_os().skip(1).collect::<Vec<_>>();
    // SAFETY: the code generator emitted the descriptor and its tables as
    // read-only data, and step functions that follow the contract of the
    // routines, which is the contract of `launch_system`.
    #[cfg(not(feature = "harness"))]
    let status = unsafe {
        crate::launcher::launch_system(program, arguments, &mut std::io::stderr())
    };
    // SAFETY: as above; the contract of `launch_harness` is the same.
    #[cfg(feature = "harness")]
    let status = unsafe {
        crate::harness::launch_harness(
            program,
            &arguments(),
            &mut std::io::stdin(),
            &mut std::io::stdout(),
            &mut std::io::stderr(),
        )
    };
    status
}
