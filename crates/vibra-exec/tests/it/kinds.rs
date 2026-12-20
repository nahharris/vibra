//! Every kind of rejection has a program that is rejected for exactly it.

use std::collections::BTreeSet;

use vibra_exec::{
    BlockId, Callee, ConstId, EntryParam, ExpectedClass, FuncId, GlobalId, Inst, IntOp,
    ObjectKind, OriginId, Program, ScalarClass, ScalarOp, Slot, Terminator, TypeForm,
    TypeNode, TypeRef, ValueClass, VerifyErrorKind, verify,
};
use vibra_ir::Trap;
use vibra_ir::external::host::HostOp;
use vibra_ir::external::{CompilerIntrinsic, IntegerOp, IntegerType};

use super::{block, entry, function, program, ret, scalar};

/// The name of a kind. The `match` names every variant and has no wildcard,
/// so a new `VerifyErrorKind` does not compile until it is added here, and
/// [`NAMES`] and [`rejected_programs`] then have to follow.
fn name(kind: &VerifyErrorKind) -> &'static str {
    match kind {
        VerifyErrorKind::NoFunctions => "NoFunctions",
        VerifyErrorKind::MissingRoot(_) => "MissingRoot",
        VerifyErrorKind::RootTakesOperands(_) => "RootTakesOperands",
        VerifyErrorKind::EntryParamCount { .. } => "EntryParamCount",
        VerifyErrorKind::InvalidOptionIndices { .. } => "InvalidOptionIndices",
        VerifyErrorKind::NoBlocks => "NoBlocks",
        VerifyErrorKind::FrameTooSmall => "FrameTooSmall",
        VerifyErrorKind::FrameTooLarge => "FrameTooLarge",
        VerifyErrorKind::UnreachableBlock => "UnreachableBlock",
        VerifyErrorKind::UnknownBlock(_) => "UnknownBlock",
        VerifyErrorKind::UnknownSlot(_) => "UnknownSlot",
        VerifyErrorKind::UnknownFunction(_) => "UnknownFunction",
        VerifyErrorKind::UnknownConstant(_) => "UnknownConstant",
        VerifyErrorKind::UnknownGlobal(_) => "UnknownGlobal",
        VerifyErrorKind::UnknownOrigin(_) => "UnknownOrigin",
        VerifyErrorKind::UnknownIntrinsic(_) => "UnknownIntrinsic",
        VerifyErrorKind::UnsupportedHostRow(_) => "UnsupportedHostRow",
        VerifyErrorKind::InvalidReplyShape(_) => "InvalidReplyShape",
        VerifyErrorKind::Arity { .. } => "Arity",
        VerifyErrorKind::ClassMismatch { .. } => "ClassMismatch",
        VerifyErrorKind::DirectCallNeedsEnvironment(_) => "DirectCallNeedsEnvironment",
        VerifyErrorKind::FunctionValueWithoutEnvironment(_) => {
            "FunctionValueWithoutEnvironment"
        }
        VerifyErrorKind::SealedKindBuilt(_) => "SealedKindBuilt",
        VerifyErrorKind::ConsumedTwice(_) => "ConsumedTwice",
        VerifyErrorKind::ReadOfEmpty(_) => "ReadOfEmpty",
        VerifyErrorKind::WriteOfFull(_) => "WriteOfFull",
        VerifyErrorKind::UnknownTypeComponent { .. } => "UnknownTypeComponent",
        VerifyErrorKind::UnknownTypeHead { .. } => "UnknownTypeHead",
        VerifyErrorKind::InvalidTypeHead { .. } => "InvalidTypeHead",
        VerifyErrorKind::DuplicateTypeHead { .. } => "DuplicateTypeHead",
        VerifyErrorKind::ForwardTypeComponent { .. } => "ForwardTypeComponent",
        VerifyErrorKind::TypeComponentCount { .. } => "TypeComponentCount",
        VerifyErrorKind::TypeHeadNumber { .. } => "TypeHeadNumber",
        VerifyErrorKind::TypeHeadMismatch { .. } => "TypeHeadMismatch",
        VerifyErrorKind::TypeParamPosition { .. } => "TypeParamPosition",
        VerifyErrorKind::TypeTooDeep { .. } => "TypeTooDeep",
        VerifyErrorKind::DuplicateType { .. } => "DuplicateType",
        VerifyErrorKind::UnknownType(_) => "UnknownType",
        VerifyErrorKind::OpenType { .. } => "OpenType",
        VerifyErrorKind::TypeArity { .. } => "TypeArity",
        VerifyErrorKind::ImplementationScope { .. } => "ImplementationScope",
        VerifyErrorKind::UnfixedBinder { .. } => "UnfixedBinder",
        VerifyErrorKind::ImplementationShape { .. } => "ImplementationShape",
        VerifyErrorKind::MemberSignature { .. } => "MemberSignature",
        VerifyErrorKind::UnknownInterface(_) => "UnknownInterface",
        VerifyErrorKind::MissingMember { .. } => "MissingMember",
        VerifyErrorKind::UnknownChoice { .. } => "UnknownChoice",
    }
}

