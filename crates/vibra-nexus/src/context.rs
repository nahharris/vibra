//! One execution context: the runtime frames and the transfers between them.
//!
//! Every way control moves between activations is a method here, written
//! once: [`Context::call`], [`Context::tail_call`], [`Context::ret`], and
//! [`Context::global`], plus [`Context::await_plan`] and [`Context::tail_await`].
//! Whatever executes the program's blocks (the reference stepper or
//! generated code through the bridge) only decides *which*
//! transfer happens next. That is what keeps the frame discipline and the
//! memory accounting identical however the code runs.
//!
//! A context holds the [`HostContext`] it was made on, the one authority a
//! host operation passes. [`Context::host`] accepts the reply and advances
//! the frame before it commits the pending audit event.
//!
//! A frame is `[parameters][environment][everything else]` in the context's
//! cell stack. Its `resume` field names the block that continues it, so a
//! frame is all the state a suspended activation has.
//!
//! A grant is held as a token in the context's own table, outside the store.
//! [`Context::install_grant`] adds a token and answers a sealed object that
//! names its index, the only form a program holds a grant in, and
//! [`Context::token_of`] is the one way back from such an object to its
//! token. A program moves, copies, passes, returns, and releases the object
//! as any reference; it can neither build one nor read one. A build of the
//! sealed kind and a read of a sealed object's cell are defects of the
//! program, [`vibra_ir::Trap::InvalidCheckedProgram`]; a value that is read
//! as a grant and is none is [`vibra_ir::Trap::InvalidHostValue`].

use vibra_ir::SourceOrigin;
use vibra_ir::arena::{STRIDE_CELLS, class, kind};
use vibra_ir::authority::{GrantToken, HostContext, HostFault, HostRequest};
use vibra_ir::external::IntegerType;
use vibra_ir::external::host::HostOp;

use crate::arith::{self, IntOp};
use crate::reply::{self, ReplyShape};
use crate::select::{Implementations, Member, Part};
use crate::store::{Cell, FUNCTION_HEADER, Store, StoreError};
use crate::types::{InstantiateError, TypeTable};

/// The bytes one frame and one of its slots count against the memory limit.
const FRAME_BYTES: u64 = std::mem::size_of::<Frame>() as u64;
const SLOT_BYTES: u64 = 16;

/// The invocation a frame runs in. An ordinary function inherits all three
/// fields. Only awaiting a plan starts a new invocation.
///
/// A run starts at ordinal one, with its first startup read or with its entry,
/// and each await takes the next, so no two invocations share an ordinal: a
/// run cannot reach the largest `u64`, where the count would stop, because it
/// would have to perform that many awaits. Reaching it is no trap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Invocation {
    /// The run-local ordinal, numbered from one.
    pub ordinal: u64,
    /// The invocation that performed the await, absent for the entry.
    pub parent: Option<u64>,
    /// The await's origin ordinal, zero when unknown or at entry.
    pub origin: u32,
}

#[derive(Clone, Copy)]
enum Continuation {
    Resume { dst: u32, resume: u32 },
    Tail,
}

/// A machine-level operation over scalar cells: none traps on a verified
/// program and none allocates.
///
/// The first four are bit-level operations on 64-bit cells. [`ScalarOp::Int`]
/// is one operation of the unchecked integer family at one integer type,
/// computed by [`crate::arith::apply`]: the type fixes the width, the
/// signedness, and the bounds a result saturates at, so there is one operation
/// to implement, one place that is wrong if it is wrong, and no separate
/// normalization step that a program could leave out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScalarOp {
    /// Wrapping 64-bit addition.
    I64Add,
    /// Wrapping 64-bit subtraction.
    I64Sub,
    /// 64-bit equality, answering an `I32` `0` or `1`.
    I64Eq,
    /// Signed 64-bit less-than, answering an `I32` `0` or `1`.
    I64LtS,
    /// An operation of the unchecked integer family at an integer type.
    Int(IntOp, IntegerType),
}

impl ScalarOp {
    /// Every operation, in a fixed order: the four 64-bit operations, then each
    /// [`IntOp`] at each integer type.
    #[must_use]
    pub fn all() -> Vec<Self> {
        let mut all = vec![Self::I64Add, Self::I64Sub, Self::I64Eq, Self::I64LtS];
        for integer in IntegerType::ALL {
            for op in IntOp::ALL {
                all.push(Self::Int(op, integer));
            }
        }
        all
    }
}

/// A recorded trap: which of the two defect traps it is, and the ordinal of its
/// origin, `0` for none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trap {
    /// The defect trap.
    pub trap: vibra_ir::Trap,
    /// The origin ordinal in the program's origin table, `0` for no origin.
    pub origin: u32,
}

/// An assertion that did not hold, as the context records it: the row, the
/// ordinal of its origin, and, for `assert.equal`, the structural trees of its
/// two operands, expected first, as [`crate::tree::walk`] reads them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// The assertion row.
    pub row: vibra_ir::external::CompilerIntrinsic,
    /// The origin ordinal in the program's origin table, `0` for no origin.
    pub origin: u32,
    /// The trees of the two operands of `assert.equal`; `None` for the other
    /// two rows, which have one operand and no value to show.
    pub operands: Option<(crate::tree::Tree, crate::tree::Tree)>,
}

/// Why a transfer did not complete. The detail is recorded in the context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Halt {
    /// The current test item ran out of reductions.
    Reductions,
    /// A trap was recorded.
    Trap,
    /// The memory limit was reached: the host event.
    Exhausted,
    /// An assertion did not hold: the failure was recorded. Only the body of
    /// a test holds an assertion, and the failure ends that test alone.
    Failed,
}

/// Counters a test or a baseline reads. They have no effect on a run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// The greatest number of frames held at once.
    pub max_depth: usize,
    /// Tail transfers performed.
    pub tail_transfers: u64,
    /// Times the dispatcher yielded.
    pub yields: u64,
    /// The bytes of the type nodes interned at run time. They are charged to
    /// the memory limit and live until the context ends, so a context that
    /// holds nothing else has them live.
    pub type_bytes: u64,
    /// The units charged for proportional work: what [`Context::add_charge`]
    /// was given, and not the unit each checkpoint costs. It is the same at
    /// every quota.
    #[cfg(feature = "counters")]
    pub charged: u64,
}

impl Stats {
    /// Counts `units` of proportional work. It is never inlined, so that an
    /// archive that counts has its symbol and one that does not has none.
    #[cfg(feature = "counters")]
    #[inline(never)]
    const fn count_charged(&mut self, units: u64) {
        self.charged = self.charged.saturating_add(units);
    }
}

/// What a running program says of a function that a function value may name:
/// one entered with an environment, whose frame has `slots` slots and which
/// takes `params` operands. The header of every function value over it holds
/// the same two numbers after the function. The stepper answers from its
/// verified program and the bridge from the admitted image; a function that
/// takes no environment, or that the program does not have, has no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Callable {
    /// The slots of its frame.
    pub slots: u32,
    /// The operands it takes, before the environment.
    pub params: u32,
}

