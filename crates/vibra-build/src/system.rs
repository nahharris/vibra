//! The machine: the one module of this crate that reads the environment,
//! starts processes, and touches the filesystem.
//!
//! Everything else in the crate is a function of values (`Sources`,
//! `Toolchain`, `LinkCommand`) and of the answers of the functions here. The
//! architecture tests scan the crate's other modules for these APIs
//! (`the_build_driver_reads_the_machine_in_one_module`).

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use vibra_workspace::SourceSnapshot;
use vibra_workspace::run::PreparedTarget;

use crate::error::BuildError;
use crate::{BuildSlot, OBJECT_FILE, StagedPair, pair};

pub(crate) mod publication;

// If the OS declines the extra thread, produce_with computes evidence
// serially. Worker panics cross the same command boundary as serial ones.
fn alongside<P, E: Send>(
    plan: impl FnOnce() -> P,
    evidence: impl FnOnce() -> E + Send,
) -> (P, Option<E>) {
    std::thread::scope(|scope| {
        let worker = std::thread::Builder::new()
            .name("vibra-evidence".to_owned())
            .stack_size(vibra_workspace::COMMAND_STACK)
            .spawn_scoped(scope, || vibra_workspace::with_source_cache(evidence))
            .ok();
        let planned = plan();
        let early = worker.map(|job| match job.join() {
            Ok(value) => value,
            Err(panic) => std::panic::resume_unwind(panic),
        });
        (planned, early)
    })
}

#[test]
fn planning_and_evidence_keep_separate_failures() {
    let (plan, early) = alongside(|| Err::<(), _>("plan"), || Err::<(), _>("evidence"));
    assert_eq!(plan, Err("plan"));
    assert_eq!(early, Some(Err("evidence")));
}

#[test]
#[allow(clippy::panic)]
#[should_panic(expected = "evidence worker failed")]
fn evidence_panic_is_not_retried_or_lost() {
    alongside(|| (), || panic!("evidence worker failed"));
}

fn nonce() -> Result<String, String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
    Ok(format!("{:032x}", u128::from_be_bytes(bytes)))
}

/// Build and publish a system executable for a previously checked target.
/// The budget callback receives the exact candidate path before any
/// selection moves. The caller must validate every possible response.
///
/// # Errors
///
/// Returns the first driver, budget or publication error. If cleanup fails
/// after publication, the new selection can already be current.
pub fn publish_target(
    snapshot: &SourceSnapshot,
    prepared: &PreparedTarget,
    triple: &str,
    budget: impl FnOnce(&StagedPair, &Path) -> Result<(), BuildError>,
) -> Result<PathBuf, BuildError> {
    let (plan, evidence) = alongside(
        || pair::plan_link(prepared, triple),
        prepared.evidence_job(snapshot),
    );
    // Only the plan can fail here. Report evidence failures at the
    // original point, after planning and destination validation.
    let plan = plan?;
    let target = &prepared.plan().target;
    let slot = BuildSlot::for_snapshot(snapshot, target, triple)?;
    with_stage(target, triple, plan.profile.archive_file, |work| {
        pair::produce_with(snapshot, work, plan, evidence)
            .and_then(|pair| slot.publish(&pair, |path| budget(&pair, path)))
    })
}

/// Link the fully checked target and run it once with inherited streams.
/// No publication slot is opened. The caller must explicitly request execution.
///
/// # Errors
///
/// Reports driver, staging, process launch and cleanup failures.
pub fn run_development(
    prepared: &PreparedTarget,
    args: &[OsString],
) -> Result<std::process::ExitStatus, BuildError> {
    let triple = crate::native_target()
        .map_err(|reason| BuildError::Mismatch(reason.to_owned()))?
        .triple();
    let plan = pair::plan_link(prepared, triple)?;
    let target = &prepared.plan().target;
    with_stage(target, triple, plan.profile.archive_file, |work| {
        let image = pair::development_image(work, plan)?;
        Command::new(&image).args(args).status().map_err(|error| {
            BuildFiles { target, triple }.io_error(
                "run development image",
                &image,
                &error,
            )
        })
    })
}

