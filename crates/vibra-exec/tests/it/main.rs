//! The `vibra-exec` integration tests: one accepted program and one rejected
//! program for each verification rule of `vibra_exec::verify`, and the kinds
//! of a program with their examples and rules.
//!
//! Run them with `cargo test --locked -p vibra-exec --test it`.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    missing_docs
)]

use vibra_exec::{
    Block, BlockId, Callee, ConstId, Constant, ExpectedClass, FuncId, Function,
    GlobalId, Inst, IntOp, MAX_SLOTS, ObjectKind, OriginId, Program, ScalarClass,
    ScalarOp, Slot, Terminator, ValueClass, VerifyErrorKind, verify,
};
use vibra_ir::Trap;
use vibra_ir::external::IntegerType;

mod classes;
mod fuzz;
mod grants;
mod inst_kinds;
mod intrinsic;
mod kinds;
mod text;
mod types;

fn scalar(dst: u32, bits: u64) -> Inst {
    Inst::Scalar {
        dst: Slot(dst),
        class: ScalarClass::I64,
        bits,
    }
}

fn function(params: u32, env: bool, slots: u32, blocks: Vec<Block>) -> Function {
    Function::new("f", params, env, slots, blocks)
}

fn block(insts: Vec<Inst>, term: Terminator) -> Block {
    Block { insts, term }
}

fn ret(slot: u32) -> Terminator {
    Terminator::Return { value: Slot(slot) }
}

fn program(functions: Vec<Function>) -> Program {
    Program::new(functions, FuncId(0))
}

/// A program of one entry function with `slots` slots and these blocks.
fn entry(slots: u32, blocks: Vec<Block>) -> Program {
    program(vec![function(0, false, slots, blocks)])
}

fn rejected(program: &Program) -> VerifyErrorKind {
    verify(program).expect_err("the program is invalid").kind
}

#[test]
fn a_well_formed_program_verifies() {
    let callee = function(
        1,
        false,
        2,
        vec![block(
            vec![Inst::Copy {
                dst: Slot(1),
                src: Slot(0),
            }],
            ret(1),
        )],
    );
    let main = function(
        0,
        false,
        2,
        vec![
            block(
                vec![scalar(0, 1)],
                Terminator::Call {
                    callee: Callee::Direct(FuncId(1)),
                    args: vec![Slot(0)],
                    // The operand is consumed before the result is written.
                    dst: Slot(0),
                    resume: BlockId(1),
                },
            ),
            block(Vec::new(), ret(0)),
        ],
    );
    assert_eq!(verify(&program(vec![main, callee])), Ok(()));
}

/// The root record is supplied after verification. Check the entry slot
/// used by binary and expression roots and a second function selectable
/// by a test table even when no direct call reaches it.
#[test]
fn admission_checks_every_root_before_emission() {
    let root = || function(0, false, 1, vec![block(vec![scalar(0, 7)], ret(0))]);
    for index in 0..2 {
        let mut ir = program(vec![root(), root()]);
        vibra_exec::verified(&ir).expect("both functions verify");
        ir.functions[index].blocks[0].insts.clear();
        assert_eq!(
            vibra_exec::verified(&ir)
                .expect_err("return without a value")
                .kind,
            VerifyErrorKind::ReadOfEmpty(Slot(0))
        );
    }
}

#[test]
fn verified_wraps_exactly_the_programs_that_verify() {
    let good = entry(1, vec![block(vec![scalar(0, 0)], ret(0))]);
    let proof = vibra_exec::verified(&good).expect("a valid program");
    assert!(std::ptr::eq(proof.program(), &good));

    let bad = entry(1, vec![block(Vec::new(), ret(0))]);
    assert_eq!(
        vibra_exec::verified(&bad).expect_err("invalid").kind,
        VerifyErrorKind::ReadOfEmpty(Slot(0))
    );
}

