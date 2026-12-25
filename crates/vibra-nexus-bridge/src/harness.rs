//! The `harness` launcher profile, compiled only with the cargo feature
//! `harness`. The shipped archive does not contain this module.
//!
//! It is a parity instrument: it launches a program through
//! [`crate::launch`], as the `system` profile does, on a deterministic world
//! read from standard input, and says what the launch did.
//!
//! - **Arguments.** The quota, `one` or `unbounded`, and then, optionally, the
//!   limit of the context in bytes, a decimal number. Without it the limit is
//!   [`SYSTEM_MEMORY_LIMIT`]. After them come the named controls, `name=value`,
//!   in any order and each at most once. `stack` is the size in bytes, above
//!   zero, of the native stack the launch runs on: [`on_stack`]. `driver` puts
//!   a driver over that of the world, which writes down what it is asked:
//!   `observed`, or a fault at one call, `wrongReply:<operation>:<n>` or
//!   `outcomeUnknown:<operation>:<n>`, where `<operation>` is the wire symbol
//!   and `<n>` counts the calls of that operation that reach the driver, those
//!   of startup included, from one. Only a program has a world of its own, so
//!   an object that holds a root takes no `driver`.
//! - **Standard input.** One `@hostWorld.v2` document of at most [`MAX_WORLD`]
//!   bytes.
//! - **Standard output.** One `@targetRun.v2` document, the one
//!   [`vibra_host::launch::document`] writes for every executor, and nothing
//!   else. A refused descriptor has none: nothing of it was launched.
//! - **Standard error.** The lines of [`crate::launch`], and then one line
//!   with the counters of the context, the calls of each routine and the
//!   dispatches of the entry. The conformance harness reads it: the yields show
//!   that the run had its quota, and the dispatches that no operation was
//!   submitted twice. The line is
//!   `counters: yields 2, charged 7, peak frames 2, tail transfers 0, peak live
//!   96, live 0; routines: [nexus_call 1, nexus_ret 2]; dispatches: []`, where
//!   `charged` is the units charged for proportional work, without the unit of
//!   each checkpoint, and `routines` holds those of [`ROUTINES`] that were
//!   called, in its order. For an entry that did not run, the counters are the
//!   words `the entry did not run`. With the control `driver` a last line,
//!   `driver: [...]`, has each acquisition, call and release that reached the
//!   driver, in order, each with the number of its resource, and the fault
//!   after the call it was injected into.
//! - **Status.** [`crate::exit_status`] of the ending. An input that is no
//!   world, or an argument the harness does not know, is no ending of a
//!   program, since none was launched: the status is [`HARNESS_FAILURE`]. The
//!   standard input is read only once the object is admitted, so a refused
//!   one ends the same whatever its input holds.
//!
//! # A root
//!
//! An object whose record field holds a root record is no program to launch:
//! it has no startup or target bindings. The harness admits it
//! (`admit_root`), runs its root functions as [`Root`]s under the same
//! arguments, and says what the run did in one frame. Which root an object
//! holds, and for a test table which tests it runs, is read from its record
//! and from nothing else: no argument selects a root or a test, and the
//! standard input of an expression is empty. A test table accepts empty
//! input for the default world, or `@testInput.v1`, revision, stdlib package
//! and version (one line each), then the case's `@hostWorld.v2` document.
//!
//! An expression root runs its entry function. A test table runs each of its
//! tests in the order of the table, each in a context of its own, so with
//! module values of its own, whatever the test before it did: a failed
//! assertion, a trap and memory exhaustion end the test and not the table.
//!
//! - **Standard output.** One frame on one line, as
//!   [`vibra_host::root_data::encode_frame`] writes it. For an expression
//!   root: the ending, the diagnostic of an ending that is no return, the
//!   counters, the dispatches, and, for a root that returned, the structural
//!   tree of its result. For a test table: the table, and the report of each
//!   test, with its ending, its diagnostic, its counters, its dispatches and
//!   the failure of its assertion, with the trees of the operands of
//!   `assert.equal`. A refused object has none, and neither has a run the
//!   harness cannot report.
//! - **Standard error.** For a person: the diagnostic of each ending that is
//!   no return, as [`crate::launch`] writes one. No reader parses it.
//! - **Status.** Zero for a root that returned, whatever it returned, and for
//!   a test table, whatever its tests did; the fixed status of the ending
//!   otherwise ([`vibra_host::root_data::RootEnding::status`]). A root record
//!   that is refused has the status of a refused descriptor. An input that is
//!   not empty, a result with more nodes than [`NODE_LIMIT`], and a result or
//!   a store the harness cannot read are failures of the harness:
//!   [`HARNESS_FAILURE`], and no frame.

