//! The expression root: the function of an `interpret` case, run by an
//! executor other than the interpreter and observed as `@value.v2`.
//!
//! `docs/roadmap/v0.0.3/m1/README.md`, "Harness roots and private
//! observation". The root is the checked program of the case, the one the
//! interpreter runs. It lowers and verifies as any program, and Nexus hands
//! its result cell back ([`vibra_nexus::entry::Root`]). A stored value carries
//! no nominal identity, so the result is read in two steps:
//!
//! 1. [`vibra_nexus::tree::walk`] gives the structural tree of the cell, which
//!    says what the store holds; and
//! 2. a [`Rendering`] converts the tree at the checked result type of the root
//!    to the neutral value, and writes the `@value.v2` document with the
//!    encoder the interpreter uses.
//!
//! The types a [`Rendering`] converts are decided before anything runs, so a
//! root of another type is unavailable whole, by the name of its type, and no
//! value is ever guessed. A tree that does not fit its type is a failure of
//! the harness and no observation.
//!
//! The root has no host: it is given one that refuses every request.

use std::fmt;

use vibra_diagnostics::{Diagnostic, DiagnosticCode};
use vibra_exec::verified;
use vibra_interp::{MemoryBudget, RuntimeError};
use vibra_ir::arena::{class, kind};
use vibra_ir::authority::{
    GrantToken, HostCompletion, HostContext, HostFault, HostRequest, Issued,
    NarrowRequest, Narrowed, Receipt,
};
use vibra_ir::external::host::TestWorldOp;
use vibra_ir::{
    CheckedModuleSet, CheckedProgram, Library, ObservedValue, Type, TypeBody, Value,
};
use vibra_lower::{LowerError, Refusal, lower};
use vibra_nexus::Context;
use vibra_nexus::entry::{Root, Rooted};
use vibra_nexus::tree::{Node, Tree, walk};
use vibra_nexus_eval::Evaluator;

use crate::differential::Observation;
use crate::interpret::{check_verdict, unobserved_ending};
use crate::manifest::Verdict;

/// Why a root has no observation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RootError {
    /// The lowering refused the program; the refusal names the form. The root
    /// is unavailable.
    Refused(Refusal),
    /// The checked result type of the root is one no [`Rendering`] converts
    /// yet. The root is unavailable, and nothing of it ran.
    NotObserved(Type),
    /// The run ended in a trap, which has this code. No handler of an
    /// `interpret` case observes that ending.
    Trapped(DiagnosticCode),
    /// The tree of the result does not fit the checked result type: a failure
    /// of the harness.
    Misfit {
        /// The checked result type.
        expected: Type,
        /// What the store held instead.
        found: String,
    },
    /// The lowering accepted the program and what it produced cannot be
    /// stepped, or the run left the store in a state it must not: a defect of
    /// the toolchain, which the text describes.
    Defect(String),
}

impl RootError {
    /// Whether the executor refused the root whole, before any of it ran: the
    /// answer is unavailable, and every other is a failure.
    #[must_use]
    pub const fn is_unavailable(&self) -> bool {
        matches!(self, Self::Refused(_) | Self::NotObserved(_))
    }
}

impl fmt::Display for RootError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(refusal) => refusal.fmt(formatter),
            Self::NotObserved(ty) => {
                write!(formatter, "not observed: a result of type {ty}")
            }
            Self::Trapped(code) => formatter.write_str(&unobserved_ending(*code)),
            Self::Misfit { expected, found } => write!(
                formatter,
                "the result does not fit its checked type: expected a value of \
                 {expected}, and the store holds {found}"
            ),
            Self::Defect(reason) => formatter.write_str(reason),
        }
    }
}

impl std::error::Error for RootError {}

/// How a tree is read at one checked type.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Shape {
    /// A scalar of the 32-bit slot that is no more than 255.
    U8,
    /// The scalar zero.
    Void,
    /// A scalar of the 32-bit slot: the index of the case, whose names these
    /// are in declared order.
    Bool(Vec<String>),
    /// Text of the kind `STR`.
    Str,
}

/// The conversion of a structural tree at one checked type, which is closed
/// and fixed before the value exists.
#[derive(Clone, Debug)]
pub struct Rendering<'s> {
    set: &'s CheckedModuleSet,
    value_type: Type,
    shape: Shape,
}

