//! The `harness` launcher profile, compiled only with the cargo feature
//! `harness`. The shipped archive does not contain this module.
//!
//! It is a parity instrument: it launches a program through
//! [`crate::launch`], as the `system` profile does, on a deterministic world
//! read from standard input, and says what the launch did.
//!
//! - **Arguments.** The quota, `one` or `unbounded`, and then, optionally, the
//!   limit of the context in bytes, a decimal number. Without it the limit is
//!   [`SYSTEM_MEMORY_LIMIT`].
//! - **Standard input.** One `@hostWorld.v2` document of at most [`MAX_WORLD`]
//!   bytes.
//! - **Standard output.** One `@targetRun.v2` document, the one
//!   [`vibra_host::launch::document`] writes for every executor, and nothing
//!   else. A refused descriptor has none: nothing of it was launched.
//! - **Standard error.** The lines of [`crate::launch`], and then one line
//!   with the counters of the context and the dispatches of the entry. That
//!   line is for a person, and no contract.
//! - **Status.** [`crate::exit_status`] of the ending. An input that is no
//!   world, or an argument the harness does not know, is no ending of a
//!   program, since none was admitted: the status is [`HARNESS_FAILURE`].

use std::convert::Infallible;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::ops::Range;

use vibra_host::driver::Driver;
use vibra_host::launch::{Dispatch, Observation, Watched, document, observed};
use vibra_host::recipe::BindingPlan;
use vibra_host::world::{HostWorld, Output, WorldDriver, decode_world};
use vibra_ir::authority::HostContext;
use vibra_ir::authority::{Entered, Entry, GrantToken};
use vibra_nexus::entry::Run;
use vibra_nexus::{Context, Stats, UNBOUNDED};

use crate::abi::VibraProgram;
use crate::launcher::{
    Exit, Launch, Left, SYSTEM_MEMORY_LIMIT, exit_status, launch, write_line,
};

/// The status of the harness for a failure of its own: outside the
/// application codes and outside the four statuses of an executable's endings,
/// so that no reader of a status takes it for either.
pub const HARNESS_FAILURE: i32 = 1000;

/// The most bytes of standard input the harness reads for a world.
pub const MAX_WORLD: u64 = 64 * 1024 * 1024;

/// The run of an entry that keeps what its context counted.
#[derive(Debug)]
struct Counted<'p> {
    run: Run<'p>,
    counters: Option<Counters>,
}

/// What a context counted until the entry ended.
#[derive(Clone, Copy, Debug)]
struct Counters {
    stats: Stats,
    peak: u64,
    live: u64,
}

impl Entry for Counted<'_> {
    type Other = Infallible;

    fn enter(
        &mut self,
        bindings: &[(String, Option<GrantToken>)],
        first_invocation: u64,
        host: &mut dyn HostContext,
    ) -> Result<Entered, Self::Other> {
        let globals = usize::try_from(self.run.globals).unwrap_or(usize::MAX);
        let mut ctx = Context::new(self.run.limit, globals, host);
        let entered = self.run.enter_in_at(&mut ctx, bindings, first_invocation);
        self.counters = Some(Counters {
            stats: ctx.stats(),
            peak: ctx.peak_size(),
            live: ctx.live_size(),
        });
        Ok(entered)
    }
}

/// The line of the counters and of the dispatches, each as its operation, its
/// ordinal, and its room.
fn counted(counters: Option<Counters>, dispatches: &[Dispatch]) -> String {
    let counters = counters.map_or_else(
        || "the entry did not run".to_owned(),
        |Counters { stats, peak, live }| {
            format!(
                "yields {}, peak frames {}, tail transfers {}, peak live {peak}, live {live}",
                stats.yields, stats.max_depth, stats.tail_transfers
            )
        },
    );
    let dispatches = dispatches
        .iter()
        .map(
            |Dispatch {
                 op,
                 invocation,
                 room,
             }| { format!("{} {invocation} {room}", op.symbol()) },
        )
        .collect::<Vec<_>>()
        .join(", ");
    format!("counters: {counters}; dispatches: [{dispatches}]")
}

