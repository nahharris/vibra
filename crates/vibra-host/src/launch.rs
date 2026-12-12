//! One launch sequence for checked targets and one observation writer,
//! including for commands that end before admission.

use std::convert::Infallible;

use vibra_ir::authority::{
    Entered, Entry, GrantToken, HostCompletion, HostContext, HostFault, HostRequest,
    Issued, NarrowRequest, Narrowed, Receipt,
};
use vibra_ir::external::host::{HostOp, TestWorldOp};
use vibra_ir::{Row, SourceOrigin, Trap, Value};
use vibra_syntax::span_record;

use crate::broker::Context;
use crate::driver::Driver;
use crate::recipe::BindingPlan;
use crate::startup::{self, AdmissionRefusal, EntryShape, StartupRecord};
use crate::trace::{self, AuditTrace, TraceHeader};

/// The checked inputs for one admission.
#[derive(Debug)]
pub struct Launch<'p> {
    /// The target's recipes.
    pub plan: &'p BindingPlan,
    /// The entry's row and grant parameters.
    pub shape: &'p EntryShape,
    /// The target's effects.
    pub ceiling: &'p Row,
    /// The identities of the run.
    pub header: TraceHeader,
}

/// Where the launch stopped.
#[derive(Debug, PartialEq, Eq)]
pub enum Ending<O> {
    /// Nothing acquired.
    Refused(AdmissionRefusal),
    /// The broker faulted before the entry ran.
    StartupFault(HostFault),
    /// A leaf stopped startup.
    StartupFailed,
    /// The program ended.
    Entered(Entered),
    /// The executor stopped for its own reason.
    Other(O),
}

/// A finished launch, after release.
#[derive(Debug, PartialEq, Eq)]
pub struct Launched<O> {
    /// Why the launch ended.
    pub ending: Ending<O>,
    /// The processed leaves, including release status.
    pub record: StartupRecord,
    /// All committed events.
    pub trace: AuditTrace,
    /// Release failures for the tool's log.
    pub log: Vec<String>,
}

/// Admit before acquisition, then release exactly once on every ending.
#[must_use]
pub fn launch<D: Driver, E: Entry>(
    launch: &Launch<'_>,
    driver: &mut D,
    entry: &mut E,
) -> Launched<E::Other> {
    let admission =
        match startup::admit(launch.plan, launch.shape, launch.ceiling, driver) {
            Ok(admission) => admission,
            Err(refusal) => {
                return Launched {
                    ending: Ending::Refused(refusal),
                    record: StartupRecord::not_started(),
                    trace: AuditTrace::new(launch.header.clone()),
                    log: Vec::new(),
                };
            }
        };
    let mut context = Context::new(driver, launch.header.clone());
    let mut started = startup::start(admission, &mut context);
    let ending = if let Some(fault) = started.fault.take() {
        Ending::StartupFault(fault)
    } else if let Some(bindings) = started.bindings.take() {
        let bindings = bindings
            .into_iter()
            .map(|(leaf, token)| (leaf.to_string(), token))
            .collect::<Vec<_>>();
        match entry.enter(&bindings, started.next_invocation, started.context()) {
            Ok(entered) => Ending::Entered(entered),
            Err(other) => Ending::Other(other),
        }
    } else {
        Ending::StartupFailed
    };
    let released = startup::release(started);
    Launched {
        ending,
        record: released.record,
        trace: context.trace().clone(),
        log: released.failures.iter().map(ToString::to_string).collect(),
    }
}

/// The format atom of the observation.
pub const TARGET_RUN_FORMAT: &str = "@targetRun.v2";

/// The `@command.*` result of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommandResult {
    /// `@command.ok`: the entry returned `ExitCode` zero.
    Ok,
    /// `@command.diagnostics`: static diagnostics prevent admission.
    Diagnostics,
    /// `@command.invalidInput`: no target, or a target that is no binary
    /// target, was selected.
    InvalidInput,
    /// `@command.operationalFailure`: a startup failure, memory exhaustion,
    /// or a tool failure.
    OperationalFailure,
    /// `@command.unavailable`: a form or a driver this toolchain does not
    /// have.
    Unavailable,
    /// `@command.trap`: a defect trap.
    Trap,
    /// `@command.programFailed`: the entry returned a non-zero `ExitCode`.
    ProgramFailed,
}

impl CommandResult {
    /// The atom.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Ok => "@command.ok",
            Self::Diagnostics => "@command.diagnostics",
            Self::InvalidInput => "@command.invalidInput",
            Self::OperationalFailure => "@command.operationalFailure",
            Self::Unavailable => "@command.unavailable",
            Self::Trap => "@command.trap",
            Self::ProgramFailed => "@command.programFailed",
        }
    }
}

/// The defect trap that ended a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrapRecord {
    /// The trap.
    pub trap: Trap,
    /// The source origin of the trapping operation, when one is known.
    pub origin: Option<SourceOrigin>,
}