#[test]
fn v1_roots_exist_and_take_only_the_entry_parameters() {
    assert_eq!(rejected(&program(Vec::new())), VerifyErrorKind::NoFunctions);

    let mut missing = entry(1, vec![block(vec![scalar(0, 0)], ret(0))]);
    missing.entry = FuncId(9);
    assert_eq!(rejected(&missing), VerifyErrorKind::MissingRoot(FuncId(9)));

    // An entry takes no environment: nothing builds a function value of it.
    let closure = program(vec![function(0, true, 1, vec![block(Vec::new(), ret(0))])]);
    assert_eq!(
        rejected(&closure),
        VerifyErrorKind::RootTakesOperands(FuncId(0))
    );

    // An entry of one parameter in a program that carries no entry parameter.
    let takes = program(vec![function(1, false, 1, vec![block(Vec::new(), ret(0))])]);
    assert_eq!(
        rejected(&takes),
        VerifyErrorKind::EntryParamCount {
            expected: 1,
            found: 0
        }
    );

    let mut initializer = entry(1, vec![block(vec![scalar(0, 0)], ret(0))]);
    initializer.globals = vec![FuncId(4)];
    assert_eq!(
        rejected(&initializer),
        VerifyErrorKind::MissingRoot(FuncId(4))
    );

    // An initializer takes no parameter, whatever the entry takes.
    let takes_one = || function(1, false, 1, vec![block(Vec::new(), ret(0))]);
    let parameterised = program(vec![
        function(0, false, 1, vec![block(vec![scalar(0, 0)], ret(0))]),
        takes_one(),
    ])
    .with_globals(vec![FuncId(1)]);
    assert_eq!(
        rejected(&parameterised),
        VerifyErrorKind::RootTakesOperands(FuncId(1))
    );
}

#[test]
fn v2_a_function_has_reachable_blocks_and_a_frame_for_its_operands() {
    assert_eq!(rejected(&entry(0, Vec::new())), VerifyErrorKind::NoBlocks);

    let small = program(vec![
        function(0, false, 1, vec![block(vec![scalar(0, 0)], ret(0))]),
        function(2, true, 2, vec![block(Vec::new(), ret(0))]),
    ]);
    assert_eq!(rejected(&small), VerifyErrorKind::FrameTooSmall);

    let unreachable = entry(
        1,
        vec![
            block(vec![scalar(0, 0)], ret(0)),
            block(vec![scalar(0, 0)], ret(0)),
        ],
    );
    assert_eq!(rejected(&unreachable), VerifyErrorKind::UnreachableBlock);
}

#[test]
fn a_frame_larger_than_the_bound_is_rejected_without_allocating_it() {
    // Were any per-slot state allocated first, this would try to take
    // gigabytes; it must answer at once.
    let huge = entry(u32::MAX, vec![block(vec![scalar(0, 0)], ret(0))]);
    assert_eq!(rejected(&huge), VerifyErrorKind::FrameTooLarge);

    let just_over = entry(MAX_SLOTS + 1, vec![block(vec![scalar(0, 0)], ret(0))]);
    assert_eq!(rejected(&just_over), VerifyErrorKind::FrameTooLarge);

    let at_the_bound = entry(MAX_SLOTS, vec![block(vec![scalar(0, 0)], ret(0))]);
    assert_eq!(verify(&at_the_bound), Ok(()));
}

#[test]
fn v3_every_name_exists() {
    let jump = entry(1, vec![block(Vec::new(), Terminator::Jump(BlockId(3)))]);
    assert_eq!(rejected(&jump), VerifyErrorKind::UnknownBlock(BlockId(3)));

    let slot = entry(1, vec![block(vec![scalar(5, 0)], ret(0))]);
    assert_eq!(rejected(&slot), VerifyErrorKind::UnknownSlot(Slot(5)));

    let call = entry(
        1,
        vec![block(
            Vec::new(),
            Terminator::TailCall {
                callee: Callee::Direct(FuncId(7)),
                args: Vec::new(),
            },
        )],
    );
    assert_eq!(rejected(&call), VerifyErrorKind::UnknownFunction(FuncId(7)));

    let constant = entry(
        1,
        vec![block(
            vec![Inst::Constant {
                dst: Slot(0),
                constant: ConstId(0),
            }],
            ret(0),
        )],
    );
    assert_eq!(rejected(&constant), VerifyErrorKind::UnknownConstant(0));

    let global = entry(
        1,
        vec![
            block(
                Vec::new(),
                Terminator::Global {
                    global: GlobalId(0),
                    dst: Slot(0),
                    resume: BlockId(1),
                },
            ),
            block(Vec::new(), ret(0)),
        ],
    );
    assert_eq!(rejected(&global), VerifyErrorKind::UnknownGlobal(0));

    let origin = entry(
        1,
        vec![block(
            Vec::new(),
            Terminator::Trap {
                trap: Trap::InvalidCheckedProgram,
                origin: OriginId(1),
            },
        )],
    );
    assert_eq!(
        rejected(&origin),
        VerifyErrorKind::UnknownOrigin(OriginId(1))
    );
}

