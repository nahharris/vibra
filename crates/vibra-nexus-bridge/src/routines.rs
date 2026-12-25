//! The `nexus_*` routines: the whole surface generated code calls.
//!
//! Each routine converts its arguments and calls the [`Context`] method the
//! reference stepper calls for the same transfer or instruction, so the
//! stepper's evidence transfers to generated code. Generated code names slots
//! by index; no pointer into the value store or the cell stack crosses.
//!
//! # Contract of every routine
//!
//! - `ctx` is the handle the dispatcher passed to the running step function,
//!   used on that thread, during that call. A null `ctx` is answered with
//!   [`STATUS_TRAP`].
//! - An operand list is `(args, count)`: `args` addresses `count` readable,
//!   aligned `u32` slot indices, or may be null when `count` is zero. `count`
//!   may not exceed the frame of the running function. The targets of
//!   [`nexus_switch`] are blocks, not slots, and have a bound of their own,
//!   [`MAX_SWITCH_TARGETS`].
//! - A block (`resume`, or the block a branch or switch answers) at or past
//!   the running function's `blocks` is a defect, like the following.
//! - A slot, function, constant, or origin outside its range is a defect of
//!   the toolchain: the routine records the trap of an invalid checked program
//!   and answers [`STATUS_TRAP`]. The verifier rules such calls out; the
//!   routines are nevertheless memory-safe when the rule is broken.
//! - No routine panics or unwinds. A routine answers `STATUS_CONTINUE` when it
//!   completed, [`STATUS_TRAP`] when a trap was recorded, and
//!   [`STATUS_EXHAUSTED`] at the host event, and [`nexus_intrinsic`] answers
//!   [`STATUS_FAILED`] when an assertion did not hold. Exceptions are
//!   documented on the routine.
//!
//! # The list
//!
//! [`ROUTINES`] names every routine with its C signature and the methods of
//! [`Context`] it performs its instruction or transfer through. The code
//! generator imports from that list and from nowhere else, and its tests hold
//! the methods of each routine to the methods the stepper's arm of the same
//! kind calls.

use vibra_ir::Trap;
use vibra_ir::arena::{class, kind};
use vibra_ir::external::host::HostOp;
/// The rows of the `@compiler` registry [`nexus_intrinsic`] runs, which are the
/// rows the context executes. A row crosses the boundary as its position in
/// this list, so the list is part of the ABI: a row is added at its end.
pub use vibra_nexus::INTRINSICS;
use vibra_nexus::reply::ReplyShape;
use vibra_nexus::{Callable, Cell, Context, Halt, Part};

use crate::abi::{
    CLASS_F32, CLASS_F64, CLASS_I32, CLASS_I64, KIND_INTERFACE, KIND_LIST, KIND_RECORD,
    KIND_TUPLE, KIND_VARIANT, KIND_WRAPPER, NexusContext, SELECT_CHOICE, SELECT_MEMBER,
    STATUS_CONTINUE, STATUS_DONE, STATUS_EXHAUSTED, STATUS_FAILED, STATUS_PROCEED,
    STATUS_TRAP, decode_scalar_op, trap_of_number,
};
use crate::admission::{ConstantData, FunctionInfo, Image};

type Done<T> = Result<T, Halt>;

/// The most targets a `nexus_switch` may name.
pub const MAX_SWITCH_TARGETS: u32 = 1 << 20;

/// The operations of the host registry [`nexus_host`] performs: those whose
/// arguments and replies the runtime represents, which are the operations the
/// verifier admits. An operation crosses the boundary as its position in this
/// list, so the list is part of the ABI: an operation is added at its end.
pub const HOST_OPERATIONS: &[HostOp] = &[
    HostOp::IoStdinText,
    HostOp::IoStdinBytes,
    HostOp::IoStdoutText,
    HostOp::IoStdoutBytes,
    HostOp::IoStderrText,
    HostOp::IoStderrBytes,
    HostOp::FsReadFile,
    HostOp::FsReadText,
    HostOp::FsReadEntries,
    HostOp::FsWriteFile,
    HostOp::FsWriteText,
    HostOp::EnvReadVar,
    HostOp::EnvReadArgs,
    HostOp::RandomGenerateBytes,
    HostOp::TimeNowWall,
    HostOp::TimeNowMonotonic,
    HostOp::FsMetadataStat,
];

/// An exported routine: the code generator's import list, one entry at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Routine {
    /// The symbol.
    pub name: &'static str,
    /// The C prototype, with `NexusContext *` the handle.
    pub signature: &'static str,
    /// The methods of [`Context`] the routine performs its instruction or
    /// transfer through, by name. A routine that chooses between two methods
    /// lists both. The checks a routine makes of its own arguments are not
    /// listed: they perform nothing.
    pub methods: &'static [&'static str],
}

