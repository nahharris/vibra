//! The launcher: admits a descriptor, runs it through the one launch sequence
//! of `vibra-host`, writes the diagnostic of its ending, and maps that ending
//! to the status of the process.
//!
//! [`launch`] admits a descriptor and then launches it with
//! `launch_admitted`, the one launch of both profiles: the harness calls the
//! latter itself, after it read the input that only an admitted program has.
//! A profile gives what differs: the driver, and the entry over the admitted
//! program. Startup, the
//! bindings, and their end belong to [`vibra_host::launch::launch`], and the
//! text of a diagnostic to [`vibra_host::launch::diagnostic`]; nothing of
//! either is here.
//!
//! `docs/spec/06-runtime.md`, "Entry outcome", fixes the statuses: a built
//! executable "passes application codes 0 to 255 unchanged and exits with one
//! of four fixed values for its own endings". [`exit_status_on`] says which of
//! the four an ending is, and [`vibra_host::exit`] has their values.

use std::convert::Infallible;
use std::ffi::OsString;
use std::io::Write;
use std::ops::Range;

use vibra_host::driver::Driver;
use vibra_host::exit::{RuntimeEnding, StatusTarget};
use vibra_host::launch::{Ending, LaunchInputs, Launched, diagnostic};
use vibra_host::recipe::{BindingPlan, Provider};
use vibra_host::startup::StartupRecord;
use vibra_host::system::{SystemDriver, SystemInputs};
use vibra_host::trace::AuditTrace;
use vibra_ir::authority::{Entered, Entry, HostFault};
use vibra_nexus::UNBOUNDED;

use crate::abi::VibraProgram;
use crate::admission::{Refusal, admit};
use crate::generated::Generated;

/// The diagnostic of a descriptor the runtime refuses at admission
/// (`docs/spec/07-diagnostics-and-conformance.md`: "an artifact whose ABI,
/// registry, or identities the runtime cannot admit").
const INCOMPATIBLE_ARTIFACT: &str = "@tool.incompatibleArtifact";

/// The memory a native program's context may hold: the budget the `vibra`
/// binary gives the interpreter (`MEMORY_BUDGET` of `vibra-cli`). The limit
/// belongs to the embedding host.
pub const SYSTEM_MEMORY_LIMIT: u64 = 256 * 1024 * 1024;

/// How an executable ends.
#[derive(Debug, PartialEq, Eq)]
pub enum Exit {
    /// Admission refused the descriptor: no driver was built, and no step ran.
    Refused(Refusal),
    /// The launch sequence ran and ended so.
    Launched(Ending<Infallible>),
}

/// The status of the process for each ending, on the platform this crate is
/// built for: [`exit_status_on`] it.
#[must_use]
pub fn exit_status(exit: &Exit) -> i32 {
    exit_status_on(StatusTarget::HOST, exit)
}

/// The status of the process for each ending on `target`, a function of the
/// target and of the category of the ending alone: the code of an entry that
/// returned, unchanged, and the target's status of any other ending.
#[must_use]
pub fn exit_status_on(target: StatusTarget, exit: &Exit) -> i32 {
    target.status(match exit {
        Exit::Launched(Ending::Entered(Entered::Returned(code))) => {
            return i32::from(*code);
        }
        Exit::Launched(
            Ending::Entered(Entered::Trap { .. })
            | Ending::StartupFault(
                HostFault::Reductions
                | HostFault::InvalidHostValue(_)
                | HostFault::ConflictingFixture(_),
            ),
        ) => RuntimeEnding::DefectTrap,
        Exit::Launched(
            Ending::Entered(Entered::MemoryExhausted)
            | Ending::StartupFault(HostFault::MemoryExhausted),
        ) => RuntimeEnding::MemoryExhausted,
        Exit::Launched(Ending::StartupFailed) => RuntimeEnding::FailedStartup,
        Exit::Refused(_) | Exit::Launched(Ending::Refused(_)) => {
            RuntimeEnding::RefusedAdmission
        }
        Exit::Launched(Ending::Other(never)) => match *never {},
    })
}

/// A launch that ended.
#[derive(Debug)]
pub struct Ended<D, E> {
    /// How it ended.
    pub exit: Exit,
    /// What the launch sequence left; `None` for a refused descriptor.
    pub left: Option<Left<D, E>>,
}

/// What the launch sequence left, beside its ending.
#[derive(Debug)]
pub struct Left<D, E> {
    /// The record of the leaves.
    pub startup: StartupRecord,
    /// The events.
    pub trace: AuditTrace,
    /// The driver the profile built.
    pub driver: D,
    /// The entry the profile gave.
    pub entry: E,
}

