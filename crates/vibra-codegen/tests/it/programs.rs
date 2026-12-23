//! Programs the tests emit: the foundation's proof cases, one program that
//! uses every instruction and terminator that has a native form, and entries
//! with parameters.

use vibra_diagnostics::ByteSpan;
use vibra_exec::{
    Block, BlockId, Callee, ConstId, Constant, EntryParam, FuncId, Function, GlobalId,
    Inst, ObjectKind, OriginId, Program, ReplyShape, ScalarClass, ScalarOp, Slot,
    Terminator, TypeInterner,
};
use vibra_ir::external::host::HostOp;
use vibra_ir::external::{CompilerIntrinsic, IntegerOp, IntegerType};
use vibra_ir::{
    EntityRef, FnType, IntentType, NamedTypes, Row, SourceOrigin, Trap, Type, TypeId,
};

pub fn scalar(dst: u32, bits: u64) -> Inst {
    Inst::Scalar {
        dst: Slot(dst),
        class: ScalarClass::I64,
        bits,
    }
}

pub fn op(dst: u32, op: ScalarOp, left: u32, right: u32) -> Inst {
    Inst::Op {
        dst: Slot(dst),
        op,
        args: vec![Slot(left), Slot(right)],
    }
}

pub fn drop(slot: u32) -> Inst {
    Inst::Drop { slot: Slot(slot) }
}

pub fn constant(dst: u32, constant: u32) -> Inst {
    Inst::Constant {
        dst: Slot(dst),
        constant: ConstId(constant),
    }
}

pub fn build(dst: u32, kind: ObjectKind, variant: u32, cells: &[u32]) -> Inst {
    Inst::Build {
        dst: Slot(dst),
        kind,
        variant,
        cells: cells.iter().copied().map(Slot).collect(),
    }
}

pub fn block(insts: Vec<Inst>, term: Terminator) -> Block {
    Block { insts, term }
}

pub fn ret(slot: u32) -> Terminator {
    Terminator::Return { value: Slot(slot) }
}

pub fn function(
    name: &str,
    params: u32,
    env: bool,
    slots: u32,
    blocks: Vec<Block>,
) -> Function {
    Function::new(name, params, env, slots, blocks)
}

pub fn origin(source: &str, start: usize, end: usize) -> SourceOrigin {
    SourceOrigin::new(source, ByteSpan::new(start, end))
}

pub fn program(functions: Vec<Function>) -> Program {
    Program::new(functions, FuncId(0))
}

fn hop(name: &str, other: u32) -> Function {
    function(
        name,
        1,
        true,
        7,
        vec![
            block(
                vec![scalar(2, 0), op(3, ScalarOp::I64Eq, 0, 2)],
                Terminator::Branch {
                    cond: Slot(3),
                    then_block: BlockId(1),
                    else_block: BlockId(2),
                },
            ),
            block(Vec::new(), ret(0)),
            block(
                vec![
                    scalar(4, 1),
                    op(5, ScalarOp::I64Sub, 0, 4),
                    Inst::Function {
                        dst: Slot(6),
                        function: FuncId(other),
                        captures: Vec::new(),
                    },
                ],
                Terminator::TailCall {
                    callee: Callee::Indirect(Slot(6), vibra_exec::OriginId::NONE),
                    args: vec![Slot(5)],
                },
            ),
        ],
    )
}

/// The M1 demo of the foundation: an indirect tail transfer between two
/// functions `rounds` times, then a trap or a return.
pub fn demo(rounds: u64, trap: bool) -> Program {
    let end = if trap {
        block(
            Vec::new(),
            Terminator::Trap {
                trap: Trap::InvalidHostValue,
                origin: OriginId(2),
            },
        )
    } else {
        block(Vec::new(), ret(2))
    };
    let main = function(
        "main",
        0,
        false,
        4,
        vec![
            block(
                vec![
                    Inst::Function {
                        dst: Slot(0),
                        function: FuncId(1),
                        captures: Vec::new(),
                    },
                    scalar(1, rounds),
                ],
                Terminator::Call {
                    callee: Callee::Indirect(Slot(0), vibra_exec::OriginId::NONE),
                    args: vec![Slot(1)],
                    dst: Slot(2),
                    resume: BlockId(1),
                },
            ),
            block(vec![drop(0)], Terminator::Jump(BlockId(2))),
            end,
        ],
    );
    program(vec![main, hop("even", 2), hop("odd", 1)]).with_origins(vec![
        origin("app/main.vib", 10, 11),
        origin("app/main.vib", 20, 21),
    ])
}

