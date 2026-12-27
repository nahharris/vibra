//! The conformance corpus runner.
//!
//! `docs/spec/07-diagnostics-and-conformance.md` requires a corpus of Vibra
//! cases that is independent of any backend and organized by the rule each
//! case tests. This crate loads that corpus from `conformance/cases`, checks
//! every case against the rule index (`conformance/rules.tsv` and each file of
//! `conformance/rules/`, read by [`RuleIndex::from_root`]), dispatches each
//! case to a handler of its profile, and compares the handler's observations
//! with the expectations written from the specification. It has no mode that
//! writes an expectation.
//!
//! # Position in the architecture
//!
//! This crate sits above every other node and may depend on all of them. That
//! also makes it the home of workspace-wide structural invariants, such as
//! the architecture test in `tests/`, which no single crate can check from
//! the inside.
//!
//! # Handlers
//!
//! [`ReaderV2Handler`] runs the `reader` operation under `readerV2`;
//! [`ProjectDecodeHandler`], [`SourceGraphHandler`], [`ResolveHandler`], and
//! [`WorkspaceCheckHandler`] run `projectDecode`, `sourceGraph`, `resolve`,
//! and `workspaceCheck` under `staticV2`; [`InterpretHandler`],
//! [`WorkspaceRunHandler`], [`WorkspaceTestHandler`], and [`EvalHandler`]
//! run `interpret`, `workspaceRun`, `workspaceTest`, and `eval` under
//! `interpreterV2`; [`FormatHandler`], [`QueryHandler`], and
//! [`EditHandler`] run `format`, `query`, and `edit` under `toolingV2`.
//! [`WorkspaceBuildHandler`] verifies `workspaceBuild` under `nativeV1`.
//! [`projection`] is the VIBON projection the `query` and `edit`
//! expectations are compared through. Every other case is unavailable until
//! the step that makes its observations exist registers a handler.

pub mod cache;
mod corpus;
pub mod differential;
pub mod edit;
mod eval;
mod format;
mod interpret;
mod manifest;
mod observation;
pub mod parallel;
pub mod parity;
pub mod process;
mod profile;
mod project;
pub mod projection;
mod query;
mod reader;
mod resolve;
pub mod root;
mod rules;
pub mod runner;
mod standard;
pub mod test_root;
mod workspace_build;
mod workspace_check;
mod workspace_run;
mod workspace_test;

pub use corpus::{Case, Corpus, CorpusError, corpus_root, workspace_root};
pub use edit::EditHandler;
pub use eval::EvalHandler;
pub use format::FormatHandler;
pub use interpret::{
    INTERPRET_BUDGET, InterpretHandler, case_entry, observe_interpretation,
};
pub use manifest::{
    BuildFacts, CaseExpectations, CaseInputs, CaseManifest, ENTRY_MODULE,
    ExpectedDiagnostic, ExpectedFix, ExpectedRelatedSpan, MANIFEST_FILE_NAME,
    ManifestError, Verdict, entry_name,
};
pub use profile::{
    CaseObservation, ConformanceOperation, ConformanceProfile, HandlerError,
    ProfileHandler, UnknownOperation, UnknownProfile,
};
pub use project::{ProjectDecodeHandler, SourceGraphHandler};
pub use query::QueryHandler;
pub use reader::ReaderV2Handler;
pub use resolve::ResolveHandler;
pub use rules::{
    IdentityParts, InvalidIdentity, RULE_PREFIXES, RULES_FILE_NAME, RULES_HEADER,
    RuleIndex, RuleRow, RuleStatus, RulesError, parse_identity,
};
pub use runner::{CaseReport, CaseStatus, ConformanceRunner, ProfileCounts, RunReport};
pub use standard::{DispatchResult, ProfileDispatcher, standard_dispatcher};
pub use workspace_build::WorkspaceBuildHandler;
pub use workspace_check::WorkspaceCheckHandler;
pub use workspace_run::WorkspaceRunHandler;
pub use workspace_test::WorkspaceTestHandler;
