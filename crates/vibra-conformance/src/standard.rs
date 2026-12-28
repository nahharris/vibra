//! The dispatcher and the standard set of handlers.

use std::collections::BTreeMap;
use std::fmt;

use crate::corpus::Case;
use crate::edit::EditHandler;
use crate::eval::EvalHandler;
use crate::format::FormatHandler;
use crate::interpret::InterpretHandler;
use crate::profile::{
    CaseObservation, ConformanceProfile, HandlerError, ProfileHandler,
};
use crate::project::{ProjectDecodeHandler, SourceGraphHandler};
use crate::query::QueryHandler;
use crate::reader::ReaderV2Handler;
use crate::resolve::ResolveHandler;
use crate::workspace_check::WorkspaceCheckHandler;
use crate::workspace_run::WorkspaceRunHandler;
use crate::workspace_test::WorkspaceTestHandler;

/// Selects the closest registered handler that can run each case.
#[derive(Default)]
pub struct ProfileDispatcher {
    handlers: BTreeMap<ConformanceProfile, Vec<Box<dyn ProfileHandler>>>,
}

type HandlerCandidate<'a> = (ConformanceProfile, &'a dyn ProfileHandler);
type HandlerSelection<'a> =
    Result<Option<HandlerCandidate<'a>>, (ConformanceProfile, String)>;

impl fmt::Debug for ProfileDispatcher {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProfileDispatcher")
            .field("profiles", &self.handlers.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl ProfileDispatcher {
    /// A dispatcher with no handler.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a handler under `profile`, beside the handlers already there.
    pub fn register<H>(&mut self, profile: ConformanceProfile, handler: H)
    where
        H: ProfileHandler + 'static,
    {
        self.handlers
            .entry(profile)
            .or_default()
            .push(Box::new(handler));
    }

    /// Builder form of [`Self::register`].
    #[must_use]
    pub fn with_handler<H>(mut self, profile: ConformanceProfile, handler: H) -> Self
    where
        H: ProfileHandler + 'static,
    {
        self.register(profile, handler);
        self
    }

    /// Dispatches one case to the closest handler that can run it.
    ///
    /// The candidates are the handlers whose profile includes the case's and
    /// that claim the case; the closest is the one whose profile is the
    /// fewest levels above the case's. Two closest candidates are a failure,
    /// never a choice.
    #[must_use]
    pub fn dispatch(&self, case: &Case) -> DispatchResult {
        self.dispatch_under(case, None)
    }

    /// During qualification only an interpreter handler can supply
    /// the reference observation. Native execution is scheduled separately.
    pub(crate) fn dispatch_under(
        &self,
        case: &Case,
        exact: Option<ConformanceProfile>,
    ) -> DispatchResult {
        let required = case.manifest().profile;
        let selection = match self.best_handler(required, case, exact) {
            Ok(selection) => selection,
            Err((provided, reason)) => {
                return DispatchResult::Failed {
                    required,
                    provided,
                    error: HandlerError::new(reason),
                };
            }
        };
        let Some((provided, handler)) = selection else {
            return DispatchResult::Unavailable {
                required,
                reason: format!(
                    "no handler runs operation `{}` under {required}",
                    case.manifest().operation
                ),
            };
        };
        match handler.run(case) {
            Ok(observation) => DispatchResult::Executed {
                required,
                provided,
                observation: Box::new(observation),
            },
            Err(error) if error.is_unavailable() => DispatchResult::Unavailable {
                required,
                reason: error.message().to_owned(),
            },
            Err(error) => DispatchResult::Failed {
                required,
                provided,
                error,
            },
        }
    }

    fn best_handler(
        &self,
        required: ConformanceProfile,
        case: &Case,
        exact: Option<ConformanceProfile>,
    ) -> HandlerSelection<'_> {
        let candidates = self
            .handlers
            .iter()
            .filter(|(profile, _)| profile.supports(required))
            .filter(|(profile, _)| exact.is_none_or(|selected| selected == **profile))
            .flat_map(|(profile, handlers)| {
                handlers
                    .iter()
                    .filter(|handler| handler.can_run(case))
                    .map(move |handler| (*profile, handler.as_ref()))
            })
            .collect::<Vec<_>>();
        let distance = |profile: ConformanceProfile| {
            profile.depth().saturating_sub(required.depth())
        };
        let Some(closest) = candidates
            .iter()
            .map(|(profile, _)| distance(*profile))
            .min()
        else {
            return Ok(None);
        };
        let mut matching = candidates
            .into_iter()
            .filter(|(profile, _)| distance(*profile) == closest);
        let Some(first) = matching.next() else {
            return Ok(None);
        };
        if matching.next().is_some() {
            return Err((
                first.0,
                format!(
                    "several handlers claim operation `{}` at profile distance {closest}",
                    case.manifest().operation
                ),
            ));
        }
        Ok(Some(first))
    }
}

/// The result of dispatching one case, before comparison.
#[derive(Debug)]
pub enum DispatchResult {
    /// A handler returned observations.
    Executed {
        /// The case's profile.
        required: ConformanceProfile,
        /// The profile of the handler that ran it.
        provided: ConformanceProfile,
        /// The observations.
        observation: Box<CaseObservation>,
    },
    /// No registered handler runs the case.
    Unavailable {
        /// The case's profile.
        required: ConformanceProfile,
        /// Why no handler was selected.
        reason: String,
    },
    /// The selected handler failed, or the selection was ambiguous.
    Failed {
        /// The case's profile.
        required: ConformanceProfile,
        /// The profile of the handler that failed.
        provided: ConformanceProfile,
        /// The failure.
        error: HandlerError,
    },
}

/// Every handler the workspace has, registered under its profile.
///
/// The reader runs under `readerV2`; the project decoder, the source graph,
/// resolution, and the workspace check run under `staticV2`. The interpreter
/// handles `interpret`, `eval`, `workspaceRun` and `workspaceTest` under
/// `interpreterV2`. The `format`, `query` and `edit` handlers use `toolingV2`.
/// Only `workspaceBuild` invokes the installed CLI under `nativeV1`.
/// The binary and the host tests build this one dispatcher, so the two cannot
/// disagree about which handlers exist.
#[must_use]
pub fn standard_dispatcher() -> ProfileDispatcher {
    ProfileDispatcher::new()
        .with_handler(ConformanceProfile::NativeV1, crate::WorkspaceBuildHandler)
        .with_handler(ConformanceProfile::ReaderV2, ReaderV2Handler)
        .with_handler(ConformanceProfile::StaticV2, ProjectDecodeHandler)
        .with_handler(ConformanceProfile::StaticV2, SourceGraphHandler)
        .with_handler(ConformanceProfile::StaticV2, ResolveHandler)
        .with_handler(ConformanceProfile::StaticV2, WorkspaceCheckHandler)
        .with_handler(ConformanceProfile::InterpreterV2, InterpretHandler)
        .with_handler(ConformanceProfile::InterpreterV2, WorkspaceRunHandler)
        .with_handler(ConformanceProfile::InterpreterV2, WorkspaceTestHandler)
        .with_handler(ConformanceProfile::InterpreterV2, EvalHandler)
        .with_handler(ConformanceProfile::ToolingV2, FormatHandler)
        .with_handler(ConformanceProfile::ToolingV2, QueryHandler)
        .with_handler(ConformanceProfile::ToolingV2, EditHandler)
}
