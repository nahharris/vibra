//! The interpreter's entry points: a program's run, a test body's run, and
//! the evaluation of one expression.

use std::rc::Rc;

use vibra_diagnostics::ByteSpan;
use vibra_ir::authority::{
    GrantToken, HostArgument, HostContext, HostOk, HostReply, Issued,
};
use vibra_ir::external::host::{HostOp, TestWorldOp};
use vibra_ir::{
    CheckedFunction, CheckedModuleSet, CheckedProgram, Expr, ObservedValue,
    SourceOrigin, Trap, Type, Value,
};

use crate::encode::{ObserveError, observe, to_neutral};
use crate::host::EntryArgument;
use crate::machine::{Halt, Machine, Mode, Resolved, Target};
use crate::types::type_of_expr;
use crate::value::Val;
use crate::{
    Evaluation, Execution, Invocation, Limit, Limits, MemoryBudget, Reads,
    RuntimeError, TestExecution,
};

/// The [`RuntimeError`] of `halt`, which stopped a run at `origin`.
pub(crate) fn runtime_error(
    halt: Halt,
    origin: Option<&SourceOrigin>,
    budget: MemoryBudget,
) -> RuntimeError {
    let trap = |message: String| RuntimeError::Trap {
        trap: Trap::InvalidCheckedProgram,
        origin: origin.cloned(),
        message,
    };
    match halt {
        Halt::Invalid(message) => trap(message),
        Halt::HostValue(message) => RuntimeError::Trap {
            trap: Trap::InvalidHostValue,
            origin: origin.cloned(),
            message,
        },
        Halt::Memory => RuntimeError::MemoryExhausted { budget },
        Halt::Unavailable(message) => RuntimeError::Unavailable { message },
        Halt::Reductions => trap("a reduction limit outside an evaluation".to_owned()),
        Halt::Failed(failure) => {
            trap(format!("`{}` outside a test", failure.assertion))
        }
        Halt::NoEncoding => {
            trap("a plan or a grant where a value encoding is required".to_owned())
        }
        Halt::Fixture(fixture) => RuntimeError::ConflictingFixture {
            names: fixture.names,
            origin: fixture.origin,
        },
    }
}

/// The entry function `entry` of `set`.
fn entry_function(
    set: &CheckedModuleSet,
    entry: usize,
) -> Result<&CheckedFunction, RuntimeError> {
    set.functions()
        .get(entry)
        .ok_or_else(|| RuntimeError::Trap {
            trap: Trap::InvalidCheckedProgram,
            origin: None,
            message: format!("no entry function {entry}"),
        })
}

/// The declared result type of a non-generic entry that is a `fn`.
fn entry_result(set: &CheckedModuleSet, entry: usize) -> Result<Type, RuntimeError> {
    let function = entry_function(set, entry)?;
    match function.signature.type_info() {
        Type::Fn(signature) => Ok(signature.result.clone()),
        Type::Proc(_) => Err(RuntimeError::Unavailable {
            message: format!(
                "the entry `{}` is a `proc`, whose plan this interpreter does not run",
                function.name
            ),
        }),
        other => Err(RuntimeError::Trap {
            trap: Trap::InvalidCheckedProgram,
            origin: Some(function.origin.clone()),
            message: format!("an entry of {other}"),
        }),
    }
}

/// Calls the entry on the arguments `arguments` hands in, at the entry's
/// parameter types, and runs the machine to its end.
fn call_entry<'a>(
    machine: &mut Machine<'a>,
    entry: usize,
    arguments: Vec<EntryArgument>,
    budget: MemoryBudget,
) -> Result<Result<Val<'a>, Halt>, RuntimeError> {
    let resolved = Resolved {
        target: Target::Function(entry),
        env: Rc::clone(&machine.empty_env),
    };
    let set = machine.set;
    let parameters = entry_function(set, entry)?.signature.type_info();
    let parameters: &[Type] = match parameters {
        Type::Fn(signature) => &signature.parameters,
        Type::Proc(signature) => &signature.parameters,
        _ => &[],
    };
    let started = machine
        .entry_arguments(parameters, arguments)
        .and_then(|args| machine.invoke(resolved, args, false, None))
        .and_then(|step| machine.prelude(step));
    let step = match started {
        Ok(step) => step,
        Err(halt) => return Err(runtime_error(halt, machine.origin(), budget)),
    };
    Ok(machine.execute(step))
}

