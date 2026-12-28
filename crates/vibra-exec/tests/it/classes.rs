//! V4 over the paths a value takes between the place that gives it its class
//! and the place that uses it: the joins of control flow, the calls that
//! answer a parameter, and the plans that wait between the two.

use vibra_exec::{
    BlockId, Callee, ConstId, Constant, EntryParam, ExpectedClass, FuncId, Function,
    Inst, ObjectKind, OriginId, Program, ScalarClass, ScalarOp, Slot, Terminator,
    TypeForm, TypeNode, TypeRef, ValueClass, VerifyError, VerifyErrorKind, verify,
};
use vibra_ir::external::CompilerIntrinsic;

use super::{block, entry, function, program, ret, scalar};

const INT64: ExpectedClass = ExpectedClass::Scalar(ScalarClass::I64);

fn int32(dst: u32, bits: u64) -> Inst {
    Inst::Scalar {
        dst: Slot(dst),
        class: ScalarClass::I32,
        bits,
    }
}

fn tuple(dst: u32) -> Inst {
    Inst::Build {
        dst: Slot(dst),
        kind: ObjectKind::Tuple,
        variant: 0,
        cells: Vec::new(),
    }
}

fn copy(dst: u32, src: u32) -> Inst {
    Inst::Copy {
        dst: Slot(dst),
        src: Slot(src),
    }
}

fn plan(dst: u32, function: u32, captures: &[u32]) -> Inst {
    Inst::Plan {
        dst: Slot(dst),
        function: FuncId(function),
        captures: captures.iter().copied().map(Slot).collect(),
    }
}

fn direct(function: u32) -> Callee {
    Callee::Direct(FuncId(function))
}

fn awaits(plan: u32) -> Callee {
    Callee::Plan {
        plan: Slot(plan),
        origin: OriginId::NONE,
    }
}

fn call(callee: Callee, args: &[u32], dst: u32, resume: u32) -> Terminator {
    Terminator::Call {
        callee,
        args: args.iter().copied().map(Slot).collect(),
        dst: Slot(dst),
        resume: BlockId(resume),
    }
}

fn tail(callee: Callee, args: &[u32]) -> Terminator {
    Terminator::TailCall {
        callee,
        args: args.iter().copied().map(Slot).collect(),
    }
}

fn branch(cond: u32, then_block: u32, else_block: u32) -> Terminator {
    Terminator::Branch {
        cond: Slot(cond),
        then_block: BlockId(then_block),
        else_block: BlockId(else_block),
    }
}

/// A use of a slot that states a class, as the end of a function: the blocks
/// from `at` on, of which the first reads `slot` and writes `spare`.
#[derive(Clone, Copy, Debug)]
enum Use {
    Branch,
    Switch,
    Add,
}

impl Use {
    const ALL: [Self; 3] = [Self::Branch, Self::Switch, Self::Add];

    const fn expected(self) -> ExpectedClass {
        match self {
            Self::Branch | Self::Switch => ExpectedClass::IntScalar,
            Self::Add => INT64,
        }
    }

    fn blocks(self, at: u32, slot: u32, spare: u32) -> Vec<vibra_exec::Block> {
        let term = match self {
            Self::Branch => branch(slot, at + 1, at + 1),
            Self::Switch => Terminator::Switch {
                value: Slot(slot),
                targets: vec![BlockId(at + 1)],
                default: BlockId(at + 1),
            },
            Self::Add => {
                let sum = Inst::Op {
                    dst: Slot(spare),
                    op: ScalarOp::I64Add,
                    args: vec![Slot(slot), Slot(slot)],
                };
                return vec![block(vec![sum], ret(spare))];
            }
        };
        vec![
            block(Vec::new(), term),
            block(vec![scalar(spare, 4)], ret(spare)),
        ]
    }
}

/// Where a call passes a wrong value: the error at the argument.
fn mismatch(
    function: u32,
    block: u32,
    slot: u32,
    expected: ExpectedClass,
) -> Result<(), VerifyError> {
    Err(VerifyError {
        function: Some(FuncId(function)),
        block: Some(BlockId(block)),
        kind: VerifyErrorKind::ClassMismatch {
            slot: Slot(slot),
            expected,
            found: ValueClass::Ref,
        },
    })
}

/// `f(p flag)`: one arm copies `p` to slot 2, the other writes an `I64` there,
/// and the join uses slot 2.
fn joins_its_parameter(use_: Use) -> Function {
    let mut blocks = vec![
        block(Vec::new(), branch(1, 1, 2)),
        block(vec![copy(2, 0)], Terminator::Jump(BlockId(3))),
        block(vec![scalar(2, 1)], Terminator::Jump(BlockId(3))),
    ];
    blocks.extend(use_.blocks(3, 2, 3));
    function(2, false, 4, blocks)
}