/// Execute a grant-free program in a fresh process using the installed
/// prelinked development runtime. No publisher or program path is accepted.
///
/// # Errors
///
/// Rejects unsupported hosts, grants, changed inputs and launch failures.
pub fn run_worker(
    prepared: &PreparedTarget,
) -> Result<std::process::ExitStatus, BuildError> {
    let triple = crate::native_target()
        .map_err(|reason| BuildError::Mismatch(reason.to_owned()))?
        .triple();
    if triple != crate::Target::WINDOWS_X64.triple()
        || !prepared.shape.leaves.is_empty()
    {
        return Err(BuildError::Mismatch(
            "worker requires a grant-free Windows x64 entry".to_owned(),
        ));
    }
    let plan = pair::plan_link(prepared, triple)?;
    let target = &prepared.plan().target;
    with_stage(target, triple, pair::WORKER_IMPORTS, |work| {
        let image = pair::worker_image(work, plan)?;
        Command::new(&image)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status()
            .map_err(|error| {
                BuildFiles { target, triple }.io_error(
                    "run development worker",
                    &image,
                    &error,
                )
            })
    })
}

fn with_stage<T>(
    target: &str,
    triple: &str,
    archive: &str,
    run: impl FnOnce(&Path) -> Result<T, BuildError>,
) -> Result<T, BuildError> {
    let files = BuildFiles { target, triple };
    let temp = std::env::temp_dir();
    let id = nonce().map_err(|message| BuildError::Io {
        target: target.to_owned(),
        triple: triple.to_owned(),
        action: "name the staging directory",
        path: temp.clone(),
        message,
    })?;
    // Only clean up a root this attempt created. Never adopt another
    // producer's scratch directory or traverse arbitrary contents.
    let root = files.fresh_dir(&temp.join(format!("vibra-{id}")))?;
    let work = root.join("link");
    let result = run(&work);
    let cleanup = files.clear_stage(&root, &work, archive);
    result.and_then(|path| cleanup.map(|()| path))
}

fn clock() -> std::time::Instant {
    std::time::Instant::now()
}

/// How a process ended: its exit code if it had one, and its output.
pub(crate) struct Ran {
    /// The exit code; `None` when the process did not start or was ended by a
    /// signal.
    pub(crate) code: Option<i32>,
    /// Standard output, then standard error, as lossy UTF-8; or the reason the
    /// process did not start.
    pub(crate) output: String,
    /// Whether the process exited with code zero.
    pub(crate) success: bool,
}

/// The operating system of the host.
pub(crate) const fn host_os() -> &'static str {
    std::env::consts::OS
}

/// Whether the host is Windows.
pub(crate) const fn host_is_windows() -> bool {
    cfg!(windows)
}

/// The value of an environment variable when it is set and not empty.
pub(crate) fn env_value(name: &str) -> Option<OsString> {
    std::env::var_os(name).filter(|value| !value.is_empty())
}

pub(crate) fn is_file(path: &Path) -> bool {
    path.is_file()
}

/// Only an absent candidate permits discovery to continue.
fn candidate<T>(
    path: &Path,
    result: std::io::Result<T>,
) -> Result<Option<T>, BuildError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(BuildError::DiscoveryIo {
            path: path.to_owned(),
            error,
        }),
    }
}

pub(crate) fn file(path: &Path) -> Result<bool, BuildError> {
    Ok(candidate(path, std::fs::metadata(path))?.is_some_and(|m| m.is_file()))
}

pub(crate) fn directory(path: &Path) -> Result<bool, BuildError> {
    Ok(candidate(path, std::fs::metadata(path))?.is_some_and(|m| m.is_dir()))
}