use std::cell::Cell as Flag;
use std::convert::Infallible;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::num::{NonZeroU64, NonZeroUsize};
use std::ops::Range;

use vibra_host::driver::{
    Acquire, Action, Completion, Driver, DriverIdentity, Gate, Measured, Progress,
    Resolved, ResourceId,
};
use vibra_host::exit::StatusTarget;
use vibra_host::launch::{Dispatch, Observation, Watched, document, observed};
use vibra_host::recipe::{BindingPlan, Provider};
use vibra_host::root_data::{
    Frame, FrameDiagnostic, FrameFailure, NoHost, RootCounters, RootEnding, RootKind,
    RootRecord, TestEnding, TestInput, TestReport, TestTable, encode_frame,
};
use vibra_host::world::{HostWorld, Output, WorldDriver, decode_world};
use vibra_ir::arena::tree::{Node, Tree, TypeRow};
use vibra_ir::authority::HostContext;
use vibra_ir::authority::{
    Entered, Entry, GrantToken, HostErrorCase, HostOk, HostReply,
};
use vibra_ir::external::host::{HostOp, HostType, host_row};
use vibra_ir::{SourceOrigin, Trap};
use vibra_nexus::entry::{Root, Rooted, Run};
use vibra_nexus::tree::{NODE_LIMIT, WalkError, walk};
use vibra_nexus::{Context, Stats, UNBOUNDED};

use crate::abi::VibraProgram;
use crate::admission::{Image, admit, admit_root};
use crate::generated::Generated;
use crate::launcher::{
    Ended, Exit, Left, SYSTEM_MEMORY_LIMIT, exit_status, launch_admitted, refused,
    write_line,
};
use crate::routines::ROUTINES;

/// The status of the harness for a failure of its own: none of the four
/// statuses of an executable's endings. The harness writes no document with it,
/// so no reader takes it for an application code.
pub const HARNESS_FAILURE: i32 = StatusTarget::HOST.harness_failure();

/// The most bytes of standard input the harness reads for a world.
pub const MAX_WORLD: u64 = 64 * 1024 * 1024;

thread_local! {
    /// The calls of each routine on this thread since a run began, by its
    /// position in [`ROUTINES`]. A run is on one thread, and each run of an
    /// entry begins at zero.
    static CALLS: [Flag<u64>; ROUTINES.len()] =
        const { [const { Flag::new(0) }; ROUTINES.len()] };
}

/// Counts a call of the routine at `position` in [`ROUTINES`]. It is never
/// inlined, so that an archive that counts has its symbol and one that does not
/// has none.
#[inline(never)]
pub(crate) fn count_routine(position: usize) {
    CALLS.with(|calls| {
        if let Some(count) = calls.get(position) {
            count.set(count.get().saturating_add(1));
        }
    });
}

/// The calls counted on this thread, by position, and none from now on.
fn take_calls() -> [u64; ROUTINES.len()] {
    CALLS.with(|calls| std::array::from_fn(|at| calls.get(at).map_or(0, Flag::take)))
}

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
    /// The calls of each routine, by its position in [ROUTINES].
    calls: [u64; ROUTINES.len()],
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
        take_calls();
        let entered = self.run.enter_in_at(&mut ctx, bindings, first_invocation);
        self.counters = Some(Counters {
            stats: ctx.stats(),
            peak: ctx.peak_size(),
            live: ctx.live_size(),
            calls: take_calls(),
        });
        Ok(entered)
    }
}

