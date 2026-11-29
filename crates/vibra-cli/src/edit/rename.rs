//! `vibra edit rename SUBJECT NEWNAME [--write]`.
//!
//! `docs/spec/05-tooling.md`, "Transactional edit plans". Step 30 lands it.
//! Its operation is planned through the table of `vibra_workspace::edit`.

use vibra_workspace::edit::OperationKind;

use crate::args::Invocation;
use crate::render::Response;

/// Whether this tool supports the command: the inventory reads it.
pub const SUPPORTED: bool = false;

/// The kind of the operation the line plans.
pub const KIND: OperationKind = OperationKind::Rename;

/// The response to a well-formed line of the command: unavailable, whatever
/// its operands hold.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    crate::unavailable(invocation.globals.format, invocation.line.name())
}
