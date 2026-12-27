//! The version 2 command result envelope.
//!
//! `docs/spec/05-tooling.md`, "Versioned envelope and results".

use std::fmt;

use serde::Serialize;

use crate::SCHEMA_VERSION;
use crate::approve_payload::ApprovePayload;
use crate::build_payload::BuildPayload;
use crate::capability::CommandCapability;
use crate::diagnostic::{DiagnosticDocument, SpanDocument};
use crate::edit_plan::EditPayload;
use crate::eval_payload::EvalPayload;
use crate::lint_payload::LintPayload;
use crate::query_payload::QueryPayload;
use crate::reference_payload::ReferencePayload;
use crate::run_payload::{RunPayload, StartupRecordDocument, StartupStatus};
use crate::test_payload::TestPayload;
use crate::validate::{SchemaViolation, validate_command_result};

/// The observation an envelope describes.
///
/// It describes the observation requested. Passing sampled tests is `passed`
/// for that run, not a universal claim about the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    /// The observation succeeded.
    Passed,
    /// The observation was disproved.
    Refuted,
    /// The observation was not established.
    Unknown,
    /// The tool does not support the observation.
    Unsupported,
}

/// The eight command results of the result table.
///
/// The exit code each one maps to belongs to the process interface, not to
/// the contract of the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum CommandOutcome {
    /// The requested operation completed and succeeded.
    #[serde(rename = "@command.ok")]
    Ok,
    /// Static diagnostics prevent admission.
    #[serde(rename = "@command.diagnostics")]
    Diagnostics,
    /// At least one selected test failed.
    #[serde(rename = "@command.testFailed")]
    TestFailed,
    /// An invalid command, selector, or typed input.
    #[serde(rename = "@command.invalidInput")]
    InvalidInput,
    /// A tool, host, or startup failure or exhaustion.
    #[serde(rename = "@command.operationalFailure")]
    OperationalFailure,
    /// A known operation outside the supported profile.
    #[serde(rename = "@command.unavailable")]
    Unavailable,
    /// A registered toolchain or runtime defect.
    #[serde(rename = "@command.trap")]
    Trap,
    /// The program returned a non-zero `ExitCode`.
    #[serde(rename = "@command.programFailed")]
    ProgramFailed,
}

impl CommandOutcome {
    /// Every result, in the order of the result table.
    pub const ALL: [Self; 8] = [
        Self::Ok,
        Self::Diagnostics,
        Self::TestFailed,
        Self::InvalidInput,
        Self::OperationalFailure,
        Self::Unavailable,
        Self::Trap,
        Self::ProgramFailed,
    ];

    /// The exact atom spelling.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Ok => "@command.ok",
            Self::Diagnostics => "@command.diagnostics",
            Self::TestFailed => "@command.testFailed",
            Self::InvalidInput => "@command.invalidInput",
            Self::OperationalFailure => "@command.operationalFailure",
            Self::Unavailable => "@command.unavailable",
            Self::Trap => "@command.trap",
            Self::ProgramFailed => "@command.programFailed",
        }
    }
}

impl fmt::Display for CommandOutcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_atom())
    }
}

/// The limit profile and what an observation reached.
///
/// `reached` lists the limits reached, in order, and `complete` is `false`
/// after truncation or exhaustion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    /// The published limit profile identifier.
    pub profile: String,
    /// The limits reached, in order.
    pub reached: Vec<String>,
    /// Whether the observation is complete.
    pub complete: bool,
}

/// The `help` payload: the usage text and the support inventory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HelpPayload {
    /// The command hierarchy, with unavailable commands marked.
    pub usage: String,
    /// One record per command line.
    pub capabilities: Vec<CommandCapability>,
}