#[derive(Clone, Copy, Debug)]
struct Frame {
    /// Source of the indirect transfer into this frame, zero otherwise.
    call_origin: u32,
    invocation: Invocation,
    function: u32,
    resume: u32,
    /// The index of the frame's first cell in the cell stack.
    base: usize,
    slots: u32,
    /// The slot of the caller's frame that receives the result.
    dst: u32,
    /// The module value this frame initializes, if it runs an initializer.
    global: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
enum Global {
    Unread,
    Evaluating,
    Ready(Cell),
}

/// One isolated execution of a program.
pub struct Context<'h> {
    store: Store,
    frames: Vec<Frame>,
    /// Last ordinal assigned, including invocations that already returned.
    last_invocation: u64,
    cells: Vec<Cell>,
    globals: Vec<Global>,
    /// The tokens installed for this run, by the index a sealed object names.
    grants: Vec<GrantToken>,
    result: Cell,
    trap: Option<Trap>,
    reductions: Option<u64>,
    world: Option<GrantToken>,
    fixture: Option<u32>,
    failure: Option<Failure>,
    /// The authority a host operation of this context passes.
    broker: &'h mut dyn HostContext,
    /// An await's ordinal names the source span sent to the broker.
    origins: Vec<SourceOrigin>,
    /// The type descriptions of the program, followed by the nodes the
    /// context interned. Like the origin table, the program's are program
    /// structure and are not charged to the memory limit. An interned node is
    /// charged, and is never released.
    types: TypeTable,
    /// The implementation table of the program, which selection reads.
    implementations: Implementations,
    #[cfg(test)]
    pub(crate) resume_probe: Option<&'h std::cell::Cell<u32>>,
    /// Quota charged by the step in progress, beyond the checkpoint itself.
    charge: u64,
    stats: Stats,
}

impl std::fmt::Debug for Context<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Context")
            .field("depth", &self.frames.len())
            .field("live_size", &self.store.live_size())
            .field("trap", &self.trap)
            .finish_non_exhaustive()
    }
}

type Done<T> = Result<T, Halt>;

impl<'h> Context<'h> {
    /// A fresh context that admits `limit` bytes of values and frames, has
    /// `globals` module values, none of them read, and holds `host`, the one
    /// authority of its host operations.
    pub fn new(limit: u64, globals: usize, host: &'h mut dyn HostContext) -> Self {
        Self {
            store: Store::new(limit),
            frames: Vec::new(),
            last_invocation: 0,
            cells: Vec::new(),
            globals: vec![Global::Unread; globals],
            grants: Vec::new(),
            result: Cell::EMPTY,
            trap: None,
            reductions: None,
            world: None,
            fixture: None,
            failure: None,
            broker: host,
            origins: Vec::new(),
            types: TypeTable::default(),
            implementations: Implementations::default(),
            #[cfg(test)]
            resume_probe: None,
            charge: 0,
            stats: Stats::default(),
        }
    }

    /// Installs the source spans of a run, in origin ordinal order.
    ///
    /// # Errors
    ///
    /// Exhaustion if the host cannot hold the table.
    pub fn set_origins(&mut self, origins: &[SourceOrigin]) -> Done<()> {
        self.origins.clear();
        self.origins
            .try_reserve(origins.len())
            .map_err(|_| Halt::Exhausted)?;
        self.origins.extend_from_slice(origins);
        Ok(())
    }

    /// Installs the type table of a run: the nodes of the program, which the
    /// stepper takes from its verified program and the bridge from the object
    /// it admitted. It is installed once, before the first step, and is not
    /// charged to the memory limit.
    ///
    /// # Errors
    ///
    /// Exhaustion if the host cannot hold the table.
    pub fn set_types(&mut self, types: &TypeTable) -> Done<()> {
        self.types = types.try_clone().ok_or(Halt::Exhausted)?;
        Ok(())
    }

    /// Installs the implementation table of a run, after its type table and
    /// before the first step. Like the type table, it is program structure
    /// and is not charged to the memory limit.
    pub fn set_implementations(&mut self, implementations: &Implementations) {
        self.implementations = implementations.clone();
    }

    /// The type table of the run.
    #[must_use]
    pub const fn types(&self) -> &TypeTable {
        &self.types
    }

    /// The value store, for the instructions that build and read values.
    pub const fn store(&mut self) -> &mut Store {
        &mut self.store
    }

    /// The bytes of values and frames now live.
    #[must_use]
    pub const fn live_size(&self) -> u64 {
        self.store.live_size()
    }

    /// The most bytes of values and frames that have been live at once.
    #[must_use]
    pub const fn peak_size(&self) -> u64 {
        self.store.peak_size()
    }

    /// The number of frames now held.
    #[must_use]
    pub const fn depth(&self) -> usize {
        self.frames.len()
    }

    /// The entry's result, once a step answered [`crate::Step::Done`]. The
    /// caller owns the reference it holds.
    #[must_use]
    pub const fn result(&self) -> Cell {
        self.result
    }

    /// Takes the entry's result out of the context, which then holds none.
    pub(crate) const fn take_result(&mut self) -> Cell {
        std::mem::replace(&mut self.result, Cell::EMPTY)
    }

    /// Releases every frame, innermost first, with what its slots still own:
    /// what a run that stopped before its end leaves. A module value whose
    /// initializer was running is unread again.
    pub(crate) fn unwind(&mut self) -> Done<()> {
        while !self.frames.is_empty() {
            let frame = self.pop_frame()?;
            let index = frame
                .global
                .map(|global| usize::try_from(global).unwrap_or(usize::MAX));
            if let Some(state) = index.and_then(|index| self.globals.get_mut(index)) {
                *state = Global::Unread;
            }
        }
        Ok(())
    }

    /// The bytes the module values keep: the blocks the initialized ones
    /// reach, each once. With no frame, no grant and no result held, it is
    /// [`Context::live_size`].
    ///
    /// # Errors
    ///
    /// [`StoreError::Fault`] for a module value that names no live value.
    pub fn retained(&self) -> Result<u64, StoreError> {
        self.store.reachable_size(self.globals.iter().filter_map(
            |global| match global {
                Global::Ready(cell) => Some(*cell),
                Global::Unread | Global::Evaluating => None,
            },
        ))
    }

    /// The trap that stopped the program, if one did.
    #[must_use]
    pub const fn trap_record(&self) -> Option<Trap> {
        self.trap
    }

    /// The counters of this run.
    #[must_use]
    pub const fn stats(&self) -> Stats {
        self.stats
    }

    /// Charges quota for proportional work inside the step in progress, so a
    /// long primitive is paid for at the next checkpoint.
    pub const fn add_charge(&mut self, units: u64) {
        #[cfg(feature = "counters")]
        self.stats.count_charged(units);
        self.charge = self.charge.saturating_add(units);
    }

    pub(crate) const fn take_charge(&mut self) -> u64 {
        std::mem::replace(&mut self.charge, 0)
    }

    pub(crate) const fn note_yield(&mut self) {
        self.stats.yields = self.stats.yields.saturating_add(1);
    }

    /// The assertion that stopped the program, if one did.
    #[must_use]
    pub const fn failure(&self) -> Option<&Failure> {
        self.failure.as_ref()
    }

    /// Records the failure of an assertion and answers the halt that reports
    /// it. Nothing runs after it, so a context records one at most.
    pub fn fail(&mut self, mut failure: Failure) -> Halt {
        // Assertion wrappers have no source call of their own.
        if failure.origin == 0
            && let Some(frame) = self.frames.last()
        {
            failure.origin = frame.call_origin;
        }
        if self.failure.is_none() && self.trap.is_none() {
            self.failure = Some(failure);
        }
        Halt::Failed
    }

    /// Records a trap and answers the halt that reports it.
    pub const fn trap(&mut self, trap: vibra_ir::Trap, origin: u32) -> Halt {
        if self.trap.is_none() {
            self.trap = Some(Trap { trap, origin });
        }
        Halt::Trap
    }

