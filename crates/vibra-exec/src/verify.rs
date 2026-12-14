//! The verifier: what must hold of a [`Program`] before anything executes it.
//!
//! The rules are numbered so a failing program, a test, and the design
//! (`docs/roadmap/nexus/design.md`, "Verification rules") name the same thing:
//!
//! - **V1** the program has a function; the entry names a function with no
//!   environment and one parameter for each entry parameter of the program;
//!   and every module-value initializer names a function with no parameter
//!   and no environment;
//! - **V2** every function has a block, every block is reachable from block
//!   `0`, and the frame holds the function's entry slots and at most
//!   [`MAX_SLOTS`] slots;
//! - **V3** every block, slot, function, constant, module value, origin, and
//!   registry row an instruction or terminator names exists;
//! - **V4** a direct call names a function without an environment and passes
//!   exactly its parameters, as does a plan at construction; an await
//!   borrows a plan and supplies no further arguments; a function value
//!   names a function with an environment; a
//!   scalar operation passes exactly its operands, and so does an intrinsic
//!   of a row of [`crate::INTRINSIC_ROWS`]; no build names a sealed kind;
//!   every parameter of the entry holds a reference; and every operand,
//!   branch or switch selector, object read, indirect callee, and direct call
//!   argument agrees with the cell class required of it across copies, moves,
//!   transfers, and control-flow joins;
//! - **V5** no operand list that is consumed names a slot twice; and
//! - **V6** on every path, a slot is full where it is read and empty where it
//!   is written.
//!
//! V4 and V6 run together as a forward data-flow analysis over slot occupancy
//! and observed cell classes. Where two paths disagree about occupancy, the
//! slot is *unknown* at the join: it may be neither read nor written until an
//! [`Inst::Drop`] empties it. Where two paths both leave a slot full, their
//! observed classes union at the join, so a class mismatch along any reaching
//! path is rejected.

use std::fmt;

use vibra_ir::external::CompilerIntrinsic;
use vibra_ir::external::host::{HostOp, HostType};

use crate::{
    Block, BlockId, Callee, FuncId, Function, HOST_ROWS, Inst, MAX_SLOTS, ObjectKind,
    OriginId, Program, ReplyShape, ScalarClass, Slot, Terminator, intrinsic_rule,
};

/// The cell class of a value in execution IR.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ValueClass {
    /// A scalar cell of one width class.
    Scalar(ScalarClass),
    /// A reference to an arena object.
    Ref,
}

impl ValueClass {
    const fn mask(self) -> ClassMask {
        match self {
            Self::Scalar(class) => ClassMask::from_scalar(class),
            Self::Ref => ClassMask::REF,
        }
    }
}

/// The cell class an instruction or terminator requires of an operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExpectedClass {
    /// One exact scalar class.
    Scalar(ScalarClass),
    /// An integer scalar (`I32` or `I64`), as required by `Branch` and `Switch`.
    IntScalar,
    /// A reference to an arena object.
    Ref,
    /// A reference to a plan. Unknown references are checked on transfer.
    Plan,
}

impl ExpectedClass {
    const fn mask(self) -> ClassMask {
        match self {
            Self::Scalar(class) => ClassMask::from_scalar(class),
            Self::IntScalar => ClassMask::INT_SCALAR,
            Self::Plan => ClassMask::PLAN,
            Self::Ref => ClassMask::REF,
        }
    }
}

/// Why a program was rejected, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifyError {
    /// The function the violation is in, when it is in one.
    pub function: Option<FuncId>,
    /// The block the violation is in, when it is in one.
    pub block: Option<BlockId>,
    /// The violation.
    pub kind: VerifyErrorKind,
}