/// Every routine this crate exports. The single source of truth for the code
/// generator; a test compares it with the `#[unsafe(no_mangle)]` items of the
/// sources, and the methods of each entry with the methods the routine's body
/// calls. The launcher's `main` is not a routine.
pub const ROUTINES: &[Routine] = &[
    Routine {
        name: "nexus_call",
        signature: "uint32_t nexus_call(NexusContext *, uint32_t function, const uint32_t *args, uint32_t argc, uint32_t dst, uint32_t resume)",
        methods: &["call"],
    },
    Routine {
        name: "nexus_call_value",
        signature: "uint32_t nexus_call_value(NexusContext *, uint32_t callee, const uint32_t *args, uint32_t argc, uint32_t dst, uint32_t resume, uint32_t origin)",
        methods: &["call_value"],
    },
    Routine {
        name: "nexus_tail_call",
        signature: "uint32_t nexus_tail_call(NexusContext *, uint32_t function, const uint32_t *args, uint32_t argc)",
        methods: &["tail_call"],
    },
    Routine {
        name: "nexus_tail_call_value",
        signature: "uint32_t nexus_tail_call_value(NexusContext *, uint32_t callee, const uint32_t *args, uint32_t argc, uint32_t origin)",
        methods: &["tail_call_value"],
    },
    Routine {
        name: "nexus_await",
        signature: "uint32_t nexus_await(NexusContext *, uint32_t plan, uint32_t origin, uint32_t dst, uint32_t resume)",
        methods: &["await_plan"],
    },
    Routine {
        name: "nexus_tail_await",
        signature: "uint32_t nexus_tail_await(NexusContext *, uint32_t plan, uint32_t origin)",
        methods: &["tail_await"],
    },
    Routine {
        name: "nexus_host",
        signature: "uint32_t nexus_host(NexusContext *, uint32_t op, uint32_t grant, const uint32_t *args, uint32_t count, const uint32_t *shape, uint32_t dst, uint32_t resume)",
        methods: &["host"],
    },
    Routine {
        name: "nexus_ret",
        signature: "uint32_t nexus_ret(NexusContext *, uint32_t slot)",
        methods: &["ret"],
    },
    Routine {
        name: "nexus_global",
        signature: "uint32_t nexus_global(NexusContext *, uint32_t global, uint32_t dst, uint32_t resume)",
        methods: &["global"],
    },
    Routine {
        name: "nexus_trap",
        signature: "uint32_t nexus_trap(NexusContext *, uint32_t code, uint32_t origin)",
        methods: &["trap"],
    },
    Routine {
        name: "nexus_scalar",
        signature: "uint32_t nexus_scalar(NexusContext *, uint32_t dst, uint32_t class, uint64_t bits)",
        methods: &["scalar"],
    },
    Routine {
        name: "nexus_constant",
        signature: "uint32_t nexus_constant(NexusContext *, uint32_t dst, uint32_t constant)",
        methods: &["constant_text", "constant_bytes"],
    },
    Routine {
        name: "nexus_copy",
        signature: "uint32_t nexus_copy(NexusContext *, uint32_t dst, uint32_t src)",
        methods: &["copy"],
    },
    Routine {
        name: "nexus_move",
        signature: "uint32_t nexus_move(NexusContext *, uint32_t dst, uint32_t src)",
        methods: &["move_slot"],
    },
    Routine {
        name: "nexus_drop",
        signature: "uint32_t nexus_drop(NexusContext *, uint32_t slot)",
        methods: &["drop_slot"],
    },
    Routine {
        name: "nexus_op",
        signature: "uint32_t nexus_op(NexusContext *, uint32_t dst, uint32_t op, uint32_t left, uint32_t right)",
        methods: &["scalar_op"],
    },
    Routine {
        name: "nexus_intrinsic",
        signature: "uint32_t nexus_intrinsic(NexusContext *, uint32_t row, const uint32_t *operands, uint32_t count, uint32_t dst, uint32_t origin)",
        methods: &["intrinsic"],
    },
    Routine {
        name: "nexus_build",
        signature: "uint32_t nexus_build(NexusContext *, uint32_t dst, uint32_t kind, uint32_t variant, const uint32_t *cells, uint32_t count)",
        methods: &["build"],
    },
    Routine {
        name: "nexus_cell",
        signature: "uint32_t nexus_cell(NexusContext *, uint32_t dst, uint32_t object, uint32_t index)",
        methods: &["cell"],
    },
    Routine {
        name: "nexus_variant",
        signature: "uint32_t nexus_variant(NexusContext *, uint32_t dst, uint32_t object)",
        methods: &["variant_of"],
    },
    Routine {
        name: "nexus_function",
        signature: "uint32_t nexus_function(NexusContext *, uint32_t dst, uint32_t function, const uint32_t *captures, uint32_t count)",
        methods: &["make_function"],
    },
    Routine {
        name: "nexus_plan",
        signature: "uint32_t nexus_plan(NexusContext *, uint32_t dst, uint32_t function, const uint32_t *captures, uint32_t count)",
        methods: &["plan"],
    },
    Routine {
        name: "nexus_type",
        signature: "uint32_t nexus_type(NexusContext *, uint32_t dst, uint32_t index)",
        methods: &["type_descriptor"],
    },
    Routine {
        name: "nexus_instantiate",
        signature: "uint32_t nexus_instantiate(NexusContext *, uint32_t dst, uint32_t index, const uint32_t *args, uint32_t count)",
        methods: &["instantiate"],
    },
    Routine {
        name: "nexus_branch",
        signature: "uint64_t nexus_branch(NexusContext *, uint32_t cond, uint32_t then_block, uint32_t else_block)",
        methods: &["branch"],
    },
    Routine {
        name: "nexus_switch",
        signature: "uint64_t nexus_switch(NexusContext *, uint32_t value, const uint32_t *targets, uint32_t count, uint32_t default_block)",
        methods: &["switch"],
    },
    Routine {
        name: "nexus_select",
        signature: "uint32_t nexus_select(NexusContext *, uint32_t dst, uint32_t interface, uint32_t part, uint32_t index, uint32_t receiver, const uint32_t *args, uint32_t count)",
        methods: &["select"],
    },
    Routine {
        name: "nexus_sealed",
        signature: "uint32_t nexus_sealed(NexusContext *, uint32_t dst, uint32_t object)",
        methods: &["sealed_of"],
    },
    Routine {
        name: "nexus_world",
        signature: "uint32_t nexus_world(NexusContext *, uint32_t row, const uint32_t *args, uint32_t count, uint32_t dst, uint32_t resume)",
        methods: &["world_member"],
    },
    Routine {
        name: "nexus_reduce",
        signature: "uint32_t nexus_reduce(NexusContext *)",
        methods: &["reduce"],
    },
];