    /// Turns a store failure into the halt it is: the host event, or the trap
    /// of a toolchain defect.
    ///
    /// # Errors
    ///
    /// The halt, when `value` is an error.
    pub fn check<T>(&mut self, value: Result<T, StoreError>) -> Done<T> {
        value.map_err(|error| match error {
            StoreError::Exhausted => Halt::Exhausted,
            StoreError::Fault => self.defect(),
        })
    }

    /// Records the trap of a toolchain defect, with no origin.
    const fn defect(&mut self) -> Halt {
        self.trap(vibra_ir::Trap::InvalidCheckedProgram, 0)
    }

    fn top(&mut self) -> Done<Frame> {
        match self.frames.last() {
            Some(frame) => Ok(*frame),
            None => Err(self.defect()),
        }
    }

    fn cell_index(&mut self, slot: u32) -> Done<usize> {
        let frame = self.top()?;
        if slot >= frame.slots {
            return Err(self.defect());
        }
        Ok(frame.base + usize::try_from(slot).unwrap_or(usize::MAX))
    }

    /// The function of the top frame.
    ///
    /// # Errors
    ///
    /// A trap when the context has no frame.
    pub fn function(&mut self) -> Done<u32> {
        Ok(self.top()?.function)
    }

    /// The invocation of the top frame.
    ///
    /// # Errors
    ///
    /// A trap when the context has no frame.
    pub fn invocation(&mut self) -> Done<Invocation> {
        Ok(self.top()?.invocation)
    }

    /// The last ordinal assigned, including startup reads, or zero if none.
    #[must_use]
    pub const fn last_invocation(&self) -> u64 {
        self.last_invocation
    }

    /// The block that continues the top frame.
    ///
    /// # Errors
    ///
    /// A trap when the context has no frame.
    pub fn resume(&mut self) -> Done<u32> {
        Ok(self.top()?.resume)
    }

    fn set_resume(&mut self, block: u32) -> Done<()> {
        match self.frames.last_mut() {
            Some(frame) => {
                frame.resume = block;
                #[cfg(test)]
                if let Some(probe) = self.resume_probe {
                    probe.set(frame.resume);
                }
                Ok(())
            }
            None => Err(self.defect()),
        }
    }

    /// The cell in a slot of the top frame, borrowed.
    ///
    /// # Errors
    ///
    /// A trap for a slot outside the frame.
    pub fn slot(&mut self, slot: u32) -> Done<Cell> {
        let index = self.cell_index(slot)?;
        match self.cells.get(index) {
            Some(cell) => Ok(*cell),
            None => Err(self.defect()),
        }
    }

    /// Writes a slot of the top frame, which takes over the cell's reference.
    /// Verified code writes only an empty slot.
    ///
    /// # Errors
    ///
    /// A trap for a slot outside the frame.
    pub fn set_slot(&mut self, slot: u32, cell: Cell) -> Done<()> {
        let index = self.cell_index(slot)?;
        match self.cells.get_mut(index) {
            Some(target) => {
                *target = cell;
                Ok(())
            }
            None => Err(self.defect()),
        }
    }

    /// Moves the cell out of a slot of the top frame, leaving it empty.
    ///
    /// # Errors
    ///
    /// A trap for a slot outside the frame.
    pub fn take_slot(&mut self, slot: u32) -> Done<Cell> {
        let cell = self.slot(slot)?;
        self.set_slot(slot, Cell::EMPTY)?;
        Ok(cell)
    }

    /// Moves the cells out of `slots`, which are all checked to be slots of
    /// the frame before the first is taken: a bad one takes nothing.
    fn take_slots(&mut self, slots: &[u32]) -> Done<Vec<Cell>> {
        self.held(slots)?;
        slots.iter().map(|slot| self.take_slot(*slot)).collect()
    }

    /// Checks that each of `slots` is a slot of the top frame.
    fn held(&mut self, slots: &[u32]) -> Done<()> {
        for slot in slots {
            self.cell_index(*slot)?;
        }
        Ok(())
    }

    fn push_frame(
        &mut self,
        function: u32,
        slots: u32,
        dst: u32,
        global: Option<u32>,
        invocation: Invocation,
    ) -> Done<()> {
        let bytes = FRAME_BYTES + u64::from(slots) * SLOT_BYTES;
        let charged = self.store.charge(bytes);
        self.check(charged)?;
        let count = usize::try_from(slots).unwrap_or(usize::MAX);
        if self.cells.try_reserve(count).is_err() || self.frames.try_reserve(1).is_err()
        {
            self.store.uncharge(bytes);
            return Err(Halt::Exhausted);
        }
        let base = self.cells.len();
        self.cells.resize(base + count, Cell::EMPTY);
        self.frames.push(Frame {
            call_origin: 0,
            invocation,
            function,
            resume: 0,
            base,
            slots,
            dst,
            global,
        });
        self.stats.max_depth = self.stats.max_depth.max(self.frames.len());
        Ok(())
    }

    /// Releases what the top frame still owns and removes it.
    fn pop_frame(&mut self) -> Done<Frame> {
        let frame = self.top()?;
        self.release_from(frame.base)?;
        self.frames.pop();
        self.store
            .uncharge(FRAME_BYTES + u64::from(frame.slots) * SLOT_BYTES);
        Ok(frame)
    }

    /// Drops every cell of the cell stack from `base` up, and the cells.
    fn release_from(&mut self, base: usize) -> Done<()> {
        while self.cells.len() > base {
            if let Some(cell) = self.cells.pop() {
                let dropped = self.store.drop_cell(cell);
                self.check(dropped)?;
            }
        }
        Ok(())
    }

    fn fill(&mut self, operands: Vec<Cell>, env: Option<Cell>) -> Done<()> {
        for (slot, cell) in (0_u32..).zip(operands.into_iter().chain(env)) {
            self.set_slot(slot, cell)?;
        }
        Ok(())
    }

    /// Account for the invocations already taken by startup reads before
    /// entering the program. Zero cannot name an invocation. The caller gives
    /// the ordinal startup reached from one; a number near the largest `u64`
    /// is of no run, and the ordinals after it are not distinct.
    pub(crate) fn record_startup_reads(&mut self, first_invocation: u64) -> Done<()> {
        self.last_invocation = first_invocation
            .checked_sub(1)
            .ok_or_else(|| self.trap(vibra_ir::Trap::InvalidHostValue, 0))?;
        Ok(())
    }

    /// Pushes the entry frame at the next ordinal after startup, one when
    /// startup read nothing.
    ///
    /// # Errors
    ///
    /// The host event when the limit does not admit the frame.
    pub fn enter(&mut self, function: u32, slots: u32) -> Done<()> {
        let entry = Invocation {
            ordinal: self.last_invocation.saturating_add(1),
            parent: None,
            origin: 0,
        };
        self.push_frame(function, slots, 0, None, entry)?;
        self.last_invocation = entry.ordinal;
        Ok(())
    }

    /// A non-tail call of a known function: the consumed `args` become the
    /// parameters of a new frame, and the caller continues at `resume` with
    /// the result in `dst`.
    ///
    /// # Errors
    ///
    /// The host event when the limit does not admit the frame, and a trap for
    /// operands the frames do not hold.
    pub fn call(
        &mut self,
        function: u32,
        slots: u32,
        args: &[u32],
        dst: u32,
        resume: u32,
    ) -> Done<()> {
        let operands = self.take_slots(args)?;
        self.transfer(
            function,
            slots,
            operands,
            None,
            Continuation::Resume { dst, resume },
            None,
        )
    }

