//! The `edit` operation under `toolingV2`.
//!
//! `docs/spec/07-diagnostics-and-conformance.md`, "Case operations and
//! inputs": an `edit` case names a captured tree and `operations`, one file
//! holding the VIBON operation list, and its expectation `edit` is the VIBON
//! projection of the `edit` payload, previewed, compared as decoded values
//! (`docs/roadmap/v0.0.2/m3/spec-questions.md`, Q30). The handler decodes
//! the list ([`decode_operations`]), captures the tree as a project root, and
//! plans every operation through the operation table of
//! `vibra_workspace::edit` ([`answer`]), so it serves every operation kind and
//! no later step edits it. The payload's JSON is written here, field for
//! field as the command line writes it, and projected ([`to_vibon`]).
//!
//! A plan with no resulting error is accepted; one with a resulting error,
//! or refused as a unit, is refuted with the plan; a syntax rejection and an
//! ambiguous subject are refuted with their diagnostics and `plan: null`; an
//! ill-formed list or operation is refuted with no payload, as invalid input.

use std::collections::BTreeMap;

use vibra_diagnostics::{ByteSpan, Diagnostic, LineIndex};
use vibra_workspace::edit::operations::decode_operations;
use vibra_workspace::edit::plan::{EditPlan, Operation, PostconditionKind};
use vibra_workspace::edit::{Planned, Proposal, plan};
use vibra_workspace::query::subject::Json;
use vibra_workspace::{Discovery, RevisionKind, SourceSnapshot, WorkspaceCapture};

use crate::corpus::Case;
use crate::manifest::Verdict;
use crate::profile::{
    CaseObservation, ConformanceOperation, HandlerError, ProfileHandler,
};
use crate::projection::to_vibon;

/// The `edit` handler: decodes the case's operation list and plans it
/// against the case's tree.
#[derive(Clone, Copy, Debug, Default)]
pub struct EditHandler;

impl ProfileHandler for EditHandler {
    fn can_run(&self, case: &Case) -> bool {
        case.manifest().operation == ConformanceOperation::Edit
    }

    fn run(&self, case: &Case) -> Result<CaseObservation, HandlerError> {
        let file = case
            .manifest()
            .inputs
            .operations
            .as_deref()
            .ok_or_else(|| HandlerError::new("an edit case declares its operations"))?;
        let text = case.read_file(file)?;
        let Ok(operations) = decode_operations(&text) else {
            // An ill-formed list is invalid input, as on the command line.
            return Ok(CaseObservation::new(Verdict::Refuted));
        };
        let directory = case.tree()?;
        let capture = WorkspaceCapture::capture(&directory, Discovery::Exact);
        answer(&capture, &operations)
    }
}

/// The handler's answer for `operations` planned against `capture` through
/// the operation table.
///
/// # Errors
///
/// An operation whose planner is outside this release is the unavailable
/// answer with its diagnostic's message; a payload that does not project is
/// a handler failure.
pub fn answer(
    capture: &WorkspaceCapture,
    operations: &[Operation],
) -> Result<CaseObservation, HandlerError> {
    let refuted = |diagnostics: Vec<Diagnostic>, payload: Option<Json>| {
        let mut observation = CaseObservation::new(Verdict::Refuted);
        observation.diagnostics = diagnostics;
        observation.edit = payload.map(|payload| project(&payload)).transpose()?;
        Ok(observation)
    };
    match plan(capture, operations) {
        None | Some(Planned::InvalidInput(_)) => refuted(Vec::new(), None),
        Some(Planned::Unavailable(diagnostic)) => {
            Err(HandlerError::unavailable(diagnostic.message().to_owned()))
        }
        Some(Planned::Ambiguous(diagnostic) | Planned::Stale(diagnostic)) => {
            refuted(vec![diagnostic], Some(payload(None)))
        }
        Some(Planned::Syntax(diagnostics, _)) => {
            refuted(diagnostics, Some(payload(None)))
        }
        Some(Planned::Invalid(proposal, refusal)) => refuted(
            vec![refusal],
            Some(payload(Some((
                plan_json(capture, &proposal),
                &proposal.plan,
            )))),
        ),
        Some(Planned::Plan(proposal)) => {
            let payload =
                payload(Some((plan_json(capture, &proposal), &proposal.plan)));
            if proposal
                .plan
                .resulting_diagnostics
                .iter()
                .any(Diagnostic::is_error)
            {
                return refuted(Vec::new(), Some(payload));
            }
            let mut observation = CaseObservation::new(Verdict::Accepted);
            observation.edit = Some(project(&payload)?);
            Ok(observation)
        }
    }
}

/// The VIBON projection of a payload's JSON.
fn project(payload: &Json) -> Result<String, HandlerError> {
    to_vibon(&payload.to_string()).map_err(|error| HandlerError::new(error.to_string()))
}

