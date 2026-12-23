//! The rules of an entry with parameters and of the sealed kind: the program
//! carries one entry parameter for each parameter of the entry function, each
//! such parameter holds a reference, and no build names the sealed kind.
//!
//! `docs/spec/06-runtime.md`, "Native execution": "The verifier checks
//! references; function, block, and resume ranges; arities and classes; and
//! slot ownership on every path: no read of an empty slot, no write over a
//! full slot without a release, and no consumed operand used twice."

use vibra_exec::{
    Block, BlockId, Callee, EntryParam, ExpectedClass, FuncId, Function, Inst,
    InstKind, ObjectKind, Program, ScalarClass, ScalarOp, Slot, Terminator, ValueClass,
    VerifyError, VerifyErrorKind, verify,
};

use super::{block, function, ret, scalar};

/// A program built around one slot: the slot a fault names, or the slot its
/// accepted twin names in its place.
type Shape<'a> = &'a dyn Fn(u32) -> Program;

fn required(leaf: &str) -> EntryParam {
    EntryParam {
        leaf: leaf.to_owned(),
        optional: None,
    }
}

fn optional(leaf: &str) -> EntryParam {
    EntryParam {
        leaf: leaf.to_owned(),
        optional: Some((1, 0)),
    }
}

/// A program of `functions` whose entry, function 0, has the parameters
/// `params`.
fn with_params(params: Vec<EntryParam>, functions: Vec<Function>) -> Program {
    Program::new(functions, FuncId(0)).with_entry_params(params)
}

/// A program of one function, an entry of `count` parameters, `slots` slots,
/// and `blocks`, which carries `params`.
fn entry(
    count: u32,
    params: Vec<EntryParam>,
    slots: u32,
    blocks: Vec<Block>,
) -> Program {
    with_params(params, vec![function(count, false, slots, blocks)])
}

/// A `U8`: an `I32` cell.
fn byte(dst: u32, value: u64) -> Inst {
    Inst::Scalar {
        dst: Slot(dst),
        class: ScalarClass::I32,
        bits: value,
    }
}

fn add(dst: u32, left: u32, right: u32) -> Inst {
    Inst::Op {
        dst: Slot(dst),
        op: ScalarOp::I64Add,
        args: vec![Slot(left), Slot(right)],
    }
}

/// A function of one operand that returns it.
fn identity() -> Function {
    function(1, false, 1, vec![block(Vec::new(), ret(0))])
}

/// A function of one operand that adds one to it: its operand is an `I64`.
fn successor() -> Function {
    function(
        1,
        false,
        3,
        vec![block(vec![scalar(1, 1), add(2, 0, 1)], ret(2))],
    )
}

fn at_entry(kind: VerifyErrorKind) -> VerifyError {
    VerifyError {
        function: Some(FuncId(0)),
        block: Some(BlockId(0)),
        kind,
    }
}

fn at_root(kind: VerifyErrorKind) -> VerifyError {
    VerifyError {
        function: None,
        block: None,
        kind,
    }
}

/// An entry that tests the variant of its last parameter and returns one
/// code for index 1 and another for any other index.
fn tests_its_option(count: u32, params: Vec<EntryParam>) -> Program {
    let option = count - 1;
    let (index, code) = (count, count + 1);
    entry(
        count,
        params,
        count + 2,
        vec![
            block(
                vec![Inst::Variant {
                    dst: Slot(index),
                    object: Slot(option),
                }],
                Terminator::Switch {
                    value: Slot(index),
                    targets: vec![BlockId(2), BlockId(1)],
                    default: BlockId(2),
                },
            ),
            block(vec![byte(code, 1)], ret(code)),
            block(vec![byte(code, 2)], ret(code)),
        ],
    )
}

/// The accepted positions of the entry's parameters: none, one required, one
/// optional, and two.
fn accepted_entries() -> Vec<(&'static str, Program)> {
    vec![
        (
            "no parameter",
            entry(0, Vec::new(), 1, vec![block(vec![byte(0, 0)], ret(0))]),
        ),
        (
            "one required leaf",
            entry(
                1,
                vec![required("@dir")],
                2,
                vec![block(vec![byte(1, 0)], ret(1))],
            ),
        ),
        (
            "one optional leaf",
            tests_its_option(1, vec![optional("@log")]),
        ),
        (
            "two leaves",
            tests_its_option(2, vec![required("@dir"), optional("@log")]),
        ),
    ]
}

