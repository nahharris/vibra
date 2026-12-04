//! `vibra edit plan OPERATIONS [--write]`, the preview every written edit
//! shares, and the bridge from the engine's plan to its JSON document.
//!
//! `docs/spec/05-tooling.md`, "Transactional edit plans", "Command surface",
//! and "Command payloads"; `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q1,
//! Q18, Q42, Q45, Q49, Q50. `OPERATIONS` is one canonical VIBON list of
//! operation records; each single-operation command is the one-element plan,
//! so every line is planned by [`vibra_workspace::edit::plan()`] over one
//! capture. A preview answers the `edit` payload `{plan, applied,
//! resultingRevision}`, `applied` true exactly when every document of the
//! plan is written, so `false` and `null` for a plan with a document, and
//! `true` with the snapshot's revision for one with none: a plan with no
//! resulting error is
//! `@command.ok`, one with a resulting error, or refused as a unit with
//! `@tool.invalidPlan`, is `@command.diagnostics` with the plan; a syntax
//! rejection of a text and an ambiguous subject are `@command.diagnostics`
//! with `plan: null`; an ill-formed operand or subject is invalid input.
//! With `--write` the line is planned under the writer's hold and committed
//! by [`super::write`], whose result shares this preview's rendering.

use std::collections::BTreeMap;
use std::io::Write;

use vibra_diagnostics::{Diagnostic, LineIndex};
use vibra_schema::{
    ApprovalCause, ApprovalCauseKind, ChangeDocument, CommandOutcome,
    DiagnosticDocument, EditDocument, EditPayload, EditPlanDocument, OperationDocument,
    Payload, PlanDocumentRecord, PostconditionDocument, PostconditionKindDocument,
    SpanDocument, SyntaxIdentityDocument, UseDocument, VoidedRecord,
};
use vibra_workspace::approval::CauseKind;
use vibra_workspace::edit::operations::{
    decode_operations_operand, decode_text, text_source,
};
use vibra_workspace::edit::plan::{
    AtomText, Change, EditPlan, Operation, PostconditionKind,
};
use vibra_workspace::edit::{Planned, Proposal};

use vibra_workspace::edit::coordination::{Mode, ROUNDS, Released};
use vibra_workspace::{Discovery, WorkspaceCapture};

use crate::args::Invocation;
use crate::refusal;
use crate::render::{Response, status_for};

/// Whether this tool supports the command: the inventory reads it.
pub const SUPPORTED: bool = true;

/// The source identity the command line gives the text of a
/// single-operation command (Q1): its operand `TEXT`.
pub const TEXT_SOURCE: &str = "<text>";

/// The response to a well-formed `edit plan` line.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    let operations = operand(invocation, 0).and_then(decode_operations_operand);
    match operations {
        Ok(operations) if super::write::requested(invocation) => {
            super::write::run(invocation, &operations, false)
        }
        Ok(operations) => preview(invocation, &operations, false),
        Err(reason) => refusal(format, name, &reason),
    }
}

/// The operand at `index`, as UTF-8.
///
/// # Errors
///
/// The operand is missing or not UTF-8.
pub(crate) fn operand(invocation: &Invocation, index: usize) -> Result<&str, String> {
    invocation
        .operands
        .get(index)
        .and_then(|operand| operand.to_str())
        .ok_or_else(|| format!("operand {} is not UTF-8", index + 1))
}

/// The operand `SUBJECT` at `index`: one atom. A position is no edit subject
/// (Q1), and is invalid input like any other text that is not an atom.
///
/// # Errors
///
/// The operand is not UTF-8 or not one atom.
pub(crate) fn subject(
    invocation: &Invocation,
    index: usize,
) -> Result<AtomText, String> {
    let text = operand(invocation, index)?;
    AtomText::parse(text).ok_or_else(|| format!("the subject `{text}` is not one atom"))
}

/// The operand `TEXT` at `index`: the source text one canonical VIBON
/// string holds.
///
/// # Errors
///
/// The operand is not UTF-8 or not one canonical VIBON string.
pub(crate) fn text(invocation: &Invocation, index: usize) -> Result<String, String> {
    decode_text(operand(invocation, index)?)
}

/// The response of a single-operation line: the one-element plan, its text
/// named `<text>`.
#[must_use]
pub(crate) fn single(
    invocation: &Invocation,
    operation: Result<Operation, String>,
) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    match operation {
        Ok(operation) if super::write::requested(invocation) => {
            super::write::run(invocation, &[operation], true)
        }
        Ok(operation) => preview(invocation, &[operation], true),
        Err(reason) => refusal(format, name, &reason),
    }
}