/// The position of the routine `name` in [`ROUTINES`], by which its calls are
/// counted. It is evaluated at compile time, where a name that is not in the
/// list is an error.
const fn position(name: &str) -> usize {
    let mut rest = ROUTINES;
    let mut position = 0;
    loop {
        assert!(!rest.is_empty(), "no routine has this name");
        if let Some((routine, after)) = rest.split_first() {
            if same(routine.name.as_bytes(), name.as_bytes()) {
                return position;
            }
            rest = after;
            position += 1;
        }
    }
}

/// Whether two texts are equal, at compile time.
const fn same(mut left: &[u8], mut right: &[u8]) -> bool {
    loop {
        match (left.split_first(), right.split_first()) {
            (None, None) => return true,
            (Some((one, ones)), Some((other, others))) if *one == *other => {
                left = ones;
                right = others;
            }
            _ => return false,
        }
    }
}

/// What a routine can reach: the context and the admitted program. It lives on
/// the dispatcher's stack for one step, and `*mut NexusContext` is its address.
pub(crate) struct Session<'a, 'h> {
    pub(crate) ctx: &'a mut Context<'h>,
    pub(crate) code: &'a Image,
}

const fn halt_status(halt: Halt) -> u32 {
    match halt {
        Halt::Trap => STATUS_TRAP,
        Halt::Reductions => crate::STATUS_REDUCTIONS,
        Halt::Exhausted => STATUS_EXHAUSTED,
        Halt::Failed => STATUS_FAILED,
    }
}