/// The line of the counters, of the routines that were called, each as its name
/// and its calls, and of the dispatches, each as its operation, its ordinal, and
/// its room.
fn counted(counters: Option<Counters>, dispatches: &[Dispatch]) -> String {
    let routines = counters
        .iter()
        .flat_map(|counters| ROUTINES.iter().zip(counters.calls))
        .filter(|(_, calls)| *calls > 0)
        .map(|(routine, calls)| format!("{} {calls}", routine.name))
        .collect::<Vec<_>>()
        .join(", ");
    let counters = counters.map_or_else(
        || "the entry did not run".to_owned(),
        |Counters {
             stats, peak, live, ..
         }| {
            format!(
                "yields {}, charged {}, peak frames {}, tail transfers {}, peak live \
                 {peak}, live {live}",
                stats.yields, stats.charged, stats.max_depth, stats.tail_transfers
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
    format!("counters: {counters}; routines: [{routines}]; dispatches: [{dispatches}]")
}

/// The `harness` profile on the driver `driver` builds, whose program wrote
/// what `output` reads of it. Writes the document of the ending to `stdout`,
/// when it has one, and the counters to `stderr`.
///
/// # Safety
///
/// As [`launch`](crate::launch).
pub unsafe fn run_harness<D: Driver>(
    program: *const VibraProgram,
    controls: (u64, u64),
    driver: impl FnOnce(&BindingPlan) -> D,
    output: impl FnOnce(&D) -> Output<'_>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Exit {
    // SAFETY: forwarded; the caller's contract is that of admission.
    match unsafe { admit(program) } {
        Ok(program) => run_admitted(
            &Generated::new(program),
            controls,
            driver,
            output,
            stdout,
            stderr,
        ),
        Err(refusal) => refused(refusal, stderr),
    }
}

/// [`run_harness`] after admission.
fn run_admitted<D: Driver>(
    program: &Generated,
    (quota, limit): (u64, u64),
    driver: impl FnOnce(&BindingPlan) -> D,
    output: impl FnOnce(&D) -> Output<'_>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Exit {
    let mut counting = None;
    let Ended { exit, left } = launch_admitted(
        program,
        driver,
        |program| Watched {
            entry: counting.insert(Counted {
                run: program.entry(quota, limit),
                counters: None,
            }),
            dispatches: Vec::new(),
        },
        stderr,
    );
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

/// A way the driver of a controlled run misbehaves.
#[derive(Clone, Copy, Debug)]
enum Fault {
    /// The action runs, and its reply is of another type than the row's.
    WrongReply,
    /// The action runs, and the driver does not know whether it did.
    OutcomeUnknown,
}

impl Fault {
    /// The fault's name in the control `driver`, and in the log.
    const fn name(self) -> &'static str {
        match self {
            Self::WrongReply => "wrongReply",
            Self::OutcomeUnknown => "outcomeUnknown",
        }
    }

    /// `completion` of a call of `op` as this fault leaves it. `None` for a
    /// call that did not complete: the driver has no reply to spoil.
    fn spoil(self, op: HostOp, completion: &Completion) -> Option<Completion> {
        let Completion::Completed { progress, .. } = completion else {
            return None;
        };
        Some(match self {
            Self::WrongReply => Completion::Completed {
                reply: HostReply::Ok(match op.row().ok {
                    HostType::Void => HostOk::U64(0),
                    _ => HostOk::Void,
                }),
                progress: *progress,
            },
            Self::OutcomeUnknown => Completion::Completed {
                reply: HostReply::Err(HostErrorCase::new(
                    op.row().error,
                    "outcomeUnknown",
                )?),
                progress: Progress {
                    input: Measured::Uncertain,
                    output: Measured::Uncertain,
                },
            },
        })
    }
}

/// What the control `driver` asks: a fault at the call of an operation with
/// this number, or none.
#[derive(Clone, Copy, Debug)]
struct DriverControl {
    fault: Option<(Fault, HostOp, NonZeroU64)>,
}

impl DriverControl {
    /// The control `value` spells, if it spells one.
    fn parse(value: &str) -> Option<Self> {
        if value == "observed" {
            return Some(Self { fault: None });
        }
        let (name, call) = value.split_once(':')?;
        let (symbol, number) = call.split_once(':')?;
        let fault = [Fault::WrongReply, Fault::OutcomeUnknown]
            .into_iter()
            .find(|fault| fault.name() == name)?;
        let call = number.parse::<NonZeroU64>().ok()?;
        // One spelling: no sign and no leading zero.
        (call.to_string() == number).then_some(())?;
        Some(Self {
            fault: Some((fault, host_row(symbol)?.op, call)),
        })
    }
}

/// The driver of a world that writes down what reaches it, and that misbehaves
/// at the call its control names. It repeats nothing and holds nothing back:
/// a second submission is a second line of the log.
#[derive(Debug)]
struct ControlledDriver<'l> {
    world: WorldDriver,
    control: DriverControl,
    /// The calls of the operation the control names.
    calls: u64,
    log: &'l mut Vec<String>,
}

impl ControlledDriver<'_> {
    fn output(&self) -> Output<'_> {
        self.world.output()
    }
}

