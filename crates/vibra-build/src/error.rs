//! Why a build produces no executable.

use std::fmt;
use std::path::PathBuf;

use vibra_codegen::EmitError;
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_exec::VerifyErrorKind;
use vibra_lower::LowerError;
use vibra_workspace::embedded_toolchain_record;

use crate::link::LinkCommand;

/// The conformance profile a build belongs to
/// (`docs/spec/07-diagnostics-and-conformance.md`, "Conformance profiles").
const PROFILE: &str = "nativeV1";

/// Why [`crate::build_target`] or one of its steps failed. An output may
/// remain if the operating system refused to remove it.
#[derive(Debug)]
pub enum BuildError {
    /// The generator emits nothing for the target, or the host links nothing
    /// for it: the driver discovers and runs the MSVC linker, so it builds
    /// `x86_64-pc-windows-msvc` executables on a Windows host and nothing else.
    Unsupported {
        /// The operating system of the host, as `std::env::consts::OS` names it.
        host: &'static str,
        /// The triple that was asked for.
        target: String,
    },
    /// No linker, or no library the linker needs, was found.
    MissingLinkTool {
        /// What was looked for and where, in the order the discovery rule
        /// looks, each as one line of text.
        searched: Vec<String>,
    },
    /// The linker ran and failed, or could not be started, or there is no
    /// runtime archive to give it.
    LinkFailed {
        /// The command that was run.
        command: LinkCommand,
        /// The exit code, or `None` when the process was not started, did not
        /// start, or did not exit with a code.
        status: Option<i32>,
        /// The linker's standard output and standard error, in that order, as
        /// lossy UTF-8; or the reason the process did not start.
        output: String,
    },
    /// The lowering refused the checked program.
    Lower(LowerError),
    /// The lowered program did not verify.
    Verify(vibra_exec::VerifyError),
    /// The binding plan and the entry's shape make no launch record; the text
    /// names what disagrees.
    LaunchRecord(&'static str),
    /// The checked program is no harness root; the text names why.
    Root(&'static str),
    /// A list of host symbols is not the one the checked program and its
    /// startup plan give.
    Symbols {
        /// Whose list it is.
        list: &'static str,
        /// The symbols it holds.
        found: Vec<&'static str>,
        /// The symbols it must hold.
        expected: Vec<&'static str>,
    },
    /// The code generator refused the program.
    Emit(EmitError),
    /// A file or directory of the build could not be read or written.
    Io {
        /// The project's target name.
        target: String,
        /// The requested platform.
        triple: String,
        /// What the driver was doing.
        action: &'static str,
        /// The path it was doing it to.
        path: PathBuf,
        /// The operating system's message.
        message: String,
    },
}

fn build_message(target: &str, triple: &str, detail: fmt::Arguments<'_>) -> String {
    let record = embedded_toolchain_record();
    let toolchain = record.as_ref().map_or_else(
        || "a toolchain whose record does not decode".into(),
        |record| String::from_utf8_lossy(record.bytes()),
    );
    format!("cannot build `{target}` for `{triple}`: {detail}\ntoolchain: {toolchain}")
}

impl BuildError {
    /// The diagnostic of the failure, for a build of the target named `target`
    /// for `triple`. Its message names both and the toolchain, and a refused form
    /// carries its source location (`docs/spec/07-diagnostics-and-conformance.md`, "Runtime and
    /// tool failures").
    ///
    /// What the toolchain got wrong about a checked program is a defect of the
    /// toolchain, under the code of an invalid checked program, and never a
    /// refusal of the program.
    #[must_use]
    pub fn diagnostic(&self, target: &str, triple: &str) -> Diagnostic {
        let code = match self {
            Self::Unsupported { .. } | Self::Emit(EmitError::UnsupportedTarget(_)) => {
                DiagnosticCode::ToolUnsupportedTarget
            }
            Self::MissingLinkTool { .. } => DiagnosticCode::ToolMissingLinkTool,
            Self::LinkFailed { .. } => DiagnosticCode::ToolLinkFailed,
            Self::Lower(LowerError::Refused(..))
            | Self::Emit(
                EmitError::Unsupported(_) | EmitError::UnsupportedIntrinsic(_),
            ) => DiagnosticCode::ToolUnavailable,
            Self::Emit(EmitError::TooLarge(_)) => DiagnosticCode::ToolLimitExceeded,
            Self::Verify(error) if error.kind == VerifyErrorKind::FrameTooLarge => {
                DiagnosticCode::ToolLimitExceeded
            }
            Self::Lower(
                LowerError::LeafCount { .. }
                | LowerError::LeafName { .. }
                | LowerError::Malformed(_),
            )
            | Self::Verify(_)
            | Self::LaunchRecord(_)
            | Self::Root(_)
            | Self::Symbols { .. }
            | Self::Emit(
                EmitError::UnlistedOperation(_)
                | EmitError::Backend(_)
                | EmitError::Contract(_),
            ) => DiagnosticCode::RuntimeInvalidCheckedProgram,
            Self::Io { .. } => DiagnosticCode::ToolBuildFileFailed,
        };
        let profile = if code == DiagnosticCode::ToolUnavailable {
            format!("outside the profile `{PROFILE}`: ")
        } else {
            String::new()
        };
        let origin = match self {
            Self::Lower(LowerError::Refused(_, origin)) => Some(origin),
            _ => None,
        };
        let diagnostic = Diagnostic::new(
            code,
            origin.map_or(ByteSpan::empty_at(0), vibra_ir::SourceOrigin::span),
            build_message(target, triple, format_args!("{profile}{self}")),
        );
        match origin {
            Some(origin) => diagnostic.with_source_id(origin.source_id()),
            None => diagnostic,
        }
    }
}

impl fmt::Display for BuildError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported { host, target } => write!(
                formatter,
                "cannot build for `{target}` on a `{host}` host: only \
                 x86_64-pc-windows-msvc on Windows is implemented"
            ),
            Self::MissingLinkTool { searched } => {
                write!(formatter, "no usable MSVC linker was found; searched:")?;
                for line in searched {
                    write!(formatter, "\n  {line}")?;
                }
                Ok(())
            }
            Self::LinkFailed {
                command,
                status,
                output,
            } => {
                match status {
                    Some(code) => write!(formatter, "the linker exited with {code}")?,
                    None => write!(formatter, "the linker did not complete")?,
                }
                write!(formatter, "\ncommand: {command}\n{output}")
            }
            Self::Lower(error) => write!(formatter, "lowering failed: {error}"),
            Self::Verify(error) => {
                write!(formatter, "the lowered program does not verify: {error}")
            }
            Self::LaunchRecord(what) => write!(
                formatter,
                "the binding plan and the entry's shape make no launch record: {what}"
            ),
            Self::Root(what) => {
                write!(formatter, "the program is no harness root: {what}")
            }
            Self::Symbols {
                list,
                found,
                expected,
            } => write!(
                formatter,
                "the host symbols of {list} are {found:?} and not {expected:?}"
            ),
            Self::Emit(error) => write!(formatter, "{error}"),
            Self::Io {
                target,
                triple,
                action,
                path,
                message,
            } => formatter.write_str(&build_message(
                target,
                triple,
                format_args!("cannot {action} `{}`: {message}", path.display()),
            )),
        }
    }
}

impl std::error::Error for BuildError {}
