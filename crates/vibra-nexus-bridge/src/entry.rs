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
    /// Defined by the generated object, as read-only data that lives as long
    /// as the process; the link fails if the object has none. It is a
    /// `VibraProgram` only when its version is this archive's.
    static vibra_program: VibraProgram;
}

/// Which launcher profile this build contains.
pub const PROFILE: &str = if cfg!(feature = "harness") {
    "harness"
} else {
    "system"
};

/// The mark of the `system` archive. A build looks for its name in the symbol
/// table of an archive, to know the profile before the link. Nothing reads its
/// value.
#[cfg(not(any(feature = "library", feature = "harness")))]
#[allow(non_upper_case_globals)]
#[unsafe(no_mangle)]
pub static vibra_archive_system: u8 = 0;

/// Makes a write to a pipe whose reader is gone an error of the write, as it is
/// on Windows. By default `SIGPIPE` ends the process instead, before the program
/// can be given the typed `closed` of `docs/spec/06-runtime.md`, "Standard
/// output and error". The start code of Rust's standard library does the same
/// and does not run here, because this archive defines `main`.
///
/// It holds whatever disposition the parent left, and changes nothing outside
/// this process. A program image that this one executes would inherit it. The
/// runtime starts none, and `std::process::Command` gives a child the default.
#[cfg(all(
    not(feature = "library"),
    any(target_os = "linux", target_os = "macos")
))]
fn ignore_broken_pipes() {
    // SAFETY: `SIG_IGN` installs no code to run, and no other thread exists yet
    // that could change the disposition at the same time.
    // The call fails only for a number that is no signal or one that cannot be
    // ignored, so its answer, the previous disposition, is not read.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
}

/// The process entry point of both profiles. Its own parameters are not read:
/// on Windows they hold the arguments in the code page of the process, which
/// has no spelling for every argument.
///
/// A standard stream the process was started without stays absent: the leaf of
/// such a stream is refused (`docs/spec/04-programs-and-packages.md`, "Startup
/// order"), so nothing is opened in its place.
#[cfg(not(feature = "library"))]
#[unsafe(no_mangle)]
#[inline(never)]
pub extern "C" fn main(_argc: c_int, _argv: *const *const c_char) -> c_int {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    ignore_broken_pipes();
    // The address alone: the object may be of another version, whose
    // descriptor has another layout, and admission reads the version first.
    let program = || &raw const vibra_program;
    let arguments = || std::env::args_os().skip(1).collect::<Vec<_>>();
    // SAFETY: the code generator emitted the descriptor, which begins with its
    // version, and its tables as read-only data, and step functions that follow
    // the contract of the routines, which is the contract of `launch_system`.
    #[cfg(not(feature = "harness"))]
    let status = unsafe {
        crate::launcher::launch_system(program(), arguments, &mut std::io::stderr())
    };
    // SAFETY: as above; the contract of `launch_harness` is the same.
    #[cfg(feature = "harness")]
    let status =
        crate::harness::on_stack(&arguments(), &mut std::io::stderr(), || unsafe {
            crate::harness::launch_harness(
                program(),
                &arguments(),
                &mut std::io::stdin(),
                &mut std::io::stdout(),
                &mut std::io::stderr(),
            )
        });
    status
}

/// Launch a compiler-produced descriptor from a temporary development executable.
///
/// # Safety
///
/// The caller must provide a generated program and matching routines with
/// the same lifetime and ABI required by `launch_system`. Called once in
/// a fresh grant-free child process.
#[cfg(all(
    feature = "dev-runtime",
    target_os = "windows",
    not(feature = "harness")
))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vibra_dev_launch(
    program: *const crate::abi::VibraProgram,
) -> i32 {
    // SAFETY: the private executable links the generator's descriptor and
    // functions, live for the entire process, as required of the caller.
    let status = unsafe {
        crate::launcher::launch_system(
            program,
            || std::env::args_os().skip(1).collect::<Vec<_>>(),
            &mut std::io::stderr(),
        )
    };
    // The private PE enters the shim directly, without CRT startup. Returning
    // from that thread can leave a background thread to set the process exit
    // code. Finish the whole child with the admitted program's status.
    std::process::exit(status)
}