#[test]
fn v4_operand_counts_and_environments_agree() {
    let callee = || function(1, false, 1, vec![block(Vec::new(), ret(0))]);
    let closure = || function(0, true, 1, vec![block(Vec::new(), ret(0))]);
    let calls = |target: Function, args: Vec<Slot>| {
        program(vec![
            function(
                0,
                false,
                2,
                vec![block(
                    vec![scalar(0, 0), scalar(1, 0)],
                    Terminator::TailCall {
                        callee: Callee::Direct(FuncId(1)),
                        args,
                    },
                )],
            ),
            target,
        ])
    };
    assert_eq!(
        rejected(&calls(callee(), vec![Slot(0), Slot(1)])),
        VerifyErrorKind::Arity {
            expected: 1,
            found: 2
        }
    );
    assert_eq!(
        rejected(&calls(closure(), Vec::new())),
        VerifyErrorKind::DirectCallNeedsEnvironment(FuncId(1))
    );

    let value = program(vec![
        function(
            0,
            false,
            1,
            vec![block(
                vec![Inst::Function {
                    dst: Slot(0),
                    function: FuncId(1),
                    captures: Vec::new(),
                }],
                ret(0),
            )],
        ),
        callee(),
    ]);
    assert_eq!(
        rejected(&value),
        VerifyErrorKind::FunctionValueWithoutEnvironment(FuncId(1))
    );

    let op = entry(
        2,
        vec![block(
            vec![
                scalar(0, 0),
                Inst::Op {
                    dst: Slot(1),
                    op: ScalarOp::I64Add,
                    args: vec![Slot(0)],
                },
            ],
            ret(1),
        )],
    );
    assert_eq!(
        rejected(&op),
        VerifyErrorKind::Arity {
            expected: 2,
            found: 1
        }
    );

    // An integer operation passes exactly two operands of its operand classes
    // at every integer type.
    let typed_scalar = |dst: u32, class: ScalarClass| Inst::Scalar {
        dst: Slot(dst),
        class,
        bits: 0,
    };
    let opposite = |class: ScalarClass| match class {
        ScalarClass::I32 => ScalarClass::I64,
        ScalarClass::I64 | ScalarClass::F32 | ScalarClass::F64 => ScalarClass::I32,
    };
    for numeric in vibra_exec::INTEGER_TYPES {
        for int in vibra_exec::IntOp::ALL {
            let scalar_op = ScalarOp::Int(int, numeric);
            let [left_class, right_class] = scalar_op.operand_classes();
            let build = |left: ScalarClass, right: ScalarClass, args: Vec<Slot>| {
                entry(
                    3,
                    vec![block(
                        vec![
                            typed_scalar(0, left),
                            typed_scalar(1, right),
                            Inst::Op {
                                dst: Slot(2),
                                op: scalar_op,
                                args,
                            },
                        ],
                        ret(2),
                    )],
                )
            };
            assert_eq!(
                verify(&build(left_class, right_class, vec![Slot(0), Slot(1)])),
                Ok(())
            );
            assert_eq!(
                rejected(&build(
                    opposite(left_class),
                    right_class,
                    vec![Slot(0), Slot(1)]
                )),
                VerifyErrorKind::ClassMismatch {
                    slot: Slot(0),
                    expected: ExpectedClass::Scalar(left_class),
                    found: ValueClass::Scalar(opposite(left_class)),
                }
            );
            assert_eq!(
                rejected(&build(
                    left_class,
                    opposite(right_class),
                    vec![Slot(0), Slot(1)]
                )),
                VerifyErrorKind::ClassMismatch {
                    slot: Slot(1),
                    expected: ExpectedClass::Scalar(right_class),
                    found: ValueClass::Scalar(opposite(right_class)),
                }
            );
            assert_eq!(
                rejected(&build(left_class, right_class, vec![Slot(0)])),
                VerifyErrorKind::Arity {
                    expected: 2,
                    found: 1
                }
            );
            assert_eq!(
                rejected(&build(
                    left_class,
                    right_class,
                    vec![Slot(0), Slot(1), Slot(0)]
                )),
                VerifyErrorKind::Arity {
                    expected: 2,
                    found: 3
                }
            );
        }
    }
}

