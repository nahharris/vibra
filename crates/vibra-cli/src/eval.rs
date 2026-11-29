//! `vibra eval SUBJECT [--arg VIBON]...`.
//!
//! `docs/spec/05-tooling.md`, "Program arguments, execution and evaluation".
//! Step 15 lands it.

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