/// `main`, which calls function 1 over `value` in slot 0 and the flag.
fn passes(value: Inst, callee: Function) -> Program {
    program(vec![
        function(
            0,
            false,
            3,
            vec![
                block(vec![value, int32(1, 1)], call(direct(1), &[0, 1], 2, 1)),
                block(Vec::new(), ret(2)),
            ],
        ),
        callee,
    ])
}

#[test]
fn a_parameter_keeps_its_class_at_a_join() {
    for use_ in Use::ALL {
        let callee = || joins_its_parameter(use_);
        assert_eq!(verify(&passes(scalar(0, 1), callee())), Ok(()), "{use_:?}");
        assert_eq!(
            verify(&passes(tuple(0), callee())),
            mismatch(0, 0, 0, use_.expected()),
            "{use_:?}"
        );
    }
}

#[test]
fn every_parameter_that_reaches_a_join_is_held_to_its_use() {
    // One arm copies the first parameter, the other the second.
    let picks = || {
        let mut blocks = vec![
            block(Vec::new(), branch(2, 1, 2)),
            block(vec![copy(3, 0)], Terminator::Jump(BlockId(3))),
            block(vec![copy(3, 1)], Terminator::Jump(BlockId(3))),
        ];
        blocks.extend(Use::Add.blocks(3, 3, 4));
        function(3, false, 5, blocks)
    };
    let calls = |first: Inst, second: Inst| {
        let main = function(
            0,
            false,
            4,
            vec![
                block(
                    vec![first, second, int32(2, 1)],
                    call(direct(1), &[0, 1, 2], 3, 1),
                ),
                block(Vec::new(), ret(3)),
            ],
        );
        program(vec![main, picks()])
    };
    assert_eq!(verify(&calls(scalar(0, 1), scalar(1, 2))), Ok(()));
    assert_eq!(
        verify(&calls(tuple(0), scalar(1, 2))),
        mismatch(0, 0, 0, INT64)
    );
    assert_eq!(
        verify(&calls(scalar(0, 1), tuple(1))),
        mismatch(0, 0, 1, INT64)
    );
}

#[test]
fn a_parameter_that_joins_in_a_loop_is_held_to_its_use() {
    // Slot 2 is an `I64` on the first round and the parameter on the next, so
    // its use in block 1 is checked again once the second path reaches it.
    let callee = || {
        function(
            2,
            false,
            4,
            vec![
                block(vec![scalar(2, 1)], Terminator::Jump(BlockId(1))),
                block(Vec::new(), branch(2, 2, 3)),
                block(
                    vec![Inst::Drop { slot: Slot(2) }, copy(2, 0)],
                    Terminator::Jump(BlockId(1)),
                ),
                block(vec![scalar(3, 4)], ret(3)),
            ],
        )
    };
    assert_eq!(verify(&passes(scalar(0, 1), callee())), Ok(()));
    assert_eq!(
        verify(&passes(tuple(0), callee())),
        mismatch(0, 0, 0, ExpectedClass::IntScalar)
    );
}

/// The functions that answer their first parameter, by the way they do it.
/// Each is function 1 of a program, beside the functions it needs, and takes
/// a value and an `I32`.
fn pass_through() -> Vec<(&'static str, Vec<Function>)> {
    let returns = || function(2, false, 2, vec![block(Vec::new(), ret(0))]);
    vec![
        ("returned", vec![returns()]),
        (
            "joined with itself and returned",
            vec![function(
                2,
                false,
                3,
                vec![
                    block(Vec::new(), branch(1, 1, 2)),
                    block(vec![copy(2, 0)], Terminator::Jump(BlockId(3))),
                    block(vec![copy(2, 0)], Terminator::Jump(BlockId(3))),
                    block(Vec::new(), ret(2)),
                ],
            )],
        ),
        (
            "answered by a call",
            vec![
                function(
                    2,
                    false,
                    3,
                    vec![
                        block(Vec::new(), call(direct(2), &[0, 1], 2, 1)),
                        block(Vec::new(), ret(2)),
                    ],
                ),
                returns(),
            ],
        ),
        (
            "answered by a tail call",
            vec![
                function(
                    2,
                    false,
                    2,
                    vec![block(Vec::new(), tail(direct(2), &[0, 1]))],
                ),
                returns(),
            ],
        ),
        (
            "answered by a recursion",
            vec![function(
                2,
                false,
                3,
                vec![
                    block(vec![copy(2, 1)], branch(1, 1, 2)),
                    block(Vec::new(), tail(direct(1), &[0, 2])),
                    block(Vec::new(), ret(0)),
                ],
            )],
        ),
        (
            "answered by two functions that call each other",
            vec![
                function(
                    2,
                    false,
                    2,
                    vec![block(Vec::new(), tail(direct(2), &[0, 1]))],
                ),
                function(
                    2,
                    false,
                    3,
                    vec![
                        block(vec![copy(2, 1)], branch(1, 1, 2)),
                        block(Vec::new(), tail(direct(1), &[0, 2])),
                        block(Vec::new(), ret(0)),
                    ],
                ),
            ],
        ),
        (
            "answered by an await",
            vec![
                function(
                    2,
                    false,
                    4,
                    vec![
                        block(vec![plan(2, 2, &[0, 1])], call(awaits(2), &[], 3, 1)),
                        block(Vec::new(), ret(3)),
                    ],
                ),
                returns(),
            ],
        ),
        (
            "answered by an await in tail position",
            vec![
                function(
                    2,
                    false,
                    3,
                    vec![block(vec![plan(2, 2, &[0, 1])], tail(awaits(2), &[]))],
                ),
                returns(),
            ],
        ),
    ]
}