/// One violation of the verification rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VerifyErrorKind {
    /// V1: the program has no function.
    NoFunctions,
    /// V1: the entry or an initializer names no function.
    MissingRoot(FuncId),
    /// V1: the entry takes an environment, or an initializer takes a
    /// parameter or an environment.
    RootTakesOperands(FuncId),
    /// V1: the entry function's parameter count differs from the number of
    /// entry parameters the program carries.
    EntryParamCount {
        /// The parameters the entry function takes.
        expected: usize,
        /// The entry parameters the program carries.
        found: usize,
    },
    /// V2: the function has no block.
    NoBlocks,
    /// V2: the frame is smaller than the parameters and the environment.
    FrameTooSmall,
    /// V2: the frame is larger than [`MAX_SLOTS`].
    FrameTooLarge,
    /// V2: no path from the entry block reaches the block.
    UnreachableBlock,
    /// V3: a block that does not exist.
    UnknownBlock(BlockId),
    /// V3: a slot outside the frame.
    UnknownSlot(Slot),
    /// V3: a function that does not exist.
    UnknownFunction(FuncId),
    /// V3: a constant that does not exist.
    UnknownConstant(u32),
    /// V3: a module value that does not exist.
    UnknownGlobal(u32),
    /// V3: an origin ordinal past the origin table.
    UnknownOrigin(OriginId),
    /// V3: a value that names no row of the `@compiler` registry: a negation
    /// of an unsigned type, or a conversion of a type to itself.
    UnknownIntrinsic(CompilerIntrinsic),
    /// V3: an operation outside [`HOST_ROWS`].
    UnsupportedHostRow(HostOp),
    /// V4: the result or its error cases do not have a one-to-one
    /// assignment of declared indices.
    InvalidReplyShape(HostOp),
    /// V4: an operand count that differs from what the callee takes.
    Arity {
        /// The count the callee or the operation takes.
        expected: usize,
        /// The count passed.
        found: usize,
    },
    /// V4: an operand's cell class does not match what the operation requires.
    ClassMismatch {
        /// The slot holding the incompatible value.
        slot: Slot,
        /// The class required at this operand position.
        expected: ExpectedClass,
        /// A concrete class observed to reach the slot that violates `expected`.
        found: ValueClass,
    },
    /// V4: a direct call of a function that takes an environment.
    DirectCallNeedsEnvironment(FuncId),
    /// V4: a function value over a function that takes no environment.
    FunctionValueWithoutEnvironment(FuncId),
    /// V4: a build of a sealed kind, which only the runtime makes.
    SealedKindBuilt(ObjectKind),
    /// V5: a consumed operand list names a slot twice.
    ConsumedTwice(Slot),
    /// V6: a read of a slot that is not full on every path.
    ReadOfEmpty(Slot),
    /// V6: a write of a slot that is not empty on every path.
    WriteOfFull(Slot),
}

impl VerifyErrorKind {
    /// The violation's name, as [`crate::RULES`] lists it: the name of the
    /// variant.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::NoFunctions => "NoFunctions",
            Self::MissingRoot(_) => "MissingRoot",
            Self::RootTakesOperands(_) => "RootTakesOperands",
            Self::EntryParamCount { .. } => "EntryParamCount",
            Self::NoBlocks => "NoBlocks",
            Self::FrameTooSmall => "FrameTooSmall",
            Self::FrameTooLarge => "FrameTooLarge",
            Self::UnreachableBlock => "UnreachableBlock",
            Self::UnknownBlock(_) => "UnknownBlock",
            Self::UnknownSlot(_) => "UnknownSlot",
            Self::UnknownFunction(_) => "UnknownFunction",
            Self::UnknownConstant(_) => "UnknownConstant",
            Self::UnknownGlobal(_) => "UnknownGlobal",
            Self::UnknownOrigin(_) => "UnknownOrigin",
            Self::UnknownIntrinsic(_) => "UnknownIntrinsic",
            Self::UnsupportedHostRow(_) => "UnsupportedHostRow",
            Self::InvalidReplyShape(_) => "InvalidReplyShape",
            Self::Arity { .. } => "Arity",
            Self::ClassMismatch { .. } => "ClassMismatch",
            Self::DirectCallNeedsEnvironment(_) => "DirectCallNeedsEnvironment",
            Self::FunctionValueWithoutEnvironment(_) => {
                "FunctionValueWithoutEnvironment"
            }
            Self::SealedKindBuilt(_) => "SealedKindBuilt",
            Self::ConsumedTwice(_) => "ConsumedTwice",
            Self::ReadOfEmpty(_) => "ReadOfEmpty",
            Self::WriteOfFull(_) => "WriteOfFull",
        }
    }
}