/// An object of `fields` in written order.
fn object(fields: Vec<(&str, Json)>) -> Json {
    Json::Object(
        fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

/// The preview's `edit` payload `{plan, applied, resultingRevision}`:
/// `applied` true exactly when every document of the plan is written, so
/// in a preview only for a plan with no document, whose resulting revision
/// is the snapshot's; `false` and `null` otherwise.
fn payload(plan: Option<(Json, &EditPlan)>) -> Json {
    let (plan, applied, revision) = match plan {
        Some((json, plan)) if plan.applied() => (
            json,
            true,
            plan.workspace_revision
                .clone()
                .map_or(Json::Null, Json::String),
        ),
        Some((json, _)) => (json, false, Json::Null),
        None => (Json::Null, false, Json::Null),
    };
    object(vec![
        ("plan", plan),
        ("applied", Json::Bool(applied)),
        ("resultingRevision", revision),
    ])
}

/// The text of every document of `capture`, by source identity: its
/// project file, its modules, every document a failed walk decoded, and
/// every other input a span may name.
fn captured_texts(capture: &WorkspaceCapture) -> BTreeMap<String, String> {
    let mut texts = BTreeMap::new();
    let lossy = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    if let Some(project) = capture.project() {
        texts.insert(
            project.project().source_id().to_owned(),
            lossy(project.bytes()),
        );
    }
    for module in capture
        .snapshot()
        .into_iter()
        .flat_map(SourceSnapshot::modules)
    {
        texts.insert(module.source_id().to_owned(), lossy(module.bytes()));
    }
    for (source_id, bytes) in capture.documents() {
        texts
            .entry(source_id.clone())
            .or_insert_with(|| lossy(bytes));
    }
    for record in capture
        .snapshot()
        .into_iter()
        .flat_map(SourceSnapshot::revision_records)
        .filter(|record| record.kind() != RevisionKind::Toolchain)
    {
        texts
            .entry(record.source_id().to_owned())
            .or_insert_with(|| lossy(record.bytes()));
    }
    texts
}

/// The `SpanDocument` of `span` of the source `source_id` whose text is
/// `text`.
fn span_json(source_id: Option<&str>, span: ByteSpan, text: &str) -> Json {
    let index = LineIndex::new(text);
    let position = |offset: usize| {
        let position = index.position(offset);
        object(vec![
            ("line", Json::count(position.line)),
            ("column", Json::count(position.column)),
        ])
    };
    object(vec![
        ("sourceId", Json::optional(source_id)),
        ("start", Json::count(span.start())),
        ("end", Json::count(span.end())),
        ("startPosition", position(span.start())),
        ("endPosition", position(span.end())),
    ])
}

/// The `DiagnosticDocument` of a resulting diagnostic, each span rendered
/// against the text of its source after the plan.
fn diagnostic_json(diagnostic: &Diagnostic, texts: &BTreeMap<String, String>) -> Json {
    let text = |source_id: Option<&str>| {
        source_id
            .and_then(|source_id| texts.get(source_id))
            .map_or("", String::as_str)
    };
    let related = diagnostic
        .related()
        .iter()
        .map(|related| {
            let source_id = related.source_id.as_deref().or(diagnostic.source_id());
            object(vec![
                (
                    "span",
                    span_json(
                        related.source_id.as_deref(),
                        related.span,
                        text(source_id),
                    ),
                ),
                ("message", Json::string(&related.message)),
            ])
        })
        .collect();
    let fixes = diagnostic
        .fixes()
        .iter()
        .map(|fix| {
            object(vec![
                ("description", Json::string(fix.description())),
                ("safe", Json::Bool(fix.is_safe())),
                (
                    "expectedRevision",
                    Json::string(fix.expected_revision().as_str()),
                ),
            ])
        })
        .collect();
    object(vec![
        ("schemaVersion", Json::Integer(2)),
        ("code", Json::string(diagnostic.code().as_atom())),
        ("level", Json::string(diagnostic.level().as_atom())),
        ("message", Json::string(diagnostic.message())),
        (
            "primarySpan",
            span_json(
                diagnostic.source_id(),
                diagnostic.primary_span(),
                text(diagnostic.source_id()),
            ),
        ),
        ("related", Json::Array(related)),
        (
            "notes",
            Json::Array(
                diagnostic
                    .notes()
                    .iter()
                    .map(|note| Json::string(note))
                    .collect(),
            ),
        ),
        ("fixes", Json::Array(fixes)),
    ])
}

/// The record of one operation as the caller wrote it.
fn operation_json(operation: &Operation) -> Json {
    let kind = ("kind", Json::string(operation.kind_atom()));
    match operation {
        Operation::Replace { subject, text } | Operation::Insert { subject, text } => {
            object(vec![
                kind,
                ("subject", Json::string(subject.as_str())),
                ("text", Json::string(text)),
            ])
        }
        Operation::Remove { subject } | Operation::Fix { subject } => {
            object(vec![kind, ("subject", Json::string(subject.as_str()))])
        }
        Operation::Rename { subject, name } => object(vec![
            kind,
            ("subject", Json::string(subject.as_str())),
            ("name", Json::string(name)),
        ]),
        Operation::Imports { path } | Operation::Format { path } => {
            object(vec![kind, ("path", Json::string(path))])
        }
    }
}

/// The `EditPlan` document of `proposal`: each edit's span rendered against
/// its document as captured, each resulting diagnostic against its source
/// after the plan.
fn plan_json(capture: &WorkspaceCapture, proposal: &Proposal) -> Json {
    let before = captured_texts(capture);
    let mut after = before.clone();
    for (path, bytes) in &proposal.overlay {
        match bytes {
            Some(bytes) => {
                after.insert(path.clone(), String::from_utf8_lossy(bytes).into_owned());
            }
            None => {
                after.remove(path);
            }
        }
    }
    let plan: &EditPlan = &proposal.plan;
    let documents = plan
        .documents
        .iter()
        .map(|document| {
            object(vec![
                ("path", Json::string(&document.path)),
                ("change", Json::string(document.change.as_atom())),
                (
                    "revision",
                    Json::optional(
                        document.revision.as_ref().map(|revision| revision.as_str()),
                    ),
                ),
                ("written", Json::Bool(document.written)),
                ("durable", Json::Bool(document.durable)),
            ])
        })
        .collect();
    let edits = plan
        .edits
        .iter()
        .map(|edit| {
            let text = before.get(&edit.path).map_or("", String::as_str);
            object(vec![
                ("path", Json::string(&edit.path)),
                ("span", span_json(Some(&edit.path), edit.span, text)),
                ("replacement", Json::string(&edit.replacement)),
                (
                    "syntaxIdentity",
                    object(vec![
                        ("nodeId", Json::string(&edit.syntax_identity.node_id)),
                        (
                            "syntaxKind",
                            Json::string(&edit.syntax_identity.syntax_kind),
                        ),
                    ]),
                ),
                ("fingerprint", Json::string(&edit.fingerprint)),
            ])
        })
        .collect();
    let postconditions = plan
        .postconditions
        .iter()
        .map(|postcondition| {
            let uses = if postcondition.kind == PostconditionKind::Witness {
                Json::Array(
                    postcondition
                        .uses
                        .iter()
                        .map(|change| {
                            object(vec![
                                ("site", Json::Integer(change.site)),
                                ("before", Json::optional(change.before.as_deref())),
                                ("after", Json::optional(change.after.as_deref())),
                            ])
                        })
                        .collect(),
                )
            } else {
                Json::Null
            };
            object(vec![
                ("declaration", Json::string(&postcondition.declaration)),
                ("kind", Json::string(postcondition.kind.as_atom())),
                ("subject", Json::optional(postcondition.subject.as_deref())),
                ("before", Json::optional(postcondition.before.as_deref())),
                ("after", Json::optional(postcondition.after.as_deref())),
                ("uses", uses),
            ])
        })
        .collect();
    let voids = plan
        .voids
        .iter()
        .map(|voided| {
            object(vec![
                ("target", Json::string(&voided.target)),
                ("identity", Json::string(&voided.identity)),
                (
                    "causes",
                    Json::Array(
                        voided
                            .causes
                            .iter()
                            .map(|cause| {
                                object(vec![
                                    ("kind", Json::string(cause.kind.as_atom())),
                                    ("subject", Json::string(&cause.subject)),
                                ])
                            })
                            .collect(),
                    ),
                ),
            ])
        })
        .collect();
    object(vec![
        (
            "schemaVersion",
            Json::Integer(u64::from(plan.schema_version())),
        ),
        ("toolVersion", Json::string(&plan.tool_version)),
        (
            "workspaceRevision",
            Json::optional(plan.workspace_revision.as_deref()),
        ),
        (
            "operations",
            Json::Array(plan.operations.iter().map(operation_json).collect()),
        ),
        ("documents", Json::Array(documents)),
        ("edits", Json::Array(edits)),
        (
            "resultingDiagnostics",
            Json::Array(
                plan.resulting_diagnostics
                    .iter()
                    .map(|diagnostic| diagnostic_json(diagnostic, &after))
                    .collect(),
            ),
        ),
        ("postconditions", Json::Array(postconditions)),
        ("voids", Json::Array(voids)),
        ("complete", Json::Bool(plan.complete)),
    ])
}
