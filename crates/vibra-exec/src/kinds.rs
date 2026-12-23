//! The kinds of a [`Program`]: one name for each instruction, each
//! terminator, and each property of a program an executor must support, the
//! list of all of them, one small verified program per kind, and the
//! rejections of each kind's verification rule.
//!
//! An executor declares the kinds it supports as a list of [`InstKind`] and
//! compares it with [`Program::kinds`] before it runs or emits anything, so a
//! kind it does not support is rejected by name. [`InstKind::example`] is a
//! `match` with no wildcard: a kind cannot be added without its program, and a
//! test that iterates [`InstKind::ALL`] covers a new kind with no change of
//! its source.

use vibra_ir::external::host::HostOp;
use vibra_ir::external::{CompilerIntrinsic, IntegerOp, IntegerType};

use crate::{
    Block, BlockId, Callee, ConstId, Constant, EntryParam, FuncId, Function, GlobalId,
    Implementation, Inst, ObjectKind, OriginId, Part, Program, ReplyShape, ScalarClass,
    ScalarOp, Slot, Terminator, TypeForm, TypeNode, TypeRef,
};

/// A kind of instruction or terminator, or a property of a program that an
/// executor must support to run it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum InstKind {
    /// [`Inst::Scalar`].
    Scalar,
    /// [`Inst::Constant`].
    Constant,
    /// [`Inst::Reduce`].
    Reduce,
    /// [`Inst::Copy`].
    Copy,
    /// [`Inst::Move`].
    Move,
    /// [`Inst::Drop`].
    Drop,
    /// [`Inst::Op`].
    Op,
    /// [`Inst::Intrinsic`].
    Intrinsic,
    /// [`Inst::Build`].
    Build,
    /// [`Inst::Cell`].
    Cell,
    /// [`Inst::Variant`].
    Variant,
    /// [`Inst::Function`].
    Function,
    /// [`Inst::Plan`].
    Plan,
    /// [`Inst::Type`].
    Type,
    /// [`Inst::Instantiate`].
    Instantiate,
    /// [`Inst::Select`].
    Select,
    /// [`Inst::Sealed`].
    Sealed,
    /// [`Terminator::Jump`].
    Jump,
    /// [`Terminator::Branch`].
    Branch,
    /// [`Terminator::Switch`].
    Switch,
    /// [`Terminator::Call`].
    Call,
    /// [`Terminator::TailCall`].
    TailCall,
    /// [`Terminator::TestWorld`].
    TestWorld,
    /// [`Terminator::Host`].
    Host,
    /// [`Terminator::Global`].
    Global,
    /// [`Terminator::Return`].
    Return,
    /// [`Terminator::Trap`].
    Trap,
    /// An entry with parameters: a non-empty [`Program::entry_params`].
    EntryParams,
    /// A [`Callee::Plan`] under a Call or TailCall.
    Await,
    /// A type table: a non-empty [`Program::types`] or
    /// [`Program::type_heads`].
    Types,
    /// An implementation table: a non-empty [`Program::implementations`].
    Implementations,
}

impl Inst {
    /// The instruction's kind.
    #[must_use]
    pub const fn kind(&self) -> InstKind {
        match self {
            Self::Scalar { .. } => InstKind::Scalar,
            Self::Constant { .. } => InstKind::Constant,
            Self::Reduce => InstKind::Reduce,
            Self::Copy { .. } => InstKind::Copy,
            Self::Move { .. } => InstKind::Move,
            Self::Drop { .. } => InstKind::Drop,
            Self::Op { .. } => InstKind::Op,
            Self::Intrinsic { .. } => InstKind::Intrinsic,
            Self::Build { .. } => InstKind::Build,
            Self::Cell { .. } => InstKind::Cell,
            Self::Variant { .. } => InstKind::Variant,
            Self::Function { .. } => InstKind::Function,
            Self::Plan { .. } => InstKind::Plan,
            Self::Type { .. } => InstKind::Type,
            Self::Instantiate { .. } => InstKind::Instantiate,
            Self::Select { .. } => InstKind::Select,
            Self::Sealed { .. } => InstKind::Sealed,
        }
    }
}