impl fmt::Display for VerifyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "invalid execution IR")?;
        if let Some(function) = self.function {
            write!(formatter, " in function {}", function.0)?;
        }
        if let Some(block) = self.block {
            write!(formatter, ", block {}", block.0)?;
        }
        write!(formatter, ": {:?}", self.kind)
    }
}

impl std::error::Error for VerifyError {}

/// A bitmask of concrete [`ValueClass`]es observed to reach a full slot.
///
/// An empty mask (`ANY`) means no concrete class is known yet (such as an
/// unconstrained parameter, an extracted cell, or the result of an indirect
/// call or of an intrinsic whose row has no rule). Any bit set in the mask
/// must be permitted wherever the slot is used with a class constraint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ClassMask(u8);

impl ClassMask {
    const ANY: Self = Self(0);
    const I32: Self = Self(1 << 0);
    const I64: Self = Self(1 << 1);
    const F32: Self = Self(1 << 2);
    const F64: Self = Self(1 << 3);
    // Both are reference cells. Keep their provenance through copies,
    // joins and parameter constraints to reject an await of a known tuple.
    const OBJECT: Self = Self(1 << 4);
    const PLAN: Self = Self(1 << 5);
    const REF: Self = Self(Self::OBJECT.0 | Self::PLAN.0);
    const INT_SCALAR: Self = Self(Self::I32.0 | Self::I64.0);
    const ALL: Self =
        Self(Self::I32.0 | Self::I64.0 | Self::F32.0 | Self::F64.0 | Self::REF.0);

    const fn from_scalar(class: ScalarClass) -> Self {
        match class {
            ScalarClass::I32 => Self::I32,
            ScalarClass::I64 => Self::I64,
            ScalarClass::F32 => Self::F32,
            ScalarClass::F64 => Self::F64,
        }
    }

    const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    const fn intersect(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The first concrete class in `self`, in fixed declaration order.
    const fn first_class(self) -> Option<ValueClass> {
        if (self.0 & Self::I32.0) != 0 {
            Some(ValueClass::Scalar(ScalarClass::I32))
        } else if (self.0 & Self::I64.0) != 0 {
            Some(ValueClass::Scalar(ScalarClass::I64))
        } else if (self.0 & Self::F32.0) != 0 {
            Some(ValueClass::Scalar(ScalarClass::F32))
        } else if (self.0 & Self::F64.0) != 0 {
            Some(ValueClass::Scalar(ScalarClass::F64))
        } else if (self.0 & Self::REF.0) != 0 {
            Some(ValueClass::Ref)
        } else {
            None
        }
    }

    /// The first class in `self` that is disallowed by `allowed`, if any.
    const fn first_disallowed(self, allowed: Self) -> Option<ValueClass> {
        Self(self.0 & !allowed.0).first_class()
    }
}

/// What is known about a full slot at one program point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SlotInfo {
    /// Concrete classes observed to reach this slot.
    mask: ClassMask,
    /// The function parameter this value came from directly (through copies
    /// and moves), when every reaching path agrees on the same parameter.
    param: Option<u32>,
}

impl SlotInfo {
    const ANY: Self = Self {
        mask: ClassMask::ANY,
        param: None,
    };

    const fn known(mask: ClassMask) -> Self {
        Self { mask, param: None }
    }

    /// The parameter `index` of a function, of which `mask` is known.
    const fn parameter(index: u32, mask: ClassMask) -> Self {
        Self {
            mask,
            param: Some(index),
        }
    }

    const fn join(self, other: Self) -> Self {
        let param = match (self.param, other.param) {
            (Some(a), Some(b)) if a == b => Some(a),
            _ => None,
        };
        Self {
            mask: self.mask.union(other.mask),
            param,
        }
    }
}

/// The state of one slot at one program point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Empty,
    Full(SlotInfo),
    Unknown,
}

impl State {
    const fn join(self, other: Self) -> Self {
        match (self, other) {
            (Self::Empty, Self::Empty) => Self::Empty,
            (Self::Full(a), Self::Full(b)) => Self::Full(a.join(b)),
            _ => Self::Unknown,
        }
    }
}