/// Non-tail recursion through a direct call.
pub fn deep(n: u64) -> Program {
    let main = function(
        "main",
        0,
        false,
        2,
        vec![
            block(
                vec![scalar(0, n)],
                Terminator::Call {
                    callee: Callee::Direct(FuncId(1)),
                    args: vec![Slot(0)],
                    dst: Slot(1),
                    resume: BlockId(1),
                },
            ),
            block(Vec::new(), ret(1)),
        ],
    );
    let count = function(
        "count",
        1,
        false,
        6,
        vec![
            block(
                vec![scalar(1, 0), op(2, ScalarOp::I64Eq, 0, 1)],
                Terminator::Branch {
                    cond: Slot(2),
                    then_block: BlockId(1),
                    else_block: BlockId(2),
                },
            ),
            block(Vec::new(), ret(1)),
            block(
                vec![scalar(3, 1), op(4, ScalarOp::I64Sub, 0, 3)],
                Terminator::Call {
                    callee: Callee::Direct(FuncId(1)),
                    args: vec![Slot(4)],
                    dst: Slot(4),
                    resume: BlockId(3),
                },
            ),
            block(vec![op(5, ScalarOp::I64Add, 4, 3)], ret(5)),
        ],
    );
    program(vec![main, count])
}

/// A program whose entry ends at once in `trap`, at the program's one origin.
pub fn trapping(trap: Trap) -> Program {
    program(vec![function(
        "main",
        0,
        false,
        0,
        vec![block(
            Vec::new(),
            Terminator::Trap {
                trap,
                origin: OriginId(1),
            },
        )],
    )])
    .with_origins(vec![origin("app/main.vib", 4, 9)])
}

/// A module value read twice, whose initializer builds a `str`.
pub fn module_value() -> Program {
    let read = |dst: u32, resume: u32| Terminator::Global {
        global: GlobalId(0),
        dst: Slot(dst),
        resume: BlockId(resume),
    };
    let main = function(
        "main",
        0,
        false,
        4,
        vec![
            block(Vec::new(), read(0, 1)),
            block(Vec::new(), read(1, 2)),
            block(
                vec![build(2, ObjectKind::Tuple, 0, &[0, 1]), scalar(3, 7)],
                ret(3),
            ),
        ],
    );
    let initializer = function(
        "greeting",
        0,
        false,
        2,
        vec![block(vec![constant(0, 0)], ret(0))],
    );
    program(vec![main, initializer])
        .with_globals(vec![FuncId(1)])
        .with_constants(vec![Constant::Str("init\n".to_owned())])
}