/// Admits `program` and launches it, and writes the diagnostic of its ending
/// to `stderr`.
///
/// `driver` builds the driver for the plan of an admitted descriptor, and
/// `entry` the entry over its functions: neither is called for a refused one.
/// `admitted` holds the program while the entry borrows it.
///
/// Each diagnostic is one line: its code, its message, and its location as
/// `<sourceId>:<start>..<end>` when one is known. A return has none. A
/// resource whose release failed has a line of its own, after that of the
/// ending, and changes no status.
///
/// # Safety
///
/// As [`admit`]: `program` is the address of a descriptor, and its tables are
/// valid, unchanging memory. The step functions it names must honor the
/// contract of the routines.
pub unsafe fn launch<'p, D, E>(
    program: *const VibraProgram,
    admitted: &'p mut Option<Generated>,
    driver: impl FnOnce(&BindingPlan) -> D,
    entry: impl FnOnce(&'p Generated) -> E,
    stderr: &mut dyn Write,
) -> Ended<D, E>
where
    D: Driver,
    E: Entry<Other = Infallible>,
{
    // SAFETY: forwarded; the caller's contract is that of `admit`.
    match unsafe { admit(program) } {
        Ok(program) => launch_admitted(
            admitted.insert(Generated::new(program)),
            driver,
            entry,
            stderr,
        ),
        Err(refusal) => Ended {
            exit: refused(refusal, stderr),
            left: None,
        },
    }
}

/// Writes the diagnostic of `refusal` to `stderr`, and answers its ending.
pub(crate) fn refused(refusal: Refusal, stderr: &mut dyn Write) -> Exit {
    write_line(stderr, &format!("{INCOMPATIBLE_ARTIFACT} {refusal}"));
    Exit::Refused(refusal)
}

/// [`launch`] after admission: a profile that reads an input of its own reads
/// it between the two, so that no input decides how a refused program ends.
pub(crate) fn launch_admitted<'p, D, E>(
    generated: &'p Generated,
    driver: impl FnOnce(&BindingPlan) -> D,
    entry: impl FnOnce(&'p Generated) -> E,
    stderr: &mut dyn Write,
) -> Ended<D, E>
where
    D: Driver,
    E: Entry<Other = Infallible>,
{
    let program = generated.admitted();
    let record = program.launch_record();
    let mut driver = driver(program.plan());
    let mut entry = entry(generated);
    let Launched {
        ending,
        record: startup,
        trace,
        log,
    } = vibra_host::launch::launch(
        &LaunchInputs {
            plan: program.plan(),
            shape: program.shape(),
            ceiling: &record.ceiling,
            header: record.header(),
        },
        &mut driver,
        &mut entry,
    );
    if let Some(diagnostic) = diagnostic(&ending, &startup, &record.target_origin) {
        let mut line =
            format!("{} {}", diagnostic.code().as_atom(), diagnostic.message());
        // The diagnostic of a leaf that stopped startup is at the leaf's
        // recipe in the project, whose span no launch record carries.
        let known = !matches!(ending, Ending::StartupFailed);
        if let Some(source) = diagnostic.source_id().filter(|_| known) {
            let Range { start, end } = diagnostic.primary_span().into();
            line.push_str(&format!(" {source}:{start}..{end}"));
        }
        write_line(stderr, &line);
    }
    for failure in &log {
        write_line(stderr, failure);
    }
    Ended {
        exit: Exit::Launched(ending),
        left: Some(Left {
            startup,
            trace,
            driver,
            entry,
        }),
    }
}

/// Writes `text` to `stderr` as one line, whatever it holds: the reason a
/// driver gives may have line breaks of its own.
pub(crate) fn write_line(stderr: &mut dyn Write, text: &str) {
    let line = text
        .split(['\r', '\n'])
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    // A closed standard error cannot change how the program ended.
    let _ = writeln!(stderr, "{line}");
}

/// The `system` profile on the driver `driver` builds: an unbounded quota, and
/// the limit [`SYSTEM_MEMORY_LIMIT`].
///
/// # Safety
///
/// As [`launch`].
pub unsafe fn run_system<D: Driver>(
    program: *const VibraProgram,
    driver: impl FnOnce(&BindingPlan) -> D,
    stderr: &mut dyn Write,
) -> Exit {
    let mut admitted = None;
    // SAFETY: forwarded; the caller's contract is that of `launch`.
    let launched = unsafe {
        launch(
            program,
            &mut admitted,
            driver,
            |program| program.entry(UNBOUNDED, SYSTEM_MEMORY_LIMIT),
            stderr,
        )
    };
    launched.exit
}

/// Runs `program` on the system and answers the status of the process.
///
/// `arguments` reads the arguments of the process, without the path of the
/// executable, and is called only for a program with a leaf that grants them.
/// The driver reads the environment and the standard input, when a leaf grants
/// them, and nothing else reads the process.
///
/// # Safety
///
/// As [`launch`].
pub unsafe fn launch_system(
    program: *const VibraProgram,
    arguments: impl FnOnce() -> Vec<OsString>,
    stderr: &mut dyn Write,
) -> i32 {
    let driver = |plan: &BindingPlan| {
        let granted = plan
            .leaves
            .iter()
            .any(|leaf| leaf.provider == Provider::EnvArgs);
        let arguments = if granted { arguments() } else { Vec::new() };
        SystemDriver::new(SystemInputs::process(arguments))
    };
    // SAFETY: forwarded; the caller's contract is that of `launch`.
    exit_status(&unsafe { run_system(program, driver, stderr) })
}
