//! Why a build produces no executable.

use std::fmt;
use std::path::{Path, PathBuf};

use vibra_codegen::EmitError;
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_exec::VerifyErrorKind;
use vibra_lower::LowerError;
use vibra_workspace::embedded_toolchain_record;

use crate::link::LinkCommand;

/// The conformance profile a build belongs to
/// (`docs/spec/07-diagnostics-and-conformance.md`, "Conformance profiles").
const PROFILE: &str = "nativeV1";

/// Why [`crate::build_target`] or one of its steps failed. An output remains
/// only where the operating system refused to remove it, and the error names it.
#[derive(Debug)]
pub enum BuildError {
    /// The generator emits nothing for the target, or the host links nothing
    /// for it: a host links for the target of its own [`crate::Profile`] and for
    /// no other.
    Unsupported {
        /// The operating system of the host, as `std::env::consts::OS` names it.
        host: &'static str,
        /// The triple that was asked for.
        target: String,
    },
    /// No usable linker was found.
    MissingLinkTool {
        /// What the host links with.
        tool: &'static str,
        /// What was looked for and where, in the order the discovery rule
        /// looks, each as one line of text.
        searched: Vec<String>,
    },
    /// The link driver of the host is there, and the files of the system
    /// it links with are not: the system root, the startup files of the C
    /// library, or a library. It is what a missing SDK is on this host, and is
    /// apart from [`BuildError::MissingLinkTool`] because another package
    /// provides it.
    MissingLinkFiles {
        /// The driver that was asked for them.
        driver: PathBuf,
        /// What was looked for and where, each as one line of text.
        searched: Vec<String>,
    },
    /// A file operation during discovery failed before a project was supplied.
    DiscoveryIo {
        /// The file or directory being inspected.
        path: PathBuf,
        /// The operating system's error.
        error: std::io::Error,
    },
    /// A selected tool disagrees with a caller's version pin.
    Version {
        /// Which pin failed first.
        component: &'static str,
        /// Expected version.
        expected: String,
        /// Installed version.
        found: String,
    },
    /// The object, the runtime archive, and the link tools are not all those of
    /// the build: one is of another target, or the archive is of the other
    /// [`crate::ArchiveProfile`]. No linker was started. The text names what
    /// disagrees.
    Mismatch(String),
    /// The runtime refused the linked descriptor before startup.
    Admission(String),
    /// The linker ran and failed, or could not be started.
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
    /// A link failed, and the output could not be removed after it. The build
    /// has the one diagnostic of the failure, whose message says so.
    OutputRemains {
        /// Why the link failed.
        failure: Box<BuildError>,
        /// The output.
        path: PathBuf,
        /// The operating system's message for the removal.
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

/// The text of a failure whose output remains.
fn remaining(failure: &str, path: &Path, message: &str) -> String {
    format!(
        "{failure}\nthe output `{}` remains: {message}",
        path.display()
    )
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
            Self::OutputRemains {
                failure,
                path,
                message,
            } => {
                let first = failure.diagnostic(target, triple);
                let text = remaining(first.message(), path, message);
                let diagnostic =
                    Diagnostic::new(first.code(), first.primary_span(), text);
                return match first.source_id() {
                    Some(source) => diagnostic.with_source_id(source),
                    None => diagnostic,
                };
            }
            Self::Unsupported { .. } | Self::Emit(EmitError::UnsupportedTarget(_)) => {
                DiagnosticCode::ToolUnsupportedTarget
            }
            Self::MissingLinkTool { .. } => DiagnosticCode::ToolMissingLinkTool,
            Self::MissingLinkFiles { .. } => DiagnosticCode::ToolMissingSdk,
            Self::Mismatch(_) | Self::Admission(_) => {
                DiagnosticCode::ToolIncompatibleArtifact
            }
            Self::LinkFailed { .. } => DiagnosticCode::ToolLinkFailed,
            Self::Lower(LowerError::Refused(..))
            | Self::Emit(
                EmitError::Unsupported(_) | EmitError::UnsupportedIntrinsic(_),
            ) => DiagnosticCode::ToolUnavailable,
            Self::Lower(LowerError::FrameTooLarge | LowerError::IndexTooLarge)
            | Self::Emit(EmitError::TooLarge(_)) => DiagnosticCode::ToolLimitExceeded,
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
            Self::Version { .. } => DiagnosticCode::ToolIncompatibleToolchain,
            Self::DiscoveryIo { .. } | Self::Io { .. } => {
                DiagnosticCode::ToolBuildFileFailed
            }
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
        // Io already carries the target and toolchain for its Display form.
        let message = match self {
            Self::Io {
                action,
                path,
                message,
                ..
            } => build_message(
                target,
                triple,
                format_args!("cannot {action} `{}`: {message}", path.display()),
            ),
            _ => build_message(target, triple, format_args!("{profile}{self}")),
        };
        let diagnostic = Diagnostic::new(
            code,
            origin.map_or(ByteSpan::empty_at(0), vibra_ir::SourceOrigin::span),
            message,
        );
        match origin {
            Some(origin) => diagnostic.with_source_id(origin.source_id()),
            None => diagnostic,
        }
    }
}

fn lines(formatter: &mut fmt::Formatter<'_>, searched: &[String]) -> fmt::Result {
    searched
        .iter()
        .try_for_each(|line| write!(formatter, "\n  {line}"))
}

impl fmt::Display for BuildError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported { host, target } => write!(
                formatter,
                "cannot build for `{target}` on a `{host}` host: an executable is \
                 linked only on the platform it targets"
            ),
            Self::MissingLinkTool { tool, searched } => {
                write!(formatter, "no usable {tool} was found; searched:")?;
                lines(formatter, searched)
            }
            Self::MissingLinkFiles { driver, searched } => {
                write!(
                    formatter,
                    "{} lacks files an executable is linked with; searched:",
                    driver.display()
                )?;
                lines(formatter, searched)
            }
            Self::DiscoveryIo { path, error } => {
                write!(formatter, "cannot inspect `{}`: {error}", path.display())
            }
            Self::Version {
                component,
                expected,
                found,
            } => write!(formatter, "expected {component} {expected}, found {found}"),
            Self::Mismatch(what) | Self::Admission(what) => formatter.write_str(what),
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
            Self::OutputRemains {
                failure,
                path,
                message,
            } => formatter.write_str(&remaining(&failure.to_string(), path, message)),
        }
    }
}

impl std::error::Error for BuildError {}
