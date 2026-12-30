//! One launch sequence for checked targets, one diagnostic for each of its
//! endings, and one observation writer, including for commands that end
//! before admission, with the one reader of what it writes beside it.

use std::convert::Infallible;

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_ir::authority::{
    Entered, Entry, GrantToken, HostCompletion, HostContext, HostFault, HostRequest,
    Issued, NarrowRequest, Narrowed, Receipt,
};
use vibra_ir::external::host::{HostOp, TestWorldOp};
use vibra_ir::{Row, SourceOrigin, Trap, Value};
use vibra_syntax::{
    FieldSchema, IntegerSuffix, RecordSchema, Schema, Slot, TypedNode, decode as read,
    parse_data, span_record,
};

use crate::broker::Context;
use crate::driver::Driver;
use crate::recipe::BindingPlan;
use crate::startup::{self, AdmissionRefusal, EntryShape, StartupRecord};
use crate::trace::{self, AuditTrace, Event, FailureCode, TraceHeader};
use crate::world::raw_field;

/// The checked inputs of one launch: what admission compares and what the
/// trace is headed with.
#[derive(Debug)]
pub struct LaunchInputs<'p> {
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
    inputs: &LaunchInputs<'_>,
    driver: &mut D,
    entry: &mut E,
) -> Launched<E::Other> {
    let admission =
        match startup::admit(inputs.plan, inputs.shape, inputs.ceiling, driver) {
            Ok(admission) => admission,
            Err(refusal) => {
                return Launched {
                    ending: Ending::Refused(refusal),
                    record: StartupRecord::not_started(),
                    trace: AuditTrace::new(inputs.header.clone()),
                    log: Vec::new(),
                };
            }
        };
    let mut context = Context::new(driver, inputs.header.clone());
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

/// The format atom of the observation. Only [`document`] writes it, and
/// only [`decode_target_run`] reads a document by it.
const TARGET_RUN_FORMAT: &str = "@targetRun.v2";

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
            HostFault::Reductions
            | HostFault::InvalidHostValue(_)
            | HostFault::ConflictingFixture(_),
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

/// The diagnostic of a shared ending: its code, its location, and its
/// message. `target` is the project's source and the span of the target's
/// name in it; `startup` is the record of the launch.
///
/// | Ending | Code | Location |
/// | --- | --- | --- |
/// | no driver for a provider | `@tool.unavailable` | the target's name |
/// | another refusal of admission | the refusal's | the target's name |
/// | memory exhaustion, at startup or in the entry | `@runtime.memoryExhausted` | `0..0`, no source |
/// | another fault of startup | `@runtime.invalidHostValue` | `0..0`, no source |
/// | a leaf stopped startup | `@grant.requiredUnavailable` or `@grant.acquisitionFailed` | the leaf's recipe in the project's source |
/// | a defect trap | the trap's | its origin, or `0..0` and no source without one |
///
/// A return has no diagnostic, and neither has a stopped startup whose
/// record names no leaf.
#[must_use]
pub fn diagnostic(
    ending: &Ending<Infallible>,
    startup: &StartupRecord,
    target: &SourceOrigin,
) -> Option<Diagnostic> {
    let at_start = ByteSpan::empty_at(0);
    let at_target = |code, message| {
        Diagnostic::new(code, target.span(), message).with_source_id(target.source_id())
    };
    Some(match ending {
        Ending::Refused(AdmissionRefusal::Unavailable(providers)) => {
            let providers = providers
                .iter()
                .map(|provider| provider.atom())
                .collect::<Vec<_>>();
            at_target(
                DiagnosticCode::ToolUnavailable,
                format!("no driver is available for {}", providers.join(", ")),
            )
        }
        Ending::Refused(refusal) => at_target(
            refusal.code(),
            format!("admission refused the checked target: {refusal:?}"),
        ),
        Ending::StartupFault(HostFault::MemoryExhausted) => Diagnostic::new(
            DiagnosticCode::RuntimeMemoryExhausted,
            at_start,
            "startup exhausted the memory of the broker",
        ),
        Ending::Entered(Entered::MemoryExhausted) => Diagnostic::new(
            DiagnosticCode::RuntimeMemoryExhausted,
            at_start,
            "the entry exhausted its memory",
        ),
        Ending::StartupFault(fault) => Diagnostic::new(
            DiagnosticCode::RuntimeInvalidHostValue,
            at_start,
            format!("a fault ended startup: {fault:?}"),
        ),
        Ending::StartupFailed => return startup_failure(startup, target),
        Ending::Entered(Entered::Returned(_)) => return None,
        Ending::Entered(Entered::Trap {
            trap,
            origin: Some(origin),
            message,
        }) => Diagnostic::new(trap.code(), origin.span(), message.clone())
            .with_source_id(origin.source_id()),
        Ending::Entered(Entered::Trap {
            trap,
            origin: None,
            message,
        }) => Diagnostic::new(trap.code(), at_start, message.clone()),
        Ending::Other(never) => match *never {},
    })
}

/// The diagnostic of the leaf that stopped startup, at its recipe in the
/// project's source, with the reason its `@startup` event gives.
fn startup_failure(
    record: &StartupRecord,
    target: &SourceOrigin,
) -> Option<Diagnostic> {
    let failure = record.failure.as_ref()?;
    let code = match failure.code {
        FailureCode::RequiredUnavailable => DiagnosticCode::GrantRequiredUnavailable,
        FailureCode::AcquisitionFailed => DiagnosticCode::GrantAcquisitionFailed,
    };
    let reason = record
        .events
        .iter()
        .find_map(|event| match event {
            Event::Startup(event) if event.binding == failure.binding => event
                .failure
                .as_ref()
                .map(|failure| failure.message.clone()),
            _ => None,
        })
        .unwrap_or_default();
    Some(
        Diagnostic::new(
            code,
            failure.span,
            format!("the leaf `{}` stopped startup: {reason}", failure.binding),
        )
        .with_source_id(target.source_id()),
    )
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
        format!("format = {TARGET_RUN_FORMAT}"),
        format!("result = {}", observation.result.as_atom()),
    ];
    if let Some(code) = observation.application_code {
        fields.push(format!("applicationCode = {code}u8"));
    }
    fields.push(format!("stdout = {}", bytes_record(observation.stdout)));
    fields.push(format!("stderr = {}", bytes_record(observation.stderr)));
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
                .map(|(_, code)| format!(" failure = {}", code.atom()))
                .unwrap_or_default();
            format!(
                "{{binding = {} status = @{}{failure}}}",
                binding.name,
                binding.status.spelling()
            )
        })
        .collect::<Vec<_>>();
    fields.push(format!("startup = [{}]", startup.join(" ")));
    if let Some(trap) = observation.trap {
        let origin = trap
            .origin
            .as_ref()
            .map(|origin| {
                format!(
                    " origin = {}",
                    span_record(origin.source_id(), origin.span())
                )
            })
            .unwrap_or_default();
        fields.push(format!(
            "trap = {{trapCode = {}{origin}}}",
            trap.trap.code().as_atom()
        ));
    }
    fields.push(format!("auditTrace = {}", trace::encode(observation.trace)));
    format!("{{{}}}", fields.join(" "))
}