    /// A non-tail call through the function value in the borrowed slot
    /// `callee`. `program` says what the running program has at the function
    /// the value names.
    ///
    /// # Errors
    ///
    /// As [`Context::call`], and the trap of a toolchain defect, with nothing
    /// taken, for a callee that is no function value, whose header is not
    /// what `program` gives its function, or that takes another number of
    /// operands.
    pub fn call_value(
        &mut self,
        callee: u32,
        args: &[u32],
        dst: u32,
        resume: u32,
        origin: u32,
        program: impl Fn(u32) -> Option<Callable>,
    ) -> Done<()> {
        let (function, slots, env) = self.callee(callee, args, program)?;
        let operands = self.take_slots(args)?;
        self.transfer(
            function,
            slots,
            operands,
            Some((env, origin)),
            Continuation::Resume { dst, resume },
            None,
        )
    }

    /// A tail transfer to a known function: the callee replaces the top
    /// frame, which releases everything but the consumed `args`.
    ///
    /// # Errors
    ///
    /// As [`Context::call`].
    pub fn tail_call(&mut self, function: u32, slots: u32, args: &[u32]) -> Done<()> {
        let operands = self.take_slots(args)?;
        self.transfer(function, slots, operands, None, Continuation::Tail, None)
    }

    /// A tail transfer through the function value in the borrowed slot
    /// `callee`. The value may be held by nothing but the frame it replaces:
    /// the callee's reference to it, and so its captures and descriptors, and
    /// the operands are secured before that frame is released.
    ///
    /// # Errors
    ///
    /// As [`Context::call_value`].
    pub fn tail_call_value(
        &mut self,
        callee: u32,
        args: &[u32],
        origin: u32,
        program: impl Fn(u32) -> Option<Callable>,
    ) -> Done<()> {
        let (function, slots, env) = self.callee(callee, args, program)?;
        let operands = self.take_slots(args)?;
        self.transfer(
            function,
            slots,
            operands,
            Some((env, origin)),
            Continuation::Tail,
            None,
        )
    }

    /// Builds a cold plan from consumed captures. The destination is
    /// filled only after the complete object has been allocated.
    ///
    /// # Errors
    ///
    /// A defect for invalid slots or arity, or exhaustion allocating the plan.
    pub fn plan(
        &mut self,
        dst: u32,
        function: u32,
        slots: u32,
        captures: &[u32],
    ) -> Done<()> {
        if captures.len() > slots as usize
            || captures.len() > self.top()?.slots as usize
            || captures.contains(&dst)
            || self.slot(dst)? != Cell::EMPTY
        {
            return Err(self.defect());
        }
        let mut cells = Vec::new();
        cells
            .try_reserve_exact(captures.len())
            .map_err(|_| Halt::Exhausted)?;
        // Check distinctness before taking any ownership. Index the
        // bitmap by frame slot, so even a wide plan takes linear time.
        let mut seen = Vec::new();
        if captures.len() > 1 {
            let count = self.top()?.slots as usize;
            seen.try_reserve_exact(count).map_err(|_| Halt::Exhausted)?;
            seen.resize(count, false);
        }
        for &slot in captures {
            cells.push(self.slot(slot)?);
            if let Some(used) = seen.get_mut(slot as usize)
                && std::mem::replace(used, true)
            {
                return Err(self.defect());
            }
        }
        let built = self.store.plan(function, slots, &cells);
        let plan = self.check(built)?;
        for slot in captures {
            self.set_slot(*slot, Cell::EMPTY)?;
        }
        self.set_slot(dst, Cell::reference(plan))
    }

    /// Starts a new invocation of the borrowed plan and resumes the caller
    /// at `resume` with the result in `dst`.
    ///
    /// # Errors
    ///
    /// A defect for a non-plan, or exhaustion entering the new frame.
    pub fn await_plan(
        &mut self,
        plan: u32,
        origin: u32,
        dst: u32,
        resume: u32,
    ) -> Done<()> {
        if dst == plan || self.slot(dst)? != Cell::EMPTY {
            return Err(self.trap(vibra_ir::Trap::InvalidCheckedProgram, origin));
        }
        self.start_await(plan, origin, Continuation::Resume { dst, resume })
    }

    /// Replaces this activation with a fresh invocation of the plan.
    ///
    /// # Errors
    ///
    /// As [`Context::await_plan`].
    pub fn tail_await(&mut self, plan: u32, origin: u32) -> Done<()> {
        self.start_await(plan, origin, Continuation::Tail)
    }

    fn start_await(
        &mut self,
        plan: u32,
        origin: u32,
        continuation: Continuation,
    ) -> Done<()> {
        let value = self
            .slot(plan)?
            .as_ref()
            .ok_or_else(|| self.trap(vibra_ir::Trap::InvalidCheckedProgram, origin))?;
        let (function, slots, operands) =
            self.store
                .plan_operands(value)
                .map_err(|error| match error {
                    StoreError::Fault => {
                        self.trap(vibra_ir::Trap::InvalidCheckedProgram, origin)
                    }
                    StoreError::Exhausted => Halt::Exhausted,
                })?;
        self.transfer(function, slots, operands, None, continuation, Some(origin))
    }

    /// One frame discipline for calls and awaits. Read the parent before
    /// a tail transfer releases its frame, even when it is the last one.
    fn transfer(
        &mut self,
        function: u32,
        slots: u32,
        operands: Vec<Cell>,
        environment: Option<(Cell, u32)>,
        continuation: Continuation,
        await_origin: Option<u32>,
    ) -> Done<()> {
        let (env, call_origin) = environment.unzip();
        let caller = self.invocation()?;
        let invocation = match await_origin {
            None => caller,
            Some(origin) => {
                self.last_invocation = self.last_invocation.saturating_add(1);
                Invocation {
                    ordinal: self.last_invocation,
                    parent: Some(caller.ordinal),
                    origin,
                }
            }
        };
        let (dst, global) = match continuation {
            Continuation::Resume { dst, resume } => {
                self.set_resume(resume)?;
                (dst, None)
            }
            Continuation::Tail => {
                let old = self.pop_frame()?;
                (old.dst, old.global)
            }
        };
        if let Err(halt) = self.push_frame(function, slots, dst, global, invocation) {
            for cell in operands.into_iter().chain(env) {
                let dropped = self.store.drop_cell(cell);
                self.check(dropped)?;
            }
            return Err(halt);
        }
        if let Some(frame) = self.frames.last_mut() {
            frame.call_origin = call_origin.unwrap_or_default();
        }
        if matches!(continuation, Continuation::Tail) {
            self.stats.tail_transfers = self.stats.tail_transfers.saturating_add(1);
        }
        self.fill(operands, env)
    }

    /// Reads the function value in a slot: the function, its frame size, and
    /// one more reference to the value, which becomes the callee's
    /// environment. Its header must be what `program` gives the function it
    /// names, and its arity that of `args`, every one a slot of the frame.
    /// Nothing is taken unless all of that holds.
    fn callee(
        &mut self,
        slot: u32,
        args: &[u32],
        program: impl Fn(u32) -> Option<Callable>,
    ) -> Done<(u32, u32, Cell)> {
        self.held(args)?;
        let cell = self.slot(slot)?;
        let store = &self.store;
        let read = (|| {
            let value = cell.as_ref().ok_or(StoreError::Fault)?;
            if store.kind(value)? != kind::FUNCTION
                || store.len(value)? < FUNCTION_HEADER
            {
                return Err(StoreError::Fault);
            }
            let field = |index| {
                let cell = store.cell(value, index)?;
                if cell.class != vibra_ir::arena::class::I64 {
                    return Err(StoreError::Fault);
                }
                u32::try_from(cell.bits).map_err(|_| StoreError::Fault)
            };
            Ok((value, field(0)?, field(1)?, field(2)?))
        })();
        let (value, function, slots, params) = self.check(read)?;
        let header = Callable { slots, params };
        if program(function) != Some(header)
            || usize::try_from(params).ok() != Some(args.len())
        {
            return Err(self.defect());
        }
        let kept = self.store.dup(value);
        self.check(kept)?;
        Ok((function, slots, cell))
    }