impl<'s> Rendering<'s> {
    /// The conversion at `value_type`, whose declared types are those of
    /// `set`.
    ///
    /// # Errors
    ///
    /// [`RootError::NotObserved`] for every type but `Bool`, `U8`, `Str` and
    /// `Void`.
    pub fn at(set: &'s CheckedModuleSet, value_type: &Type) -> Result<Self, RootError> {
        let shape = match value_type {
            Type::U8 => Some(Shape::U8),
            Type::Void => Some(Shape::Void),
            Type::Declared(id, arguments) if arguments.is_empty() => {
                match set.library().library_of(id) {
                    Some(Library::Str) => Some(Shape::Str),
                    Some(Library::Bool) => bool_cases(set, value_type).map(Shape::Bool),
                    _ => None,
                }
            }
            _ => None,
        };
        match shape {
            Some(shape) => Ok(Self {
                set,
                value_type: value_type.clone(),
                shape,
            }),
            None => Err(RootError::NotObserved(value_type.clone())),
        }
    }

    /// The conversion at the result type of the entry of `program`.
    ///
    /// # Errors
    ///
    /// As [`Rendering::at`], and [`RootError::Defect`] for an entry that is no
    /// function with a result.
    pub fn of_entry(program: &'s CheckedProgram) -> Result<Self, RootError> {
        let set: &CheckedModuleSet = program.module_set();
        let signature = set
            .functions()
            .get(program.entry())
            .map(|function| function.signature.type_info());
        match signature {
            Some(Type::Fn(signature)) => Self::at(set, &signature.result),
            _ => Err(RootError::Defect(
                "the root is no function with a result".to_owned(),
            )),
        }
    }

    /// The type the conversion is at.
    #[must_use]
    pub const fn value_type(&self) -> &Type {
        &self.value_type
    }

    /// The neutral value `tree` is at the type of this conversion.
    ///
    /// # Errors
    ///
    /// [`RootError::Misfit`] for a tree that is no value of the type.
    pub fn value(&self, tree: &Tree) -> Result<Value, RootError> {
        let node = tree.node(Tree::ROOT);
        let small = |limit: u64| match node {
            Some(Node::Scalar { class, bits })
                if *class == class::I32 && *bits <= limit =>
            {
                Some(*bits)
            }
            _ => None,
        };
        let value = match &self.shape {
            Shape::U8 => small(u64::from(u8::MAX))
                .and_then(|bits| u8::try_from(bits).ok())
                .map(Value::U8),
            Shape::Void => small(0).map(|_| Value::Void),
            Shape::Bool(cases) => small(u64::from(u32::MAX))
                .and_then(|index| cases.get(usize::try_from(index).ok()?))
                .map(|case| Value::Variant {
                    case: case.clone(),
                    fields: Vec::new(),
                }),
            Shape::Str => match node {
                Some(Node::Text { kind, text }) if *kind == kind::STR => {
                    Some(Value::Str(text.clone()))
                }
                _ => None,
            },
        };
        value.ok_or_else(|| RootError::Misfit {
            expected: self.value_type.clone(),
            found: node.map_or_else(|| "nothing".to_owned(), described),
        })
    }

    /// The canonical bytes of the `@value.v2` document of `tree` at the type
    /// of this conversion, written by the encoder the interpreter uses.
    ///
    /// # Errors
    ///
    /// As [`Rendering::value`].
    pub fn document(&self, tree: &Tree) -> Result<String, RootError> {
        let value = self.value(tree)?;
        ObservedValue::new(self.value_type.clone(), value)
            .encode(self.set.types())
            .map_err(|error| RootError::Misfit {
                expected: self.value_type.clone(),
                found: error.to_string(),
            })
    }
}

/// The names of the cases of the type playing `@bool`, in declared order, when
/// none of them has a field.
fn bool_cases(set: &CheckedModuleSet, ty: &Type) -> Option<Vec<String>> {
    let Type::Declared(id, _) = ty else {
        return None;
    };
    let TypeBody::Variant(cases) = set.types().definition(id)?.body() else {
        return None;
    };
    cases
        .iter()
        .map(|case| case.fields.is_empty().then(|| case.name.clone()))
        .collect()
}

/// What a node is, for a person: its layout, and no more of its content than
/// tells it from another.
fn described(node: &Node) -> String {
    match node {
        Node::Scalar { class, bits } => {
            format!("a scalar of class {class} with the bits {bits:#x}")
        }
        Node::Object {
            kind,
            variant,
            cells,
        } => format!(
            "an object of kind {kind}, variant {variant}, with {} cells",
            cells.len()
        ),
        Node::Text { kind, text } => {
            format!("text of kind {kind} of {} scalars", text.chars().count())
        }
        Node::Bytes { kind, bytes } => {
            format!("bytes of kind {kind}, {} of them", bytes.len())
        }
        Node::Opaque { kind } => format!("a sealed value of kind {kind}"),
    }
}

/// The host of a root: it refuses every request, so a root that makes one
/// traps, and holds nothing a request could reach.
#[derive(Clone, Copy, Debug, Default)]
struct NoHost;

impl NoHost {
    fn refuse<T>() -> Result<T, HostFault> {
        Err(HostFault::InvalidHostValue(
            "a harness root has no host".to_owned(),
        ))
    }
}

