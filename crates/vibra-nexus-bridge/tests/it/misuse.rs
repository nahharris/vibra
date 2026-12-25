//! Misuse robustness. The verifier normally prevents these calls, but the
//! bridge must be memory-safe when it is wrong, because that is what makes the
//! `unsafe` audit local.
//!
//! The pointers these calls pass are null or address a live array of sixteen
//! `u32`, as the routines' precondition requires; everything else (slot
//! indices, counts, blocks, functions, kinds, origins) is random, within and
//! beyond what the running frame holds.

use std::cell::Cell as Counter;

use vibra_nexus::entry::Run;
use vibra_nexus::{Cell, Code, Context, Outcome, Step, Trap, UNBOUNDED};
use vibra_nexus_bridge::{
    CLASS_I32, CONSTANT_ATOM, CONSTANT_BYTES, CONSTANT_STR, Generated, HOST_OPERATIONS,
    KIND_INTERFACE, KIND_LIST, KIND_RECORD, KIND_TUPLE, KIND_VARIANT, KIND_WRAPPER,
    MAX_SWITCH_TARGETS, ROUTINES, STATUS_CONTINUE, STATUS_FAILED, STATUS_TRAP,
    TRAP_INVALID_CHECKED_PROGRAM, TRAP_INVALID_HOST_VALUE, admit, int_op_code,
    trap_number, trap_of_number,
};

use crate::fixture::{Fixture, LIMIT, Refusing, function, outcome, text};
use crate::sys::{self, Ctx};

/// A code that shows a test the context before each of its steps, with the
/// number of steps taken so far. `Run` owns a run from the entry's frame to
/// its ending, so this is how a test reads the context in between.
struct BeforeEachStep<'c, F: Fn(usize, &mut Context<'_>)> {
    code: &'c dyn Code,
    taken: Counter<usize>,
    before: F,
}

impl<'c, F: Fn(usize, &mut Context<'_>)> BeforeEachStep<'c, F> {
    const fn new(code: &'c dyn Code, before: F) -> Self {
        Self {
            code,
            taken: Counter::new(0),
            before,
        }
    }
}

impl<F: Fn(usize, &mut Context<'_>)> Code for BeforeEachStep<'_, F> {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        let taken = self.taken.get();
        self.taken.set(taken + 1);
        (self.before)(taken, ctx);
        self.code.step(ctx)
    }
}

thread_local! {
    static STATE: Counter<u64> = const { Counter::new(0x9E37_79B9_7F4A_7C15) };
    static CALLS: Counter<u64> = const { Counter::new(0) };
    static STEPS: Counter<u64> = const { Counter::new(0) };
    static BAD: Counter<u64> = const { Counter::new(0) };
    /// The arms of `fuzz_step` that ran, one bit each.
    static ARMS: Counter<u32> = const { Counter::new(0) };
}

/// xorshift64*, deterministic.
fn next() -> u64 {
    STATE.with(|state| {
        let mut x = state.get();
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        state.set(x);
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    })
}

/// A random number below `bound`.
fn below(bound: u32) -> u32 {
    u32::try_from(next() % u64::from(bound)).unwrap()
}

/// Mostly in range of a frame of eight slots, sometimes far beyond.
fn slot() -> u32 {
    match below(10) {
        0 => below(u32::MAX),
        1 | 2 => 8 + below(8),
        _ => below(8),
    }
}

/// A code of `nexus_op`: mostly an operation of the bridge, sometimes an
/// integer operation at a random type (a missing one included) and sometimes
/// any code at all.
fn op_code() -> u32 {
    match below(4) {
        0 => below(6),
        1 | 2 => int_op_code(4 + below(10), below(10)),
        _ => below(u32::MAX),
    }
}

fn block() -> u32 {
    if below(4) == 0 {
        below(u32::MAX)
    } else {
        below(6)
    }
}

/// Records one routine's answer: a status of the closed set.
fn note(status: u32) {
    CALLS.with(|calls| calls.set(calls.get() + 1));
    if status > STATUS_FAILED {
        BAD.with(|bad| bad.set(bad.get() + 1));
    }
}

fn note_packed(packed: u64) {
    note(u32::try_from(packed >> 32).unwrap_or(u32::MAX));
}

extern "C" fn fuzz_step(ctx: Ctx, _resume: u32) -> u32 {
    STEPS.with(|steps| steps.set(steps.get() + 1));
    let operands: [u32; 16] = std::array::from_fn(|_| slot());
    let list = |count: u32| -> &[u32] {
        if below(8) == 0 {
            &[]
        } else {
            &operands[..usize::try_from(count.min(16)).unwrap()]
        }
    };
    for _ in 0..8 {
        let count = below(12);
        let arm = below(31);
        ARMS.with(|arms| arms.set(arms.get() | 1 << arm));
        match arm {
            0 => note(sys::call(ctx, below(6), list(count), slot(), block())),
            1 => note(sys::call_value(ctx, slot(), list(count), slot(), block())),
            2 => note(sys::tail_call(ctx, below(6), list(count))),
            3 => note(sys::tail_call_value(ctx, slot(), list(count))),
            4 => note(sys::ret(ctx, slot())),
            5 => note(sys::global(ctx, below(3), slot(), block())),
            6 => note(sys::trap(ctx, below(8), below(4))),
            7 => note(sys::scalar(ctx, slot(), below(6), next())),
            8 => note(sys::constant(ctx, slot(), below(5))),
            9 => note(sys::copy(ctx, slot(), slot())),
            10 => note(sys::move_slot(ctx, slot(), slot())),
            11 => note(sys::drop_slot(ctx, slot())),
            12 => note(sys::op(ctx, slot(), op_code(), slot(), slot())),
            13 => note(sys::build(ctx, slot(), below(8), below(4), list(count))),
            14 => note(sys::cell(ctx, slot(), slot(), below(5))),
            15 => note(sys::variant(ctx, slot(), slot())),
            16 => note(sys::function(ctx, slot(), below(6), list(count))),
            17 => note_packed(sys::branch(ctx, slot(), block(), block())),
            18 => note_packed(sys::switch(ctx, slot(), list(count), block())),
            19 => note(sys::intrinsic(ctx, below(4), list(count), slot())),
            20 => note(sys::plan(ctx, slot(), below(7), list(count))),
            21 => note(sys::await_plan(ctx, slot(), below(4), slot(), block())),
            22 => note(sys::tail_await(ctx, slot(), below(4))),
            23 => note(fuzz_host(ctx, list(count), &operands)),
            24 => note(sys::type_descriptor(ctx, slot(), below(6))),
            25 => note(sys::instantiate(ctx, slot(), below(6), list(count))),
            26 => note(sys::select(
                ctx,
                slot(),
                below(3),
                (below(3), below(3)),
                slot(),
                list(count),
            )),
            27 => note(sys::sealed(ctx, slot(), slot())),
            28 => note(sys::reduce(ctx)),
            29 => note(sys::world(ctx, below(9), list(count), slot(), block())),
            _ => note(sys::ret(std::ptr::null_mut(), 0)),
        }
    }
    match below(12) {
        0 => 1,
        1 => 2,
        2 => 3,
        3 => 4,
        4 => below(u32::MAX),
        _ => 0,
    }
}

extern "C" fn quiet_step(_ctx: Ctx, _resume: u32) -> u32 {
    STATUS_TRAP
}

/// The list of a program that may ask for any operation the bridge performs.
fn every_operation() -> Vec<&'static str> {
    HOST_OPERATIONS.iter().map(|op| op.symbol()).collect()
}

fn program() -> Fixture {
    let mut fixture = Fixture::new(vec![
        function(fuzz_step, 8, 0, false),
        function(fuzz_step, 4, 1, false),
        function(fuzz_step, 6, 2, true),
        function(fuzz_step, 3, 0, false),
        function(quiet_step, 2, 0, false),
        function(fuzz_step, 8, 0, true),
    ])
    .symbols(&every_operation());
    fixture.globals = vec![3, 4];
    fixture.constants = vec![
        text(CONSTANT_STR, "text"),
        text(CONSTANT_BYTES, "bytes"),
        text(CONSTANT_ATOM, "atom"),
    ];
    (fixture.types, fixture.type_components) = descriptor_table();
    fixture.origins(&[
        crate::fixture::origin("a.vib", 0, 1),
        crate::fixture::origin("a.vib", 1, 2),
    ])
}

/// The table of `I32` (0), `List(I32)` (1), the first type parameter (2) and
/// a list of it (3): two closed nodes and two open ones.
fn descriptor_table() -> (Vec<vibra_nexus_bridge::VibraType>, Vec<u32>) {
    use vibra_nexus::types::form;
    (
        vec![
            crate::fixture::node(form::I32, 0, 0, 0),
            crate::fixture::node(form::LIST, 0, 0, 1),
            crate::fixture::node(form::PARAM, 0, 1, 0),
            crate::fixture::node(form::LIST, 0, 1, 1),
        ],
        vec![0, 2],
    )
}

