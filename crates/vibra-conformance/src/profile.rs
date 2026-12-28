//! Profiles, operations, and the handler interface of the corpus runner.
//!
//! `docs/spec/07-diagnostics-and-conformance.md` names six conformance
//! profiles ("Conformance profiles") and ten case operations ("Case operations
//! and inputs"). Both are closed sets spelled as camelCase atoms without the
//! `@`. A handler registers under a profile and returns backend-neutral
//! observations for the cases it can run.

use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use vibra_diagnostics::{Diagnostic, DiagnosticCode};
use vibra_workspace::{Discovery, HostWorld, Mode, RealTree, SourceSnapshot};

use crate::corpus::{Case, CorpusError};
use crate::manifest::{ManifestError, Verdict, decode_host_world};

/// A versioned statement of what a tool supports.
///
/// Profiles are capabilities, not source dialects. A handler registered for a
/// broader profile may run a case requiring a narrower one, and a valid case
/// outside every registered profile is unavailable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConformanceProfile {
    /// The source and VIBON readers, recovery, canonical format, and syntax
    /// diagnostics.
    ReaderV2,
    /// `readerV2` plus names, types, guards, effect rows, project and binding
    /// validation.
    StaticV2,
    /// `staticV2` plus reference execution, the operation registry, fake and
    /// system worlds.
    InterpreterV2,
    /// `staticV2` plus the query, edit, schema, CLI, and MCP contracts.
    ToolingV2,
    /// `staticV2` plus verified execution IR, the native runtime, code
    /// generation, linking, launch, and native observations.
    NativeV1,
    /// Everything a release requires.
    FullV2,
}

impl ConformanceProfile {
    /// Every profile, in the order of the specification table.
    pub const ALL: &'static [Self] = &[
        Self::ReaderV2,
        Self::StaticV2,
        Self::InterpreterV2,
        Self::ToolingV2,
        Self::NativeV1,
        Self::FullV2,
    ];

    /// The spelling used by `case.toml` and in reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReaderV2 => "readerV2",
            Self::StaticV2 => "staticV2",
            Self::InterpreterV2 => "interpreterV2",
            Self::ToolingV2 => "toolingV2",
            Self::NativeV1 => "nativeV1",
            Self::FullV2 => "fullV2",
        }
    }

    /// Whether `self` includes everything `required` covers.
    ///
    /// The relation is the "Covers" column of the specification table:
    /// `staticV2` includes `readerV2`; `interpreterV2`, `toolingV2`, and
    /// `nativeV1` each include `staticV2` and nothing beside it; `nativeV1`
    /// does not include `interpreterV2`; `fullV2` includes every profile.
    #[must_use]
    pub const fn supports(self, required: Self) -> bool {
        match self {
            Self::ReaderV2 => matches!(required, Self::ReaderV2),
            Self::StaticV2 => matches!(required, Self::ReaderV2 | Self::StaticV2),
            Self::InterpreterV2 => matches!(
                required,
                Self::ReaderV2 | Self::StaticV2 | Self::InterpreterV2
            ),
            Self::ToolingV2 => {
                matches!(required, Self::ReaderV2 | Self::StaticV2 | Self::ToolingV2)
            }
            Self::NativeV1 => {
                matches!(required, Self::ReaderV2 | Self::StaticV2 | Self::NativeV1)
            }
            Self::FullV2 => true,
        }
    }

    /// A coarse capability depth, used to choose the closest registered
    /// handler when more than one can run a case.
    #[must_use]
    pub const fn depth(self) -> u8 {
        match self {
            Self::ReaderV2 => 0,
            Self::StaticV2 => 1,
            Self::InterpreterV2 | Self::ToolingV2 | Self::NativeV1 => 2,
            Self::FullV2 => 3,
        }
    }
}

impl fmt::Display for ConformanceProfile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A profile spelling outside the closed set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownProfile {
    value: String,
}

impl UnknownProfile {
    /// The spelling that failed to parse.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}

impl fmt::Display for UnknownProfile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "unknown conformance profile `{}`", self.value)
    }
}

impl std::error::Error for UnknownProfile {}

impl FromStr for ConformanceProfile {
    type Err = UnknownProfile;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .iter()
            .copied()
            .find(|profile| profile.as_str() == value)
            .ok_or_else(|| UnknownProfile {
                value: value.to_owned(),
            })
    }
}

