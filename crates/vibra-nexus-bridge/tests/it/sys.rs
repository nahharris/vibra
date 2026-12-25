//! Safe-looking wrappers over the routines, for the step functions that stand in
//! for generated code. Each wrapper is one `unsafe` call, with the invariant
//! that makes it sound: the handle is the one the dispatcher passed to the
//! running step function, and every operand list is an array that outlives the
//! call.

use vibra_nexus_bridge as bridge;
use vibra_nexus_bridge::NexusContext;

pub type Ctx = *mut NexusContext;

fn ptr(list: &[u32]) -> *const u32 {
    if list.is_empty() {
        std::ptr::null()
    } else {
        list.as_ptr()
    }
}

fn count(list: &[u32]) -> u32 {
    u32::try_from(list.len()).unwrap_or(u32::MAX)
}

pub fn call(ctx: Ctx, function: u32, args: &[u32], dst: u32, resume: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle; `args` outlives the call.
    unsafe { bridge::nexus_call(ctx, function, ptr(args), count(args), dst, resume) }
}

pub fn call_value(ctx: Ctx, callee: u32, args: &[u32], dst: u32, resume: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle; `args` outlives the call.
    unsafe {
        bridge::nexus_call_value(ctx, callee, ptr(args), count(args), dst, resume, 0)
    }
}

pub fn tail_call(ctx: Ctx, function: u32, args: &[u32]) -> u32 {
    // SAFETY: `ctx` is the running step's handle; `args` outlives the call.
    unsafe { bridge::nexus_tail_call(ctx, function, ptr(args), count(args)) }
}

pub fn tail_call_value(ctx: Ctx, callee: u32, args: &[u32]) -> u32 {
    // SAFETY: `ctx` is the running step's handle; `args` outlives the call.
    unsafe { bridge::nexus_tail_call_value(ctx, callee, ptr(args), count(args), 0) }
}

pub fn ret(ctx: Ctx, slot: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_ret(ctx, slot) }
}

pub fn global(ctx: Ctx, global: u32, dst: u32, resume: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_global(ctx, global, dst, resume) }
}

pub fn trap(ctx: Ctx, code: u32, origin: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_trap(ctx, code, origin) }
}

pub fn scalar(ctx: Ctx, dst: u32, class: u32, bits: u64) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_scalar(ctx, dst, class, bits) }
}

pub fn constant(ctx: Ctx, dst: u32, constant: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_constant(ctx, dst, constant) }
}

pub fn copy(ctx: Ctx, dst: u32, src: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_copy(ctx, dst, src) }
}

pub fn move_slot(ctx: Ctx, dst: u32, src: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_move(ctx, dst, src) }
}

pub fn drop_slot(ctx: Ctx, slot: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_drop(ctx, slot) }
}

pub fn op(ctx: Ctx, dst: u32, op: u32, left: u32, right: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_op(ctx, dst, op, left, right) }
}

pub fn intrinsic(ctx: Ctx, row: u32, operands: &[u32], dst: u32) -> u32 {
    intrinsic_at(ctx, row, operands, dst, 0)
}

/// `nexus_intrinsic` at the origin ordinal `origin`.
pub fn intrinsic_at(
    ctx: Ctx,
    row: u32,
    operands: &[u32],
    dst: u32,
    origin: u32,
) -> u32 {
    // SAFETY: `ctx` is the running step's handle; `operands` outlives the call.
    unsafe {
        bridge::nexus_intrinsic(ctx, row, ptr(operands), count(operands), dst, origin)
    }
}

/// `nexus_intrinsic` with the operand pointer and the count given apart, for
/// the calls no operand list makes: a null pointer with a count, and a count
/// that is not the list's length. `operands` is null or addresses at least
/// `count` slot indices.
pub fn intrinsic_raw(
    ctx: Ctx,
    row: u32,
    operands: Option<&[u32]>,
    count: u32,
    dst: u32,
) -> u32 {
    let pointer = match operands {
        Some(list) => {
            assert!(usize::try_from(count).is_ok_and(|count| count <= list.len()));
            list.as_ptr()
        }
        None => std::ptr::null(),
    };
    // SAFETY: `ctx` is the running step's handle. The pointer addresses
    // `count` readable `u32` that outlive the call, or is null, and the
    // routine refuses a null pointer before it reads through it.
    unsafe { bridge::nexus_intrinsic(ctx, row, pointer, count, dst, 0) }
}

pub fn build(ctx: Ctx, dst: u32, kind: u32, variant: u32, cells: &[u32]) -> u32 {
    // SAFETY: `ctx` is the running step's handle; `cells` outlives the call.
    unsafe { bridge::nexus_build(ctx, dst, kind, variant, ptr(cells), count(cells)) }
}

pub fn cell(ctx: Ctx, dst: u32, object: u32, index: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_cell(ctx, dst, object, index) }
}

pub fn variant(ctx: Ctx, dst: u32, object: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_variant(ctx, dst, object) }
}

pub fn function(ctx: Ctx, dst: u32, function: u32, captures: &[u32]) -> u32 {
    // SAFETY: `ctx` is the running step's handle; `captures` outlives the call.
    unsafe {
        bridge::nexus_function(ctx, dst, function, ptr(captures), count(captures))
    }
}

pub fn plan(ctx: Ctx, dst: u32, function: u32, captures: &[u32]) -> u32 {
    // SAFETY: `ctx` is the running step's handle; `captures` outlives the call.
    unsafe { bridge::nexus_plan(ctx, dst, function, ptr(captures), count(captures)) }
}

pub fn type_descriptor(ctx: Ctx, dst: u32, index: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_type(ctx, dst, index) }
}