/// Inter-procedural class summary of one function, monotonically refined until
/// a fixed point.
#[derive(Clone, Debug, PartialEq, Eq)]
struct FunctionSummary {
    /// For each parameter, the classes still permitted by every class-checking
    /// use of that parameter inside the function.
    param_allowed: Vec<ClassMask>,
    /// The tightest [`ExpectedClass`] recorded for each constrained parameter.
    param_expected: Vec<Option<ExpectedClass>>,
    /// Concrete classes returned by the function independent of polymorphic
    /// parameter pass-through.
    return_mask: ClassMask,
}

impl FunctionSummary {
    fn new(function: &Function) -> Self {
        let count = usize::try_from(function.params).unwrap_or(0);
        Self {
            param_allowed: vec![ClassMask::ALL; count],
            param_expected: vec![None; count],
            return_mask: ClassMask::ANY,
        }
    }
}

/// Verifies `program` against V1 to V6.
///
/// # Errors
///
/// The first violation found, in function, block, and instruction order.
pub fn verify(program: &Program) -> Result<(), VerifyError> {
    let root = |kind| VerifyError {
        function: None,
        block: None,
        kind,
    };
    if program.functions.is_empty() {
        return Err(root(VerifyErrorKind::NoFunctions));
    }
    let entry = program
        .function(program.entry)
        .ok_or_else(|| root(VerifyErrorKind::MissingRoot(program.entry)))?;
    if entry.env {
        return Err(root(VerifyErrorKind::RootTakesOperands(program.entry)));
    }
    let entry_params = usize::try_from(entry.params).unwrap_or(usize::MAX);
    if entry_params != program.entry_params.len() {
        return Err(root(VerifyErrorKind::EntryParamCount {
            expected: entry_params,
            found: program.entry_params.len(),
        }));
    }
    for id in program.globals.iter().copied() {
        let function = program
            .function(id)
            .ok_or_else(|| root(VerifyErrorKind::MissingRoot(id)))?;
        if function.entry_slots() != 0 {
            return Err(root(VerifyErrorKind::RootTakesOperands(id)));
        }
    }
    // Check frame bounds before allocating per-parameter summaries so V2 stays
    // bounded on untrusted inputs.
    for (index, function) in program.functions.iter().enumerate() {
        let id = FuncId(u32::try_from(index).unwrap_or(u32::MAX));
        let at = |kind| VerifyError {
            function: Some(id),
            block: None,
            kind,
        };
        if function.blocks.is_empty() {
            return Err(at(VerifyErrorKind::NoBlocks));
        }
        if function.slots < function.entry_slots() {
            return Err(at(VerifyErrorKind::FrameTooSmall));
        }
        if function.slots > MAX_SLOTS {
            return Err(at(VerifyErrorKind::FrameTooLarge));
        }
    }

    let mut summaries: Vec<FunctionSummary> =
        program.functions.iter().map(FunctionSummary::new).collect();
    loop {
        let mut changed = false;
        for (index, function) in program.functions.iter().enumerate() {
            let id = FuncId(u32::try_from(index).unwrap_or(u32::MAX));
            let Some(mut next_summary) = summaries.get(index).cloned() else {
                continue;
            };
            Checker {
                program,
                function,
                id,
                summaries: &summaries,
                own_summary: &mut next_summary,
            }
            .check()?;
            if let Some(slot) = summaries.get_mut(index)
                && *slot != next_summary
            {
                *slot = next_summary;
                changed = true;
            }
        }
        if !changed {
            return Ok(());
        }
    }
}

/// A [`Program`] that passed [`verify`]. The only way to build one is
/// [`verified`], so a consumer that takes `Verified` (the code generator and
/// the stepper) is handed a checked program by the compiler, not by convention.
///
/// It borrows the program, so the program cannot change while the proof is
/// held.
#[derive(Clone, Copy, Debug)]
pub struct Verified<'p>(&'p Program);

impl<'p> Verified<'p> {
    /// The verified program.
    #[must_use]
    pub const fn program(self) -> &'p Program {
        self.0
    }
}

/// Verifies `program` and, when it passes, wraps it as [`Verified`].
///
/// # Errors
///
/// The first violation, exactly as [`verify`] reports it.
pub fn verified(program: &Program) -> Result<Verified<'_>, VerifyError> {
    verify(program)?;
    Ok(Verified(program))
}

