//! The deriver of `format`, the operation `lint --write` and a plan's
//! formatting use. Step 34 fills it; until then it answers unavailable.

use super::operations::Derived;
use super::{OperationKind, Planned};
use crate::edit::plan::Operation;
use crate::format_plan::WorkspaceCapture;

/// The changes of the tree one `format` operation makes.
///
/// # Errors
///
/// `@tool.unavailable`: the kind is outside this release.
pub fn derive(
    _: &WorkspaceCapture,
    _: &Operation,
) -> Result<Vec<Derived>, Box<Planned>> {
    Err(Box::new(Planned::unavailable(OperationKind::Format)))
}