thread_local! {
    /// What the next `descriptor_step` does.
    static DESCRIPTOR_CASE: Counter<u32> = const { Counter::new(0) };
    /// What the routine under test answered the last `descriptor_step`.
    static DESCRIPTOR_STATUS: Counter<u32> = const { Counter::new(u32::MAX) };
}

/// The class code of a descriptor, which is no class of `nexus_scalar`.
const CLASS_TYPE: u32 = 5;

/// One use of a descriptor, selected by `DESCRIPTOR_CASE`, then an `ExitCode`.
extern "C" fn descriptor_step(ctx: Ctx, _resume: u32) -> u32 {
    let tried = |status: u32| {
        DESCRIPTOR_STATUS.with(|cell| cell.set(status));
        sys::ok(status)
    };
    sys::status((|| {
        match DESCRIPTOR_CASE.with(Counter::get) {
            // A descriptor of a closed node, which every transfer takes.
            0 => {
                sys::ok(sys::type_descriptor(ctx, 4, 0))?;
                tried(sys::type_descriptor(ctx, 5, 1))?;
                sys::ok(sys::copy(ctx, 6, 5))?;
                sys::ok(sys::move_slot(ctx, 7, 6))?;
                sys::ok(sys::build(ctx, 6, KIND_TUPLE, 0, &[4, 5, 7]))?;
                sys::ok(sys::cell(ctx, 4, 6, 2))?;
                sys::ok(sys::drop_slot(ctx, 4))?;
                sys::ok(sys::drop_slot(ctx, 6))?;
                // An interface value takes a value and a descriptor.
                sys::ok(sys::scalar(ctx, 4, CLASS_I32, 200))?;
                sys::ok(sys::type_descriptor(ctx, 5, 1))?;
                sys::ok(sys::build(ctx, 6, KIND_INTERFACE, 0, &[4, 5]))?;
                sys::ok(sys::cell(ctx, 4, 6, 1))?;
                sys::ok(sys::drop_slot(ctx, 4))?;
                sys::ok(sys::drop_slot(ctx, 6))?;
            }
            // A scalar of the class of a descriptor.
            1 => tried(sys::scalar(ctx, 4, CLASS_TYPE, 1))?,
            // A node past the table, by one and by far.
            2 => tried(sys::type_descriptor(ctx, 4, 4))?,
            3 => tried(sys::type_descriptor(ctx, 4, u32::MAX))?,
            // An open node: the parameter, and a list of it.
            4 => tried(sys::type_descriptor(ctx, 4, 2))?,
            5 => tried(sys::type_descriptor(ctx, 4, 3))?,
            // A destination outside the frame.
            6 => tried(sys::type_descriptor(ctx, 99, 1))?,
            // An interface value with a scalar where its descriptor goes.
            7 => {
                sys::ok(sys::scalar(ctx, 4, CLASS_I32, 200))?;
                sys::ok(sys::scalar(ctx, 5, CLASS_I32, 1))?;
                tried(sys::build(ctx, 6, KIND_INTERFACE, 0, &[4, 5]))?;
            }
            // An interface value of the descriptor alone, and of three cells.
            8 => {
                sys::ok(sys::type_descriptor(ctx, 5, 1))?;
                tried(sys::build(ctx, 6, KIND_INTERFACE, 0, &[5]))?;
            }
            _ => {
                sys::ok(sys::scalar(ctx, 4, CLASS_I32, 200))?;
                sys::ok(sys::type_descriptor(ctx, 5, 1))?;
                sys::ok(sys::type_descriptor(ctx, 7, 1))?;
                tried(sys::build(ctx, 6, KIND_INTERFACE, 0, &[4, 5, 7]))?;
            }
        }
        sys::ok(sys::scalar(ctx, 0, CLASS_I32, 0))?;
        sys::ok(sys::build(ctx, 0, KIND_WRAPPER, 0, &[0]))?;
        Ok(sys::ret(ctx, 0))
    })())
}

/// `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Descriptor values": only
/// `nexus_type` writes the class of a descriptor, of a closed node the table
/// holds. `nexus_scalar` with the code of that class, and `nexus_type` past
/// the table or over an open node, record the defect trap and write nothing.
/// "Interface values": `nexus_build` makes an interface value of a value and
/// a descriptor, and a forged pairing is the defect trap.
#[test]
fn a_descriptor_is_written_by_nexus_type_alone_and_of_a_closed_node() {
    let run = |case: u32| {
        DESCRIPTOR_CASE.with(|cell| cell.set(case));
        DESCRIPTOR_STATUS.with(|cell| cell.set(u32::MAX));
        let mut fixture = Fixture::new(vec![function(descriptor_step, 8, 0, false)]);
        (fixture.types, fixture.type_components) = descriptor_table();
        let ran = crate::fixture::run_bridge(&fixture, LIMIT, UNBOUNDED);
        (ran, DESCRIPTOR_STATUS.with(Counter::get))
    };
    let (ran, status) = run(0);
    assert_eq!(status, STATUS_CONTINUE);
    assert_eq!(ran.outcome, Outcome::Completed);
    assert_eq!(ran.live, 0, "a descriptor holds nothing a release follows");
    for case in 1..10 {
        let (ran, status) = run(case);
        assert_eq!(status, STATUS_TRAP, "case {case}");
        assert_eq!(ran.outcome, DEFECT, "case {case}");
        assert_eq!(ran.requests, 0, "case {case}");
    }
    assert_eq!(
        sys::type_descriptor(std::ptr::null_mut(), 0, 0),
        STATUS_TRAP
    );
}

thread_local! {
    /// What the next `instantiate_step` does.
    static INSTANTIATE_CASE: Counter<u32> = const { Counter::new(0) };
    /// What `nexus_instantiate` answered the last `instantiate_step`.
    static INSTANTIATE_STATUS: Counter<u32> = const { Counter::new(u32::MAX) };
}

/// One instantiation over `descriptor_table`, selected by
/// `INSTANTIATE_CASE`, then the return of a descriptor.
extern "C" fn instantiate_step(ctx: Ctx, _resume: u32) -> u32 {
    let tried = |status: u32| {
        INSTANTIATE_STATUS.with(|cell| cell.set(status));
        sys::ok(status)
    };
    sys::status((|| {
        sys::ok(sys::type_descriptor(ctx, 4, 0))?;
        sys::ok(sys::type_descriptor(ctx, 5, 1))?;
        sys::ok(sys::scalar(ctx, 7, CLASS_I32, 0))?;
        match INSTANTIATE_CASE.with(Counter::get) {
            // The list of `I32`, which the program holds: nothing new.
            0 => tried(sys::instantiate(ctx, 6, 3, &[4]))?,
            // The list of the list of `I32`: one node, interned once.
            1 => {
                sys::ok(sys::instantiate(ctx, 6, 3, &[5]))?;
                sys::ok(sys::drop_slot(ctx, 6))?;
                tried(sys::instantiate(ctx, 6, 3, &[5]))?;
            }
            // A closed node takes no operand and is itself.
            2 => tried(sys::instantiate(ctx, 6, 1, &[]))?,
            // A node past the table.
            3 => tried(sys::instantiate(ctx, 6, 4, &[4]))?,
            // No operand, and two, for a node of one parameter.
            4 => tried(sys::instantiate(ctx, 6, 3, &[]))?,
            5 => tried(sys::instantiate(ctx, 6, 3, &[4, 5]))?,
            // An operand for a closed node.
            6 => tried(sys::instantiate(ctx, 6, 1, &[4]))?,
            // A value, and an empty slot, in a descriptor's place.
            7 => tried(sys::instantiate(ctx, 6, 3, &[7]))?,
            8 => tried(sys::instantiate(ctx, 6, 3, &[3]))?,
            // An operand and a destination outside the frame.
            9 => tried(sys::instantiate(ctx, 6, 3, &[99]))?,
            _ => tried(sys::instantiate(ctx, 99, 3, &[4]))?,
        }
        Ok(sys::ret(ctx, 6))
    })())
}