/// A program with every instruction and terminator that has a native form,
/// three kinds of constant, two sources, and a `Switch`.
pub fn everything() -> Program {
    let class = |dst: u32, class: ScalarClass, bits: u64| Inst::Scalar {
        dst: Slot(dst),
        class,
        bits,
    };
    let switch = |value: u32, targets: &[u32], default: u32| Terminator::Switch {
        value: Slot(value),
        targets: targets.iter().copied().map(BlockId).collect(),
        default: BlockId(default),
    };
    let tail_direct = |function: u32| Terminator::TailCall {
        callee: Callee::Direct(FuncId(function)),
        args: Vec::new(),
    };
    let main = function(
        "main",
        0,
        false,
        24,
        vec![
            // 0
            block(
                vec![
                    class(0, ScalarClass::I32, 1),
                    scalar(1, 2),
                    class(2, ScalarClass::F32, 3),
                    class(3, ScalarClass::F64, 4),
                    constant(4, 0),
                    constant(5, 1),
                    constant(6, 2),
                    Inst::Copy {
                        dst: Slot(7),
                        src: Slot(4),
                    },
                    Inst::Move {
                        dst: Slot(8),
                        src: Slot(5),
                    },
                    drop(8),
                    op(9, ScalarOp::I64Add, 1, 1),
                    op(10, ScalarOp::I64Sub, 1, 9),
                    op(11, ScalarOp::I64Eq, 1, 9),
                    op(12, ScalarOp::I64LtS, 1, 9),
                    build(13, ObjectKind::Tuple, 0, &[2, 3]),
                    Inst::Cell {
                        dst: Slot(14),
                        object: Slot(13),
                        index: 0,
                    },
                    build(15, ObjectKind::Enum, 1, &[0]),
                    Inst::Variant {
                        dst: Slot(16),
                        object: Slot(15),
                    },
                    build(17, ObjectKind::List, 0, &[9]),
                    build(18, ObjectKind::Record, 0, &[10]),
                    build(19, ObjectKind::Wrapper, 0, &[11]),
                    Inst::Function {
                        dst: Slot(21),
                        function: FuncId(2),
                        captures: Vec::new(),
                    },
                ],
                Terminator::Branch {
                    cond: Slot(16),
                    then_block: BlockId(1),
                    else_block: BlockId(2),
                },
            ),
            // 1
            block(Vec::new(), switch(16, &[3, 4], 5)),
            // 2
            block(Vec::new(), Terminator::Jump(BlockId(5))),
            // 3
            block(
                Vec::new(),
                Terminator::Call {
                    callee: Callee::Direct(FuncId(1)),
                    args: vec![Slot(1)],
                    dst: Slot(22),
                    resume: BlockId(6),
                },
            ),
            // 4
            block(
                Vec::new(),
                Terminator::Call {
                    callee: Callee::Indirect(Slot(21), vibra_exec::OriginId::NONE),
                    args: Vec::new(),
                    dst: Slot(22),
                    resume: BlockId(6),
                },
            ),
            // 5
            block(
                Vec::new(),
                Terminator::Global {
                    global: GlobalId(0),
                    dst: Slot(22),
                    resume: BlockId(6),
                },
            ),
            // 6
            block(Vec::new(), switch(16, &[7, 8, 10], 9)),
            // 7
            block(Vec::new(), tail_direct(4)),
            // 8
            block(Vec::new(), ret(22)),
            // 9
            block(
                Vec::new(),
                Terminator::Trap {
                    trap: Trap::InvalidHostValue,
                    origin: OriginId(2),
                },
            ),
            // 10
            block(
                Vec::new(),
                Terminator::TailCall {
                    callee: Callee::Indirect(Slot(21), vibra_exec::OriginId::NONE),
                    args: Vec::new(),
                },
            ),
        ],
    );
    let identity = function("identity", 1, false, 2, vec![block(Vec::new(), ret(0))]);
    let closure = function("closure", 0, true, 1, vec![block(Vec::new(), ret(0))]);
    let initializer = function(
        "initializer",
        0,
        false,
        1,
        vec![block(vec![class(0, ScalarClass::I32, 7)], ret(0))],
    );
    let leaf = function(
        "leaf",
        0,
        false,
        1,
        vec![block(vec![class(0, ScalarClass::I32, 0)], ret(0))],
    );
    program(vec![main, identity, closure, initializer, leaf])
        .with_globals(vec![FuncId(3)])
        .with_constants(vec![
            Constant::Str("hello \u{e9}".to_owned()),
            Constant::Bytes(vec![0, 255, 1]),
            Constant::Atom("ok".to_owned()),
        ])
        .with_origins(vec![
            origin("app/main.vib", 0, 5),
            origin("lib/util.vib", 7, 9),
        ])
}

/// The two rows of the `@compiler` registry the bridge runs.
pub const VALID_NAMES: CompilerIntrinsic = CompilerIntrinsic::FsValidNames;
pub const U8_EQUAL: CompilerIntrinsic =
    CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::Equal);

pub fn intrinsic(dst: u32, row: CompilerIntrinsic, args: &[u32]) -> Inst {
    Inst::Intrinsic {
        dst: Slot(dst),
        intrinsic: row,
        args: args.iter().copied().map(Slot).collect(),
        origin: OriginId::NONE,
    }
}