/// The preview of `operations` against the line's capture, planned under the
/// shared hold of its packages, which the staged capture reads inside; a
/// writer that started in the interval makes it begin again (Q56).
fn preview(
    invocation: &Invocation,
    operations: &[Operation],
    single: bool,
) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    let mut tries = 0;
    let (capture, answer) = loop {
        let (capture, hold) = WorkspaceCapture::capture_holding(
            &invocation.globals.workspace,
            Discovery::Search,
            Mode::Shared,
        );
        let answer = vibra_workspace::edit::plan(&capture, operations);
        let retry = hold.is_some_and(|hold| hold.finish() == Released::Retry);
        if retry && tries < ROUNDS {
            tries += 1;
            continue;
        }
        break (capture, answer);
    };
    let Some(answer) = answer else {
        return refusal(format, name, &"the operation list is empty");
    };
    answered(invocation, &capture, answer, single)
}

/// The response of a plan's answer that wrote nothing: a preview, or a
/// write whose planner answered no writable plan.
pub(crate) fn answered(
    invocation: &Invocation,
    capture: &WorkspaceCapture,
    answer: Planned,
    single: bool,
) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    let mut response = Response::captured(format, name.clone(), capture);
    response.approvals = crate::render::approval_records(
        &capture
            .snapshot()
            .map(|snapshot| vibra_workspace::approval::state(snapshot, None))
            .unwrap_or_default(),
    );
    let refuse = |response: &mut Response, diagnostics: Vec<Diagnostic>| {
        response.result = CommandOutcome::Diagnostics;
        response.status = status_for(CommandOutcome::Diagnostics);
        response.diagnostics = diagnostics;
        response.payload = Payload::Edit(Box::default());
    };
    match answer {
        Planned::Unavailable(diagnostic) => {
            let mut unavailable = crate::unavailable(format, name);
            unavailable.diagnostics = vec![diagnostic];
            return unavailable;
        }
        Planned::InvalidInput(reason) => return refusal(format, name, &reason),
        Planned::Ambiguous(diagnostic) | Planned::Stale(diagnostic) => {
            refuse(&mut response, vec![diagnostic])
        }
        Planned::Syntax(diagnostics, texts) => {
            // A single-operation line names its text `<text>`.
            let rename = |source_id: String| {
                if single && source_id == text_source(0) {
                    TEXT_SOURCE.to_owned()
                } else {
                    source_id
                }
            };
            for (source_id, text) in texts {
                response.sources.insert(rename(source_id), text);
            }
            let diagnostics = diagnostics
                .iter()
                .map(|diagnostic| renamed(diagnostic, &rename))
                .collect();
            refuse(&mut response, diagnostics);
        }
        Planned::Plan(proposal) => {
            let failed = proposal
                .plan
                .resulting_diagnostics
                .iter()
                .any(Diagnostic::is_error);
            if failed {
                response.result = CommandOutcome::Diagnostics;
                response.status = status_for(CommandOutcome::Diagnostics);
            }
            if let Err(error) = attach(&mut response, &proposal) {
                return trapped(&response, &error);
            }
        }
        Planned::Invalid(proposal, refusal) => {
            refuse(&mut response, vec![refusal]);
            if let Err(error) = attach(&mut response, &proposal) {
                return trapped(&response, &error);
            }
        }
    }
    response
}

/// `diagnostic` with each source identity it names, primary and related,
/// passed through `rename`.
fn renamed(diagnostic: &Diagnostic, rename: &dyn Fn(String) -> String) -> Diagnostic {
    let mut copy = Diagnostic::new(
        diagnostic.code(),
        diagnostic.primary_span(),
        diagnostic.message(),
    );
    if let Some(source_id) = diagnostic.source_id() {
        copy = copy.with_source_id(rename(source_id.to_owned()));
    }
    for related in diagnostic.related() {
        copy = match &related.source_id {
            Some(source_id) => copy.with_related_source(
                rename(source_id.clone()),
                related.span,
                related.message.clone(),
            ),
            None => copy.with_related(related.span, related.message.clone()),
        };
    }
    for note in diagnostic.notes() {
        copy = copy.with_note(note.clone());
    }
    for fix in diagnostic.fixes() {
        copy = copy.with_fix(fix.clone());
    }
    copy
}