/// `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Generic activations":
/// `nexus_instantiate` answers the node the table holds, or interns one and
/// charges it once; what no verified program does records the defect trap,
/// and a limit one byte short of the node is the host event.
#[test]
fn an_instantiation_is_a_held_node_a_charged_node_a_defect_or_the_host_event() {
    let run = |case: u32, limit: u64| {
        INSTANTIATE_CASE.with(|cell| cell.set(case));
        INSTANTIATE_STATUS.with(|cell| cell.set(u32::MAX));
        let mut fixture = Fixture::new(vec![function(instantiate_step, 8, 0, false)]);
        (fixture.types, fixture.type_components) = descriptor_table();
        let ran = crate::fixture::run_bridge(&fixture, limit, UNBOUNDED);
        (ran, INSTANTIATE_STATUS.with(Counter::get))
    };
    let node = vibra_nexus::types::interned_bytes(1);
    for (case, charged) in [(0, 0), (1, node), (2, 0)] {
        let (ran, status) = run(case, LIMIT);
        assert_eq!(status, STATUS_CONTINUE, "case {case}");
        assert_eq!(ran.outcome, Outcome::Completed, "case {case}");
        assert_eq!(ran.stats.type_bytes, charged, "case {case}");
        assert_eq!(ran.live, charged, "an interned node is never freed");
    }
    for case in 3..11 {
        let (ran, status) = run(case, LIMIT);
        assert_eq!(status, STATUS_TRAP, "case {case}");
        assert_eq!(ran.outcome, DEFECT, "case {case}");
        assert_eq!(ran.stats.type_bytes, 0, "case {case}");
    }
    // The most the run holds is its frame and the node: one byte less is
    // the host event, at the instantiation.
    let (whole, _) = run(1, LIMIT);
    let (ran, status) = run(1, whole.peak);
    assert_eq!((status, ran.outcome), (STATUS_CONTINUE, Outcome::Completed));
    let (ran, status) = run(1, whole.peak - 1);
    assert_eq!(status, u32::MAX, "the second instantiation is not reached");
    assert_eq!(ran.outcome, Outcome::MemoryExhausted);
    assert_eq!(
        sys::instantiate(std::ptr::null_mut(), 0, 0, &[]),
        STATUS_TRAP
    );
}

#[test]
fn random_misuse_never_panics_and_leaves_the_context_consistent() {
    let fixture = program();
    let descriptor = fixture.descriptor();
    // SAFETY: the fixture owns every table the descriptor addresses.
    let admitted = unsafe { admit(&descriptor) }.expect("an admissible program");
    let code = Generated::new(admitted);
    // The admitted image owns its tables. Its static callbacks remain callable.
    drop(fixture);
    let mut trials = 0_u64;
    let mut requests = 0_u64;
    let mut outcomes = std::collections::BTreeSet::new();
    while STEPS.with(Counter::get) < 20_000 && trials < 200_000 {
        trials += 1;
        let mut host = Refusing::default();
        let limit = 16 * 1024 + u64::from(below(64 * 1024));
        let mut ctx = Context::new(limit, code.globals(), &mut host);
        let entered = code.entry(UNBOUNDED, limit).enter_in(&mut ctx, &[]);
        let outcome = outcome(&entered, &ctx);
        outcomes.insert(format!("{outcome:?}").split('(').next().unwrap().to_owned());
        assert!(ctx.live_size() <= ctx.peak_size());
        assert!(ctx.peak_size() <= limit, "the limit holds");
        // Dropping the context frees its memory; nothing escaped it.
        drop(ctx);
        requests += u64::from(host.requests);
    }
    assert_eq!(requests, 0, "no routine made a request of the host");
    assert!(
        STEPS.with(Counter::get) >= 20_000,
        "at least 10,000 steps ran"
    );
    assert!(
        CALLS.with(Counter::get) >= 100_000,
        "every step made routine calls, each of which answered"
    );
    assert_eq!(BAD.with(Counter::get), 0, "every answer was a status");
    // One arm for each routine, and one for the null handle.
    assert_eq!(
        ARMS.with(Counter::get).count_ones() as usize,
        ROUTINES.len() + 1
    );
    assert!(
        outcomes.len() >= 2,
        "the fuzz reached several outcomes: {outcomes:?}"
    );
}

#[test]
fn a_null_handle_is_a_trap_status_and_a_known_pattern_is_a_defect() {
    assert_eq!(sys::ret(std::ptr::null_mut(), 0), STATUS_TRAP);
    assert_eq!(sys::scalar(std::ptr::null_mut(), 0, 0, 0), STATUS_TRAP);
    assert_eq!(sys::plan(std::ptr::null_mut(), 0, 0, &[]), STATUS_TRAP);
    assert_eq!(
        sys::await_plan(std::ptr::null_mut(), 0, 0, 1, 0),
        STATUS_TRAP
    );
    assert_eq!(sys::tail_await(std::ptr::null_mut(), 0, 0), STATUS_TRAP);
    assert_eq!(sys::host_raw(std::ptr::null_mut(), READ), STATUS_TRAP);
}

thread_local! {
    static WHICH: Counter<u32> = const { Counter::new(0) };
}

/// A step that names a block past the function's two, through the routine
/// `WHICH` selects.
extern "C" fn out_of_range_step(ctx: Ctx, _resume: u32) -> u32 {
    crate::fixture::counted();
    let named = || -> Result<u32, u32> {
        match WHICH.with(Counter::get) {
            0 => Ok(sys::call(ctx, 3, &[], 0, 2)),
            1 => {
                sys::ok(sys::function(ctx, 1, 1, &[]))?;
                Ok(sys::call_value(ctx, 1, &[], 0, u32::MAX))
            }
            2 => Ok(sys::global(ctx, 0, 1, 7)),
            3 => {
                sys::ok(sys::scalar(ctx, 0, vibra_nexus_bridge::CLASS_I64, 0))?;
                sys::block(sys::branch(ctx, 0, 1, 2))?;
                Ok(0)
            }
            _ => {
                sys::ok(sys::scalar(ctx, 0, vibra_nexus_bridge::CLASS_I64, 1))?;
                sys::block(sys::switch(ctx, 0, &[0, 9], 0))?;
                Ok(0)
            }
        }
    };
    sys::status(named())
}

extern "C" fn callee_step(_ctx: Ctx, _resume: u32) -> u32 {
    crate::fixture::counted();
    STATUS_TRAP
}

#[test]
fn a_block_past_the_running_functions_blocks_is_a_toolchain_defect() {
    for which in 0..5 {
        WHICH.with(|cell| cell.set(which));
        let mut fixture = Fixture::new(vec![
            function(out_of_range_step, 8, 0, false),
            function(callee_step, 2, 0, true),
            function(callee_step, 2, 0, false),
            function(callee_step, 2, 0, false),
        ]);
        fixture.functions[0].blocks = 2;
        fixture.globals = vec![2];
        let ran = crate::fixture::run_bridge(&fixture, LIMIT, UNBOUNDED);
        assert_eq!(ran.outcome, DEFECT, "routine {which}");
        assert_eq!(ran.requests, 0, "routine {which}");
    }
}

thread_local! {
    /// The block the last step of `continued_step` was given.
    static CONTINUED: Counter<Option<u32>> = const { Counter::new(None) };
}

/// An entry that notes the block it is continued at, and returns an
/// `ExitCode`.
extern "C" fn continued_step(ctx: Ctx, resume: u32) -> u32 {
    CONTINUED.with(|cell| cell.set(Some(resume)));
    sys::status((|| {
        sys::ok(sys::drop_slot(ctx, 1))?;
        sys::ok(sys::scalar(ctx, 0, CLASS_I32, 0))?;
        sys::ok(sys::build(ctx, 0, KIND_WRAPPER, 0, &[0]))?;
        Ok(sys::ret(ctx, 0))
    })())
}

/// "The dispatcher checks the `resume` it reads from the context": a frame that
/// continues at a block its function has not is a defect of the toolchain, and
/// no step function is called with that block. The frame gets its block from a
/// call and a return made on the context itself, because every routine checks
/// the block it is given.
#[test]
fn the_dispatcher_calls_no_step_at_a_block_its_function_lacks() {
    const BLOCKS: u32 = 2;
    for resume in [0, 1, 2, 3, u32::MAX] {
        CONTINUED.with(|cell| cell.set(None));
        let mut fixture = Fixture::new(vec![function(continued_step, 2, 0, false)]);
        fixture.functions[0].blocks = BLOCKS;
        // SAFETY: the fixture owns every table the descriptor addresses.
        let admitted =
            unsafe { admit(&fixture.descriptor()) }.expect("an admissible program");
        let code = Generated::new(admitted);
        let continued = BeforeEachStep::new(&code, |taken, ctx: &mut Context<'_>| {
            if taken == 0 {
                ctx.call(0, 2, &[], 1, resume).expect("a call");
                ctx.scalar(0, vibra_ir::arena::class::I32, 0)
                    .expect("a scalar");
                assert_eq!(ctx.ret(0), Ok(false), "the entry's frame is left");
                assert_eq!(ctx.resume(), Ok(resume));
            }
        });
        let run = Run {
            code: &continued,
            ..code.entry(UNBOUNDED, LIMIT)
        };
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
        let entered = run.enter_in(&mut ctx, &[]);
        let outcome = outcome(&entered, &ctx);
        let stepped = CONTINUED.with(Counter::get);
        if resume < BLOCKS {
            assert_eq!((outcome, stepped), (Outcome::Completed, Some(resume)));
        } else {
            assert_eq!((outcome, stepped), (DEFECT, None), "block {resume}");
        }
    }
}

thread_local! {
    /// The targets `switching_step` names.
    static TARGETS: Counter<u32> = const { Counter::new(0) };
}

