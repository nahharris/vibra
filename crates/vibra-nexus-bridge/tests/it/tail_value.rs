//! A tail transfer through a function value, on the stepper and through
//! `nexus_tail_call_value`: one context method on both, each asked with the
//! table of its own program. A value whose header is not that program's, a
//! callee that is no function value and a call of another arity are the same
//! defect on both, and take nothing from the frame.

use vibra_ir::arena::{STRIDE_CELLS, kind};
use vibra_nexus::entry::Run;
use vibra_nexus::{Cell, Code, Context, Outcome, Step, Trap, UNBOUNDED};
use vibra_nexus_bridge::{Generated, admit};
use vibra_nexus_eval::Evaluator;

use crate::fixture::{self, LIMIT, Ran, run_entry};
use crate::stepper;

/// A code that lets `forge` change the frame of `main` before the step that
/// makes its tail transfer: the step that resumes it at block 1.
struct Forging<'c, F: Fn(&mut Context<'_>)> {
    code: &'c dyn Code,
    forge: F,
}

impl<F: Fn(&mut Context<'_>)> Code for Forging<'_, F> {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        if ctx.function() == Ok(0) && ctx.resume() == Ok(1) {
            (self.forge)(ctx);
        }
        self.code.step(ctx)
    }
}

/// `run` with `forge` before the transfer.
fn forged(run: &Run<'_>, globals: usize, forge: &dyn Fn(&mut Context<'_>)) -> Ran {
    let forging = Forging {
        code: run.code,
        forge,
    };
    let run = Run {
        code: &forging,
        ..*run
    };
    run_entry(&run, globals, &[]).ran
}

/// The run of the held callee on the stepper and through the bridge, at
/// `quota`, with `forge` before the transfer; both must agree.
fn both(quota: u64, forge: &dyn Fn(&mut Context<'_>)) -> Ran {
    let program = stepper::held_callee();
    let code = Evaluator::new(&program).expect("valid execution IR");
    let params = code.entry_params();
    let expected = forged(&code.entry(&params, quota, LIMIT), code.globals(), forge);

    let fixture = fixture::held_callee();
    let descriptor = fixture.descriptor();
    // SAFETY: the fixture owns every table the descriptor addresses, and it
    // outlives the call and is not mutated.
    let admitted = unsafe { admit(&descriptor) }.expect("an admissible program");
    let generated = Generated::new(admitted);
    let ran = forged(&generated.entry(quota, LIMIT), generated.globals(), forge);
    assert_eq!(ran, expected, "quota {quota}");
    ran
}

/// Replaces the value in slot 0 with an object of `kind` whose cells are
/// `cells`, as no instruction can build one.
fn replace_callee(ctx: &mut Context<'_>, kind: u8, cells: &[Cell]) {
    ctx.drop_slot(0).unwrap();
    let store = ctx.store();
    let len = u32::try_from(cells.len()).unwrap();
    let value = store.alloc(kind, STRIDE_CELLS, len, 0).unwrap();
    for (index, cell) in (0..).zip(cells) {
        store.set_cell(value, index, *cell).unwrap();
    }
    ctx.set_slot(0, Cell::reference(value)).unwrap();
}

/// The header `[function, slots, params]` of a function value.
fn header(function: u32, slots: u32, params: u32) -> [Cell; 3] {
    [function, slots, params].map(|field| Cell::i64(u64::from(field)))
}

/// The control first: untouched, and with a forged value that has the
/// program's header, the transfer returns the operand and leaves nothing.
/// Then a callee that is no function value, a value of another arity, one
/// over a function that does not exist with that shape, one over a function
/// of the right shape that takes no environment, one the program does not have,
/// one with another frame size, and one too short for a header: each is the
/// trap of a toolchain defect with no origin on both, and the run holds what
/// it held before the transfer: nothing was taken, copied or lost.
#[test]
fn a_bad_callee_is_the_same_defect_on_the_stepper_and_through_the_bridge() {
    let defect = Outcome::Trapped(Trap {
        trap: vibra_ir::Trap::InvalidCheckedProgram,
        origin: 0,
    });
    for quota in [UNBOUNDED, 1] {
        let leave = |_: &mut Context<'_>| {};
        let same = |ctx: &mut Context<'_>| {
            replace_callee(ctx, kind::FUNCTION, &header(1, 3, 1))
        };
        for forge in [&leave as &dyn Fn(&mut Context<'_>), &same] {
            let ran = both(quota, forge);
            assert_eq!(ran.outcome, Outcome::Completed);
            assert_eq!(ran.result, Cell::i64(5));
            assert_eq!(ran.stats.tail_transfers, 1);
            assert_eq!(ran.live, 0);
        }

        let malformed: [(u8, Vec<Cell>); 8] = [
            (kind::TUPLE, header(1, 3, 1).to_vec()),
            (kind::FUNCTION, header(1, 3, 2).to_vec()),
            (kind::FUNCTION, header(2, 3, 1).to_vec()),
            (kind::FUNCTION, header(3, 3, 1).to_vec()),
            (kind::FUNCTION, header(4, 3, 1).to_vec()),
            (kind::FUNCTION, header(1, 2, 1).to_vec()),
            (kind::FUNCTION, header(1, 3, 1)[..2].to_vec()),
            (
                kind::FUNCTION,
                vec![Cell::i64(1), Cell::i32(3), Cell::i64(1)],
            ),
        ];
        for (kind, cells) in &malformed {
            let before = std::cell::Cell::new(None);
            let forge = |ctx: &mut Context<'_>| {
                replace_callee(ctx, *kind, cells);
                before.set(Some(ctx.live_size()));
            };
            let ran = both(quota, &forge);
            assert_eq!(ran.outcome, defect, "{kind} {cells:?}");
            assert_eq!(ran.stats.tail_transfers, 0, "{kind} {cells:?}");
            assert_eq!(Some(ran.live), before.get(), "{kind} {cells:?}");
        }
    }
}