impl Driver for ControlledDriver<'_> {
    fn identity(&self, provider: Provider) -> Option<DriverIdentity> {
        self.world.identity(provider)
    }

    fn acquire(&mut self, provider: Provider, resource: &Resolved) -> Acquire {
        let acquired = self.world.acquire(provider, resource);
        let how = match &acquired {
            Acquire::Acquired(ResourceId(held)) => held.to_string(),
            Acquire::Refused => "refused".to_owned(),
            Acquire::Failed(_) => "failed".to_owned(),
        };
        self.log.push(format!("acquire {} {how}", provider.atom()));
        acquired
    }

    fn release(&mut self, resource: ResourceId) -> Result<(), String> {
        self.log.push(format!("release {}", resource.0));
        self.world.release(resource)
    }

    fn call(
        &mut self,
        resource: ResourceId,
        action: &Action<'_>,
        gate: &mut dyn Gate,
    ) -> Completion {
        let completion = self.world.call(resource, action, gate);
        let mut line = format!("call {} {}", action.op.symbol(), resource.0);
        let spoiled = self
            .control
            .fault
            .filter(|(_, op, _)| *op == action.op)
            .and_then(|(fault, op, call)| {
                self.calls = self.calls.saturating_add(1);
                let spoiled = (self.calls == call.get())
                    .then(|| fault.spoil(op, &completion))
                    .flatten()?;
                line.push(' ');
                line.push_str(fault.name());
                Some(spoiled)
            });
        self.log.push(line);
        spoiled.unwrap_or(completion)
    }
}

/// What the arguments ask of a run.
struct Controls {
    quota: u64,
    limit: u64,
    /// The bytes of the native stack, or that of the process's first thread.
    stack: Option<NonZeroUsize>,
    /// The driver over that of the world, or that of the world alone.
    driver: Option<DriverControl>,
}

/// The controls the arguments give, or what is wrong with them.
fn controls(arguments: &[OsString]) -> Result<Controls, String> {
    let is_named = |argument: &OsString| argument.to_string_lossy().contains('=');
    let (quota, limit, named) = match arguments {
        [quota, limit, rest @ ..] if !is_named(limit) => (quota, Some(limit), rest),
        [quota, rest @ ..] => (quota, None, rest),
        [] => return Err("expected a quota".to_owned()),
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
    let mut controls = Controls {
        quota,
        limit,
        stack: None,
        driver: None,
    };
    let mut given = Vec::new();
    for argument in named {
        let Some((name, value)) =
            argument.to_str().and_then(|text| text.split_once('='))
        else {
            return Err(format!(
                "expected a quota, an optional limit and then `name=value`, \
                 got {argument:?}"
            ));
        };
        if given.contains(&name) {
            return Err(format!("the control `{name}` is given twice"));
        }
        given.push(name);
        match name {
            "stack" => {
                let bytes = value.parse().map_err(|_| {
                    format!("the stack {value:?} is no number of bytes above zero")
                })?;
                controls.stack = Some(bytes);
            }
            "driver" => {
                let driver = DriverControl::parse(value).ok_or_else(|| {
                    format!("the driver control {value:?} names no fault at a call")
                })?;
                controls.driver = Some(driver);
            }
            _ => return Err(format!("unknown control `{name}`")),
        }
    }
    Ok(controls)
}

/// Writes why the harness ran no program, and answers its own status.
fn failed(stderr: &mut dyn Write, reason: &str) -> i32 {
    write_line(stderr, &format!("the harness ran no program: {reason}"));
    HARNESS_FAILURE
}

/// Runs `launch`, a [`launch_harness`] of `arguments`, on a thread with the
/// stack their control `stack` asks for, and answers its status. Without that
/// control, or with arguments [`launch_harness`] refuses, it runs on the
/// caller's thread. A stack the system does not give is a failure of the
/// harness, and `launch` does not run.
pub fn on_stack(
    arguments: &[OsString],
    stderr: &mut dyn Write,
    launch: impl FnOnce() -> i32 + Send,
) -> i32 {
    let Ok(Controls {
        stack: Some(bytes), ..
    }) = controls(arguments)
    else {
        return launch();
    };
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().stack_size(bytes.get());
        match thread.spawn_scoped(scope, launch) {
            Ok(running) => running
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            Err(error) => failed(
                stderr,
                &format!("no thread with a stack of {bytes} bytes: {error}"),
            ),
        }
    })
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