/// An entry of two slots whose switch names `TARGETS` targets and selects the
/// last of them, block 1.
extern "C" fn switching_step(ctx: Ctx, _resume: u32) -> u32 {
    sys::status((|| {
        let count = TARGETS.with(Counter::get);
        let mut targets = vec![0; usize::try_from(count).unwrap()];
        *targets.last_mut().unwrap() = 1;
        sys::ok(sys::scalar(ctx, 0, CLASS_I32, u64::from(count - 1)))?;
        assert_eq!(sys::block(sys::switch(ctx, 0, &targets, 0))?, 1);
        sys::ok(sys::drop_slot(ctx, 0))?;
        sys::ok(sys::scalar(ctx, 0, CLASS_I32, 0))?;
        sys::ok(sys::build(ctx, 0, KIND_WRAPPER, 0, &[0]))?;
        Ok(sys::ret(ctx, 0))
    })())
}

/// The targets of a switch are blocks, so their count is bounded by
/// `MAX_SWITCH_TARGETS` and not by the frame, which here has two slots.
#[test]
fn the_targets_of_a_switch_have_a_bound_of_their_own() {
    for (count, ending) in [
        (3, Outcome::Completed),
        (MAX_SWITCH_TARGETS, Outcome::Completed),
        (MAX_SWITCH_TARGETS + 1, DEFECT),
    ] {
        TARGETS.with(|cell| cell.set(count));
        let mut fixture = Fixture::new(vec![function(switching_step, 2, 0, false)]);
        fixture.functions[0].blocks = 2;
        let ran = crate::fixture::run_bridge(&fixture, LIMIT, UNBOUNDED);
        assert_eq!(ran.outcome, ending, "{count} targets");
    }
}

/// What a defect of the toolchain ends a run in: the trap of an invalid
/// checked program, with no origin.
const DEFECT: Outcome = Outcome::Trapped(Trap {
    trap: vibra_ir::Trap::InvalidCheckedProgram,
    origin: 0,
});

thread_local! {
    /// The `nexus_build` kind the next `build_step` names.
    static BUILD_KIND: Counter<u32> = const { Counter::new(0) };
    /// What `nexus_build` answered the last `build_step`.
    static BUILD_STATUS: Counter<u32> = const { Counter::new(u32::MAX) };
    /// The `nexus_trap` number the next `trap_step` passes.
    static TRAP_NUMBER: Counter<u32> = const { Counter::new(0) };
}

/// An entry that builds an object of the kind `BUILD_KIND` over one scalar
/// and returns it.
extern "C" fn build_step(ctx: Ctx, _resume: u32) -> u32 {
    crate::fixture::counted();
    sys::status((|| {
        sys::ok(sys::scalar(ctx, 0, CLASS_I32, 0))?;
        let built = sys::build(ctx, 1, BUILD_KIND.with(Counter::get), 0, &[0]);
        BUILD_STATUS.with(|cell| cell.set(built));
        sys::ok(built)?;
        Ok(sys::ret(ctx, 1))
    })())
}

/// Runs `build_step` with `kind`, and answers the outcome, the status
/// `nexus_build` gave, and how far the peak of live bytes rose above what the
/// entry frame alone holds.
fn built(kind: u32) -> (Outcome, u32, u64) {
    BUILD_KIND.with(|cell| cell.set(kind));
    BUILD_STATUS.with(|cell| cell.set(u32::MAX));
    let fixture = Fixture::new(vec![function(build_step, 2, 0, false)]);
    let descriptor = fixture.descriptor();
    // SAFETY: the fixture owns every table the descriptor addresses.
    let admitted = unsafe { admit(&descriptor) }.expect("an admissible program");
    let code = Generated::new(admitted);
    let mut host = Refusing::default();
    let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
    // What the context holds before the first step: the frame `Run` pushed.
    let frame = Counter::new(None);
    let measured = BeforeEachStep::new(&code, |taken, ctx: &mut Context<'_>| {
        if taken == 0 {
            frame.set(Some((ctx.peak_size(), ctx.live_size())));
        }
    });
    let run = Run {
        code: &measured,
        ..code.entry(UNBOUNDED, LIMIT)
    };
    let entered = run.enter_in(&mut ctx, &[]);
    let (frame, live) = frame.get().expect("a first step");
    assert_eq!(frame, live, "only the entry frame is held");
    let rise = ctx.peak_size() - frame;
    (
        outcome(&entered, &ctx),
        BUILD_STATUS.with(Counter::get),
        rise,
    )
}

/// A code that is no kind of `nexus_build` is refused before anything is
/// allocated, and so is an interface value of one cell: a program that names
/// either is defective.
#[test]
fn a_kind_no_build_has_is_refused() {
    // The code after the last kind.
    const UNKNOWN: u32 = 6;
    let kinds = [
        KIND_TUPLE,
        KIND_LIST,
        KIND_RECORD,
        KIND_VARIANT,
        KIND_WRAPPER,
    ];
    assert_eq!(kinds, [0, 1, 2, 3, 4]);
    // The measure sees an allocation: each kind that stays is built, and the
    // peak rises by the object's block.
    for kind in kinds {
        let (outcome, status, rise) = built(kind);
        assert_eq!(outcome, Outcome::Completed, "kind {kind}");
        assert_eq!(status, STATUS_CONTINUE, "kind {kind}");
        // A 24-byte header, the cell's class byte padded to a cell, and one
        // 8-byte cell: 40 bytes, in a 64-byte block.
        assert_eq!(rise, 64, "kind {kind}");
    }
    assert_eq!(KIND_INTERFACE, 5);
    for kind in [KIND_INTERFACE, UNKNOWN, u32::MAX] {
        let (outcome, status, rise) = built(kind);
        assert_eq!(outcome, DEFECT, "kind {kind}");
        assert_eq!(status, STATUS_TRAP, "kind {kind}");
        assert_eq!(rise, 0, "kind {kind}: nothing was allocated");
    }
}

/// An entry that passes `TRAP_NUMBER` to `nexus_trap` at origin 1.
extern "C" fn trap_step(ctx: Ctx, _resume: u32) -> u32 {
    crate::fixture::counted();
    sys::trap(ctx, TRAP_NUMBER.with(Counter::get), 1)
}

/// The number of a trap is defined once, in the bridge's wire constants: each
/// trap's number reads back as that trap, and every other number is the
/// defect.
#[test]
fn a_traps_number_has_one_definition() {
    assert_eq!(
        vibra_ir::Trap::ALL.map(trap_number),
        [TRAP_INVALID_CHECKED_PROGRAM, TRAP_INVALID_HOST_VALUE]
    );
    assert_ne!(TRAP_INVALID_CHECKED_PROGRAM, TRAP_INVALID_HOST_VALUE);
    for trap in vibra_ir::Trap::ALL {
        assert_eq!(trap_of_number(trap_number(trap)), Some(trap), "{trap:?}");
    }
    for number in 0..=8 {
        let named = vibra_ir::Trap::ALL
            .into_iter()
            .find(|trap| trap_number(*trap) == number);
        assert_eq!(trap_of_number(number), named, "number {number}");
        // Through the routine: the trap the number names at the origin the
        // step gave, or the defect, which has none.
        TRAP_NUMBER.with(|cell| cell.set(number));
        let fixture = Fixture::new(vec![function(trap_step, 1, 0, false)])
            .origins(&[crate::fixture::origin("a.vib", 0, 1)]);
        let ran = crate::fixture::run_bridge(&fixture, LIMIT, UNBOUNDED);
        let expected =
            named.map_or(DEFECT, |trap| Outcome::Trapped(Trap { trap, origin: 1 }));
        assert_eq!(ran.outcome, expected, "number {number}");
    }
    assert_eq!(trap_of_number(u32::MAX), None);
}

// -- the compiler rows ---------------------------------------------------------

/// One call of `nexus_intrinsic`: the row's number, the operand list (none is
/// a null pointer) and the count passed with it, and the destination.
#[derive(Clone, Copy, Debug)]
struct Probe {
    row: u32,
    operands: Option<&'static [u32]>,
    count: u32,
    dst: u32,
}

/// A probe over the whole of `operands`.
fn probe(row: u32, operands: &'static [u32], dst: u32) -> Probe {
    Probe {
        row,
        operands: Some(operands),
        count: u32::try_from(operands.len()).unwrap(),
        dst,
    }
}

thread_local! {
    /// The call the second step of `probe_step` makes.
    static PROBE: Counter<Probe> = const {
        Counter::new(Probe { row: 0, operands: None, count: 0, dst: 0 })
    };
    /// What `nexus_intrinsic` answered the last `probe_step`.
    static PROBE_STATUS: Counter<u32> = const { Counter::new(u32::MAX) };
}

