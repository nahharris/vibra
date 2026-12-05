//! `vibra edit imports PATH [--write]`: a module's imports organized.
//!
//! `docs/spec/05-tooling.md`, "Command surface" and "Transactional edit
//! plans" ("Organizing imports sorts a module's imports and removes every
//! import no reference of the module resolves through, keeping one whose
//! removal the check would report"). The line is the one-element plan
//! `{kind: @imports path: PATH}`, planned through the operation table of
//! `vibra_workspace::edit` and previewed by [`super::plan`], or written
//! through [`super::write`] with `--write`. A path that names no module of
//! the workspace's local units is invalid input.

use vibra_workspace::edit::OperationKind;
use vibra_workspace::edit::plan::Operation;

use super::plan;
use crate::args::Invocation;
use crate::render::Response;

/// Whether this tool supports the command: the inventory reads it.
pub const SUPPORTED: bool = true;

/// The kind of the operation the line plans.
pub const KIND: OperationKind = OperationKind::Imports;

/// The response to a well-formed line of the command.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    let operation = (|| -> Result<Operation, String> {
        Ok(Operation::Imports {
            path: plan::operand(invocation, 0)?.to_owned(),
        })
    })();
    plan::single(invocation, operation)
}