/// The result, application code, and trap of a shared ending.
#[must_use]
pub fn observed(
    ending: &Ending<Infallible>,
) -> (CommandResult, Option<u8>, Option<TrapRecord>) {
    match ending {
        Ending::Refused(AdmissionRefusal::Unavailable(_)) => {
            (CommandResult::Unavailable, None, None)
        }
        Ending::Refused(
            AdmissionRefusal::InvalidPlan(_)
            | AdmissionRefusal::Nonconforming(_)
            | AdmissionRefusal::OutsideCeiling(_),
        )
        | Ending::StartupFailed
        | Ending::StartupFault(HostFault::MemoryExhausted)
        | Ending::Entered(Entered::MemoryExhausted) => {
            (CommandResult::OperationalFailure, None, None)
        }
        Ending::StartupFault(
            HostFault::InvalidHostValue(_) | HostFault::ConflictingFixture(_),
        ) => (
            CommandResult::Trap,
            None,
            Some(TrapRecord {
                trap: Trap::InvalidHostValue,
                origin: None,
            }),
        ),
        Ending::Entered(Entered::Trap { trap, origin, .. }) => (
            CommandResult::Trap,
            None,
            Some(TrapRecord {
                trap: *trap,
                origin: origin.clone(),
            }),
        ),
        Ending::Entered(Entered::Returned(code)) => (
            if *code == 0 {
                CommandResult::Ok
            } else {
                CommandResult::ProgramFailed
            },
            Some(*code),
            None,
        ),
        Ending::Other(never) => match *never {},
    }
}

/// The parts of one `@targetRun.v2` document.
#[derive(Debug)]
pub struct Observation<'a> {
    /// The command result.
    pub result: CommandResult,
    /// The code, only on return.
    pub application_code: Option<u8>,
    /// The program's standard output.
    pub stdout: &'a [u8],
    /// The program's standard error.
    pub stderr: &'a [u8],
    /// The final startup record.
    pub startup: &'a StartupRecord,
    /// The defect, if any.
    pub trap: Option<&'a TrapRecord>,
    /// The complete audit trace.
    pub trace: &'a AuditTrace,
}

/// The canonical text of a target run.
#[must_use]
pub fn document(observation: &Observation<'_>) -> String {
    let mut fields = vec![
        format!("format: {TARGET_RUN_FORMAT}"),
        format!("result: {}", observation.result.as_atom()),
    ];
    if let Some(code) = observation.application_code {
        fields.push(format!("applicationCode: {code}u8"));
    }
    fields.push(format!("stdout: {}", bytes_record(observation.stdout)));
    fields.push(format!("stderr: {}", bytes_record(observation.stderr)));
    let failed = observation
        .startup
        .failure
        .as_ref()
        .map(|failure| (&failure.binding, failure.code));
    let startup = observation
        .startup
        .bindings
        .iter()
        .map(|binding| {
            let failure = failed
                .filter(|(leaf, _)| **leaf == binding.name)
                .map(|(_, code)| format!(" failure: {}", code.atom()))
                .unwrap_or_default();
            format!(
                "{{binding: {} status: @{}{failure}}}",
                binding.name,
                binding.status.spelling()
            )
        })
        .collect::<Vec<_>>();
    fields.push(format!("startup: [{}]", startup.join(" ")));
    if let Some(trap) = observation.trap {
        let origin = trap
            .origin
            .as_ref()
            .map(|origin| {
                format!(
                    " origin: {}",
                    span_record(origin.source_id(), origin.span())
                )
            })
            .unwrap_or_default();
        fields.push(format!(
            "trap: {{trapCode: {}{origin}}}",
            trap.trap.code().as_atom()
        ));
    }
    fields.push(format!("auditTrace: {}", trace::encode(observation.trace)));
    format!("{{{}}}", fields.join(" "))
}

/// A bytes record: `{kind: @bytes values: [...]}`.
fn bytes_record(bytes: &[u8]) -> String {
    let values = bytes
        .iter()
        .map(|byte| format!("{byte}u8"))
        .collect::<Vec<_>>();
    format!("{{kind: @bytes values: [{}]}}", values.join(" "))
}

/// One call of the dispatch boundary, whether accepted or refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dispatch {
    /// The requested operation.
    pub op: HostOp,
    /// The invocation ordinal.
    pub invocation: u64,
    /// The executor's remaining room for the result.
    pub room: u64,
}

/// Record dispatches by the entry, excluding reads during startup.
#[derive(Debug)]
pub struct Watched<'e, E> {
    /// The executor to run.
    pub entry: &'e mut E,
    /// Every dispatch, in call order.
    pub dispatches: Vec<Dispatch>,
}

impl<E: Entry> Entry for Watched<'_, E> {
    type Other = E::Other;

    fn enter(
        &mut self,
        bindings: &[(String, Option<GrantToken>)],
        first_invocation: u64,
        host: &mut dyn HostContext,
    ) -> Result<Entered, Self::Other> {
        self.entry.enter(
            bindings,
            first_invocation,
            &mut Recording {
                host,
                dispatches: &mut self.dispatches,
            },
        )
    }
}

struct Recording<'a> {
    host: &'a mut dyn HostContext,
    dispatches: &'a mut Vec<Dispatch>,
}

impl HostContext for Recording<'_> {
    fn host(&mut self, request: HostRequest<'_>) -> Result<HostCompletion, HostFault> {
        self.dispatches.push(Dispatch {
            op: request.op,
            invocation: request.invocation,
            room: request.room,
        });
        self.host.host(request)
    }

    fn commit(&mut self, receipt: Receipt) -> Result<(), HostFault> {
        self.host.commit(receipt)
    }

    fn narrow(&mut self, request: NarrowRequest<'_>) -> Result<Narrowed, HostFault> {
        self.host.narrow(request)
    }

    fn test_world(
        &mut self,
        op: TestWorldOp,
        world: GrantToken,
        arguments: &[Value],
        invocation: u64,
    ) -> Result<Issued, HostFault> {
        self.host.test_world(op, world, arguments, invocation)
    }
}