#[test]
fn v5_a_consumed_operand_is_named_once() {
    let twice = program(vec![
        function(
            0,
            false,
            1,
            vec![block(
                vec![scalar(0, 0)],
                Terminator::TailCall {
                    callee: Callee::Direct(FuncId(1)),
                    args: vec![Slot(0), Slot(0)],
                },
            )],
        ),
        function(2, false, 2, vec![block(Vec::new(), ret(0))]),
    ]);
    assert_eq!(rejected(&twice), VerifyErrorKind::ConsumedTwice(Slot(0)));
}

#[test]
fn v6_a_slot_is_full_where_read_and_empty_where_written() {
    let read = entry(1, vec![block(Vec::new(), ret(0))]);
    assert_eq!(rejected(&read), VerifyErrorKind::ReadOfEmpty(Slot(0)));

    let write = entry(1, vec![block(vec![scalar(0, 0), scalar(0, 1)], ret(0))]);
    assert_eq!(rejected(&write), VerifyErrorKind::WriteOfFull(Slot(0)));

    let moved = entry(
        2,
        vec![block(
            vec![
                scalar(0, 0),
                Inst::Move {
                    dst: Slot(1),
                    src: Slot(0),
                },
            ],
            ret(0),
        )],
    );
    assert_eq!(rejected(&moved), VerifyErrorKind::ReadOfEmpty(Slot(0)));
}

/// Two arms that leave slot 1 in different states, then a join that uses it.
fn join(at_join: Vec<Inst>) -> Program {
    entry(
        2,
        vec![
            block(
                vec![scalar(0, 1)],
                Terminator::Branch {
                    cond: Slot(0),
                    then_block: BlockId(1),
                    else_block: BlockId(2),
                },
            ),
            block(vec![scalar(1, 7)], Terminator::Jump(BlockId(3))),
            block(Vec::new(), Terminator::Jump(BlockId(3))),
            block(at_join, ret(0)),
        ],
    )
}

#[test]
fn v6_paths_that_disagree_leave_a_slot_unusable_until_it_is_dropped() {
    assert_eq!(
        rejected(&join(vec![Inst::Copy {
            dst: Slot(1),
            src: Slot(0),
        }])),
        VerifyErrorKind::WriteOfFull(Slot(1))
    );
    let dropped = join(vec![
        Inst::Drop { slot: Slot(1) },
        Inst::Copy {
            dst: Slot(1),
            src: Slot(0),
        },
    ]);
    assert_eq!(verify(&dropped), Ok(()));
}

#[test]
fn v6_a_loop_reaches_a_fixed_point() {
    // Block 1 loops on itself: slot 1 is written and dropped on each round.
    let looping = entry(
        2,
        vec![
            block(vec![scalar(0, 1)], Terminator::Jump(BlockId(1))),
            block(
                vec![scalar(1, 0), Inst::Drop { slot: Slot(1) }],
                Terminator::Branch {
                    cond: Slot(0),
                    then_block: BlockId(1),
                    else_block: BlockId(2),
                },
            ),
            block(Vec::new(), ret(0)),
        ],
    );
    assert_eq!(verify(&looping), Ok(()));
}

