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

/// Why [`crate::build_target`] or one of its steps produced no executable. No
/// variant leaves an executable at the output path.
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
        /// What the driver was doing.
        action: &'static str,
        /// The path it was doing it to.
        path: PathBuf,
        /// The operating system's message.
        message: String,
    },
}

impl BuildError {
    /// The diagnostic of the failure, for a build of the target named `target`
    /// for `triple`. Its message names both and the toolchain, and it has no
    /// location (`docs/spec/07-diagnostics-and-conformance.md`, "Runtime and
    /// tool failures").
    ///
    /// What the toolchain got wrong about a checked program is a defect of the
    /// toolchain, under the code of an invalid checked program, and never a
    /// refusal of the program.
    ///
    /// `None` for [`BuildError::Io`]: the registry has no code for a file of
    /// the build that could not be read or written.
    #[must_use]
    pub fn diagnostic(&self, target: &str, triple: &str) -> Option<Diagnostic> {
        let code = match self {
            Self::Unsupported { .. } | Self::Emit(EmitError::UnsupportedTarget(_)) => {
                DiagnosticCode::ToolUnsupportedTarget
            }
            Self::MissingLinkTool { .. } => DiagnosticCode::ToolMissingLinkTool,
            Self::LinkFailed { .. } => DiagnosticCode::ToolLinkFailed,
            Self::Lower(
                LowerError::NotLowered(_)
                | LowerError::UnsupportedIntrinsic(_)
                | LowerError::UnsupportedHost(_),
            )
            | Self::Emit(
                EmitError::Unsupported(_) | EmitError::UnsupportedIntrinsic(_),
            ) => DiagnosticCode::ToolUnavailable,
            Self::Emit(EmitError::TooLarge(_)) => DiagnosticCode::ToolLimitExceeded,
            Self::Verify(error) if error.kind == VerifyErrorKind::FrameTooLarge => {
                DiagnosticCode::ToolLimitExceeded
            }
            Self::Lower(LowerError::LeafCount { .. } | LowerError::Malformed(_))
            | Self::Verify(_)
            | Self::LaunchRecord(_)
            | Self::Symbols { .. }
            | Self::Emit(EmitError::Backend(_) | EmitError::Contract(_)) => {
                DiagnosticCode::RuntimeInvalidCheckedProgram
            }
            Self::Io { .. } => return None,
        };
        let profile = if code == DiagnosticCode::ToolUnavailable {
            format!("outside the profile `{PROFILE}`: ")
        } else {
            String::new()
        };
        let record = embedded_toolchain_record();
        let toolchain = record.as_ref().map_or_else(
            || "a toolchain whose record does not decode".into(),
            |record| String::from_utf8_lossy(record.bytes()),
        );
        Some(Diagnostic::new(
            code,
            ByteSpan::empty_at(0),
            format!(
                "cannot build `{target}` for `{triple}`: {profile}{self}\ntoolchain: {toolchain}"
            ),
        ))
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
                action,
                path,
                message,
            } => write!(formatter, "cannot {action} `{}`: {message}", path.display()),
        }
    }
}

impl std::error::Error for BuildError {}