/// A bytes record: `{kind: @bytes values: [...]}`.
fn bytes_record(bytes: &[u8]) -> String {
    let values = bytes
        .iter()
        .map(|byte| format!("{byte}u8"))
        .collect::<Vec<_>>();
    format!("{{kind = @bytes values = [{}]}}", values.join(" "))
}

/// One entry of the `startup` list of a decoded observation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedStartupEntry {
    /// The leaf's atom.
    pub binding: String,
    /// The status atom: `@released`, `@refused`, or `@failed`.
    pub status: String,
    /// The failure code atom, on the leaf that stopped startup.
    pub failure: Option<String>,
}

/// The `origin` of a decoded `trap` record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedOrigin {
    /// The portable source identity.
    pub source_id: String,
    /// The first byte of the span.
    pub start: u64,
    /// The byte after the span.
    pub end: u64,
}

/// A decoded `trap` record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedTrap {
    /// The trap code atom.
    pub trap_code: String,
    /// Where the defect is, when it has a place.
    pub origin: Option<DecodedOrigin>,
}

/// A `@targetRun.v2` document read back under its schema: the parts
/// [`document`] writes, as values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedTargetRun {
    /// The `@command.*` result atom.
    pub result: String,
    /// The code, only on return.
    pub application_code: Option<u8>,
    /// The program's standard output.
    pub stdout: Vec<u8>,
    /// The program's standard error.
    pub stderr: Vec<u8>,
    /// The processed leaves, in the order of the document.
    pub startup: Vec<DecodedStartupEntry>,
    /// The defect, if any.
    pub trap: Option<DecodedTrap>,
    /// The audit trace, decoded by [`trace::decode`].
    pub audit_trace: AuditTrace,
}