impl HostContext for NoHost {
    fn host(&mut self, _: HostRequest<'_>) -> Result<HostCompletion, HostFault> {
        Self::refuse()
    }

    fn commit(&mut self, _: Receipt) -> Result<(), HostFault> {
        Self::refuse()
    }

    fn narrow(&mut self, _: NarrowRequest<'_>) -> Result<Narrowed, HostFault> {
        Self::refuse()
    }

    fn test_world(
        &mut self,
        _: TestWorldOp,
        _: GrantToken,
        _: &[Value],
        _: u64,
    ) -> Result<Issued, HostFault> {
        Self::refuse()
    }
}

/// Runs `root` in a fresh context that admits the bytes of `budget`, on a host
/// that refuses every request, and reads what it observed as the `interpret`
/// handler reads the interpreter's: the `@value.v2` document of a result,
/// rendered by `rendering`, or the host event of memory exhaustion, with
/// verdict `unknown`, its diagnostic after `diagnostics`, and no document.
///
/// # Errors
///
/// [`RootError::Trapped`] for a run that ended in a trap,
/// [`RootError::Misfit`] for a result that is no value of the type of
/// `rendering`, and [`RootError::Defect`] for a result the store does not hold
/// and for a run after which the live size is not what the module values keep.
pub fn observe_root(
    root: &Root<'_>,
    rendering: &Rendering<'_>,
    budget: MemoryBudget,
    mut diagnostics: Vec<Diagnostic>,
) -> Result<Observation, RootError> {
    let mut host = NoHost;
    let globals = usize::try_from(root.globals).unwrap_or(usize::MAX);
    let mut ctx = Context::new(budget.bytes, globals, &mut host);
    let tree = match root.enter_in(&mut ctx) {
        Rooted::Returned(cell) => {
            let tree = walk(ctx.store(), cell);
            let dropped = ctx.store().drop_cell(cell);
            let held = tree.and_then(|tree| dropped.map(|()| tree));
            Some(held.map_err(|_| {
                RootError::Defect("the result is no value of the store".to_owned())
            })?)
        }
        Rooted::MemoryExhausted => None,
        Rooted::Trap { trap, .. } => return Err(RootError::Trapped(trap.code())),
    };
    let live = ctx.live_size();
    if ctx.retained() != Ok(live) {
        return Err(RootError::Defect(format!(
            "the run left {live} bytes live, and its module values keep {:?}",
            ctx.retained()
        )));
    }
    let observation = |verdict, host_event, diagnostics, document| Observation {
        verdict,
        host_event,
        diagnostics: Some(diagnostics),
        document,
        dispatches: None,
        process: None,
    };
    match tree {
        Some(tree) => {
            let document = rendering.document(&tree)?;
            Ok(observation(
                check_verdict(&diagnostics),
                None,
                diagnostics,
                Some(document),
            ))
        }
        None => {
            let exhausted = RuntimeError::MemoryExhausted { budget };
            diagnostics.push(exhausted.diagnostic());
            Ok(observation(
                Verdict::Unknown,
                Some(exhausted.code()),
                diagnostics,
                None,
            ))
        }
    }
}

/// Lowers and verifies `program`, the checked program of an `interpret` case,
/// and runs its entry as a root on the stepper, with `quota` checkpoints for
/// one call of the dispatcher and under `budget`. `diagnostics` are those of
/// the check, which the observation reports first.
///
/// # Errors
///
/// [`RootError::Refused`] when the lowering refuses the program and
/// [`RootError::NotObserved`] when its result type is not converted: nothing
/// ran. Otherwise as [`observe_root`], and [`RootError::Defect`] for a lowered
/// program that cannot be stepped.
pub fn run_stepper_root(
    program: &CheckedProgram,
    quota: u64,
    budget: MemoryBudget,
    diagnostics: Vec<Diagnostic>,
) -> Result<Observation, RootError> {
    let lowered = lower(program).map_err(|error| match error {
        LowerError::Refused(refusal, _) => RootError::Refused(refusal),
        LowerError::LeafCount { .. } | LowerError::Malformed(_) => {
            RootError::Defect(format!("the lowering failed: {error}"))
        }
    })?;
    let rendering = Rendering::of_entry(program)?;
    let lowered = verified(&lowered).map_err(|error| {
        RootError::Defect(format!("the lowered program does not verify: {error:?}"))
    })?;
    let code = Evaluator::from_verified(lowered).map_err(|error| {
        RootError::Defect(format!("the stepper rejects the program: {error:?}"))
    })?;
    let root = code.root(quota).ok_or_else(|| {
        RootError::Defect(
            "the root takes a parameter, which only a launch fills".into(),
        )
    })?;
    observe_root(&root, &rendering, budget, diagnostics)
}
