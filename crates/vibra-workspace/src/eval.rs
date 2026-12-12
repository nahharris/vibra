//! The evaluation of one subject for `eval`.
//!
//! `docs/spec/05-tooling.md`, "Program arguments, execution and evaluation"
//! ("Eval", "Limits"); `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q23 to
//! Q26. The subject is a canonical entity atom resolved through the one
//! subject resolver of `query`, and must name a top-level `fn` with no type
//! parameters. Each argument is one `@value.v2` document whose `typeInfo`
//! is the parameter's type, decoded by [`decode_argument`] with every width,
//! nominal identity, invariant, and dict order checked; labelled parameters
//! take their defaults. A bare `requires` of the subject is discharged at
//! this checked call boundary as GUARD-1 discharges a call with constant
//! operands: its predicate is evaluated on the arguments as one compile-time
//! evaluation. The call itself is evaluated by
//! [`vibra_interp::evaluate_observed`] with no host context, against the one
//! capture the command took: it can make no grant, await no plan, and touch
//! no resource. The check of every argument and the call draw on one
//! budget, [`EVAL_LIMITS`]: each check takes the reductions it counted, and
//! the call runs on what is left, so an `eval` that passes the limit
//! anywhere is `@tool.limitExceeded` with `limits.reached` `evalReductions`.

use std::sync::Arc;

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_interp::{
    Evaluation, Limit, LimitProfile, Limits, MemoryBudget, RuntimeError,
};
use vibra_ir::{
    Arguments, CallTarget, CheckedFunction, CheckedModuleSet, Expr, FnType, NamedTypes,
    Node, Trap, Type, TypeBody, TypeId, Value,
};
use vibra_resolve::DeclarationKind;
use vibra_syntax::{DataField, DataNode, DataValue, FloatSuffix, IntegerSuffix};
use vibra_types::CheckResult;

use crate::approval::{ApprovalState, Expectations};
use crate::format_plan::WorkspaceCapture;
use crate::query::subject::resolve_subject;
use crate::query::{Identity, QueryRefusal, ResolvedKind};

/// The limits of one `eval` under `m1Default`: 10,000,000 reductions of its
/// own and the interpreter's default memory budget, 256 MiB
/// (`docs/spec/05-tooling.md`, "Limits"; Q26).
pub const EVAL_LIMITS: Limits = Limits {
    reductions: 10_000_000,
    memory: MemoryBudget::DEFAULT,
};

/// The name `limits.reached` gives the reduction limit of an `eval`.
pub const EVAL_REDUCTIONS: &str = "evalReductions";

/// The name `limits.reached` gives the memory limit.
pub const MEMORY: &str = "memory";

/// What `eval` is asked: the subject as written and the text of each
/// argument document, in parameter order.
#[derive(Clone, Copy, Debug)]
pub struct EvalRequest<'a> {
    /// The subject, a canonical entity atom.
    pub subject: &'a str,
    /// One `@value.v2` document per positional parameter.
    pub arguments: &'a [String],
    /// The approval pins of the command line.
    pub expectations: &'a Expectations,
}

/// How one `eval` ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvalOutcome {
    /// The evaluation completed and its result is shown: `@command.ok`.
    Value {
        /// The identity of the subject.
        subject: Identity,
        /// The canonical `@value.v2` text of the result.
        value: String,
    },
    /// The evaluation completed and its result, an interface value that
    /// holds a function, a plan, or a grant, cannot be shown: `@command.ok`
    /// with the observation error `@tool.unsupportedValue` (Q25).
    Unobservable {
        /// The identity of the subject.
        subject: Identity,
        /// The canonical `@type.v2` text of the result's type.
        value_type: Option<String>,
    },
    /// Nothing was shown: the capture failed, the workspace does not check,
    /// the subject's bare `requires` is not established, or a work limit
    /// stopped the evaluation. `@command.diagnostics`.
    Diagnostics {
        /// The diagnostics, once each.
        diagnostics: Vec<Diagnostic>,
        /// The limits reached, by the name `limits.reached` gives them.
        reached: Vec<String>,
        /// Whether the outcome is unknown: a limit was reached or an
        /// obligation is not established.
        unknown: bool,
    },
    /// The workspace uses only forms this tool does not support:
    /// `@command.unavailable`.
    Unavailable(Vec<Diagnostic>),
    /// The memory budget is exhausted: `@runtime.memoryExhausted`,
    /// `@command.operationalFailure`.
    MemoryExhausted(Diagnostic),
    /// The evaluation reached a defect: `@command.trap`.
    Trap(Diagnostic),
    /// The subject or an argument is invalid input, with the reason.
    InvalidInput(String),
}

/// The result of one `eval`: its outcome, and the snapshot it was taken
/// against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvalResult {
    /// How it ended.
    pub outcome: EvalOutcome,
    /// The revision of the snapshot; `None` for invalid input and for a
    /// capture that failed.
    pub revision: Option<String>,
    /// The state of every approval document of the snapshot, stated when
    /// the workspace was checked.
    pub approvals: Vec<ApprovalState>,
}

impl EvalResult {
    /// A result with no snapshot.
    fn bare(outcome: EvalOutcome) -> Self {
        Self {
            outcome,
            revision: None,
            approvals: Vec::new(),
        }
    }
}

/// Why an argument document is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArgumentRefusal {
    /// It is not a value of the parameter's type: invalid input.
    Invalid(String),
    /// A limit stopped the check of its invariants.
    Limit(Limit),
}

