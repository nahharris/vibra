//! Public system builds. Selection and checking use the launcher's
//! preparation, without running startup, acquiring grants or calling entry.

use std::path::{Path, PathBuf};

use vibra_build::{BuildError, StagedPair, native_target};
use vibra_diagnostics::DiagnosticCode;
use vibra_schema::{BuildPayload, CommandOutcome, Payload, Status};
use vibra_workspace::SourceSnapshot;
use vibra_workspace::run::{CommandResult, PreparedTarget, prepare_observing};

use crate::args::Invocation;
use crate::render::{self, Response, approval_records, reach, status_for};
use crate::{check, refusal};

#[cfg(test)]
mod dispatch;
#[cfg(test)]
mod driver;

/// Report this command in the support inventory.
pub const SUPPORTED: bool = true;

type Budget<'a> = dyn FnMut(&StagedPair, &Path) -> Result<(), BuildError> + 'a;

/// Produce a complete response to a well-formed build invocation.
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    run_with(invocation, |snapshot, prepared, triple, budget| {
        vibra_build::publish_target(snapshot, prepared, triple, budget)
    })
}

fn platform(invocation: &Invocation) -> Option<&str> {
    for (option, value) in &invocation.options {
        if *option == "--target" {
            return value.as_ref()?.to_str().filter(|name| !name.is_empty());
        }
    }
    Some(native_target().map_or("unsupported-host", |host| host.triple()))
}

fn run_with(
    invocation: &Invocation,
    service: impl FnOnce(
        &SourceSnapshot,
        &PreparedTarget,
        &str,
        &mut Budget<'_>,
    ) -> Result<PathBuf, BuildError>,
) -> Response {
    let format = invocation.globals.format;
    let target = match check::target_operand(invocation) {
        Ok(target) => target,
        Err(response) => return *response,
    };
    let Some(triple) = platform(invocation) else {
        return refusal(
            format,
            invocation.line.name(),
            &"expected a nonempty platform triple",
        );
    };
    let capture = check::capture(invocation);
    let mut response = Response::captured(format, invocation.line.name(), &capture);
    let Some(snapshot) = capture.snapshot() else {
        response.workspace_revision = None;
        response.diagnostics = check::capture_faults(invocation, &capture);
        response.result = CommandOutcome::Diagnostics;
        response.status = Status::Refuted;
        reach(&mut response, capture.limits_reached());
        return response;
    };

    let result = prepare_observing(
        snapshot,
        target.as_deref(),
        &invocation.expectations(),
        |checked| {
            response.approvals = approval_records(checked.approvals());
            response.diagnostics = checked.diagnostics().to_vec();
            if checked.has_errors() {
                let obligations = checked
                    .check()
                    .map(|facts| check::records(facts.obligations(), &response.sources))
                    .unwrap_or_default();
                response.status = check::outcome(
                    checked.diagnostics(),
                    &obligations,
                    !checked.limits_reached().is_empty(),
                )
                .1;
            }
        },
    );
    let prepared = match result {
        Ok(prepared) => prepared,
        Err(outcome) => {
            let Some(selected) = outcome.target else {
                return refusal(
                    format,
                    invocation.line.name(),
                    &"expected one local binary target",
                );
            };
            response.payload = failed(&selected, triple);
            response.diagnostics = outcome.diagnostics;
            response.result = if outcome.result == CommandResult::Trap {
                CommandOutcome::Trap
            } else {
                CommandOutcome::Diagnostics
            };
            if response.status == Status::Passed
                || response.status == Status::Unsupported
            {
                response.status = status_for(response.result);
            }
            reach(&mut response, outcome.limits_reached);
            return response;
        }
    };
    drive(response, snapshot, &prepared, triple, |budget| {
        service(snapshot, &prepared, triple, budget)
    })
}