/// Runs `program`'s entry to its end under `budget`, and observes its
/// result at the entry's declared result type.
///
/// # Errors
///
/// A trap, the exhaustion of `budget`, a result that holds a function
/// behind an interface value or a plan, or a form this interpreter does
/// not run.
pub fn run(
    program: &CheckedProgram,
    budget: MemoryBudget,
) -> Result<Execution, RuntimeError> {
    let set: &CheckedModuleSet = program.module_set();
    let result_type = entry_result(set, program.entry())?;
    let function = entry_function(set, program.entry())?;
    if let Type::Fn(signature) = function.signature.type_info()
        && !signature.parameters.is_empty()
    {
        return Err(RuntimeError::Unavailable {
            message: format!(
                "the entry `{}` takes grants, which only a host context issues",
                function.name
            ),
        });
    }
    let mut machine = Machine::new(set, Mode::Run, budget.bytes, u64::MAX);
    let value = call_entry(&mut machine, program.entry(), Vec::new(), budget)?
        .map_err(|halt| runtime_error(halt, machine.origin(), budget))?;
    finish(machine, value, result_type, budget)
}

/// Observes `value`, the result of a run's entry, at `result_type`.
fn finish<'a>(
    mut machine: Machine<'a>,
    value: Val<'a>,
    result_type: Type,
    budget: MemoryBudget,
) -> Result<Execution, RuntimeError> {
    let set = machine.set;
    machine.stats.live_memory_bytes = machine.measure(std::slice::from_ref(&value));
    let (neutral, canonical) = match observe(set, &value, &result_type) {
        Ok(observed) => observed,
        Err(ObserveError::Unsupported) => {
            return Err(RuntimeError::UnsupportedValue {
                value_type: result_type,
            });
        }
        Err(ObserveError::Halt(halt)) => return Err(runtime_error(halt, None, budget)),
    };
    Ok(Execution {
        value: ObservedValue::new(result_type, neutral),
        canonical,
        instrumentation: machine.stats,
    })
}

/// Runs the entry of `program`, a `proc`, on `grants` through `host`, under
/// `budget`, and observes the result of its plan at the plan's result type.
///
/// The entry's plan is awaited as invocation `first_invocation`, with no
/// parent (`docs/spec/06-runtime.md`, "Cold plans and invocation
/// identity"): the caller has spent the ordinals before it on the reads of
/// startup. Each grant argument is a sealed grant at the entry parameter
/// it stands for, an absent optional grant is `Option.none()`, and a bundle
/// is the record of its fields.
///
/// # Errors
///
/// A trap, among them `@runtime.invalidHostValue` for an argument that is
/// no value of its parameter and for a fault of `host`, the exhaustion of
/// `budget`, an entry that is not a `proc`, or a result that has no value
/// encoding.
pub fn run_entry(
    program: &CheckedProgram,
    grants: Vec<EntryArgument>,
    first_invocation: u64,
    host: &mut dyn HostContext,
    budget: MemoryBudget,
) -> Result<Execution, RuntimeError> {
    let set: &CheckedModuleSet = program.module_set();
    let function = entry_function(set, program.entry())?;
    let Type::Proc(signature) = function.signature.type_info() else {
        return Err(RuntimeError::Trap {
            trap: Trap::InvalidCheckedProgram,
            origin: Some(function.origin.clone()),
            message: format!("the entry `{}` is not a `proc`", function.name),
        });
    };
    if first_invocation == 0 {
        return Err(RuntimeError::Trap {
            trap: Trap::InvalidHostValue,
            origin: None,
            message: "an entry plan awaited as invocation 0".to_owned(),
        });
    }
    let mut machine = Machine::new(set, Mode::Run, budget.bytes, u64::MAX);
    machine.host.context = Some(host);
    machine.invocation = Invocation {
        ordinal: first_invocation,
        parent: None,
    };
    machine.stats.invocation_count = first_invocation;
    let value = call_entry(&mut machine, program.entry(), grants, budget)?
        .map_err(|halt| runtime_error(halt, machine.origin(), budget))?;
    finish(machine, value, signature.result.clone(), budget)
}