/// Evaluates `request` against `capture`, under `limits`.
#[must_use]
pub fn eval(
    capture: &WorkspaceCapture,
    request: &EvalRequest<'_>,
    limits: Limits,
) -> EvalResult {
    let resolved = match resolve_subject(capture, request.subject) {
        Ok(resolved) => resolved,
        Err(refusal) => return refused(capture, refusal),
    };
    let Some(snapshot) = capture.snapshot() else {
        return EvalResult::bare(EvalOutcome::Diagnostics {
            diagnostics: capture.diagnostics().to_vec(),
            reached: capture.limits_reached(),
            unknown: !capture.limits_reached().is_empty(),
        });
    };
    let revision = capture.revision().map(str::to_owned);
    let (Some(identity), ResolvedKind::Entity) = (resolved.identity(), resolved.kind())
    else {
        return EvalResult::bare(EvalOutcome::InvalidInput(format!(
            "`{}` names no module function: a subject is an entity atom",
            request.subject
        )));
    };
    let check = crate::semantic::check_snapshot(snapshot, None, request.expectations);
    let approvals = check.approvals().to_vec();
    let with = |outcome| EvalResult {
        outcome,
        revision: revision.clone(),
        approvals: approvals.clone(),
    };
    if check.has_errors() {
        if check.only_unavailable() {
            return with(EvalOutcome::Unavailable(check.diagnostics().to_vec()));
        }
        return with(diagnostics(
            check.diagnostics().to_vec(),
            check.limits_reached().to_vec(),
        ));
    }
    let qualified = match subject_function(snapshot, identity, request.subject) {
        Ok(qualified) => qualified,
        Err(reason) => return EvalResult::bare(EvalOutcome::InvalidInput(reason)),
    };
    // The subject's module is lowered with the units it covers, or, for a
    // module of a dependency or of the library no covered module imports,
    // by a check of that module alone.
    let extra;
    let lowered = match check.check().and_then(|result| lowered(result, &qualified)) {
        Some(found) => found,
        None => {
            let Ok(input) = crate::resolve::resolve_input(snapshot) else {
                return with(EvalOutcome::InvalidInput(format!(
                    "`{}` names no checked function",
                    request.subject
                )));
            };
            let module = qualified_module(&qualified);
            extra = vibra_types::without_facts(|| {
                vibra_types::check_workspace(&input, &[module])
            });
            if extra.has_errors() {
                let reached = extra
                    .limits_reached()
                    .iter()
                    .map(|limit| (*limit).to_owned())
                    .collect();
                return with(diagnostics(extra.diagnostics().to_vec(), reached));
            }
            match lowered(&extra, &qualified) {
                Some(found) => found,
                None => {
                    return EvalResult::bare(EvalOutcome::InvalidInput(format!(
                        "`{}` names no checked function",
                        request.subject
                    )));
                }
            }
        }
    };
    let (result, set, index) = lowered;
    let outcome = match call(result, set, index, identity, request.arguments, limits) {
        Ok(outcome) => outcome,
        Err(reason) => return EvalResult::bare(EvalOutcome::InvalidInput(reason)),
    };
    with(outcome)
}

/// The result of a subject that did not resolve: invalid input, an
/// ambiguous subject, a capture fault, or a snapshot past the nesting limit,
/// as `query` reports each.
fn refused(capture: &WorkspaceCapture, refusal: QueryRefusal) -> EvalResult {
    match refusal {
        QueryRefusal::InvalidInput(reason) => {
            EvalResult::bare(EvalOutcome::InvalidInput(reason))
        }
        QueryRefusal::Ambiguous(diagnostic) => EvalResult {
            outcome: EvalOutcome::Diagnostics {
                diagnostics: vec![*diagnostic],
                reached: Vec::new(),
                unknown: false,
            },
            revision: capture.revision().map(str::to_owned),
            approvals: Vec::new(),
        },
        QueryRefusal::CaptureFault(found) => {
            EvalResult::bare(EvalOutcome::Diagnostics {
                diagnostics: found,
                reached: capture.limits_reached(),
                unknown: !capture.limits_reached().is_empty(),
            })
        }
        QueryRefusal::LimitExceeded(found) => EvalResult {
            outcome: EvalOutcome::Diagnostics {
                diagnostics: found,
                reached: capture.limits_reached(),
                unknown: true,
            },
            revision: capture.revision().map(str::to_owned),
            approvals: Vec::new(),
        },
    }
}

/// The `@command.diagnostics` outcome of `found`, unknown when a limit is
/// reached or an obligation is not established.
fn diagnostics(found: Vec<Diagnostic>, reached: Vec<String>) -> EvalOutcome {
    let unknown = !reached.is_empty()
        || found.iter().any(|diagnostic| {
            diagnostic.is_error()
                && matches!(
                    diagnostic.code(),
                    DiagnosticCode::ContractUnproved
                        | DiagnosticCode::ToolLimitExceeded
                )
        });
    EvalOutcome::Diagnostics {
        diagnostics: found,
        reached,
        unknown,
    }
}

