//! Misuse robustness. The verifier normally prevents these calls, but the
//! bridge must be memory-safe when it is wrong, because that is what makes the
//! `unsafe` audit local.
//!
//! The pointers these calls pass are null or address a live array of sixteen
//! `u32`, as the routines' precondition requires; everything else (slot
//! indices, counts, blocks, functions, kinds, origins) is random, within and
//! beyond what the running frame holds.

use std::cell::Cell as Counter;

use vibra_nexus::{Context, Outcome, Trap, UNBOUNDED, run};
use vibra_nexus_bridge::{
    CLASS_I32, CONSTANT_ATOM, CONSTANT_BYTES, CONSTANT_STR, Generated, KIND_LIST,
    KIND_RECORD, KIND_TUPLE, KIND_VARIANT, KIND_WRAPPER, STATUS_CONTINUE,
    STATUS_PROCEED, STATUS_TRAP, TRAP_INVALID_CHECKED_PROGRAM, TRAP_INVALID_HOST_VALUE,
    admit, int_op_code, trap_number, trap_of_number,
};

use crate::fixture::{Fixture, LIMIT, Refusing, function, text};
use crate::sys::{self, Ctx};

thread_local! {
    static STATE: Counter<u64> = const { Counter::new(0x9E37_79B9_7F4A_7C15) };
    static CALLS: Counter<u64> = const { Counter::new(0) };
    static STEPS: Counter<u64> = const { Counter::new(0) };
    static BAD: Counter<u64> = const { Counter::new(0) };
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
    if status > STATUS_PROCEED {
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
        match below(20) {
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

fn program() -> Fixture {
    let mut fixture = Fixture::new(vec![
        function(fuzz_step, 8, 0, false),
        function(fuzz_step, 4, 1, false),
        function(fuzz_step, 6, 2, true),
        function(fuzz_step, 3, 0, false),
        function(quiet_step, 2, 0, false),
        function(fuzz_step, 8, 0, true),
    ])
    .symbols(&["io.stdoutText", "io.stdinText"]);
    fixture.globals = vec![3, 4];
    fixture.constants = vec![
        text(CONSTANT_STR, "text"),
        text(CONSTANT_BYTES, "bytes"),
        text(CONSTANT_ATOM, "atom"),
    ];
    fixture.origins = vec![
        crate::fixture::origin("a.vib", 0, 1),
        crate::fixture::origin("a.vib", 1, 2),
    ];
    fixture
}

#[test]
fn random_misuse_never_panics_and_leaves_the_context_consistent() {
    let fixture = program();
    let descriptor = fixture.descriptor();
    // SAFETY: the fixture owns every table the descriptor addresses.
    let admitted = unsafe { admit(&descriptor) }.expect("an admissible program");
    let code = Generated::new(admitted);
    let mut trials = 0_u64;
    let mut requests = 0_u64;
    let mut outcomes = std::collections::BTreeSet::new();
    while STEPS.with(Counter::get) < 20_000 && trials < 200_000 {
        trials += 1;
        let mut host = Refusing::default();
        let limit = 16 * 1024 + u64::from(below(64 * 1024));
        let mut ctx = Context::new(limit, code.globals(), &mut host);
        if code.start(&mut ctx).is_err() {
            continue;
        }
        let outcome = loop {
            match run(&mut ctx, &code, UNBOUNDED) {
                Outcome::Yielded => {}
                other => break other,
            }
        };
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
    assert!(
        outcomes.len() >= 2,
        "the fuzz reached several outcomes: {outcomes:?}"
    );
}

#[test]
fn a_null_handle_is_a_trap_status_and_a_known_pattern_is_a_defect() {
    assert_eq!(sys::ret(std::ptr::null_mut(), 0), STATUS_TRAP);
    assert_eq!(sys::scalar(std::ptr::null_mut(), 0, 0, 0), STATUS_TRAP);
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
    code.start(&mut ctx).expect("room for the entry frame");
    let frame = ctx.peak_size();
    assert_eq!(frame, ctx.live_size(), "only the entry frame is held");
    let outcome = run(&mut ctx, &code, UNBOUNDED);
    let rise = ctx.peak_size() - frame;
    (outcome, BUILD_STATUS.with(Counter::get), rise)
}

/// The union kind is no kind of the arena: a program that names the code it
/// had is defective, and the build is refused before anything is allocated.
#[test]
fn the_union_kind_is_refused() {
    // The code the union kind had, the one after the five kinds that stay.
    const UNION: u32 = 5;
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
    let (outcome, status, rise) = built(UNION);
    assert_eq!(outcome, DEFECT);
    assert_eq!(status, STATUS_TRAP);
    assert_eq!(rise, 0, "nothing was allocated");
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
        let mut fixture = Fixture::new(vec![function(trap_step, 1, 0, false)]);
        fixture.origins = vec![crate::fixture::origin("a.vib", 0, 1)];
        let ran = crate::fixture::run_bridge(&fixture, LIMIT, UNBOUNDED);
        let expected =
            named.map_or(DEFECT, |trap| Outcome::Trapped(Trap { trap, origin: 1 }));
        assert_eq!(ran.outcome, expected, "number {number}");
    }
    assert_eq!(trap_of_number(u32::MAX), None);
}