/// Reads a `@targetRun.v2` document: its own fields under the closed schema
/// of the observation, and its `auditTrace` by [`trace::decode`]. The result
/// is data: nothing decoded makes or restores a grant.
///
/// # Errors
///
/// What makes `bytes` no valid observation, as one line that names
/// `source_id`: the reader's diagnostics for the envelope or for the trace, a
/// `@released` leaf that carries a `failure`, or an origin that ends before
/// it starts.
pub fn decode_target_run(
    source_id: Option<&str>,
    bytes: &[u8],
) -> Result<DecodedTargetRun, String> {
    let label = source_id.unwrap_or("<observation>");
    let (document, diagnostics) =
        read(&target_run_schema(), source_id, bytes).into_parts();
    let Some(document) = document.filter(|_| diagnostics.is_empty()) else {
        return Err(format!(
            "`{label}` is not a valid target run observation: {}",
            format_diagnostics(&diagnostics)
        ));
    };

    let raw = parse_data(source_id, bytes);
    let Some(raw_root) = raw.value() else {
        return Err(format!(
            "`{label}` is not a valid VIBON document: {}",
            format_diagnostics(raw.diagnostics())
        ));
    };
    let Some(trace_node) = raw_field(raw_root, "auditTrace") else {
        return Err(format!("`{label}` is missing `auditTrace`"));
    };
    let trace_span = trace_node.span();
    let Some(trace_bytes) = bytes.get(trace_span.start()..trace_span.end()) else {
        return Err(format!("`{label}` has out-of-range `auditTrace` span"));
    };
    let audit_trace = trace::decode(source_id, trace_bytes).map_err(|diags| {
        format!(
            "`{label}` has an invalid `auditTrace`: {}",
            format_diagnostics(&diags)
        )
    })?;

    let root = document.root();
    let result = root
        .get("result")
        .and_then(TypedNode::as_atom)
        .ok_or_else(|| format!("`{label}` is missing `result`"))?
        .to_owned();
    let application_code = match root.get("applicationCode") {
        Some(node) => Some(decode_u8(node, label, "applicationCode")?),
        None => None,
    };
    let stdout = decode_bytes_record(
        root.get("stdout")
            .ok_or_else(|| format!("`{label}` is missing `stdout`"))?,
        label,
        "stdout",
    )?;
    let stderr = decode_bytes_record(
        root.get("stderr")
            .ok_or_else(|| format!("`{label}` is missing `stderr`"))?,
        label,
        "stderr",
    )?;
    let startup_nodes = root
        .get("startup")
        .and_then(TypedNode::as_list)
        .ok_or_else(|| format!("`{label}` is missing `startup`"))?;
    let mut startup = Vec::with_capacity(startup_nodes.len());
    for (index, entry) in startup_nodes.iter().enumerate() {
        let binding = entry
            .get("binding")
            .and_then(TypedNode::as_atom)
            .ok_or_else(|| format!("`{label}` startup[{index}] is missing `binding`"))?
            .to_owned();
        let status = entry
            .get("status")
            .and_then(TypedNode::as_atom)
            .ok_or_else(|| format!("`{label}` startup[{index}] is missing `status`"))?
            .to_owned();
        let failure = entry
            .get("failure")
            .and_then(TypedNode::as_atom)
            .map(str::to_owned);
        if status == "@released" && failure.is_some() {
            return Err(format!(
                "`{label}` startup[{index}]: a `@released` leaf cannot carry `failure`"
            ));
        }
        startup.push(DecodedStartupEntry {
            binding,
            status,
            failure,
        });
    }
    let trap = match root.get("trap") {
        Some(trap_node) => {
            let trap_code = trap_node
                .get("trapCode")
                .and_then(TypedNode::as_atom)
                .ok_or_else(|| format!("`{label}` trap is missing `trapCode`"))?
                .to_owned();
            let origin = match trap_node.get("origin") {
                Some(origin_node) => {
                    let source_id = origin_node
                        .get("sourceId")
                        .and_then(TypedNode::as_str)
                        .ok_or_else(|| {
                            format!("`{label}` trap.origin is missing `sourceId`")
                        })?
                        .to_owned();
                    let start = decode_u64(
                        origin_node.get("start").ok_or_else(|| {
                            format!("`{label}` trap.origin missing `start`")
                        })?,
                        label,
                        "trap.origin.start",
                    )?;
                    let end = decode_u64(
                        origin_node.get("end").ok_or_else(|| {
                            format!("`{label}` trap.origin missing `end`")
                        })?,
                        label,
                        "trap.origin.end",
                    )?;
                    if start > end {
                        return Err(format!(
                            "`{label}` trap.origin has `start` ({start}) > `end` ({end})"
                        ));
                    }
                    Some(DecodedOrigin {
                        source_id,
                        start,
                        end,
                    })
                }
                None => None,
            };
            Some(DecodedTrap { trap_code, origin })
        }
        None => None,
    };

    Ok(DecodedTargetRun {
        result,
        application_code,
        stdout,
        stderr,
        startup,
        trap,
        audit_trace,
    })
}