/// The qualified name the checker gives the top-level `fn` the entity
/// `identity` names: its module path without `@`, a dot, and its name.
///
/// # Errors
///
/// The reason the subject is invalid input: a member, a `proc`, or any
/// other declaration that is not a top-level `fn`.
fn subject_function(
    snapshot: &crate::snapshot::SourceSnapshot,
    identity: &Identity,
    subject: &str,
) -> Result<String, String> {
    let input = crate::resolve::resolve_input(snapshot)
        .map_err(|_| format!("`{subject}` names no checked function"))?;
    let resolution = vibra_resolve::resolve(&input);
    let declaration = resolution
        .declarations()
        .iter()
        .find(|declaration| declaration.identity().as_str() == identity.canonical)
        .ok_or_else(|| format!("`{subject}` names no checked function"))?;
    let anchor = declaration.anchor();
    if anchor.kind() != DeclarationKind::Fn {
        return Err(format!(
            "`{subject}` is a {}, not a `fn`: eval runs no procedure, no plan, and no \
             other declaration",
            anchor.kind().as_atom()
        ));
    }
    if !anchor.owner().is_empty() {
        return Err(format!(
            "`{subject}` is a member of `{}`: eval calls a top-level `fn`",
            anchor.owner()
        ));
    }
    Ok(format!(
        "{}.{}",
        anchor.module().trim_start_matches('@'),
        anchor.name()
    ))
}

/// The module atom of the qualified name `qualified`.
fn qualified_module(qualified: &str) -> String {
    let module = qualified
        .rsplit_once('.')
        .map_or(qualified, |(module, _)| module);
    format!("@{module}")
}

/// The check, the module set, and the index of the function `qualified`
/// when `result` lowered it.
fn lowered<'r>(
    result: &'r CheckResult,
    qualified: &str,
) -> Option<(&'r CheckResult, &'r Arc<CheckedModuleSet>, usize)> {
    let set = result.module_set()?;
    let index = result
        .functions()
        .iter()
        .find_map(|(name, index)| (name == qualified).then_some(*index))?;
    Some((result, set, index))
}

/// Calls the function `index` of `set` on the decoded `arguments`, after
/// its bare `requires`, if it has one, is discharged.
///
/// # Errors
///
/// The reason the subject or an argument is invalid input.
fn call(
    result: &CheckResult,
    set: &CheckedModuleSet,
    index: usize,
    identity: &Identity,
    arguments: &[String],
    limits: Limits,
) -> Result<EvalOutcome, String> {
    let function = set
        .functions()
        .get(index)
        .ok_or("the subject is no function of its module set")?;
    if !function.signature.binders().is_empty() {
        return Err(format!(
            "`{}` is generic: an eval call has no type arguments",
            function.name
        ));
    }
    let Type::Fn(signature) = function.signature.type_info() else {
        return Err(format!("`{}` is not a `fn`", function.name));
    };
    if !is_encodable(set, &signature.result) {
        return Err(format!(
            "the result type of `{}`, {}, has no value encoding",
            function.name, signature.result
        ));
    }
    if arguments.len() != signature.parameters.len() {
        return Err(format!(
            "`{}` takes {} positional arguments, and {} were given",
            function.name,
            signature.parameters.len(),
            arguments.len()
        ));
    }
    // One budget for the whole `eval`: each argument's check draws on it,
    // and the call takes what they left.
    let mut left = limits;
    let mut values = Vec::with_capacity(arguments.len());
    for (position, (document, parameter)) in
        arguments.iter().zip(&signature.parameters).enumerate()
    {
        match decode_counted(set, document, parameter, left) {
            Ok((value, used)) => {
                values.push(value);
                left.reductions = left.reductions.saturating_sub(used);
            }
            Err(ArgumentRefusal::Invalid(reason)) => {
                return Err(format!(
                    "argument {}: {reason}",
                    position.saturating_add(1)
                ));
            }
            Err(ArgumentRefusal::Limit(limit)) => return Ok(limited(limit, limits)),
        }
    }
    if let Some(predicate) = result.bare_requires(index)
        && let Some(stopped) = discharge(set, function, signature, predicate, &values)?
    {
        return Ok(stopped);
    }
    let node = |expr| Node::new(expr, function.origin.clone());
    let expr = Expr::Call {
        target: CallTarget::Direct {
            function: index,
            type_arguments: Vec::new(),
        },
        arguments: Arguments {
            positional: signature
                .parameters
                .iter()
                .enumerate()
                .map(|(slot, value_type)| {
                    node(Expr::Variable {
                        slot,
                        value_type: value_type.clone(),
                    })
                })
                .collect(),
            labelled: signature
                .labels
                .entries()
                .iter()
                .map(|(label, value_type)| {
                    (label.clone(), node(Expr::Default(value_type.clone())))
                })
                .collect(),
        },
    };
    let subject = identity.clone();
    Ok(
        match vibra_interp::evaluate_observed(set, &expr, &values, left) {
            Ok(execution) => EvalOutcome::Value {
                subject,
                value: execution.canonical,
            },
            Err(RuntimeError::UnsupportedValue { value_type }) => {
                EvalOutcome::Unobservable {
                    subject,
                    value_type: vibra_ir::encode_type(&value_type).ok(),
                }
            }
            Err(RuntimeError::ReductionsExhausted { .. }) => {
                limited(Limit::Reductions, limits)
            }
            Err(error @ RuntimeError::MemoryExhausted { .. }) => {
                EvalOutcome::MemoryExhausted(error.diagnostic())
            }
            Err(RuntimeError::Trap {
                trap: Trap::InvalidHostValue,
                message,
                ..
            }) => {
                return Err(format!(
                    "an argument is not a value of its type: {message}"
                ));
            }
            Err(error) => EvalOutcome::Trap(error.diagnostic()),
        },
    )
}

