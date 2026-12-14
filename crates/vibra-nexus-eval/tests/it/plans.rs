//! Cold plan construction and invocation identity, observed at frame entry.

use vibra_exec::{
    BlockId, Callee, ConstId, Constant, FuncId, Inst, ObjectKind, OriginId, Program,
    ScalarOp, Slot, Terminator,
};
use vibra_ir::Trap;
use vibra_ir::authority::Entered;
use vibra_nexus::{Context, Invocation, UNBOUNDED};
use vibra_nexus_eval::Evaluator;

use super::stepper::{
    POSITIONS, Position, Visit, await_at, byte, pairs, plan, visits, wrap,
};
use super::{LIMIT, Refusing, block, drop, function, op, origin, ret, scalar};

#[test]
fn atk_native_entry_ordinal_given() {
    for quota in [1, UNBOUNDED] {
        for first in [1, 5] {
            let steps = visits(Position::Twice, quota, first);
            let expected = [
                Invocation {
                    ordinal: first,
                    parent: None,
                    origin: 0,
                },
                Invocation {
                    ordinal: first + 1,
                    parent: Some(first),
                    origin: 1,
                },
                Invocation {
                    ordinal: first + 2,
                    parent: Some(first),
                    origin: 2,
                },
            ];
            assert_eq!(
                steps.iter().map(|v| v.invocation).collect::<Vec<_>>(),
                expected
            );
        }
    }
}

#[test]
fn atk_native_tail_await_parent() {
    for quota in [1, UNBOUNDED] {
        for (position, depth) in [(Position::Nested, 3), (Position::NestedTail, 2)] {
            let steps = visits(position, quota, 1);
            assert_eq!(steps.len(), 3);
            assert_eq!(steps[1].depth, 2);
            assert_eq!(
                steps[2],
                Visit {
                    function: 1,
                    depth,
                    invocation: Invocation {
                        ordinal: 3,
                        parent: Some(2),
                        origin: 2
                    },
                }
            );
        }
        assert_eq!(visits(Position::Tail, quota, 1)[1].depth, 1);
    }
}

#[test]
fn a_quota_of_one_preserves_results_ordinals_parents_and_origins() {
    use Position::*;
    for position in POSITIONS {
        let root = (1, None);
        let first = (2, Some(1));
        let expected = match position {
            Once | Tail => vec![root, first],
            Twice => vec![root, first, (3, Some(1))],
            Between => vec![root, first, root, (3, Some(1))],
            Nested | NestedTail => vec![root, first, (3, Some(2))],
        };
        assert_eq!(pairs(position, 1), expected, "{position:?}");
        assert_eq!(
            visits(position, 1, 1),
            visits(position, UNBOUNDED, 1),
            "{position:?}"
        );
    }
}

/// A cell read hides the operand's kind from the verifier. A plan with
/// no captures runs, but a tuple at the same site traps at the await.
#[test]
fn an_extracted_plan_is_checked_at_the_await_origin() {
    for tail in [false, true] {
        for valid in [true, false] {
            let value = if valid {
                plan(0, 1, &[])
            } else {
                Inst::Build {
                    dst: Slot(0),
                    kind: ObjectKind::Tuple,
                    variant: 0,
                    cells: vec![],
                }
            };
            let mut blocks = vec![block(
                vec![
                    value,
                    wrap(1, 0),
                    Inst::Cell {
                        dst: Slot(2),
                        object: Slot(1),
                        index: 0,
                    },
                ],
                await_at(2, 1, (!tail).then_some((0, 1))),
            )];
            if !tail {
                blocks.push(block(vec![], ret(0)));
            }
            let program = Program::new(
                vec![
                    function("entry", 0, false, 3, blocks),
                    function(
                        "leaf",
                        0,
                        false,
                        2,
                        vec![block(vec![byte(0, 7), wrap(1, 0)], ret(1))],
                    ),
                ],
                FuncId(0),
            )
            .with_origins(vec![origin(27)]);
            let evaluator = Evaluator::new(&program).unwrap();
            for quota in [1, UNBOUNDED] {
                let mut host = Refusing::default();
                let mut ctx = Context::new(LIMIT, 0, &mut host);
                let result = evaluator.entry(&[], quota, LIMIT).enter_in(&mut ctx, &[]);
                if valid {
                    assert_eq!(result, Entered::Returned(7));
                    assert_eq!(ctx.last_invocation(), 2);
                    assert_eq!(ctx.live_size(), 0);
                } else {
                    assert!(matches!(result, Entered::Trap {
                        trap: Trap::InvalidCheckedProgram, origin: Some(at), ..
                    } if at == origin(27)));
                    assert_eq!(ctx.last_invocation(), 1);
                }
            }
        }
    }
}