/// A memory budget with no bound on work: the limits of an execution that
/// only its memory bounds.
impl From<MemoryBudget> for Limits {
    fn from(memory: MemoryBudget) -> Self {
        Self {
            reductions: u64::MAX,
            memory,
        }
    }
}

/// What the limit profile charges an operation of the test world for the
/// call, in reductions (`docs/spec/05-tooling.md`, "Limits"). The data the
/// operation moves is charged one more reduction per byte: the value it
/// delivers to a resource or returns from one. What names the resource, a
/// path or a variable's name, is not moved, and an operation that returns a
/// typed error is charged the call alone.
const CALL_CHARGE: u64 = 1_024;

/// The bytes of a length, saturated.
fn byte_count(length: usize) -> u64 {
    u64::try_from(length).unwrap_or(u64::MAX)
}

/// What a host call is charged before it is made: the call, and one
/// reduction per byte of the data its arguments move, the contents of a
/// written file or the bytes written to a stream.
pub(crate) fn request_charge(op: HostOp, arguments: &[HostArgument<'_>]) -> u64 {
    let moved = match op {
        HostOp::FsWriteFile
        | HostOp::FsWriteText
        | HostOp::IoStdoutText
        | HostOp::IoStdoutBytes
        | HostOp::IoStderrText
        | HostOp::IoStderrBytes => arguments
            .iter()
            .map(|argument| match argument {
                HostArgument::Text(text) => byte_count(text.len()),
                HostArgument::Bytes(bytes) => byte_count(bytes.len()),
                HostArgument::Path(_) | HostArgument::Count(_) => 0,
            })
            .fold(0, u64::saturating_add),
        _ => 0,
    };
    CALL_CHARGE.saturating_add(moved)
}

/// What the reply of a host call is charged: one reduction per byte of the
/// data it returns from a resource, the contents of a read file, the bytes
/// read from a stream, a variable's value, the names of a directory's
/// entries, the program's arguments, or generated random bytes. A typed
/// error, a file's metadata, and a clock's reading move no data.
pub(crate) fn reply_charge(op: HostOp, reply: &HostReply) -> u64 {
    let moves = matches!(
        op,
        HostOp::FsReadFile
            | HostOp::FsReadText
            | HostOp::FsReadEntries
            | HostOp::IoStdinText
            | HostOp::IoStdinBytes
            | HostOp::EnvReadVar
            | HostOp::EnvReadArgs
            | HostOp::RandomGenerateBytes
    );
    match reply {
        HostReply::Ok(HostOk::Text(text)) if moves => byte_count(text.len()),
        HostReply::Ok(HostOk::Bytes(bytes)) if moves => byte_count(bytes.len()),
        HostReply::Ok(HostOk::Names(names)) if moves => names
            .iter()
            .map(|name| byte_count(name.len()))
            .fold(0, u64::saturating_add),
        _ => 0,
    }
}

/// The bytes of `value` when it is a `Str`.
fn str_bytes(value: &Value) -> u64 {
    match value {
        Value::Str(text) => byte_count(text.len()),
        _ => 0,
    }
}

/// The bytes of the `Str` values of `entries`, a dictionary's entries; the
/// keys, which name a file or a variable, are not counted.
fn value_bytes(entries: &[(Value, Value)]) -> u64 {
    entries
        .iter()
        .map(|(_, value)| str_bytes(value))
        .fold(0, u64::saturating_add)
}

/// What a member of `TestWorld` is charged before it runs: the call, and
/// one reduction per byte of the values it is given to install, the
/// contents of the files of `directory`, the standard input of `streams`,
/// and the variables' values and the arguments of `environment`; a path or
/// a variable's name is not counted. `arguments` are its labelled arguments
/// in slot order.
pub(crate) fn world_charge(op: TestWorldOp, arguments: &[Value]) -> u64 {
    let moved = match (op, arguments) {
        (TestWorldOp::Directory, [Value::Dict(entries), ..]) => value_bytes(entries),
        // The variables' values and the arguments, in whichever slot order.
        (TestWorldOp::Environment, installed) => installed
            .iter()
            .map(|value| match value {
                Value::Dict(entries) => value_bytes(entries),
                Value::List(values) => {
                    values.iter().map(str_bytes).fold(0, u64::saturating_add)
                }
                _ => 0,
            })
            .fold(0, u64::saturating_add),
        (TestWorldOp::Streams, [Value::Str(stdin)]) => byte_count(stdin.len()),
        _ => 0,
    };
    CALL_CHARGE.saturating_add(moved)
}

/// What a member of `TestWorld` is charged for what it issues: one
/// reduction per byte `output` reads from the world's streams.
pub(crate) fn issued_charge(issued: &Issued) -> u64 {
    match issued {
        Issued::Output { stdout, stderr } => {
            byte_count(stdout.len()).saturating_add(byte_count(stderr.len()))
        }
        Issued::Grant(_) | Issued::Bundle(_) => 0,
    }
}

/// Runs a test body: an entry of result type `Void`, in which the
/// assertion rows are defined. A false assertion ends the body and is
/// reported as its failure.
///
/// The body is invocation 1 (`docs/spec/06-runtime.md`, "Audit trace"),
/// and it runs in the procedure context its function's context states: a
/// test body whose context is `Procedure` may `await`, and each `await` in
/// it is an invocation whose parent is 1. A body that takes a `TestWorld`
/// receives `world` as its argument; host-bound members and narrowings
/// run through `host`.
///
/// The body runs within `limits`: the reductions it may perform and the
/// memory it may account for. Each operation of its world is charged on
/// the reduction count, 1,024 reductions for the call and one per byte of
/// the data it moves (`docs/spec/05-tooling.md`, "Limits"); no clock enters
/// the count. A [`MemoryBudget`] alone bounds no work.
///
/// # Errors
///
/// A trap, the exhaustion of the memory budget, the reduction limit
/// reached ([`RuntimeError::ReductionsExhausted`]), an entry that does not
/// return `Void`, a `world` the body does not take, or a form this
/// interpreter does not run, such as a host-bound member when `host` is
/// `None`.
pub fn run_test(
    program: &CheckedProgram,
    world: Option<GrantToken>,
    host: Option<&mut dyn HostContext>,
    limits: impl Into<Limits>,
) -> Result<TestExecution, RuntimeError> {
    test_run(program, world, host, limits.into(), None).map(|(execution, _)| execution)
}

/// [`run_test`], with the [`Invocation`] current at each entry of the
/// function `probe` of the program's module set, in the order of the
/// entries. A function called from a body runs in that body's invocation,
/// so a probe called in a body reports the invocation of that body.
///
/// # Errors
///
/// As [`run_test`].
pub fn run_test_probing(
    program: &CheckedProgram,
    limits: impl Into<Limits>,
    probe: usize,
) -> Result<(TestExecution, Vec<Invocation>), RuntimeError> {
    test_run(program, None, None, limits.into(), Some(probe))
}

fn test_run(
    program: &CheckedProgram,
    world: Option<GrantToken>,
    host: Option<&mut dyn HostContext>,
    limits: Limits,
    probe: Option<usize>,
) -> Result<(TestExecution, Vec<Invocation>), RuntimeError> {
    let set: &CheckedModuleSet = program.module_set();
    let result_type = entry_result(set, program.entry())?;
    if result_type != Type::Void {
        return Err(RuntimeError::Trap {
            trap: Trap::InvalidCheckedProgram,
            origin: None,
            message: format!("a test body returning {result_type}"),
        });
    }
    let budget = limits.memory;
    let mut machine = Machine::new(set, Mode::Test, budget.bytes, limits.reductions);
    machine.probe = probe;
    if let Some(host) = host {
        machine.host.context = Some(host);
    }
    let arguments = world.map(EntryArgument::Grant).into_iter().collect();
    let failure = match call_entry(&mut machine, program.entry(), arguments, budget)? {
        Ok(value) => {
            machine.stats.live_memory_bytes =
                machine.measure(std::slice::from_ref(&value));
            None
        }
        Err(Halt::Failed(failure)) => Some(*failure),
        // A reached reduction limit ends the body as it ends an evaluation:
        // an incomplete outcome, never a value of the program.
        Err(Halt::Reductions) => {
            return Err(RuntimeError::ReductionsExhausted {
                reductions: limits.reductions,
            });
        }
        Err(halt) => return Err(runtime_error(halt, machine.origin(), budget)),
    };
    let execution = TestExecution {
        failure,
        instrumentation: machine.stats,
    };
    Ok((execution, machine.probed))
}

/// Evaluates `expr` over `set`, whose variable slots `0..inputs.len()` hold
/// `inputs`, within `limits`. The reduction count is the limit on work.
///
/// The value is the neutral value of the expression's static type. A trap,
/// and any form this interpreter does not run, is a
/// [`Evaluation::Defect`].
#[must_use]
pub fn evaluate(
    set: &CheckedModuleSet,
    expr: &Expr,
    inputs: &[Value],
    limits: Limits,
) -> Evaluation {
    evaluate_reading(set, expr, inputs, limits).0
}

/// [`evaluate`], with what the evaluation read of `set`: every function it
/// entered and every module value it read, whatever its outcome.
#[must_use]
pub fn evaluate_reading(
    set: &CheckedModuleSet,
    expr: &Expr,
    inputs: &[Value],
    limits: Limits,
) -> (Evaluation, Reads) {
    let (evaluation, reads, _) = evaluate_measured(set, expr, inputs, limits);
    (evaluation, reads)
}

/// [`evaluate`], with the reductions it counted, whatever its outcome: a
/// caller that draws several evaluations from one budget gives the next one
/// what this one left.
#[must_use]
pub fn evaluate_counted(
    set: &CheckedModuleSet,
    expr: &Expr,
    inputs: &[Value],
    limits: Limits,
) -> (Evaluation, u64) {
    let (evaluation, _, reductions) = evaluate_measured(set, expr, inputs, limits);
    (evaluation, reductions)
}

/// [`evaluate`], with what it read and the reductions it counted.
fn evaluate_measured(
    set: &CheckedModuleSet,
    expr: &Expr,
    inputs: &[Value],
    limits: Limits,
) -> (Evaluation, Reads, u64) {
    let defect = Evaluation::Defect(Trap::InvalidCheckedProgram);
    let origin = SourceOrigin::new("", ByteSpan::empty_at(0));
    if expr.check_type_depth().is_err() {
        return (defect, Reads::default(), 0);
    }
    let Ok(value_type) = type_of_expr(set, expr) else {
        return (defect, Reads::default(), 0);
    };
    let mut machine =
        Machine::new(set, Mode::Evaluate, limits.memory.bytes, limits.reductions);
    let env = Rc::clone(&machine.empty_env);
    let outcome = machine
        .new_frame(inputs.len(), env, &[])
        .and_then(|mut frame| {
            frame.inputs = inputs;
            machine.enter_root(frame)
        })
        .and_then(|()| machine.prelude(crate::machine::Step::Root(expr, &origin)))
        .and_then(|step| machine.execute(step))
        .and_then(|value| to_neutral(set, &value, &value_type));
    let evaluation = match outcome {
        Ok(value) => Evaluation::Value(value),
        Err(Halt::Reductions) => Evaluation::LimitReached(Limit::Reductions),
        Err(Halt::Memory) => Evaluation::LimitReached(Limit::Memory),
        Err(Halt::HostValue(_)) => Evaluation::Defect(Trap::InvalidHostValue),
        Err(_) => defect,
    };
    let reductions = machine.stats.reduction_count;
    (evaluation, machine.reads, reductions)
}

/// [`evaluate`], observed: the value of `expr` at its static type, with its
/// canonical `@value.v2` text, as a run observes its entry's result. The
/// evaluation has no host context, so it can make no grant and await no plan.
///
/// # Errors
///
/// [`RuntimeError::ReductionsExhausted`] when the reduction limit stops it,
/// [`RuntimeError::MemoryExhausted`] when the memory budget does,
/// [`RuntimeError::UnsupportedValue`] for a value that holds a function, a
/// plan, or a grant, and a trap otherwise.
pub fn evaluate_observed(
    set: &CheckedModuleSet,
    expr: &Expr,
    inputs: &[Value],
    limits: Limits,
) -> Result<Execution, RuntimeError> {
    let defect = |message: &str| RuntimeError::Trap {
        trap: Trap::InvalidCheckedProgram,
        origin: None,
        message: message.to_owned(),
    };
    let origin = SourceOrigin::new("", ByteSpan::empty_at(0));
    if expr.check_type_depth().is_err() {
        return Err(defect("an expression past the type depth"));
    }
    let Ok(value_type) = type_of_expr(set, expr) else {
        return Err(defect("an expression with no type"));
    };
    let mut machine =
        Machine::new(set, Mode::Evaluate, limits.memory.bytes, limits.reductions);
    let env = Rc::clone(&machine.empty_env);
    let outcome = machine
        .new_frame(inputs.len(), env, &[])
        .and_then(|mut frame| {
            frame.inputs = inputs;
            machine.enter_root(frame)
        })
        .and_then(|()| machine.prelude(crate::machine::Step::Root(expr, &origin)))
        .and_then(|step| machine.execute(step));
    match outcome {
        Ok(value) => finish(machine, value, value_type, limits.memory),
        Err(Halt::Reductions) => Err(RuntimeError::ReductionsExhausted {
            reductions: limits.reductions,
        }),
        Err(halt) => Err(runtime_error(halt, machine.origin(), limits.memory)),
    }
}

/// The amounts the limit profile charges an operation of the test world:
/// 1,024 reductions for the call and one per byte of the data it moves
/// (`docs/spec/05-tooling.md`, "Limits"). Each expectation is written from
/// that sentence.
#[cfg(test)]
mod tests {
    use vibra_ir::Value;
    use vibra_ir::authority::{GrantToken, HostArgument, HostOk, HostReply, Issued};
    use vibra_ir::external::host::{HostOp, TestWorldOp};

    use super::{issued_charge, reply_charge, request_charge, world_charge};

    #[test]
    fn a_write_is_charged_the_call_and_each_byte_written() {
        let path = ["notes".to_owned(), "a.txt".to_owned()];
        let text = [HostArgument::Path(&path), HostArgument::Text("hello")];
        assert_eq!(request_charge(HostOp::FsWriteText, &text), 1_029);
        let bytes = [HostArgument::Path(&path), HostArgument::Bytes(&[1, 2, 3])];
        assert_eq!(request_charge(HostOp::FsWriteFile, &bytes), 1_027);
        let empty = [HostArgument::Path(&path), HostArgument::Text("")];
        assert_eq!(request_charge(HostOp::FsWriteText, &empty), 1_024);
        assert_eq!(
            request_charge(HostOp::IoStdoutText, &[HostArgument::Text("ab")]),
            1_026
        );
        assert_eq!(
            request_charge(HostOp::IoStderrBytes, &[HostArgument::Bytes(&[0; 7])]),
            1_031
        );
    }

    #[test]
    fn a_read_is_charged_the_call_and_each_byte_read() {
        let path = ["a.txt".to_owned()];
        let at = [HostArgument::Path(&path)];
        assert_eq!(request_charge(HostOp::FsReadText, &at), 1_024);
        let text = HostReply::Ok(HostOk::Text("four".to_owned()));
        assert_eq!(reply_charge(HostOp::FsReadText, &text), 4);
        assert_eq!(reply_charge(HostOp::IoStdinText, &text), 4);
        assert_eq!(reply_charge(HostOp::EnvReadVar, &text), 4);
        let bytes = HostReply::Ok(HostOk::Bytes(vec![0; 9]));
        assert_eq!(reply_charge(HostOp::FsReadFile, &bytes), 9);
        assert_eq!(reply_charge(HostOp::IoStdinBytes, &bytes), 9);
        // A variable's name is no data the call moves; its value is.
        assert_eq!(
            request_charge(HostOp::EnvReadVar, &[HostArgument::Text("HOME")]),
            1_024
        );
        // A write's reply moves nothing.
        assert_eq!(
            reply_charge(HostOp::FsWriteText, &HostReply::Ok(HostOk::Void)),
            0
        );
    }

    /// R2 of step 22: the data an operation moves is the value it delivers
    /// to a resource or returns from one; what names the resource is not
    /// moved; a typed error is the call alone.
    #[test]
    fn the_data_returned_is_charged_and_the_names_of_resources_are_not() {
        let names =
            HostReply::Ok(HostOk::Names(vec!["a.txt".to_owned(), "bc".to_owned()]));
        assert_eq!(reply_charge(HostOp::FsReadEntries, &names), 7);
        assert_eq!(reply_charge(HostOp::EnvReadArgs, &names), 7);
        let random = HostReply::Ok(HostOk::Bytes(vec![0; 16]));
        assert_eq!(reply_charge(HostOp::RandomGenerateBytes, &random), 16);
        let path = ["dir".to_owned(), "x".to_owned()];
        assert_eq!(
            request_charge(HostOp::FsReadEntries, &[HostArgument::Path(&path)]),
            1_024
        );
        assert_eq!(
            request_charge(HostOp::RandomGenerateBytes, &[HostArgument::Count(16)]),
            1_024
        );
        let stat = HostReply::Ok(HostOk::Metadata {
            kind: vibra_ir::authority::HostFsKind::File,
            size: 99,
        });
        assert_eq!(reply_charge(HostOp::FsMetadataStat, &stat), 0);
        assert_eq!(
            reply_charge(HostOp::TimeNowWall, &HostReply::Ok(HostOk::I64(5))),
            0
        );
        let error = vibra_ir::authority::HostErrorCase::new(
            vibra_ir::external::host::HostErrorType::Fs,
            "notFound",
        )
        .map(HostReply::Err);
        assert_eq!(
            error.map(|reply| reply_charge(HostOp::FsReadText, &reply)),
            Some(0)
        );
    }

    #[test]
    fn a_member_of_the_world_is_charged_the_call_and_the_data_it_places() {
        let files = Value::Dict(vec![
            (Value::Str("a".to_owned()), Value::Str("xyz".to_owned())),
            (Value::Str("b".to_owned()), Value::Str("hi".to_owned())),
        ]);
        assert_eq!(world_charge(TestWorldOp::Directory, &[files]), 1_029);
        assert_eq!(
            world_charge(TestWorldOp::Streams, &[Value::Str("in".to_owned())]),
            1_026
        );
        assert_eq!(world_charge(TestWorldOp::Clocks, &[]), 1_024);
        // R3: the variables' values and the arguments are installed; the
        // variables' names are not.
        let variables = Value::Dict(vec![(
            Value::Str("HOME".to_owned()),
            Value::Str("/h".to_owned()),
        )]);
        let arguments = Value::List(vec![
            Value::Str("one".to_owned()),
            Value::Str("ab".to_owned()),
        ]);
        assert_eq!(
            world_charge(TestWorldOp::Environment, &[arguments, variables]),
            1_024 + 2 + 5
        );
        assert_eq!(
            issued_charge(&Issued::Output {
                stdout: b"out".to_vec(),
                stderr: b"e".to_vec(),
            }),
            4
        );
        assert_eq!(issued_charge(&Issued::Grant(GrantToken::new(1, 2, 0))), 0);
    }
}