/// Both rows the bridge runs, with an intrinsic instruction at each position
/// of a block: alone between the call that resumes at its block and the call
/// that ends it (block 1), first (block 2), and last (block 3).
pub fn compiler_rows() -> Program {
    let byte = |dst: u32, bits: u64| Inst::Scalar {
        dst: Slot(dst),
        class: ScalarClass::I32,
        bits,
    };
    let call = |dst: u32, resume: u32| Terminator::Call {
        callee: Callee::Direct(FuncId(1)),
        args: Vec::new(),
        dst: Slot(dst),
        resume: BlockId(resume),
    };
    let main = function(
        "main",
        0,
        false,
        10,
        vec![
            block(vec![byte(0, 7), byte(1, 7)], call(2, 1)),
            block(vec![intrinsic(3, U8_EQUAL, &[0, 1])], call(4, 2)),
            block(
                vec![
                    intrinsic(5, U8_EQUAL, &[1, 0]),
                    constant(6, 0),
                    build(7, ObjectKind::List, 0, &[6]),
                ],
                Terminator::Jump(BlockId(3)),
            ),
            block(vec![scalar(8, 0), intrinsic(9, VALID_NAMES, &[7])], ret(9)),
        ],
    );
    let unit = function("unit", 0, false, 1, vec![block(vec![scalar(0, 0)], ret(0))]);
    program(vec![main, unit]).with_constants(vec![Constant::Str("main.vib".to_owned())])
}

fn required(leaf: &str) -> EntryParam {
    EntryParam {
        leaf: leaf.to_owned(),
        optional: None,
    }
}

fn optional(leaf: &str, some: u32, none: u32) -> EntryParam {
    EntryParam {
        leaf: leaf.to_owned(),
        optional: Some((some, none)),
    }
}

/// An `ExitCode` of `code` in `dst`, through the slot before it: the wrapper
/// of a `U8`.
fn exit_code(dst: u32, code: u64) -> [Inst; 2] {
    let byte = Inst::Scalar {
        dst: Slot(dst - 1),
        class: ScalarClass::I32,
        bits: code,
    };
    [byte, build(dst, ObjectKind::Wrapper, 0, &[dst - 1])]
}

/// An entry of one required leaf: it passes its grant to a call that returns
/// it, releases it, and returns the `ExitCode` 4.
pub fn entry_required() -> Program {
    let [byte, wrapper] = exit_code(3, 4);
    let main = function(
        "main",
        1,
        false,
        4,
        vec![
            block(
                Vec::new(),
                Terminator::Call {
                    callee: Callee::Direct(FuncId(1)),
                    args: vec![Slot(0)],
                    dst: Slot(1),
                    resume: BlockId(1),
                },
            ),
            block(vec![drop(1), byte, wrapper], ret(3)),
        ],
    );
    let pass = function("pass", 1, false, 1, vec![block(Vec::new(), ret(0))]);
    program(vec![main, pass]).with_entry_params(vec![required("@dir")])
}

/// An entry of one optional leaf, whose `Option` has `some` as variant 1 and
/// `none` as variant 0: it returns the `ExitCode` 1 in the branch of `some`
/// and 2 in the branch of `none`.
pub fn entry_optional() -> Program {
    let answer = |code: u64| {
        let [byte, wrapper] = exit_code(3, code);
        block(vec![byte, wrapper], ret(3))
    };
    let main = function(
        "main",
        1,
        false,
        4,
        vec![
            block(
                vec![Inst::Variant {
                    dst: Slot(1),
                    object: Slot(0),
                }],
                Terminator::Switch {
                    value: Slot(1),
                    targets: vec![BlockId(2), BlockId(1)],
                    default: BlockId(2),
                },
            ),
            answer(1),
            answer(2),
        ],
    );
    program(vec![main]).with_entry_params(vec![optional("@log", 1, 0)])
}

/// An entry of two leaves, `first` and `second`, the second optional: it
/// releases both and returns the `ExitCode` 0. Its frame has four slots, of
/// which the first two are the parameters.
pub fn entry_of_two_leaves(first: &str, second: (&str, u32, u32)) -> Program {
    let [byte, wrapper] = exit_code(3, 0);
    let main = function(
        "main",
        2,
        false,
        4,
        vec![block(vec![drop(1), drop(0), byte, wrapper], ret(3))],
    );
    let (leaf, some, none) = second;
    program(vec![main])
        .with_entry_params(vec![required(first), optional(leaf, some, none)])
}