/// Standalone probes take no input. A corpus run carries its trace identity
/// and a bounded world document. Neither can select a function or a driver.
fn test_input(input: &mut dyn Read) -> Result<TestInput, String> {
    let mut bytes = Vec::new();
    input
        .take(MAX_WORLD + 1025)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.is_empty() {
        return Ok(TestInput::default());
    }
    let mut fields = bytes.splitn(5, |b| *b == b'\n');
    let mut field = || {
        fields
            .next()
            .and_then(|s| std::str::from_utf8(s).ok())
            .filter(|s| !s.is_empty() && s.len() <= 256)
            .ok_or_else(|| "invalid test input".to_owned())
    };
    if field()? != "@testInput.v1" {
        return Err("invalid test input version".into());
    }
    let revision = field()?.to_owned();
    let package = field()?.to_owned();
    let version = field()?.to_owned();
    let world = read_world(&mut fields.next().unwrap_or_default())?;
    Ok(TestInput {
        world,
        header: Some(vibra_host::trace::TraceHeader {
            revision,
            target: None,
            library: vibra_host::trace::StdlibIdentity { package, version },
        }),
    })
}

/// Holds the standard input of a root empty.
fn no_input(input: &mut dyn Read) -> Result<(), String> {
    let mut first = [0_u8; 1];
    match input.read(&mut first) {
        Ok(0) => Ok(()),
        Ok(_) => Err("a root reads no input, and the standard input holds some".into()),
        Err(error) => Err(format!("the standard input cannot be read: {error}")),
    }
}

/// How the run of one root function ended, as a frame reports it.
enum Ending {
    Invalid(FrameDiagnostic),
    /// It returned this tree.
    Returned(Tree, Vec<TypeRow>),
    /// An assertion did not hold.
    Failed(FrameFailure),
    /// A defect trap.
    Trap(FrameDiagnostic),
    /// Memory exhaustion.
    MemoryExhausted,
    Reductions,
}