impl<'a> Session<'a, '_> {
    fn defect(&mut self) -> Halt {
        self.ctx.trap(Trap::InvalidCheckedProgram, 0)
    }

    fn function(&mut self, function: u32) -> Done<FunctionInfo> {
        let index = usize::try_from(function).unwrap_or(usize::MAX);
        match self.code.functions.get(index) {
            Some(info) => Ok(*info),
            None => Err(self.defect()),
        }
    }

    /// A function a direct transfer or a plan may name: no environment, and
    /// exactly `count` parameters.
    fn direct(&mut self, function: u32, count: usize) -> Done<FunctionInfo> {
        let info = self.function(function)?;
        if info.env || usize::try_from(info.params).ok() != Some(count) {
            return Err(self.defect());
        }
        Ok(info)
    }

    /// What the image has at the function a value names, as the header of a
    /// value over it must say: a function that takes an environment.
    fn callable(&self) -> impl Fn(u32) -> Option<Callable> + 'a {
        let functions = &self.code.functions;
        move |function| {
            let info = functions.get(usize::try_from(function).ok()?)?;
            info.env.then_some(Callable {
                slots: info.slots,
                params: info.params,
            })
        }
    }

    /// The running function, whose blocks bound every block a routine names.
    fn running(&mut self) -> Done<FunctionInfo> {
        let running = self.ctx.function()?;
        self.function(running)
    }

    /// A block of the running function.
    fn block(&mut self, block: u32) -> Done<u32> {
        if block < self.running()?.blocks {
            Ok(block)
        } else {
            Err(self.defect())
        }
    }

    /// A slot of the running frame that holds nothing. An empty slot and the
    /// 32-bit zero are one cell, so a slot that holds that zero is one.
    fn empty(&mut self, slot: u32) -> Done<u32> {
        if self.ctx.slot(slot)? == Cell::EMPTY {
            Ok(slot)
        } else {
            Err(self.defect())
        }
    }

    fn origin(&mut self, origin: u32) -> Done<u32> {
        let known = usize::try_from(origin)
            .is_ok_and(|ordinal| ordinal <= self.code.origins.len());
        if known {
            Ok(origin)
        } else {
            Err(self.defect())
        }
    }

    /// The operand list `(args, count)`, bounded by the running frame.
    fn operands<'l>(&mut self, args: *const u32, count: u32) -> Done<&'l [u32]> {
        if count == 0 {
            return Ok(&[]);
        }
        let frame = self.running()?.slots;
        self.list(args, count, frame)
    }

    /// The reply shape at `shape` for `op`, as [`nexus_host`] describes it:
    /// the index of `Result.ok`, the index of `Result.err`, and the index of
    /// each case of the operation's error type. The length comes first, and no
    /// word after it is read unless it is the length `op` has.
    fn shape(&mut self, op: HostOp, shape: *const u32) -> Done<Shape> {
        let cases = op.row().error.cases();
        let expected = u32::try_from(cases.len()).map_err(|_| self.defect())?;
        if *self.list(shape, 1, 1)? != [expected] {
            return Err(self.defect());
        }
        let words = expected.saturating_add(SHAPE_HEADER);
        let [_, ok, err, indices @ ..] = self.list(shape, words, words)? else {
            return Err(self.defect());
        };
        Ok(Shape {
            ok: *ok,
            err: *err,
            cases: cases.into_iter().zip(indices.iter().copied()).collect(),
        })
    }

    /// The list `(args, count)` of at most `bound` elements.
    fn list<'l>(
        &mut self,
        args: *const u32,
        count: u32,
        bound: u32,
    ) -> Done<&'l [u32]> {
        if count == 0 {
            return Ok(&[]);
        }
        if count > bound || args.is_null() || !args.is_aligned() {
            return Err(self.defect());
        }
        let Ok(len) = usize::try_from(count) else {
            return Err(self.defect());
        };
        // SAFETY: the pointer is non-null and aligned, and `count` is at most
        // `bound`, which is the frame size (admission bounded it by
        // `MAX_FRAME_SLOTS`), `MAX_SWITCH_TARGETS`, or the words of a reply
        // shape, so the byte size is far below `isize::MAX`. That `args`
        // addresses `count` readable `u32` is the routine's documented
        // precondition, which the code generator meets by emitting the list in
        // the step's own frame or in read-only data; a reply shape is read
        // past its first word only when that word states the length read.
        Ok(unsafe { std::slice::from_raw_parts(args, len) })
    }
}

/// The words of a reply shape before the indices of its cases: the count of
/// the cases, the index of `Result.ok`, and the index of `Result.err`.
pub const SHAPE_HEADER: u32 = 3;

/// A reply shape read from the program's read-only data.
struct Shape {
    ok: u32,
    err: u32,
    cases: Vec<(&'static str, u32)>,
}

/// Turns `ctx` into the session and runs `body` on it; answers the status. The
/// harness counts the call at `position`, that of the routine in [`ROUTINES`],
/// and the shipped archive counts nothing.
fn routine(
    ctx: *mut NexusContext,
    position: usize,
    body: impl FnOnce(&mut Session<'_, '_>) -> Done<u32>,
) -> u32 {
    if ctx.is_null() {
        return STATUS_TRAP;
    }
    #[cfg(feature = "harness")]
    crate::harness::count_routine(position);
    let _ = position;
    // SAFETY: every routine is `unsafe` with the precondition that `ctx` is
    // the handle the dispatcher passed to the running step function. The
    // dispatcher made it from `&mut Session` and passes it to no one else, so
    // the cast recovers the same type, and the session is exclusively ours
    // until the step function returns.
    let session = unsafe { &mut *ctx.cast::<Session<'_, '_>>() };
    match body(session) {
        Ok(status) => status,
        Err(halt) => halt_status(halt),
    }
}

/// As [`routine`], for the routines that answer a block and a status together:
/// the low 32 bits are the block, the high 32 the status.
fn selector(
    ctx: *mut NexusContext,
    position: usize,
    body: impl FnOnce(&mut Session<'_, '_>) -> Done<u32>,
) -> u64 {
    let mut block = 0;
    let status = routine(ctx, position, |session| {
        block = body(session)?;
        Ok(STATUS_CONTINUE)
    });
    (u64::from(status) << 32) | u64::from(block)
}

const fn scalar_class(code: u32) -> Option<u8> {
    match code {
        CLASS_I32 => Some(class::I32),
        CLASS_I64 => Some(class::I64),
        CLASS_F32 => Some(class::F32),
        CLASS_F64 => Some(class::F64),
        _ => None,
    }
}

const fn object_kind(code: u32) -> Option<u8> {
    match code {
        KIND_TUPLE => Some(kind::TUPLE),
        KIND_LIST => Some(kind::LIST),
        KIND_RECORD => Some(kind::RECORD),
        KIND_VARIANT => Some(kind::VARIANT),
        KIND_WRAPPER => Some(kind::WRAPPER),
        KIND_INTERFACE => Some(kind::INTERFACE),
        _ => None,
    }
}

/// A non-tail call of a known function: the consumed operand list becomes the
/// callee's parameters, and the caller continues at block `resume` with the
/// result in slot `dst`. A checkpoint: answer `STATUS_CONTINUE` and return from
/// the step.
///
/// # Safety
///
/// The contract of the module; `function` must take `argc` parameters and no
/// environment, or the routine records a defect.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_call(
    ctx: *mut NexusContext,
    function: u32,
    args: *const u32,
    argc: u32,
    dst: u32,
    resume: u32,
) -> u32 {
    routine(ctx, const { position("nexus_call") }, |session| {
        let args = session.operands(args, argc)?;
        let info = session.direct(function, args.len())?;
        let resume = session.block(resume)?;
        session.ctx.call(function, info.slots, args, dst, resume)?;
        Ok(STATUS_CONTINUE)
    })
}

