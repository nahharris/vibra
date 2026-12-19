//! Hand-built execution IR and frame probes shared by the stepper tests
//! and the conformance comparison with the interpreter.

use std::cell::RefCell;

use vibra_diagnostics::ByteSpan;
use vibra_exec::{
    Block, BlockId, Callee, ConstId, Constant, FuncId, Function, Inst, ObjectKind,
    OriginId, Program, ScalarClass, Slot, Terminator,
};
use vibra_ir::authority::{
    Entered, Entry, GrantToken, HostCompletion, HostContext, HostFault, HostRequest,
    Issued, NarrowRequest, Narrowed, Receipt,
};
use vibra_ir::external::host::TestWorldOp;
use vibra_ir::{SourceOrigin, Value};
use vibra_nexus::{Code, Context, Invocation, Step};
use vibra_nexus_eval::Evaluator;

pub(super) const MIB: u64 = 1024 * 1024;
/// The limit the conformance runner gives every instance.
pub(super) const LIMIT: u64 = 64 * MIB;

pub(super) fn drop(slot: u32) -> Inst {
    Inst::Drop { slot: Slot(slot) }
}

pub(super) fn block(insts: Vec<Inst>, term: Terminator) -> Block {
    Block { insts, term }
}

pub(super) fn ret(slot: u32) -> Terminator {
    Terminator::Return { value: Slot(slot) }
}

pub(super) fn function(
    name: &str,
    params: u32,
    env: bool,
    slots: u32,
    blocks: Vec<Block>,
) -> Function {
    Function::new(name, params, env, slots, blocks)
}

pub(super) fn origin(start: usize) -> SourceOrigin {
    SourceOrigin::new("app/main.vib", ByteSpan::new(start, start + 1))
}

/// A host that grants nothing: it counts each request and answers it with a
/// fault.
#[derive(Default)]
pub(super) struct Refusing {
    pub(super) requests: u32,
}

impl Refusing {
    fn fault<T>(&mut self) -> Result<T, HostFault> {
        self.requests += 1;
        Err(HostFault::InvalidHostValue(
            "the proof cases have no host".to_owned(),
        ))
    }
}

impl HostContext for Refusing {
    fn host(&mut self, _: HostRequest<'_>) -> Result<HostCompletion, HostFault> {
        self.fault()
    }

    fn commit(&mut self, _: Receipt) -> Result<(), HostFault> {
        self.fault()
    }

    fn narrow(&mut self, _: NarrowRequest<'_>) -> Result<Narrowed, HostFault> {
        self.fault()
    }

    fn test_world(
        &mut self,
        _: TestWorldOp,
        _: GrantToken,
        _: &[Value],
        _: u64,
    ) -> Result<Issued, HostFault> {
        self.fault()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Position {
    Once,
    Twice,
    Tail,
    Nested,
    NestedTail,
    Between,
}

pub(super) const POSITIONS: [Position; 6] = [
    Position::Once,
    Position::Twice,
    Position::Tail,
    Position::Nested,
    Position::NestedTail,
    Position::Between,
];

pub(super) fn plan(dst: u32, function: u32, captures: &[u32]) -> Inst {
    Inst::Plan {
        dst: Slot(dst),
        function: FuncId(function),
        captures: captures.iter().copied().map(Slot).collect(),
    }
}

pub(super) fn await_at(slot: u32, origin: u32, next: Option<(u32, u32)>) -> Terminator {
    let callee = Callee::Plan {
        plan: Slot(slot),
        origin: OriginId(origin),
    };
    match next {
        Some((dst, resume)) => Terminator::Call {
            callee,
            args: vec![],
            dst: Slot(dst),
            resume: BlockId(resume),
        },
        None => Terminator::TailCall {
            callee,
            args: vec![],
        },
    }
}

pub(super) fn byte(slot: u32, bits: u64) -> Inst {
    Inst::Scalar {
        dst: Slot(slot),
        class: ScalarClass::I32,
        bits,
    }
}

pub(super) fn wrap(slot: u32, src: u32) -> Inst {
    Inst::Build {
        dst: Slot(slot),
        kind: ObjectKind::Wrapper,
        variant: 0,
        cells: vec![Slot(src)],
    }
}

/// The leaf receives a scalar and a reference. The outer procedure
/// receives the leaf plan itself, and awaits it either way.
fn program(position: Position) -> Program {
    use Position::*;
    let mut build = vec![
        byte(0, 7),
        Inst::Constant {
            dst: Slot(1),
            constant: ConstId(0),
        },
        plan(2, 1, &[0, 1]),
    ];
    let mut blocks = Vec::new();
    match position {
        Tail => blocks.push(block(build, await_at(2, 1, None))),
        Once | Nested | NestedTail => {
            let slot = if position == Once {
                2
            } else {
                build.push(plan(3, 2, &[2]));
                3
            };
            blocks.push(block(build, await_at(slot, 1, Some((0, 1)))));
            blocks.push(block(vec![], ret(0)));
        }
        Twice | Between => {
            blocks.push(block(build, await_at(2, 1, Some((0, 1)))));
            let resume = if position == Between {
                blocks.push(block(
                    vec![],
                    Terminator::Call {
                        callee: Callee::Direct(FuncId(3)),
                        args: vec![Slot(0)],
                        dst: Slot(0),
                        resume: BlockId(2),
                    },
                ));
                3
            } else {
                2
            };
            blocks.push(block(vec![drop(0)], await_at(2, 2, Some((0, resume)))));
            blocks.push(block(vec![], ret(0)));
        }
    }
    let outer = if position == NestedTail {
        vec![block(vec![], await_at(0, 2, None))]
    } else {
        vec![
            block(vec![], await_at(0, 2, Some((1, 1)))),
            block(vec![], ret(1)),
        ]
    };
    Program::new(
        vec![
            function("entry", 0, false, 4, blocks),
            function("leaf", 2, false, 3, vec![block(vec![wrap(2, 0)], ret(2))]),
            function("outer", 1, false, 2, outer),
            function("between", 1, false, 1, vec![block(vec![], ret(0))]),
        ],
        FuncId(0),
    )
    .with_constants(vec![Constant::Str("held".to_owned())])
    .with_origins(vec![origin(10), origin(20)])
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Visit {
    pub(super) function: u32,
    pub(super) invocation: Invocation,
    pub(super) depth: usize,
}

struct Probe<'p> {
    evaluator: Evaluator<'p>,
    visits: RefCell<Vec<Visit>>,
}

impl Code for Probe<'_> {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        if ctx.resume() == Ok(0) {
            self.visits.borrow_mut().push(Visit {
                function: ctx.function().unwrap(),
                invocation: ctx.invocation().unwrap(),
                depth: ctx.depth(),
            });
        }
        self.evaluator.step(ctx)
    }
}

pub(super) fn visits(position: Position, quota: u64, first: u64) -> Vec<Visit> {
    let program = program(position);
    let evaluator = Evaluator::new(&program).unwrap();
    let probe = Probe {
        evaluator: evaluator.clone(),
        visits: RefCell::default(),
    };
    let mut entry = evaluator.entry(&[], quota, LIMIT);
    entry.code = &probe;
    let mut host = Refusing::default();
    assert_eq!(entry.enter(&[], first, &mut host), Ok(Entered::Returned(7)));
    assert_eq!(host.requests, 0);
    probe.visits.into_inner()
}

pub(super) fn pairs(position: Position, quota: u64) -> Vec<(u64, Option<u64>)> {
    visits(position, quota, 1)
        .iter()
        .map(|v| (v.invocation.ordinal, v.invocation.parent))
        .collect()
}