/// The accepted positions of the sealed kind: a grant is moved, passed to a
/// call, returned, and released.
fn accepted_transfers() -> Vec<(&'static str, Program)> {
    let dir = || vec![required("@dir")];
    vec![
        (
            "moved",
            entry(
                1,
                dir(),
                3,
                vec![block(
                    vec![
                        Inst::Move {
                            dst: Slot(1),
                            src: Slot(0),
                        },
                        byte(2, 0),
                    ],
                    ret(2),
                )],
            ),
        ),
        (
            "copied",
            entry(
                1,
                dir(),
                3,
                vec![block(
                    vec![
                        Inst::Copy {
                            dst: Slot(1),
                            src: Slot(0),
                        },
                        byte(2, 0),
                    ],
                    ret(2),
                )],
            ),
        ),
        (
            "passed to a call and returned by it",
            with_params(
                dir(),
                vec![
                    function(
                        1,
                        false,
                        3,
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
                            block(vec![byte(2, 0)], ret(2)),
                        ],
                    ),
                    identity(),
                ],
            ),
        ),
        (
            "passed to a tail call",
            with_params(
                dir(),
                vec![
                    function(
                        1,
                        false,
                        1,
                        vec![block(
                            Vec::new(),
                            Terminator::TailCall {
                                callee: Callee::Direct(FuncId(1)),
                                args: vec![Slot(0)],
                            },
                        )],
                    ),
                    identity(),
                ],
            ),
        ),
        ("returned by the entry", InstKind::EntryParams.example()),
        (
            "released",
            entry(
                1,
                dir(),
                2,
                vec![block(
                    vec![Inst::Drop { slot: Slot(0) }, byte(1, 0)],
                    ret(1),
                )],
            ),
        ),
        (
            "held in an object",
            entry(
                1,
                dir(),
                3,
                vec![block(
                    vec![
                        Inst::Build {
                            dst: Slot(1),
                            kind: ObjectKind::Record,
                            variant: 0,
                            cells: vec![Slot(0)],
                        },
                        byte(2, 0),
                    ],
                    ret(2),
                )],
            ),
        ),
    ]
}

#[test]
fn an_entry_with_parameters_and_a_grant_in_any_transfer_verify() {
    for (name, program) in accepted_entries().into_iter().chain(accepted_transfers()) {
        assert_eq!(verify(&program), Ok(()), "{name}:\n{program}");
        assert_eq!(
            program.kinds().contains(&InstKind::EntryParams),
            !program.entry_params.is_empty(),
            "{name}: a program holds the kind exactly when its entry has parameters"
        );
    }
}