/// The outcome of a limit an argument's check reached.
fn limited(limit: Limit, limits: Limits) -> EvalOutcome {
    match limit {
        Limit::Reductions => EvalOutcome::Diagnostics {
            diagnostics: vec![
                RuntimeError::ReductionsExhausted {
                    reductions: limits.reductions,
                }
                .diagnostic(),
            ],
            reached: vec![EVAL_REDUCTIONS.to_owned()],
            unknown: true,
        },
        Limit::Memory => EvalOutcome::MemoryExhausted(
            RuntimeError::MemoryExhausted {
                budget: limits.memory,
            }
            .diagnostic(),
        ),
    }
}

/// Discharges the bare `requires` `predicate` of `function` on `values` as
/// GUARD-1 discharges a call with constant operands: one compile-time
/// evaluation of the predicate over the arguments and the labelled
/// parameters' defaults (`docs/spec/02-type-system.md`, "Bare guards"; Q24).
/// `None` when it holds; otherwise the outcome that stops the call.
///
/// # Errors
///
/// An argument the predicate reads is not a value of its type.
fn discharge(
    set: &CheckedModuleSet,
    function: &CheckedFunction,
    signature: &FnType,
    predicate: &Node,
    values: &[Value],
) -> Result<Option<EvalOutcome>, String> {
    let compile_time = LimitProfile::M1_DEFAULT.compile_time;
    let mut inputs = values.to_vec();
    for (label, _) in signature.labels.entries() {
        let Some((_, default)) =
            function.defaults.iter().find(|(name, _)| name == label)
        else {
            return Ok(Some(EvalOutcome::Trap(defect(format!(
                "the labelled parameter `{label}` of `{}` has no default",
                function.name
            )))));
        };
        match vibra_interp::evaluate(set, &default.expr, &[], compile_time) {
            Evaluation::Value(value) => inputs.push(value),
            _ => {
                return Ok(Some(EvalOutcome::Trap(defect(format!(
                    "the default of `{label}` of `{}` has no value",
                    function.name
                )))));
            }
        }
    }
    let at = |code: DiagnosticCode, message: String| {
        Diagnostic::new(code, predicate.origin.span(), message)
            .with_source_id(predicate.origin.source_id())
    };
    Ok(
        match vibra_interp::evaluate(set, &predicate.expr, &inputs, compile_time) {
            Evaluation::Value(value) if value == Value::bool(true) => None,
            Evaluation::Value(value) if value == Value::bool(false) => {
                Some(EvalOutcome::Diagnostics {
                    diagnostics: vec![at(
                        DiagnosticCode::ContractRefuted,
                        format!(
                            "the bare `requires` of `{}` is false of the arguments",
                            function.name
                        ),
                    )],
                    reached: Vec::new(),
                    unknown: false,
                })
            }
            Evaluation::LimitReached(Limit::Reductions) => {
                Some(EvalOutcome::Diagnostics {
                    diagnostics: vec![at(
                        DiagnosticCode::ToolLimitExceeded,
                        format!(
                            "the bare `requires` of `{}` is not decided within the \
                             limit of {} reductions of one compile-time evaluation",
                            function.name, compile_time.reductions
                        ),
                    )],
                    reached: vec![vibra_types::COMPILE_TIME_REDUCTIONS.to_owned()],
                    unknown: true,
                })
            }
            Evaluation::LimitReached(Limit::Memory) => {
                Some(EvalOutcome::MemoryExhausted(
                    RuntimeError::MemoryExhausted {
                        budget: compile_time.memory,
                    }
                    .diagnostic(),
                ))
            }
            Evaluation::Defect(Trap::InvalidHostValue) => {
                return Err("an argument is not a value of its type".to_owned());
            }
            Evaluation::Value(_) | Evaluation::Defect(_) => {
                Some(EvalOutcome::Trap(defect(format!(
                    "the bare `requires` of `{}` has no truth value",
                    function.name
                ))))
            }
        },
    )
}

/// A defect of the checked module set: `@runtime.invalidCheckedProgram`.
fn defect(message: String) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::RuntimeInvalidCheckedProgram,
        ByteSpan::empty_at(0),
        message,
    )
}

/// Whether `ty` is `Encodable` on its own account: no callable or plan type
/// and no operation interface value type occurs in it, through the type
/// arguments and the representation of every declared type in it. The walk
/// keeps a work list and reads each declared type once, so a recursive type
/// ends it.
fn is_encodable(set: &CheckedModuleSet, ty: &Type) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    let mut pending = vec![ty.clone()];
    while let Some(ty) = pending.pop() {
        match &ty {
            Type::Fn(_) | Type::Proc(_) | Type::Intent(_) => return false,
            Type::Interface(id, _, _)
                if set.interfaces().get(id).is_some_and(|definition| {
                    definition.members().iter().any(|member| {
                        matches!(member.signature.type_info(), Type::Proc(_))
                    })
                }) =>
            {
                return false;
            }
            Type::Declared(id, _) if seen.insert(id.clone()) => {
                if let Some(definition) = set.types().definition(id) {
                    match definition.body() {
                        TypeBody::Record(fields) => {
                            pending
                                .extend(fields.iter().map(|(_, field)| field.clone()));
                        }
                        TypeBody::Tuple(components) => {
                            pending.extend(components.clone())
                        }
                        TypeBody::Wrapper(inner) => pending.push(inner.clone()),
                        TypeBody::Variant(cases) => {
                            pending.extend(cases.iter().flat_map(|case| {
                                case.fields.iter().map(|(_, field)| field.clone())
                            }))
                        }
                    }
                }
            }
            _ => {}
        }
        pending.extend(ty.components().into_iter().cloned());
    }
    true
}

