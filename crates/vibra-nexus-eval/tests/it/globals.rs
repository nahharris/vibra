//! Observe initializer entry without giving a pure initializer a host effect.

use std::cell::RefCell;

use super::*;
use vibra_exec::{Callee, ConstId, Constant, FuncId, Inst, Slot, VerifyErrorKind};
use vibra_nexus::{Code, Step, entry::Rooted};

fn read(index: u32, dst: u32, resume: u32) -> Terminator {
    Terminator::Global {
        global: GlobalId(index),
        dst: Slot(dst),
        resume: BlockId(resume),
    }
}

// Left and right both alias common. Common tail-calls make, so the
// replacement frame must inherit the obligation to publish common.
fn diamond() -> Program {
    let main = function(
        "main",
        0,
        false,
        4,
        vec![
            block(
                vec![Inst::Scalar {
                    dst: Slot(0),
                    class: ScalarClass::I32,
                    bits: 1,
                }],
                Terminator::Branch {
                    cond: Slot(0),
                    then_block: BlockId(1),
                    else_block: BlockId(4),
                },
            ),
            block(vec![], read(0, 1, 2)),
            block(vec![], read(1, 2, 3)),
            block(vec![drop(1)], ret(2)),
            block(vec![], read(3, 3, 5)),
            block(vec![], ret(3)),
        ],
    );
    let alias = |name| {
        function(
            name,
            0,
            false,
            1,
            vec![block(vec![], read(2, 0, 1)), block(vec![], ret(0))],
        )
    };
    let common = function(
        "common",
        0,
        false,
        1,
        vec![block(
            vec![],
            Terminator::TailCall {
                callee: Callee::Direct(FuncId(5)),
                args: vec![],
            },
        )],
    );
    let make = function(
        "make",
        0,
        false,
        1,
        vec![block(
            vec![Inst::Constant {
                dst: Slot(0),
                constant: ConstId(0),
            }],
            ret(0),
        )],
    );
    Program::new(
        vec![
            main,
            alias("left"),
            alias("right"),
            common,
            alias("unused"),
            make,
        ],
        FuncId(0),
    )
    .with_globals(vec![FuncId(1), FuncId(2), FuncId(3), FuncId(4)])
    .with_constants(vec![Constant::Str("shared".repeat(1024))])
}

struct Trace<'a> {
    steps: RefCell<Vec<(u32, u32)>>,
    code: &'a dyn Code,
}

impl Code for Trace<'_> {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        self.steps
            .borrow_mut()
            .push((ctx.function().unwrap(), ctx.resume().unwrap()));
        self.code.step(ctx)
    }
}

#[test]
fn diamond_enters_once_per_execution_and_only_publishes_on_return() -> Result<(), Rooted>
{
    let program = diamond();
    let code = Evaluator::new(&program).unwrap();
    for quota in [UNBOUNDED, 1] {
        for limit in [LIMIT, 4096, LIMIT] {
            let mut host = Refusing::default();
            let mut ctx = Context::new(limit, code.globals(), &mut host);
            let mut root = code.root(quota).unwrap();
            let trace = Trace {
                code: &code,
                steps: RefCell::default(),
            };
            root.code = &trace;
            let outcome = root.enter_in(&mut ctx);
            let mut expected = vec![(0, 0), (1, 0), (3, 0), (5, 0)];
            if limit == LIMIT {
                let Rooted::Returned(value) = outcome else {
                    return Err(outcome);
                };
                ctx.store().drop_cell(value).unwrap();
                assert!(ctx.live_size() > 0);
                expected.extend([(1, 1), (0, 2), (2, 0), (0, 3)]);
            } else {
                assert_eq!(outcome, Rooted::MemoryExhausted);
                assert_eq!(ctx.live_size(), 0);
            }
            assert_eq!(*trace.steps.borrow(), expected);
            assert_eq!(ctx.stats().tail_transfers, 1);
            assert_eq!(ctx.depth(), 0);
            assert_eq!(ctx.retained(), Ok(ctx.live_size()));
            assert_eq!(host.requests, 0);
        }
    }
    Ok(())
}