/// The frame `probe_step` prepares.
const PROBE_SLOTS: u32 = 8;
/// Two equal bytes, and a third that differs.
const BYTE: u32 = 0;
const SAME_BYTE: u32 = 1;
const OTHER_BYTE: u32 = 3;
/// A `List(Str)` of one name.
const NAMES: u32 = 2;
/// A `str`.
const NAME: u32 = 4;
/// A slot that holds nothing, and a second.
const FREE: u32 = 5;
const ALSO_FREE: u32 = 6;
/// A 64-bit cell: the answer of the call between the two steps.
const WIDE: u32 = 7;

/// A step that fills its frame, calls a function so that a quota of one
/// yields with the frame filled, and then makes the call of `PROBE` and
/// returns what the row wrote.
extern "C" fn probe_step(ctx: Ctx, resume: u32) -> u32 {
    crate::fixture::counted();
    sys::status((|| {
        if resume == 0 {
            sys::ok(sys::scalar(ctx, BYTE, CLASS_I32, 7))?;
            sys::ok(sys::scalar(ctx, SAME_BYTE, CLASS_I32, 7))?;
            sys::ok(sys::scalar(ctx, OTHER_BYTE, CLASS_I32, 9))?;
            sys::ok(sys::constant(ctx, NAME, 0))?;
            sys::ok(sys::build(ctx, NAMES, KIND_LIST, 0, &[NAME]))?;
            sys::ok(sys::constant(ctx, NAME, 0))?;
            return Ok(sys::call(ctx, 1, &[], WIDE, 1));
        }
        let Probe {
            row,
            operands,
            count,
            dst,
        } = PROBE.with(Counter::get);
        let answered = sys::intrinsic_raw(ctx, row, operands, count, dst);
        PROBE_STATUS.with(|cell| cell.set(answered));
        sys::ok(answered)?;
        Ok(sys::ret(ctx, dst))
    })())
}

/// A callee that returns a 64-bit zero.
extern "C" fn wide_step(ctx: Ctx, _resume: u32) -> u32 {
    crate::fixture::counted();
    sys::status((|| {
        sys::ok(sys::scalar(ctx, 0, vibra_nexus_bridge::CLASS_I64, 0))?;
        Ok(sys::ret(ctx, 0))
    })())
}

/// What a context holds: its live bytes, its frames, every slot of the running
/// frame, and the text its two objects reach.
#[derive(Debug, PartialEq)]
struct Held {
    live: u64,
    depth: usize,
    slots: Vec<Cell>,
    names: Vec<String>,
    name: String,
}

fn held(ctx: &mut Context<'_>) -> Held {
    let slots = (0..PROBE_SLOTS)
        .map(|slot| ctx.slot(slot).expect("a slot of the frame"))
        .collect::<Vec<_>>();
    let reference = |slot: u32| {
        let index = usize::try_from(slot).unwrap();
        slots[index].as_ref().expect("a reference")
    };
    let (list, name) = (reference(NAMES), reference(NAME));
    let store = ctx.store();
    let names = (0..store.len(list).expect("a list"))
        .map(|index| {
            let element = store.cell(list, index).expect("an element");
            store
                .text(element.as_ref().expect("a reference"))
                .expect("a `str`")
        })
        .collect();
    Held {
        live: ctx.live_size(),
        depth: ctx.depth(),
        slots,
        names,
        name: ctx.store().text(name).expect("a `str`"),
    }
}

/// What one probe observed: the status the routine answered, how the run
/// ended and with what, and what the context held before the call and after
/// it.
struct Probed {
    status: u32,
    outcome: Outcome,
    result: Cell,
    before: Held,
    after: Option<Held>,
}

/// Runs `probe_step` with `probe`. The context is read at the yield before
/// the call and, when the call ended the run in a trap, again after it.
fn probed(probe: Probe) -> Probed {
    PROBE.with(|cell| cell.set(probe));
    PROBE_STATUS.with(|cell| cell.set(u32::MAX));
    let mut fixture = Fixture::new(vec![
        function(probe_step, PROBE_SLOTS, 0, false),
        function(wide_step, 1, 0, false),
    ]);
    fixture.constants = vec![text(CONSTANT_STR, "a")];
    let descriptor = fixture.descriptor();
    // SAFETY: the fixture owns every table the descriptor addresses.
    let admitted = unsafe { admit(&descriptor) }.expect("an admissible program");
    let code = Generated::new(admitted);
    let mut host = Refusing::default();
    let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
    // Two steps come before the call: the step that fills the frame, then
    // the callee's. The context is read before the third.
    let read = std::cell::RefCell::new(None);
    let reading = BeforeEachStep::new(&code, |taken, ctx: &mut Context<'_>| {
        if taken == 2 {
            assert_eq!(ctx.stats().yields, 2, "a quota of one yields after a step");
            read.replace(Some(held(ctx)));
        }
    });
    let run = Run {
        code: &reading,
        ..code.entry(1, LIMIT)
    };
    let entered = run.enter_in(&mut ctx, &[]);
    let before = read.take().expect("a third step");
    assert_eq!(
        before.slots[..4],
        [Cell::i32(7), Cell::i32(7), before.slots[2], Cell::i32(9)]
    );
    assert_eq!(before.slots[5..], [Cell::EMPTY, Cell::EMPTY, Cell::i64(0)]);
    assert_eq!(
        (before.names.as_slice(), before.name.as_str()),
        (&["a".to_owned()][..], "a")
    );
    let outcome = outcome(&entered, &ctx);
    let after = matches!(outcome, Outcome::Trapped(_)).then(|| held(&mut ctx));
    let result = ctx.result();
    drop(ctx);
    assert_eq!(host.requests, 0, "a compiler row asks nothing of the host");
    Probed {
        status: PROBE_STATUS.with(Counter::get),
        outcome,
        result,
        before,
        after,
    }
}

/// The number of a row the bridge runs.
fn row(symbol: &str) -> u32 {
    crate::fixture::row(symbol)
}

/// The positions of the routine with valid operands: each row answers into an
/// empty slot. `a` is a valid name by `docs/spec/03-effects.md`, "Filesystem
/// policies"; a `Bool` is a 32-bit cell of `1` for `true` and `0` for `false`.
#[test]
fn each_row_answers_over_valid_operands() {
    let (valid_names, u8_equal) = (row("fs.validNames"), row("u8.equal"));
    for (what, call, answer) in [
        ("a valid name", probe(valid_names, &[NAMES], FREE), 1),
        ("equal bytes", probe(u8_equal, &[BYTE, SAME_BYTE], FREE), 1),
        (
            "a byte and itself",
            probe(u8_equal, &[BYTE, BYTE], ALSO_FREE),
            1,
        ),
        (
            "unequal bytes",
            probe(u8_equal, &[BYTE, OTHER_BYTE], FREE),
            0,
        ),
    ] {
        let ran = probed(call);
        assert_eq!(ran.status, STATUS_CONTINUE, "{what}");
        assert_eq!(ran.outcome, Outcome::Completed, "{what}");
        assert_eq!(ran.result, Cell::i32(answer), "{what}");
    }
}

