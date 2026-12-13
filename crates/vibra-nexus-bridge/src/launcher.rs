//! The launcher: admits a program, runs it with the host context its caller
//! gives, and maps the outcome to the exit code of the tooling chapter.
//!
//! `docs/spec/05-tooling.md`, "The process exit mapping" (the paragraph that
//! starts "The process exit mapping is fixed"), fixes `0` for `@command.ok`,
//! `3` for `@command.operational-failure`, `5` for `@command.trap`, and `6`
//! for `@command.program-failed`. "An entry that returns `err`" (the paragraph
//! before it) is `program-failed`, "neither a trap nor a diagnostic", and
//! memory exhaustion "stays the host event, `@command.operational-failure`".

use std::io::Write;

use vibra_ir::authority::Entered;
use vibra_ir::authority::HostContext;
use vibra_nexus::{Context, Trap, UNBOUNDED};

use crate::abi::VibraProgram;
use crate::admission::{Admitted, Refusal, admit};
use crate::generated::Generated;

/// Exit code of a program that completed (`@command.ok`).
pub const EXIT_COMPLETED: i32 = 0;
/// Exit code of a host event (`@command.operational-failure`).
pub const EXIT_HOST_EVENT: i32 = 3;
/// Exit code of a trap (`@command.trap`).
pub const EXIT_TRAP: i32 = 5;
/// Exit code of an entry that returned `err` (`@command.program-failed`).
pub const EXIT_PROGRAM_FAILED: i32 = 6;
/// Exit code of a program the runtime refuses at admission: the code the
/// tooling chapter assigns to an operational failure.
pub const EXIT_ADMISSION_REFUSED: i32 = EXIT_HOST_EVENT;

/// The diagnostic of a program the runtime refuses at admission
/// (`docs/spec/07-diagnostics-and-conformance.md`: "an artifact whose ABI,
/// registry, or identities the runtime cannot admit").
const INCOMPATIBLE_ARTIFACT: &str = "@tool.incompatibleArtifact";

/// The memory a native program's context may hold: the budget the `vibra`
/// binary gives the interpreter (`MEMORY_BUDGET` of `vibra-cli`). The limit belongs to
/// the embedding host.
pub const SYSTEM_MEMORY_LIMIT: u64 = 256 * 1024 * 1024;

/// How a launch ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finished {
    /// The entry returned the `ExitCode` zero, `void`, or `ok`.
    Completed,
    /// The entry returned a non-zero `ExitCode`, or `err`.
    ProgramFailed,
    /// A trap stopped the program.
    Trapped(Trap),
    /// The host event of memory exhaustion.
    MemoryExhausted,
    /// Admission refused the program; nothing ran.
    Refused(Refusal),
}

impl Finished {
    /// The process exit code of this outcome.
    #[must_use]
    pub const fn exit_code(&self) -> i32 {
        match self {
            Self::Completed => EXIT_COMPLETED,
            Self::ProgramFailed => EXIT_PROGRAM_FAILED,
            Self::Trapped(_) => EXIT_TRAP,
            Self::MemoryExhausted => EXIT_HOST_EVENT,
            Self::Refused(_) => EXIT_ADMISSION_REFUSED,
        }
    }
}

/// A launch: its outcome and what the context observed.
#[derive(Clone, Debug)]
pub struct Execution {
    /// How it ended.
    pub finished: Finished,
    /// The bytes of values and frames live at the end.
    pub live_size: u64,
    /// The source span of a trap's origin, as `source:start..end`.
    pub trap_origin: Option<String>,
    /// Whether an entry result existed to observe: a program that completed.
    pub result_observed: bool,
}

/// Admits `program` and runs it with the host context `host` under `limit`
/// bytes, continuing after every yield of `quota`.
///
/// # Safety
///
/// As [`admit`]: the descriptor's tables are valid, unchanging memory. The
/// step functions it names must honor the contract of the routines.
pub unsafe fn execute(
    program: &VibraProgram,
    host: &mut dyn HostContext,
    limit: u64,
    quota: u64,
) -> Execution {
    // SAFETY: forwarded; the caller's contract is that of `admit`.
    match unsafe { admit(program) } {
        Ok(admitted) => run_admitted(admitted, host, limit, quota, |_, _| ()).0,
        Err(refusal) => refused(refusal),
    }
}

/// The execution of a program that admission refused: nothing ran.
pub(crate) fn refused(refusal: Refusal) -> Execution {
    Execution {
        finished: Finished::Refused(refusal),
        live_size: 0,
        trap_origin: None,
        result_observed: false,
    }
}