#[test]
fn v4_scalar_classes_are_checked_through_transfers_and_joins() {
    let i32_scalar = |dst: u32, bits: u64| Inst::Scalar {
        dst: Slot(dst),
        class: ScalarClass::I32,
        bits,
    };
    let add_i64 = ScalarOp::Int(IntOp::Add, IntegerType::I64);
    let add_i32 = ScalarOp::Int(IntOp::Add, IntegerType::I32);

    // Direct mismatch: I32 operand under Int(Add, I64).
    let direct_mismatch = entry(
        3,
        vec![block(
            vec![
                i32_scalar(0, 7),
                scalar(1, 7),
                Inst::Op {
                    dst: Slot(2),
                    op: add_i64,
                    args: vec![Slot(0), Slot(1)],
                },
            ],
            ret(2),
        )],
    );
    assert_eq!(
        rejected(&direct_mismatch),
        VerifyErrorKind::ClassMismatch {
            slot: Slot(0),
            expected: ExpectedClass::Scalar(ScalarClass::I64),
            found: ValueClass::Scalar(ScalarClass::I32),
        }
    );

    // Copy and Move preserve the operand class.
    let copy_move_mismatch = entry(
        5,
        vec![block(
            vec![
                i32_scalar(0, 7),
                Inst::Copy {
                    dst: Slot(1),
                    src: Slot(0),
                },
                Inst::Move {
                    dst: Slot(2),
                    src: Slot(1),
                },
                scalar(3, 1),
                Inst::Op {
                    dst: Slot(4),
                    op: add_i64,
                    args: vec![Slot(2), Slot(3)],
                },
            ],
            ret(4),
        )],
    );
    assert_eq!(
        rejected(&copy_move_mismatch),
        VerifyErrorKind::ClassMismatch {
            slot: Slot(2),
            expected: ExpectedClass::Scalar(ScalarClass::I64),
            found: ValueClass::Scalar(ScalarClass::I32),
        }
    );

    // Control-flow join of I32 on one path and I64 on the other is rejected
    // when used under an I64 operation.
    let join_mismatch = entry(
        4,
        vec![
            block(
                vec![i32_scalar(0, 1)],
                Terminator::Branch {
                    cond: Slot(0),
                    then_block: BlockId(1),
                    else_block: BlockId(2),
                },
            ),
            block(vec![i32_scalar(1, 2)], Terminator::Jump(BlockId(3))),
            block(vec![scalar(1, 3)], Terminator::Jump(BlockId(3))),
            block(
                vec![
                    scalar(2, 4),
                    Inst::Op {
                        dst: Slot(3),
                        op: add_i64,
                        args: vec![Slot(1), Slot(2)],
                    },
                ],
                ret(3),
            ),
        ],
    );
    assert_eq!(
        rejected(&join_mismatch),
        VerifyErrorKind::ClassMismatch {
            slot: Slot(1),
            expected: ExpectedClass::Scalar(ScalarClass::I64),
            found: ValueClass::Scalar(ScalarClass::I32),
        }
    );

    // Direct call and tail call transfer parameter class constraints.
    let expects_i64 = || {
        function(
            1,
            false,
            3,
            vec![block(
                vec![
                    scalar(1, 1),
                    Inst::Op {
                        dst: Slot(2),
                        op: add_i64,
                        args: vec![Slot(0), Slot(1)],
                    },
                ],
                ret(2),
            )],
        )
    };
    let direct_call_mismatch = program(vec![
        function(
            0,
            false,
            2,
            vec![
                block(
                    vec![i32_scalar(0, 5)],
                    Terminator::Call {
                        callee: Callee::Direct(FuncId(1)),
                        args: vec![Slot(0)],
                        dst: Slot(1),
                        resume: BlockId(1),
                    },
                ),
                block(Vec::new(), ret(1)),
            ],
        ),
        expects_i64(),
    ]);
    assert_eq!(
        rejected(&direct_call_mismatch),
        VerifyErrorKind::ClassMismatch {
            slot: Slot(0),
            expected: ExpectedClass::Scalar(ScalarClass::I64),
            found: ValueClass::Scalar(ScalarClass::I32),
        }
    );

    let direct_tail_mismatch = program(vec![
        function(
            0,
            false,
            1,
            vec![block(
                vec![i32_scalar(0, 5)],
                Terminator::TailCall {
                    callee: Callee::Direct(FuncId(1)),
                    args: vec![Slot(0)],
                },
            )],
        ),
        expects_i64(),
    ]);
    assert_eq!(
        rejected(&direct_tail_mismatch),
        VerifyErrorKind::ClassMismatch {
            slot: Slot(0),
            expected: ExpectedClass::Scalar(ScalarClass::I64),
            found: ValueClass::Scalar(ScalarClass::I32),
        }
    );

    // Direct call return class and global return class flow into the caller.
    let returns_i32 =
        || function(0, false, 1, vec![block(vec![i32_scalar(0, 9)], ret(0))]);
    let call_return_mismatch = program(vec![
        function(
            0,
            false,
            3,
            vec![
                block(
                    Vec::new(),
                    Terminator::Call {
                        callee: Callee::Direct(FuncId(1)),
                        args: Vec::new(),
                        dst: Slot(0),
                        resume: BlockId(1),
                    },
                ),
                block(
                    vec![
                        scalar(1, 1),
                        Inst::Op {
                            dst: Slot(2),
                            op: add_i64,
                            args: vec![Slot(0), Slot(1)],
                        },
                    ],
                    ret(2),
                ),
            ],
        ),
        returns_i32(),
    ]);
    assert_eq!(
        rejected(&call_return_mismatch),
        VerifyErrorKind::ClassMismatch {
            slot: Slot(0),
            expected: ExpectedClass::Scalar(ScalarClass::I64),
            found: ValueClass::Scalar(ScalarClass::I32),
        }
    );

    let global_return_mismatch = program(vec![
        function(
            0,
            false,
            3,
            vec![
                block(
                    Vec::new(),
                    Terminator::Global {
                        global: GlobalId(0),
                        dst: Slot(0),
                        resume: BlockId(1),
                    },
                ),
                block(
                    vec![
                        scalar(1, 1),
                        Inst::Op {
                            dst: Slot(2),
                            op: add_i64,
                            args: vec![Slot(0), Slot(1)],
                        },
                    ],
                    ret(2),
                ),
            ],
        ),
        returns_i32(),
    ])
    .with_globals(vec![FuncId(1)]);
    assert_eq!(
        rejected(&global_return_mismatch),
        VerifyErrorKind::ClassMismatch {
            slot: Slot(0),
            expected: ExpectedClass::Scalar(ScalarClass::I64),
            found: ValueClass::Scalar(ScalarClass::I32),
        }
    );

    // Reference passed to scalar op is rejected.
    let ref_to_op = entry(
        3,
        vec![block(
            vec![
                Inst::Constant {
                    dst: Slot(0),
                    constant: ConstId(0),
                },
                scalar(1, 1),
                Inst::Op {
                    dst: Slot(2),
                    op: add_i64,
                    args: vec![Slot(0), Slot(1)],
                },
            ],
            ret(2),
        )],
    )
    .with_constants(vec![Constant::Str("x".to_owned())]);
    assert_eq!(
        rejected(&ref_to_op),
        VerifyErrorKind::ClassMismatch {
            slot: Slot(0),
            expected: ExpectedClass::Scalar(ScalarClass::I64),
            found: ValueClass::Ref,
        }
    );

    // Conflicting uses of one parameter inside a single function are rejected.
    let conflicting_param = program(vec![
        function(0, false, 1, vec![block(vec![scalar(0, 0)], ret(0))]),
        function(
            1,
            false,
            5,
            vec![block(
                vec![
                    i32_scalar(1, 1),
                    Inst::Op {
                        dst: Slot(2),
                        op: add_i32,
                        args: vec![Slot(0), Slot(1)],
                    },
                    scalar(3, 1),
                    Inst::Op {
                        dst: Slot(4),
                        op: add_i64,
                        args: vec![Slot(0), Slot(3)],
                    },
                ],
                ret(4),
            )],
        ),
    ]);
    assert_eq!(
        rejected(&conflicting_param),
        VerifyErrorKind::ClassMismatch {
            slot: Slot(0),
            expected: ExpectedClass::Scalar(ScalarClass::I64),
            found: ValueClass::Scalar(ScalarClass::I32),
        }
    );

    // A polymorphic identity function called at both I32 and I64 still verifies.
    let polymorphic_identity = program(vec![
        function(
            0,
            false,
            6,
            vec![
                block(
                    vec![i32_scalar(0, 3)],
                    Terminator::Call {
                        callee: Callee::Direct(FuncId(1)),
                        args: vec![Slot(0)],
                        dst: Slot(1),
                        resume: BlockId(1),
                    },
                ),
                block(
                    vec![
                        i32_scalar(2, 4),
                        Inst::Op {
                            dst: Slot(3),
                            op: add_i32,
                            args: vec![Slot(1), Slot(2)],
                        },
                        scalar(4, 5),
                    ],
                    Terminator::Call {
                        callee: Callee::Direct(FuncId(1)),
                        args: vec![Slot(4)],
                        dst: Slot(5),
                        resume: BlockId(2),
                    },
                ),
                block(
                    vec![
                        Inst::Drop { slot: Slot(0) },
                        Inst::Build {
                            dst: Slot(0),
                            kind: ObjectKind::Tuple,
                            variant: 0,
                            cells: vec![Slot(3), Slot(5)],
                        },
                    ],
                    ret(0),
                ),
            ],
        ),
        function(1, false, 1, vec![block(Vec::new(), ret(0))]),
    ]);
    assert_eq!(verify(&polymorphic_identity), Ok(()));
}

#[test]
fn divergence_dead_definition_cannot_supply_a_live_read() {
    let mut program = join(Vec::new());
    let blocks = &mut program.functions[0].blocks;
    blocks[1].term = ret(1);
    blocks[3].term = ret(1);
    assert_eq!(rejected(&program), VerifyErrorKind::ReadOfEmpty(Slot(1)));
    program.functions[0].blocks[3].term = ret(0);
    assert_eq!(verify(&program), Ok(()));
}