/// Runs the root function `function` of `image` in a context of its own that
/// admits `limit` bytes, with `quota` checkpoints for one call of the
/// dispatcher, on the host supplied by the root runner. Writes the diagnostic
/// of an ending that is no return to `stderr`, after the number of the test
/// `test` when the root is one of a test table.
///
/// # Errors
///
/// What the harness cannot report of the run.
fn run_function(
    image: &Image,
    function: u32,
    (quota, limit): (u64, u64),
    test: Option<(usize, GrantToken)>,
    host: &mut dyn HostContext,
    stderr: &mut dyn Write,
) -> Result<(Ending, RootCounters), String> {
    let (name, prefix) = test.map_or_else(
        || ("the root".to_owned(), String::new()),
        |(test, _)| (format!("test {test}"), format!("test {test}: ")),
    );
    let root = Root {
        code: image,
        function,
        slots: image.slots_of(function),
        quota,
        globals: u32::try_from(image.globals.len()).unwrap_or(u32::MAX),
        origins: &image.origins,
        types: &image.types,
        implementations: &image.implementations,
    };
    let mut ctx = Context::new(limit, image.globals.len(), host);
    if let Some((_, token)) = test {
        ctx.bind_world(token);
    }
    let located = |origin: &Option<SourceOrigin>| {
        origin.as_ref().map_or_else(String::new, |origin| {
            let Range { start, end } = origin.span().into();
            format!(" {}:{start}..{end}", origin.source_id())
        })
    };
    let ending = match root.enter_in(&mut ctx) {
        Rooted::Returned(cell) => {
            let tree = walk(ctx.store(), cell, NODE_LIMIT);
            let dropped = ctx.store().drop_cell(cell);
            match (tree, dropped) {
                (Ok(tree), Ok(())) => {
                    let leaves = tree.nodes().iter().filter_map(|node| match node {
                        Node::Type { index } => Some(*index),
                        _ => None,
                    });
                    let rows = ctx.types().reached(leaves);
                    Ending::Returned(tree, rows)
                }
                (Err(WalkError::Limit), _) => {
                    return Err(format!(
                        "the result of {name} has more than {NODE_LIMIT} nodes"
                    ));
                }
                _ => {
                    return Err(format!(
                        "the result of {name} is no value of the store"
                    ));
                }
            }
        }
        Rooted::Invalid(origin) => Ending::Invalid(FrameDiagnostic::conflict(origin)),
        Rooted::Failed {
            row,
            origin,
            operands,
        } => {
            write_line(
                stderr,
                &format!(
                    "{prefix}`{}` did not hold{}",
                    row.symbol(),
                    located(&origin)
                ),
            );
            // The rows of the types the context interned that the operands'
            // descriptors name, so that the reader names every held type.
            let leaves = operands
                .iter()
                .flat_map(|(expected, actual)| [expected, actual])
                .flat_map(Tree::nodes)
                .filter_map(|node| match node {
                    Node::Type { index } => Some(*index),
                    _ => None,
                });
            let types = ctx.types().reached(leaves);
            Ending::Failed(FrameFailure {
                row,
                origin,
                operands,
                types,
            })
        }
        Rooted::Trap {
            trap,
            origin,
            message,
        } => {
            write_line(
                stderr,
                &format!("{prefix}{} {message}{}", trap.atom(), located(&origin)),
            );
            Ending::Trap(FrameDiagnostic::trap(trap, origin))
        }
        Rooted::Reductions => Ending::Reductions,
        Rooted::MemoryExhausted => {
            write_line(
                stderr,
                &format!(
                    "{prefix}{} the root exhausted its memory",
                    FrameDiagnostic::memory_exhausted().code.as_atom()
                ),
            );
            Ending::MemoryExhausted
        }
    };
    let stats = ctx.stats();
    let retained = ctx
        .retained()
        .map_err(|_| format!("the module values of {name} cannot be measured"))?;
    let counters = RootCounters {
        yields: stats.yields,
        peak_frames: u64::try_from(stats.max_depth).unwrap_or(u64::MAX),
        tail_transfers: stats.tail_transfers,
        peak_live: ctx.peak_size(),
        live: ctx.live_size(),
        retained: retained.saturating_add(stats.type_bytes),
    };
    Ok((ending, counters))
}