fn would_trap(params: u32) -> vibra_exec::Function {
    function(
        "wouldTrap",
        params,
        false,
        params,
        vec![block(
            vec![],
            Terminator::Trap {
                trap: Trap::InvalidCheckedProgram,
                origin: OriginId::NONE,
            },
        )],
    )
}

#[test]
fn atk_native_plan_build_inert() {
    let main = function(
        "entry",
        0,
        false,
        4,
        vec![block(
            vec![
                plan(0, 1, &[]),
                drop(0),
                byte(0, 9),
                Inst::Constant {
                    dst: Slot(1),
                    constant: ConstId(0),
                },
                plan(2, 2, &[0, 1]),
                drop(2),
                byte(0, 7),
                wrap(1, 0),
            ],
            ret(1),
        )],
    );
    let program = Program::new(vec![main, would_trap(0), would_trap(2)], FuncId(0))
        .with_constants(vec![Constant::Str("discarded".to_owned())]);
    let eval = Evaluator::new(&program).unwrap();
    for quota in [1, UNBOUNDED] {
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        assert_eq!(
            eval.entry(&[], quota, LIMIT).enter_in_at(&mut ctx, &[], 5),
            Entered::Returned(7)
        );
        assert_eq!(ctx.stats().max_depth, 1);
        assert_eq!(ctx.last_invocation(), 5);
        assert_eq!(ctx.live_size(), 0);
        assert_eq!(host.requests, 0);
    }
}

#[test]
fn repeated_calls_release_unawaited_plans_with_their_frames() {
    let main = function(
        "entry",
        0,
        false,
        1,
        vec![block(
            vec![scalar(0, 10_000)],
            Terminator::TailCall {
                callee: Callee::Direct(FuncId(1)),
                args: vec![Slot(0)],
            },
        )],
    );
    let repeat = function(
        "repeat",
        1,
        false,
        5,
        vec![
            block(
                vec![plan(1, 2, &[])],
                Terminator::Branch {
                    cond: Slot(0),
                    then_block: BlockId(1),
                    else_block: BlockId(2),
                },
            ),
            block(
                vec![scalar(2, 1), op(3, ScalarOp::I64Sub, 0, 2)],
                Terminator::TailCall {
                    callee: Callee::Direct(FuncId(1)),
                    args: vec![Slot(3)],
                },
            ),
            block(vec![byte(2, 7), wrap(3, 2)], ret(3)),
        ],
    );
    let program = Program::new(vec![main, repeat, would_trap(0)], FuncId(0));
    let eval = Evaluator::new(&program).unwrap();
    for quota in [1, UNBOUNDED] {
        let mut host = Refusing::default();
        let mut ctx = Context::new(1024, 0, &mut host);
        assert_eq!(
            eval.entry(&[], quota, 1024).enter_in(&mut ctx, &[]),
            Entered::Returned(7)
        );
        assert_eq!(ctx.stats().max_depth, 1);
        assert_eq!(ctx.stats().tail_transfers, 10_001);
        assert_eq!(ctx.last_invocation(), 1);
        assert_eq!(ctx.live_size(), 0);
        assert_eq!(host.requests, 0);
    }
}