    /// Builds a function value over `function`, whose frame has `slots` slots
    /// and which takes `params` operands, holding the consumed `captures`.
    ///
    /// # Errors
    ///
    /// The host event when the limit does not admit the value.
    pub fn function_value(
        &mut self,
        function: u32,
        slots: u32,
        params: u32,
        captures: &[u32],
    ) -> Done<Cell> {
        let cells = self.take_slots(captures)?;
        self.function_of(function, slots, params, cells)
    }

    /// Builds a function value over `function` that holds `cells`, whose
    /// references it takes over.
    fn function_of(
        &mut self,
        function: u32,
        slots: u32,
        params: u32,
        cells: Vec<Cell>,
    ) -> Done<Cell> {
        let built = (|| {
            let len = u32::try_from(cells.len())
                .ok()
                .and_then(|len| len.checked_add(FUNCTION_HEADER))
                .ok_or(StoreError::Exhausted)?;
            let value = self.store.alloc(kind::FUNCTION, STRIDE_CELLS, len, 0)?;
            let header =
                [function, slots, params].map(|field| Cell::i64(u64::from(field)));
            for (index, cell) in (0..len).zip(header.into_iter().chain(cells)) {
                self.store.set_cell(value, index, cell)?;
            }
            Ok(Cell::reference(value))
        })();
        self.check(built)
    }

    /// Leaves the top frame with the consumed value of `slot`, and answers
    /// whether that frame was the entry's, so the program is done.
    ///
    /// # Errors
    ///
    /// A trap for a slot the frame does not hold.
    pub fn ret(&mut self, slot: u32) -> Done<bool> {
        let value = self.take_slot(slot)?;
        let frame = self.pop_frame()?;
        if let Some(global) = frame.global {
            // The module state keeps one reference and the reader the other.
            let kept = self.store.dup_cell(value);
            self.check(kept)?;
            let index = usize::try_from(global).unwrap_or(usize::MAX);
            match self.globals.get_mut(index) {
                Some(state) => *state = Global::Ready(value),
                None => return Err(self.defect()),
            }
        }
        if self.frames.is_empty() {
            self.result = value;
            return Ok(true);
        }
        self.set_slot(frame.dst, value)?;
        Ok(false)
    }

    /// Reads a module value into `dst`. The first read of an execution pushes
    /// the initializer `function` instead, and the answer is `true`: the
    /// caller continues at `resume` once it returns. A later read is no
    /// transfer, and the answer is `false`.
    ///
    /// # Errors
    ///
    /// The host event when the limit does not admit the frame, and the trap
    /// of a toolchain defect for a module value that is read while it is being
    /// initialized, which the checker rules out.
    pub fn global(
        &mut self,
        global: u32,
        function: u32,
        slots: u32,
        dst: u32,
        resume: u32,
    ) -> Done<bool> {
        let index = usize::try_from(global).unwrap_or(usize::MAX);
        match self.globals.get(index).copied() {
            Some(Global::Ready(cell)) => {
                let kept = self.store.dup_cell(cell);
                self.check(kept)?;
                self.set_slot(dst, cell)?;
                Ok(false)
            }
            Some(Global::Unread) => {
                if let Some(state) = self.globals.get_mut(index) {
                    *state = Global::Evaluating;
                }
                self.set_resume(resume)?;
                let invocation = self.invocation()?;
                self.push_frame(function, slots, dst, Some(global), invocation)?;
                Ok(true)
            }
            Some(Global::Evaluating) | None => Err(self.defect()),
        }
    }

    /// Writes a scalar of arena class `class` to `dst`: one of the four
    /// scalar classes of a value.
    ///
    /// # Errors
    ///
    /// A trap for a slot outside the frame, and the trap of a toolchain
    /// defect for any other class: a reference is made by what builds its
    /// value, and a type descriptor by [`Context::type_descriptor`] alone.
    /// The same trap for an `F32` whose bits do not fit 32 bits: the cell of
    /// an `F32` holds its IEEE bits and nothing above them.
    pub fn scalar(&mut self, dst: u32, class: u8, bits: u64) -> Done<()> {
        if !matches!(class, class::I32 | class::I64 | class::F32 | class::F64) {
            return Err(self.defect());
        }
        if class == class::F32 && bits > u64::from(u32::MAX) {
            return Err(self.defect());
        }
        self.set_slot(dst, Cell { class, bits })
    }

    /// Writes to `dst` the descriptor of node `index` of the type table of
    /// the run: a cell of the class `TYPE` that holds the index. Every such
    /// cell of a context therefore names a closed node of its table.
    ///
    /// # Errors
    ///
    /// A trap for a slot outside the frame, and the trap of a toolchain
    /// defect for an index the table does not hold and for a node that is
    /// not closed, which verification rules out.
    pub fn type_descriptor(&mut self, dst: u32, index: u32) -> Done<()> {
        if !self.types.is_closed(index) {
            return Err(self.defect());
        }
        self.set_slot(dst, Cell::descriptor(index))
    }

    /// Writes to `dst` the descriptor of node `index` of the type table with
    /// the descriptor of the borrowed slot `args[i]` in the place of each
    /// parameter of position `i`. The result is the node the table holds
    /// when it holds an equal one, the program's part included, so one type
    /// has one index in a context. A node the table did not hold is interned:
    /// it is charged to the memory limit, counted in [`Stats::type_bytes`],
    /// and lives until the context ends. The walk of the nodes is charged to
    /// the quota of the step.
    ///
    /// # Errors
    ///
    /// The host event when the limit or the host does not admit a node, with
    /// the frame as it was. A trap for a slot outside the frame, and the trap
    /// of a toolchain defect for an index the table does not hold, an operand
    /// that is no descriptor, and a parameter no operand answers, which
    /// verification rules out.
    pub fn instantiate(&mut self, dst: u32, index: u32, args: &[u32]) -> Done<()> {
        self.cell_index(dst)?;
        let mut nodes = Vec::new();
        nodes
            .try_reserve_exact(args.len())
            .map_err(|_| Halt::Exhausted)?;
        for slot in args {
            match self.slot(*slot)?.as_type() {
                Some(node) => nodes.push(node),
                None => return Err(self.defect()),
            }
        }
        let store = &mut self.store;
        let mut interned = 0_u64;
        let instantiated = self.types.instantiate(index, &nodes, |bytes| {
            let admitted = store.charge(bytes).is_ok();
            if admitted {
                interned = interned.saturating_add(bytes);
            }
            admitted
        });
        self.stats.type_bytes = self.stats.type_bytes.saturating_add(interned);
        match instantiated {
            Ok((node, walked)) => {
                self.add_charge(walked);
                self.set_slot(dst, Cell::descriptor(node))
            }
            Err(InstantiateError::Exhausted) => Err(Halt::Exhausted),
            Err(InstantiateError::Fault) => Err(self.defect()),
        }
    }