/// Runs the root `image` holds, with `quota` checkpoints for one call of the
/// dispatcher and in contexts that admit `limit` bytes. An expression has
/// no host. A fresh broker over the input world runs each test of
/// a test table in a context of its own, in the order of the table, whatever
/// the test before it did. Writes the frame of the run to `stdout` and
/// answers the status of its ending.
///
/// # Errors
///
/// What the harness cannot report of a run, which then has no frame.
fn run_root(
    image: &Image,
    record: &RootRecord,
    input: &TestInput,
    controls: (u64, u64),
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Result<i32, String> {
    let frame = match record.root {
        RootKind::Expression => {
            let (ending, counters) =
                run_function(image, image.entry, controls, None, &mut NoHost, stderr)?;
            let (ending, diagnostics, payload, types) = match ending {
                Ending::Returned(tree, rows) => {
                    (RootEnding::Returned, Vec::new(), Some(tree), rows)
                }
                // An assertion runs only in the body of a test, as the
                // interpreter decides: elsewhere it is a defect.
                Ending::Reductions | Ending::Invalid(_) => {
                    return Err("test-only ending outside test".into());
                }
                Ending::Failed(FrameFailure { origin, .. }) => (
                    RootEnding::Trap,
                    vec![FrameDiagnostic::trap(Trap::InvalidCheckedProgram, origin)],
                    None,
                    Vec::new(),
                ),
                Ending::Trap(diagnostic) => {
                    (RootEnding::Trap, vec![diagnostic], None, Vec::new())
                }
                Ending::MemoryExhausted => (
                    RootEnding::MemoryExhausted,
                    vec![FrameDiagnostic::memory_exhausted()],
                    None,
                    Vec::new(),
                ),
            };
            Frame {
                root: record.root,
                ending,
                diagnostics,
                counters,
                dispatches: Vec::new(),
                payload,
                types,
                tests: None,
            }
        }
        RootKind::Test => {
            let mut reports = Vec::with_capacity(record.tests.len());
            for (index, function) in record.tests.iter().enumerate() {
                reports.push(input.run(
                    |broker| broker.test_root(),
                    std::convert::identity,
                    |host, token| {
                        let (ending, counters) = run_function(
                            image,
                            *function,
                            controls,
                            Some((index, token)),
                            host,
                            stderr,
                        )?;
                        let (ending, diagnostics, failure) = match ending {
                            Ending::Invalid(d) => (TestEnding::Invalid, vec![d], None),
                            Ending::Returned(..) => {
                                (TestEnding::Passed, Vec::new(), None)
                            }
                            Ending::Failed(failure) => {
                                (TestEnding::Failed, Vec::new(), Some(failure))
                            }
                            Ending::Trap(diagnostic) => {
                                (TestEnding::Trap, vec![diagnostic], None)
                            }
                            Ending::Reductions => (
                                TestEnding::Reductions,
                                vec![FrameDiagnostic::reductions()],
                                None,
                            ),
                            Ending::MemoryExhausted => (
                                TestEnding::MemoryExhausted,
                                vec![FrameDiagnostic::memory_exhausted()],
                                None,
                            ),
                        };
                        Ok(TestReport {
                            trace: None,
                            ending,
                            diagnostics,
                            counters,
                            dispatches: Vec::new(),
                            failure,
                        })
                    },
                )?);
            }
            Frame {
                root: record.root,
                ending: RootEnding::Returned,
                diagnostics: Vec::new(),
                counters: RootCounters::default(),
                dispatches: Vec::new(),
                payload: None,
                types: Vec::new(),
                tests: Some(TestTable {
                    table: record.tests.clone(),
                    reports,
                }),
            }
        }
    };
    // As for a document: nothing else would flush the frame.
    let _ = writeln!(stdout, "{}", encode_frame(&frame)).and_then(|()| stdout.flush());
    Ok(frame.ending.status())
}

/// Runs `program` under the controls `arguments` give, and answers the status
/// of the process: a program in the world `stdin` holds, an expression root
/// with an empty `stdin`, and a test table with its test input. `stdin` is
/// read only after admission. `arguments` are those of the process without the
/// path of the executable. It runs on the caller's stack: [`on_stack`] gives it
/// the one `arguments` ask for.
///
/// # Safety
///
/// As [`launch`](crate::launch).
pub unsafe fn launch_harness(
    program: *const VibraProgram,
    arguments: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i32 {
    let (controls, control) = match controls(arguments) {
        Ok(Controls {
            quota,
            limit,
            driver,
            ..
        }) => ((quota, limit), driver),
        Err(reason) => return failed(stderr, &reason),
    };
    // SAFETY: forwarded; the caller's contract is that of admission.
    let program = match unsafe { admit_root(program) } {
        // SAFETY: as above.
        Ok(None) => unsafe { admit(program) },
        Ok(Some((image, record))) => {
            if control.is_some() {
                return failed(stderr, "a root has no driver to control");
            }
            let input = match record.root {
                RootKind::Expression => no_input(stdin).map(|()| TestInput::default()),
                RootKind::Test => test_input(stdin),
            };
            let ran = input.and_then(|input| {
                run_root(&image, &record, &input, controls, stdout, stderr)
            });
            return ran.unwrap_or_else(|reason| failed(stderr, &reason));
        }
        Err(refusal) => Err(refusal),
    };
    let program = match program {
        Ok(program) => Generated::new(program),
        Err(refusal) => return exit_status(&refused(refusal, stderr)),
    };
    let world = match read_world(stdin) {
        Ok(world) => world,
        Err(reason) => return failed(stderr, &reason),
    };
    let world = WorldDriver::new(&world);
    let Some(control) = control else {
        return exit_status(&run_admitted(
            &program,
            controls,
            |_| world,
            WorldDriver::output,
            stdout,
            stderr,
        ));
    };
    let mut log = Vec::new();
    let exit = run_admitted(
        &program,
        controls,
        |_| ControlledDriver {
            world,
            control,
            calls: 0,
            log: &mut log,
        },
        ControlledDriver::output,
        stdout,
        stderr,
    );
    write_line(stderr, &format!("driver: [{}]", log.join(", ")));
    exit_status(&exit)
}

/// The mark of the `harness` archive, as `entry::vibra_archive_system` is of the
/// other: a build looks for its name in the symbol table of an archive.
#[cfg(not(feature = "library"))]
#[allow(non_upper_case_globals)]
#[unsafe(no_mangle)]
pub static vibra_archive_harness: u8 = 0;
