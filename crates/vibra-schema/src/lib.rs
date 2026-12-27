//! The version 2 JSON contracts of the Vibra command line.
//!
//! `docs/spec/05-tooling.md`, "Versioned envelope and results" and "Command
//! payloads", and `docs/spec/07-diagnostics-and-conformance.md`, "Diagnostic
//! documents and spans", are the normative definitions. This crate renders
//! the language model of `vibra-diagnostics` into those documents and
//! validates every document against its embedded schema, because a producer
//! MUST validate what it emits.
//!
//! # Position in the architecture
//!
//! The crate depends only on `vibra-diagnostics` among the Vibra crates. No
//! language phase depends on it.

// Tests assert by panicking and index fixtures they just built. The library
// itself is still checked against these lints, because clippy builds the lib
// target without `cfg(test)` as well.
#![cfg_attr(
    test,
    allow(
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic,
        clippy::unwrap_used
    )
)]

mod approve_payload;
mod build_payload;
mod capability;
mod diagnostic;
mod edit_plan;
mod envelope;
mod eval_payload;
pub mod index;
mod lint_payload;
mod query_payload;
mod reference_payload;
mod run_payload;
mod test_payload;
mod validate;

pub use approve_payload::{
    ApprovePayload, CandidateApproval, CandidateState, DesignLimitDocument,
    EntityReference, PresentedBindingDocument, PreviousApproval, PreviousState,
    RecipeLimits,
};
pub use build_payload::BuildPayload;
pub use capability::CommandCapability;
pub use diagnostic::{
    DiagnosticDocument, DiagnosticRenderError, FixDocument, PositionDocument,
    RelatedSpanDocument, SpanDocument,
};
pub use edit_plan::{
    ChangeDocument, EditDocument, EditPayload, EditPlanDocument, OperationDocument,
    PlanDocumentRecord, PostconditionDocument, PostconditionKindDocument,
    SyntaxIdentityDocument, UseDocument, VoidedRecord,
};
pub use envelope::{
    ApprovalCause, ApprovalCauseKind, ApprovalRecord, ApprovalState, CheckPayload,
    CommandOutcome, Envelope, FmtPayload, HelpPayload, Limits, ObligationKind,
    ObligationRecord, Payload, Status,
};
pub use eval_payload::EvalPayload;
pub use lint_payload::LintPayload;
pub use query_payload::{QueryIdentity, QueryPayload, ResolvedKind};
pub use reference_payload::{ReferenceFormat, ReferencePayload};
pub use run_payload::{
    BindingRecordDocument, BindingStatus, DriverRecord, RunPayload,
    StartupFailureDocument, StartupRecordDocument, StartupStatus,
};
pub use test_payload::{
    AuditEvent, ObservationError, ObservationErrorCode, TestApprovalRecord,
    TestFailure, TestFailureKind, TestItem, TestPayload, TestResult, TestSelection,
    TrapRecord,
};
pub use validate::{
    SchemaViolation, validate_against, validate_command_result, validate_diagnostic,
};

/// The major version of every document this crate publishes.
pub const SCHEMA_VERSION: u32 = 2;

/// The identifier of the command result schema.
pub const COMMAND_RESULT_SCHEMA_ID: &str = "urn:vibra:schema:v2:commandResult";

/// The identifier of the diagnostic schema.
pub const DIAGNOSTIC_SCHEMA_ID: &str = "urn:vibra:schema:v2:diagnostic";

/// The published JSON Schema of [`Envelope`].
pub const COMMAND_RESULT_SCHEMA: &str =
    include_str!("../schemas/v2/command-result.json");

/// The published JSON Schema of [`DiagnosticDocument`], with its span.
pub const DIAGNOSTIC_SCHEMA: &str = include_str!("../schemas/v2/diagnostic.json");

/// The identifier of the `EditPlan` schema.
pub const EDIT_PLAN_SCHEMA_ID: &str = "urn:vibra:schema:v2:editPlan";

/// The identifier of the `approve` payload schema.
pub const APPROVE_SCHEMA_ID: &str = "urn:vibra:schema:v2:approve";

/// The identifier of the `build` payload schema.
pub const BUILD_SCHEMA_ID: &str = "urn:vibra:schema:v2:build";