/// The `fmt` payload.
///
/// `docs/spec/05-tooling.md`, "Formatting": a preview carries the formatted
/// text; a written file carries `text: null`; diagnostics that prevent
/// writing carry the planned text with `written: false`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FmtPayload {
    /// The workspace-relative path, written with `/`.
    pub path: String,
    /// Whether the input bytes differ from the formatted bytes.
    pub changed: bool,
    /// Whether the file was replaced: true once its move returned, the one
    /// commit indicator of the write.
    pub written: bool,
    /// Whether the replacement is durable: true once the flush of its
    /// directory after the move returned.
    pub durable: bool,
    /// The formatted or planned text; `null` after a write, or when the file
    /// was never read or is not UTF-8.
    pub text: Option<String>,
    /// The approvals the write voids, as a plan's `voids`; empty unless
    /// written.
    pub voids: Vec<crate::VoidedRecord>,
    /// Whether the plan's semantic facts are available, as a plan's
    /// `complete`: `false` exactly when the plan of the write is, as where
    /// the state before had no snapshot and `voids` could not be decided.
    pub complete: bool,
}

/// The kind of a bare guard obligation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ObligationKind {
    /// A `requires` guard.
    Requires,
    /// An `ensures` guard.
    Ensures,
    /// A `where` guard.
    Where,
}

/// One obligation of the `check` payload.
///
/// `docs/spec/05-tooling.md`, "Structural position and semantic envelope",
/// "Obligation record": `{kind, declaration, predicateIdentity, source,
/// status, ruleIds, dependencies, counterexample}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObligationRecord {
    /// `requires`, `ensures`, or `where`.
    pub kind: ObligationKind,
    /// The identity of the declaration that contains the site.
    pub declaration: String,
    /// The identity of the guarded declaration.
    pub predicate_identity: String,
    /// The site: the call or the construction, and for an `ensures` its
    /// predicate.
    pub source: SpanDocument,
    /// `passed`, `refuted`, `unknown`, or `unsupported`.
    pub status: Status,
    /// The discharge rules used, in order.
    pub rule_ids: Vec<String>,
    /// The identities of the guarded declaration and of every declaration
    /// whose checked body or value the discharge read, sorted, without
    /// declaration.
    pub dependencies: Vec<String>,
    /// The canonical VIBON text of the refuting values, or `null`.
    pub counterexample: Option<String>,
}

/// The `check` payload.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckPayload {
    /// Whether the covered units are admitted: no error diagnostic.
    pub accepted: bool,
    /// Every bare guard obligation of the covered units.
    pub obligations: Vec<ObligationRecord>,
}

/// The state of an approval the checked snapshot holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ApprovalState {
    /// No voiding cause is known.
    #[serde(rename = "@current")]
    Current,
    /// At least one voiding cause is known.
    #[serde(rename = "@stale")]
    Stale,
    /// No cause is known, and the entry's claim needs a check that was not
    /// run.
    #[serde(rename = "@unchecked")]
    Unchecked,
}

/// The kind of a voiding cause, in the order the causes are listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum ApprovalCauseKind {
    /// A pinned file changed.
    #[serde(rename = "@file")]
    File,
    /// A binding changed.
    #[serde(rename = "@binding")]
    Binding,
    /// The entry's claim changed.
    #[serde(rename = "@claim")]
    Claim,
    /// The selection changed.
    #[serde(rename = "@selection")]
    Selection,
    /// The toolchain changed.
    #[serde(rename = "@toolchain")]
    Toolchain,
}

/// One voiding cause of an approval.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ApprovalCause {
    /// What changed.
    pub kind: ApprovalCauseKind,
    /// The changed file, binding, claim, selection, or toolchain.
    pub subject: String,
}

/// One record of the envelope's `approvals`: an approval document the
/// checked snapshot holds (`docs/spec/05-tooling.md`, "Versioned envelope
/// and results").
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ApprovalRecord {
    /// The approved target.
    pub target: String,
    /// The approval's identity.
    pub identity: String,
    /// Its state.
    pub state: ApprovalState,
    /// Every voiding cause independently known, in kind order; empty for a
    /// current approval.
    pub causes: Vec<ApprovalCause>,
}

