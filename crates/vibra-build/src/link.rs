//! The link command, as a value, and its execution. The command of the MSVC
//! linker is here; that of a C compiler driver is in `cc`.
//!
//! The argument list is the one the feasibility record
//! (`docs/roadmap/v0.0.3/m1/feasibility.md`, "The link and run") observed to
//! link: the same options, the same libraries, in the same order. The library
//! directories are `/LIBPATH:` arguments; the `LIB` variable is never used.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::error::BuildError;
use crate::profile::Profile;
use crate::system;
use crate::toolchain::Toolchain;

/// The system libraries the runtime archive needs, as
/// `rustc --print native-static-libs` printed them for the archive, with the
/// default C runtime last.
pub const SYSTEM_LIBRARIES: [&str; 6] = [
    "kernel32.lib",
    "ntdll.lib",
    "userenv.lib",
    "ws2_32.lib",
    "dbghelp.lib",
    "/defaultlib:msvcrt",
];

/// A launcher profile of the runtime archive (`docs/spec/06-runtime.md`,
/// "Native execution").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchiveProfile {
    /// The archive of a shipped executable: it runs a program on the system.
    System,
    /// The archive of a test executable: it runs a program in a world and
    /// writes a `@targetRun.v2` document.
    Harness,
}

impl ArchiveProfile {
    /// The target directory of the archive, below the workspace. Each profile
    /// has one of its own, because the two builds differ in a cargo feature
    /// and write a file of the same name.
    const fn target_dir(self) -> &'static str {
        match self {
            Self::System => "target/nexus-system",
            Self::Harness => "target/nexus-harness",
        }
    }

    /// The symbol that the archive of this profile alone exports: a static of
    /// `vibra_nexus_bridge`.
    pub(crate) const fn symbol(self) -> &'static str {
        match self {
            Self::System => "vibra_archive_system",
            Self::Harness => "vibra_archive_harness",
        }
    }

    /// The command that builds the archive, run in the workspace's directory.
    #[must_use]
    pub fn build_command(self) -> String {
        let features = match self {
            Self::System => "",
            Self::Harness => " --features harness",
        };
        format!(
            "cargo build --locked --offline -p vibra-nexus-bridge{features} --target-dir {}",
            self.target_dir()
        )
    }
}

/// The runtime archive of `profile` that this workspace built, or the command
/// that builds it. The command builds the bridge package alone, so that no
/// feature another package asks of it reaches the archive.
///
/// # Errors
///
/// [`ArchiveProfile::build_command`], when the archive is absent.
pub fn archive(profile: ArchiveProfile) -> Result<PathBuf, String> {
    let name =
        Profile::host().map_or("libvibra_nexus_bridge.a", |host| host.archive_file);
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap_or(Path::new("."));
    let path = profile
        .target_dir()
        .split('/')
        .chain(["debug", name])
        .fold(workspace.to_owned(), |path, part| path.join(part));
    if system::is_file(&path) {
        Ok(path)
    } else {
        Err(profile.build_command())
    }
}

/// A process to run: a program and its arguments. It is run without a shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkCommand {
    /// The absolute path of the program.
    pub program: PathBuf,
    /// The arguments, one element each, unquoted.
    pub args: Vec<OsString>,
}

impl fmt::Display for LinkCommand {
    /// The command as a line of text, with quotes around the program and each
    /// argument that has a space, to show where the arguments begin and end.
    /// The process is started with an argument list, not with this text.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts = vec![self.program.as_os_str()];
        parts.extend(self.args.iter().map(OsString::as_os_str));
        for (position, part) in parts.into_iter().enumerate() {
            let text = part.to_string_lossy();
            if position > 0 {
                formatter.write_str(" ")?;
            }
            if text.contains(' ') {
                write!(formatter, "\"{text}\"")?;
            } else {
                formatter.write_str(&text)?;
            }
        }
        Ok(())
    }
}

// Without /Brepro link.exe stamps both the COFF header and the debug
// directory with the link time. Keep these options in the manifest too.
pub(crate) const MSVC_OPTIONS: &[&str] =
    &["/NOLOGO", "/MACHINE:X64", "/SUBSYSTEM:CONSOLE", "/Brepro"];

/// The link command for `object` and `archive` into `output`:
///
/// ```text
/// <link.exe> /NOLOGO /MACHINE:X64 /SUBSYSTEM:CONSOLE /Brepro /OUT:<output> <object> <archive>
///     /LIBPATH:<msvc lib\x64> /LIBPATH:<sdk ucrt\x64> /LIBPATH:<sdk um\x64>
///     kernel32.lib ntdll.lib userenv.lib ws2_32.lib dbghelp.lib /defaultlib:msvcrt
/// ```
///
/// A pure function of its arguments.
#[must_use]
pub fn link_command(
    toolchain: &Toolchain,
    object: &Path,
    archive: &Path,
    output: &Path,
) -> LinkCommand {
    let mut args = MSVC_OPTIONS.iter().map(OsString::from).collect::<Vec<_>>();
    args.push(prefixed("/OUT:", output));
    args.push(object.into());
    args.push(archive.into());
    args.extend(
        toolchain
            .library_dirs
            .iter()
            .map(|directory| prefixed("/LIBPATH:", directory)),
    );
    args.extend(SYSTEM_LIBRARIES.iter().map(OsString::from));
    LinkCommand {
        program: toolchain.link.clone(),
        args,
    }
}

fn prefixed(option: &str, path: &Path) -> OsString {
    let mut text = OsString::from(option);
    text.push(path);
    text
}

/// The environment `link.exe` runs in: `TMP`, set to the work directory, and
/// nothing else. `PATH`, `LIB`, `SystemRoot`, and the rest are absent.
///
/// `TMP` is what the linker demonstrably needs: it writes `lnk*.tmp` to the
/// temporary directory, and with no temporary directory in its environment it
/// falls back to the Windows directory and fails with `LNK1104`. Observed by
/// linking with an empty environment (`LNK1104`), with `SystemRoot` alone
/// (`LNK1104`), and with `TMP` alone or `TEMP` alone (success). Setting it to
/// the work directory keeps the linker's temporary files there.
#[must_use]
pub fn link_environment(work_dir: &Path) -> Vec<(OsString, OsString)> {
    vec![(OsString::from("TMP"), work_dir.into())]
}

/// Runs `command` in `environment` and waits.
///
/// # Errors
///
/// [`BuildError::LinkFailed`] when the process did not start or did not exit
/// with zero. The output path is not touched here; [`crate::link_object`]
/// removes it on failure.
pub fn run_link(
    command: &LinkCommand,
    environment: &[(OsString, OsString)],
) -> Result<String, BuildError> {
    let ran = system::run(&command.program, &command.args, environment);
    if ran.success {
        Ok(ran.output)
    } else {
        Err(BuildError::LinkFailed {
            command: command.clone(),
            status: ran.code,
            output: ran.output,
        })
    }
}