#[test]
fn invalid_global_and_initializer_are_rejected_before_execution() {
    let mut program = diamond();
    program.functions[0].blocks[1].term = read(4, 1, 2);
    assert_eq!(
        vibra_exec::verify(&program).unwrap_err().kind,
        VerifyErrorKind::UnknownGlobal(4)
    );
    let mut program = diamond();
    program.functions[1].params = 1;
    assert_eq!(
        vibra_exec::verify(&program).unwrap_err().kind,
        VerifyErrorKind::RootTakesOperands(FuncId(1))
    );
}

// A direct reader and a closure share one initializer. The closure's body
// reads the module value; creating the closure does not.
fn indirect() -> Program {
    let main = function(
        "main",
        0,
        false,
        4,
        vec![
            block(vec![], read(0, 0, 1)),
            block(
                vec![Inst::Function {
                    dst: Slot(1),
                    function: FuncId(2),
                    captures: Vec::new(),
                }],
                Terminator::Call {
                    callee: Callee::Indirect(Slot(1), vibra_exec::OriginId::NONE),
                    args: vec![],
                    dst: Slot(2),
                    resume: BlockId(2),
                },
            ),
            block(vec![drop(0), drop(1)], ret(2)),
        ],
    );
    let make = function(
        "make",
        0,
        false,
        1,
        vec![block(
            vec![Inst::Constant {
                dst: Slot(0),
                constant: ConstId(0),
            }],
            ret(0),
        )],
    );
    let reader = function(
        "reader",
        0,
        true,
        2,
        vec![block(vec![], read(0, 1, 1)), block(vec![], ret(1))],
    );
    Program::new(vec![main, make, reader], FuncId(0))
        .with_globals(vec![FuncId(1)])
        .with_constants(vec![Constant::Str("shared".repeat(1024))])
}

#[test]
fn a_closure_and_a_direct_reader_share_one_initializer() -> Result<(), Rooted> {
    let program = indirect();
    let code = Evaluator::new(&program).unwrap();
    for quota in [UNBOUNDED, 1] {
        for limit in [LIMIT, 4096, LIMIT] {
            let mut host = Refusing::default();
            let mut ctx = Context::new(limit, code.globals(), &mut host);
            let mut root = code.root(quota).unwrap();
            let trace = Trace {
                code: &code,
                steps: RefCell::default(),
            };
            root.code = &trace;
            let outcome = root.enter_in(&mut ctx);
            let mut expected = vec![(0, 0), (1, 0)];
            if limit == LIMIT {
                let Rooted::Returned(value) = outcome else {
                    return Err(outcome);
                };
                ctx.store().drop_cell(value).unwrap();
                assert!(ctx.live_size() > 0);
                // A ready read continues at its resume in the same step, so
                // the closure's second block is not a separate dispatch.
                expected.extend([(0, 1), (2, 0), (0, 2)]);
            } else {
                assert_eq!(outcome, Rooted::MemoryExhausted);
                assert_eq!(ctx.live_size(), 0);
            }
            assert_eq!(*trace.steps.borrow(), expected);
            assert_eq!(ctx.depth(), 0);
            assert_eq!(ctx.retained(), Ok(ctx.live_size()));
            assert_eq!(host.requests, 0);
        }
    }
    Ok(())
}

#[test]
fn reentry_is_a_defect_and_releases_the_interrupted_frames() {
    let mut program = diamond();
    program.functions[1].blocks[0].term = read(0, 0, 1);
    let code = Evaluator::new(&program).unwrap();
    for quota in [UNBOUNDED, 1] {
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
        let outcome = code.root(quota).unwrap().enter_in(&mut ctx);
        assert!(
            matches!(
                outcome,
                Rooted::Trap {
                    trap: vibra_ir::Trap::InvalidCheckedProgram,
                    ..
                }
            ),
            "{outcome:?}"
        );
        assert_eq!(ctx.depth(), 0);
        assert_eq!(ctx.retained(), Ok(0));
        assert_eq!(ctx.live_size(), 0);
    }
}