impl Terminator {
    /// Whether the transfer starts a fresh invocation.
    #[must_use]
    pub const fn is_await(&self) -> bool {
        matches!(
            self,
            Self::Call {
                callee: Callee::Plan { .. },
                ..
            } | Self::TailCall {
                callee: Callee::Plan { .. },
                ..
            }
        )
    }

    /// The terminator's kind.
    #[must_use]
    pub const fn kind(&self) -> InstKind {
        match self {
            Self::Jump(_) => InstKind::Jump,
            Self::Branch { .. } => InstKind::Branch,
            Self::Switch { .. } => InstKind::Switch,
            Self::Call { .. } => InstKind::Call,
            Self::TailCall { .. } => InstKind::TailCall,
            Self::TestWorld { .. } => InstKind::TestWorld,
            Self::Host { .. } => InstKind::Host,
            Self::Global { .. } => InstKind::Global,
            Self::Return { .. } => InstKind::Return,
            Self::Trap { .. } => InstKind::Trap,
        }
    }
}

fn scalar(dst: u32, class: ScalarClass, bits: u64) -> Inst {
    Inst::Scalar {
        dst: Slot(dst),
        class,
        bits,
    }
}

fn block(insts: Vec<Inst>, term: Terminator) -> Block {
    Block { insts, term }
}

fn ret(slot: u32) -> Terminator {
    Terminator::Return { value: Slot(slot) }
}

/// A program of one entry function, `main`, with `slots` slots.
fn entry(slots: u32, blocks: Vec<Block>) -> Program {
    Program::new(
        vec![Function::new("main", 0, false, slots, blocks)],
        FuncId(0),
    )
}

/// The table of `List(I32)`: the element, then the list.
fn list_of_i32() -> Vec<TypeNode> {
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
    ]
}

/// A function of one operand that returns it.
fn identity() -> Function {
    Function::new("identity", 1, false, 1, vec![block(Vec::new(), ret(0))])
}

/// `main` over `insts` and `term`, the entry of an implementation of member 0
/// of interface 0 for `I32`, which answers a scalar, and the table that holds
/// `I32` and that implementation.
fn with_implementation(slots: u32, insts: Vec<Inst>, term: Terminator) -> Program {
    let member = Function::new(
        "member",
        0,
        true,
        2,
        vec![block(
            vec![Inst::Scalar {
                dst: Slot(1),
                class: ScalarClass::I64,
                bits: 7,
            }],
            ret(1),
        )],
    );
    Program::new(
        vec![
            Function::new("main", 0, false, slots, vec![block(insts, term)]),
            member,
        ],
        FuncId(0),
    )
    .with_types(
        vec![TypeNode {
            form: TypeForm::I32,
            head: 0,
            components: Vec::new(),
        }],
        Vec::new(),
    )
    .with_implementations(vec![Implementation {
        interface: 0,
        binders: 0,
        receiver: TypeRef(0),
        arguments: Vec::new(),
        choices: Vec::new(),
        members: vec![(0, FuncId(1))],
    }])
}