/// A non-tail call through the function value in the borrowed slot `callee`.
/// A checkpoint. A callee that is no function value, or takes another number
/// of operands, is a defect.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_call_value(
    ctx: *mut NexusContext,
    callee: u32,
    args: *const u32,
    argc: u32,
    dst: u32,
    resume: u32,
    origin: u32,
) -> u32 {
    routine(ctx, const { position("nexus_call_value") }, |session| {
        let origin = session.origin(origin)?;
        let args = session.operands(args, argc)?;
        let resume = session.block(resume)?;
        let program = session.callable();
        session
            .ctx
            .call_value(callee, args, dst, resume, origin, program)?;
        Ok(STATUS_CONTINUE)
    })
}

/// A tail transfer to a known function: the callee replaces the running
/// frame. A checkpoint.
///
/// # Safety
///
/// As [`nexus_call`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_tail_call(
    ctx: *mut NexusContext,
    function: u32,
    args: *const u32,
    argc: u32,
) -> u32 {
    routine(ctx, const { position("nexus_tail_call") }, |session| {
        let args = session.operands(args, argc)?;
        let info = session.direct(function, args.len())?;
        session.ctx.tail_call(function, info.slots, args)?;
        Ok(STATUS_CONTINUE)
    })
}

/// A tail transfer through the function value in the borrowed slot `callee`.
/// A checkpoint.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_tail_call_value(
    ctx: *mut NexusContext,
    callee: u32,
    args: *const u32,
    argc: u32,
    origin: u32,
) -> u32 {
    routine(
        ctx,
        const { position("nexus_tail_call_value") },
        |session| {
            let origin = session.origin(origin)?;
            let args = session.operands(args, argc)?;
            let program = session.callable();
            session.ctx.tail_call_value(callee, args, origin, program)?;
            Ok(STATUS_CONTINUE)
        },
    )
}

/// An `await` of the plan in the borrowed slot `plan`, at origin ordinal
/// `origin`: a new invocation of the plan's function over copies of its
/// captures, after which the caller continues at block `resume` with the result
/// in the empty slot `dst`. A checkpoint: answer `STATUS_CONTINUE` and return
/// from the step. A `plan` that holds no plan and a `dst` that is full are
/// defects at `origin`.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_await(
    ctx: *mut NexusContext,
    plan: u32,
    origin: u32,
    dst: u32,
    resume: u32,
) -> u32 {
    routine(ctx, const { position("nexus_await") }, |session| {
        let origin = session.origin(origin)?;
        let resume = session.block(resume)?;
        session.ctx.await_plan(plan, origin, dst, resume)?;
        Ok(STATUS_CONTINUE)
    })
}

/// An `await` in tail position: the new invocation of the plan in the borrowed
/// slot `plan` replaces the running frame. A checkpoint. A `plan` that holds no
/// plan is a defect at `origin`.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_tail_await(
    ctx: *mut NexusContext,
    plan: u32,
    origin: u32,
) -> u32 {
    routine(ctx, const { position("nexus_tail_await") }, |session| {
        let origin = session.origin(origin)?;
        session.ctx.tail_await(plan, origin)?;
        Ok(STATUS_CONTINUE)
    })
}

/// Performs the host operation `op`, a position in [`HOST_OPERATIONS`], through
/// the grant in the borrowed slot `grant` over the borrowed operand list: one
/// request, whose reply is in the empty slot `dst` and whose event is committed
/// when the routine answers. The frame continues at block `resume`. A
/// checkpoint: the routine gives generated code a status and nothing else, and
/// the step returns that status at once.
///
/// `shape` addresses the reply shape in the program's read-only data, aligned
/// `u32` words: the count of the cases of the operation's error type, the
/// variant index of `Result.ok`, the variant index of `Result.err`, and the
/// variant index of each case, in the order the registry lists the cases. A
/// null or unaligned `shape`, and a count that is not the operation's, are
/// defects found before any other word is read.
///
/// A number past [`HOST_OPERATIONS`], an operation the program's list of
/// required host symbols lacks, an operand count that is not the operation's,
/// a `dst` that is full, and an operand that is no value of its parameter are
/// defects too, and a `grant` that holds no grant of the run is an invalid
/// host value. Each is found before the request, so a refused call reaches no
/// driver.
///
/// # Safety
///
/// The contract of the module; `shape` is null or addresses at least one
/// readable `u32`, and as many as that word states after the three words the
/// shape starts with.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn nexus_host(
    ctx: *mut NexusContext,
    op: u32,
    grant: u32,
    args: *const u32,
    count: u32,
    shape: *const u32,
    dst: u32,
    resume: u32,
) -> u32 {
    routine(ctx, const { position("nexus_host") }, |session| {
        let args = session.operands(args, count)?;
        let index = usize::try_from(op).unwrap_or(usize::MAX);
        let Some(op) = HOST_OPERATIONS.get(index).copied() else {
            return Err(session.defect());
        };
        if !session.code.operations.contains(&op) {
            return Err(session.defect());
        }
        let Shape { ok, err, cases } = session.shape(op, shape)?;
        let shape = ReplyShape {
            ok,
            err,
            cases: &cases,
        };
        let dst = session.empty(dst)?;
        let resume = session.block(resume)?;
        session.ctx.host(op, grant, args, shape, dst, resume)?;
        Ok(STATUS_CONTINUE)
    })
}

