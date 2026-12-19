//! `Inst::Cell` duplicates the child while the parent is borrowed, so the
//! projected value remains valid after the parent is released. An index the
//! object does not have traps. Both quotas leave the same live size after a
//! completed run.

use vibra_exec::{Inst, ObjectKind, Program, Slot};
use vibra_nexus::{Cell, Context, Outcome, Trap, UNBOUNDED, run};
use vibra_nexus_eval::Evaluator;

use crate::stepper::{LIMIT, Refusing, block, drop, function, ret};
use crate::{execute, scalar};

fn text_record() -> Program {
    let main = function(
        "main",
        0,
        false,
        3,
        vec![block(
            vec![
                vibra_exec::Inst::Constant {
                    dst: Slot(0),
                    constant: vibra_exec::ConstId(0),
                },
                Inst::Build {
                    dst: Slot(1),
                    kind: ObjectKind::Record,
                    variant: 0,
                    cells: vec![Slot(0)],
                },
                Inst::Cell {
                    dst: Slot(2),
                    object: Slot(1),
                    index: 0,
                },
                drop(1),
            ],
            ret(2),
        )],
    );
    Program::new(vec![main], vibra_exec::FuncId(0))
        .with_constants(vec![vibra_exec::Constant::Str("held".to_owned())])
}

fn read_text(program: &Program, quota: u64) -> (String, u64) {
    let code = Evaluator::new(program).expect("valid execution IR");
    let mut host = Refusing::default();
    let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
    code.start(&mut ctx).expect("room for the entry frame");
    loop {
        match run(&mut ctx, &code, quota) {
            Outcome::Yielded => {}
            Outcome::Completed => break,
            other => {
                unreachable!("the run ended as {other:?}")
            }
        }
    }
    let result = ctx.result();
    let text = ctx
        .store()
        .text(result.as_ref().expect("a reference"))
        .expect("text");
    ctx.store().drop_cell(result).unwrap();
    (text, ctx.live_size())
}

/// The child remains after the parent is dropped. Two reads of one cell are
/// two aliases of the same text.
#[test]
fn a_projected_cell_outlives_its_parent_and_aliases_twice() {
    for quota in [1, UNBOUNDED] {
        let (text, live) = read_text(&text_record(), quota);
        assert_eq!(text, "held", "quota {quota}");
        assert_eq!(live, 0, "quota {quota}");
    }

    let aliased = {
        let main = function(
            "main",
            0,
            false,
            5,
            vec![block(
                vec![
                    vibra_exec::Inst::Constant {
                        dst: Slot(0),
                        constant: vibra_exec::ConstId(0),
                    },
                    Inst::Build {
                        dst: Slot(1),
                        kind: ObjectKind::Record,
                        variant: 0,
                        cells: vec![Slot(0)],
                    },
                    Inst::Cell {
                        dst: Slot(2),
                        object: Slot(1),
                        index: 0,
                    },
                    Inst::Cell {
                        dst: Slot(3),
                        object: Slot(1),
                        index: 0,
                    },
                    drop(1),
                    Inst::Build {
                        dst: Slot(4),
                        kind: ObjectKind::Tuple,
                        variant: 0,
                        cells: vec![Slot(2), Slot(3)],
                    },
                ],
                ret(4),
            )],
        );
        Program::new(vec![main], vibra_exec::FuncId(0))
            .with_constants(vec![vibra_exec::Constant::Str("held".to_owned())])
    };
    for quota in [1, UNBOUNDED] {
        let code = Evaluator::new(&aliased).expect("valid execution IR");
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
        code.start(&mut ctx).expect("room for the entry frame");
        loop {
            match run(&mut ctx, &code, quota) {
                Outcome::Yielded => {}
                Outcome::Completed => break,
                other => {
                    unreachable!("the run ended as {other:?} at quota {quota}")
                }
            }
        }
        let pair = ctx.result();
        let object = pair.as_ref().expect("a tuple");
        for index in [0, 1] {
            let cell = ctx.store().cell(object, index).unwrap();
            assert_eq!(
                ctx.store().text(cell.as_ref().expect("text")).unwrap(),
                "held",
                "quota {quota} cell {index}"
            );
        }
        ctx.store().drop_cell(pair).unwrap();
        assert_eq!(ctx.live_size(), 0, "quota {quota}");
    }
}

/// An index outside the object traps. A scalar receiver never reaches the
/// runtime: verification rejects it.
#[test]
fn an_invalid_index_traps_and_a_scalar_receiver_is_rejected() {
    let bad = {
        let main = function(
            "main",
            0,
            false,
            3,
            vec![block(
                vec![
                    scalar(0, 1),
                    Inst::Build {
                        dst: Slot(1),
                        kind: ObjectKind::Tuple,
                        variant: 0,
                        cells: vec![Slot(0)],
                    },
                    Inst::Cell {
                        dst: Slot(2),
                        object: Slot(1),
                        index: 9,
                    },
                ],
                ret(2),
            )],
        );
        Program::new(vec![main], vibra_exec::FuncId(0))
    };
    for quota in [1, UNBOUNDED] {
        let ran = execute(&bad, LIMIT, quota);
        assert_eq!(
            ran.outcome,
            Outcome::Trapped(Trap {
                trap: vibra_ir::Trap::InvalidCheckedProgram,
                origin: 0,
            }),
            "quota {quota}"
        );
    }

    let scalar_receiver = {
        let main = function(
            "main",
            0,
            false,
            2,
            vec![block(
                vec![
                    scalar(0, 1),
                    Inst::Cell {
                        dst: Slot(1),
                        object: Slot(0),
                        index: 0,
                    },
                ],
                ret(1),
            )],
        );
        Program::new(vec![main], vibra_exec::FuncId(0))
    };
    assert!(Evaluator::new(&scalar_receiver).is_err());
}

/// A projected integer scalar is a typed consumer: the branch reads its bits.
#[test]
fn a_projected_scalar_branches_on_both_quotas() {
    let main = function(
        "main",
        0,
        false,
        4,
        vec![
            block(
                vec![
                    scalar(0, 1),
                    Inst::Build {
                        dst: Slot(1),
                        kind: ObjectKind::Tuple,
                        variant: 0,
                        cells: vec![Slot(0)],
                    },
                    Inst::Cell {
                        dst: Slot(2),
                        object: Slot(1),
                        index: 0,
                    },
                    drop(1),
                ],
                vibra_exec::Terminator::Branch {
                    cond: Slot(2),
                    then_block: vibra_exec::BlockId(1),
                    else_block: vibra_exec::BlockId(2),
                },
            ),
            block(vec![scalar(3, 7)], ret(3)),
            block(vec![scalar(3, 0)], ret(3)),
        ],
    );
    let program = Program::new(vec![main], vibra_exec::FuncId(0));
    for quota in [1, UNBOUNDED] {
        let ran = execute(&program, LIMIT, quota);
        assert_eq!(ran.outcome, Outcome::Completed, "quota {quota}");
        assert_eq!(ran.result, Cell::i64(7), "quota {quota}");
        assert_eq!(ran.live, 0, "quota {quota}");
    }
}
