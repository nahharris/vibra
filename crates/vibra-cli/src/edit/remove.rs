//! `vibra edit remove SUBJECT [--write]`: the node at the slot removed.
//!
//! `docs/spec/05-tooling.md`, "Transactional edit plans". The line is the
//! one-element plan, previewed by [`super::plan`]; `--write` is not
//! available in this release.

use vibra_workspace::edit::OperationKind;
use vibra_workspace::edit::plan::Operation;

use super::plan;
use crate::args::Invocation;
use crate::render::Response;

/// Whether this tool supports the command: the inventory reads it.
pub const SUPPORTED: bool = true;

/// The kind of the operation the line plans.
pub const KIND: OperationKind = OperationKind::Remove;

/// The response to a well-formed line of the command.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    let operation = (|| -> Result<Operation, String> {
        Ok(Operation::Remove {
            subject: plan::subject(invocation, 0)?,
        })
    })();
    plan::single(invocation, operation)
}