pub fn instantiate(ctx: Ctx, dst: u32, index: u32, args: &[u32]) -> u32 {
    // SAFETY: `ctx` is the running step's handle; `args` outlives the call.
    unsafe { bridge::nexus_instantiate(ctx, dst, index, ptr(args), count(args)) }
}

/// `nexus_plan` with a null capture pointer beside `count`.
pub fn plan_of_null(ctx: Ctx, dst: u32, function: u32, count: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle. The routine refuses a null
    // pointer with a count before it reads through it.
    unsafe { bridge::nexus_plan(ctx, dst, function, std::ptr::null(), count) }
}

pub fn await_plan(ctx: Ctx, plan: u32, origin: u32, dst: u32, resume: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_await(ctx, plan, origin, dst, resume) }
}

pub fn tail_await(ctx: Ctx, plan: u32, origin: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_tail_await(ctx, plan, origin) }
}

pub fn branch(ctx: Ctx, cond: u32, then_block: u32, else_block: u32) -> u64 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_branch(ctx, cond, then_block, else_block) }
}

pub fn switch(ctx: Ctx, value: u32, targets: &[u32], default: u32) -> u64 {
    // SAFETY: `ctx` is the running step's handle; `targets` outlives the call.
    unsafe { bridge::nexus_switch(ctx, value, ptr(targets), count(targets), default) }
}

pub fn select(
    ctx: Ctx,
    dst: u32,
    interface: u32,
    part: (u32, u32),
    receiver: u32,
    args: &[u32],
) -> u32 {
    let (part, index) = part;
    let (args, count) = (ptr(args), count(args));
    // SAFETY: `ctx` is the running step's handle; `args` outlives the call.
    unsafe {
        bridge::nexus_select(ctx, dst, interface, part, index, receiver, args, count)
    }
}

pub fn sealed(ctx: Ctx, dst: u32, object: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_sealed(ctx, dst, object) }
}

pub fn reduce(ctx: Ctx) -> u32 {
    // SAFETY: `ctx` is the running step's handle.
    unsafe { bridge::nexus_reduce(ctx) }
}

#[cfg(feature = "harness")]
pub fn world(ctx: Ctx, row: u32, args: &[u32], dst: u32, resume: u32) -> u32 {
    // SAFETY: `ctx` is the running step's handle; `args` outlives the call.
    unsafe { bridge::nexus_world(ctx, row, ptr(args), count(args), dst, resume) }
}

/// The `system` profile has no `nexus_world`; the call answers as a refused one.
#[cfg(not(feature = "harness"))]
pub fn world(_: Ctx, _: u32, _: &[u32], _: u32, _: u32) -> u32 {
    bridge::STATUS_TRAP
}

/// `Ok` for `STATUS_CONTINUE`, and the status otherwise, so a step can use `?`.
pub fn ok(status: u32) -> Result<(), u32> {
    if status == bridge::STATUS_CONTINUE {
        Ok(())
    } else {
        Err(status)
    }
}

/// The block a selector routine answered, or the status that ends the step.
pub fn block(packed: u64) -> Result<u32, u32> {
    ok(u32::try_from(packed >> 32).unwrap_or(u32::MAX))?;
    Ok(u32::try_from(packed & 0xFFFF_FFFF).unwrap_or(u32::MAX))
}

/// The status a step answers for the result of its body.
pub fn status(result: Result<u32, u32>) -> u32 {
    result.unwrap_or_else(|status| status)
}

/// The arguments of one `nexus_host`, each given apart: an operand list and its
/// count, and the address of the reply shape.
#[derive(Clone, Copy, Debug)]
pub struct HostCall {
    pub op: u32,
    pub grant: u32,
    /// The operand list; `None` is a null pointer.
    pub args: Option<&'static [u32]>,
    pub count: u32,
    /// Null, unaligned, or the address of a static datum of at least one word
    /// that states a length it has or a length no operation has.
    pub shape: *const u32,
    pub dst: u32,
    pub resume: u32,
}

/// `nexus_host` with the arguments of `call` as they are.
pub fn host_raw(ctx: Ctx, call: HostCall) -> u32 {
    let args = call.args.map_or(std::ptr::null(), |list| {
        assert!(usize::try_from(call.count).is_ok_and(|count| count <= list.len()));
        list.as_ptr()
    });
    // SAFETY: `ctx` is the running step's handle. `args` addresses `count`
    // readable `u32` that outlive the call, or is null, which the routine
    // refuses before it reads through it. `shape` is as its field says: the
    // routine refuses a null and an unaligned one before it reads, and reads
    // past the first word only for a length the operation has.
    unsafe {
        bridge::nexus_host(
            ctx,
            call.op,
            call.grant,
            args,
            call.count,
            call.shape,
            call.dst,
            call.resume,
        )
    }
}

/// `nexus_host` over an operand list and a reply shape. `shape` is empty, for a
/// null pointer, or holds at least the 14 words of the longest shape there is.
pub fn host(
    ctx: Ctx,
    op: u32,
    grant: u32,
    args: &[u32],
    shape: &[u32],
    dst: u32,
    resume: u32,
) -> u32 {
    assert!(shape.is_empty() || shape.len() >= 14);
    // SAFETY: `ctx` is the running step's handle; `args` and `shape` outlive the
    // call. `FsError` has the most cases of the registry's error types, 11, so
    // no shape the routine reads is longer than `shape`.
    unsafe {
        bridge::nexus_host(
            ctx,
            op,
            grant,
            ptr(args),
            count(args),
            ptr(shape),
            dst,
            resume,
        )
    }
}