pub(crate) fn readable(path: &Path) -> Result<bool, BuildError> {
    if !file(path)? {
        return Ok(false);
    }
    std::fs::File::open(path)
        .map(|_| true)
        .map_err(|error| BuildError::DiscoveryIo {
            path: path.to_owned(),
            error,
        })
}

pub(crate) fn read_text(path: &Path) -> Result<Option<String>, BuildError> {
    candidate(path, std::fs::read_to_string(path))
}

pub(crate) fn archive_pin(path: &Path) -> Result<Option<Vec<u8>>, BuildError> {
    candidate(path, std::fs::read(path))
}

pub(crate) fn entry_names(path: &Path) -> Result<Vec<String>, BuildError> {
    let mut names = Vec::new();
    if let Some(entries) = candidate(path, std::fs::read_dir(path))? {
        for entry in entries {
            let entry = entry.map_err(|error| BuildError::DiscoveryIo {
                path: path.to_owned(),
                error,
            })?;
            if let Ok(name) = entry.file_name().into_string() {
                names.push(name);
            }
        }
    }
    names.sort();
    Ok(names)
}

/// The target whose build owns these filesystem operations.
pub(crate) struct BuildFiles<'a> {
    pub(crate) target: &'a str,
    pub(crate) triple: &'a str,
}

impl BuildFiles<'_> {
    fn clear_stage(
        &self,
        root: &Path,
        work: &Path,
        archive: &str,
    ) -> Result<(), BuildError> {
        let pair = work.join("pair");
        let program = if host_is_windows() {
            "program.exe"
        } else {
            "program"
        };
        let mut result = Ok(());
        for file in [
            pair.join(program),
            pair.join("program.build.vibon"),
            work.join(OBJECT_FILE),
            work.join(archive),
        ] {
            result = result.and(self.remove_file(&file));
        }
        if archive == pair::WORKER_IMPORTS {
            result = result.and(self.remove_file(&pair.join(pair::WORKER_DLL)));
            result = result.and(self.remove_file(&work.join(pair::WORKER_ENTRY)));
        }
        for dir in [pair.as_path(), work, root] {
            if let Err(error) = std::fs::remove_dir(dir)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                result = result.and(Err(self.io_error("remove staging", dir, &error)));
            }
        }
        result
    }

    pub(crate) fn installation(&self) -> Result<PathBuf, BuildError> {
        let path = std::env::current_exe().map_err(|error| {
            self.io_error("locate the toolchain", Path::new("vibra"), &error)
        })?;
        let executable = path.canonicalize().map_err(|error| {
            self.io_error("resolve the installed executable", &path, &error)
        })?;
        Ok(executable
            .with_file_name("vibra-toolchain")
            .join(self.triple))
    }

    /// Create exactly one private directory. Never adopt an existing tree.
    pub(crate) fn fresh_dir(&self, path: &Path) -> Result<PathBuf, BuildError> {
        let absolute = std::path::absolute(path)
            .map_err(|error| self.io_error("resolve staging", path, &error))?;
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder
            .create(&absolute)
            .map_err(|error| self.io_error("create staging", &absolute, &error))?;
        Ok(absolute)
    }

    pub(crate) fn read(&self, path: &Path) -> Result<Vec<u8>, BuildError> {
        std::fs::read(path).map_err(|error| self.io_error("read", path, &error))
    }

    pub(crate) fn create_file(
        &self,
        path: &Path,
        bytes: &[u8],
    ) -> Result<(), BuildError> {
        use std::io::Write;

        std::fs::File::create_new(path)
            .and_then(|mut file| file.write_all(bytes))
            .map_err(|error| self.io_error("write a new file", path, &error))
    }

    fn io_error(
        &self,
        action: &'static str,
        path: &Path,
        error: &std::io::Error,
    ) -> BuildError {
        BuildError::Io {
            target: self.target.to_owned(),
            triple: self.triple.to_owned(),
            action,
            path: path.to_owned(),
            message: error.to_string(),
        }
    }

    pub(crate) fn archive(
        &self,
        path: &Path,
    ) -> Result<Option<crate::contents::Contents>, BuildError> {
        std::fs::File::open(path)
            .and_then(|mut file| crate::contents::contents(&mut file))
            .map_err(|error| self.io_error("read the runtime archive", path, &error))
    }

    pub(crate) fn create_dir_all(&self, path: &Path) -> Result<(), BuildError> {
        std::fs::create_dir_all(path)
            .map_err(|error| self.io_error("create the directory", path, &error))
    }

    pub(crate) fn write_file(
        &self,
        path: &Path,
        bytes: &[u8],
    ) -> Result<(), BuildError> {
        std::fs::write(path, bytes)
            .map_err(|error| self.io_error("write the file", path, &error))
    }

    /// Removes a file; a file that is not there is not an error.
    pub(crate) fn remove_file(&self, path: &Path) -> Result<(), BuildError> {
        removed(path).map_err(|error| self.io_error("remove the file", path, &error))
    }
}