/// The closed schema of the observation's own fields. The trace is opaque
/// here: [`trace::decode`] reads it.
fn target_run_schema() -> Schema {
    Schema::new(
        TARGET_RUN_FORMAT,
        vec![
            FieldSchema::required(
                "result",
                Slot::AtomOf(vec![
                    "@command.ok",
                    "@command.diagnostics",
                    "@command.invalidInput",
                    "@command.operationalFailure",
                    "@command.unavailable",
                    "@command.trap",
                    "@command.programFailed",
                ]),
            ),
            FieldSchema::optional("applicationCode", Slot::Integer(IntegerSuffix::U8)),
            FieldSchema::required("stdout", bytes_record_slot()),
            FieldSchema::required("stderr", bytes_record_slot()),
            FieldSchema::required(
                "startup",
                Slot::list(Slot::Record(RecordSchema::new(vec![
                    FieldSchema::required("binding", Slot::Atom(None)),
                    FieldSchema::required(
                        "status",
                        Slot::AtomOf(vec!["@released", "@refused", "@failed"]),
                    ),
                    FieldSchema::optional(
                        "failure",
                        Slot::AtomOf(vec![
                            "@grant.requiredUnavailable",
                            "@grant.acquisitionFailed",
                        ]),
                    ),
                ]))),
            ),
            FieldSchema::optional(
                "trap",
                Slot::Record(RecordSchema::new(vec![
                    FieldSchema::required("trapCode", Slot::Atom(None)),
                    FieldSchema::optional(
                        "origin",
                        Slot::Record(RecordSchema::new(vec![
                            FieldSchema::required("sourceId", Slot::Str(None)),
                            FieldSchema::required(
                                "start",
                                Slot::Integer(IntegerSuffix::U64),
                            ),
                            FieldSchema::required(
                                "end",
                                Slot::Integer(IntegerSuffix::U64),
                            ),
                        ])),
                    ),
                ])),
            ),
            FieldSchema::required("auditTrace", Slot::Opaque),
        ],
    )
}

/// The slot of a bytes record: `{kind: @bytes values: [...]}`.
fn bytes_record_slot() -> Slot {
    Slot::Record(RecordSchema::new(vec![
        FieldSchema::required("kind", Slot::AtomOf(vec!["@bytes"])),
        FieldSchema::required("values", Slot::list(Slot::Integer(IntegerSuffix::U8))),
    ]))
}

/// The bytes of a decoded bytes record.
fn decode_bytes_record(
    node: &TypedNode,
    label: &str,
    field: &str,
) -> Result<Vec<u8>, String> {
    let values = node
        .get("values")
        .and_then(TypedNode::as_list)
        .ok_or_else(|| format!("`{label}` {field} is missing `values`"))?;
    let mut bytes = Vec::with_capacity(values.len());
    for element in values {
        bytes.push(decode_u8(element, label, field)?);
    }
    Ok(bytes)
}

/// The value of a `U8` slot.
fn decode_u8(node: &TypedNode, label: &str, field: &str) -> Result<u8, String> {
    let raw = node
        .as_integer()
        .ok_or_else(|| format!("`{label}` {field} is not an integer"))?;
    u8::try_from(raw).map_err(|_| format!("`{label}` {field} out of U8 range: {raw}"))
}

/// The value of a `U64` slot.
fn decode_u64(node: &TypedNode, label: &str, field: &str) -> Result<u64, String> {
    let raw = node
        .as_integer()
        .ok_or_else(|| format!("`{label}` {field} is not an integer"))?;
    u64::try_from(raw).map_err(|_| format!("`{label}` {field} out of U64 range: {raw}"))
}

/// The reader's diagnostics, in one line.
fn format_diagnostics(diagnostics: &[Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(|diagnostic| {
            format!(
                "{} at {:?} ({})",
                diagnostic.code(),
                diagnostic.primary_span(),
                diagnostic.message()
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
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
                commits: None,
            },
        )
    }
}

pub(crate) struct Recording<'a> {
    pub(crate) host: &'a mut dyn HostContext,
    pub(crate) dispatches: &'a mut Vec<Dispatch>,
    pub(crate) commits: Option<&'a mut Vec<Dispatch>>,
}

impl HostContext for Recording<'_> {
    fn host(&mut self, request: HostRequest<'_>) -> Result<HostCompletion, HostFault> {
        self.host_with_budget(request, u64::MAX)
    }
    fn host_with_budget(
        &mut self,
        request: HostRequest<'_>,
        bytes: u64,
    ) -> Result<HostCompletion, HostFault> {
        self.dispatches.push(Dispatch {
            op: request.op,
            invocation: request.invocation,
            room: request.room,
        });
        self.host.host_with_budget(request, bytes)
    }

    fn commit(&mut self, receipt: Receipt) -> Result<(), HostFault> {
        self.host.commit(receipt)?;
        if let (Some(commits), Some(dispatch)) =
            (&mut self.commits, self.dispatches.last())
        {
            commits.push(*dispatch);
        }
        Ok(())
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
