//! Direct PE entry for a temporary Windows x64 program.
#![no_std]

unsafe extern "C" {
    static vibra_program: u8;
    fn vibra_dev_launch(program: *const u8) -> i32;
}

/// Pass the address without reading the version-dependent descriptor.
#[unsafe(no_mangle)]
pub extern "system" fn main() -> i32 {
    // SAFETY: only linked with the generator's read-only descriptor,
    // the matching runtime and its program's live functions.
    unsafe { vibra_dev_launch(&raw const vibra_program) }
}