/// The ways `main` gets the answer of function 1 over slots 0 and 1 into slot
/// 2: a call, and an `await` of a plan.
fn answers() -> [(&'static str, Vec<Inst>, Terminator); 2] {
    [
        ("called", Vec::new(), call(direct(1), &[0, 1], 2, 1)),
        (
            "awaited",
            vec![plan(3, 1, &[0, 1])],
            call(awaits(3), &[], 2, 1),
        ),
    ]
}

#[test]
fn an_answered_parameter_has_the_class_of_its_argument() {
    for (how, functions) in pass_through() {
        for (way, insts, term) in answers() {
            for use_ in Use::ALL {
                let uses_the_answer_of = |value: Inst| {
                    let mut first = vec![value, int32(1, 0)];
                    first.extend(insts.clone());
                    let mut blocks = vec![block(first, term.clone())];
                    blocks.extend(use_.blocks(1, 2, 4));
                    let mut all = vec![function(0, false, 5, blocks)];
                    all.extend(functions.clone());
                    program(all)
                };
                let accepted = uses_the_answer_of(scalar(0, 1));
                assert_eq!(verify(&accepted), Ok(()), "{how}, {way}:\n{accepted}");
                let rejected = uses_the_answer_of(tuple(0));
                assert_eq!(
                    verify(&rejected),
                    mismatch(0, 1, 2, use_.expected()),
                    "{how}, {way}:\n{rejected}"
                );
            }
        }
    }
}

#[test]
fn a_late_global_answer_flows_back_through_waiting_callers_in_order() {
    let reader = || {
        let mut blocks = vec![block(Vec::new(), call(direct(2), &[], 0, 1))];
        blocks.extend(Use::Branch.blocks(1, 0, 1));
        function(0, false, 2, blocks)
    };
    // Both readers become invalid only after several rounds. The lower
    // index must still report first, even with a global in the chain.
    let make = |answer| {
        program(vec![
            reader(),
            reader(),
            function(0, false, 1, vec![block(vec![], tail(direct(3), &[]))]),
            function(
                0,
                false,
                1,
                vec![
                    block(
                        vec![],
                        Terminator::Global {
                            global: vibra_exec::GlobalId(0),
                            dst: Slot(0),
                            resume: BlockId(1),
                        },
                    ),
                    block(vec![], ret(0)),
                ],
            ),
            function(0, false, 1, vec![block(vec![answer], ret(0))]),
        ])
        .with_globals(vec![FuncId(4)])
    };
    assert_eq!(verify(&make(int32(0, 1))), Ok(()));
    assert_eq!(
        verify(&make(tuple(0))),
        mismatch(0, 1, 0, ExpectedClass::IntScalar)
    );
}

#[test]
fn a_tail_call_answers_what_its_callee_returns() {
    // Function 1 returns nothing of its own: the tuple is function 2's.
    let uses = |answer: Inst, term: Terminator| {
        let mut blocks = vec![block(Vec::new(), call(direct(1), &[], 0, 1))];
        blocks.extend(Use::Branch.blocks(1, 0, 1));
        let insts = match &term {
            Terminator::TailCall {
                callee: Callee::Plan { .. },
                ..
            } => vec![plan(0, 2, &[])],
            _ => Vec::new(),
        };
        program(vec![
            function(0, false, 2, blocks),
            function(0, false, 1, vec![block(insts, term)]),
            function(0, false, 1, vec![block(vec![answer], ret(0))]),
        ])
    };
    for term in [tail(direct(2), &[]), tail(awaits(0), &[])] {
        assert_eq!(verify(&uses(int32(0, 1), term.clone())), Ok(()));
        assert_eq!(
            verify(&uses(tuple(0), term)),
            mismatch(0, 1, 0, ExpectedClass::IntScalar)
        );
    }
}

#[test]
fn a_plan_keeps_the_class_of_its_answer_on_its_way_to_the_await() {
    // Function 1 answers its operand. The plan over it is copied, built on
    // either side of a join, passed to the function that awaits it, or
    // returned by the one that built it.
    let identity = || function(1, false, 1, vec![block(Vec::new(), ret(0))]);
    let int = ExpectedClass::IntScalar;

    let copied = |value: Inst| {
        let mut blocks = vec![block(
            vec![value, plan(1, 1, &[0]), copy(2, 1)],
            call(awaits(2), &[], 3, 1),
        )];
        blocks.extend(Use::Branch.blocks(1, 3, 4));
        program(vec![function(0, false, 5, blocks), identity()])
    };
    assert_eq!(verify(&copied(scalar(0, 1))), Ok(()));
    assert_eq!(verify(&copied(tuple(0))), mismatch(0, 1, 3, int));

    let joined = |value: Inst| {
        let mut blocks = vec![
            block(vec![int32(0, 1)], branch(0, 1, 2)),
            block(
                vec![int32(1, 1), plan(2, 1, &[1])],
                Terminator::Jump(BlockId(3)),
            ),
            block(vec![value, plan(2, 1, &[1])], Terminator::Jump(BlockId(3))),
            block(Vec::new(), call(awaits(2), &[], 3, 4)),
        ];
        blocks.extend(Use::Branch.blocks(4, 3, 4));
        program(vec![function(0, false, 5, blocks), identity()])
    };
    assert_eq!(verify(&joined(int32(1, 1))), Ok(()));
    assert_eq!(verify(&joined(tuple(1))), mismatch(0, 4, 3, int));

    let passed = |value: Inst| {
        let mut awaiting = vec![block(Vec::new(), call(awaits(0), &[], 1, 1))];
        awaiting.extend(Use::Branch.blocks(1, 1, 2));
        program(vec![
            function(
                0,
                false,
                2,
                vec![block(vec![value, plan(1, 1, &[0])], tail(direct(2), &[1]))],
            ),
            identity(),
            function(1, false, 3, awaiting),
        ])
    };
    assert_eq!(verify(&passed(scalar(0, 1))), Ok(()));
    assert_eq!(verify(&passed(tuple(0))), mismatch(0, 0, 1, int));

    let returned = |value: Inst| {
        let mut blocks = vec![
            block(vec![value], call(direct(2), &[0], 1, 1)),
            block(Vec::new(), call(awaits(1), &[], 2, 2)),
        ];
        blocks.extend(Use::Branch.blocks(2, 2, 3));
        program(vec![
            function(0, false, 4, blocks),
            identity(),
            function(1, false, 2, vec![block(vec![plan(1, 1, &[0])], ret(1))]),
        ])
    };
    assert_eq!(verify(&returned(scalar(0, 1))), Ok(()));
    assert_eq!(verify(&returned(tuple(0))), mismatch(0, 2, 2, int));
}

#[test]
fn a_chain_of_plans_that_answer_plans_reaches_a_fixed_point() {
    // A function whose plan answers a plan of the same function again: what
    // the analysis knows of a plan's answer does not nest without end.
    let endless = function(
        1,
        false,
        3,
        vec![
            block(Vec::new(), branch(0, 1, 2)),
            block(vec![plan(1, 1, &[0])], ret(1)),
            block(vec![copy(1, 0), plan(2, 1, &[1])], tail(awaits(2), &[])),
        ],
    );
    let main = function(
        0,
        false,
        3,
        vec![
            block(vec![int32(0, 1)], call(direct(1), &[0], 1, 1)),
            block(Vec::new(), call(awaits(1), &[], 2, 2)),
            block(Vec::new(), ret(2)),
        ],
    );
    assert_eq!(verify(&program(vec![main, endless])), Ok(()));
}

#[test]
fn a_function_that_answers_its_parameter_serves_every_class() {
    // One identity over an integer, an object, and a plan, each used as what
    // it is: what one call passes says nothing of another.
    let blocks = vec![
        block(vec![int32(0, 1)], call(direct(1), &[0], 1, 1)),
        block(Vec::new(), branch(1, 2, 2)),
        block(vec![tuple(0)], call(direct(1), &[0], 2, 3)),
        block(
            vec![
                Inst::Variant {
                    dst: Slot(3),
                    object: Slot(2),
                },
                plan(0, 2, &[]),
            ],
            call(direct(1), &[0], 4, 4),
        ),
        block(Vec::new(), tail(awaits(4), &[])),
    ];
    let accepted = program(vec![
        function(0, false, 5, blocks),
        function(1, false, 1, vec![block(Vec::new(), ret(0))]),
        function(0, false, 1, vec![block(vec![scalar(0, 1)], ret(0))]),
    ]);
    assert_eq!(verify(&accepted), Ok(()), "{accepted}");
}

/// The two instructions that read the parts of an object.
fn reads() -> [Inst; 2] {
    [
        Inst::Cell {
            dst: Slot(2),
            object: Slot(1),
            index: 0,
        },
        Inst::Variant {
            dst: Slot(2),
            object: Slot(1),
        },
    ]
}

#[test]
fn a_plan_has_no_parts_to_read() {
    let callee = || function(1, false, 1, vec![block(Vec::new(), ret(0))]);
    for read in reads() {
        let reads_a = |object: Inst| {
            program(vec![
                function(
                    0,
                    false,
                    3,
                    vec![block(vec![scalar(0, 1), object, read.clone()], ret(2))],
                ),
                callee(),
            ])
        };
        let built = Inst::Build {
            dst: Slot(1),
            kind: ObjectKind::Tuple,
            variant: 0,
            cells: vec![Slot(0)],
        };
        assert_eq!(verify(&reads_a(built)), Ok(()));
        assert_eq!(
            verify(&reads_a(plan(1, 1, &[0]))),
            mismatch(0, 0, 1, ExpectedClass::Object),
            "{read:?}"
        );

        // A parameter whose parts are read is no plan either.
        let passes_a = |object: Inst| {
            program(vec![
                function(
                    0,
                    false,
                    2,
                    vec![block(vec![object], tail(direct(1), &[0]))],
                ),
                function(
                    1,
                    false,
                    3,
                    vec![block(vec![copy(1, 0), read.clone()], ret(2))],
                ),
            ])
        };
        let text = Inst::Constant {
            dst: Slot(0),
            constant: ConstId(0),
        };
        let accepted =
            passes_a(text).with_constants(vec![Constant::Str("x".to_owned())]);
        assert_eq!(verify(&accepted), Ok(()));
        let mut rejected = passes_a(plan(0, 2, &[]));
        rejected.functions.push(function(
            0,
            false,
            1,
            vec![block(vec![scalar(0, 1)], ret(0))],
        ));
        assert_eq!(
            verify(&rejected),
            mismatch(0, 0, 0, ExpectedClass::Object),
            "{read:?}"
        );
    }
}

#[test]
fn an_option_of_the_entry_has_the_two_indices_of_an_option() {
    let carries = |optional: Option<(u32, u32)>| {
        let code = function(1, false, 2, vec![block(vec![int32(1, 0)], ret(1))]);
        program(vec![code]).with_entry_params(vec![EntryParam {
            leaf: "@log".to_owned(),
            optional,
        }])
    };
    for indices in [None, Some((0, 1)), Some((1, 0))] {
        assert_eq!(verify(&carries(indices)), Ok(()), "{indices:?}");
    }
    for (some, none) in [
        (5, 5),
        (0, 0),
        (1, 1),
        (u32::MAX, 7),
        (0, 2),
        (2, 0),
        (1, 2),
        (u32::MAX, 0),
    ] {
        assert_eq!(
            verify(&carries(Some((some, none)))),
            Err(VerifyError {
                function: None,
                block: None,
                kind: VerifyErrorKind::InvalidOptionIndices {
                    param: 0,
                    some,
                    none
                },
            })
        );
    }
}

/// `program` over the table of `I32` (0) and `List(I32)` (1).
fn typed(program: Program) -> Program {
    program.with_types(
        vec![
            TypeNode {
                form: TypeForm::I32,
                head: 0,
                components: Vec::new(),
            },
            TypeNode {
                form: TypeForm::List,
                head: 0,
                components: vec![TypeRef(0)],
            },
        ],
        Vec::new(),
    )
}

fn descriptor(dst: u32) -> Inst {
    Inst::Type {
        dst: Slot(dst),
        ty: TypeRef(1),
    }
}

/// What a use of the descriptor in `slot` of block 0 of the entry answers.
fn descriptor_refused(slot: u32, expected: ExpectedClass) -> Result<(), VerifyError> {
    Err(VerifyError {
        function: Some(FuncId(0)),
        block: Some(BlockId(0)),
        kind: VerifyErrorKind::ClassMismatch {
            slot: Slot(slot),
            expected,
            found: ValueClass::Type,
        },
    })
}

fn intrinsic(dst: u32, symbol: &str, args: &[u32]) -> Inst {
    let row = vibra_exec::INTRINSIC_ROWS
        .iter()
        .copied()
        .find(|row: &CompilerIntrinsic| row.symbol() == symbol)
        .unwrap();
    Inst::Intrinsic {
        dst: Slot(dst),
        intrinsic: row,
        args: args.iter().copied().map(Slot).collect(),
        origin: OriginId::NONE,
    }
}

/// `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "The value": a descriptor
/// is a scalar for every transfer, and no operation but the ones that take a
/// descriptor reads one.
#[test]
fn a_descriptor_is_copied_moved_dropped_stored_passed_and_returned() {
    let identity = function(1, false, 1, vec![block(Vec::new(), ret(0))]);
    let main = function(
        0,
        false,
        5,
        vec![
            block(
                vec![
                    descriptor(0),
                    copy(1, 0),
                    Inst::Move {
                        dst: Slot(2),
                        src: Slot(1),
                    },
                    Inst::Drop { slot: Slot(2) },
                    copy(3, 0),
                    Inst::Build {
                        dst: Slot(4),
                        kind: ObjectKind::Tuple,
                        variant: 0,
                        cells: vec![Slot(3)],
                    },
                    Inst::Cell {
                        dst: Slot(1),
                        object: Slot(4),
                        index: 0,
                    },
                    Inst::Drop { slot: Slot(1) },
                    Inst::Drop { slot: Slot(4) },
                ],
                call(direct(1), &[0], 0, 1),
            ),
            block(Vec::new(), ret(0)),
        ],
    );
    assert_eq!(verify(&typed(program(vec![main, identity]))), Ok(()));
}

#[test]
fn a_descriptor_is_no_operand_of_a_scalar_operation_a_branch_or_an_object_read() {
    let add = |slot: u32| Inst::Op {
        dst: Slot(3),
        op: ScalarOp::I64Add,
        args: vec![Slot(slot), Slot(slot)],
    };
    let ends = |insts: Vec<Inst>, term: Terminator| {
        typed(program(vec![
            function(
                0,
                false,
                4,
                vec![
                    block(insts, term),
                    block(vec![scalar(3, 0)], ret(3)),
                    block(Vec::new(), ret(3)),
                ],
            ),
            function(0, false, 1, vec![block(vec![scalar(0, 1)], ret(0))]),
        ]))
    };
    let jump = || Terminator::Jump(BlockId(2));

    // A scalar operation, directly and through a copy and a move.
    assert_eq!(
        verify(&ends(vec![descriptor(0), add(0)], jump())),
        descriptor_refused(0, INT64)
    );
    assert_eq!(
        verify(&ends(vec![descriptor(0), copy(1, 0), add(1)], jump())),
        descriptor_refused(1, INT64)
    );
    let moved = Inst::Move {
        dst: Slot(2),
        src: Slot(0),
    };
    assert_eq!(
        verify(&ends(vec![descriptor(0), moved, add(2)], jump())),
        descriptor_refused(2, INT64)
    );

    // A branch and a switch.
    assert_eq!(
        verify(&ends(vec![descriptor(0)], branch(0, 1, 1))),
        descriptor_refused(0, ExpectedClass::IntScalar)
    );
    let switch = Terminator::Switch {
        value: Slot(0),
        targets: vec![BlockId(1)],
        default: BlockId(1),
    };
    assert_eq!(
        verify(&ends(vec![descriptor(0)], switch)),
        descriptor_refused(0, ExpectedClass::IntScalar)
    );

    // The two reads of an object.
    for read in reads() {
        assert_eq!(
            verify(&ends(
                vec![descriptor(1), read.clone()],
                Terminator::Jump(BlockId(1))
            )),
            descriptor_refused(1, ExpectedClass::Object),
            "{read:?}"
        );
    }

    // A function value that is called and a plan that is awaited.
    assert_eq!(
        verify(&ends(
            vec![descriptor(0)],
            call(
                Callee::Indirect(Slot(0), vibra_exec::OriginId::NONE),
                &[],
                3,
                2
            )
        )),
        descriptor_refused(0, ExpectedClass::Ref)
    );
    assert_eq!(
        verify(&ends(vec![descriptor(0)], call(awaits(0), &[], 3, 2))),
        descriptor_refused(0, ExpectedClass::Ref)
    );

    // The rows of the registry that state a class: a byte, a list, and a
    // value that can be encoded.
    assert_eq!(
        verify(&ends(
            vec![descriptor(0), copy(1, 0), intrinsic(3, "u8.equal", &[0, 1])],
            jump()
        )),
        descriptor_refused(0, ExpectedClass::Scalar(ScalarClass::I32))
    );
    assert_eq!(
        verify(&ends(
            vec![descriptor(0), intrinsic(3, "fs.validNames", &[0])],
            jump()
        )),
        descriptor_refused(0, ExpectedClass::Ref)
    );
    assert_eq!(
        verify(&ends(
            vec![
                descriptor(0),
                copy(1, 0),
                intrinsic(3, "assert.equal", &[0, 1])
            ],
            jump()
        )),
        descriptor_refused(0, ExpectedClass::Value)
    );
}

/// A parameter that a caller answers with a descriptor is held to the use the
/// A scalar is no object, so `Inst::Cell` of it is a class mismatch. An
/// index the object does not have is left to the runtime: the verifier
/// records `ANY` of the cell and does not establish bounds.
#[test]
fn a_cell_read_requires_an_object_and_leaves_the_index_to_the_runtime() {
    let scalar_receiver = entry(
        2,
        vec![block(
            vec![
                int32(0, 1),
                Inst::Cell {
                    dst: Slot(1),
                    object: Slot(0),
                    index: 0,
                },
            ],
            ret(1),
        )],
    );
    assert_eq!(
        verify(&scalar_receiver),
        Err(VerifyError {
            function: Some(FuncId(0)),
            block: Some(BlockId(0)),
            kind: VerifyErrorKind::ClassMismatch {
                slot: Slot(0),
                expected: ExpectedClass::Object,
                found: ValueClass::Scalar(ScalarClass::I32),
            },
        })
    );

    let unread = entry(
        3,
        vec![block(
            vec![
                int32(0, 1),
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
    assert_eq!(verify(&unread), Ok(()), "{unread}");
}

/// The cell of an object is `ANY`. A later use that requires an integer
/// scalar, such as a branch, still verifies: the runtime holds the class.
#[test]
fn a_projected_cell_is_accepted_where_an_integer_scalar_is_required() {
    let code = function(
        0,
        false,
        4,
        vec![
            block(
                vec![
                    int32(0, 1),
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
                ],
                branch(2, 1, 1),
            ),
            block(vec![scalar(3, 4)], ret(3)),
        ],
    );
    assert_eq!(verify(&program(vec![code])), Ok(()));
}

/// callee makes of it, as a parameter of any other class is.
#[test]
fn a_descriptor_passed_to_a_function_is_held_to_the_use_of_its_parameter() {
    for use_ in Use::ALL {
        let callee = function(1, false, 2, use_.blocks(0, 0, 1));
        let caller = function(
            0,
            false,
            1,
            vec![block(vec![descriptor(0)], tail(direct(1), &[0]))],
        );
        assert_eq!(
            verify(&typed(program(vec![caller, callee]))),
            descriptor_refused(0, use_.expected()),
            "{use_:?}"
        );
    }
}

/// `I32` (0), the first type parameter (1) and a list of it (2).
fn open(program: Program) -> Program {
    let node = |form, components: &[u32]| TypeNode {
        form,
        head: 0,
        components: components.iter().copied().map(TypeRef).collect(),
    };
    program.with_types(
        vec![
            node(TypeForm::I32, &[]),
            node(TypeForm::Param, &[]),
            node(TypeForm::List, &[1]),
        ],
        Vec::new(),
    )
}

/// A function of one leading descriptor and one value: it builds the list of
/// its type argument and answers that descriptor.
fn generic() -> vibra_exec::Function {
    function(
        2,
        false,
        3,
        vec![block(
            vec![
                Inst::Instantiate {
                    dst: Slot(2),
                    ty: TypeRef(2),
                    args: vec![Slot(0)],
                },
                Inst::Drop { slot: Slot(0) },
                Inst::Drop { slot: Slot(1) },
            ],
            ret(2),
        )],
    )
}

/// `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Generic activations": a
/// type argument is a leading parameter, so the class rule holds a caller to
/// the descriptor and the arity rule to its presence.
#[test]
fn a_generic_call_passes_a_descriptor_for_each_type_argument() {
    let caller = |insts: Vec<Inst>, args: &[u32]| {
        open(program(vec![
            function(0, false, 2, vec![block(insts, tail(direct(1), args))]),
            generic(),
        ]))
    };
    let i32_descriptor = Inst::Type {
        dst: Slot(0),
        ty: TypeRef(0),
    };
    assert_eq!(
        verify(&caller(vec![i32_descriptor.clone(), scalar(1, 7)], &[0, 1])),
        Ok(())
    );
    // A value in the descriptor's place.
    assert_eq!(
        verify(&caller(vec![scalar(0, 7), scalar(1, 7)], &[0, 1])),
        Err(VerifyError {
            function: Some(FuncId(0)),
            block: Some(BlockId(0)),
            kind: VerifyErrorKind::ClassMismatch {
                slot: Slot(0),
                expected: ExpectedClass::Type,
                found: ValueClass::Scalar(ScalarClass::I64),
            },
        })
    );
    // The descriptor missing.
    assert_eq!(
        verify(&caller(vec![scalar(1, 7)], &[1])),
        Err(VerifyError {
            function: Some(FuncId(0)),
            block: Some(BlockId(0)),
            kind: VerifyErrorKind::Arity {
                expected: 2,
                found: 1,
            },
        })
    );
    // An instantiation of the wrong operand count.
    let mut short = caller(vec![i32_descriptor, scalar(1, 7)], &[0, 1]);
    if let Inst::Instantiate { args, .. } = &mut short.functions[1].blocks[0].insts[0] {
        args.clear();
    }
    assert_eq!(
        verify(&short),
        Err(VerifyError {
            function: Some(FuncId(1)),
            block: Some(BlockId(0)),
            kind: VerifyErrorKind::TypeArity {
                node: TypeRef(2),
                expected: 1,
                found: 0,
            },
        })
    );
}

fn interface(dst: u32, cells: &[u32]) -> Inst {
    Inst::Build {
        dst: Slot(dst),
        kind: ObjectKind::Interface,
        variant: 0,
        cells: cells.iter().copied().map(Slot).collect(),
    }
}

/// `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Interface values": an
/// interface value is built of exactly two cells, the held value and then the
/// descriptor of its type, whatever the held value is. A forged pairing, of
/// another count or with anything but a descriptor second, is refused before
/// a cell is taken.
#[test]
fn an_interface_value_is_built_of_the_held_value_and_a_descriptor() {
    let ends = |insts: Vec<Inst>| {
        typed(program(vec![function(
            0,
            false,
            4,
            vec![block(insts, ret(3))],
        )]))
    };
    let refused = |kind: VerifyErrorKind| {
        Err(VerifyError {
            function: Some(FuncId(0)),
            block: Some(BlockId(0)),
            kind,
        })
    };
    let arity = |found: usize| refused(VerifyErrorKind::Arity { expected: 2, found });

    // A scalar, an object and a descriptor that came through a copy.
    assert_eq!(
        verify(&ends(vec![
            int32(0, 200),
            descriptor(1),
            interface(3, &[0, 1])
        ])),
        Ok(())
    );
    assert_eq!(
        verify(&ends(vec![
            tuple(0),
            descriptor(2),
            copy(1, 2),
            Inst::Drop { slot: Slot(2) },
            interface(3, &[0, 1])
        ])),
        Ok(())
    );

    // One cell, the held value or the descriptor alone; none; three.
    assert_eq!(
        verify(&ends(vec![int32(0, 200), interface(3, &[0])])),
        arity(1)
    );
    assert_eq!(
        verify(&ends(vec![descriptor(0), interface(3, &[0])])),
        arity(1)
    );
    assert_eq!(verify(&ends(vec![interface(3, &[])])), arity(0));
    assert_eq!(
        verify(&ends(vec![
            int32(0, 200),
            descriptor(1),
            descriptor(2),
            interface(3, &[0, 1, 2])
        ])),
        arity(3)
    );

    // A scalar second, an object second, and the two cells in the other
    // order.
    assert_eq!(
        verify(&ends(vec![
            int32(0, 200),
            int32(1, 1),
            interface(3, &[0, 1])
        ])),
        refused(VerifyErrorKind::ClassMismatch {
            slot: Slot(1),
            expected: ExpectedClass::Type,
            found: ValueClass::Scalar(ScalarClass::I32),
        })
    );
    assert_eq!(
        verify(&ends(vec![int32(0, 200), tuple(1), interface(3, &[0, 1])])),
        refused(VerifyErrorKind::ClassMismatch {
            slot: Slot(1),
            expected: ExpectedClass::Type,
            found: ValueClass::Ref,
        })
    );
    assert_eq!(
        verify(&ends(vec![
            descriptor(0),
            int32(1, 200),
            interface(3, &[0, 1])
        ])),
        refused(VerifyErrorKind::ClassMismatch {
            slot: Slot(1),
            expected: ExpectedClass::Type,
            found: ValueClass::Scalar(ScalarClass::I32),
        })
    );

    // A descriptor that is not there: the slot is empty.
    assert_eq!(
        verify(&ends(vec![int32(0, 200), interface(3, &[0, 1])])),
        refused(VerifyErrorKind::ReadOfEmpty(Slot(1)))
    );
}

/// A parameter that a function packs as the descriptor of an interface value
/// is held to that class at every direct call.
#[test]
fn a_parameter_packed_as_a_descriptor_is_held_to_it_at_the_call() {
    let callee = function(
        2,
        false,
        3,
        vec![block(vec![interface(2, &[0, 1])], ret(2))],
    );
    let caller = |second: Inst| {
        function(
            0,
            false,
            2,
            vec![block(vec![int32(0, 200), second], tail(direct(1), &[0, 1]))],
        )
    };
    assert_eq!(
        verify(&typed(program(vec![caller(descriptor(1)), callee.clone()]))),
        Ok(())
    );
    assert_eq!(
        verify(&typed(program(vec![caller(int32(1, 1)), callee]))),
        Err(VerifyError {
            function: Some(FuncId(0)),
            block: Some(BlockId(0)),
            kind: VerifyErrorKind::ClassMismatch {
                slot: Slot(1),
                expected: ExpectedClass::Type,
                found: ValueClass::Scalar(ScalarClass::I32),
            },
        })
    );
}
