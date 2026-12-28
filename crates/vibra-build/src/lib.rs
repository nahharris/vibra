//! The build driver: toolchain discovery and the link driver (package X3-07 of
//! the Nexus plan).
//!
//! A prepared target of a closed snapshot goes through
//! [`vibra_lower::lower_with_leaves`], [`vibra_exec::verified`], and
//! [`vibra_codegen::emit`] to an object, which carries the target's launch
//! record and origin table, and the linker of the host joins that object with
//! the runtime archive into an executable. [`build_target`] does all of it:
//! [`build_object`], which writes nothing, and [`link_object`].
//!
//! [`produce_pair`] requires the installed profile, verifies a private
//! copy of the exact system archive and reopens both staged files. It
//! does not select a generation or run the program.
//!
//! [`BuildSlot::publish`] installs a fresh pair and selects it with one
//! rename after the caller accepts the response size. [`BuildSlot::read`]
//! returns a [`BuildReader`] to hold through copying or launching. A
//! caller keeping only the path must reopen the named generation.
//!
//! A harness root has no target to prepare: [`build_root_object`] lowers a
//! checked program whose entry is the root and emits it with a root record
//! where the object of a target holds its launch record, and [`build_root`]
//! links it. Only the `harness` archive runs such an object, and only the
//! toolchain's own tests build one.
//!
//! - A [`Profile`] is everything the build of one target depends on, as data:
//!   [`PROFILES`] has one for `x86_64-pc-windows-msvc`, linked by the MSVC
//!   `link.exe`, and two linked by the C compiler driver of the machine: one for
//!   `x86_64-unknown-linux-gnu`, and one for `aarch64-apple-darwin`, against the
//!   macOS SDK.
//! - [`LinkTools`] is the tools of a profile, whichever its driver:
//!   [`LinkTools::from_machine`] finds those of this host. An object, an
//!   archive, or tools of another target are refused before the link.
//! - [`Sources`] holds the ambient facts discovery starts from, and
//!   [`Sources::from_machine`] is the one function that reads them.
//!   [`Toolchain::discover`] is a function of a `Sources` and the filesystem.
//! - [`link_command`] builds the link command as a value, from a
//!   [`Toolchain`] and three paths; the linker runs without a shell, in the
//!   environment of [`link_environment`].
//! - [`CcSources`], [`CcToolchain`], [`cc_command`], and [`cc_environment`]
//!   are the same for a C compiler driver.
//! - A host links for its own target. On a host with no profile, and for any
//!   other target, the driver answers [`BuildError::Unsupported`]. The crate
//!   compiles everywhere.
//! - [`native_target`] answers the target this host links for, or the reason
//!   it has none.
//! - The runtime archive is an input: [`BuildOptions::archive`]. [`archive`]
//!   answers where this workspace built the one of a profile, or the command
//!   that builds it.
//!
//! The crate reads the environment, starts the linker, and writes files, all in
//! the module `system`, which no other module of the crate may duplicate.
//!
//! Every failure is a [`BuildError`], and [`BuildError::diagnostic`] is its
//! diagnostic.

mod cc;
mod contents;
mod error;
mod link;
pub mod manifest;
mod pair;
mod pipeline;
mod profile;
mod sources;
mod system;
mod toolchain;
mod tools;
mod worker_pe;

// Prepared targets, shared with the tests of `vibra-lower`. Declared at the
// crate root: a path under an inline module resolves through a directory named
// after the module.
#[cfg(test)]
#[allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]
#[path = "../../vibra-lower/tests/support/targets.rs"]
mod targets;

pub use cc::{CcSources, CcToolchain, cc_command, cc_environment};
pub use error::BuildError;
pub use link::{
    ArchiveProfile, LinkCommand, SYSTEM_LIBRARIES, archive, link_command,
    link_environment, run_link,
};
pub use pair::{StagedPair, checked_archive, produce_pair};
pub use pipeline::{
    BuildOptions, Built, OBJECT_FILE, build_object, build_root, build_root_object,
    build_root_program, build_target, link_object, root_program_object,
};
pub use profile::{
    CcProfile, Driver, LinkerVersion, Machine, PROFILES, Profile, Sysroot,
};
pub use sources::{Sources, parse_installation_path, parse_kits_root};
pub use system::publication::{Reader as BuildReader, Slot as BuildSlot};
pub use system::{publish_target, run_development, run_worker};
pub use toolchain::{Toolchain, native_target};
pub use tools::{LinkSources, LinkTools, Versions};
pub use vibra_codegen::with_function_cache;
pub use vibra_codegen::{Object, Target};