/// The `harness` profile on the driver `driver` builds, whose program wrote
/// what `output` reads of it. Writes the document of the ending to `stdout`,
/// when it has one, and the counters to `stderr`.
///
/// # Safety
///
/// As [`launch`].
pub unsafe fn run_harness<D: Driver>(
    program: &VibraProgram,
    (quota, limit): (u64, u64),
    driver: impl FnOnce(&BindingPlan) -> D,
    output: impl FnOnce(&D) -> Output<'_>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Exit {
    let mut admitted = None;
    let mut counting = None;
    // SAFETY: forwarded; the caller's contract is that of `launch`.
    let Launch { exit, left } = unsafe {
        launch(
            program,
            &mut admitted,
            driver,
            |program| Watched {
                entry: counting.insert(Counted {
                    run: program.entry(quota, limit),
                    counters: None,
                }),
                dispatches: Vec::new(),
            },
            stderr,
        )
    };
    let (Exit::Launched(ending), Some(left)) = (&exit, left) else {
        return exit;
    };
    let Left {
        startup,
        trace,
        driver,
        entry,
    } = left;
    let (result, application_code, trap) = observed(ending);
    let output = output(&driver);
    let document = document(&Observation {
        result,
        application_code,
        stdout: output.stdout,
        stderr: output.stderr,
        startup: &startup,
        trap: trap.as_ref(),
        trace: &trace,
    });
    // A closed stream cannot change how the program ended. The process ends
    // with no teardown of Rust's, so nothing else would flush the document.
    let _ = writeln!(stdout, "{document}").and_then(|()| stdout.flush());
    write_line(stderr, &counted(entry.entry.counters, &entry.dispatches));
    exit
}

/// The quota and the limit the arguments give, or what is wrong with them.
fn controls(arguments: &[OsString]) -> Result<(u64, u64), String> {
    let (quota, limit) = match arguments {
        [quota] => (quota, None),
        [quota, limit] => (quota, Some(limit)),
        _ => {
            return Err(format!(
                "expected a quota and an optional limit, got {} arguments",
                arguments.len()
            ));
        }
    };
    let quota = match quota.to_str() {
        Some("one") => 1,
        Some("unbounded") => UNBOUNDED,
        _ => {
            return Err(format!(
                "the quota {quota:?} is neither `one` nor `unbounded`"
            ));
        }
    };
    let limit = match limit {
        None => SYSTEM_MEMORY_LIMIT,
        Some(limit) => limit
            .to_str()
            .and_then(|limit| limit.parse().ok())
            .ok_or_else(|| format!("the limit {limit:?} is no number of bytes"))?,
    };
    Ok((quota, limit))
}

/// The world `input` holds, or why it holds none.
fn read_world(input: &mut dyn Read) -> Result<HostWorld, String> {
    let mut bytes = Vec::new();
    let read = input
        .take(MAX_WORLD.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| format!("the standard input cannot be read: {error}"))?;
    if u64::try_from(read).map_or(true, |read| read > MAX_WORLD) {
        return Err(format!(
            "the standard input has more than {MAX_WORLD} bytes"
        ));
    }
    decode_world(None, &bytes).map_err(|faults| {
        let faults = faults
            .iter()
            .map(|fault| {
                let Range { start, end } = fault.primary_span().into();
                let code = fault.code().as_atom();
                format!("{code} {} at {start}..{end}", fault.message())
            })
            .collect::<Vec<_>>();
        format!("the standard input is no host world: {}", faults.join("; "))
    })
}

/// Runs `program` in the world `stdin` holds, under the controls `arguments`
/// give, and answers the status of the process. `arguments` are those of the
/// process without the path of the executable.
///
/// # Safety
///
/// As [`launch`].
pub unsafe fn launch_harness(
    program: &VibraProgram,
    arguments: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let given = controls(arguments)
        .and_then(|controls| read_world(stdin).map(|world| (controls, world)));
    let (controls, world) = match given {
        Ok(given) => given,
        Err(reason) => {
            write_line(stderr, &format!("the harness ran no program: {reason}"));
            return HARNESS_FAILURE;
        }
    };
    let driver = |_: &BindingPlan| WorldDriver::new(&world);
    // SAFETY: forwarded; the caller's contract is that of `launch`.
    let exit = unsafe {
        run_harness(
            program,
            controls,
            driver,
            WorldDriver::output,
            stdout,
            stderr,
        )
    };
    exit_status(&exit)
}

/// The context of the running step `ctx` was given to, for a step function
/// written in Rust by a test: it reaches a transfer of the context that no
/// routine performs. It is no routine, and neither archive has it: they are
/// built without the feature `library`.
///
/// # Safety
///
/// `ctx` is the handle the dispatcher passed to the step function that is
/// running, on this thread. The reference is dropped before that call returns
/// and before any routine is called with the handle.
#[cfg(feature = "library")]
#[doc(hidden)]
pub unsafe fn context_of<'s>(
    ctx: *mut crate::abi::NexusContext,
) -> &'s mut Context<'s> {
    // SAFETY: the handle is the address of the session the dispatcher made for
    // this step, which lives until the step returns. By the caller's contract
    // no other reference to it is used while this one lives.
    let session = unsafe { &mut *ctx.cast::<crate::routines::Session<'s, 's>>() };
    session.ctx
}