/// The closed operation a case selects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConformanceOperation {
    /// One `.vib` or `.vibon` document: the lossless tree, recovery, and
    /// diagnostics.
    Reader,
    /// Exactly one `project.vibon`: the typed decode, with no discovery.
    ProjectDecode,
    /// One confined tree with its `project.vibon`: the source graph.
    SourceGraph,
    /// The same tree: resolved identities, imports, and references.
    Resolve,
    /// The same tree: the static result.
    WorkspaceCheck,
    /// The same tree plus one document: the formatted text.
    Format,
    /// A captured workspace, a subject, an offset, and options: the query
    /// result.
    Query,
    /// A captured workspace and one file holding the VIBON operation list:
    /// the edit plan, previewed.
    Edit,
    /// One pure module, checked as a one-module workspace, and the function
    /// without parameters its `entry` names, which is called.
    Interpret,
    /// One confined tree, a subject, and its arguments, each a `@value.v2`
    /// document: the canonical result, an observation error, or the
    /// diagnostics of a refused or limited evaluation.
    Eval,
    /// The same tree, one binary target: startup, the entry's result, and the
    /// audit trace.
    WorkspaceRun,
    /// The same tree: one suite result.
    WorkspaceTest,
    /// Build one binary without launching it, through the installed CLI.
    WorkspaceBuild,
}

impl ConformanceOperation {
    /// Every operation, in the order of the specification table.
    pub const ALL: &'static [Self] = &[
        Self::Reader,
        Self::ProjectDecode,
        Self::SourceGraph,
        Self::Resolve,
        Self::WorkspaceCheck,
        Self::Format,
        Self::Query,
        Self::Edit,
        Self::Interpret,
        Self::Eval,
        Self::WorkspaceRun,
        Self::WorkspaceTest,
        Self::WorkspaceBuild,
    ];

    /// The spelling used by `case.toml`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Reader => "reader",
            Self::ProjectDecode => "projectDecode",
            Self::SourceGraph => "sourceGraph",
            Self::Resolve => "resolve",
            Self::WorkspaceCheck => "workspaceCheck",
            Self::Format => "format",
            Self::Query => "query",
            Self::Edit => "edit",
            Self::Interpret => "interpret",
            Self::Eval => "eval",
            Self::WorkspaceRun => "workspaceRun",
            Self::WorkspaceTest => "workspaceTest",
            Self::WorkspaceBuild => "workspaceBuild",
        }
    }

    /// The profile this operation is the own operation of, as the "Case
    /// operations" column of the profile table gives it. A case names exactly
    /// this profile. The test-only driver corpus has its own reader outside this enum.
    #[must_use]
    pub const fn profile(self) -> ConformanceProfile {
        match self {
            Self::Reader => ConformanceProfile::ReaderV2,
            Self::WorkspaceBuild => ConformanceProfile::NativeV1,
            Self::ProjectDecode
            | Self::SourceGraph
            | Self::Resolve
            | Self::WorkspaceCheck => ConformanceProfile::StaticV2,
            Self::Interpret | Self::Eval | Self::WorkspaceRun | Self::WorkspaceTest => {
                ConformanceProfile::InterpreterV2
            }
            Self::Format | Self::Query | Self::Edit => ConformanceProfile::ToolingV2,
        }
    }
}

impl fmt::Display for ConformanceOperation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// An operation spelling outside the closed set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownOperation {
    value: String,
}

impl UnknownOperation {
    /// The spelling that failed to parse.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}

impl fmt::Display for UnknownOperation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "unknown conformance operation `{}`", self.value)
    }
}

impl std::error::Error for UnknownOperation {}

impl FromStr for ConformanceOperation {
    type Err = UnknownOperation;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .iter()
            .copied()
            .find(|operation| operation.as_str() == value)
            .ok_or_else(|| UnknownOperation {
                value: value.to_owned(),
            })
    }
}