/// Decodes `document`, one `@value.v2` document, as an argument of the
/// parameter type `parameter` of a function of `set`: the value decoder of
/// `docs/spec/06-runtime.md`, "Values" (Q23).
///
/// The document is `{format: @value.v2 typeInfo: T value: v}`, whose `T`
/// must be the parameter's type exactly, nominal identities included. The
/// value is decoded against that type with every width checked, re-encoded,
/// and compared with the document as decoded values, so every nested
/// `typeInfo` and every field is what the type fixes. Last, the value is
/// admitted as an evaluation input is: every invariant its type carries is
/// applied and every dict's key order is checked, within `limits`.
///
/// # Errors
///
/// [`ArgumentRefusal::Invalid`] for a document that is not one of a value of
/// the parameter's type; [`ArgumentRefusal::Limit`] when a limit stops the
/// check of its invariants.
pub fn decode_argument(
    set: &CheckedModuleSet,
    document: &str,
    parameter: &Type,
    limits: Limits,
) -> Result<Value, ArgumentRefusal> {
    decode_counted(set, document, parameter, limits).map(|(value, _)| value)
}

/// [`decode_argument`], with the reductions the check of the value's
/// invariants counted, which an `eval` draws from its one budget.
fn decode_counted(
    set: &CheckedModuleSet,
    document: &str,
    parameter: &Type,
    limits: Limits,
) -> Result<(Value, u64), ArgumentRefusal> {
    let invalid = ArgumentRefusal::Invalid;
    let parsed = vibra_syntax::parse_data(None, document.as_bytes());
    let root = parsed
        .value()
        .ok_or_else(|| invalid("the argument is not a VIBON document".to_owned()))?;
    let fields = record(root).map_err(invalid)?;
    if fields.len() != 3 {
        return Err(invalid(
            "a `@value.v2` document has exactly `format`, `typeInfo`, and `value`"
                .to_owned(),
        ));
    }
    if !matches!(field(fields, "format").map_err(invalid)?.value(),
        DataValue::Atom(atom) if atom == "@value.v2")
    {
        return Err(invalid(
            "the argument is not a `@value.v2` document".to_owned(),
        ));
    }
    let expected_text = vibra_ir::encode_type(parameter).map_err(|error| {
        invalid(format!("the parameter's type has no encoding: {error}"))
    })?;
    let expected = vibra_syntax::parse_data(None, expected_text.as_bytes());
    let type_info = field(fields, "typeInfo").map_err(invalid)?;
    if !expected
        .value()
        .is_some_and(|expected| expected.decoded_eq(type_info))
    {
        return Err(invalid(format!(
            "the document's `typeInfo` is not the parameter's type, {expected_text}"
        )));
    }
    let value = decode_value(set, field(fields, "value").map_err(invalid)?, parameter)
        .map_err(invalid)?;
    let encoded = vibra_ir::value_document(&value, parameter, set.types())
        .map_err(|error| invalid(error.to_string()))?;
    let reparsed = vibra_syntax::parse_data(None, encoded.as_bytes());
    if !reparsed.value().is_some_and(|again| again.decoded_eq(root)) {
        return Err(invalid(format!(
            "the document is not the encoding of a value of {parameter}"
        )));
    }
    let read = Expr::Variable {
        slot: 0,
        value_type: parameter.clone(),
    };
    let (evaluation, used) = vibra_interp::evaluate_counted(
        set,
        &read,
        std::slice::from_ref(&value),
        limits,
    );
    match evaluation {
        Evaluation::Value(_) => Ok((value, used)),
        Evaluation::LimitReached(limit) => Err(ArgumentRefusal::Limit(limit)),
        Evaluation::Defect(_) => Err(invalid(format!(
            "the value is no value of {parameter}: an invariant or a dict's key order \
             does not hold"
        ))),
    }
}

/// A step of [`decode_value`]: a value to decode at its type, or a
/// compound to build from the values its parts left on the stack.
enum Work<'d> {
    /// Decodes the node at the type.
    Decode(&'d DataNode, Type),
    /// Builds a compound from the last values decoded.
    Build(Build),
}

/// A compound to build.
enum Build {
    /// A list of this many elements.
    List(usize),
    /// A tuple of this many components.
    Tuple(usize),
    /// A record of these fields, in order.
    Record(Vec<String>),
    /// A case and its fields, in order.
    Variant(String, Vec<String>),
    /// A wrapper's representation.
    Wrapper,
    /// A dict of this many entries, each a key and a value.
    Dict(usize),
    /// An interface value holding a value of this type.
    Interface(Type),
}

/// Decodes `node` as a value of `ty`, with an explicit work list, so that no
/// host stack grows with the depth of the value.
fn decode_value(
    set: &CheckedModuleSet,
    node: &DataNode,
    ty: &Type,
) -> Result<Value, String> {
    let mut work = vec![Work::Decode(node, ty.clone())];
    let mut values = Vec::new();
    while let Some(step) = work.pop() {
        match step {
            Work::Decode(node, ty) => {
                decode_node(set, node, &ty, &mut work, &mut values)?
            }
            Work::Build(build) => {
                let value = build_value(build, &mut values)?;
                values.push(value);
            }
        }
    }
    match (values.pop(), values.is_empty()) {
        (Some(value), true) => Ok(value),
        _ => Err("the value did not decode to one value".to_owned()),
    }
}

/// The last `count` values decoded, in order.
fn take(values: &mut Vec<Value>, count: usize) -> Result<Vec<Value>, String> {
    let start = values
        .len()
        .checked_sub(count)
        .ok_or("a compound lost its parts")?;
    Ok(values.split_off(start))
}