/// Every name [`name`] can answer: one per variant.
pub(crate) const NAMES: [&str; 47] = [
    "NoFunctions",
    "MissingRoot",
    "RootTakesOperands",
    "EntryParamCount",
    "InvalidOptionIndices",
    "NoBlocks",
    "FrameTooSmall",
    "FrameTooLarge",
    "UnreachableBlock",
    "UnknownBlock",
    "UnknownSlot",
    "UnknownFunction",
    "UnknownConstant",
    "UnknownGlobal",
    "UnknownOrigin",
    "UnknownIntrinsic",
    "UnsupportedHostRow",
    "InvalidReplyShape",
    "Arity",
    "ClassMismatch",
    "DirectCallNeedsEnvironment",
    "FunctionValueWithoutEnvironment",
    "SealedKindBuilt",
    "ConsumedTwice",
    "ReadOfEmpty",
    "WriteOfFull",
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
    "UnknownType",
    "OpenType",
    "TypeArity",
    "ImplementationScope",
    "UnfixedBinder",
    "ImplementationShape",
    "MemberSignature",
    "UnknownInterface",
    "MissingMember",
    "UnknownChoice",
];

fn tail_call(callee: FuncId, args: Vec<Slot>) -> Terminator {
    Terminator::TailCall {
        callee: Callee::Direct(callee),
        args,
    }
}

