//! The `--write` path every edit subcommand shares: the plan is written
//! through `vibra_workspace::edit::apply` under the hold of the capture.
//! Step 19 fills it.

use crate::args::Invocation;

/// Whether the line asks for its plan to be written.
#[must_use]
pub fn requested(invocation: &Invocation) -> bool {
    invocation
        .options
        .iter()
        .any(|(option, _)| *option == "--write")
}
