//! The `--write` path of `approve`: it publishes the approval document
//! through `vibra_workspace::approve_write`. Step 20 fills it.

use vibra_schema::CommandOutcome;

use crate::render::{Response, status_for};

/// The response to `approve TARGET --write` given its `preview`: a write
/// this tool does not support yet is `@tool.unavailable`, and the preview is
/// returned with nothing written.
#[must_use]
pub(crate) fn run(mut preview: Response) -> Response {
    let unavailable = crate::unavailable(preview.format, "approve --write".to_owned());
    preview.result = CommandOutcome::Unavailable;
    preview.status = status_for(CommandOutcome::Unavailable);
    preview.diagnostics.extend(unavailable.diagnostics);
    preview
}
