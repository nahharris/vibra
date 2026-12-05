//! `vibra query SUBJECT [--include METADATA] [--expand RELATIONS]`.
//!
//! `docs/spec/05-tooling.md`, "Workspace queries" and "Command payloads";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q33, Q36, Q37, Q42. The
//! subject and the options are answered by the workspace engine's
//! [`vibra_workspace::query::query`] over one capture, and its payload is the
//! engine's one rendering of the result. A subject that is ill-formed or
//! selects nothing, and an option value outside the option table, are
//! invalid input; an ambiguous subject is `@command.diagnostics` with its
//! `@tool.invalidPlan`; a capture fault answers the capture's diagnostics
//! with no revision; a snapshot past the nesting limit answers the limit
//! alone with the captured revision. Each refusal carries the empty payload.

use std::io::Write;

use vibra_schema::{CommandOutcome, Payload, QueryPayload};
use vibra_workspace::query::{Expand, Include, QueryOptions, QueryRefusal, query};

use crate::args::Invocation;
use crate::check::capture;
use crate::refusal;
use crate::render::{Response, reach, status_for};

/// Whether this tool supports the command: the inventory reads it.
pub const SUPPORTED: bool = true;

/// The values of `--include` and `--expand`: comma-separated names of the
/// option table, each once.
///
/// # Errors
///
/// A name outside the table, a repeated one, or a value that is not UTF-8.
pub fn options(invocation: &Invocation) -> Result<QueryOptions, String> {
    let mut options = QueryOptions::default();
    for (option, value) in &invocation.options {
        let text = value
            .as_ref()
            .and_then(|value| value.to_str())
            .ok_or_else(|| format!("the value of `{option}` is not UTF-8"))?;
        for name in text.split(',') {
            match *option {
                "--include" => {
                    let include = Include::ALL
                        .into_iter()
                        .find(|include| include.as_str() == name)
                        .ok_or_else(|| {
                            format!("`{name}` is no value of `--include`")
                        })?;
                    if options.include.contains(&include) {
                        return Err(format!("`{name}` is given twice to `--include`"));
                    }
                    options.include.push(include);
                }
                "--expand" => {
                    let expand = Expand::ALL
                        .into_iter()
                        .find(|expand| expand.as_str() == name)
                        .ok_or_else(|| format!("`{name}` is no value of `--expand`"))?;
                    if options.expand.contains(&expand) {
                        return Err(format!("`{name}` is given twice to `--expand`"));
                    }
                    options.expand.push(expand);
                }
                _ => return Err(format!("`{option}` is no option of `query`")),
            }
        }
    }
    options.include.sort();
    options.expand.sort();
    Ok(options)
}

/// The response to a well-formed `query` line.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    let Some(subject) = invocation
        .operands
        .first()
        .and_then(|operand| operand.to_str())
    else {
        return refusal(format, name, &"the subject is not UTF-8");
    };
    let options = match options(invocation) {
        Ok(options) => options,
        Err(reason) => return refusal(format, name, &reason),
    };
    let capture = capture(invocation);
    let mut response = Response::captured(format, name.clone(), &capture);
    let refused = |response: &mut Response, diagnostics| {
        response.result = CommandOutcome::Diagnostics;
        response.status = status_for(CommandOutcome::Diagnostics);
        response.diagnostics = diagnostics;
    };
    match query(&capture, subject, &options) {
        Ok(result) => {
            response
                .workspace_revision
                .clone_from(&result.workspace_revision);
            // An answer from the snapshot states its approvals as `check`
            // states them on it; a code subject takes no snapshot and states
            // none.
            response.approvals = crate::render::approval_records(
                &capture
                    .snapshot()
                    .filter(|_| result.workspace_revision.is_some())
                    .map(|snapshot| {
                        vibra_workspace::check_snapshot(
                            snapshot,
                            None,
                            &vibra_workspace::approval::Expectations::default(),
                        )
                        .approvals()
                        .to_vec()
                    })
                    .unwrap_or_default(),
            );
            match serde_json::from_str::<QueryPayload>(&result.payload().to_string()) {
                Ok(payload) => response.payload = Payload::Query(Box::new(payload)),
                Err(error) => {
                    let mut trapped = Response::new(
                        format,
                        name,
                        CommandOutcome::Trap,
                        Payload::Empty {},
                    );
                    trapped.notice = Some(format!(
                        "internal error: the query payload does not decode: {error}"
                    ));
                    return trapped;
                }
            }
        }
        Err(QueryRefusal::InvalidInput(reason)) => {
            return refusal(format, name, &reason);
        }
        Err(QueryRefusal::Ambiguous(diagnostic)) => {
            refused(&mut response, vec![*diagnostic])
        }
        Err(QueryRefusal::CaptureFault(diagnostics)) => {
            response.workspace_revision = None;
            refused(&mut response, diagnostics);
            reach(&mut response, capture.limits_reached());
        }
        Err(QueryRefusal::LimitExceeded(diagnostics)) => {
            refused(&mut response, diagnostics);
            reach(&mut response, capture.limits_reached());
        }
    }
    response
}

/// The human report of a query: the subject, its kind, its identity, and
/// each member present, one per line. Its exact wording is not a contract.
pub(crate) fn write_human<W: Write>(payload: &QueryPayload, stdout: &mut W) {
    let kind = payload
        .resolved_kind
        .and_then(|kind| serde_json::to_value(kind).ok())
        .and_then(|kind| kind.as_str().map(str::to_owned))
        .unwrap_or_else(|| "none".to_owned());
    let _ = writeln!(stdout, "{} {kind}", payload.subject);
    match &payload.identity {
        Some(identity) => {
            let _ = writeln!(
                stdout,
                "  identity: {} {}",
                identity.kind, identity.canonical
            );
        }
        None => {
            let _ = writeln!(stdout, "  identity: none");
        }
    }
    for (name, value) in payload.metadata.iter().chain(&payload.expansions) {
        if name == "identity" || name == "resolvedKind" {
            continue;
        }
        let _ = writeln!(stdout, "  {name}: {value}");
    }
}