fn build_value(build: Build, values: &mut Vec<Value>) -> Result<Value, String> {
    Ok(match build {
        Build::List(count) => Value::List(take(values, count)?),
        Build::Tuple(count) => Value::Tuple(take(values, count)?),
        Build::Record(names) => {
            let count = names.len();
            Value::Record(names.into_iter().zip(take(values, count)?).collect())
        }
        Build::Variant(case, names) => {
            let count = names.len();
            Value::Variant {
                case,
                fields: names.into_iter().zip(take(values, count)?).collect(),
            }
        }
        Build::Wrapper => {
            Value::Wrapper(Box::new(take(values, 1)?.pop().ok_or("an empty wrapper")?))
        }
        Build::Dict(count) => {
            let mut parts = take(values, count.saturating_mul(2))?.into_iter();
            let mut entries = Vec::with_capacity(count);
            while let (Some(key), Some(item)) = (parts.next(), parts.next()) {
                entries.push((key, item));
            }
            Value::Dict(entries)
        }
        Build::Interface(held_type) => Value::Interface {
            held_type,
            held: Box::new(take(values, 1)?.pop().ok_or("an empty interface value")?),
        },
    })
}

/// The fields of a record node.
fn record(node: &DataNode) -> Result<&[DataField], String> {
    match node.value() {
        DataValue::Record(fields) => Ok(fields),
        _ => Err("a record was expected".to_owned()),
    }
}

/// The value of the field `name` of `fields`.
fn field<'d>(fields: &'d [DataField], name: &str) -> Result<&'d DataNode, String> {
    fields
        .iter()
        .find(|field| field.name() == name)
        .map(DataField::value)
        .ok_or_else(|| format!("the field `{name}` is missing"))
}

/// The fields of a node `{kind: <kind> ...}`.
fn tagged<'d>(node: &'d DataNode, kind: &str) -> Result<&'d [DataField], String> {
    let fields = record(node)?;
    match field(fields, "kind")?.value() {
        DataValue::Atom(atom) if atom == kind => Ok(fields),
        _ => Err(format!("a `{kind}` encoding was expected")),
    }
}

/// The elements of a list node.
fn elements(node: &DataNode) -> Result<&[DataNode], String> {
    match node.value() {
        DataValue::List(items) => Ok(items),
        _ => Err("a list was expected".to_owned()),
    }
}

/// The text of an atom node, without its `@`.
fn atom(node: &DataNode) -> Result<&str, String> {
    match node.value() {
        DataValue::Atom(text) => text
            .strip_prefix('@')
            .ok_or_else(|| "an atom was expected".to_owned()),
        _ => Err("an atom was expected".to_owned()),
    }
}

/// The value of an integer node whose suffix is `suffix`.
fn integer(node: &DataNode, suffix: IntegerSuffix) -> Result<i128, String> {
    match node.value() {
        DataValue::Integer(literal) if literal.suffix() == Some(suffix) => literal
            .body()
            .parse::<i128>()
            .map_err(|_| format!("`{}` is not a canonical integer", literal.text())),
        _ => Err(format!(
            "an integer with the suffix `{suffix}` was expected"
        )),
    }
}

/// Narrows `number` to the width of its type.
fn narrow<T: TryFrom<i128>>(number: i128, ty: &Type) -> Result<T, String> {
    T::try_from(number).map_err(|_| format!("{number} does not fit {ty}"))
}

/// The value of a float node of `suffix`: a finite literal, or a
/// `{kind: @nonFinite value: …}` record: the literal's body, or the
/// non-finite number.
fn float(node: &DataNode, suffix: FloatSuffix) -> Result<Result<String, f64>, String> {
    match node.value() {
        DataValue::Float(literal) if literal.suffix() == Some(suffix) => {
            Ok(Ok(literal.body().to_owned()))
        }
        DataValue::Record(_) => {
            let fields = tagged(node, "@nonFinite")?;
            Ok(Err(match atom(field(fields, "value")?)? {
                "nan" => f64::NAN,
                "positiveInfinity" => f64::INFINITY,
                "negativeInfinity" => f64::NEG_INFINITY,
                other => return Err(format!("`@{other}` is no non-finite value")),
            }))
        }
        _ => Err(format!("a float with the suffix `{suffix}` was expected")),
    }
}

/// Queues the decoding of `children` and then the building of `build`.
fn queue<'d>(
    work: &mut Vec<Work<'d>>,
    build: Build,
    children: Vec<(&'d DataNode, Type)>,
) {
    work.push(Work::Build(build));
    work.extend(
        children
            .into_iter()
            .rev()
            .map(|(node, ty)| Work::Decode(node, ty)),
    );
}

/// The parts of a compound still to decode, each at its type.
type Parts<'d> = Vec<(&'d DataNode, Type)>;

/// The nodes of the fields `declared` in `written`, each at its type,
/// with their names in declared order. A missing or an extra field fails.
fn named<'d>(
    declared: &[(String, Type)],
    written: &'d [DataField],
) -> Result<(Vec<String>, Parts<'d>), String> {
    if declared.len() != written.len() {
        return Err(format!(
            "{} fields were expected and {} were written",
            declared.len(),
            written.len()
        ));
    }
    let mut names = Vec::with_capacity(declared.len());
    let mut children = Vec::with_capacity(declared.len());
    for (name, ty) in declared {
        children.push((field(written, name)?, ty.clone()));
        names.push(name.clone());
    }
    Ok((names, children))
}