/// Every call the verifier and the generator rule out is the trap of a
/// toolchain defect, and the context holds after it what it held before: the
/// same live bytes, the same frames, the same cell in every slot, and the
/// same text behind each reference.
#[test]
fn a_misused_row_is_a_defect_that_leaves_the_store_unchanged() {
    let (valid_names, u8_equal) = (row("fs.validNames"), row("u8.equal"));
    let rows = u32::try_from(vibra_nexus_bridge::INTRINSICS.len()).unwrap();
    assert_eq!((valid_names, u8_equal, rows), (0, 1, 240));
    let null = |row: u32, count: u32| Probe {
        row,
        operands: None,
        count,
        dst: FREE,
    };
    let counted = |row: u32, operands: &'static [u32], count: u32| Probe {
        row,
        operands: Some(operands),
        count,
        dst: FREE,
    };
    let cases = [
        // A row the context lacks: the first number past the list, and the
        // last number there is, with the operands of each row.
        ("an unknown row", probe(rows, &[NAMES], FREE)),
        ("an unknown row", probe(rows, &[BYTE, SAME_BYTE], FREE)),
        ("the last row number", probe(u32::MAX, &[NAMES], FREE)),
        (
            "the last row number",
            probe(u32::MAX, &[BYTE, SAME_BYTE], FREE),
        ),
        // A null operand pointer, with the row's count.
        ("a null list of one", null(valid_names, 1)),
        ("a null list of two", null(u8_equal, 2)),
        // A count of zero, with a list and without one.
        ("no operand", counted(valid_names, &[NAMES], 0)),
        ("no operand", counted(u8_equal, &[BYTE, SAME_BYTE], 0)),
        ("no operand and no list", null(valid_names, 0)),
        ("no operand and no list", null(u8_equal, 0)),
        // One operand too many, and one too few.
        ("a second list", probe(valid_names, &[NAMES, NAMES], FREE)),
        (
            "a third byte",
            probe(u8_equal, &[BYTE, SAME_BYTE, OTHER_BYTE], FREE),
        ),
        ("one byte", probe(u8_equal, &[BYTE], FREE)),
        ("one byte of two", counted(u8_equal, &[BYTE, SAME_BYTE], 1)),
        // More operands than the frame has slots, in a list that long.
        (
            "a count past the frame",
            probe(valid_names, &[NAMES; 9], FREE),
        ),
        ("a count past the frame", probe(u8_equal, &[BYTE; 16], FREE)),
        // A full destination: a scalar, a reference, and the row's operand.
        // An empty slot holds the 32-bit zero, so every scalar here is another
        // cell than that one.
        (
            "a destination that holds a byte",
            probe(valid_names, &[NAMES], BYTE),
        ),
        (
            "a destination that holds a `str`",
            probe(valid_names, &[NAMES], NAME),
        ),
        (
            "a destination that is the operand",
            probe(valid_names, &[NAMES], NAMES),
        ),
        (
            "a destination that holds a byte",
            probe(u8_equal, &[BYTE, SAME_BYTE], OTHER_BYTE),
        ),
        (
            "a destination that holds a list",
            probe(u8_equal, &[BYTE, SAME_BYTE], NAMES),
        ),
        (
            "a destination that is the operand",
            probe(u8_equal, &[BYTE, SAME_BYTE], BYTE),
        ),
        (
            "a destination that holds 64 bits",
            probe(u8_equal, &[BYTE, SAME_BYTE], WIDE),
        ),
        // A slot outside the frame.
        (
            "a destination past the frame",
            probe(valid_names, &[NAMES], PROBE_SLOTS),
        ),
        (
            "a destination past the frame",
            probe(u8_equal, &[BYTE, SAME_BYTE], u32::MAX),
        ),
        (
            "an operand past the frame",
            probe(valid_names, &[PROBE_SLOTS], FREE),
        ),
        (
            "an operand past the frame",
            probe(u8_equal, &[BYTE, u32::MAX], FREE),
        ),
        // An operand that is no value of the row's parameter.
        ("a byte for the list", probe(valid_names, &[BYTE], FREE)),
        ("a `str` for the list", probe(valid_names, &[NAME], FREE)),
        (
            "an empty slot for the list",
            probe(valid_names, &[ALSO_FREE], FREE),
        ),
        ("a list for a byte", probe(u8_equal, &[BYTE, NAMES], FREE)),
        ("64 bits for a byte", probe(u8_equal, &[WIDE, BYTE], FREE)),
    ];
    for (what, call) in cases {
        let ran = probed(call);
        assert_eq!(ran.status, STATUS_TRAP, "{what}: {call:?}");
        assert_eq!(ran.outcome, DEFECT, "{what}: {call:?}");
        assert_eq!(ran.after.as_ref(), Some(&ran.before), "{what}: {call:?}");
        assert_eq!(ran.result, Cell::EMPTY, "{what}: {call:?}");
    }
}

// -- plans ---------------------------------------------------------------------

/// One call of a routine of plans.
#[derive(Clone, Copy, Debug)]
enum PlanCall {
    /// `nexus_plan`: the destination, the function, and the capture list.
    Plan(u32, u32, &'static [u32]),
    /// `nexus_plan` with a null capture pointer beside a count.
    PlanOfNull(u32, u32, u32),
    /// `nexus_await`: the plan, the origin, the destination, and the block.
    Await(u32, u32, u32, u32),
    /// `nexus_tail_await`: the plan and the origin.
    TailAwait(u32, u32),
}

thread_local! {
    /// The call the third step of `plan_call_step` makes.
    static PLAN_CALL: Counter<PlanCall> = const {
        Counter::new(PlanCall::TailAwait(0, 0))
    };
    /// What the routine answered.
    static PLAN_STATUS: Counter<u32> = const { Counter::new(u32::MAX) };
}

/// The slot of the frame of `plan_call_step` that holds a plan. The others are
/// those of `probe_step`.
const PLAN: u32 = OTHER_BYTE;
/// The functions of the descriptor of [`plan_called`].
const TWO: u32 = 2;
const NONE: u32 = 3;
const WITH_ENV: u32 = 4;
const FUNCTIONS: u32 = 5;
/// The block an `await` of `plan_call_step` goes on at, and the blocks of the
/// function.
const AFTER: u32 = 2;
const BLOCKS: u32 = 3;

/// A step that fills its frame, calls a function, and then makes the call of
/// `PLAN_CALL`. It returns the plan the call built, or what the `await`
/// answered.
extern "C" fn plan_call_step(ctx: Ctx, resume: u32) -> u32 {
    crate::fixture::counted();
    sys::status((|| {
        if resume == AFTER {
            return Ok(sys::ret(ctx, FREE));
        }
        if resume == 0 {
            sys::ok(sys::scalar(ctx, BYTE, CLASS_I32, 7))?;
            sys::ok(sys::scalar(ctx, SAME_BYTE, CLASS_I32, 7))?;
            sys::ok(sys::scalar(ctx, ALSO_FREE, CLASS_I32, 5))?;
            sys::ok(sys::constant(ctx, NAME, 0))?;
            sys::ok(sys::plan(ctx, PLAN, TWO, &[ALSO_FREE, NAME]))?;
            sys::ok(sys::constant(ctx, NAME, 0))?;
            sys::ok(sys::build(ctx, NAMES, KIND_LIST, 0, &[NAME]))?;
            sys::ok(sys::constant(ctx, NAME, 0))?;
            return Ok(sys::call(ctx, 1, &[], WIDE, 1));
        }
        let answered = match PLAN_CALL.with(Counter::get) {
            PlanCall::Plan(dst, function, captures) => {
                sys::plan(ctx, dst, function, captures)
            }
            PlanCall::PlanOfNull(dst, function, count) => {
                sys::plan_of_null(ctx, dst, function, count)
            }
            PlanCall::Await(plan, origin, dst, resume) => {
                sys::await_plan(ctx, plan, origin, dst, resume)
            }
            PlanCall::TailAwait(plan, origin) => sys::tail_await(ctx, plan, origin),
        };
        PLAN_STATUS.with(|cell| cell.set(answered));
        sys::ok(answered)?;
        Ok(match PLAN_CALL.with(Counter::get) {
            PlanCall::Plan(dst, ..) | PlanCall::PlanOfNull(dst, ..) => {
                sys::ret(ctx, dst)
            }
            PlanCall::Await(..) | PlanCall::TailAwait(..) => answered,
        })
    })())
}

/// A function of any operands that returns a 32-bit 11.
extern "C" fn eleven_step(ctx: Ctx, _resume: u32) -> u32 {
    crate::fixture::counted();
    sys::status((|| {
        sys::ok(sys::scalar(ctx, 2, CLASS_I32, 11))?;
        Ok(sys::ret(ctx, 2))
    })())
}

/// What a context holds: what [`held`] reads, every byte of the value store,
/// the reference counts of its objects with them, and the last ordinal taken.
#[derive(Debug, PartialEq)]
struct Whole {
    held: Held,
    store: Vec<u8>,
    last_invocation: u64,
}

fn whole(ctx: &mut Context<'_>) -> Whole {
    Whole {
        held: held(ctx),
        store: ctx
            .store()
            .native_memory()
            .iter()
            .map(Counter::get)
            .collect(),
        last_invocation: ctx.last_invocation(),
    }
}

/// What one call of a routine of plans observed, as [`Probed`].
struct PlanCalled {
    status: u32,
    outcome: Outcome,
    result: Cell,
    tail_transfers: u64,
    last_invocation: u64,
    before: Whole,
    after: Option<Whole>,
}

/// Runs `plan_call_step` with `call`. The context is read at the yield before
/// the call and, when the call ended the run in a trap, again after it.
fn plan_called(call: PlanCall) -> PlanCalled {
    PLAN_CALL.with(|cell| cell.set(call));
    PLAN_STATUS.with(|cell| cell.set(u32::MAX));
    let mut fixture = Fixture::new(vec![
        function(plan_call_step, PROBE_SLOTS, 0, false),
        function(wide_step, 1, 0, false),
        function(eleven_step, 3, 2, false),
        function(eleven_step, 3, 0, false),
        function(eleven_step, 3, 0, true),
    ])
    .origins(&[crate::fixture::origin("a.vib", 0, 1)]);
    assert_eq!(fixture.functions.len(), usize::try_from(FUNCTIONS).unwrap());
    fixture.functions[0].blocks = BLOCKS;
    fixture.constants = vec![text(CONSTANT_STR, "a")];
    let descriptor = fixture.descriptor();
    // SAFETY: the fixture owns every table the descriptor addresses.
    let admitted = unsafe { admit(&descriptor) }.expect("an admissible program");
    let code = Generated::new(admitted);
    let mut host = Refusing::default();
    let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
    let read = std::cell::RefCell::new(None);
    let reading = BeforeEachStep::new(&code, |taken, ctx: &mut Context<'_>| {
        if taken == 2 {
            read.replace(Some(whole(ctx)));
        }
    });
    let run = Run {
        code: &reading,
        ..code.entry(1, LIMIT)
    };
    let entered = run.enter_in(&mut ctx, &[]);
    let before = read.take().expect("a third step");
    assert!(before.held.slots[3].as_ref().is_some(), "a plan is held");
    assert_eq!(
        before.held.slots[5..],
        [Cell::EMPTY, Cell::EMPTY, Cell::i64(0)]
    );
    assert_eq!(before.last_invocation, 1);
    let outcome = outcome(&entered, &ctx);
    let after = matches!(outcome, Outcome::Trapped(_)).then(|| whole(&mut ctx));
    let called = PlanCalled {
        status: PLAN_STATUS.with(Counter::get),
        outcome,
        result: ctx.result(),
        tail_transfers: ctx.stats().tail_transfers,
        last_invocation: ctx.last_invocation(),
        before,
        after,
    };
    drop(ctx);
    assert_eq!(host.requests, 0, "a plan asks nothing of the host");
    called
}