impl InstKind {
    /// Every kind, in declaration order: the instructions, the terminators,
    /// then the properties of a program.
    pub const ALL: &'static [Self] = &[
        Self::Scalar,
        Self::Constant,
        Self::Reduce,
        Self::Copy,
        Self::Move,
        Self::Drop,
        Self::Op,
        Self::Intrinsic,
        Self::Build,
        Self::Cell,
        Self::Variant,
        Self::Function,
        Self::Plan,
        Self::Type,
        Self::Instantiate,
        Self::Select,
        Self::Sealed,
        Self::Jump,
        Self::Branch,
        Self::Switch,
        Self::Call,
        Self::TailCall,
        Self::TestWorld,
        Self::Host,
        Self::Global,
        Self::Return,
        Self::Trap,
        Self::EntryParams,
        Self::Await,
        Self::Types,
        Self::Implementations,
    ];

    /// The kind's name, as an executor that does not support it reports it:
    /// the name of the variant.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Scalar => "Scalar",
            Self::Constant => "Constant",
            Self::Reduce => "Reduce",
            Self::Copy => "Copy",
            Self::Move => "Move",
            Self::Drop => "Drop",
            Self::Op => "Op",
            Self::Intrinsic => "Intrinsic",
            Self::Build => "Build",
            Self::Cell => "Cell",
            Self::Variant => "Variant",
            Self::Function => "Function",
            Self::Plan => "Plan",
            Self::Type => "Type",
            Self::Instantiate => "Instantiate",
            Self::Select => "Select",
            Self::Sealed => "Sealed",
            Self::Jump => "Jump",
            Self::Branch => "Branch",
            Self::Switch => "Switch",
            Self::Call => "Call",
            Self::TailCall => "TailCall",
            Self::TestWorld => "TestWorld",
            Self::Host => "Host",
            Self::Global => "Global",
            Self::Return => "Return",
            Self::Trap => "Trap",
            Self::EntryParams => "EntryParams",
            Self::Await => "Await",
            Self::Types => "Types",
            Self::Implementations => "Implementations",
        }
    }

    /// A small program that passes [`crate::verify`] and holds this kind.
    #[must_use]
    pub fn example(self) -> Program {
        let i64_scalar = |dst: u32| scalar(dst, ScalarClass::I64, 7);
        let text = || vec![Constant::Str("x".to_owned())];
        match self {
            Self::Scalar | Self::Return => {
                entry(1, vec![block(vec![i64_scalar(0)], ret(0))])
            }
            Self::Constant => entry(
                1,
                vec![block(
                    vec![Inst::Constant {
                        dst: Slot(0),
                        constant: ConstId(0),
                    }],
                    ret(0),
                )],
            )
            .with_constants(text()),
            Self::Reduce => {
                entry(1, vec![block(vec![Inst::Reduce, i64_scalar(0)], ret(0))])
            }
            Self::Copy => entry(
                2,
                vec![block(
                    vec![
                        i64_scalar(0),
                        Inst::Copy {
                            dst: Slot(1),
                            src: Slot(0),
                        },
                    ],
                    ret(1),
                )],
            ),
            Self::Move => entry(
                2,
                vec![block(
                    vec![
                        i64_scalar(0),
                        Inst::Move {
                            dst: Slot(1),
                            src: Slot(0),
                        },
                    ],
                    ret(1),
                )],
            ),
            Self::Drop => entry(
                2,
                vec![block(
                    vec![i64_scalar(0), i64_scalar(1), Inst::Drop { slot: Slot(1) }],
                    ret(0),
                )],
            ),
            Self::Op => entry(
                3,
                vec![block(
                    vec![
                        i64_scalar(0),
                        i64_scalar(1),
                        Inst::Op {
                            dst: Slot(2),
                            op: ScalarOp::I64Add,
                            args: vec![Slot(0), Slot(1)],
                        },
                    ],
                    ret(2),
                )],
            ),
            // `u8.equal`, a row of `INTRINSIC_ROWS`, over two bytes.
            Self::Intrinsic => entry(
                3,
                vec![block(
                    vec![
                        scalar(0, ScalarClass::I32, 7),
                        scalar(1, ScalarClass::I32, 7),
                        Inst::Intrinsic {
                            dst: Slot(2),
                            intrinsic: CompilerIntrinsic::Integer(
                                IntegerType::U8,
                                IntegerOp::Equal,
                            ),
                            args: vec![Slot(0), Slot(1)],
                            origin: OriginId::NONE,
                        },
                    ],
                    ret(2),
                )],
            ),
            Self::Build => entry(
                2,
                vec![block(
                    vec![
                        i64_scalar(0),
                        Inst::Build {
                            dst: Slot(1),
                            kind: ObjectKind::Tuple,
                            variant: 0,
                            cells: vec![Slot(0)],
                        },
                    ],
                    ret(1),
                )],
            ),
            Self::Cell => entry(
                3,
                vec![block(
                    vec![
                        i64_scalar(0),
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
                    ret(2),
                )],
            ),
            Self::Variant => entry(
                2,
                vec![block(
                    vec![
                        Inst::Build {
                            dst: Slot(0),
                            kind: ObjectKind::Enum,
                            variant: 1,
                            cells: Vec::new(),
                        },
                        Inst::Variant {
                            dst: Slot(1),
                            object: Slot(0),
                        },
                    ],
                    ret(1),
                )],
            ),
            Self::Function => Program::new(
                vec![
                    Function::new(
                        "main",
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
                    Function::new(
                        "closure",
                        0,
                        true,
                        1,
                        vec![block(Vec::new(), ret(0))],
                    ),
                ],
                FuncId(0),
            ),
            Self::Plan => Program::new(
                vec![
                    Function::new(
                        "main",
                        0,
                        false,
                        2,
                        vec![block(
                            vec![
                                i64_scalar(0),
                                Inst::Plan {
                                    dst: Slot(1),
                                    function: FuncId(1),
                                    captures: vec![Slot(0)],
                                },
                            ],
                            ret(1),
                        )],
                    ),
                    identity(),
                ],
                FuncId(0),
            ),
            // An argument supplies the plan, so an executor missing both
            // kinds still has to reject this program specifically for Await.
            Self::Await => Program::new(
                vec![
                    Function::new(
                        "main",
                        0,
                        false,
                        1,
                        vec![block(vec![i64_scalar(0)], ret(0))],
                    ),
                    Function::new(
                        "runPlan",
                        1,
                        false,
                        1,
                        vec![block(
                            vec![],
                            Terminator::TailCall {
                                callee: Callee::Plan {
                                    plan: Slot(0),
                                    origin: OriginId::NONE,
                                },
                                args: vec![],
                            },
                        )],
                    ),
                ],
                FuncId(0),
            ),
            Self::Jump => entry(
                1,
                vec![
                    block(vec![i64_scalar(0)], Terminator::Jump(BlockId(1))),
                    block(Vec::new(), ret(0)),
                ],
            ),
            Self::Branch => entry(
                1,
                vec![
                    block(
                        vec![scalar(0, ScalarClass::I32, 1)],
                        Terminator::Branch {
                            cond: Slot(0),
                            then_block: BlockId(1),
                            else_block: BlockId(2),
                        },
                    ),
                    block(Vec::new(), ret(0)),
                    block(Vec::new(), ret(0)),
                ],
            ),
            Self::Switch => entry(
                1,
                vec![
                    block(
                        vec![scalar(0, ScalarClass::I32, 0)],
                        Terminator::Switch {
                            value: Slot(0),
                            targets: vec![BlockId(1)],
                            default: BlockId(2),
                        },
                    ),
                    block(Vec::new(), ret(0)),
                    block(Vec::new(), ret(0)),
                ],
            ),
            Self::Call => Program::new(
                vec![
                    Function::new(
                        "main",
                        0,
                        false,
                        2,
                        vec![
                            block(
                                vec![i64_scalar(0)],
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
                    identity(),
                ],
                FuncId(0),
            ),
            Self::TailCall => Program::new(
                vec![
                    Function::new(
                        "main",
                        0,
                        false,
                        1,
                        vec![block(
                            vec![i64_scalar(0)],
                            Terminator::TailCall {
                                callee: Callee::Direct(FuncId(1)),
                                args: vec![Slot(0)],
                            },
                        )],
                    ),
                    identity(),
                ],
                FuncId(0),
            ),
            Self::TestWorld => Program::new(
                vec![Function::new(
                    "main",
                    0,
                    false,
                    1,
                    vec![
                        block(
                            Vec::new(),
                            Terminator::TestWorld {
                                op: None,
                                args: vec![],
                                dst: Slot(0),
                                resume: BlockId(1),
                            },
                        ),
                        block(Vec::new(), ret(0)),
                    ],
                )],
                FuncId(0),
            ),
            Self::Host => {
                let op = HostOp::FsReadText;
                let path = vec![
                    Inst::Constant {
                        dst: Slot(1),
                        constant: ConstId(0),
                    },
                    Inst::Build {
                        dst: Slot(1),
                        kind: ObjectKind::List,
                        variant: 0,
                        cells: vec![Slot(1)],
                    },
                    Inst::Build {
                        dst: Slot(1),
                        kind: ObjectKind::Wrapper,
                        variant: 0,
                        cells: vec![Slot(1)],
                    },
                ];
                let read = Terminator::Host {
                    op,
                    grant: Slot(0),
                    args: vec![Slot(1)],
                    shape: ReplyShape {
                        ok: 0,
                        err: 1,
                        cases: op.row().error.cases().into_iter().zip(0..).collect(),
                    },
                    dst: Slot(2),
                    resume: BlockId(1),
                };
                Program::new(
                    vec![Function::new(
                        "main",
                        1,
                        false,
                        3,
                        vec![block(path, read), block(Vec::new(), ret(2))],
                    )],
                    FuncId(0),
                )
                .with_constants(text())
                .with_entry_params(vec![EntryParam {
                    leaf: "@dir".to_owned(),
                    optional: None,
                }])
            }
            Self::Global => Program::new(
                vec![
                    Function::new(
                        "main",
                        0,
                        false,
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
                    ),
                    Function::new(
                        "initializer",
                        0,
                        false,
                        1,
                        vec![block(vec![i64_scalar(0)], ret(0))],
                    ),
                ],
                FuncId(0),
            )
            .with_globals(vec![FuncId(1)]),
            Self::Trap => entry(
                0,
                vec![block(
                    Vec::new(),
                    Terminator::Trap {
                        trap: vibra_ir::Trap::InvalidCheckedProgram,
                        origin: OriginId::NONE,
                    },
                )],
            ),
            // The table of `List(I32)`: the element, then the list.
            Self::Types => entry(1, vec![block(vec![i64_scalar(0)], ret(0))])
                .with_types(list_of_i32(), Vec::new()),
            // The descriptor of `List(I32)`.
            Self::Type => entry(
                1,
                vec![block(
                    vec![Inst::Type {
                        dst: Slot(0),
                        ty: TypeRef(1),
                    }],
                    ret(0),
                )],
            )
            .with_types(list_of_i32(), Vec::new()),
            // `List` of parameter 0 at `I32`, which is the node `List(I32)`.
            Self::Instantiate => {
                let mut types = list_of_i32();
                types.push(TypeNode {
                    form: TypeForm::Param,
                    head: 0,
                    components: Vec::new(),
                });
                types.push(TypeNode {
                    form: TypeForm::List,
                    head: 0,
                    components: vec![TypeRef(2)],
                });
                entry(
                    2,
                    vec![block(
                        vec![
                            Inst::Type {
                                dst: Slot(0),
                                ty: TypeRef(0),
                            },
                            Inst::Instantiate {
                                dst: Slot(1),
                                ty: TypeRef(3),
                                args: vec![Slot(0)],
                            },
                            Inst::Drop { slot: Slot(0) },
                        ],
                        ret(1),
                    )],
                )
                .with_types(types, Vec::new())
            }
            // The member of the implementation the descriptor of `I32`
            // selects, as a function value.
            Self::Select => with_implementation(
                2,
                vec![
                    Inst::Type {
                        dst: Slot(0),
                        ty: TypeRef(0),
                    },
                    Inst::Select {
                        dst: Slot(1),
                        interface: 0,
                        part: Part::Member(0),
                        receiver: Slot(0),
                        arguments: Vec::new(),
                    },
                    Inst::Drop { slot: Slot(0) },
                ],
                ret(1),
            ),
            // An interface value that holds an `I32`, which is no grant.
            Self::Sealed => entry(
                3,
                vec![block(
                    vec![
                        scalar(0, ScalarClass::I32, 7),
                        Inst::Type {
                            dst: Slot(1),
                            ty: TypeRef(0),
                        },
                        Inst::Build {
                            dst: Slot(2),
                            kind: ObjectKind::Interface,
                            variant: 0,
                            cells: vec![Slot(0), Slot(1)],
                        },
                        Inst::Sealed {
                            dst: Slot(0),
                            object: Slot(2),
                        },
                        Inst::Drop { slot: Slot(2) },
                    ],
                    ret(0),
                )],
            )
            .with_types(list_of_i32(), Vec::new()),
            // A table of one implementation that nothing selects.
            Self::Implementations => {
                with_implementation(1, vec![scalar(0, ScalarClass::I64, 0)], ret(0))
            }
            // An entry with one required leaf, which it returns.
            Self::EntryParams => Program::new(
                vec![Function::new(
                    "main",
                    1,
                    false,
                    1,
                    vec![block(Vec::new(), ret(0))],
                )],
                FuncId(0),
            )
            .with_entry_params(vec![EntryParam {
                leaf: "@dir".to_owned(),
                optional: None,
            }]),
        }
    }
}

/// For each kind, the rejections of its verification rule: the names
/// ([`crate::VerifyErrorKind::name`]) of the violations [`crate::verify`]
/// reports at an instruction or a terminator of that kind, or of a program
/// that holds that property. The verifier's suite holds a rejected program
/// for each name of each row.
pub const RULES: &[(InstKind, &[&str])] = &[
    (InstKind::Scalar, &["UnknownSlot", "WriteOfFull"]),
    (
        InstKind::Constant,
        &["UnknownConstant", "UnknownSlot", "WriteOfFull"],
    ),
    // Reduce is a unit variant. It has no operands to reject.
    (InstKind::Reduce, &[]),
    (
        InstKind::Copy,
        &["UnknownSlot", "ReadOfEmpty", "WriteOfFull"],
    ),
    (
        InstKind::Move,
        &["UnknownSlot", "ReadOfEmpty", "WriteOfFull"],
    ),
    (InstKind::Drop, &["UnknownSlot"]),
    (
        InstKind::Op,
        &[
            "Arity",
            "ClassMismatch",
            "UnknownSlot",
            "ReadOfEmpty",
            "WriteOfFull",
        ],
    ),
    (
        InstKind::Intrinsic,
        &[
            "FrameTooSmall",
            "UnknownIntrinsic",
            "UnknownOrigin",
            "Arity",
            "ClassMismatch",
            "UnknownSlot",
            "ReadOfEmpty",
            "WriteOfFull",
        ],
    ),
    (
        InstKind::Build,
        &[
            "SealedKindBuilt",
            "ClassMismatch",
            "Arity",
            "ConsumedTwice",
            "UnknownSlot",
            "ReadOfEmpty",
            "WriteOfFull",
        ],
    ),
    (
        InstKind::Cell,
        &["ClassMismatch", "UnknownSlot", "ReadOfEmpty", "WriteOfFull"],
    ),
    (
        InstKind::Variant,
        &["ClassMismatch", "UnknownSlot", "ReadOfEmpty", "WriteOfFull"],
    ),
    (
        InstKind::Function,
        &[
            "UnknownFunction",
            "FunctionValueWithoutEnvironment",
            "ConsumedTwice",
            "UnknownSlot",
            "ReadOfEmpty",
            "WriteOfFull",
        ],
    ),
    (
        InstKind::Plan,
        &[
            "UnknownFunction",
            "DirectCallNeedsEnvironment",
            "Arity",
            "ClassMismatch",
            "ConsumedTwice",
            "UnknownSlot",
            "ReadOfEmpty",
            "WriteOfFull",
        ],
    ),
    (
        InstKind::Type,
        &["UnknownType", "OpenType", "UnknownSlot", "WriteOfFull"],
    ),
    (
        InstKind::Instantiate,
        &[
            "FrameTooSmall",
            "UnknownType",
            "TypeArity",
            "UnknownSlot",
            "ReadOfEmpty",
            "ClassMismatch",
            "WriteOfFull",
        ],
    ),
    (
        InstKind::Select,
        &[
            "FrameTooSmall",
            "UnknownInterface",
            "Arity",
            "MissingMember",
            "UnknownChoice",
            "UnknownSlot",
            "ReadOfEmpty",
            "ClassMismatch",
            "WriteOfFull",
        ],
    ),
    (
        InstKind::Sealed,
        &["ClassMismatch", "UnknownSlot", "ReadOfEmpty", "WriteOfFull"],
    ),
    (InstKind::Jump, &["UnknownBlock"]),
    (
        InstKind::Branch,
        &[
            "ClassMismatch",
            "UnknownSlot",
            "ReadOfEmpty",
            "UnknownBlock",
        ],
    ),
    (
        InstKind::Switch,
        &[
            "ClassMismatch",
            "UnknownSlot",
            "ReadOfEmpty",
            "UnknownBlock",
        ],
    ),
    (
        InstKind::Call,
        &[
            "UnknownFunction",
            "UnknownOrigin",
            "DirectCallNeedsEnvironment",
            "Arity",
            "ClassMismatch",
            "ConsumedTwice",
            "UnknownSlot",
            "ReadOfEmpty",
            "WriteOfFull",
            "UnknownBlock",
        ],
    ),
    (
        InstKind::TailCall,
        &[
            "UnknownFunction",
            "UnknownOrigin",
            "DirectCallNeedsEnvironment",
            "Arity",
            "ClassMismatch",
            "ConsumedTwice",
            "UnknownSlot",
            "ReadOfEmpty",
        ],
    ),
    (
        InstKind::TestWorld,
        &[
            "FrameTooSmall",
            "Arity",
            "ClassMismatch",
            "UnknownSlot",
            "ReadOfEmpty",
            "WriteOfFull",
            "UnknownBlock",
        ],
    ),
    (
        InstKind::Host,
        &[
            "InvalidReplyShape",
            "FrameTooSmall",
            "Arity",
            "ClassMismatch",
            "UnknownSlot",
            "ReadOfEmpty",
            "WriteOfFull",
            "UnknownBlock",
        ],
    ),
    (
        InstKind::Global,
        &[
            "UnknownGlobal",
            "UnknownSlot",
            "WriteOfFull",
            "UnknownBlock",
        ],
    ),
    (InstKind::Return, &["UnknownSlot", "ReadOfEmpty"]),
    (InstKind::Trap, &["UnknownOrigin"]),
    (
        InstKind::EntryParams,
        &["EntryParamCount", "InvalidOptionIndices", "ClassMismatch"],
    ),
    (
        InstKind::Await,
        &[
            "UnknownOrigin",
            "ClassMismatch",
            "Arity",
            "ConsumedTwice",
            "UnknownSlot",
            "ReadOfEmpty",
            "WriteOfFull",
            "UnknownBlock",
        ],
    ),
    (
        InstKind::Types,
        &[
            "UnknownTypeComponent",
            "UnknownTypeHead",
            "InvalidTypeHead",
            "DuplicateTypeHead",
            "ForwardTypeComponent",
            "TypeComponentCount",
            "TypeHeadNumber",
            "TypeHeadMismatch",
            "TypeParamPosition",
            "TypeTooDeep",
            "DuplicateType",
        ],
    ),
    (
        InstKind::Implementations,
        &[
            "UnknownType",
            "ImplementationScope",
            "UnfixedBinder",
            "ImplementationShape",
            "UnknownFunction",
            "FunctionValueWithoutEnvironment",
            "MemberSignature",
        ],
    ),
];