/// The backend-neutral facts a handler returns for one case.
///
/// Every snapshot is the canonical text the handler produced for the
/// observation of that name; `None` when the handler did not produce it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseObservation {
    /// The verdict the handler observed.
    pub verdict: Verdict,
    /// Result and portable identity of a public build.
    pub build: Option<crate::BuildFacts>,
    /// Diagnostics in emission order.
    pub diagnostics: Vec<Diagnostic>,
    /// The `@tree.v2` observation.
    pub tree: Option<String>,
    /// The formatted text.
    pub formatted: Option<String>,
    /// The `@sourceGraph.v1` observation.
    pub graph: Option<String>,
    /// The `@resolved.v2` observation.
    pub resolved: Option<String>,
    /// The `@types.v2` observation.
    pub types: Option<String>,
    /// The `@value.v2` observation of an executed result.
    pub result: Option<String>,
    /// The `@testRun.v2` observation.
    pub test_run: Option<String>,
    /// The `@targetRun.v2` observation.
    pub target_run: Option<String>,
    /// The VIBON projection of a `query` payload.
    pub query: Option<String>,
    /// The `@index.v2` observation.
    pub index: Option<String>,
    /// The `@value.v2` observation of an `eval`.
    pub eval: Option<String>,
    /// The observation error record of an `eval` whose result cannot be
    /// shown, the record a test record holds.
    pub observation_error: Option<String>,
    /// The VIBON projection of an `edit` payload.
    pub edit: Option<String>,
    /// The host event the execution ended with.
    pub host_event: Option<DiagnosticCode>,
}

impl CaseObservation {
    /// An observation with `verdict` and nothing else.
    #[must_use]
    pub const fn new(verdict: Verdict) -> Self {
        Self {
            verdict,
            build: None,
            diagnostics: Vec::new(),
            tree: None,
            formatted: None,
            graph: None,
            resolved: None,
            types: None,
            result: None,
            test_run: None,
            target_run: None,
            query: None,
            index: None,
            eval: None,
            observation_error: None,
            edit: None,
            host_event: None,
        }
    }
}

/// A handler failure while running a case, or a handler that answers its
/// case unavailable: an operation outside this release, which is an
/// unavailable observation and never a passing one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandlerError {
    message: String,
    unavailable: bool,
}

impl HandlerError {
    /// A failure with a human-readable explanation.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            unavailable: false,
        }
    }

    /// The answer of a handler whose operation is outside this release.
    #[must_use]
    pub fn unavailable(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            unavailable: true,
        }
    }

    /// Whether the handler answered its case unavailable rather than
    /// failing.
    #[must_use]
    pub const fn is_unavailable(&self) -> bool {
        self.unavailable
    }

    /// The explanation.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for HandlerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for HandlerError {}

/// A step of a handler that fails is a handler failure explained by that
/// step's error.
macro_rules! handler_failures {
    ($($error:ty),* $(,)?) => {
        $(impl From<$error> for HandlerError {
            fn from(error: $error) -> Self {
                Self::new(error.to_string())
            }
        })*
    };
}

handler_failures!(
    CorpusError,
    ManifestError,
    vibra_types::StdlibError,
    vibra_workspace::InvalidPath,
    vibra_workspace::InvalidSelection,
);

impl Case {
    /// The canonical directory of the case's one tree.
    pub(crate) fn tree(&self) -> Result<PathBuf, HandlerError> {
        self.tree_directory()?.ok_or_else(|| {
            HandlerError::new(format!(
                "a {} case declares one tree",
                self.manifest().operation
            ))
        })
    }

    /// The case's tree, discovered as a project root that searches no
    /// ancestor and captured; `Err` holds the diagnostics that stopped it.
    pub(crate) fn snapshot(
        &self,
    ) -> Result<Result<SourceSnapshot, Vec<Diagnostic>>, HandlerError> {
        let captured = SourceSnapshot::capture(
            &RealTree::new(),
            &self.tree()?,
            Discovery::Exact,
            Mode::Shared,
        );
        if let Some(hold) = captured.hold {
            hold.release();
        }
        Ok(captured.snapshot)
    }

    /// A fresh copy of the case's `hostWorld`, or the default world when it
    /// declares none.
    pub(crate) fn host_world(&self) -> Result<HostWorld, HandlerError> {
        match self.manifest().inputs.host_world.as_deref() {
            Some(source_id) => {
                Ok(decode_host_world(source_id, &self.read_bytes(source_id)?)?)
            }
            None => Ok(HostWorld::default()),
        }
    }
}

impl CaseObservation {
    /// A refuted observation of `diagnostics`.
    pub(crate) fn refuted(diagnostics: Vec<Diagnostic>) -> Self {
        let mut observation = Self::new(Verdict::Refuted);
        observation.diagnostics = diagnostics;
        observation
    }
}

/// The interface an implementation uses to plug into the runner.
pub trait ProfileHandler: Send + Sync {
    /// Whether this handler runs the declared shape of `case`, normally its
    /// operation. A profile can have several handlers; the dispatcher asks
    /// this before it selects one.
    fn can_run(&self, case: &Case) -> bool;

    /// Runs one case and returns its observations.
    fn run(&self, case: &Case) -> Result<CaseObservation, HandlerError>;
}