/// The routines with valid arguments. Building starts no invocation and leaves
/// the plan in its slot; an `await` starts the second invocation of the run and
/// answers what its function returned, through the block it named or, in tail
/// position, as the entry's own result.
#[test]
fn each_routine_of_plans_takes_valid_arguments() {
    for call in [
        PlanCall::Plan(FREE, TWO, &[BYTE, NAMES]),
        PlanCall::Plan(ALSO_FREE, TWO, &[PLAN, NAME]),
        PlanCall::Plan(FREE, NONE, &[]),
        PlanCall::PlanOfNull(FREE, NONE, 0),
    ] {
        let ran = plan_called(call);
        assert_eq!(ran.status, STATUS_CONTINUE, "{call:?}");
        assert_eq!(ran.outcome, Outcome::Completed, "{call:?}");
        assert!(ran.result.as_ref().is_some(), "{call:?}");
        assert_eq!(ran.last_invocation, 1, "{call:?}: building runs nothing");
    }
    for (call, tail_transfers) in [
        (PlanCall::Await(PLAN, 1, FREE, AFTER), 0),
        (PlanCall::Await(PLAN, 0, FREE, AFTER), 0),
        (PlanCall::TailAwait(PLAN, 1), 1),
        (PlanCall::TailAwait(PLAN, 0), 1),
    ] {
        let ran = plan_called(call);
        assert_eq!(ran.status, STATUS_CONTINUE, "{call:?}");
        assert_eq!(ran.outcome, Outcome::Completed, "{call:?}");
        assert_eq!(ran.result, Cell::i32(11), "{call:?}");
        assert_eq!(ran.tail_transfers, tail_transfers, "{call:?}");
        assert_eq!(ran.last_invocation, 2, "{call:?}");
    }
}

/// Every call of the routines of plans that the verifier and the generator rule
/// out is the trap of a toolchain defect. The context holds after it what it
/// held before: the same frame and cells, the same bytes of the store, and no
/// invocation more. Questions, Q14: "Awaiting a value that is no plan is a
/// defect of the toolchain"; it is recorded at the origin of the `await`.
#[test]
fn a_misused_plan_is_a_defect_that_leaves_the_store_unchanged() {
    use PlanCall::{Await, Plan, PlanOfNull, TailAwait};
    let past = PROBE_SLOTS;
    let mut cases = vec![
        // A null capture pointer with a count: the function's own count, more
        // than the frame has slots, and the greatest there is.
        ("a null list of two", 0, PlanOfNull(FREE, TWO, 2)),
        ("a null list past the frame", 0, PlanOfNull(FREE, TWO, 9)),
        ("the last count", 0, PlanOfNull(FREE, TWO, u32::MAX)),
        // More captures than the frame has slots.
        ("a count past the frame", 0, Plan(FREE, TWO, &[BYTE; 9])),
        ("a count past the frame", 0, Plan(FREE, NONE, &[NAME; 16])),
        // A count that is not the function's.
        ("one capture of two", 0, Plan(FREE, TWO, &[NAME])),
        ("no capture of two", 0, Plan(FREE, TWO, &[])),
        ("a null list of none of two", 0, PlanOfNull(FREE, TWO, 0)),
        ("a capture of none", 0, Plan(FREE, NONE, &[NAME])),
        // A function no plan may name.
        ("a missing function", 0, Plan(FREE, FUNCTIONS, &[])),
        ("the last function", 0, Plan(FREE, u32::MAX, &[])),
        ("an environment", 0, Plan(FREE, WITH_ENV, &[])),
        // A list that names one slot twice, or a slot outside the frame.
        ("a slot twice", 0, Plan(FREE, TWO, &[NAME, NAME])),
        ("a capture past the frame", 0, Plan(FREE, TWO, &[NAME, 8])),
        // A destination that is full, or outside the frame.
        ("a full destination", 0, Plan(BYTE, TWO, &[NAMES, NAME])),
        ("a full destination", 0, Plan(PLAN, NONE, &[])),
        ("a captured destination", 0, Plan(NAME, TWO, &[NAMES, NAME])),
        ("a destination past the frame", 0, Plan(past, NONE, &[])),
        // The same of an `await` that resumes.
        ("a destination of a byte", 1, Await(PLAN, 1, BYTE, AFTER)),
        ("a destination of a `str`", 1, Await(PLAN, 1, NAME, AFTER)),
        ("the plan's own slot", 1, Await(PLAN, 1, PLAN, AFTER)),
        (
            "a destination past the frame",
            0,
            Await(PLAN, 1, past, AFTER),
        ),
        // A block the running function lacks, and an origin the program lacks.
        ("a block past the last", 0, Await(PLAN, 1, FREE, BLOCKS)),
        ("the last block number", 0, Await(PLAN, 1, FREE, u32::MAX)),
        ("an origin past the table", 0, Await(PLAN, 2, FREE, AFTER)),
        ("an origin past the table", 0, TailAwait(PLAN, 2)),
        ("the last origin", 0, TailAwait(PLAN, u32::MAX)),
    ];
    // A slot that holds no plan, at either `await`.
    for (what, origin, slot) in [
        ("a byte", 1, BYTE),
        ("64 bits", 1, WIDE),
        ("a list", 1, NAMES),
        ("a `str`", 1, NAME),
        ("an empty slot", 1, ALSO_FREE),
        ("a slot past the frame", 0, past),
        ("the last slot number", 0, u32::MAX),
    ] {
        cases.push((what, origin, Await(slot, 1, FREE, AFTER)));
        cases.push((what, origin, TailAwait(slot, 1)));
    }
    for (what, origin, call) in cases {
        let ran = plan_called(call);
        assert_eq!(ran.status, STATUS_TRAP, "{what}: {call:?}");
        let defect = Outcome::Trapped(Trap {
            trap: vibra_ir::Trap::InvalidCheckedProgram,
            origin,
        });
        assert_eq!(ran.outcome, defect, "{what}: {call:?}");
        assert!(ran.after.as_ref() == Some(&ran.before), "{what}: {call:?}");
        assert_eq!(ran.result, Cell::EMPTY, "{what}: {call:?}");
    }
}

// -- the host transfer ---------------------------------------------------------

use crate::fixture::FILE_SHAPE;
use crate::sys::HostCall;
use vibra_ir::authority::GrantToken;

/// `nexus_host` with a random operation over `args`, and a reply shape that is
/// right for an operation on files, null, or `words`.
fn fuzz_host(ctx: Ctx, args: &[u32], words: &[u32; 16]) -> u32 {
    let shape: &[u32] = match below(4) {
        0 => &[],
        1 => words,
        _ => &FILE_SHAPE,
    };
    sys::host(ctx, below(17), slot(), args, shape, slot(), block())
}

/// The slots of the frame of `host_call_step` beside those of [`held`]: the
/// grant of the entry's leaf, and the path of one name.
const GRANT: u32 = 0;
const PATH: u32 = 3;

/// `fs.readText` through the grant at the path: every argument is right.
const READ: HostCall = HostCall {
    op: 7,
    grant: GRANT,
    args: Some(&[PATH]),
    count: 1,
    shape: (&raw const FILE_SHAPE).cast(),
    dst: FREE,
    resume: AFTER,
};

thread_local! {
    /// The call the third step of a run of `host_call_step` makes.
    static HOST_CALL: Counter<HostCall> = const { Counter::new(READ) };
    /// What `nexus_host` answered.
    static HOST_STATUS: Counter<u32> = const { Counter::new(u32::MAX) };
}