/// An entry of the parameters `leaves`: it releases each and returns the
/// `ExitCode` 0.
pub fn entry_that_returns(leaves: Vec<EntryParam>) -> Program {
    let params = u32::try_from(leaves.len()).expect("small");
    let mut insts = (0..params).map(drop).collect::<Vec<_>>();
    insts.extend(exit_code(params + 1, 0));
    let body = vec![block(insts, ret(params + 1))];
    program(vec![function("main", params, false, params + 2, body)])
        .with_entry_params(leaves)
}

/// The entry of two leaves the suite emits.
pub fn entry_two() -> Program {
    entry_of_two_leaves("@dir", ("@log", 1, 0))
}

fn plan(dst: u32, function: u32, captures: &[u32]) -> Inst {
    Inst::Plan {
        dst: Slot(dst),
        function: FuncId(function),
        captures: captures.iter().copied().map(Slot).collect(),
    }
}

/// An `await` of the plan in `plan` at `origin`: in tail position, or with the
/// slot of its result and the block that goes on.
fn awaiting(plan: u32, origin: u32, next: Option<(u32, u32)>) -> Terminator {
    let callee = Callee::Plan {
        plan: Slot(plan),
        origin: OriginId(origin),
    };
    let args = Vec::new();
    match next {
        Some((dst, resume)) => Terminator::Call {
            callee,
            args,
            dst: Slot(dst),
            resume: BlockId(resume),
        },
        None => Terminator::TailCall { callee, args },
    }
}

/// Plans at each position: built over no capture and over two, and released
/// without an `await`; awaited once, then again after a call of a function;
/// captured by a plan that awaits it in tail position; and awaited in tail
/// position by the entry. Each `await` of the entry but the last is in the
/// middle of a body: instructions come before it and after it.
pub fn plans() -> Program {
    let main = function(
        "main",
        0,
        false,
        6,
        vec![
            block(
                vec![
                    Inst::Scalar {
                        dst: Slot(0),
                        class: ScalarClass::I32,
                        bits: 7,
                    },
                    constant(1, 0),
                    plan(2, 1, &[0, 1]),
                    plan(3, 4, &[]),
                    drop(3),
                ],
                awaiting(2, 1, Some((4, 1))),
            ),
            block(
                vec![drop(4)],
                Terminator::Call {
                    callee: Callee::Direct(FuncId(3)),
                    args: Vec::new(),
                    dst: Slot(5),
                    resume: BlockId(2),
                },
            ),
            block(vec![drop(5)], awaiting(2, 2, Some((4, 3)))),
            block(
                vec![drop(4), plan(3, 2, &[2])],
                awaiting(3, 1, Some((5, 4))),
            ),
            block(
                vec![drop(5), drop(3), plan(3, 4, &[])],
                awaiting(3, 2, None),
            ),
        ],
    );
    let leaf = function(
        "leaf",
        2,
        false,
        3,
        vec![block(vec![build(2, ObjectKind::Wrapper, 0, &[0])], ret(2))],
    );
    let outer = function(
        "outer",
        1,
        false,
        1,
        vec![block(Vec::new(), awaiting(0, 2, None))],
    );
    let unit = function("unit", 0, false, 1, vec![block(vec![scalar(0, 0)], ret(0))]);
    let last = function(
        "last",
        0,
        false,
        2,
        vec![block(exit_code(1, 4).to_vec(), ret(1))],
    );
    program(vec![main, leaf, outer, unit, last])
        .with_constants(vec![Constant::Str("held".to_owned())])
        .with_origins(vec![
            origin("app/main.vib", 10, 11),
            origin("app/main.vib", 20, 21),
        ])
}

/// A host transfer of `op`. `indices` is `Result.ok`, `Result.err`, and the
/// index of the first case of the error type in the registry's order, from
/// which the others count up, or down when `down`.
fn host(
    op: HostOp,
    args: &[u32],
    (ok, err): (u32, u32),
    down: bool,
    (dst, resume): (u32, u32),
) -> Terminator {
    let cases = op.row().error.cases();
    let last = u32::try_from(cases.len()).expect("small") - 1;
    let mut indexed = cases
        .into_iter()
        .zip(0..)
        .map(|(case, index)| (case, if down { last - index } else { index }))
        .collect::<Vec<_>>();
    // The program may state the cases in any order.
    indexed.reverse();
    Terminator::Host {
        op,
        grant: Slot(0),
        args: args.iter().copied().map(Slot).collect(),
        shape: ReplyShape {
            ok,
            err,
            cases: indexed,
        },
        dst: Slot(dst),
        resume: BlockId(resume),
    }
}