/// The payload, keyed by the command, each published by its own schema
/// under `schemas/v2/payloads/`. The `help`, `fmt`, `check`, `test`, `run`,
/// `build`, `query`, `eval`, `edit`, `approve`, `lint`, and `reference`
/// payloads carry their fields; the others are the empty object until their
/// commands are supported.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Payload {
    /// The closed empty object.
    Empty {},
    /// The payload of a successful `help`.
    Help(HelpPayload),
    /// The payload of `fmt` once its path was admitted.
    Fmt(FmtPayload),
    /// The payload of `check` once the workspace was checked.
    Check(CheckPayload),
    /// The payload of `test` once its selector was admitted.
    Test(TestPayload),
    /// The payload of `run` once its target was selected.
    Run(Box<RunPayload>),
    /// The payload of `build` once its target was selected.
    Build(Box<BuildPayload>),
    /// The payload of `query`.
    Query(Box<QueryPayload>),
    /// The payload of `eval`.
    Eval(Box<EvalPayload>),
    /// The payload of `project add`, `project remove`, and every `edit`.
    Edit(Box<EditPayload>),
    /// The payload of `approve`.
    Approve(Box<ApprovePayload>),
    /// The payload of `lint`.
    Lint(Box<LintPayload>),
    /// The payload of `reference`.
    Reference(Box<ReferencePayload>),
}

impl Payload {
    /// The exhausted form of this payload, which the envelope carries when
    /// the output would exceed its bound (`docs/spec/05-tooling.md`,
    /// "Versioned envelope and results"; Q28): every list empty, every
    /// string from the program or the source empty or `null` as its field
    /// admits, the fields that state what was committed kept, and so are the
    /// `test` payload's counts, which are neither lists nor strings. Nothing
    /// in it grows with the input but the fields its schema requires to name
    /// the command's subject: `fmt`'s `path`, `run`'s `target`, and
    /// `approve`'s `target` and `path`. The exhausted `build` payload names
    /// no target and no triple, and states no output. The help
    /// payload belongs to a successful help only, so its exhausted form is
    /// the empty payload.
    #[must_use]
    pub fn exhausted(&self) -> Self {
        match self {
            Self::Empty {} | Self::Help(_) => Self::Empty {},
            Self::Fmt(fmt) => Self::Fmt(FmtPayload {
                path: fmt.path.clone(),
                changed: fmt.changed,
                written: fmt.written,
                durable: fmt.durable,
                text: None,
                voids: Vec::new(),
                complete: fmt.complete,
            }),
            Self::Check(_) => Self::Check(CheckPayload {
                accepted: false,
                obligations: Vec::new(),
            }),
            // A count is neither a list nor a string: the counts are kept.
            Self::Test(test) => Self::Test(TestPayload {
                selected: test.selected,
                passed: test.passed,
                failed: test.failed,
                tests: Vec::new(),
                approvals: Vec::new(),
            }),
            Self::Run(run) => Self::Run(Box::new(RunPayload {
                target: run.target.clone(),
                program_result: None,
                application_code: None,
                stdout: String::new(),
                stderr: String::new(),
                audit_trace: Vec::new(),
                drivers: Vec::new(),
                policies: std::collections::BTreeMap::new(),
                startup: StartupRecordDocument {
                    status: StartupStatus::NotStarted,
                    bindings: Vec::new(),
                    audit_trace: Vec::new(),
                    failure: None,
                },
                trap: None,
            })),
            Self::Build(build) => Self::Build(Box::new(build.exhausted())),
            Self::Query(query) => Self::Query(Box::new(query.exhausted())),
            Self::Eval(eval) => Self::Eval(Box::new(eval.exhausted())),
            Self::Edit(edit) => Self::Edit(Box::new(edit.exhausted())),
            Self::Approve(approve) => Self::Approve(Box::new(approve.exhausted())),
            Self::Lint(lint) => Self::Lint(Box::new(lint.exhausted())),
            Self::Reference(reference) => {
                Self::Reference(Box::new(reference.exhausted()))
            }
        }
    }
}