/// Decodes `node` at `ty`: a scalar is pushed on `values`, a compound queues
/// its parts on `work`.
fn decode_node<'d>(
    set: &CheckedModuleSet,
    node: &'d DataNode,
    ty: &Type,
    work: &mut Vec<Work<'d>>,
    values: &mut Vec<Value>,
) -> Result<(), String> {
    let value = match ty {
        Type::I8 => Value::I8(narrow(integer(node, IntegerSuffix::I8)?, ty)?),
        Type::I16 => Value::I16(narrow(integer(node, IntegerSuffix::I16)?, ty)?),
        Type::I32 => Value::I32(narrow(integer(node, IntegerSuffix::I32)?, ty)?),
        Type::I64 => Value::I64(narrow(integer(node, IntegerSuffix::I64)?, ty)?),
        Type::U8 => Value::U8(narrow(integer(node, IntegerSuffix::U8)?, ty)?),
        Type::U16 => Value::U16(narrow(integer(node, IntegerSuffix::U16)?, ty)?),
        Type::U32 => Value::U32(narrow(integer(node, IntegerSuffix::U32)?, ty)?),
        Type::U64 => Value::U64(narrow(integer(node, IntegerSuffix::U64)?, ty)?),
        Type::F32 => Value::F32(match float(node, FloatSuffix::F32)? {
            Ok(body) => {
                let number = body
                    .parse::<f32>()
                    .map_err(|_| format!("`{body}` is not a float"))?;
                if !number.is_finite() {
                    return Err(format!("`{body}f32` is not finite"));
                }
                number.to_bits()
            }
            Err(number) if number.is_nan() => vibra_ir::CANONICAL_NAN_F32,
            Err(number) => (number as f32).to_bits(),
        }),
        Type::F64 => Value::F64(match float(node, FloatSuffix::F64)? {
            Ok(body) => {
                let number = body
                    .parse::<f64>()
                    .map_err(|_| format!("`{body}` is not a float"))?;
                if !number.is_finite() {
                    return Err(format!("`{body}f64` is not finite"));
                }
                number.to_bits()
            }
            Err(number) if number.is_nan() => vibra_ir::CANONICAL_NAN_F64,
            Err(number) => number.to_bits(),
        }),
        Type::Char => match node.value() {
            DataValue::Character(character) => Value::Char(*character),
            _ => return Err("a character was expected".to_owned()),
        },
        Type::Atom => Value::Atom(atom(node)?.to_owned()),
        Type::AtomSingleton(singleton) => {
            let written = atom(node)?;
            if written != singleton {
                return Err(format!("`@{singleton}` was expected"));
            }
            Value::Atom(written.to_owned())
        }
        Type::Void => match node.value() {
            DataValue::Void => Value::Void,
            _ => return Err("`void` was expected".to_owned()),
        },
        Type::Any | Type::Interface(..) => {
            let held = record(field(tagged(node, "@interface")?, "held")?)?;
            if !matches!(field(held, "format")?.value(),
                DataValue::Atom(format) if format == "@value.v2")
            {
                return Err("a held value is a `@value.v2` document".to_owned());
            }
            let held_type = decode_type(field(held, "typeInfo")?, 1)?;
            queue(
                work,
                Build::Interface(held_type.clone()),
                vec![(field(held, "value")?, held_type)],
            );
            return Ok(());
        }
        Type::List(element) => {
            let items = elements(field(tagged(node, "@list")?, "values")?)?;
            let children = items
                .iter()
                .map(|item| (item, Type::clone(element)))
                .collect();
            queue(work, Build::List(items.len()), children);
            return Ok(());
        }
        Type::Tuple(types) => {
            let items = elements(field(tagged(node, "@tuple")?, "values")?)?;
            if items.len() != types.len() {
                return Err(format!("{} components were expected", types.len()));
            }
            let children = items.iter().zip(types.iter().cloned()).collect();
            queue(work, Build::Tuple(items.len()), children);
            return Ok(());
        }
        Type::Record(fields) => {
            let written = record(field(tagged(node, "@record")?, "fields")?)?;
            let (names, children) = named(fields.entries(), written)?;
            queue(work, Build::Record(names), children);
            return Ok(());
        }
        Type::Declared(id, arguments) => {
            return decode_declared(set, node, (id, arguments), work, values);
        }
        _ => return Err(format!("{ty} has no value encoding")),
    };
    values.push(value);
    Ok(())
}