/// Puts the plan of `proposal` in the payload of `response`, with its
/// revision.
///
/// # Errors
///
/// A resulting diagnostic that cannot be rendered, a defect of the
/// toolchain.
fn attach(response: &mut Response, proposal: &Proposal) -> Result<(), String> {
    // A preview writes none, so only a plan with no document is applied, and
    // the workspace is then in the state it describes, the snapshot's.
    let resulting = if proposal.plan.applied() {
        proposal.plan.workspace_revision.clone()
    } else {
        None
    };
    attach_written(response, proposal, resulting)
}

/// Puts the plan of `proposal` in the payload of `response`, its `written`
/// and `durable` bits as the write left them, `applied` derived from them,
/// and `resulting` the revision of the tree the write produced.
///
/// # Errors
///
/// A resulting diagnostic that cannot be rendered, a defect of the
/// toolchain.
pub(crate) fn attach_written(
    response: &mut Response,
    proposal: &Proposal,
    resulting: Option<String>,
) -> Result<(), String> {
    response
        .workspace_revision
        .clone_from(&proposal.plan.workspace_revision);
    // A document only the staged capture holds, such as a module of a root
    // the plan adds, is rendered from the text that capture read.
    let after = after_texts(&response.sources, proposal);
    let plan = document(&proposal.plan, &response.sources, &after)?;
    // `applied` is true exactly when every document of the plan is written.
    response.payload = Payload::Edit(Box::new(EditPayload {
        plan: Some(plan),
        applied: proposal.plan.applied(),
        resulting_revision: resulting,
    }));
    Ok(())
}

/// The texts of the documents `proposal` names after it, over `before`: what
/// the resulting diagnostics' spans index.
pub(crate) fn after_texts(
    before: &BTreeMap<String, String>,
    proposal: &Proposal,
) -> BTreeMap<String, String> {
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
    for (path, text) in &proposal.texts {
        after.insert(path.clone(), text.clone());
    }
    after
}

