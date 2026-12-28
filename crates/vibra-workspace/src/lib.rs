//! The Vibra workspace: the project file, discovery, the confined source
//! snapshot, the workspace revision, and the source graph.
//!
//! `docs/spec/04-programs-and-packages.md`, "Project file" and "Discovery and
//! the source snapshot", fix the `@project.v2` document, how a project is
//! found, the target-root rules, and the module path rules.
//! `docs/spec/07-diagnostics-and-conformance.md`, "Persistent observations",
//! fixes the `@sourceGraph.v1` observation, and
//! `docs/spec/05-tooling.md`, "Snapshot, claim and witness identity", the
//! workspace revision.
//!
//! The pipeline is [`decode_project`] (no path is read), [`discover_project`]
//! or [`discover_project_at`] (the one marker), [`SourceSnapshot::capture`]
//! (the target roots are checked before any source directory is listed, and
//! no source byte is read before the walk's checks pass), and
//! [`SourceGraph::build`]. Later phases receive the snapshot and no
//! filesystem access; [`resolve_input`] hands its modules to resolution,
//! [`check_snapshot`] checks the targets it covers, and [`plan_format`]
//! formats one confined document, checking a captured module's candidate
//! text in place of its bytes. [`run_tests`] discovers, checks, and runs the
//! tests of a snapshot, each in a fresh copy of the default host world or,
//! with [`run_tests_in`], of a [`HostWorld`] that [`decode_world`] reads,
//! and [`TestRun::document`] is its `@testRun.v2` observation, with the
//! [`AuditTrace`] of each test. [`library_source`] gives the text of an
//! embedded library module by its source identity, for a span that lies in one.
//!
//! Every read of a capture goes through one [`FileTree`] ([`tree`]), which
//! records what it observed, inside the acquisition loop of
//! [`edit::coordination`]. The modules [`approval`], [`identity`],
//! [`query`], [`edit`], [`slot`], [`present`], [`eval`], and
//! [`approve_write`] are the seams the steps of milestone 3 fill.
//!
//! # Position in the architecture
//!
//! This crate depends on `vibra-diagnostics`, `vibra-fmt`, `vibra-fs-scope`,
//! `vibra-host`, `vibra-interp`, `vibra-ir`, `vibra-resolve`,
//! `vibra-syntax`, and `vibra-types`. It is the tooling crate that reads a
//! project's files, and the only crate that holds an interpreter and the host
//! broker at once; no language crate depends on it.

pub mod approval;
pub mod approve_write;
pub mod binding;
pub mod dependencies;
pub mod edit;
pub mod entry;
pub mod eval;
pub mod identity;
pub mod present;
pub mod query;
pub mod run;
pub mod slot;
pub mod tree;

mod discovery;
mod format_plan;
mod library;
mod nesting;
mod project;
mod resolve;
mod revision;
mod selector;
mod semantic;
mod snapshot;
mod source_graph;
mod test_runner;
#[cfg(test)]
mod test_tree;

pub use approval::{ApprovalState, Expectations, TestApproval};
pub use discovery::{
    DiscoveredProject, Discovery, discover_project, discover_project_at, load, locate,
};
pub use edit::coordination::{Hold, Mode};
pub use format_plan::{
    FormatPlan, InvalidPath, WorkspaceCapture, format_mode, plan_format,
};
pub use library::library_source;
pub use nesting::{COMMAND_STACK, SOURCE_NESTING, nesting_fault, source_nesting_limit};
pub use project::{
    Availability, Dependency, DependencyKind, PROJECT_FILE_NAME, PROJECT_FORMAT,
    Package, Project, Recipe, Target, TargetKind, decode_project, is_target_atom,
    project_schema,
};
pub use resolve::resolve_input;
pub use revision::{
    RevisionError, RevisionKind, RevisionRecord, TOOLCHAIN_SOURCE_ID,
    embedded_toolchain_record, toolchain_document, toolchain_record,
    workspace_revision,
};
pub use semantic::{WorkspaceCheck, check_feedback, check_snapshot};
pub use snapshot::{
    Captured, SourceFile, SourceSnapshot, SourceUnit, TESTS_ROOT, UnitKind,
};
pub use source_graph::{GRAPH_FORMAT, GraphDependency, SourceGraph};
pub use test_runner::{
    Executed, InvalidSelection, Planned, PlannedTest, Suite, SuiteResult,
    TEST_RUN_FORMAT, TestItem, TestOutcome, TestRun, TestSelector, WORK_BUDGET,
    observation_type, run_tests, run_tests_in, run_tests_with,
};
pub use tree::{FileTree, RealTree};
// The types the runner's outcomes are made of, so that a consumer of
// `run_tests` reads them without depending on the interpreter or the IR.
pub use vibra_interp::{
    FailureKind, Limit, LimitProfile, Limits, MemoryBudget, TestAssertionFailure,
};
// The host world a test runs in and the trace it records, so that a
// consumer of `run_tests_in` builds the one and reads the other without
// depending on the host.
pub use vibra_host::trace::AuditTrace;
pub use vibra_host::world::{HostWorld, decode_world};
pub use vibra_ir::{SourceOrigin, Trap};
// The obligation records a check found, so that a consumer of a
// WorkspaceCheck reads them without depending on the checker.
pub use vibra_types::Obligation;
// The reader's tables, its data reader and typed decoder, and the formatter's
// layout, which the `reference` command reads at the call without depending
// on the reader or the formatter.
pub use vibra_fmt::format_document;
pub use vibra_syntax::canonical::canonical_tokens;
pub use vibra_syntax::source::keyword;
pub use vibra_syntax::{
    FieldSchema, RESERVED_WORDS, RecordSchema, Schema, Slot, TypedDocument,
    canonical_string, decode, parse_data, with_source_cache,
};
// The node of a decoded document, the prelude names, and the embedded
// standard library, from which the `reference` card renders its lists.
pub use vibra_syntax::TypedNode;
pub use vibra_types::{CheckSession, PRELUDE, load_stdlib};