struct Checker<'p> {
    program: &'p Program,
    function: &'p Function,
    id: FuncId,
    summaries: &'p [FunctionSummary],
    own_summary: &'p mut FunctionSummary,
}

type Check<T = ()> = Result<T, VerifyErrorKind>;

impl Checker<'_> {
    fn check(&mut self) -> Result<(), VerifyError> {
        let func_id = self.id;
        let at = |block: Option<BlockId>| {
            move |kind| VerifyError {
                function: Some(func_id),
                block,
                kind,
            }
        };
        let slots = usize::try_from(self.function.slots).unwrap_or(usize::MAX);
        let params = usize::try_from(self.function.params).unwrap_or(usize::MAX);
        // A parameter of the program's entry is a grant or an `Option` of
        // one, a reference either way; of any other function's parameter
        // nothing is known but what its callers pass.
        let filled = if self.id == self.program.entry {
            ClassMask::OBJECT
        } else {
            ClassMask::ANY
        };
        let mut entry = vec![State::Empty; slots];
        for (index, state) in entry.iter_mut().take(params).enumerate() {
            let param = u32::try_from(index).unwrap_or(u32::MAX);
            *state = State::Full(SlotInfo::parameter(param, filled));
        }
        if self.function.env
            && let Some(env_slot) = entry.get_mut(params)
        {
            *env_slot = State::Full(SlotInfo::known(ClassMask::OBJECT));
        }
        // The state on entry to each block, once some path has reached it.
        let mut reached: Vec<Option<Vec<State>>> =
            vec![None; self.function.blocks.len()];
        if let Some(first) = reached.first_mut() {
            *first = Some(entry);
        }
        let mut work = vec![BlockId(0)];
        while let Some(id) = work.pop() {
            let Some(block) = self.function.blocks.get(id.index()) else {
                return Err(at(Some(id))(VerifyErrorKind::UnknownBlock(id)));
            };
            let Some(Some(mut state)) = reached.get(id.index()).cloned() else {
                continue;
            };
            let successors = self.block(block, &mut state).map_err(at(Some(id)))?;
            for (target, state) in successors {
                let Some(known) = reached.get_mut(target.index()) else {
                    return Err(at(Some(id))(VerifyErrorKind::UnknownBlock(target)));
                };
                match known {
                    None => {
                        *known = Some(state);
                        work.push(target);
                    }
                    Some(known) => {
                        let mut changed = false;
                        for (old, new) in known.iter_mut().zip(&state) {
                            let joined = old.join(*new);
                            if joined != *old {
                                *old = joined;
                                changed = true;
                            }
                        }
                        if changed {
                            work.push(target);
                        }
                    }
                }
            }
        }
        // A block no path reaches has no state to check it in, and a code
        // generator would still emit it, so it is rejected rather than skipped.
        for (index, state) in reached.iter().enumerate() {
            if state.is_none() {
                let id = BlockId(u32::try_from(index).unwrap_or(u32::MAX));
                return Err(at(Some(id))(VerifyErrorKind::UnreachableBlock));
            }
        }
        Ok(())
    }

    /// Checks one block from `state` and answers the state it hands to each
    /// successor.
    fn block(
        &mut self,
        block: &Block,
        state: &mut [State],
    ) -> Result<Vec<(BlockId, Vec<State>)>, VerifyErrorKind> {
        for inst in &block.insts {
            self.inst(inst, state)?;
        }
        let mut out = Vec::new();
        match &block.term {
            Terminator::Jump(target) => out.push((*target, state.to_vec())),
            Terminator::Branch {
                cond,
                then_block,
                else_block,
            } => {
                let info = read(state, *cond)?;
                self.require_class(*cond, info, ExpectedClass::IntScalar)?;
                out.push((*then_block, state.to_vec()));
                out.push((*else_block, state.to_vec()));
            }
            Terminator::Switch {
                value,
                targets,
                default,
            } => {
                let info = read(state, *value)?;
                self.require_class(*value, info, ExpectedClass::IntScalar)?;
                for target in targets.iter().chain(std::iter::once(default)) {
                    out.push((*target, state.to_vec()));
                }
            }
            Terminator::Call {
                callee,
                args,
                dst,
                resume,
            } => {
                self.callee(state, *callee, args)?;
                let returned = match callee {
                    Callee::Direct(id) => self
                        .summaries
                        .get(id.index())
                        .map_or(ClassMask::ANY, |summary| summary.return_mask),
                    Callee::Indirect(_) | Callee::Plan { .. } => ClassMask::ANY,
                };
                write(state, *dst, SlotInfo::known(returned))?;
                out.push((*resume, state.to_vec()));
            }
            Terminator::TailCall { callee, args } => {
                self.callee(state, *callee, args)?;
            }
            Terminator::Host {
                op,
                grant,
                args,
                shape,
                dst,
                resume,
            } => {
                self.host(state, *op, *grant, args, shape)?;
                write(state, *dst, SlotInfo::known(ClassMask::OBJECT))?;
                out.push((*resume, state.to_vec()));
            }
            Terminator::Global {
                global,
                dst,
                resume,
            } => {
                let Some(init) = self.program.globals.get(global.index()).copied()
                else {
                    return Err(VerifyErrorKind::UnknownGlobal(global.0));
                };
                let returned = self
                    .summaries
                    .get(init.index())
                    .map_or(ClassMask::ANY, |summary| summary.return_mask);
                write(state, *dst, SlotInfo::known(returned))?;
                out.push((*resume, state.to_vec()));
            }
            Terminator::Return { value } => {
                let consumed = consume(state, &[*value])?;
                if let Some(info) = consumed.first() {
                    self.own_summary.return_mask =
                        self.own_summary.return_mask.union(info.mask);
                }
            }
            Terminator::Trap { origin, .. } => self.origin(*origin)?,
        }
        for (target, _) in &out {
            if self.function.blocks.get(target.index()).is_none() {
                return Err(VerifyErrorKind::UnknownBlock(*target));
            }
        }
        Ok(out)
    }

    fn host(
        &mut self,
        state: &mut [State],
        op: HostOp,
        grant: Slot,
        args: &[Slot],
        shape: &ReplyShape,
    ) -> Check {
        if !HOST_ROWS.contains(&op) {
            return Err(VerifyErrorKind::UnsupportedHostRow(op));
        }
        let row = op.row();
        self.require_class(grant, read(state, grant)?, ExpectedClass::Ref)?;
        if args.len() != row.parameters.len() {
            return Err(VerifyErrorKind::Arity {
                expected: row.parameters.len(),
                found: args.len(),
            });
        }
        for (&arg, param) in args.iter().zip(row.parameters) {
            let class = match param.ty {
                HostType::U64 => ExpectedClass::Scalar(ScalarClass::I64),
                HostType::Str | HostType::Bytes | HostType::RelativePath => {
                    ExpectedClass::Ref
                }
                _ => return Err(VerifyErrorKind::UnsupportedHostRow(op)),
            };
            self.require_class(arg, read(state, arg)?, class)?;
        }
        // Bound both scans by the registry, even for a malformed shape.
        let cases = row.error.cases();
        if !matches!((shape.ok, shape.err), (0, 1) | (1, 0))
            || shape.cases.len() != cases.len()
            || !cases.iter().zip(0..).all(|(name, index)| {
                shape.cases.iter().any(|(case, _)| case == name)
                    && shape.cases.iter().any(|(_, position)| *position == index)
            })
        {
            return Err(VerifyErrorKind::InvalidReplyShape(op));
        }
        Ok(())
    }

    fn inst(&mut self, inst: &Inst, state: &mut [State]) -> Check {
        match inst {
            Inst::Scalar { dst, class, .. } => {
                write(state, *dst, SlotInfo::known(ClassMask::from_scalar(*class)))
            }
            Inst::Constant { dst, constant } => {
                if self.program.constants.get(constant.index()).is_none() {
                    return Err(VerifyErrorKind::UnknownConstant(constant.0));
                }
                write(state, *dst, SlotInfo::known(ClassMask::OBJECT))
            }
            Inst::Copy { dst, src } => {
                let info = read(state, *src)?;
                write(state, *dst, info)
            }
            Inst::Move { dst, src } => {
                let consumed = consume(state, &[*src])?;
                let info = consumed.first().copied().unwrap_or(SlotInfo::ANY);
                write(state, *dst, info)
            }
            Inst::Drop { slot } => {
                *slot_state(state, *slot)? = State::Empty;
                Ok(())
            }
            Inst::Op { dst, op, args } => {
                if args.len() != op.arity() {
                    return Err(VerifyErrorKind::Arity {
                        expected: op.arity(),
                        found: args.len(),
                    });
                }
                let expected = op.operand_classes();
                for (arg, class) in args.iter().zip(expected) {
                    let info = read(state, *arg)?;
                    self.require_class(*arg, info, ExpectedClass::Scalar(class))?;
                }
                write(
                    state,
                    *dst,
                    SlotInfo::known(ClassMask::from_scalar(op.result_class())),
                )
            }
            Inst::Intrinsic {
                dst,
                intrinsic,
                args,
                origin,
            } => {
                if !intrinsic.is_row() {
                    return Err(VerifyErrorKind::UnknownIntrinsic(*intrinsic));
                }
                self.origin(*origin)?;
                let Some(rule) = intrinsic_rule(*intrinsic) else {
                    // A row without a rule: its operands are borrowed and its
                    // result has no known class.
                    for arg in args {
                        read(state, *arg)?;
                    }
                    return write(state, *dst, SlotInfo::ANY);
                };
                if args.len() != rule.operands.len() {
                    return Err(VerifyErrorKind::Arity {
                        expected: rule.operands.len(),
                        found: args.len(),
                    });
                }
                for (arg, class) in args.iter().zip(rule.operands) {
                    let info = read(state, *arg)?;
                    self.require_class(*arg, info, *class)?;
                }
                write(state, *dst, SlotInfo::known(rule.result.mask()))
            }
            Inst::Build {
                dst, kind, cells, ..
            } => {
                if kind.is_sealed() {
                    return Err(VerifyErrorKind::SealedKindBuilt(*kind));
                }
                consume(state, cells)?;
                write(state, *dst, SlotInfo::known(ClassMask::OBJECT))
            }
            Inst::Cell { dst, object, .. } => {
                let info = read(state, *object)?;
                self.require_class(*object, info, ExpectedClass::Ref)?;
                write(state, *dst, SlotInfo::ANY)
            }
            Inst::Variant { dst, object } => {
                let info = read(state, *object)?;
                self.require_class(*object, info, ExpectedClass::Ref)?;
                write(state, *dst, SlotInfo::known(ClassMask::I32))
            }
            Inst::Plan {
                dst,
                function,
                captures,
            } => {
                // The destination must already be empty, even when it
                // appears among the captures consumed by the direct call.
                if *slot_state(state, *dst)? != State::Empty {
                    return Err(VerifyErrorKind::WriteOfFull(*dst));
                }
                self.callee(state, Callee::Direct(*function), captures)?;
                write(state, *dst, SlotInfo::known(ClassMask::PLAN))
            }
            Inst::Function {
                dst,
                function,
                captures,
            } => {
                let body = self
                    .program
                    .function(*function)
                    .ok_or(VerifyErrorKind::UnknownFunction(*function))?;
                if !body.env {
                    return Err(VerifyErrorKind::FunctionValueWithoutEnvironment(
                        *function,
                    ));
                }
                consume(state, captures)?;
                write(state, *dst, SlotInfo::known(ClassMask::OBJECT))
            }
        }
    }

    fn callee(&mut self, state: &mut [State], callee: Callee, args: &[Slot]) -> Check {
        match callee {
            Callee::Direct(id) => {
                let function = self
                    .program
                    .function(id)
                    .ok_or(VerifyErrorKind::UnknownFunction(id))?;
                if function.env {
                    return Err(VerifyErrorKind::DirectCallNeedsEnvironment(id));
                }
                let expected = usize::try_from(function.params).unwrap_or(usize::MAX);
                if args.len() != expected {
                    return Err(VerifyErrorKind::Arity {
                        expected,
                        found: args.len(),
                    });
                }
                let consumed = consume(state, args)?;
                if let Some(summary) = self.summaries.get(id.index()) {
                    for ((slot, info), expected_param) in
                        args.iter().zip(&consumed).zip(&summary.param_expected)
                    {
                        if let Some(expected_class) = *expected_param {
                            self.require_class(*slot, *info, expected_class)?;
                        }
                    }
                }
                Ok(())
            }
            Callee::Plan { plan, origin } => {
                self.origin(origin)?;
                if args.contains(&plan) {
                    return Err(VerifyErrorKind::ConsumedTwice(plan));
                }
                if !args.is_empty() {
                    return Err(VerifyErrorKind::Arity {
                        expected: 0,
                        found: args.len(),
                    });
                }
                let info = read(state, plan)?;
                self.require_class(plan, info, ExpectedClass::Ref)?;
                self.require_class(plan, info, ExpectedClass::Plan)
            }
            // The arity of a function value is known only when it is called,
            // and the runtime checks it there.
            Callee::Indirect(slot) => {
                if args.contains(&slot) {
                    return Err(VerifyErrorKind::ConsumedTwice(slot));
                }
                let info = read(state, slot)?;
                self.require_class(slot, info, ExpectedClass::Ref)?;
                consume(state, args)?;
                Ok(())
            }
        }
    }

    fn require_class(
        &mut self,
        slot: Slot,
        info: SlotInfo,
        expected: ExpectedClass,
    ) -> Check {
        let allowed = expected.mask();
        if let Some(found) = info.mask.first_disallowed(allowed) {
            return Err(VerifyErrorKind::ClassMismatch {
                slot,
                expected,
                found,
            });
        }
        if let Some(param) = info.param
            && let Ok(index) = usize::try_from(param)
            && let Some(current) = self.own_summary.param_allowed.get_mut(index)
        {
            let narrowed = current.intersect(allowed);
            if narrowed.is_empty() {
                let found = current
                    .first_class()
                    .unwrap_or(ValueClass::Scalar(ScalarClass::I32));
                return Err(VerifyErrorKind::ClassMismatch {
                    slot,
                    expected,
                    found,
                });
            }
            *current = narrowed;
            if let Some(recorded) = self.own_summary.param_expected.get_mut(index) {
                *recorded = Some(tighter_expected(*recorded, expected));
            }
        }
        Ok(())
    }

    fn origin(&self, origin: OriginId) -> Check {
        if origin == OriginId::NONE || self.program.origin(origin).is_some() {
            Ok(())
        } else {
            Err(VerifyErrorKind::UnknownOrigin(origin))
        }
    }
}