/// A program and the one kind it is rejected with.
fn rejected_programs() -> Vec<(Program, VerifyErrorKind)> {
    let one_slot = || entry(1, vec![block(vec![scalar(0, 0)], ret(0))]);

    let mut missing_root = one_slot();
    missing_root.entry = FuncId(9);

    // An entry that is entered through a function value.
    let root_takes_operands =
        program(vec![function(0, true, 1, vec![block(Vec::new(), ret(0))])]);

    // An entry of one parameter in a program that carries none for it.
    let entry_param_count =
        program(vec![function(1, false, 1, vec![block(Vec::new(), ret(0))])]);

    // An optional parameter whose two variants are one.
    let option_indices =
        program(vec![function(1, false, 1, vec![block(Vec::new(), ret(0))])])
            .with_entry_params(vec![EntryParam {
                leaf: "@log".to_owned(),
                optional: Some((1, 1)),
            }]);

    let sealed_kind_built = entry(
        1,
        vec![block(
            vec![Inst::Build {
                dst: Slot(0),
                kind: ObjectKind::Grant,
                variant: 0,
                cells: Vec::new(),
            }],
            ret(0),
        )],
    );

    let frame_too_small = program(vec![
        function(0, false, 1, vec![block(vec![scalar(0, 0)], ret(0))]),
        function(2, true, 2, vec![block(Vec::new(), ret(0))]),
    ]);

    let unreachable_block = entry(
        1,
        vec![
            block(vec![scalar(0, 0)], ret(0)),
            block(vec![scalar(0, 0)], ret(0)),
        ],
    );

    let unknown_constant = entry(
        1,
        vec![block(
            vec![Inst::Constant {
                dst: Slot(0),
                constant: ConstId(0),
            }],
            ret(0),
        )],
    );

    let unknown_global = entry(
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

    let unknown_origin = entry(
        1,
        vec![block(
            Vec::new(),
            Terminator::Trap {
                trap: Trap::InvalidCheckedProgram,
                origin: OriginId(1),
            },
        )],
    );

    // `u8.neg`: a negation of an unsigned type is no row of the registry.
    let no_row = CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::Neg);
    let unknown_intrinsic = entry(
        2,
        vec![block(
            vec![
                scalar(0, 0),
                Inst::Intrinsic {
                    dst: Slot(1),
                    intrinsic: no_row,
                    args: vec![Slot(0)],
                    origin: OriginId::NONE,
                },
            ],
            ret(1),
        )],
    );

    let mut unsupported = vibra_exec::InstKind::Host.example();
    if let Terminator::Host { op, .. } = &mut unsupported.functions[0].blocks[0].term {
        *op = HostOp::FsMetadataStat;
    }
    let mut invalid_shape = vibra_exec::InstKind::Host.example();
    if let Terminator::Host { shape, .. } =
        &mut invalid_shape.functions[0].blocks[0].term
    {
        shape.cases.clear();
    }
    let takes_one = || function(1, false, 1, vec![block(Vec::new(), ret(0))]);
    let arity = program(vec![
        function(
            0,
            false,
            2,
            vec![block(
                vec![scalar(0, 0), scalar(1, 0)],
                tail_call(FuncId(1), vec![Slot(0), Slot(1)]),
            )],
        ),
        takes_one(),
    ]);
    let direct_call_needs_environment = program(vec![
        function(
            0,
            false,
            1,
            vec![block(Vec::new(), tail_call(FuncId(1), Vec::new()))],
        ),
        function(0, true, 1, vec![block(Vec::new(), ret(0))]),
    ]);

    let function_value_without_environment = program(vec![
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
        takes_one(),
    ]);

    let consumed_twice = program(vec![
        function(
            0,
            false,
            1,
            vec![block(
                vec![scalar(0, 0)],
                tail_call(FuncId(1), vec![Slot(0), Slot(0)]),
            )],
        ),
        function(2, false, 2, vec![block(Vec::new(), ret(0))]),
    ]);

    // The violations of VT1, each on a program that verifies but for its
    // type table.
    let tables = super::types::refused_tables().into_iter().map(
        |(_, nodes, heads, rejection)| {
            (super::types::with_table(nodes, heads), rejection)
        },
    );

    let mut rejected = vec![
        (program(Vec::new()), VerifyErrorKind::NoFunctions),
        (missing_root, VerifyErrorKind::MissingRoot(FuncId(9))),
        (
            root_takes_operands,
            VerifyErrorKind::RootTakesOperands(FuncId(0)),
        ),
        (
            entry_param_count,
            VerifyErrorKind::EntryParamCount {
                expected: 1,
                found: 0,
            },
        ),
        (
            option_indices,
            VerifyErrorKind::InvalidOptionIndices {
                param: 0,
                some: 1,
                none: 1,
            },
        ),
        (entry(0, Vec::new()), VerifyErrorKind::NoBlocks),
        (frame_too_small, VerifyErrorKind::FrameTooSmall),
        (
            entry(u32::MAX, vec![block(vec![scalar(0, 0)], ret(0))]),
            VerifyErrorKind::FrameTooLarge,
        ),
        (unreachable_block, VerifyErrorKind::UnreachableBlock),
        (
            entry(1, vec![block(Vec::new(), Terminator::Jump(BlockId(3)))]),
            VerifyErrorKind::UnknownBlock(BlockId(3)),
        ),
        (
            entry(1, vec![block(vec![scalar(5, 0)], ret(0))]),
            VerifyErrorKind::UnknownSlot(Slot(5)),
        ),
        (
            entry(1, vec![block(Vec::new(), tail_call(FuncId(7), Vec::new()))]),
            VerifyErrorKind::UnknownFunction(FuncId(7)),
        ),
        (unknown_constant, VerifyErrorKind::UnknownConstant(0)),
        (unknown_global, VerifyErrorKind::UnknownGlobal(0)),
        (unknown_origin, VerifyErrorKind::UnknownOrigin(OriginId(1))),
        (unknown_intrinsic, VerifyErrorKind::UnknownIntrinsic(no_row)),
        (
            unsupported,
            VerifyErrorKind::UnsupportedHostRow(HostOp::FsMetadataStat),
        ),
        (
            invalid_shape,
            VerifyErrorKind::InvalidReplyShape(HostOp::FsReadText),
        ),
        (
            arity,
            VerifyErrorKind::Arity {
                expected: 1,
                found: 2,
            },
        ),
        (
            entry(
                3,
                vec![block(
                    vec![
                        Inst::Scalar {
                            dst: Slot(0),
                            class: ScalarClass::I32,
                            bits: 7,
                        },
                        scalar(1, 7),
                        Inst::Op {
                            dst: Slot(2),
                            op: ScalarOp::Int(IntOp::Add, IntegerType::I64),
                            args: vec![Slot(0), Slot(1)],
                        },
                    ],
                    ret(2),
                )],
            ),
            VerifyErrorKind::ClassMismatch {
                slot: Slot(0),
                expected: ExpectedClass::Scalar(ScalarClass::I64),
                found: ValueClass::Scalar(ScalarClass::I32),
            },
        ),
        (
            direct_call_needs_environment,
            VerifyErrorKind::DirectCallNeedsEnvironment(FuncId(1)),
        ),
        (
            function_value_without_environment,
            VerifyErrorKind::FunctionValueWithoutEnvironment(FuncId(1)),
        ),
        (
            sealed_kind_built,
            VerifyErrorKind::SealedKindBuilt(ObjectKind::Grant),
        ),
        (consumed_twice, VerifyErrorKind::ConsumedTwice(Slot(0))),
        (
            entry(1, vec![block(Vec::new(), ret(0))]),
            VerifyErrorKind::ReadOfEmpty(Slot(0)),
        ),
        (
            entry(1, vec![block(vec![scalar(0, 0), scalar(0, 1)], ret(0))]),
            VerifyErrorKind::WriteOfFull(Slot(0)),
        ),
    ];
    rejected.extend(tables);
    // A descriptor of a node the table does not hold, and of an open one.
    let descriptor = |ty: u32| {
        entry(
            1,
            vec![block(
                vec![Inst::Type {
                    dst: Slot(0),
                    ty: TypeRef(ty),
                }],
                ret(0),
            )],
        )
        .with_types(
            vec![
                TypeNode {
                    form: TypeForm::Param,
                    head: 1,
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
    };
    rejected.push((descriptor(2), VerifyErrorKind::UnknownType(TypeRef(2))));
    rejected.push((
        descriptor(1),
        VerifyErrorKind::OpenType {
            node: TypeRef(1),
            arity: 2,
        },
    ));
    // An instantiation that passes no descriptor to a node of two
    // parameters.
    let mut short = descriptor(1);
    short.functions[0].blocks[0].insts = vec![Inst::Instantiate {
        dst: Slot(0),
        ty: TypeRef(1),
        args: Vec::new(),
    }];
    rejected.push((
        short,
        VerifyErrorKind::TypeArity {
            node: TypeRef(1),
            expected: 2,
            found: 0,
        },
    ));
    // The implementation table and the selection of a member.
    rejected.extend(super::inst_kinds::selection_rejections());
    rejected
}

#[test]
fn every_verify_error_kind_has_a_rejected_program() {
    let mut produced = BTreeSet::new();
    for (program, expected) in rejected_programs() {
        let error = verify(&program).expect_err("the program is invalid");
        assert_eq!(error.kind, expected, "for the program\n{program}");
        assert_eq!(error.kind.name(), name(&error.kind));
        produced.insert(name(&error.kind));
    }
    let every: BTreeSet<&str> = NAMES.into_iter().collect();
    assert_eq!(every.len(), NAMES.len(), "NAMES repeats a name");
    assert_eq!(
        produced, every,
        "some kind of rejection has no program, or a program is rejected for another kind"
    );
}