/// The closed object every structured response is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Envelope {
    /// Major version of this contract.
    pub schema_version: u32,
    /// The toolchain version.
    pub tool_version: String,
    /// The recognized command line, or the empty string.
    pub command: String,
    /// The workspace revision, `null` when no snapshot was taken.
    pub workspace_revision: Option<String>,
    /// The observation requested.
    pub status: Status,
    /// The command result.
    pub result: CommandOutcome,
    /// The diagnostics, once each.
    pub diagnostics: Vec<DiagnosticDocument>,
    /// The limit profile and the limits reached.
    pub limits: Limits,
    /// Every approval document the checked snapshot holds, with its state.
    pub approvals: Vec<ApprovalRecord>,
    /// The payload keyed by the command.
    pub payload: Payload,
}

impl Envelope {
    /// An envelope of this schema version, with no snapshot, no diagnostic,
    /// and the empty payload.
    #[must_use]
    pub fn new(
        tool_version: impl Into<String>,
        command: impl Into<String>,
        status: Status,
        result: CommandOutcome,
        limits: Limits,
    ) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            tool_version: tool_version.into(),
            command: command.into(),
            workspace_revision: None,
            status,
            result,
            diagnostics: Vec::new(),
            limits,
            approvals: Vec::new(),
            payload: Payload::Empty {},
        }
    }

    /// The exhausted envelope of this one, which loses no limit and no
    /// result: status `unknown`; every limit this envelope reached, in its
    /// order, then `limit`; the diagnostics of the limits it reached (each
    /// `@tool.limitExceeded`, or `@runtime.memoryExhausted` for the memory
    /// limit), then `diagnostic` (one `@tool.limitExceeded` with no
    /// location); the greater, in the order of the result table, of this
    /// envelope's result and `@command.diagnostics`, so `@command.ok` becomes
    /// `@command.diagnostics` and a greater result stays; an incomplete
    /// observation, no approval listed, and the payload's exhausted form. Its
    /// command, tool version, revision, and limit profile are this
    /// envelope's.
    #[must_use]
    pub fn exhausted(&self, limit: &str, diagnostic: DiagnosticDocument) -> Self {
        let rank = |result: CommandOutcome| {
            CommandOutcome::ALL
                .iter()
                .position(|known| *known == result)
        };
        let result = if rank(self.result) > rank(CommandOutcome::Diagnostics) {
            self.result
        } else {
            CommandOutcome::Diagnostics
        };
        let mut reached = self.limits.reached.clone();
        if !reached.iter().any(|known| known == limit) {
            reached.push(limit.to_owned());
        }
        let mut diagnostics = self
            .diagnostics
            .iter()
            .filter(|kept| {
                matches!(
                    kept.code.as_str(),
                    "@tool.limitExceeded" | "@runtime.memoryExhausted"
                )
            })
            .cloned()
            .collect::<Vec<_>>();
        diagnostics.push(diagnostic);
        Self {
            schema_version: self.schema_version,
            tool_version: self.tool_version.clone(),
            command: self.command.clone(),
            workspace_revision: self.workspace_revision.clone(),
            status: Status::Unknown,
            result,
            diagnostics,
            limits: Limits {
                profile: self.limits.profile.clone(),
                reached,
                complete: false,
            },
            approvals: Vec::new(),
            payload: self.payload.exhausted(),
        }
    }

    /// The envelope as a JSON value, validated against its schema.
    ///
    /// # Errors
    ///
    /// Fails when the document does not validate, or cannot be built.
    pub fn to_validated_value(&self) -> Result<serde_json::Value, SchemaViolation> {
        let value = serde_json::to_value(self).map_err(|error| {
            SchemaViolation::new("command-result", vec![error.to_string()])
        })?;
        validate_command_result(&value)?;
        Ok(value)
    }

    /// The envelope as one line of compact JSON, validated against its
    /// schema before it is returned.
    ///
    /// # Errors
    ///
    /// Fails when the document does not validate, or cannot be built.
    pub fn to_validated_json(&self) -> Result<String, SchemaViolation> {
        self.to_validated_value()?;
        serde_json::to_string(self).map_err(|error| {
            SchemaViolation::new("command-result", vec![error.to_string()])
        })
    }
}