const fn tighter_expected(
    existing: Option<ExpectedClass>,
    incoming: ExpectedClass,
) -> ExpectedClass {
    match (existing, incoming) {
        (Some(ExpectedClass::Scalar(class)), ExpectedClass::IntScalar) => {
            ExpectedClass::Scalar(class)
        }
        (Some(ExpectedClass::Plan), ExpectedClass::Ref) => ExpectedClass::Plan,
        _ => incoming,
    }
}

fn slot_state(state: &mut [State], slot: Slot) -> Result<&mut State, VerifyErrorKind> {
    state
        .get_mut(slot.index())
        .ok_or(VerifyErrorKind::UnknownSlot(slot))
}

fn read(state: &mut [State], slot: Slot) -> Check<SlotInfo> {
    match *slot_state(state, slot)? {
        State::Full(info) => Ok(info),
        State::Empty | State::Unknown => Err(VerifyErrorKind::ReadOfEmpty(slot)),
    }
}

fn write(state: &mut [State], slot: Slot, info: SlotInfo) -> Check {
    let state = slot_state(state, slot)?;
    match *state {
        State::Empty => {
            *state = State::Full(info);
            Ok(())
        }
        State::Full(_) | State::Unknown => Err(VerifyErrorKind::WriteOfFull(slot)),
    }
}

fn consume(state: &mut [State], slots: &[Slot]) -> Check<Vec<SlotInfo>> {
    for (position, slot) in slots.iter().enumerate() {
        if slots.iter().take(position).any(|earlier| earlier == slot) {
            return Err(VerifyErrorKind::ConsumedTwice(*slot));
        }
    }
    let mut out = Vec::with_capacity(slots.len());
    for slot in slots {
        let info = read(state, *slot)?;
        *slot_state(state, *slot)? = State::Empty;
        out.push(info);
    }
    Ok(out)
}
