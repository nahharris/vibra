//! `vibra edit rename SUBJECT NEWNAME [--write]`: one renameable identity
//! and every token resolution binds to it.
//!
//! `docs/spec/05-tooling.md`, "Command surface" ("`edit rename` needs a
//! subject atom that names a declaration with an identity") and
//! "Transactional edit plans"; the line is the one-element plan
//! `{kind: @rename subject: SUBJECT name: NEWNAME}`,
//! planned through the operation table of `vibra_workspace::edit` and
//! previewed by [`super::plan`], or written through [`super::write`] with
//! `--write`. A subject that names no renameable declaration, and a
//! `NEWNAME` that is no identifier or is a reserved word or a prelude name,
//! are invalid input.

use vibra_workspace::edit::OperationKind;
use vibra_workspace::edit::plan::Operation;

use super::plan;
use crate::args::Invocation;
use crate::render::Response;

/// Whether this tool supports the command: the inventory reads it.
pub const SUPPORTED: bool = true;

/// The kind of the operation the line plans.
pub const KIND: OperationKind = OperationKind::Rename;

/// The response to a well-formed line of the command.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    let operation = (|| -> Result<Operation, String> {
        Ok(Operation::Rename {
            subject: plan::subject(invocation, 0)?,
            name: plan::operand(invocation, 1)?.to_owned(),
        })
    })();
    plan::single(invocation, operation)
}
