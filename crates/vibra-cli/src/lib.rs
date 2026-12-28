//! The `vibra` command line: the argument grammar of the whole command
//! surface, `help`, `fmt`, `check`, `test`, `run`, `build`, the support inventory,
//! invalid input, and the unavailable outcome of every command no step has
//! landed yet. Every command with a module of its own states its support in
//! the module's `SUPPORTED`, which the inventory reads.
//!
//! `docs/spec/05-tooling.md`, "Command surface" and "Versioned envelope and
//! results", are the normative definitions. [`run()`] receives the arguments,
//! working directory and two writers from `main.rs`. Only `build` asks the
//! native driver to inspect the installed toolchain and publish a generation.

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

pub mod approve;
pub mod args;
pub mod build;
pub mod check;
pub mod edit;
pub mod eval;
pub mod fmt;
pub mod help;
pub mod inventory;
pub mod lint;
pub mod query;
pub mod reference;
pub mod render;
pub mod run;
pub mod test;

use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_schema::{CommandOutcome, HelpPayload, Payload};
use vibra_workspace::COMMAND_STACK;

pub use args::OutputFormat;
use args::{Invocation, Rejection, parse};
use render::{Response, emit};

/// The process exit code of a command result.
///
/// `docs/spec/05-tooling.md`, "Versioned envelope and results": 0, 1, 1, 2,
/// 3, 4, 5, 6 for the eight results in the order of the result table.
#[must_use]
pub const fn exit_code(result: CommandOutcome) -> i32 {
    match result {
        CommandOutcome::Ok => 0,
        CommandOutcome::Diagnostics | CommandOutcome::TestFailed => 1,
        CommandOutcome::InvalidInput => 2,
        CommandOutcome::OperationalFailure => 3,
        CommandOutcome::Unavailable => 4,
        CommandOutcome::Trap => 5,
        CommandOutcome::ProgramFailed => 6,
    }
}

/// Runs one command line and returns the process exit code.
///
/// `arguments` excludes the program name. `current_directory` is the
/// workspace when no `--workspace` is given. In JSON format exactly one
/// envelope is written to `stdout`, followed by one newline; logs go to
/// `stderr`.
pub fn run<W: Write, E: Write>(
    arguments: impl IntoIterator<Item = OsString>,
    current_directory: &Path,
    mut stdout: W,
    mut stderr: E,
) -> i32 {
    let arguments = arguments.into_iter().collect::<Vec<_>>();
    let response = match parse(&arguments, current_directory) {
        Ok(invocation) => on_command_stack(&invocation),
        Err(rejection) => invalid_input(&rejection),
    };
    emit(&response, &mut stdout, &mut stderr, &|envelope| {
        envelope.to_validated_json()
    })
}

/// Runs `invocation` on a thread with [`COMMAND_STACK`] bytes of stack, the
/// size the workspace engine's stages are measured to need at the source
/// nesting limit.
///
/// A thread the platform cannot start is an operational failure; a panic
/// of the toolchain is a trap. Neither ends the process without a
/// document.
fn on_command_stack(invocation: &Invocation) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    // The bound of this thread is the bound of the command's.
    let limit = render::output_limit();
    // And so is the interval between two tries of a lock.
    let interval = vibra_workspace::edit::coordination::interval();
    let ended = std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("vibra-command".to_owned())
            .stack_size(COMMAND_STACK)
            .spawn_scoped(scope, move || {
                vibra_workspace::edit::coordination::with_interval(interval, || {
                    render::with_output_limit(limit, || {
                        vibra_workspace::with_source_cache(|| execute(invocation))
                    })
                })
            })
            .map(|handle| handle.join())
    });
    match ended {
        Ok(Ok(response)) => unheld(response),
        Ok(Err(_)) => {
            let mut response =
                Response::new(format, name, CommandOutcome::Trap, Payload::Empty {});
            response.notice = Some("internal error: the command panicked".to_owned());
            response
        }
        Err(error) => {
            let mut response = Response::new(
                format,
                name,
                CommandOutcome::OperationalFailure,
                Payload::Empty {},
            );
            response.notice =
                Some(format!("the command's thread cannot be started: {error}"));
            response
        }
    }
}