/// Host transfers at each position: two operations with one shape, one
/// operation with two shapes, an operation with no operand, and one in a
/// function that is not the entry. Instructions come before some and after
/// some.
pub fn host_transfers() -> Program {
    let main = function(
        "main",
        1,
        false,
        8,
        vec![
            block(
                vec![
                    constant(1, 0),
                    build(1, ObjectKind::List, 0, &[1]),
                    build(1, ObjectKind::Wrapper, 0, &[1]),
                    constant(2, 0),
                ],
                host(HostOp::FsReadText, &[1], (1, 0), true, (3, 1)),
            ),
            block(
                Vec::new(),
                host(HostOp::FsWriteText, &[1, 2], (1, 0), true, (4, 2)),
            ),
            block(
                vec![drop(3)],
                host(HostOp::FsReadText, &[1], (0, 1), false, (3, 3)),
            ),
            block(
                Vec::new(),
                host(HostOp::EnvReadArgs, &[], (0, 1), false, (5, 4)),
            ),
            block(exit_code(7, 0).to_vec(), ret(7)),
        ],
    );
    let bytes = function(
        "bytes",
        1,
        false,
        3,
        vec![
            block(
                vec![scalar(1, 4)],
                host(HostOp::RandomGenerateBytes, &[1], (1, 0), true, (2, 1)),
            ),
            block(Vec::new(), ret(2)),
        ],
    );
    program(vec![main, bytes])
        .with_constants(vec![Constant::Str("a.txt".to_owned())])
        .with_entry_params(vec![required("@notes")])
}

/// The programs the determinism and object-shape tests use.
/// The demo with a type table: a node of every kind of head, a parameter,
/// and a type named twice, which is one node.
pub fn typed() -> Program {
    let entity = |path: &str, digit: char| {
        let seed = format!("sha256:{}", digit.to_string().repeat(64));
        EntityRef::new(path, seed).expect("an entity")
    };
    let text = Type::Declared(TypeId::from(entity("std.str.Str", '1')), Vec::new());
    let option = |of: Type| {
        Type::Declared(TypeId::from(entity("std.option.Option", '2')), vec![of])
    };
    let lists = Type::list(Type::I32);
    let types = [
        Type::Tuple(vec![lists.clone(), lists]),
        Type::record([("a".to_owned(), Type::U8), ("b".to_owned(), text.clone())])
            .expect("a record"),
        option(Type::I32),
        option(Type::list(Type::Binder(1))),
        Type::Interface(
            TypeId::from(entity("std.iter.Iter", '3')),
            Vec::new(),
            NamedTypes::new([("Item".to_owned(), text)]).expect("one name"),
        ),
        Type::function(FnType::new(vec![Type::I32], Type::F64)),
        Type::Intent(Box::new(IntentType {
            result: Type::Void,
            effects: Row::new([entity("std.io.Io", '4')]).expect("a row"),
        })),
        Type::AtomSingleton("a".to_owned()),
        Type::Tuple(Vec::new()),
    ];
    let mut interner = TypeInterner::new();
    for ty in &types {
        interner.intern(ty).expect("a type of the table");
    }
    let (nodes, heads) = interner.finish();
    demo(3, false).with_types(nodes, heads)
}

pub fn all() -> Vec<(&'static str, Program)> {
    vec![
        ("typed", typed()),
        ("demo", demo(1000, false)),
        ("demo-trap", demo(3, true)),
        ("deep", deep(100)),
        ("module-value", module_value()),
        ("everything", everything()),
        ("compiler-rows", compiler_rows()),
        ("entry-required", entry_required()),
        ("entry-optional", entry_optional()),
        ("entry-two", entry_two()),
        ("plans", plans()),
        ("host-transfers", host_transfers()),
    ]
}

/// A program with an intrinsic whose row the bridge does not run, which the
/// generator refuses.
pub fn with_intrinsic() -> Program {
    program(vec![function(
        "main",
        0,
        false,
        2,
        vec![block(
            vec![
                constant(0, 0),
                intrinsic(1, CompilerIntrinsic::DictFromList, &[0]),
            ],
            ret(1),
        )],
    )])
    .with_constants(vec![Constant::Str("x".to_owned())])
}