fn drive(
    mut response: Response,
    snapshot: &SourceSnapshot,
    prepared: &PreparedTarget,
    triple: &str,
    service: impl FnOnce(&mut Budget<'_>) -> Result<PathBuf, BuildError>,
) -> Response {
    let target = prepared.plan().target.as_str();
    response.payload = failed(target, triple);
    let mut candidate = None;
    let result = service(&mut |pair, path| {
        let relative = path
            .strip_prefix(snapshot.project().root())
            .ok()
            .and_then(Path::to_str)
            .ok_or_else(|| BuildError::Mismatch("invalid generation path".into()))?;
        let payload = BuildPayload {
            target: target.to_owned(),
            triple: triple.to_owned(),
            executable: Some(relative.replace('\\', "/")),
            manifest: Some(pair.canonical.clone()),
            semantic_identity: Some(pair.semantic_identity.clone()),
            artifact_identity: Some(pair.artifact_identity.clone()),
        };
        match budget(&mut response, payload, target, triple) {
            Ok(true) => {
                candidate = Some(path.to_owned());
                Ok(())
            }
            Ok(false) => {
                // No successful payload may escape the command on a
                // rejected budget, even to an in-process caller.
                response.result = CommandOutcome::Diagnostics;
                response.payload = Payload::Build(Box::default());
                reach(&mut response, vec![render::OUTPUT_LIMIT_NAME.to_owned()]);
                response.exhausted = true;
                Err(BuildError::Mismatch("response exceeds outputBytes".into()))
            }
            Err(message) => {
                response = fallback(&response, message);
                Err(BuildError::Mismatch("invalid command response".into()))
            }
        }
    });
    if response.exhausted || response.result == CommandOutcome::Trap {
        return response;
    }
    match result {
        Ok(path) if Some(&path) == candidate.as_ref() => response,
        Ok(_) => fallback(&response, "unbudgeted publication".to_owned()),
        Err(error) => {
            response.payload = failed(target, triple);
            let error = if candidate.is_some() {
                response.limits.complete = false;
                publication_error(
                    target,
                    triple,
                    matches!(error, BuildError::Mismatch(_)),
                )
            } else {
                error
            };
            let diagnostic = error.diagnostic(target, triple);
            response.result = match diagnostic.code() {
                DiagnosticCode::RuntimeInvalidCheckedProgram => CommandOutcome::Trap,
                DiagnosticCode::ToolLimitExceeded => {
                    reach(&mut response, vec!["nativeBuildSize".to_owned()]);
                    CommandOutcome::Diagnostics
                }
                DiagnosticCode::ToolUnavailable => CommandOutcome::Diagnostics,
                _ => CommandOutcome::OperationalFailure,
            };
            response.status = if response.limits.complete {
                status_for(response.result)
            } else {
                Status::Unknown
            };
            response.diagnostics.push(diagnostic);
            response
        }
    }
}

fn failed(target: &str, triple: &str) -> Payload {
    Payload::Build(Box::new(BuildPayload::not_built(target, triple)))
}

fn fallback(response: &Response, message: String) -> Response {
    let mut trapped = Response::new(
        response.format,
        response.command.clone(),
        CommandOutcome::Trap,
        Payload::Empty {},
    );
    trapped
        .workspace_revision
        .clone_from(&response.workspace_revision);
    trapped.notice = Some(message);
    trapped
}

// Keep the two post-budget diagnostics finite and independent of machine
// paths. The writer can report a file error or an unverifiable pair.
fn publication_error(target: &str, triple: &str, mismatch: bool) -> BuildError {
    if mismatch {
        BuildError::Mismatch("published generation did not verify".to_owned())
    } else {
        BuildError::Io {
            target: target.to_owned(),
            triple: triple.to_owned(),
            action: "publish the generation",
            path: PathBuf::from(".vibra-build"),
            message: "could not complete publication".to_owned(),
        }
    }
}

fn valid_size(response: &Response) -> Result<bool, String> {
    let envelope = render::envelope(response)?;
    if !render::fits(&envelope) {
        return Ok(false);
    }
    envelope
        .to_validated_value()
        .map_err(|error| error.to_string())?;
    Ok(true)
}

fn budget(
    response: &mut Response,
    payload: BuildPayload,
    target: &str,
    triple: &str,
) -> Result<bool, String> {
    response.result = CommandOutcome::OperationalFailure;
    response.status = Status::Unknown;
    response.limits.complete = false;
    let mut fits = true;
    for mismatch in [true, false] {
        let error = publication_error(target, triple, mismatch);
        response.diagnostics.push(error.diagnostic(target, triple));
        fits &= valid_size(response)?;
        response.diagnostics.pop();
    }
    response.result = CommandOutcome::Ok;
    response.status = Status::Passed;
    response.limits.complete = true;
    response.payload = Payload::Build(Box::new(payload));
    Ok(valid_size(response)? && fits)
}