/// `response`, or, for a command that could not take its hold, the one
/// answer of a refused hold (`docs/spec/05-tooling.md`, "Coordination"): a
/// command that read nothing and met a held package is `@project.busy`,
/// `@command.operationalFailure`, status `unknown`, with no revision, no
/// approval, and the empty payload, whatever the command: it states nothing
/// of the tree. Everything a command decides from its arguments alone was
/// decided before its hold, so a response that reaches here holding
/// `@project.busy` decided nothing else.
fn unheld(response: Response) -> Response {
    let busy = response.workspace_revision.is_none()
        && response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code() == DiagnosticCode::ProjectBusy);
    if !busy {
        return response;
    }
    let mut refused = Response::new(
        response.format,
        response.command,
        CommandOutcome::OperationalFailure,
        Payload::Empty {},
    );
    refused.diagnostics = response.diagnostics;
    refused.log = response.log;
    refused
}

/// The response to a well-formed command line.
fn execute(invocation: &Invocation) -> Response {
    dispatch(invocation, build::run)
}

fn dispatch(
    invocation: &Invocation,
    native: impl FnOnce(&Invocation) -> Response,
) -> Response {
    let line = invocation.line;
    let format = invocation.globals.format;
    match line.words {
        ["help"] => Response::new(
            format,
            line.name(),
            CommandOutcome::Ok,
            Payload::Help(HelpPayload {
                usage: help::usage(),
                capabilities: inventory::capabilities(),
            }),
        ),
        ["fmt"] => fmt::run(invocation),
        ["check"] => check::run(invocation),
        ["test"] => test::run(invocation),
        ["run"] => run::run(invocation),
        ["build"] => native(invocation),
        ["lint"] => lint::run(invocation),
        ["approve"] => approve::run(invocation),
        ["eval"] => eval::run(invocation),
        ["query"] => query::run(invocation),
        ["reference"] => reference::run(invocation),
        ["edit", "replace"] => edit::replace::run(invocation),
        ["edit", "insert"] => edit::insert::run(invocation),
        ["edit", "remove"] => edit::remove::run(invocation),
        ["edit", "plan"] => edit::plan::run(invocation),
        ["edit", "rename"] => edit::rename::run(invocation),
        ["edit", "imports"] => edit::imports::run(invocation),
        ["edit", "fix"] => edit::fix::run(invocation),
        _ => unavailable(format, line.name()),
    }
}

/// The response to a known command this tool does not support: one
/// `@tool.unavailable` with no location, whatever the line's operands hold.
pub(crate) fn unavailable(format: OutputFormat, name: String) -> Response {
    let diagnostic = Diagnostic::new(
        DiagnosticCode::ToolUnavailable,
        ByteSpan::empty_at(0),
        format!("`{name}` is not available in this release"),
    )
    .with_note(format!("the command `{name}` is known but not supported"));
    let mut response =
        Response::new(format, name, CommandOutcome::Unavailable, Payload::Empty {});
    response.diagnostics.push(diagnostic);
    response
}

/// The response to a command line that is invalid input: no diagnostics, the
/// recognized command name or an empty one, and the empty payload.
fn invalid_input(rejection: &Rejection) -> Response {
    refusal(
        rejection.format,
        rejection.command.clone(),
        &rejection.reason,
    )
}

/// Invalid input for `command`: no snapshot, no diagnostics, the empty
/// payload, and one line for a person.
pub(crate) fn refusal(
    format: OutputFormat,
    command: impl Into<String>,
    reason: &dyn std::fmt::Display,
) -> Response {
    let mut response = Response::new(
        format,
        command,
        CommandOutcome::InvalidInput,
        Payload::Empty {},
    );
    response.notice = Some(format!(
        "invalid input: {reason}; run `vibra help` for the usage"
    ));
    response
}