    /// Selects the row of interface `interface` that the borrowed
    /// descriptors of `receiver` and `arguments` name, and writes to `dst`
    /// the part of it `part` names: for [`Part::Member`], a function value
    /// over the row's entry for the member that holds the descriptor of each
    /// binder, and for [`Part::Choice`], the descriptor of the choice with
    /// the descriptor of each binder in the place of its parameter. The walk
    /// of the keys is charged to the quota of the step, and an instantiated
    /// choice as [`Context::instantiate`] charges it.
    ///
    /// # Errors
    ///
    /// The host event when the limit or the host does not admit the value or
    /// a node. A trap for a slot outside the frame, and the trap of a
    /// toolchain defect for an operand that is no descriptor, for no row or
    /// two rows that match, and for a member or a choice the row does not
    /// have, which verification and the checker rule out.
    pub fn select(
        &mut self,
        dst: u32,
        interface: u32,
        part: Part,
        receiver: u32,
        arguments: &[u32],
    ) -> Done<()> {
        self.cell_index(dst)?;
        let Some(receiver) = self.slot(receiver)?.as_type() else {
            return Err(self.defect());
        };
        let mut nodes = Vec::new();
        nodes
            .try_reserve_exact(arguments.len())
            .map_err(|_| Halt::Exhausted)?;
        for slot in arguments {
            match self.slot(*slot)?.as_type() {
                Some(node) => nodes.push(node),
                None => return Err(self.defect()),
            }
        }
        /// What of the selected row is written.
        enum Target {
            Member(Member),
            /// The node of a choice, and its arity.
            Choice(u32, u32),
        }
        let implementations = &self.implementations;
        let found = implementations
            .select(&self.types, interface, receiver, &nodes)
            .map(|(row, selected)| {
                let target = match part {
                    Part::Member(member) => selected
                        .row
                        .members
                        .iter()
                        .find(|entry| entry.member == member)
                        .map(|entry| Target::Member(*entry)),
                    Part::Choice(choice) => selected
                        .row
                        .choices
                        .get(usize::try_from(choice).unwrap_or(usize::MAX))
                        .copied()
                        .zip(implementations.choice_arity(row, choice))
                        .map(|(node, arity)| Target::Choice(node, arity)),
                };
                (target, selected.binders, selected.walked)
            });
        let Ok((Some(target), binders, walked)) = found else {
            return Err(self.defect());
        };
        self.add_charge(walked);
        let (node, arity) = match target {
            Target::Member(entry) => {
                let cells =
                    binders.iter().map(|node| Cell::descriptor(*node)).collect();
                let value =
                    self.function_of(entry.function, entry.slots, entry.params, cells)?;
                return self.set_slot(dst, value);
            }
            Target::Choice(node, arity) => (node, arity),
        };
        let args = binders
            .get(..usize::try_from(arity).unwrap_or(usize::MAX))
            .unwrap_or_default();
        let store = &mut self.store;
        let mut interned = 0_u64;
        let instantiated = self.types.instantiate(node, args, |bytes| {
            let admitted = store.charge(bytes).is_ok();
            if admitted {
                interned = interned.saturating_add(bytes);
            }
            admitted
        });
        self.stats.type_bytes = self.stats.type_bytes.saturating_add(interned);
        match instantiated {
            Ok((node, walked)) => {
                self.add_charge(walked);
                self.set_slot(dst, Cell::descriptor(node))
            }
            Err(InstantiateError::Exhausted) => Err(Halt::Exhausted),
            Err(InstantiateError::Fault) => Err(self.defect()),
        }
    }

    /// Builds a text object of arena kind `kind` (`STR` or `ATOM`) and writes a
    /// reference to it to `dst`.
    ///
    /// # Errors
    ///
    /// The host event when the limit does not admit the value.
    pub fn constant_text(&mut self, dst: u32, kind: u8, text: &str) -> Done<()> {
        let built = self.store.new_text(kind, text);
        let value = self.check(built)?;
        self.set_slot(dst, Cell::reference(value))
    }

    /// Builds a `Bytes` object and writes a reference to it to `dst`.
    ///
    /// # Errors
    ///
    /// The host event when the limit does not admit the value.
    pub fn constant_bytes(&mut self, dst: u32, bytes: &[u8]) -> Done<()> {
        let built = self.store.new_bytes(kind::BYTES, bytes);
        let value = self.check(built)?;
        self.set_slot(dst, Cell::reference(value))
    }

    /// Writes to `dst` another reference to the value of the borrowed slot
    /// `src`, which stays full.
    ///
    /// # Errors
    ///
    /// A trap for a slot outside the frame or a count the store cannot raise.
    pub fn copy(&mut self, dst: u32, src: u32) -> Done<()> {
        let cell = self.slot(src)?;
        let kept = self.store.dup_cell(cell);
        self.check(kept)?;
        self.set_slot(dst, cell)
    }

    /// Moves the cell of `src` to `dst`, leaving `src` empty.
    ///
    /// # Errors
    ///
    /// A trap for a slot outside the frame.
    pub fn move_slot(&mut self, dst: u32, src: u32) -> Done<()> {
        let cell = self.take_slot(src)?;
        self.set_slot(dst, cell)
    }

    /// Releases whatever `slot` holds and leaves it empty.
    ///
    /// # Errors
    ///
    /// A trap for a slot outside the frame.
    pub fn drop_slot(&mut self, slot: u32) -> Done<()> {
        let cell = self.take_slot(slot)?;
        let dropped = self.store.drop_cell(cell);
        self.check(dropped)
    }

    /// A scalar operation over the borrowed slots `left` and `right`, written
    /// to `dst`.
    ///
    /// # Errors
    ///
    /// A trap for a slot outside the frame, and the trap of a toolchain defect
    /// for an integer operation the lowering never emits: an operand that is
    /// not a canonical value of the type, and a zero divisor. The lowering
    /// tests a divisor and branches around the division.
    pub fn scalar_op(
        &mut self,
        dst: u32,
        op: ScalarOp,
        left: u32,
        right: u32,
    ) -> Done<()> {
        let left = self.slot(left)?;
        let right = self.slot(right)?;
        let signed = |bits: u64| i64::from_ne_bytes(bits.to_ne_bytes());
        let cell = match op {
            ScalarOp::I64Add => Cell::i64(left.bits.wrapping_add(right.bits)),
            ScalarOp::I64Sub => Cell::i64(left.bits.wrapping_sub(right.bits)),
            ScalarOp::I64Eq => Cell::i32(u32::from(left.bits == right.bits)),
            ScalarOp::I64LtS => {
                Cell::i32(u32::from(signed(left.bits) < signed(right.bits)))
            }
            ScalarOp::Int(int, integer) => {
                match arith::apply(int, integer, left, right) {
                    Some(cell) => cell,
                    None => return Err(self.defect()),
                }
            }
        };
        self.set_slot(dst, cell)
    }

    /// Adds `token` to the tokens of this run and answers a reference to the
    /// sealed object that names it. The caller owns the reference.
    ///
    /// The token stays in the context: the object holds the index of the
    /// token in the context's table and no byte of the token.
    ///
    /// # Errors
    ///
    /// The host event when the limit or the host does not admit the object or
    /// the table's next entry.
    pub fn install_grant(&mut self, token: GrantToken) -> Done<Cell> {
        let Ok(index) = u32::try_from(self.grants.len()) else {
            return Err(Halt::Exhausted);
        };
        if self.grants.try_reserve(1).is_err() {
            return Err(Halt::Exhausted);
        }
        let sealed = self.store.seal_grant(index);
        let value = self.check(sealed)?;
        self.grants.push(token);
        Ok(Cell::reference(value))
    }

