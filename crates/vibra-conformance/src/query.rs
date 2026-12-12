//! The `query` operation under `toolingV2`.
//!
//! `docs/spec/07-diagnostics-and-conformance.md`, "Case operations and
//! inputs": a `query` case names a captured tree, a `subject`, and its
//! `include` and `expand` options, and its expectation `query` is the VIBON
//! projection of the payload ([`crate::projection`]), compared as decoded
//! values (`docs/roadmap/v0.0.2/m3/spec-questions.md`, Q30). The handler
//! captures the tree as a project root and runs the workspace engine's
//! [`vibra_workspace::query::query`], the one `vibra query` runs, and
//! projects the engine's one rendering of the payload.
//!
//! A query that answers is accepted. A refusal is refuted with no payload:
//! invalid input with no diagnostic, an ambiguous subject with its
//! `@tool.invalidPlan`, a capture fault with the capture's diagnostics; a
//! snapshot past the nesting limit is unknown with the limit alone.

use vibra_workspace::query::index::index_text;
use vibra_workspace::query::{Expand, Include, QueryOptions, QueryRefusal, query};
use vibra_workspace::{Discovery, WorkspaceCapture};

use crate::corpus::Case;
use crate::manifest::Verdict;
use crate::profile::{
    CaseObservation, ConformanceOperation, HandlerError, ProfileHandler,
};
use crate::projection::to_vibon;

/// The `query` handler: captures the declared tree and answers the
/// declared subject with the declared options.
#[derive(Clone, Copy, Debug, Default)]
pub struct QueryHandler;

/// The options the manifest's `include` and `expand` lists name.
fn options(
    include: &[String],
    expand: &[String],
) -> Result<QueryOptions, HandlerError> {
    let mut options = QueryOptions::default();
    for name in include {
        let include = Include::ALL
            .into_iter()
            .find(|include| include.as_str() == name)
            .ok_or_else(|| HandlerError::new(format!("`{name}` is no include")))?;
        options.include.push(include);
    }
    for name in expand {
        let expand = Expand::ALL
            .into_iter()
            .find(|expand| expand.as_str() == name)
            .ok_or_else(|| HandlerError::new(format!("`{name}` is no expansion")))?;
        options.expand.push(expand);
    }
    options.include.sort();
    options.include.dedup();
    options.expand.sort();
    options.expand.dedup();
    Ok(options)
}

impl ProfileHandler for QueryHandler {
    fn can_run(&self, case: &Case) -> bool {
        case.manifest().operation == ConformanceOperation::Query
    }

    fn run(&self, case: &Case) -> Result<CaseObservation, HandlerError> {
        let inputs = &case.manifest().inputs;
        let subject = inputs
            .subject
            .as_deref()
            .ok_or_else(|| HandlerError::new("a query case declares its subject"))?;
        let Ok(options) = options(&inputs.include, &inputs.expand) else {
            // An option outside the table is invalid input, as on the
            // command line.
            return Ok(CaseObservation::new(Verdict::Refuted));
        };
        let directory = case.tree()?;
        let capture = WorkspaceCapture::capture(&directory, Discovery::Exact);
        Ok(match query(&capture, subject, &options) {
            Ok(result) => {
                let mut observation = CaseObservation::new(Verdict::Accepted);
                let payload = result.payload();
                observation.query = Some(
                    to_vibon(&payload.to_string())
                        .map_err(|error| HandlerError::new(error.to_string()))?,
                );
                // The index's own observation is its `@index.v2` document.
                observation.index = index_text(&payload);
                observation
            }
            Err(QueryRefusal::InvalidInput(_)) => {
                CaseObservation::new(Verdict::Refuted)
            }
            Err(QueryRefusal::Ambiguous(diagnostic)) => {
                let mut observation = CaseObservation::new(Verdict::Refuted);
                observation.diagnostics = vec![*diagnostic];
                observation
            }
            Err(QueryRefusal::CaptureFault(diagnostics)) => {
                let mut observation = CaseObservation::new(Verdict::Refuted);
                observation.diagnostics = diagnostics;
                observation
            }
            Err(QueryRefusal::LimitExceeded(diagnostics)) => {
                let mut observation = CaseObservation::new(Verdict::Unknown);
                observation.diagnostics = diagnostics;
                observation
            }
        })
    }
}