/// Decodes `node` at the declared type `id` applied to `arguments`.
fn decode_declared<'d>(
    set: &CheckedModuleSet,
    node: &'d DataNode,
    (id, arguments): (&TypeId, &[Type]),
    work: &mut Vec<Work<'d>>,
    values: &mut Vec<Value>,
) -> Result<(), String> {
    match set.types().library().library_of(id) {
        Some(vibra_ir::Library::Str) => {
            let DataValue::String(text) = node.value() else {
                return Err("a string was expected".to_owned());
            };
            values.push(Value::Str(text.clone()));
            return Ok(());
        }
        Some(vibra_ir::Library::Bytes) => {
            let items = elements(field(tagged(node, "@bytes")?, "values")?)?;
            let bytes = items
                .iter()
                .map(|item| narrow(integer(item, IntegerSuffix::U8)?, &Type::U8))
                .collect::<Result<Vec<u8>, String>>()?;
            values.push(Value::Bytes(bytes));
            return Ok(());
        }
        Some(vibra_ir::Library::Dict) => {
            let [key, item] = arguments else {
                return Err("a dict has a key and a value type".to_owned());
            };
            let entries = elements(field(tagged(node, "@dict")?, "entries")?)?;
            let mut children = Vec::with_capacity(entries.len().saturating_mul(2));
            for entry in entries {
                let pair = elements(field(tagged(entry, "@tuple")?, "values")?)?;
                let [written_key, written_item] = pair else {
                    return Err("a dict entry is a key and a value".to_owned());
                };
                children.push((written_key, key.clone()));
                children.push((written_item, item.clone()));
            }
            queue(work, Build::Dict(entries.len()), children);
            return Ok(());
        }
        _ => {}
    }
    let definition = set
        .types()
        .definition(id)
        .ok_or_else(|| format!("the type `@{}` is not defined", id.entity().path()))?;
    let instantiate = |fields: &[(String, Type)]| {
        fields
            .iter()
            .map(|(name, field)| (name.clone(), field.instantiate(arguments)))
            .collect::<Vec<_>>()
    };
    match definition.body() {
        TypeBody::Tuple(types) => {
            let items = elements(field(tagged(node, "@tuple")?, "values")?)?;
            if items.len() != types.len() {
                return Err(format!("{} components were expected", types.len()));
            }
            let children = items
                .iter()
                .zip(types.iter().map(|ty| ty.instantiate(arguments)))
                .collect();
            queue(work, Build::Tuple(items.len()), children);
        }
        TypeBody::Record(fields) => {
            let written = record(field(tagged(node, "@record")?, "fields")?)?;
            let (names, children) = named(&instantiate(fields), written)?;
            queue(work, Build::Record(names), children);
        }
        TypeBody::Wrapper(representation) => {
            let inner = field(tagged(node, "@wrapper")?, "value")?;
            queue(
                work,
                Build::Wrapper,
                vec![(inner, representation.instantiate(arguments))],
            );
        }
        TypeBody::Variant(_) => {
            let fields = tagged(node, "@enum")?;
            let case = atom(field(fields, "variant")?)?;
            let declared = definition
                .case(case)
                .ok_or_else(|| format!("`@{case}` is no case of this type"))?;
            let (names, children) = if declared.fields.is_empty() {
                (Vec::new(), Vec::new())
            } else {
                let written = record(field(fields, "payload")?)?;
                named(&instantiate(&declared.fields), written)?
            };
            queue(work, Build::Variant(case.to_owned(), names), children);
        }
    }
    Ok(())
}

/// The type a `@type.v2` encoding `node` writes, at nesting `depth`. The
/// recursion is bounded by [`Type::MAX_DEPTH`], past which an encoding is
/// refused.
fn decode_type(node: &DataNode, depth: usize) -> Result<Type, String> {
    if depth > Type::MAX_DEPTH {
        return Err(format!(
            "a type nested more than {} levels",
            Type::MAX_DEPTH
        ));
    }
    let next = depth.saturating_add(1);
    let list = |node: &DataNode| {
        elements(node)?
            .iter()
            .map(|item| decode_type(item, next))
            .collect::<Result<Vec<_>, String>>()
    };
    let identity = |fields: &[DataField]| {
        let DataValue::String(seed) = field(fields, "seed")?.value() else {
            return Err("a seed is a string".to_owned());
        };
        TypeId::new(atom(field(fields, "path")?)?, seed.clone())
            .map_err(|error| error.to_string())
    };
    if let DataValue::Atom(_) = node.value() {
        return Ok(match atom(node)? {
            "i8" => Type::I8,
            "i16" => Type::I16,
            "i32" => Type::I32,
            "i64" => Type::I64,
            "u8" => Type::U8,
            "u16" => Type::U16,
            "u32" => Type::U32,
            "u64" => Type::U64,
            "f32" => Type::F32,
            "f64" => Type::F64,
            "char" => Type::Char,
            "atom" => Type::Atom,
            "void" => Type::Void,
            "any" => Type::Any,
            other => return Err(format!("`@{other}` is no type of a value")),
        });
    }
    let fields = record(node)?;
    Ok(match atom(field(fields, "kind")?)? {
        "atomSingleton" => {
            Type::AtomSingleton(atom(field(fields, "atom")?)?.to_owned())
        }
        "list" => {
            let [element] = <[Type; 1]>::try_from(list(field(fields, "arguments")?)?)
                .map_err(|_| "a list type has one argument".to_owned())?;
            Type::List(Box::new(element))
        }
        "tuple" => Type::Tuple(list(field(fields, "arguments")?)?),
        "record" => {
            let written = record(field(fields, "fields")?)?;
            let entries = written
                .iter()
                .map(|field| {
                    Ok((field.name().to_owned(), decode_type(field.value(), next)?))
                })
                .collect::<Result<Vec<_>, String>>()?;
            Type::Record(NamedTypes::new(entries).map_err(|error| error.to_string())?)
        }
        "declared" => {
            Type::Declared(identity(fields)?, list(field(fields, "arguments")?)?)
        }
        "interface" => {
            let DataValue::Dict(choices) = field(fields, "choices")?.value() else {
                return Err("an interface's choices are a dict".to_owned());
            };
            let choices = choices
                .iter()
                .map(|entry| {
                    let DataValue::String(name) = entry.key().value() else {
                        return Err("a choice is named by a string".to_owned());
                    };
                    Ok((name.clone(), decode_type(entry.value(), next)?))
                })
                .collect::<Result<Vec<_>, String>>()?;
            Type::Interface(
                identity(fields)?,
                list(field(fields, "arguments")?)?,
                NamedTypes::new(choices).map_err(|error| error.to_string())?,
            )
        }
        other => return Err(format!("`@{other}` is no type of a value")),
    })
}