/// A step that fills its frame, calls a function, and then makes the call of
/// `HOST_CALL`.
extern "C" fn host_call_step(ctx: Ctx, resume: u32) -> u32 {
    crate::fixture::counted();
    sys::status((|| {
        if resume == AFTER {
            return Ok(sys::ret(ctx, FREE));
        }
        if resume == 0 {
            sys::ok(sys::scalar(ctx, SAME_BYTE, CLASS_I32, 7))?;
            sys::ok(sys::constant(ctx, NAME, 0))?;
            sys::ok(sys::build(ctx, NAMES, KIND_LIST, 0, &[NAME]))?;
            sys::ok(sys::copy(ctx, NAME, NAMES))?;
            sys::ok(sys::build(ctx, PATH, KIND_WRAPPER, 0, &[NAME]))?;
            sys::ok(sys::constant(ctx, NAME, 0))?;
            return Ok(sys::call(ctx, 1, &[], WIDE, 1));
        }
        let answered = sys::host_raw(ctx, HOST_CALL.with(Counter::get));
        HOST_STATUS.with(|cell| cell.set(answered));
        Ok(answered)
    })())
}

/// [`host_called_by`] of a program that lists every operation.
fn host_called(call: HostCall) -> (u32, Outcome, u32, bool) {
    host_called_by(&every_operation(), call)
}

/// Runs `host_call_step` with `call`, over a host that refuses every request,
/// in a program that lists the operations `symbols`.
/// Answers the routine's status, the outcome, the requests the host saw, and
/// whether the context held after the call what it held before it.
fn host_called_by(
    symbols: &[&'static str],
    call: HostCall,
) -> (u32, Outcome, u32, bool) {
    HOST_CALL.with(|cell| cell.set(call));
    HOST_STATUS.with(|cell| cell.set(u32::MAX));
    let mut fixture = Fixture::new(vec![
        function(host_call_step, PROBE_SLOTS, 1, false),
        function(wide_step, 1, 0, false),
    ])
    .leaves(&[crate::fixture::required("@notes")])
    .symbols(symbols);
    fixture.functions[0].blocks = BLOCKS;
    fixture.constants = vec![text(CONSTANT_STR, "a")];
    let descriptor = fixture.descriptor();
    // SAFETY: the fixture owns every table the descriptor addresses.
    let admitted = unsafe { admit(&descriptor) }.expect("an admissible program");
    let code = Generated::new(admitted);
    let mut host = Refusing::default();
    let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
    let read = std::cell::RefCell::new(None);
    let reading = BeforeEachStep::new(&code, |taken, ctx: &mut Context<'_>| {
        if taken == 2 {
            read.replace(Some(whole(ctx)));
        }
    });
    let run = Run {
        code: &reading,
        ..code.entry(1, LIMIT)
    };
    let token = GrantToken::new(41, 3, 1);
    let entered = run.enter_in(&mut ctx, &[("@notes".to_owned(), Some(token))]);
    let before = read.take().expect("a third step");
    let outcome = outcome(&entered, &ctx);
    let unchanged = whole(&mut ctx) == before;
    drop(ctx);
    (
        HOST_STATUS.with(Counter::get),
        outcome,
        host.requests,
        unchanged,
    )
}

/// The trap of a value the host boundary refuses, with no origin: the entry's
/// invocation has none.
const HOST_DEFECT: Outcome = Outcome::Trapped(Trap {
    trap: vibra_ir::Trap::InvalidHostValue,
    origin: 0,
});

/// Every call of `nexus_host` the verifier and the generator rule out is the
/// trap of a defect, reaches no driver, and leaves the context as it was. The
/// same call with every argument right is the one that reaches the host.
#[test]
fn a_misused_host_transfer_is_a_defect_that_reaches_no_driver() {
    assert_eq!(
        vibra_nexus_bridge::HOST_OPERATIONS[7],
        vibra_ir::external::host::HostOp::FsReadText
    );
    assert_eq!(FILE_SHAPE.len(), 3 + 11);
    // The host refuses the request, which is a fault of the boundary. One
    // request was made.
    let reached = (STATUS_TRAP, HOST_DEFECT, 1, true);
    assert_eq!(host_called(READ), reached);

    static NO_CASES: [u32; 3] = [0, 1, 0];
    static ONE_SHORT: [u32; 13] = [10, 1, 0, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1];
    static ONE_MORE: [u32; 15] = [12, 1, 0, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
    // A first word that states more words than the datum has after it.
    static PAST: [u32; 1] = [1000];
    static FAR_PAST: [u32; 1] = [u32::MAX];
    let shape = |words: &'static [u32]| HostCall {
        shape: words.as_ptr(),
        ..READ
    };
    let args = |list: &'static [u32]| HostCall {
        args: Some(list),
        count: u32::try_from(list.len()).unwrap(),
        ..READ
    };
    let null = |count: u32| HostCall {
        args: None,
        count,
        ..READ
    };
    let grant = |grant: u32| HostCall { grant, ..READ };
    let dst = |dst: u32| HostCall { dst, ..READ };
    let op = |op: u32| HostCall { op, ..READ };
    let resume = |resume: u32| HostCall { resume, ..READ };
    let defects = [
        // The reply shape.
        (
            "a null shape",
            HostCall {
                shape: std::ptr::null(),
                ..READ
            },
        ),
        (
            "an unaligned shape",
            HostCall {
                shape: READ.shape.wrapping_byte_add(1),
                ..READ
            },
        ),
        ("a shape longer than the data", shape(&PAST)),
        ("a shape longer than the data", shape(&FAR_PAST)),
        ("a shape of no case", shape(&NO_CASES)),
        ("a shape of one case fewer", shape(&ONE_SHORT)),
        ("a shape of one case more", shape(&ONE_MORE)),
        // The shape of another operation's error type: `EnvError` has 6.
        ("the operation of another shape", op(11)),
        // The operand list.
        ("a count past the frame", args(&[PATH; 9])),
        ("a count past the frame", args(&[PATH; 16])),
        ("a null list past the frame", null(9)),
        ("the last count", null(u32::MAX)),
        ("a null list of one", null(1)),
        ("no operand", null(0)),
        ("a second operand", args(&[PATH, NAME])),
        ("an operand past the frame", args(&[PROBE_SLOTS])),
        ("a byte for the path", args(&[SAME_BYTE])),
        ("a `str` for the path", args(&[NAME])),
        ("a list for the path", args(&[NAMES])),
        ("an empty slot for the path", args(&[ALSO_FREE])),
        // The operation.
        ("the first number past the list", op(17)),
        ("the last operation number", op(u32::MAX)),
        // The grant's slot, when there is none.
        ("a grant past the frame", grant(PROBE_SLOTS)),
        ("the last slot number", grant(u32::MAX)),
        // The destination and the block.
        ("a destination of a byte", dst(SAME_BYTE)),
        ("a destination of a `str`", dst(NAME)),
        ("the grant's own slot", dst(GRANT)),
        ("the operand's own slot", dst(PATH)),
        ("a destination past the frame", dst(PROBE_SLOTS)),
        ("a block past the last", resume(BLOCKS)),
        ("the last block number", resume(u32::MAX)),
    ];
    for (what, call) in defects {
        let refused = (STATUS_TRAP, DEFECT, 0, true);
        assert_eq!(host_called(call), refused, "{what}: {call:?}");
    }
    // A value that is no grant is refused as a host value.
    for (what, slot) in [
        ("a byte", SAME_BYTE),
        ("64 bits", WIDE),
        ("an empty slot", ALSO_FREE),
        ("a `str`", NAME),
        ("a list", NAMES),
        ("a path", PATH),
    ] {
        let refused = (STATUS_TRAP, HOST_DEFECT, 0, true);
        assert_eq!(host_called(grant(slot)), refused, "{what} for the grant");
    }
}

/// An operation the program's list of required symbols lacks is a defect that
/// reaches no driver, though every argument of the call is right and the bridge
/// performs the operation.
#[test]
fn an_unlisted_operation_is_a_defect_that_reaches_no_driver() {
    let reached = (STATUS_TRAP, HOST_DEFECT, 1, true);
    assert_eq!(host_called_by(&["fs.readText"], READ), reached);
    let others = every_operation()
        .into_iter()
        .filter(|symbol| *symbol != "fs.readText")
        .collect::<Vec<_>>();
    assert_eq!(others.len(), HOST_OPERATIONS.len() - 1);
    for list in [&[][..], &others] {
        let refused = (STATUS_TRAP, DEFECT, 0, true);
        assert_eq!(host_called_by(list, READ), refused, "{list:?}");
    }
}

#[test]
fn newer_routines_reject_a_null_session_before_reading_operands() {
    use vibra_nexus_bridge as bridge;
    let ctx = std::ptr::null_mut();
    let empty = std::ptr::null();
    // SAFETY: null handles have a defined trap response. Empty lists need no storage.
    unsafe {
        assert_eq!(
            bridge::nexus_select(ctx, 0, 0, 0, 0, 0, empty, 0),
            STATUS_TRAP
        );
        assert_eq!(bridge::nexus_sealed(ctx, 0, 0), STATUS_TRAP);
        assert_eq!(bridge::nexus_reduce(ctx), STATUS_TRAP);
        #[cfg(feature = "harness")]
        assert_eq!(bridge::nexus_world(ctx, 0, empty, 0, 0, 0), STATUS_TRAP);
    }
}
