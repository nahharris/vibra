//! `vibra edit replace SUBJECT TEXT [--write]`: the node at the slot replaced
//! by the text of one node of its kind.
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
pub const KIND: OperationKind = OperationKind::Replace;

/// The response to a well-formed line of the command.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    let operation = (|| -> Result<Operation, String> {
        Ok(Operation::Replace {
            subject: plan::subject(invocation, 0)?,
            text: plan::text(invocation, 1)?,
        })
    })();
    plan::single(invocation, operation)
}