/// The trap of a plan that does not render.
pub(crate) fn trapped(response: &Response, error: &str) -> Response {
    let mut trapped = Response::new(
        response.format,
        response.command.clone(),
        CommandOutcome::Trap,
        Payload::Empty {},
    );
    trapped.notice = Some(format!("internal error: the plan does not render: {error}"));
    trapped
}
/// The JSON document of `plan`: each edit's span rendered against the text
/// of its document `before`, and each resulting diagnostic against the text
/// of its source `after` the plan.
///
/// # Errors
///
/// A resulting diagnostic that cannot be rendered.
pub fn document(
    plan: &EditPlan,
    before: &BTreeMap<String, String>,
    after: &BTreeMap<String, String>,
) -> Result<EditPlanDocument, String> {
    let indexes = after
        .iter()
        .map(|(source_id, text)| (source_id.clone(), LineIndex::new(text.as_str())))
        .collect::<BTreeMap<_, _>>();
    let empty = LineIndex::new("");
    let resulting_diagnostics = plan
        .resulting_diagnostics
        .iter()
        .map(|diagnostic| {
            let index = diagnostic
                .source_id()
                .and_then(|source_id| indexes.get(source_id))
                .unwrap_or(&empty);
            DiagnosticDocument::render_with_source_indexes(diagnostic, index, &indexes)
                .map_err(|error| error.to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(EditPlanDocument {
        schema_version: plan.schema_version(),
        tool_version: plan.tool_version.clone(),
        workspace_revision: plan.workspace_revision.clone(),
        operations: plan.operations.iter().map(operation_document).collect(),
        documents: plan
            .documents
            .iter()
            .map(|document| PlanDocumentRecord {
                path: document.path.clone(),
                change: match document.change {
                    Change::Changed => ChangeDocument::Changed,
                    Change::Created => ChangeDocument::Created,
                    Change::Removed => ChangeDocument::Removed,
                },
                revision: document
                    .revision
                    .as_ref()
                    .map(|revision| revision.as_str().to_owned()),
                written: document.written,
                durable: document.durable,
            })
            .collect(),
        edits: plan
            .edits
            .iter()
            .map(|edit| {
                let text = before.get(&edit.path).map_or("", String::as_str);
                EditDocument {
                    path: edit.path.clone(),
                    span: SpanDocument::render(
                        edit.span,
                        &LineIndex::new(text),
                        Some(&edit.path),
                    ),
                    replacement: edit.replacement.clone(),
                    syntax_identity: SyntaxIdentityDocument {
                        node_id: edit.syntax_identity.node_id.clone(),
                        syntax_kind: edit.syntax_identity.syntax_kind.clone(),
                    },
                    fingerprint: edit.fingerprint.clone(),
                }
            })
            .collect(),
        resulting_diagnostics,
        postconditions: plan
            .postconditions
            .iter()
            .map(|postcondition| PostconditionDocument {
                declaration: postcondition.declaration.clone(),
                kind: postcondition_kind(postcondition.kind),
                subject: postcondition.subject.clone(),
                before: postcondition.before.clone(),
                after: postcondition.after.clone(),
                uses: (postcondition.kind == PostconditionKind::Witness).then(|| {
                    postcondition
                        .uses
                        .iter()
                        .map(|change| UseDocument {
                            site: change.site,
                            before: change.before.clone(),
                            after: change.after.clone(),
                        })
                        .collect()
                }),
            })
            .collect(),
        voids: plan
            .voids
            .iter()
            .map(|voided| VoidedRecord {
                target: voided.target.clone(),
                identity: voided.identity.clone(),
                causes: voided
                    .causes
                    .iter()
                    .map(|cause| ApprovalCause {
                        kind: match cause.kind {
                            CauseKind::File => ApprovalCauseKind::File,
                            CauseKind::Binding => ApprovalCauseKind::Binding,
                            CauseKind::Claim => ApprovalCauseKind::Claim,
                            CauseKind::Selection => ApprovalCauseKind::Selection,
                            CauseKind::Toolchain => ApprovalCauseKind::Toolchain,
                        },
                        subject: cause.subject.clone(),
                    })
                    .collect(),
            })
            .collect(),
        complete: plan.complete,
    })
}

/// The record of one operation as the caller wrote it.
fn operation_document(operation: &Operation) -> OperationDocument {
    match operation {
        Operation::Replace { subject, text } => OperationDocument::Replace {
            subject: subject.as_str().to_owned(),
            text: text.clone(),
        },
        Operation::Insert { subject, text } => OperationDocument::Insert {
            subject: subject.as_str().to_owned(),
            text: text.clone(),
        },
        Operation::Remove { subject } => OperationDocument::Remove {
            subject: subject.as_str().to_owned(),
        },
        Operation::Rename { subject, name } => OperationDocument::Rename {
            subject: subject.as_str().to_owned(),
            name: name.clone(),
        },
        Operation::Imports { path } => {
            OperationDocument::Imports { path: path.clone() }
        }
        Operation::Fix { subject } => OperationDocument::Fix {
            subject: subject.as_str().to_owned(),
        },
        Operation::Format { path } => OperationDocument::Format { path: path.clone() },
    }
}

/// The JSON kind of a postcondition.
const fn postcondition_kind(kind: PostconditionKind) -> PostconditionKindDocument {
    match kind {
        PostconditionKind::Nominal => PostconditionKindDocument::Nominal,
        PostconditionKind::Claim => PostconditionKindDocument::Claim,
        PostconditionKind::Witness => PostconditionKindDocument::Witness,
        PostconditionKind::Ceiling => PostconditionKindDocument::Ceiling,
        PostconditionKind::Effects => PostconditionKindDocument::Effects,
        PostconditionKind::Admission => PostconditionKindDocument::Admission,
        PostconditionKind::Recipe => PostconditionKindDocument::Recipe,
    }
}

/// The lines of `text`, each with its line ending.
fn lines(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

/// The text of the document `path` after the edits of `plan`: the edits
/// laid over the text before, for display alone.
fn displayed_after(plan: &EditPlanDocument, path: &str, before: &str) -> String {
    let mut after = String::new();
    let mut at = 0;
    for edit in plan.edits.iter().filter(|edit| edit.path == path) {
        after.push_str(before.get(at..edit.span.start).unwrap_or_default());
        after.push_str(&edit.replacement);
        at = edit.span.end;
    }
    after.push_str(before.get(at..).unwrap_or_default());
    after
}

/// One hunk of a unified diff of `before` and `after` with three lines of
/// context: the lines between their common first and last lines.
fn write_diff<W: Write>(
    path: &str,
    change: ChangeDocument,
    before: &str,
    after: &str,
    stdout: &mut W,
) {
    let (old, new) = (lines(before), lines(after));
    let prefix = old
        .iter()
        .zip(&new)
        .take_while(|(left, right)| left == right)
        .count();
    let suffix = old
        .get(prefix..)
        .unwrap_or_default()
        .iter()
        .rev()
        .zip(new.get(prefix..).unwrap_or_default().iter().rev())
        .take_while(|(left, right)| left == right)
        .count();
    let start = prefix.saturating_sub(3);
    let old_end = (old.len() - suffix + 3).min(old.len());
    let new_end = (new.len() - suffix + 3).min(new.len());
    let (from, to) = match change {
        ChangeDocument::Created => ("/dev/null".to_owned(), format!("b/{path}")),
        ChangeDocument::Removed => (format!("a/{path}"), "/dev/null".to_owned()),
        ChangeDocument::Changed => (format!("a/{path}"), format!("b/{path}")),
    };
    let _ = writeln!(stdout, "--- {from}\n+++ {to}");
    let _ = writeln!(
        stdout,
        "@@ -{},{} +{},{} @@",
        start + 1,
        old_end - start,
        start + 1,
        new_end - start
    );
    let mut line = |mark: char, text: &str| {
        let _ = write!(stdout, "{mark}{text}");
        if !text.ends_with('\n') {
            let _ = writeln!(stdout, "\n\\ No newline at end of file");
        }
    };
    for text in old.iter().take(prefix).skip(start) {
        line(' ', text);
    }
    for text in old.iter().take(old.len() - suffix).skip(prefix) {
        line('-', text);
    }
    for text in new.iter().take(new.len() - suffix).skip(prefix) {
        line('+', text);
    }
    for text in old.iter().take(old_end).skip(old.len() - suffix) {
        line(' ', text);
    }
}

/// The human report of an edit: each document's change as a unified diff,
/// then the resulting diagnostics, the postconditions, the voids, and
/// whether the plan is complete. Its exact wording is not a contract.
pub(crate) fn write_human<W: Write>(
    response: &Response,
    payload: &EditPayload,
    stdout: &mut W,
) {
    let Some(plan) = &payload.plan else {
        return;
    };
    for document in &plan.documents {
        if document.written {
            // The tree holds the document now: its change is the plan's, not
            // a diff against what the tree holds.
            let _ = writeln!(
                stdout,
                "written {} {}{}",
                match document.change {
                    ChangeDocument::Changed => "@changed",
                    ChangeDocument::Created => "@created",
                    ChangeDocument::Removed => "@removed",
                },
                document.path,
                if document.durable {
                    ""
                } else {
                    ", its durability not established"
                }
            );
            continue;
        }
        let before = match document.change {
            ChangeDocument::Created => "",
            _ => crate::render::source_text(response, &document.path),
        };
        let after = match document.change {
            ChangeDocument::Removed => String::new(),
            _ => displayed_after(plan, &document.path, before),
        };
        write_diff(&document.path, document.change, before, &after, stdout);
    }
    for diagnostic in &plan.resulting_diagnostics {
        let location = diagnostic.primary_span.source_id.as_ref().map(|source_id| {
            format!(
                "{source_id}:{}:{}: ",
                diagnostic.primary_span.start_position.line,
                diagnostic.primary_span.start_position.column
            )
        });
        let _ = writeln!(
            stdout,
            "resulting: {}{} {}: {}",
            location.unwrap_or_default(),
            diagnostic.level,
            diagnostic.code,
            diagnostic.message
        );
    }
    for postcondition in &plan.postconditions {
        let kind = serde_json::to_value(postcondition.kind)
            .ok()
            .and_then(|kind| kind.as_str().map(str::to_owned))
            .unwrap_or_default();
        let _ = writeln!(
            stdout,
            "postcondition: {kind} {} {} -> {}",
            postcondition.declaration,
            postcondition.before.as_deref().unwrap_or("none"),
            postcondition.after.as_deref().unwrap_or("none")
        );
    }
    for voided in &plan.voids {
        let _ = writeln!(stdout, "voids: {} {}", voided.target, voided.identity);
    }
    let written = plan
        .documents
        .iter()
        .filter(|document| document.written)
        .count();
    let state = if written == 0 {
        "not written".to_owned()
    } else if payload.applied {
        "written".to_owned()
    } else {
        format!(
            "{written} of {} documents written; this report describes the plan, not the tree",
            plan.documents.len()
        )
    };
    let durability = if plan
        .documents
        .iter()
        .any(|document| document.written && !document.durable)
    {
        "; the durability of a written entry is not established"
    } else {
        ""
    };
    let _ = writeln!(
        stdout,
        "{} operations, {} documents, {} edits{}; {state}{durability}",
        plan.operations.len(),
        plan.documents.len(),
        plan.edits.len(),
        if plan.complete { "" } else { ", incomplete" }
    );
}