    /// The token the borrowed sealed object in `grant` names.
    ///
    /// This is where a value becomes a grant at the host boundary, so a value
    /// that is none is an invalid host value and no defect of the program's
    /// shape.
    ///
    /// # Errors
    ///
    /// The trap [`vibra_ir::Trap::InvalidHostValue`] at the current await for a
    /// cell that holds no reference, for an object that is not sealed,
    /// whatever its cells hold, and for an index outside the tokens of this
    /// run.
    pub fn token_of(&mut self, grant: Cell) -> Done<GrantToken> {
        let token = grant
            .as_ref()
            .and_then(|value| self.store.grant_index(value).ok())
            .and_then(|index| usize::try_from(index).ok())
            .and_then(|index| self.grants.get(index));
        match token {
            Some(token) => Ok(*token),
            None => {
                let origin = self
                    .frames
                    .last()
                    .map_or(0, |frame| frame.invocation.origin);
                Err(self.trap(vibra_ir::Trap::InvalidHostValue, origin))
            }
        }
    }

    pub(crate) fn narrow_grant(
        &mut self,
        row: vibra_ir::external::CompilerIntrinsic,
        receiver: Cell,
        operand: Cell,
        origin: u32,
    ) -> Done<Cell> {
        use vibra_ir::authority::{NarrowRequest, Narrowed, ScopeErrorCase};
        use vibra_ir::external::CompilerIntrinsic::{
            GrantLimit, GrantRestrict, GrantSub,
        };
        let grant = self.token_of(receiver)?;
        let policy;
        let prefix;
        let request = match row {
            GrantLimit => NarrowRequest::Limit {
                grant,
                limits: self.check(reply::limits(&self.store, operand))?,
            },
            GrantSub => {
                prefix = self.check(reply::path(&self.store, operand))?;
                NarrowRequest::Sub {
                    grant,
                    prefix: &prefix,
                }
            }
            GrantRestrict => {
                policy = self.check(reply::policy(&self.store, operand))?;
                NarrowRequest::Restrict {
                    grant,
                    policy: &policy,
                }
            }
            _ => return Err(self.defect()),
        };
        let reply = self
            .broker
            .narrow(request)
            .map_err(|fault| self.host_fault(fault, origin))?;
        let outcome = match (row, reply) {
            (GrantLimit, Narrowed::Grant(token)) => return self.install_grant(token),
            (_, Narrowed::Grant(token)) => Ok(self.install_grant(token)?),
            (GrantRestrict, Narrowed::Refused(ScopeErrorCase::InvalidPolicy)) => Err(0),
            (
                GrantRestrict | GrantSub,
                Narrowed::Refused(ScopeErrorCase::PolicyTooComplex),
            ) => Err(2),
            _ => return Err(self.trap(vibra_ir::Trap::InvalidHostValue, origin)),
        };
        let built = crate::intrinsic::owned_result(&mut self.store, outcome);
        self.check(built)
    }

    /// Give this test its broker's single-use root binding.
    pub fn bind_world(&mut self, token: GrantToken) {
        self.world = Some(token);
        self.reductions = Some(vibra_ir::reductions::TEST_REDUCTIONS);
    }

    /// Remaining work, if this context runs a test item.
    #[must_use]
    pub const fn remaining_reductions(&self) -> Option<u64> {
        self.reductions
    }

    /// Enter one checked expression. Only a test has a work budget.
    ///
    /// # Errors
    /// Returns [`Halt::Reductions`] before entering an unaffordable node.
    pub fn reduce(&mut self) -> Done<()> {
        self.debit(1)
    }

    pub(crate) fn debit(&mut self, units: u64) -> Done<()> {
        if let Some(left) = &mut self.reductions {
            *left = left.checked_sub(units).ok_or(Halt::Reductions)?;
        }
        Ok(())
    }

    /// The await at which the test supplied a conflicting fixture.
    #[must_use]
    pub const fn fixture_conflict(&self) -> Option<u32> {
        self.fixture
    }

    /// Transfer a test root or run a member in the current invocation.
    ///
    /// # Errors
    /// A malformed operand, exhaustion, or a conflicting fixture.
    pub fn world_member(
        &mut self,
        op: Option<vibra_ir::external::host::TestWorldOp>,
        args: &[u32],
        dst: u32,
        resume: u32,
    ) -> Done<()> {
        use vibra_ir::authority::Issued;
        self.cell_index(dst)?;
        let issued = if let Some(op) = op {
            let invocation = self.invocation()?;
            let Some((&world, fixtures)) = args.split_first() else {
                return Err(self.defect());
            };
            let receiver = self.slot(world)?;
            let token = self.token_of(receiver)?;
            let cells = fixtures
                .iter()
                .map(|&s| self.slot(s))
                .collect::<Done<Vec<_>>>()?;
            let values = self.check(reply::fixtures(&self.store, op, &cells))?;
            self.debit(vibra_ir::reductions::world_charge(op, &values))?;
            match self
                .broker
                .test_world(op, token, &values, invocation.ordinal)
            {
                Ok(issued) => issued,
                Err(HostFault::ConflictingFixture(_)) => {
                    self.fixture = Some(invocation.origin);
                    return Err(Halt::Failed);
                }
                Err(fault) => return Err(self.host_fault(fault, invocation.origin)),
            }
        } else {
            if !args.is_empty() {
                return Err(self.defect());
            }
            Issued::Grant(self.world.take().ok_or_else(|| self.defect())?)
        };
        self.debit(vibra_ir::reductions::issued_charge(&issued))?;
        match issued {
            Issued::Grant(token) => {
                let cell = self.install_grant(token)?;
                self.set_slot(dst, cell)?;
            }
            Issued::Bundle(mut fields) => {
                fields.sort_unstable_by_key(|(name, _)| *name);
                self.world_record(
                    dst,
                    fields.into_iter().map(|(_, token)| token),
                    Self::install_grant,
                )?;
            }
            Issued::Output { stdout, stderr } => {
                self.world_record(dst, [stderr, stdout].into_iter(), |ctx, bytes| {
                    let value = ctx.store.new_bytes(kind::BYTES, &bytes);
                    ctx.check(value).map(Cell::reference)
                })?;
            }
        }
        self.set_resume(resume)
    }

    // Install the parent first so unwind owns even a partially filled reply.
    fn world_record<T>(
        &mut self,
        dst: u32,
        fields: impl ExactSizeIterator<Item = T>,
        mut make: impl FnMut(&mut Self, T) -> Done<Cell>,
    ) -> Done<()> {
        let count = u32::try_from(fields.len()).map_err(|_| Halt::Exhausted)?;
        let record = self.store.alloc(kind::RECORD, STRIDE_CELLS, count, 0);
        let record = self.check(record)?;
        self.set_slot(dst, Cell::reference(record))?;
        for (index, field) in (0..).zip(fields) {
            let cell = make(self, field)?;
            let wrote = self.store.set_cell(record, index, cell);
            self.check(wrote)?;
        }
        Ok(())
    }