/// Removes the output of a link that ended with `failure`, and answers the
/// error of the build: `failure`, which names the output where it remains.
pub(crate) fn without_output(path: &Path, failure: BuildError) -> BuildError {
    match removed(path) {
        Ok(()) => failure,
        Err(error) => BuildError::OutputRemains {
            failure: Box::new(failure),
            path: path.to_owned(),
            message: error.to_string(),
        },
    }
}

fn removed(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Runs `program` with exactly `environment` and no standard input, and waits.
/// No shell is involved and `PATH` is not consulted: `program` is a path.
pub(crate) fn run(
    program: &Path,
    args: &[OsString],
    environment: &[(OsString, OsString)],
) -> Ran {
    let started = Command::new(program)
        .args(args)
        .env_clear()
        .envs(environment.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::null())
        .output();
    match started {
        Ok(output) => {
            let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&output.stderr));
            Ran {
                code: output.status.code(),
                success: output.status.success(),
                output: text,
            }
        }
        Err(error) => Ran {
            code: None,
            success: false,
            output: format!("the process did not start: {error}"),
        },
    }
}

/// The environment of the tools the driver asks about the machine: the system
/// directory and the program-data directory, and nothing else. `vswhere.exe`
/// answers with nothing when `ProgramData` is missing: it reads the
/// installer's state from there.
fn query_environment() -> Vec<(OsString, OsString)> {
    ["SystemRoot", "ProgramData"]
        .into_iter()
        .filter_map(|name| env_value(name).map(|value| (OsString::from(name), value)))
        .collect()
}

/// The standard output of `vswhere.exe` when it exits with zero.
pub(crate) fn query_vswhere(vswhere: &Path) -> Option<String> {
    let args = [
        "-latest",
        "-products",
        "*",
        "-requires",
        "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
        "-property",
        "installationPath",
    ]
    .map(OsString::from);
    let ran = run(vswhere, &args, &query_environment());
    ran.success.then_some(ran.output)
}

/// The standard output of `reg.exe query` for the Windows SDK root, in the
/// 32-bit registry view, when it exits with zero. `reg.exe` is addressed by
/// its absolute path under the system directory, never through `PATH`.
pub(crate) fn query_kits_root() -> Option<String> {
    let system_root = env_value("SystemRoot")?;
    let reg = PathBuf::from(system_root).join("System32").join("reg.exe");
    let args = [
        OsStr::new("query"),
        OsStr::new(r"HKLM\SOFTWARE\Microsoft\Windows Kits\Installed Roots"),
        OsStr::new("/v"),
        OsStr::new("KitsRoot10"),
        OsStr::new("/reg:32"),
    ]
    .map(OsStr::to_os_string);
    let ran = run(&reg, &args, &query_environment());
    ran.success.then_some(ran.output)
}