/// Leaves the running frame with the consumed value of `slot`. A checkpoint.
/// Answers `STATUS_DONE` when that frame was the entry's (the step returns it
/// as it is), and `STATUS_CONTINUE` otherwise.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_ret(ctx: *mut NexusContext, slot: u32) -> u32 {
    routine(ctx, const { position("nexus_ret") }, |session| {
        Ok(if session.ctx.ret(slot)? {
            STATUS_DONE
        } else {
            STATUS_CONTINUE
        })
    })
}

/// Reads module value `global` into `dst`. Answers `STATUS_CONTINUE` when the
/// first read pushed the initializer (a checkpoint: return from the step), and
/// `STATUS_PROCEED` when the value was ready and is now in `dst` (carry on at
/// block `resume` inside the step).
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_global(
    ctx: *mut NexusContext,
    global: u32,
    dst: u32,
    resume: u32,
) -> u32 {
    routine(ctx, const { position("nexus_global") }, |session| {
        let index = usize::try_from(global).unwrap_or(usize::MAX);
        let Some(initializer) = session.code.globals.get(index).copied() else {
            return Err(session.defect());
        };
        let info = session.function(initializer)?;
        let resume = session.block(resume)?;
        Ok(
            if session
                .ctx
                .global(global, initializer, info.slots, dst, resume)?
            {
                STATUS_CONTINUE
            } else {
                STATUS_PROCEED
            },
        )
    })
}

/// Records the trap `code` names (a [`crate::trap_number`]) at origin ordinal
/// `origin`. Always answers `STATUS_TRAP`; a number no trap has is a defect
/// instead.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_trap(
    ctx: *mut NexusContext,
    code: u32,
    origin: u32,
) -> u32 {
    routine(ctx, const { position("nexus_trap") }, |session| {
        let origin = session.origin(origin)?;
        Err(match trap_of_number(code) {
            Some(trap) => session.ctx.trap(trap, origin),
            None => session.defect(),
        })
    })
}

/// Writes a scalar of `class` (`CLASS_*`) with `bits` to `dst`.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_scalar(
    ctx: *mut NexusContext,
    dst: u32,
    class: u32,
    bits: u64,
) -> u32 {
    routine(ctx, const { position("nexus_scalar") }, |session| {
        let Some(class) = scalar_class(class) else {
            return Err(session.defect());
        };
        session.ctx.scalar(dst, class, bits)?;
        Ok(STATUS_CONTINUE)
    })
}

/// Builds constant `constant` of the program in the value store and writes a
/// reference to it to `dst`.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_constant(
    ctx: *mut NexusContext,
    dst: u32,
    constant: u32,
) -> u32 {
    routine(ctx, const { position("nexus_constant") }, |session| {
        let index = usize::try_from(constant).unwrap_or(usize::MAX);
        let code = session.code;
        match code.constants.get(index) {
            Some(ConstantData::Str(text)) => {
                session.ctx.constant_text(dst, kind::STR, text)?;
            }
            Some(ConstantData::Atom(text)) => {
                session.ctx.constant_text(dst, kind::ATOM, text)?;
            }
            Some(ConstantData::Bytes(bytes)) => {
                session.ctx.constant_bytes(dst, bytes)?;
            }
            None => return Err(session.defect()),
        }
        Ok(STATUS_CONTINUE)
    })
}

/// Writes another reference to the value of the borrowed slot `src` to `dst`.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_copy(ctx: *mut NexusContext, dst: u32, src: u32) -> u32 {
    routine(ctx, const { position("nexus_copy") }, |session| {
        session.ctx.copy(dst, src)?;
        Ok(STATUS_CONTINUE)
    })
}

/// Moves the value of `src` to `dst`, leaving `src` empty.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_move(ctx: *mut NexusContext, dst: u32, src: u32) -> u32 {
    routine(ctx, const { position("nexus_move") }, |session| {
        session.ctx.move_slot(dst, src)?;
        Ok(STATUS_CONTINUE)
    })
}

/// Releases whatever `slot` holds and leaves it empty.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_drop(ctx: *mut NexusContext, slot: u32) -> u32 {
    routine(ctx, const { position("nexus_drop") }, |session| {
        session.ctx.drop_slot(slot)?;
        Ok(STATUS_CONTINUE)
    })
}