/// The identifier of the `eval` payload schema.
pub const EVAL_SCHEMA_ID: &str = "urn:vibra:schema:v2:eval";

/// The identifier of the `query` payload schema.
pub const QUERY_SCHEMA_ID: &str = "urn:vibra:schema:v2:query";

/// The identifier of the `lint` payload schema.
pub const LINT_SCHEMA_ID: &str = "urn:vibra:schema:v2:lint";

/// Every schema the command result schema references, by identifier: one
/// per payload under `schemas/v2/payloads/`, and one per query member under
/// `schemas/v2/query/`, so the step that produces a payload or a member edits
/// its own file.
pub const REFERENCED_SCHEMAS: &[(&str, &str)] = &[
    (DIAGNOSTIC_SCHEMA_ID, DIAGNOSTIC_SCHEMA),
    (
        "urn:vibra:schema:v2:help",
        include_str!("../schemas/v2/payloads/help.json"),
    ),
    (
        "urn:vibra:schema:v2:fmt",
        include_str!("../schemas/v2/payloads/fmt.json"),
    ),
    (
        "urn:vibra:schema:v2:check",
        include_str!("../schemas/v2/payloads/check.json"),
    ),
    (
        "urn:vibra:schema:v2:test",
        include_str!("../schemas/v2/payloads/test.json"),
    ),
    (
        "urn:vibra:schema:v2:run",
        include_str!("../schemas/v2/payloads/run.json"),
    ),
    (
        BUILD_SCHEMA_ID,
        include_str!("../schemas/v2/payloads/build.json"),
    ),
    (
        EVAL_SCHEMA_ID,
        include_str!("../schemas/v2/payloads/eval.json"),
    ),
    (
        "urn:vibra:schema:v2:edit",
        include_str!("../schemas/v2/payloads/edit.json"),
    ),
    (
        EDIT_PLAN_SCHEMA_ID,
        include_str!("../schemas/v2/edit-plan.json"),
    ),
    (
        APPROVE_SCHEMA_ID,
        include_str!("../schemas/v2/payloads/approve.json"),
    ),
    (
        LINT_SCHEMA_ID,
        include_str!("../schemas/v2/payloads/lint.json"),
    ),
    (
        "urn:vibra:schema:v2:reference",
        include_str!("../schemas/v2/payloads/reference.json"),
    ),
    (
        QUERY_SCHEMA_ID,
        include_str!("../schemas/v2/payloads/query.json"),
    ),
    (
        "urn:vibra:schema:v2:query:compact",
        include_str!("../schemas/v2/query/compact.json"),
    ),
    (
        "urn:vibra:schema:v2:query:syntax",
        include_str!("../schemas/v2/query/syntax.json"),
    ),
    (
        "urn:vibra:schema:v2:query:context",
        include_str!("../schemas/v2/query/context.json"),
    ),
    (
        "urn:vibra:schema:v2:query:source",
        include_str!("../schemas/v2/query/source.json"),
    ),
    (
        "urn:vibra:schema:v2:query:signature",
        include_str!("../schemas/v2/query/signature.json"),
    ),
    (
        "urn:vibra:schema:v2:query:type",
        include_str!("../schemas/v2/query/type.json"),
    ),
    (
        "urn:vibra:schema:v2:query:effects",
        include_str!("../schemas/v2/query/effects.json"),
    ),
    (
        "urn:vibra:schema:v2:query:visibility",
        include_str!("../schemas/v2/query/visibility.json"),
    ),
    (
        "urn:vibra:schema:v2:query:diagnostics",
        include_str!("../schemas/v2/query/diagnostics.json"),
    ),
    (
        "urn:vibra:schema:v2:query:diagnostic",
        include_str!("../schemas/v2/query/diagnostic.json"),
    ),
    (
        "urn:vibra:schema:v2:query:index",
        include_str!("../schemas/v2/query/index.json"),
    ),
    (index::INDEX_SCHEMA_ID, index::INDEX_SCHEMA),
    (
        "urn:vibra:schema:v2:query:expansions",
        include_str!("../schemas/v2/query/expansions.json"),
    ),
    (
        "urn:vibra:schema:v2:query:effectWitnesses",
        include_str!("../schemas/v2/query/effect-witnesses.json"),
    ),
];