/// `ATK-native-verify-grant`: one hand-built program per negative position of
/// the entry's parameters that a program can hold, and one that builds the
/// sealed kind. Each is rejected for exactly its kind, and its accepted twin,
/// the same program without the fault, passes.
///
/// The third negative position of the entry's parameters, a required leaf
/// with no binding, is no property of a program: the verifier sees no
/// binding. It is a row of the run of an entry.
#[test]
fn atk_native_verify_grant() {
    let dir = || vec![required("@dir")];
    let returns_a_code = |count: u32| vec![block(vec![byte(count, 0)], ret(count))];

    // A count that differs from the entry's, in each direction.
    let counts: [(u32, Vec<EntryParam>); 4] = [
        (1, Vec::new()),
        (0, dir()),
        (1, vec![required("@dir"), optional("@log")]),
        (2, dir()),
    ];
    for (count, params) in counts {
        let found = params.len();
        let expected = usize::try_from(count).unwrap();
        let rejected = entry(count, params, count + 1, returns_a_code(count));
        assert_eq!(
            verify(&rejected),
            Err(at_root(VerifyErrorKind::EntryParamCount {
                expected,
                found
            })),
            "{rejected}"
        );
        // The twin carries exactly the entry's parameters.
        let leaves = (0..count).map(|n| required(&format!("@leaf{n}"))).collect();
        let twin = entry(count, leaves, count + 1, returns_a_code(count));
        assert_eq!(verify(&twin), Ok(()), "{twin}");
    }

    // A scalar-class slot: the entry computes with a parameter, branches on
    // one, or hands one to a function that computes with it, directly or
    // after a move. Each twin does the same with a number of its own.
    let mismatch = |slot: u32, expected: ExpectedClass| {
        at_entry(VerifyErrorKind::ClassMismatch {
            slot: Slot(slot),
            expected,
            found: ValueClass::Ref,
        })
    };
    let int64 = ExpectedClass::Scalar(ScalarClass::I64);
    let computes = |operand: u32| {
        entry(
            1,
            dir(),
            5,
            vec![block(
                vec![scalar(1, 1), scalar(2, 1), add(3, operand, 1), byte(4, 0)],
                ret(4),
            )],
        )
    };
    let branches = |cond: u32| {
        entry(
            1,
            dir(),
            3,
            vec![
                block(
                    vec![scalar(1, 1)],
                    Terminator::Branch {
                        cond: Slot(cond),
                        then_block: BlockId(1),
                        else_block: BlockId(1),
                    },
                ),
                block(vec![byte(2, 0)], ret(2)),
            ],
        )
    };
    let hands_over = |operand: u32| {
        with_params(
            dir(),
            vec![
                function(
                    1,
                    false,
                    2,
                    vec![block(
                        vec![scalar(1, 1)],
                        Terminator::TailCall {
                            callee: Callee::Direct(FuncId(1)),
                            args: vec![Slot(operand)],
                        },
                    )],
                ),
                successor(),
            ],
        )
    };
    let moves_then_computes = |moved: u32| {
        entry(
            1,
            dir(),
            6,
            vec![block(
                vec![
                    scalar(1, 1),
                    scalar(2, 1),
                    Inst::Move {
                        dst: Slot(3),
                        src: Slot(moved),
                    },
                    add(4, 3, 2),
                    byte(5, 0),
                ],
                ret(5),
            )],
        )
    };
    let second_of_two = |operand: u32| {
        entry(
            2,
            vec![required("@dir"), required("@log")],
            5,
            vec![block(
                vec![scalar(2, 1), scalar(3, 1), add(4, operand, 3)],
                ret(4),
            )],
        )
    };
    let scalar_uses: [(&str, Shape<'_>, u32, u32, VerifyError); 5] = [
        ("computes", &computes, 0, 2, mismatch(0, int64)),
        (
            "branches",
            &branches,
            0,
            1,
            mismatch(0, ExpectedClass::IntScalar),
        ),
        ("hands over", &hands_over, 0, 1, mismatch(0, int64)),
        (
            "moves, then computes",
            &moves_then_computes,
            0,
            1,
            mismatch(3, int64),
        ),
        (
            "the second of two",
            &second_of_two,
            1,
            2,
            mismatch(1, int64),
        ),
    ];
    for (name, shape, parameter, number, error) in scalar_uses {
        let rejected = shape(parameter);
        assert_eq!(verify(&rejected), Err(error), "{name}:\n{rejected}");
        let twin = shape(number);
        assert_eq!(verify(&twin), Ok(()), "{name}:\n{twin}");
    }

    // A function that is not the entry may compute with its parameter: what
    // makes the entry's a reference is that the launcher fills it.
    let callee_computes = Program::new(
        vec![
            function(
                0,
                false,
                2,
                vec![block(
                    vec![scalar(0, 1)],
                    Terminator::TailCall {
                        callee: Callee::Direct(FuncId(1)),
                        args: vec![Slot(0)],
                    },
                )],
            ),
            successor(),
        ],
        FuncId(0),
    );
    assert_eq!(verify(&callee_computes), Ok(()));

    // A build of the sealed kind, with no cell and with the one cell a
    // sealed object has: an index.
    let builds = |kind: ObjectKind, cells: Vec<Slot>| {
        entry(
            0,
            Vec::new(),
            3,
            vec![block(
                vec![
                    scalar(0, 0),
                    Inst::Build {
                        dst: Slot(1),
                        kind,
                        variant: 0,
                        cells,
                    },
                    byte(2, 0),
                ],
                ret(2),
            )],
        )
    };
    for cells in [Vec::new(), vec![Slot(0)]] {
        let rejected = builds(ObjectKind::Grant, cells.clone());
        assert_eq!(
            verify(&rejected),
            Err(at_entry(VerifyErrorKind::SealedKindBuilt(
                ObjectKind::Grant
            ))),
            "{rejected}"
        );
        for kind in [
            ObjectKind::Tuple,
            ObjectKind::List,
            ObjectKind::Record,
            ObjectKind::Enum,
            ObjectKind::Wrapper,
        ] {
            assert!(!kind.is_sealed(), "{kind:?}");
            let twin = builds(kind, cells.clone());
            if kind == ObjectKind::Wrapper && cells.is_empty() {
                assert_eq!(
                    verify(&twin),
                    Err(at_entry(VerifyErrorKind::Arity {
                        expected: 1,
                        found: 0
                    }))
                );
            } else {
                assert_eq!(verify(&twin), Ok(()), "{twin}");
            }
        }
    }
    assert!(ObjectKind::Grant.is_sealed());
}