/// A scalar operation (`OP_*`) over the borrowed slots `left` and `right`,
/// written to `dst`.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_op(
    ctx: *mut NexusContext,
    dst: u32,
    op: u32,
    left: u32,
    right: u32,
) -> u32 {
    routine(ctx, const { position("nexus_op") }, |session| {
        let Some(op) = decode_scalar_op(op) else {
            return Err(session.defect());
        };
        session.ctx.scalar_op(dst, op, left, right)?;
        Ok(STATUS_CONTINUE)
    })
}

/// Runs a row of the `@compiler` registry over the borrowed operand list and
/// writes its result to the empty slot `dst`. `row` is the position of the row
/// in [`INTRINSICS`]. A number past that list, an operand count that is not
/// the row's, an operand that is no value of the row's parameter, and a `dst`
/// that holds anything but the 32-bit zero an empty slot holds are defects.
/// `origin` is the origin ordinal of the call, which the failure of an
/// assertion row records; an assertion that does not hold answers
/// [`STATUS_FAILED`].
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_intrinsic(
    ctx: *mut NexusContext,
    row: u32,
    operands: *const u32,
    count: u32,
    dst: u32,
    origin: u32,
) -> u32 {
    routine(ctx, const { position("nexus_intrinsic") }, |session| {
        let operands = session.operands(operands, count)?;
        let index = usize::try_from(row).unwrap_or(usize::MAX);
        let Some(row) = INTRINSICS.get(index).copied() else {
            return Err(session.defect());
        };
        let dst = session.empty(dst)?;
        let origin = session.origin(origin)?;
        session.ctx.intrinsic(row, operands, dst, origin)?;
        Ok(STATUS_CONTINUE)
    })
}

/// Assembles an object of `kind` (`KIND_*`) with `variant` from the consumed
/// operand list and writes a reference to it to `dst`.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_build(
    ctx: *mut NexusContext,
    dst: u32,
    kind: u32,
    variant: u32,
    cells: *const u32,
    count: u32,
) -> u32 {
    routine(ctx, const { position("nexus_build") }, |session| {
        let cells = session.operands(cells, count)?;
        let Some(kind) = object_kind(kind) else {
            return Err(session.defect());
        };
        session.ctx.build(dst, kind, variant, cells)?;
        Ok(STATUS_CONTINUE)
    })
}

/// Writes another reference to cell `index` of the borrowed object in `object`
/// to `dst`.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_cell(
    ctx: *mut NexusContext,
    dst: u32,
    object: u32,
    index: u32,
) -> u32 {
    routine(ctx, const { position("nexus_cell") }, |session| {
        session.ctx.cell(dst, object, index)?;
        Ok(STATUS_CONTINUE)
    })
}

/// Writes the variant index of the borrowed object in `object` to `dst` as an
/// `I32`.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_variant(
    ctx: *mut NexusContext,
    dst: u32,
    object: u32,
) -> u32 {
    routine(ctx, const { position("nexus_variant") }, |session| {
        session.ctx.variant_of(dst, object)?;
        Ok(STATUS_CONTINUE)
    })
}

/// Builds a function value over `function`, holding the consumed capture list,
/// and writes it to `dst`. `function` must take an environment.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_function(
    ctx: *mut NexusContext,
    dst: u32,
    function: u32,
    captures: *const u32,
    count: u32,
) -> u32 {
    routine(ctx, const { position("nexus_function") }, |session| {
        let captures = session.operands(captures, count)?;
        let info = session.function(function)?;
        if !info.env {
            return Err(session.defect());
        }
        session
            .ctx
            .make_function(dst, function, info.slots, info.params, captures)?;
        Ok(STATUS_CONTINUE)
    })
}

/// Builds a plan over `function`, holding the consumed capture list, and writes
/// it to the empty slot `dst`. No frame is pushed: the function runs at an
/// `await`. `function` must take `count` parameters and no environment, and a
/// capture list that names a slot twice or names `dst` is a defect.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_plan(
    ctx: *mut NexusContext,
    dst: u32,
    function: u32,
    captures: *const u32,
    count: u32,
) -> u32 {
    routine(ctx, const { position("nexus_plan") }, |session| {
        let captures = session.operands(captures, count)?;
        let info = session.direct(function, captures.len())?;
        session.ctx.plan(dst, function, info.slots, captures)?;
        Ok(STATUS_CONTINUE)
    })
}

/// Writes the descriptor of node `index` of the program's type table to the
/// empty slot `dst`: a cell of class `TYPE` that holds the index. An `index`
/// the table does not hold, and the index of an open node, are defects.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_type(
    ctx: *mut NexusContext,
    dst: u32,
    index: u32,
) -> u32 {
    routine(ctx, const { position("nexus_type") }, |session| {
        session.ctx.type_descriptor(dst, index)?;
        Ok(STATUS_CONTINUE)
    })
}

