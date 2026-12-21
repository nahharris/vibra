//! The conformance runner's command line:
//! `vibra-conformance [--root <dir>] [--deadline <seconds>] [--no-cache]`.
//!
//! It runs every case of the corpus, prints one line per case, one count line
//! per profile, one per executor of the differential harness, the total, and one
//! line that says what is not compared on `native`, and exits 0 only when every
//! case passed and no executor failed a case. It is a CI adapter, not the
//! user-facing `vibra` command, and it has no option that writes an
//! expectation.
//!
//! On a platform with a native target it links the executables of the cases the
//! lowering accepts, which needs the linker and the `harness` archive: without
//! one of them those cases fail. They are built in a directory of this process
//! in the system's temporary directory, which is removed at the end. Each
//! process of them that runs longer than the deadline, 120 seconds unless
//! `--deadline` gives another, is killed and fails its case on `native`.

use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use vibra_conformance::differential::{self, Executables, ExecutorReport};
use vibra_conformance::parity::{self, Inventory, PARITY_FILE_NAME, ParityError};
use vibra_conformance::process;
use vibra_conformance::{CaseStatus, ConformanceRunner, Corpus, standard_dispatcher};

/// What a match of the `native` executor does not say of a `workspaceRun` case:
/// its executable writes its diagnostics as text for a person, so the
/// comparison does not read them. The frame of an `interpret` root holds its
/// diagnostics, which are compared.
const NOT_COMPARED_ON_NATIVE: &str = "not compared on native for a workspaceRun case: \
     the diagnostics of a run, each with its code, level, source and span";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("conformance: {message}");
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<(), String> {
    let Options {
        root,
        deadline,
        no_cache,
    } = parse_options(std::env::args_os().skip(1))?;
    if no_cache {
        vibra_conformance::cache::disable_cache();
    }
    let corpus = Corpus::discover(&root).map_err(|error| error.to_string())?;
    if corpus.is_empty() {
        return Err("corpus is empty".to_owned());
    }
    let inventory = read_inventory(corpus.root())?;
    let report = ConformanceRunner::new(standard_dispatcher()).run(&corpus);
    let work = WorkDirectory::create()?;
    let executors = differential::executor_reports(
        &corpus,
        &report,
        &inventory,
        &mut Executables::new(work.0.clone()).with_deadline(deadline),
    );
    drop(work);
    for case in report.cases() {
        match &case.status {
            CaseStatus::Passed => println!("PASS {}", case.case_id),
            CaseStatus::Failed { reason } => {
                println!("FAIL {}: {reason}", case.case_id)
            }
            CaseStatus::Unknown { reason } => {
                println!("UNKNOWN {}: {reason}", case.case_id);
            }
            CaseStatus::Unavailable { reason } => {
                println!("UNAVAILABLE {}: {reason}", case.case_id);
            }
        }
    }
    for (profile, counts) in report.profile_counts() {
        println!("{profile} conformance: {counts}");
    }
    for executor in &executors {
        for failure in &executor.failures {
            println!("DIFF FAIL {failure}");
        }
        println!("{executor}");
    }
    println!("conformance total: {}", report.total());
    for line in vibra_conformance::cache::cache_report().lines() {
        println!("{line}");
    }
    println!("{NOT_COMPARED_ON_NATIVE}");
    let executor_failed = executors.iter().any(ExecutorReport::has_failures);
    if report.is_success() && !executor_failed {
        Ok(())
    } else if executor_failed {
        Err("one or more differential executor matches failed".to_owned())
    } else {
        Err("one or more cases did not pass".to_owned())
    }
}

/// A directory that this process made and no other uses, removed with what it
/// holds when the value is dropped.
struct WorkDirectory(PathBuf);

impl WorkDirectory {
    fn create() -> Result<Self, String> {
        let parent = std::env::temp_dir();
        let process = std::process::id();
        let mut serial = 0_u32;
        loop {
            let path =
                parent.join(format!("vibra-conformance-native-{process}-{serial}"));
            match std::fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                // Left by a process that was ended and had the same number.
                Err(error) if error.kind() == ErrorKind::AlreadyExists => serial += 1,
                Err(error) => {
                    return Err(format!(
                        "cannot create the directory {}: {error}",
                        path.display()
                    ));
                }
            }
        }
    }
}

impl Drop for WorkDirectory {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.0) {
            eprintln!(
                "conformance: cannot remove the directory {}: {error}",
                self.0.display()
            );
        }
    }
}

/// Reads `native-parity.tsv` from the parent of `corpus_root` when present; a
/// synthetic corpus without the file uses an empty inventory.
fn read_inventory(corpus_root: &std::path::Path) -> Result<Inventory, String> {
    let Some(conformance_root) = corpus_root.parent() else {
        return Ok(Inventory::default());
    };
    let path = conformance_root.join(PARITY_FILE_NAME);
    match parity::read(&path) {
        Ok(inventory) => Ok(inventory),
        Err(ParityError::Io { source, .. })
            if source.kind() == std::io::ErrorKind::NotFound =>
        {
            Ok(Inventory::default())
        }
        Err(error) => Err(error.to_string()),
    }
}

/// What the command line gives.
struct Options {
    /// The corpus root: the one `--root <dir>` option, or the workspace's
    /// corpus.
    root: PathBuf,
    /// How long one linked executable may run: the one `--deadline <seconds>`
    /// option, or [`process::DEFAULT_DEADLINE`].
    deadline: Duration,
    /// Whether `--no-cache` was given.
    no_cache: bool,
}

/// The options of the command line.
fn parse_options<I>(mut arguments: I) -> Result<Options, String>
where
    I: Iterator<Item = std::ffi::OsString>,
{
    let mut root = None;
    let mut deadline = None;
    let mut no_cache = false;
    while let Some(argument) = arguments.next() {
        if argument == "--no-cache" {
            if no_cache {
                return Err("--no-cache is given more than once".to_owned());
            }
            no_cache = true;
        } else if argument == "--deadline" {
            let seconds = arguments
                .next()
                .and_then(|seconds| seconds.to_str()?.parse::<u64>().ok())
                .filter(|seconds| *seconds > 0)
                .ok_or("--deadline requires a positive whole number of seconds")?;
            if deadline.is_some() {
                return Err("--deadline is given more than once".to_owned());
            }
            deadline = Some(Duration::from_secs(seconds));
        } else if argument == "--root" {
            let Some(path) = arguments.next() else {
                return Err("--root requires a path".to_owned());
            };
            if root.is_some() {
                return Err("--root is given more than once".to_owned());
            }
            root = Some(PathBuf::from(path));
        } else if argument.to_string_lossy().starts_with('-') {
            return Err(format!("unknown option `{}`", argument.to_string_lossy()));
        } else {
            return Err(format!(
                "unexpected argument `{}`; the corpus root is given with --root",
                argument.to_string_lossy()
            ));
        }
    }
    Ok(Options {
        root: root.unwrap_or_else(vibra_conformance::corpus_root),
        deadline: deadline.unwrap_or(process::DEFAULT_DEADLINE),
        no_cache,
    })
}
