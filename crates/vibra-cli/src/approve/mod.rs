//! `vibra approve TARGET [--write]`.
//!
//! `docs/spec/05-tooling.md`, "Snapshot, claim and witness identity". Step 18
//! lands the presentation and step 20 the write of [`mod@write`].

pub mod write;

use crate::args::Invocation;
use crate::render::Response;

/// Whether this tool supports the command: the inventory reads it.
pub const SUPPORTED: bool = false;

/// The response to a well-formed line of the command: unavailable, whatever
/// its operands hold.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    crate::unavailable(invocation.globals.format, invocation.line.name())
}