/// Writes to the empty slot `dst` the descriptor of node `index` of the
/// program's type table with each of its type parameters replaced: parameter
/// `i` by the node the descriptor in slot `args[i]` holds. The operands are
/// borrowed. The result is the node the context's table already holds for
/// that type, or one interned now, which is charged to the limit and lives as
/// long as the context: a limit that does not cover it is exhaustion. An
/// `index` the table does not hold, a `count` other than the number of
/// parameters of the node, and an operand that is no descriptor are defects.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_instantiate(
    ctx: *mut NexusContext,
    dst: u32,
    index: u32,
    args: *const u32,
    count: u32,
) -> u32 {
    routine(ctx, const { position("nexus_instantiate") }, |session| {
        let args = session.operands(args, count)?;
        session.ctx.instantiate(dst, index, args)?;
        Ok(STATUS_CONTINUE)
    })
}

/// The block a `Branch` continues at: `then_block` when the borrowed scalar in
/// `cond` is nonzero, `else_block` otherwise. Answers a `u64`: the block in the
/// low 32 bits and a status in the high 32 (`STATUS_CONTINUE`, or a trap or
/// exhaustion, in which case the step returns that status).
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_branch(
    ctx: *mut NexusContext,
    cond: u32,
    then_block: u32,
    else_block: u32,
) -> u64 {
    selector(ctx, const { position("nexus_branch") }, |session| {
        let block = session.ctx.branch(cond, then_block, else_block)?;
        session.block(block)
    })
}

/// The block a `Switch` continues at: `targets[value]` for the borrowed scalar
/// in `value`, `default` past the list. Answers as [`nexus_branch`].
///
/// # Safety
///
/// The contract of the module; `targets` is read like an operand list, but its
/// elements are blocks, so `count` is at most [`MAX_SWITCH_TARGETS`], whatever
/// the frame of the running function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_switch(
    ctx: *mut NexusContext,
    value: u32,
    targets: *const u32,
    count: u32,
    default: u32,
) -> u64 {
    selector(ctx, const { position("nexus_switch") }, |session| {
        let targets = session.list(targets, count, MAX_SWITCH_TARGETS)?;
        let block = session.ctx.switch(value, targets, default)?;
        session.block(block)
    })
}

/// Selects the row of the implementation table of interface `interface`
/// that the borrowed descriptors in `receiver` and `args` name, and writes
/// to the empty slot `dst` the part of it `part` and `index` name: with
/// [`SELECT_MEMBER`], a function value over the row's entry for member
/// `index` that holds the descriptor of each binder; with [`SELECT_CHOICE`],
/// the descriptor of choice `index` instantiated over the binders, interned
/// as [`nexus_instantiate`] interns. Another `part`, an operand that is no
/// descriptor, no row or two rows that match, and a member or choice the row
/// does not have are defects.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_select(
    ctx: *mut NexusContext,
    dst: u32,
    interface: u32,
    part: u32,
    index: u32,
    receiver: u32,
    args: *const u32,
    count: u32,
) -> u32 {
    routine(ctx, const { position("nexus_select") }, |session| {
        let part = match part {
            SELECT_MEMBER => Part::Member(index),
            SELECT_CHOICE => Part::Choice(index),
            _ => return Err(session.defect()),
        };
        let args = session.operands(args, count)?;
        session.ctx.select(dst, interface, part, receiver, args)?;
        Ok(STATUS_CONTINUE)
    })
}

/// Writes to `dst`, as an `I32`, which value of an interface value type the
/// borrowed object in `object` is: `1` for a sealed grant and `0` for an
/// interface value. An object of any other kind is a defect.
///
/// # Safety
///
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_sealed(
    ctx: *mut NexusContext,
    dst: u32,
    object: u32,
) -> u32 {
    routine(ctx, const { position("nexus_sealed") }, |session| {
        session.ctx.sealed_of(dst, object)?;
        Ok(STATUS_CONTINUE)
    })
}
/// Bind the test root (zero) or call a test-world member (one-based).
/// Only the harness archive defines this symbol.
///
/// # Safety
/// The contract of the module.
#[cfg(feature = "harness")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_world(
    ctx: *mut NexusContext,
    row: u32,
    args: *const u32,
    count: u32,
    dst: u32,
    resume: u32,
) -> u32 {
    routine(ctx, const { position("nexus_world") }, |session| {
        let member = match row.checked_sub(1) {
            None => None,
            Some(i) => Some(
                *vibra_ir::external::host::TestWorldOp::ALL
                    .get(usize::try_from(i).map_err(|_| session.defect())?)
                    .ok_or_else(|| session.defect())?,
            ),
        };
        if usize::try_from(count).ok()
            != Some(member.map_or(0, |op| op.row().labelled.len() + 1))
        {
            return Err(session.defect());
        }
        let args = session.operands(args, count)?;
        let dst = session.empty(dst)?;
        let resume = session.block(resume)?;
        session.ctx.world_member(member, args, dst, resume)?;
        Ok(STATUS_CONTINUE)
    })
}

/// Enters a checked node without advancing the resume point.
///
/// # Safety
/// The contract of the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nexus_reduce(ctx: *mut NexusContext) -> u32 {
    routine(ctx, const { position("nexus_reduce") }, |session| {
        session.ctx.reduce()?;
        Ok(STATUS_CONTINUE)
    })
}
