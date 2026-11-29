//! `vibra edit plan OPERATIONS [--write]`.
//!
//! `docs/spec/05-tooling.md`, "Transactional edit plans". Step 17 lands it.
//! Its operations are the records of one VIBON list, each planned through the
//! table of `vibra_workspace::edit`.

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