    /// Performs one synchronous operation on borrowed slots. The complete
    /// reply must fit before the frame advances. There is no checkpoint
    /// between dispatch and commit.
    ///
    /// # Errors
    ///
    /// Exhaustion, an invalid program operand, or an invalid grant, reply
    /// or receipt. A failure to accept a reply leaves its event uncommitted.
    pub fn host(
        &mut self,
        op: HostOp,
        grant: u32,
        args: &[u32],
        shape: ReplyShape<'_>,
        dst: u32,
        resume: u32,
    ) -> Done<()> {
        let invocation = self.invocation()?;
        let receiver = self.slot(grant)?;
        let token = self.token_of(receiver)?;
        self.cell_index(dst)?;
        let row = op.row();
        if args.len() != row.parameters.len() {
            return Err(self.defect());
        }
        let mut held = Vec::with_capacity(args.len());
        for (param, &slot) in row.parameters.iter().zip(args) {
            let cell = self.slot(slot)?;
            let operand = reply::Operand::read(&self.store, param.ty, cell);
            held.push(self.check(operand)?);
        }
        let arguments: Vec<_> = held.iter().map(reply::Operand::borrow).collect();
        self.debit(vibra_ir::reductions::CALL_CHARGE)?;
        let origin = if invocation.origin == 0 {
            None
        } else {
            let index =
                usize::try_from(invocation.origin - 1).map_err(|_| self.defect())?;
            let Some(span) = self.origins.get(index) else {
                return Err(self.defect());
            };
            Some(span)
        };
        let request = HostRequest {
            op,
            grant: token,
            arguments: &arguments,
            invocation: invocation.ordinal,
            parent: invocation.parent,
            origin,
            room: self.store.room(),
        };
        let completion = self
            .broker
            .host_with_budget(request, self.reductions.unwrap_or(u64::MAX))
            .map_err(|fault| self.host_fault(fault, invocation.origin))?;
        if matches!(completion.reply, vibra_ir::authority::HostReply::Ok(_)) {
            self.debit(vibra_ir::reductions::write_bytes(op, &arguments))?;
        }
        self.debit(vibra_ir::reductions::reply_charge(op, &completion.reply))?;
        let result = reply::accept(&mut self.store, &row, shape, completion.reply)
            .map_err(|error| match error {
                StoreError::Exhausted => Halt::Exhausted,
                StoreError::Fault => {
                    self.trap(vibra_ir::Trap::InvalidHostValue, invocation.origin)
                }
            })?;
        self.set_slot(dst, result)?;
        self.set_resume(resume)?;
        if let Some(receipt) = completion.receipt {
            self.broker
                .commit(receipt)
                .map_err(|fault| self.host_fault(fault, invocation.origin))?;
        }
        Ok(())
    }

    fn host_fault(&mut self, fault: HostFault, origin: u32) -> Halt {
        match fault {
            HostFault::Reductions => Halt::Reductions,
            HostFault::MemoryExhausted => Halt::Exhausted,
            HostFault::InvalidHostValue(_) | HostFault::ConflictingFixture(_) => {
                self.trap(vibra_ir::Trap::InvalidHostValue, origin)
            }
        }
    }

    /// Assembles an object of arena kind `kind` from the consumed `cells` and
    /// writes a reference to it to `dst`.
    ///
    /// # Errors
    ///
    /// The host event when the limit does not admit the object, a trap for
    /// slots the frame does not hold, and the trap of a toolchain defect for
    /// the sealed kind `GRANT`, which only [`Context::install_grant`] makes,
    /// and for an interface value (`INTERFACE`) that is not two cells with a
    /// type descriptor second: nothing is taken from the frame then.
    pub fn build(
        &mut self,
        dst: u32,
        kind: u8,
        variant: u32,
        cells: &[u32],
    ) -> Done<()> {
        if kind == kind::INTERFACE {
            // The held value, then the descriptor of its type. A descriptor
            // names a closed node of the table by construction.
            let [_, descriptor] = cells else {
                return Err(self.defect());
            };
            if self.slot(*descriptor)?.as_type().is_none() {
                return Err(self.defect());
            }
        }
        let taken = self.take_slots(cells)?;
        let store = &mut self.store;
        let built = (|| {
            let len = u32::try_from(taken.len()).map_err(|_| StoreError::Exhausted)?;
            let value = store.alloc(kind, STRIDE_CELLS, len, variant)?;
            for (index, cell) in (0..len).zip(taken) {
                store.set_cell(value, index, cell)?;
            }
            Ok(Cell::reference(value))
        })();
        let cell = self.check(built)?;
        self.set_slot(dst, cell)
    }

    /// Writes to `dst` another reference to cell `index` of the borrowed
    /// object in `object`.
    ///
    /// # Errors
    ///
    /// A trap for a slot that holds no object, an index outside it, or a
    /// sealed object, which has no cell a program reads.
    pub fn cell(&mut self, dst: u32, object: u32, index: u32) -> Done<()> {
        let object = self.slot(object)?;
        let store = &mut self.store;
        let read = (|| {
            let cell = store.cell(object.as_ref().ok_or(StoreError::Fault)?, index)?;
            store.dup_cell(cell)?;
            Ok(cell)
        })();
        let cell = self.check(read)?;
        self.set_slot(dst, cell)
    }

    /// Writes the variant word of the borrowed object in `object` to `dst`
    /// as an `I32`.
    ///
    /// # Errors
    ///
    /// A trap for a slot that holds no object.
    pub fn variant_of(&mut self, dst: u32, object: u32) -> Done<()> {
        let object = self.slot(object)?;
        let read = object
            .as_ref()
            .ok_or(StoreError::Fault)
            .and_then(|value| self.store.variant(value));
        let variant = self.check(read)?;
        self.set_slot(dst, Cell::i32(variant))
    }

    /// Writes to `dst`, as an `I32`, which value of an interface value type
    /// the borrowed object in `object` is: `1` for a sealed grant and `0`
    /// for an interface value.
    ///
    /// # Errors
    ///
    /// A trap for a slot that holds no object, and the trap of a toolchain
    /// defect for an object of any other kind, which the checker rules out.
    pub fn sealed_of(&mut self, dst: u32, object: u32) -> Done<()> {
        let object = self.slot(object)?;
        let read = object
            .as_ref()
            .ok_or(StoreError::Fault)
            .and_then(|value| self.store.kind(value));
        let sealed = match self.check(read)? {
            kind::GRANT => 1,
            kind::INTERFACE => 0,
            _ => return Err(self.defect()),
        };
        self.set_slot(dst, Cell::i32(sealed))
    }

    /// Builds a function value (see [`Context::function_value`]) and writes
    /// it to `dst`.
    ///
    /// # Errors
    ///
    /// As [`Context::function_value`].
    pub fn make_function(
        &mut self,
        dst: u32,
        function: u32,
        slots: u32,
        params: u32,
        captures: &[u32],
    ) -> Done<()> {
        let cell = self.function_value(function, slots, params, captures)?;
        self.set_slot(dst, cell)
    }

    /// The block a `Branch` continues at: `then_block` when the borrowed
    /// scalar in `cond` is nonzero, and `else_block` otherwise.
    ///
    /// # Errors
    ///
    /// A trap for a slot outside the frame.
    pub fn branch(&mut self, cond: u32, then_block: u32, else_block: u32) -> Done<u32> {
        Ok(if self.slot(cond)?.bits == 0 {
            else_block
        } else {
            then_block
        })
    }

    /// The block a `Switch` continues at: `targets[value]` for the borrowed
    /// scalar in `value`, or `default` past the list.
    ///
    /// # Errors
    ///
    /// A trap for a slot outside the frame.
    pub fn switch(&mut self, value: u32, targets: &[u32], default: u32) -> Done<u32> {
        let value = self.slot(value)?.bits;
        let target = usize::try_from(value)
            .ok()
            .and_then(|index| targets.get(index));
        Ok(*target.unwrap_or(&default))
    }
}
