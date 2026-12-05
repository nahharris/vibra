//! `vibra edit fix SUBJECT [--write]`: the one safe fix at the subject.
//!
//! `docs/spec/05-tooling.md`, "Command surface" ("`edit fix` needs exactly
//! one applicable safe fix") and "Transactional edit plans". The line is the
//! one-element plan `{kind: @fix subject: SUBJECT}`, planned through the
//! operation table of `vibra_workspace::edit` and previewed by
//! [`super::plan`], or written through [`super::write`] with `--write`. A
//! subject at which no safe fix, or more than one, applies is invalid input.

use vibra_workspace::edit::OperationKind;
use vibra_workspace::edit::plan::Operation;

use super::plan;
use crate::args::Invocation;
use crate::render::Response;

/// Whether this tool supports the command: the inventory reads it.
pub const SUPPORTED: bool = true;

/// The kind of the operation the line plans.
pub const KIND: OperationKind = OperationKind::Fix;

/// The response to a well-formed line of the command.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    let operation = (|| -> Result<Operation, String> {
        Ok(Operation::Fix {
            subject: plan::subject(invocation, 0)?,
        })
    })();
    plan::single(invocation, operation)
}