/// Runs an admitted program as [`execute`] does, and lets `observe` read the
/// context once the run has ended and before the context is dropped. The
/// observer must leave the context's balance as it found it: the execution's
/// live size is taken after it.
pub(crate) fn run_admitted<T>(
    admitted: Admitted,
    host: &mut dyn HostContext,
    limit: u64,
    quota: u64,
    observe: impl FnOnce(&mut Context<'_>, &Finished) -> T,
) -> (Execution, T) {
    let generated = Generated::new(admitted);
    let mut ctx = Context::new(limit, generated.globals(), host);
    // The launcher binds no grant, so it names no parameter and no binding:
    // admission refused a descriptor whose entry takes one. It gives no
    // origin table either: it describes a trap's origin from the ordinal the
    // context recorded.
    let entered = generated
        .entry(&[], &[], quota, limit)
        .enter_in(&mut ctx, &[]);
    let finished = finished(generated.admitted(), &ctx, &entered);
    let trap_origin = match &finished {
        Finished::Trapped(trap) => describe_origin(generated.admitted(), trap.origin),
        _ => None,
    };
    let observed = observe(&mut ctx, &finished);
    let execution = Execution {
        result_observed: matches!(
            finished,
            Finished::Completed | Finished::ProgramFailed
        ),
        live_size: ctx.live_size(),
        trap_origin,
        finished,
    };
    (execution, observed)
}

/// How the run that answered `entered` and left `ctx` ended.
///
/// A returned `ExitCode` is an application code: zero completed, and any
/// other is the program's failure. An entry that returned another value is
/// the defect of the run with no trap recorded and no frame left; its value
/// is still the context's result, and the descriptor's `entry_outcome` says
/// whether it is an `err`.
fn finished(admitted: &Admitted, ctx: &Context<'_>, entered: &Entered) -> Finished {
    match entered {
        Entered::Returned(0) => Finished::Completed,
        Entered::Returned(_) => Finished::ProgramFailed,
        Entered::MemoryExhausted => Finished::MemoryExhausted,
        Entered::Trap { trap, .. } => match ctx.trap_record() {
            Some(recorded) => Finished::Trapped(recorded),
            None if ctx.depth() == 0 => {
                let failed = admitted
                    .entry_err_variant()
                    .is_some_and(|variant| ctx.result_is_variant(variant));
                if failed {
                    Finished::ProgramFailed
                } else {
                    Finished::Completed
                }
            }
            // A step that stopped the program and recorded no trap.
            None => Finished::Trapped(Trap {
                trap: *trap,
                origin: 0,
            }),
        },
    }
}

fn describe_origin(admitted: &Admitted, ordinal: u32) -> Option<String> {
    admitted
        .origin(ordinal)
        .map(|origin| format!("{}:{}..{}", origin.source, origin.start, origin.end))
}

/// Writes what human `run` writes to standard error for this outcome, as far
/// as the runtime can observe it: the diagnostic code line. A trap is written
/// as its own atom, with its origin when it has one, and a refusal as the
/// diagnostic of an incompatible artifact with its reason. Memory exhaustion
/// writes nothing: its code is not this crate's to spell, and the exit code
/// alone reports it.
///
/// For `program-failed` human `run` writes the canonical encoding of the
/// entry's `err` value. Observing that value in a native program needs the
/// observation walker of package X3-18, which does not exist yet, so only the
/// code line is written.
///
/// # Errors
///
/// The error of `stderr`.
pub fn report(execution: &Execution, stderr: &mut dyn Write) -> std::io::Result<()> {
    match &execution.finished {
        Finished::Completed | Finished::MemoryExhausted => Ok(()),
        Finished::ProgramFailed => writeln!(stderr, "@command.program-failed"),
        Finished::Trapped(trap) => {
            let atom = trap.trap.atom();
            match &execution.trap_origin {
                Some(origin) => writeln!(stderr, "{atom} at {origin}"),
                None => writeln!(stderr, "{atom}"),
            }
        }
        Finished::Refused(refusal) => {
            writeln!(stderr, "{INCOMPATIBLE_ARTIFACT}: {refusal}")
        }
    }
}

/// Runs `program` unbounded with the host context `host`, reports to `stderr`,
/// and returns the exit code.
///
/// # Safety
///
/// As [`execute`].
pub unsafe fn launch(
    program: &VibraProgram,
    host: &mut dyn HostContext,
    limit: u64,
    stderr: &mut dyn Write,
) -> i32 {
    // SAFETY: forwarded; the caller's contract is that of `execute`.
    let execution = unsafe { execute(program, host, limit, UNBOUNDED) };
    // A closed standard error cannot change how the program ended.
    let _ = report(&execution, stderr);
    execution.finished.exit_code()
}

/// What a caller with no host context to give does with `program`: admits the
/// descriptor, reports a refusal to `stderr`, and returns
/// [`EXIT_ADMISSION_REFUSED`] whether or not the descriptor was admitted. No
/// step function is called and no context is made.
///
/// # Safety
///
/// As [`admit`].
pub unsafe fn launch_without_host(
    program: &VibraProgram,
    stderr: &mut dyn Write,
) -> i32 {
    // SAFETY: forwarded; the caller's contract is that of `admit`.
    if let Err(refusal) = unsafe { admit(program) } {
        // A closed standard error cannot change the answer.
        let _ = report(&refused(refusal), stderr);
    }
    EXIT_ADMISSION_REFUSED
}
