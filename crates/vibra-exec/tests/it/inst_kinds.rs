//! The kinds of a program: every instruction and terminator has one, an entry
//! with parameters is one more, every kind has an example that verifies and
//! holds it, and every rejection of `vibra_exec::RULES` has a rejected
//! program in this suite.

use std::collections::BTreeSet;

use vibra_exec::{
    Block, BlockId, Callee, ConstId, Constant, EntryParam, ExpectedClass, FuncId,
    Function, GlobalId, Implementation, Inst, InstKind, IntOp, ObjectKind, OriginId,
    Part, Program, RULES, ScalarClass, ScalarOp, Slot, Terminator, TypeForm, TypeNode,
    TypeRef, ValueClass, VerifyErrorKind, verify,
};
use vibra_ir::Trap;
use vibra_ir::external::host::HostOp;
use vibra_ir::external::{CompilerIntrinsic, IntegerType};

use super::{block, ret, scalar};

/// The source of the execution IR's enums.
const IR_SOURCE: &str = include_str!("../../src/lib.rs");

/// The source of the kinds: the enum, its list, and the examples.
const KINDS_SOURCE: &str = include_str!("../../src/kinds.rs");

/// The lines of `source` from the one that is `opening` to the next line that
/// is `closing`, both excluded.
fn body<'s>(source: &'s str, opening: &str, closing: &str) -> Vec<&'s str> {
    let mut lines = source
        .lines()
        .skip_while(|line| line.trim_end() != opening)
        .skip(1);
    let body: Vec<&str> = lines
        .by_ref()
        .take_while(|line| line.trim_end() != closing)
        .collect();
    assert!(!body.is_empty(), "no `{opening}` in the source");
    body
}

/// The first identifier of `line`, when `line` starts with one at `indent`
/// spaces and its first letter is upper case.
fn leading_name(line: &str, indent: usize) -> Option<String> {
    let rest = line.strip_prefix(&" ".repeat(indent))?;
    let name: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    name.chars()
        .next()
        .filter(char::is_ascii_uppercase)
        .map(|_| name)
}

/// The variants `pub enum <name>` declares in `source`, in order.
fn variants(source: &str, name: &str) -> Vec<String> {
    body(source, &format!("pub enum {name} {{"), "}")
        .into_iter()
        .filter_map(|line| leading_name(line, 4))
        .collect()
}

/// The kinds `InstKind::ALL` lists in `source`, in order.
fn listed(source: &str) -> Vec<String> {
    body(source, "    pub const ALL: &'static [Self] = &[", "    ];")
        .into_iter()
        .filter_map(|line| line.trim().strip_prefix("Self::"))
        .map(|kind| kind.trim_end_matches(',').to_owned())
        .collect()
}

/// The kinds the `match` of `InstKind::example` has an arm for in `source`.
fn exampled(source: &str) -> BTreeSet<String> {
    body(source, "    pub fn example(self) -> Program {", "    }")
        .into_iter()
        .filter(|line| line.starts_with("            Self::"))
        .flat_map(|line| {
            line.split("=>")
                .next()
                .unwrap_or_default()
                .split('|')
                .filter_map(|kind| kind.trim().strip_prefix("Self::"))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The kinds of `list` that have no example among `examples`.
fn without_an_example(list: &[String], examples: &BTreeSet<String>) -> Vec<String> {
    list.iter()
        .filter(|kind| !examples.contains(*kind))
        .cloned()
        .collect()
}

fn names(kinds: &[InstKind]) -> Vec<String> {
    kinds.iter().map(|kind| kind.name().to_owned()).collect()
}

#[test]
fn every_instruction_and_terminator_has_one_kind() {
    let mut declared = variants(IR_SOURCE, "Inst");
    assert_eq!(declared.len(), 17, "the instructions: {declared:?}");
    let terminators = variants(IR_SOURCE, "Terminator");
    assert_eq!(terminators.len(), 10, "the terminators: {terminators:?}");
    declared.extend(terminators);
    // One kind per variant, under the variant's own name, in declaration
    // order, then the entry parameters, a plan callee under either call, the
    // type table, and the implementation table.
    assert_eq!(
        variants(IR_SOURCE, "Callee"),
        ["Direct", "Indirect", "Plan"]
    );
    declared.extend([
        "EntryParams".to_owned(),
        "Await".to_owned(),
        "Types".to_owned(),
        "Implementations".to_owned(),
    ]);
    assert_eq!(names(InstKind::ALL), declared);
    assert_eq!(variants(KINDS_SOURCE, "InstKind"), declared);
    assert_eq!(listed(KINDS_SOURCE), declared);
    for kind in InstKind::ALL {
        assert_eq!(kind.name(), format!("{kind:?}"));
    }
}

#[test]
fn only_the_granted_host_form_is_declared_and_there_is_no_union() {
    let terminators = variants(IR_SOURCE, "Terminator");
    assert_eq!(terminators.iter().filter(|name| *name == "Host").count(), 1);
    assert_eq!(
        InstKind::ALL
            .iter()
            .filter(|kind| kind.name() == "Host")
            .count(),
        1
    );
    assert_eq!(
        variants(IR_SOURCE, "ObjectKind"),
        [
            "Tuple",
            "List",
            "Record",
            "Enum",
            "Wrapper",
            "Interface",
            "Grant"
        ]
    );
    for kind in InstKind::ALL {
        let text = kind.example().to_string();
        assert_eq!(text.contains(" host "), *kind == InstKind::Host);
        for line in text.lines().map(str::trim) {
            if line.contains(" host ") {
                assert!(
                    line.contains(" host \"fs.readText\" grant=s0 [s1] "),
                    "{line}"
                );
            }
            assert!(!line.contains("build Union"), "{kind:?}: {line}");
            assert!(!line.contains("build Array"), "{kind:?}: {line}");
        }
    }
}

#[test]
fn every_kind_has_its_example() {
    for kind in InstKind::ALL {
        let program = kind.example();
        assert_eq!(verify(&program), Ok(()), "{kind:?}:\n{program}");
        assert!(
            program.kinds().contains(kind),
            "the example of {kind:?} does not hold it:\n{program}"
        );
    }

    // The examples are the arms of one `match`, so each listed kind has one.
    let list = listed(KINDS_SOURCE);
    let examples = exampled(KINDS_SOURCE);
    assert_eq!(without_an_example(&list, &examples), Vec::<String>::new());
    assert_eq!(examples.len(), list.len(), "{examples:?}");

    // A copy of the list with one kind more names a kind with no example.
    let mut longer = list;
    longer.push("Extra".to_owned());
    assert_eq!(without_an_example(&longer, &examples), ["Extra"]);
}

#[test]
fn a_program_holds_the_kinds_of_its_instructions_and_terminators() {
    let program = Program::new(
        vec![Function::new(
            "main",
            0,
            false,
            2,
            vec![
                block(
                    vec![
                        scalar(0, 1),
                        Inst::Copy {
                            dst: Slot(1),
                            src: Slot(0),
                        },
                    ],
                    Terminator::Jump(BlockId(1)),
                ),
                block(Vec::new(), ret(1)),
            ],
        )],
        FuncId(0),
    );
    let held: Vec<InstKind> = program.kinds().into_iter().collect();
    assert_eq!(
        held,
        [
            InstKind::Scalar,
            InstKind::Copy,
            InstKind::Jump,
            InstKind::Return
        ]
    );
    assert!(program.host_symbols().is_empty());
}

/// One rejection of one kind's rule: a program that holds the kind, what the
/// verifier answers, and the function and block it answers it at. For an
/// instruction or a terminator that is block 0 of `main`, which ends in the
/// faulty one.
struct Case {
    kind: InstKind,
    rejection: VerifyErrorKind,
    program: Program,
    at: (Option<FuncId>, Option<BlockId>),
}

/// Block 0 of `main`.
const FIRST_BLOCK: (Option<FuncId>, Option<BlockId>) =
    (Some(FuncId(0)), Some(BlockId(0)));

/// A frame of four slots. Slot 2 is never written and slot 9 is outside the
/// frame, so a read of either is the fault of the instruction that names it.
const SLOTS: u32 = 4;

/// The program every case is built in: `main` (function 0) with the blocks
/// given, a function of one operand (1), one with an environment (2), and an
/// initializer (3) of the one module value; one constant; no origin.
fn shell(blocks: Vec<Block>) -> Program {
    Program::new(
        vec![
            Function::new("main", 0, false, SLOTS, blocks),
            Function::new("identity", 1, false, 1, vec![block(Vec::new(), ret(0))]),
            Function::new("closure", 0, true, 1, vec![block(Vec::new(), ret(0))]),
            Function::new(
                "initializer",
                0,
                false,
                1,
                vec![block(vec![scalar(0, 0)], ret(0))],
            ),
        ],
        FuncId(0),
    )
    .with_globals(vec![FuncId(3)])
    .with_constants(vec![Constant::Str("x".to_owned())])
}

fn trap() -> Terminator {
    Terminator::Trap {
        trap: Trap::InvalidCheckedProgram,
        origin: OriginId::NONE,
    }
}

/// The first `full` slots written, then `faulty` as the last instruction.
fn inst_case(full: u32, faulty: Inst, rejection: VerifyErrorKind) -> Case {
    inst_case_with(
        (0..full).map(|slot| scalar(slot, 0)).collect(),
        faulty,
        rejection,
    )
}

/// `setup` instructions followed by `faulty` as the last instruction.
fn inst_case_with(
    mut setup: Vec<Inst>,
    faulty: Inst,
    rejection: VerifyErrorKind,
) -> Case {
    let kind = faulty.kind();
    setup.push(faulty);
    Case {
        kind,
        rejection,
        program: shell(vec![
            block(setup, Terminator::Jump(BlockId(1))),
            block(Vec::new(), trap()),
        ]),
        at: FIRST_BLOCK,
    }
}

/// The first `full` slots written, then `faulty` as the terminator.
fn term_case(full: u32, faulty: Terminator, rejection: VerifyErrorKind) -> Case {
    term_case_with(
        (0..full).map(|slot| scalar(slot, 0)).collect(),
        faulty,
        rejection,
    )
}

/// `setup` instructions followed by `faulty` as the terminator.
fn term_case_with(
    setup: Vec<Inst>,
    faulty: Terminator,
    rejection: VerifyErrorKind,
) -> Case {
    let kind = faulty.kind();
    Case {
        kind,
        rejection,
        program: shell(vec![block(setup, faulty), block(Vec::new(), trap())]),
        at: FIRST_BLOCK,
    }
}

fn unknown_slot() -> VerifyErrorKind {
    VerifyErrorKind::UnknownSlot(Slot(9))
}

fn read_of_empty() -> VerifyErrorKind {
    VerifyErrorKind::ReadOfEmpty(Slot(2))
}

fn write_of_full() -> VerifyErrorKind {
    VerifyErrorKind::WriteOfFull(Slot(1))
}

fn unknown_block() -> VerifyErrorKind {
    VerifyErrorKind::UnknownBlock(BlockId(9))
}

fn instruction_cases() -> Vec<Case> {
    let constant = |dst: u32, constant: u32| Inst::Constant {
        dst: Slot(dst),
        constant: ConstId(constant),
    };
    let copy = |dst: u32, src: u32| Inst::Copy {
        dst: Slot(dst),
        src: Slot(src),
    };
    let moved = |dst: u32, src: u32| Inst::Move {
        dst: Slot(dst),
        src: Slot(src),
    };
    let op = |dst: u32, args: &[u32]| Inst::Op {
        dst: Slot(dst),
        op: ScalarOp::I64Add,
        args: args.iter().copied().map(Slot).collect(),
    };
    let intrinsic = |dst: u32, arg: u32, origin: u32| Inst::Intrinsic {
        dst: Slot(dst),
        intrinsic: CompilerIntrinsic::DictFromList,
        args: vec![Slot(arg)],
        origin: OriginId(origin),
    };
    let valid_names = |dst: u32, args: &[u32]| Inst::Intrinsic {
        dst: Slot(dst),
        intrinsic: CompilerIntrinsic::FsValidNames,
        args: args.iter().copied().map(Slot).collect(),
        origin: OriginId::NONE,
    };
    let build = |dst: u32, cells: &[u32]| Inst::Build {
        dst: Slot(dst),
        kind: ObjectKind::Tuple,
        variant: 0,
        cells: cells.iter().copied().map(Slot).collect(),
    };
    let cell = |dst: u32, object: u32| Inst::Cell {
        dst: Slot(dst),
        object: Slot(object),
        index: 0,
    };
    let variant = |dst: u32, object: u32| Inst::Variant {
        dst: Slot(dst),
        object: Slot(object),
    };
    let sealed = |dst: u32, object: u32| Inst::Sealed {
        dst: Slot(dst),
        object: Slot(object),
    };
    let function = |dst: u32, function: u32, captures: &[u32]| Inst::Function {
        dst: Slot(dst),
        function: FuncId(function),
        captures: captures.iter().copied().map(Slot).collect(),
    };
    vec![
        inst_case(0, scalar(9, 0), unknown_slot()),
        inst_case(2, scalar(1, 0), write_of_full()),
        inst_case(0, constant(3, 5), VerifyErrorKind::UnknownConstant(5)),
        inst_case(0, constant(9, 0), unknown_slot()),
        inst_case(2, constant(1, 0), write_of_full()),
        inst_case(1, copy(3, 9), unknown_slot()),
        inst_case(1, copy(3, 2), read_of_empty()),
        inst_case(2, copy(1, 0), write_of_full()),
        inst_case(1, moved(3, 9), unknown_slot()),
        inst_case(1, moved(3, 2), read_of_empty()),
        inst_case(2, moved(1, 0), write_of_full()),
        inst_case(0, Inst::Drop { slot: Slot(9) }, unknown_slot()),
        inst_case(
            1,
            op(3, &[0]),
            VerifyErrorKind::Arity {
                expected: 2,
                found: 1,
            },
        ),
        inst_case_with(
            vec![
                Inst::Scalar {
                    dst: Slot(0),
                    class: ScalarClass::I32,
                    bits: 7,
                },
                scalar(1, 7),
            ],
            Inst::Op {
                dst: Slot(3),
                op: ScalarOp::Int(IntOp::Add, IntegerType::I64),
                args: vec![Slot(0), Slot(1)],
            },
            VerifyErrorKind::ClassMismatch {
                slot: Slot(0),
                expected: ExpectedClass::Scalar(ScalarClass::I64),
                found: ValueClass::Scalar(ScalarClass::I32),
            },
        ),
        inst_case(1, op(3, &[0, 9]), unknown_slot()),
        inst_case(1, op(3, &[0, 2]), read_of_empty()),
        inst_case(2, op(1, &[0, 0]), write_of_full()),
        inst_case(
            1,
            intrinsic(3, 0, 7),
            VerifyErrorKind::UnknownOrigin(OriginId(7)),
        ),
        inst_case(1, intrinsic(3, 9, 0), unknown_slot()),
        inst_case(1, intrinsic(3, 2, 0), read_of_empty()),
        inst_case(2, intrinsic(1, 0, 0), write_of_full()),
        inst_case(
            1,
            Inst::Intrinsic {
                dst: Slot(3),
                intrinsic: CompilerIntrinsic::Convert(IntegerType::U8, IntegerType::U8),
                args: vec![Slot(0)],
                origin: OriginId::NONE,
            },
            VerifyErrorKind::UnknownIntrinsic(CompilerIntrinsic::Convert(
                IntegerType::U8,
                IntegerType::U8,
            )),
        ),
        inst_case(
            1,
            valid_names(3, &[0, 0]),
            VerifyErrorKind::Arity {
                expected: 1,
                found: 2,
            },
        ),
        inst_case(
            1,
            valid_names(3, &[0]),
            VerifyErrorKind::ClassMismatch {
                slot: Slot(0),
                expected: ExpectedClass::Ref,
                found: ValueClass::Scalar(ScalarClass::I64),
            },
        ),
        inst_case(
            0,
            Inst::Build {
                dst: Slot(3),
                kind: ObjectKind::Grant,
                variant: 0,
                cells: Vec::new(),
            },
            VerifyErrorKind::SealedKindBuilt(ObjectKind::Grant),
        ),
        inst_case(
            2,
            Inst::Build {
                dst: Slot(3),
                kind: ObjectKind::Interface,
                variant: 0,
                cells: vec![Slot(0), Slot(1)],
            },
            VerifyErrorKind::ClassMismatch {
                slot: Slot(1),
                expected: ExpectedClass::Type,
                found: ValueClass::Scalar(ScalarClass::I64),
            },
        ),
        inst_case(
            2,
            Inst::Build {
                dst: Slot(3),
                kind: ObjectKind::Wrapper,
                variant: 0,
                cells: vec![Slot(0), Slot(1)],
            },
            VerifyErrorKind::Arity {
                expected: 1,
                found: 2,
            },
        ),
        inst_case(
            1,
            build(3, &[0, 0]),
            VerifyErrorKind::ConsumedTwice(Slot(0)),
        ),
        // A record no more than a tuple: no cell of a product is a slot that
        // another cell of it already took.
        inst_case(
            1,
            Inst::Build {
                dst: Slot(3),
                kind: ObjectKind::Record,
                variant: 0,
                cells: vec![Slot(0), Slot(0)],
            },
            VerifyErrorKind::ConsumedTwice(Slot(0)),
        ),
        inst_case(1, build(3, &[9]), unknown_slot()),
        inst_case(1, build(3, &[2]), read_of_empty()),
        inst_case(2, build(1, &[0]), write_of_full()),
        inst_case(
            1,
            cell(3, 0),
            VerifyErrorKind::ClassMismatch {
                slot: Slot(0),
                expected: ExpectedClass::Object,
                found: ValueClass::Scalar(ScalarClass::I64),
            },
        ),
        inst_case(1, cell(3, 9), unknown_slot()),
        inst_case(1, cell(3, 2), read_of_empty()),
        inst_case_with(
            vec![build(0, &[]), scalar(1, 0)],
            cell(1, 0),
            write_of_full(),
        ),
        inst_case(
            1,
            variant(3, 0),
            VerifyErrorKind::ClassMismatch {
                slot: Slot(0),
                expected: ExpectedClass::Object,
                found: ValueClass::Scalar(ScalarClass::I64),
            },
        ),
        inst_case(1, variant(3, 9), unknown_slot()),
        inst_case(1, variant(3, 2), read_of_empty()),
        inst_case_with(
            vec![build(0, &[]), scalar(1, 0)],
            variant(1, 0),
            write_of_full(),
        ),
        inst_case(
            1,
            sealed(3, 0),
            VerifyErrorKind::ClassMismatch {
                slot: Slot(0),
                expected: ExpectedClass::Object,
                found: ValueClass::Scalar(ScalarClass::I64),
            },
        ),
        inst_case(1, sealed(3, 9), unknown_slot()),
        inst_case(1, sealed(3, 2), read_of_empty()),
        inst_case_with(
            vec![build(0, &[]), scalar(1, 0)],
            sealed(1, 0),
            write_of_full(),
        ),
        inst_case(
            0,
            function(3, 9, &[]),
            VerifyErrorKind::UnknownFunction(FuncId(9)),
        ),
        inst_case(
            0,
            function(3, 1, &[]),
            VerifyErrorKind::FunctionValueWithoutEnvironment(FuncId(1)),
        ),
        inst_case(
            1,
            function(3, 2, &[0, 0]),
            VerifyErrorKind::ConsumedTwice(Slot(0)),
        ),
        inst_case(1, function(3, 2, &[9]), unknown_slot()),
        inst_case(1, function(3, 2, &[2]), read_of_empty()),
        inst_case(2, function(1, 2, &[0]), write_of_full()),
        typed(inst_case(
            0,
            descriptor(0, 4),
            VerifyErrorKind::UnknownType(TypeRef(4)),
        )),
        typed(inst_case(
            0,
            descriptor(0, 2),
            VerifyErrorKind::OpenType {
                node: TypeRef(2),
                arity: 1,
            },
        )),
        typed(inst_case(
            0,
            descriptor(0, 3),
            VerifyErrorKind::OpenType {
                node: TypeRef(3),
                arity: 1,
            },
        )),
        typed(inst_case(0, descriptor(9, 1), unknown_slot())),
        typed(inst_case(2, descriptor(1, 1), write_of_full())),
        typed(inst_case(
            0,
            instantiate(0, 4, &[]),
            VerifyErrorKind::UnknownType(TypeRef(4)),
        )),
        typed(inst_case(
            0,
            instantiate(0, 3, &[]),
            VerifyErrorKind::TypeArity {
                node: TypeRef(3),
                expected: 1,
                found: 0,
            },
        )),
        typed(inst_case_with(
            vec![descriptor(0, 0), descriptor(1, 0)],
            instantiate(3, 3, &[0, 1]),
            VerifyErrorKind::TypeArity {
                node: TypeRef(3),
                expected: 1,
                found: 2,
            },
        )),
        typed(inst_case(0, instantiate(0, 3, &[9]), unknown_slot())),
        typed(inst_case(0, instantiate(0, 3, &[2]), read_of_empty())),
        typed(inst_case(
            1,
            instantiate(3, 3, &[0]),
            VerifyErrorKind::ClassMismatch {
                slot: Slot(0),
                expected: ExpectedClass::Type,
                found: ValueClass::Scalar(ScalarClass::I64),
            },
        )),
        typed(inst_case_with(
            vec![descriptor(0, 0)],
            instantiate(9, 3, &[0]),
            unknown_slot(),
        )),
        typed(inst_case_with(
            vec![descriptor(0, 0), descriptor(1, 0)],
            instantiate(1, 3, &[0]),
            write_of_full(),
        )),
    ]
}

fn instantiate(dst: u32, ty: u32, args: &[u32]) -> Inst {
    Inst::Instantiate {
        dst: Slot(dst),
        ty: TypeRef(ty),
        args: args.iter().copied().map(Slot).collect(),
    }
}

fn descriptor(dst: u32, ty: u32) -> Inst {
    Inst::Type {
        dst: Slot(dst),
        ty: TypeRef(ty),
    }
}

/// `case` over the table of `I32` (0), `List(I32)` (1), the first type
/// parameter (2) and a list of it (3): two closed nodes and two open ones.
fn typed(mut case: Case) -> Case {
    let node = |form, components: &[u32]| TypeNode {
        form,
        head: 0,
        components: components.iter().copied().map(TypeRef).collect(),
    };
    case.program = case.program.with_types(
        vec![
            node(TypeForm::I32, &[]),
            node(TypeForm::List, &[0]),
            node(TypeForm::Param, &[]),
            node(TypeForm::List, &[2]),
        ],
        Vec::new(),
    );
    case
}

fn terminator_cases() -> Vec<Case> {
    let branch = |cond: u32, then_block: u32| Terminator::Branch {
        cond: Slot(cond),
        then_block: BlockId(then_block),
        else_block: BlockId(1),
    };
    let switch = |value: u32, default: u32| Terminator::Switch {
        value: Slot(value),
        targets: vec![BlockId(1)],
        default: BlockId(default),
    };
    let call = |callee: Callee, args: &[u32], dst: u32, resume: u32| Terminator::Call {
        callee,
        args: args.iter().copied().map(Slot).collect(),
        dst: Slot(dst),
        resume: BlockId(resume),
    };
    let tail = |callee: Callee, args: &[u32]| Terminator::TailCall {
        callee,
        args: args.iter().copied().map(Slot).collect(),
    };
    let global = |global: u32, dst: u32, resume: u32| Terminator::Global {
        global: GlobalId(global),
        dst: Slot(dst),
        resume: BlockId(resume),
    };
    let direct = |function: u32| Callee::Direct(FuncId(function));
    let arity = VerifyErrorKind::Arity {
        expected: 1,
        found: 2,
    };
    vec![
        term_case(0, Terminator::Jump(BlockId(9)), unknown_block()),
        term_case_with(
            vec![Inst::Constant {
                dst: Slot(0),
                constant: ConstId(0),
            }],
            branch(0, 1),
            VerifyErrorKind::ClassMismatch {
                slot: Slot(0),
                expected: ExpectedClass::IntScalar,
                found: ValueClass::Ref,
            },
        ),
        term_case(0, branch(9, 1), unknown_slot()),
        term_case(0, branch(2, 1), read_of_empty()),
        term_case(1, branch(0, 9), unknown_block()),
        term_case_with(
            vec![Inst::Constant {
                dst: Slot(0),
                constant: ConstId(0),
            }],
            switch(0, 1),
            VerifyErrorKind::ClassMismatch {
                slot: Slot(0),
                expected: ExpectedClass::IntScalar,
                found: ValueClass::Ref,
            },
        ),
        term_case(0, switch(9, 1), unknown_slot()),
        term_case(0, switch(2, 1), read_of_empty()),
        term_case(1, switch(0, 9), unknown_block()),
        term_case(
            0,
            call(direct(9), &[], 3, 1),
            VerifyErrorKind::UnknownFunction(FuncId(9)),
        ),
        term_case(
            0,
            call(direct(2), &[], 3, 1),
            VerifyErrorKind::DirectCallNeedsEnvironment(FuncId(2)),
        ),
        term_case(2, call(direct(1), &[0, 1], 3, 1), arity.clone()),
        term_case(
            1,
            call(Callee::Indirect(Slot(0), OriginId(7)), &[], 3, 1),
            VerifyErrorKind::UnknownOrigin(OriginId(7)),
        ),
        term_case(
            1,
            tail(Callee::Indirect(Slot(0), OriginId(7)), &[]),
            VerifyErrorKind::UnknownOrigin(OriginId(7)),
        ),
        term_case(
            1,
            call(
                Callee::Indirect(Slot(0), vibra_exec::OriginId::NONE),
                &[],
                3,
                1,
            ),
            VerifyErrorKind::ClassMismatch {
                slot: Slot(0),
                expected: ExpectedClass::Ref,
                found: ValueClass::Scalar(ScalarClass::I64),
            },
        ),
        term_case(
            1,
            call(
                Callee::Indirect(Slot(0), vibra_exec::OriginId::NONE),
                &[0],
                3,
                1,
            ),
            VerifyErrorKind::ConsumedTwice(Slot(0)),
        ),
        term_case(0, call(direct(1), &[9], 3, 1), unknown_slot()),
        term_case(0, call(direct(1), &[2], 3, 1), read_of_empty()),
        term_case(2, call(direct(1), &[0], 1, 1), write_of_full()),
        term_case(1, call(direct(1), &[0], 3, 9), unknown_block()),
        term_case(
            0,
            tail(direct(9), &[]),
            VerifyErrorKind::UnknownFunction(FuncId(9)),
        ),
        term_case(
            0,
            tail(direct(2), &[]),
            VerifyErrorKind::DirectCallNeedsEnvironment(FuncId(2)),
        ),
        term_case(2, tail(direct(1), &[0, 1]), arity),
        term_case(
            1,
            tail(Callee::Indirect(Slot(0), vibra_exec::OriginId::NONE), &[]),
            VerifyErrorKind::ClassMismatch {
                slot: Slot(0),
                expected: ExpectedClass::Ref,
                found: ValueClass::Scalar(ScalarClass::I64),
            },
        ),
        term_case(
            1,
            tail(Callee::Indirect(Slot(0), vibra_exec::OriginId::NONE), &[0]),
            VerifyErrorKind::ConsumedTwice(Slot(0)),
        ),
        term_case(0, tail(direct(1), &[9]), unknown_slot()),
        term_case(0, tail(direct(1), &[2]), read_of_empty()),
        term_case(0, global(5, 3, 1), VerifyErrorKind::UnknownGlobal(5)),
        term_case(0, global(0, 9, 1), unknown_slot()),
        term_case(2, global(0, 1, 1), write_of_full()),
        term_case(0, global(0, 3, 9), unknown_block()),
        term_case(0, ret(9), unknown_slot()),
        term_case(0, ret(2), read_of_empty()),
        term_case(
            0,
            Terminator::Trap {
                trap: Trap::InvalidHostValue,
                origin: OriginId(7),
            },
            VerifyErrorKind::UnknownOrigin(OriginId(7)),
        ),
    ]
}

/// The rejections of an entry with parameters: a program whose entry takes
/// one parameter and carries two, and one whose optional parameter carries an
/// index no `Option` has, both rejected before any function is read, and one
/// whose entry adds a number to its parameter, which holds a reference.
fn entry_param_cases() -> Vec<Case> {
    let leaf = |name: &str| EntryParam {
        leaf: name.to_owned(),
        optional: None,
    };
    let entry = |blocks: Vec<Block>, params: Vec<EntryParam>| {
        Program::new(vec![Function::new("main", 1, false, 3, blocks)], FuncId(0))
            .with_entry_params(params)
    };
    vec![
        Case {
            kind: InstKind::EntryParams,
            rejection: VerifyErrorKind::EntryParamCount {
                expected: 1,
                found: 2,
            },
            program: entry(
                vec![block(Vec::new(), ret(0))],
                vec![leaf("@dir"), leaf("@log")],
            ),
            at: (None, None),
        },
        Case {
            kind: InstKind::EntryParams,
            rejection: VerifyErrorKind::InvalidOptionIndices {
                param: 0,
                some: 2,
                none: 1,
            },
            program: entry(
                vec![block(Vec::new(), ret(0))],
                vec![EntryParam {
                    optional: Some((2, 1)),
                    ..leaf("@log")
                }],
            ),
            at: (None, None),
        },
        Case {
            kind: InstKind::EntryParams,
            rejection: VerifyErrorKind::ClassMismatch {
                slot: Slot(0),
                expected: ExpectedClass::Scalar(ScalarClass::I64),
                found: ValueClass::Ref,
            },
            program: entry(
                vec![block(
                    vec![
                        scalar(1, 1),
                        Inst::Op {
                            dst: Slot(2),
                            op: ScalarOp::I64Add,
                            args: vec![Slot(0), Slot(1)],
                        },
                    ],
                    ret(2),
                )],
                vec![leaf("@dir")],
            ),
            at: FIRST_BLOCK,
        },
    ]
}

/// Both parameters of the plan body must be I64. The accepted program
/// borrows the same plan twice, first by Call and then by TailCall.
fn plans() -> Program {
    let callee = Callee::Plan {
        plan: Slot(2),
        origin: OriginId::NONE,
    };
    let mut program = shell(vec![
        block(
            vec![
                scalar(0, 3),
                scalar(1, 5),
                Inst::Plan {
                    dst: Slot(2),
                    function: FuncId(1),
                    captures: vec![Slot(0), Slot(1)],
                },
            ],
            Terminator::Call {
                callee,
                args: vec![],
                dst: Slot(0),
                resume: BlockId(1),
            },
        ),
        block(
            vec![],
            Terminator::TailCall {
                callee,
                args: vec![],
            },
        ),
    ]);
    program.functions[1] = Function::new(
        "sum",
        2,
        false,
        3,
        vec![block(
            vec![Inst::Op {
                dst: Slot(2),
                op: ScalarOp::I64Add,
                args: vec![Slot(0), Slot(1)],
            }],
            ret(2),
        )],
    );
    program
}

fn plan_cases() -> Vec<Case> {
    use VerifyErrorKind as Error;
    let mut cases = Vec::new();
    let mut reject = |kind, rejection, change: fn(&mut Block)| {
        let mut program = plans();
        change(&mut program.functions[0].blocks[0]);
        cases.push(Case {
            kind,
            rejection,
            program,
            at: FIRST_BLOCK,
        });
    };
    let plan = InstKind::Plan;
    reject(plan, Error::UnknownFunction(FuncId(9)), |b| {
        if let Inst::Plan { function, .. } = &mut b.insts[2] {
            *function = FuncId(9);
        }
    });
    reject(plan, Error::DirectCallNeedsEnvironment(FuncId(2)), |b| {
        if let Inst::Plan { function, .. } = &mut b.insts[2] {
            *function = FuncId(2);
        }
    });
    reject(
        plan,
        Error::Arity {
            expected: 2,
            found: 1,
        },
        |b| {
            if let Inst::Plan { captures, .. } = &mut b.insts[2] {
                captures.pop();
            }
        },
    );
    reject(
        plan,
        Error::ClassMismatch {
            slot: Slot(1),
            expected: ExpectedClass::Scalar(ScalarClass::I64),
            found: ValueClass::Ref,
        },
        |b| {
            b.insts[1] = Inst::Constant {
                dst: Slot(1),
                constant: ConstId(0),
            }
        },
    );
    reject(plan, Error::ConsumedTwice(Slot(0)), |b| {
        if let Inst::Plan { captures, .. } = &mut b.insts[2] {
            captures[1] = Slot(0);
        }
    });
    reject(plan, unknown_slot(), |b| {
        if let Inst::Plan { captures, .. } = &mut b.insts[2] {
            captures[1] = Slot(9);
        }
    });
    reject(plan, Error::ReadOfEmpty(Slot(1)), |b| {
        b.insts.remove(1);
    });
    reject(plan, Error::WriteOfFull(Slot(2)), |b| {
        b.insts.insert(0, scalar(2, 0))
    });
    reject(plan, Error::WriteOfFull(Slot(1)), |b| {
        if let Inst::Plan { dst, .. } = &mut b.insts[2] {
            *dst = Slot(1);
        }
    });

    let await_kind = InstKind::Await;
    reject(
        await_kind,
        Error::ClassMismatch {
            slot: Slot(2),
            expected: ExpectedClass::Plan,
            found: ValueClass::Ref,
        },
        |b| {
            b.insts[2] = Inst::Build {
                dst: Slot(2),
                kind: ObjectKind::Tuple,
                variant: 0,
                cells: vec![Slot(0), Slot(1)],
            }
        },
    );
    reject(
        await_kind,
        Error::ClassMismatch {
            slot: Slot(2),
            expected: ExpectedClass::Ref,
            found: ValueClass::Scalar(ScalarClass::I64),
        },
        |b| b.insts[2] = scalar(2, 0),
    );
    reject(
        await_kind,
        Error::Arity {
            expected: 0,
            found: 1,
        },
        |b| {
            b.insts.push(scalar(3, 1));
            if let Terminator::Call { args, .. } = &mut b.term {
                args.push(Slot(3));
            }
        },
    );
    reject(await_kind, Error::ConsumedTwice(Slot(2)), |b| {
        if let Terminator::Call { args, .. } = &mut b.term {
            args.push(Slot(2));
        }
    });
    reject(await_kind, Error::UnknownOrigin(OriginId(1)), |b| {
        if let Terminator::Call {
            callee: Callee::Plan { origin, .. },
            ..
        } = &mut b.term
        {
            *origin = OriginId(1);
        }
    });
    reject(await_kind, unknown_slot(), |b| {
        if let Terminator::Call {
            callee: Callee::Plan { plan, .. },
            ..
        } = &mut b.term
        {
            *plan = Slot(9);
        }
    });
    reject(await_kind, read_of_empty(), |b| {
        b.insts.push(Inst::Drop { slot: Slot(2) })
    });
    reject(await_kind, Error::WriteOfFull(Slot(2)), |b| {
        if let Terminator::Call { dst, .. } = &mut b.term {
            *dst = Slot(2);
        }
    });
    reject(await_kind, unknown_block(), |b| {
        if let Terminator::Call { resume, .. } = &mut b.term {
            *resume = BlockId(9);
        }
    });
    cases
}

#[test]
fn atk_native_verify_plan() {
    let accepted = plans();
    assert_eq!(verify(&accepted), Ok(()));
    let text = accepted.to_string();
    assert!(text.contains("s2 = plan f1 "));
    assert!(text.contains("call await s2 o0 "));
    assert!(text.contains("tailcall await s2 o0 "));
    for case in plan_cases() {
        assert_eq!(verify(&case.program).unwrap_err().kind, case.rejection);
        // The same callee rule applies to a tail transfer.
        if case.kind == InstKind::Await
            && !matches!(
                case.rejection,
                VerifyErrorKind::WriteOfFull(_) | VerifyErrorKind::UnknownBlock(_)
            )
        {
            let mut tail = case.program;
            let blocks = &mut tail.functions[0].blocks;
            blocks.pop();
            if let Terminator::Call { callee, args, .. } = blocks[0].term.clone() {
                blocks[0].term = Terminator::TailCall { callee, args };
            }
            assert_eq!(verify(&tail).unwrap_err().kind, case.rejection);
        }
    }
    let mut tail = accepted;
    tail.functions[0].blocks.remove(0);
    tail.functions[0].blocks[0].insts = plans().functions[0].blocks[0].insts.clone();
    assert_eq!(verify(&tail), Ok(()));
    assert!(tail.kinds().contains(&InstKind::Await));
}

fn world_cases() -> Vec<Case> {
    use VerifyErrorKind as Error;
    let mut cases = Vec::new();
    let mut reject = |rejection, insts, args, dst, resume| {
        let mut program = InstKind::TestWorld.example();
        let b = &mut program.functions[0].blocks[0];
        b.insts = insts;
        b.term = Terminator::TestWorld {
            op: Some(vibra_ir::external::host::TestWorldOp::Random),
            args,
            dst: Slot(dst),
            resume: BlockId(resume),
        };
        cases.push(Case {
            kind: InstKind::TestWorld,
            rejection,
            program,
            at: FIRST_BLOCK,
        });
    };
    reject(
        Error::Arity {
            expected: 1,
            found: 0,
        },
        vec![],
        vec![],
        0,
        1,
    );
    reject(unknown_slot(), vec![], vec![Slot(9)], 0, 1);
    reject(Error::ReadOfEmpty(Slot(0)), vec![], vec![Slot(0)], 0, 1);
    reject(
        Error::ClassMismatch {
            slot: Slot(0),
            expected: ExpectedClass::Ref,
            found: ValueClass::Scalar(ScalarClass::I64),
        },
        vec![scalar(0, 0)],
        vec![Slot(0)],
        0,
        1,
    );
    for (error, full) in [
        (unknown_block(), false),
        (Error::WriteOfFull(Slot(0)), true),
    ] {
        let mut program = InstKind::TestWorld.example();
        let block = &mut program.functions[0].blocks[0];
        if full {
            block.insts.push(scalar(0, 0));
        } else if let Terminator::TestWorld { resume, .. } = &mut block.term {
            *resume = BlockId(9);
        }
        cases.push(Case {
            kind: InstKind::TestWorld,
            rejection: error,
            program,
            at: FIRST_BLOCK,
        });
    }
    cases
}

#[test]
fn borrowed_host_operands_are_bounded_by_the_frame() {
    // V4 checks classes, not object kinds. Borrow the same reference twice
    // to reach the frame bound without consuming either argument.
    let mut program = InstKind::Host.example();
    let f = &mut program.functions[0];
    f.slots = 2;
    f.blocks[0].insts.clear();
    if let Terminator::Host { op, args, dst, .. } = &mut f.blocks[0].term {
        *op = HostOp::FsWriteText;
        *args = vec![Slot(0); 2];
        *dst = Slot(1);
    }
    f.blocks[1].term = ret(1);
    assert_eq!(verify(&program), Ok(()));
    if let Terminator::Host { args, .. } = &mut program.functions[0].blocks[0].term {
        args.push(Slot(0));
    }
    assert_eq!(
        verify(&program).unwrap_err().kind,
        VerifyErrorKind::FrameTooSmall
    );
    program.functions[0].slots = 3;
    assert_eq!(
        verify(&program).unwrap_err().kind,
        VerifyErrorKind::Arity {
            expected: 2,
            found: 3
        }
    );
}

/// Borrowed lists can repeat a slot, so three operands fit the indices of a
/// two-slot frame. Each program is valid but for the frame of `main`, and its
/// faulty instruction or terminator ends block 0.
fn frame_bound_probes() -> Vec<(InstKind, Program)> {
    let triple = || vec![Slot(0); 3];

    // A node whose one parameter stands at position 2 has arity three.
    let mut instantiate = InstKind::Instantiate.example();
    instantiate.types[2].head = 2;
    let block = &mut instantiate.functions[0].blocks[0];
    block.insts.truncate(2);
    let Some(Inst::Instantiate { args, .. }) = block.insts.last_mut() else {
        panic!("the example instantiates")
    };
    *args = triple();

    let mut select = InstKind::Select.example();
    select.implementations[0].arguments = vec![TypeRef(0); 3];
    let block = &mut select.functions[0].blocks[0];
    block.insts.truncate(2);
    *selection(block).4 = triple();

    // The receiver, the arguments, and the variables may be one reference.
    let mut world = InstKind::Host.example();
    let main = &mut world.functions[0];
    main.slots = 2;
    main.blocks[0].insts.clear();
    main.blocks[0].term = Terminator::TestWorld {
        op: Some(vibra_ir::external::host::TestWorldOp::Environment),
        args: triple(),
        dst: Slot(1),
        resume: BlockId(1),
    };
    main.blocks[1].term = ret(1);

    let mut probes = vec![
        (InstKind::Instantiate, instantiate),
        (InstKind::Select, select),
        (InstKind::TestWorld, world),
    ];
    // Nothing is observed of the class of a cell, so one slot may stand for
    // the sequence and both of its bounds.
    for intrinsic in [
        CompilerIntrinsic::ListSlice,
        CompilerIntrinsic::StrSlice,
        CompilerIntrinsic::BytesSlice,
    ] {
        let mut slice = InstKind::Cell.example();
        let main = &mut slice.functions[0];
        main.slots = 2;
        main.blocks[0] = slice_block(intrinsic);
        probes.push((InstKind::Intrinsic, slice));
    }
    probes
}

/// The slice of `intrinsic` over a cell of an empty list, which only the
/// runtime refuses to read, in the slot all three operands name.
fn slice_block(intrinsic: CompilerIntrinsic) -> Block {
    block(
        vec![
            Inst::Build {
                dst: Slot(0),
                kind: ObjectKind::List,
                variant: 0,
                cells: Vec::new(),
            },
            Inst::Cell {
                dst: Slot(1),
                object: Slot(0),
                index: 0,
            },
            Inst::Drop { slot: Slot(0) },
            Inst::Intrinsic {
                dst: Slot(0),
                intrinsic,
                args: vec![Slot(1); 3],
                origin: OriginId::NONE,
            },
        ],
        ret(0),
    )
}

fn frame_bound_cases() -> Vec<Case> {
    frame_bound_probes()
        .into_iter()
        .map(|(kind, program)| Case {
            kind,
            rejection: VerifyErrorKind::FrameTooSmall,
            program,
            at: FIRST_BLOCK,
        })
        .collect()
}

#[test]
fn every_borrowed_operand_list_is_bounded_by_the_frame() {
    for (kind, mut program) in frame_bound_probes() {
        assert_eq!(program.functions[0].slots, 2, "{kind:?}");
        let refused = verify(&program).map_err(|e| (e.kind, e.function, e.block));
        assert_eq!(
            refused,
            Err((VerifyErrorKind::FrameTooSmall, FIRST_BLOCK.0, FIRST_BLOCK.1)),
            "{kind:?}:\n{program}"
        );
        program.functions[0].slots = 3;
        assert_eq!(verify(&program), Ok(()), "{kind:?}:\n{program}");
    }
}
fn host_cases() -> Vec<Case> {
    use VerifyErrorKind as Error;
    let mut cases = Vec::new();
    let mut reject = |rejection, change: fn(&mut Block)| {
        let mut program = InstKind::Host.example();
        change(&mut program.functions[0].blocks[0]);
        cases.push(Case {
            kind: InstKind::Host,
            rejection,
            program,
            at: FIRST_BLOCK,
        });
    };
    reject(Error::FrameTooSmall, |b| {
        if let Terminator::Host { args, .. } = &mut b.term {
            *args = vec![Slot(1); 4];
        }
    });
    reject(Error::ReadOfEmpty(Slot(0)), |b| {
        b.insts.push(Inst::Drop { slot: Slot(0) })
    });
    reject(Error::ReadOfEmpty(Slot(1)), |b| {
        b.insts.push(Inst::Drop { slot: Slot(1) })
    });
    reject(unknown_slot(), |b| {
        if let Terminator::Host { grant, .. } = &mut b.term {
            *grant = Slot(9);
        }
    });
    reject(
        Error::Arity {
            expected: 1,
            found: 0,
        },
        |b| {
            if let Terminator::Host { args, .. } = &mut b.term {
                args.clear();
            }
        },
    );
    reject(Error::WriteOfFull(Slot(2)), |b| b.insts.push(scalar(2, 3)));
    reject(unknown_block(), |b| {
        if let Terminator::Host { resume, .. } = &mut b.term {
            *resume = BlockId(9);
        }
    });
    let shape_error = || Error::InvalidReplyShape(HostOp::FsReadText);
    reject(shape_error(), |b| {
        if let Terminator::Host { shape, .. } = &mut b.term {
            shape.cases.pop();
        }
    });
    reject(shape_error(), |b| {
        if let Terminator::Host { shape, .. } = &mut b.term {
            shape.cases[1].0 = "notFound";
        }
    });
    reject(shape_error(), |b| {
        if let Terminator::Host { shape, .. } = &mut b.term {
            shape.cases[1].0 = "closed";
        }
    });
    reject(shape_error(), |b| {
        if let Terminator::Host { shape, .. } = &mut b.term {
            shape.cases[1].1 = 0;
        }
    });
    reject(shape_error(), |b| {
        if let Terminator::Host { shape, .. } = &mut b.term {
            shape.cases[0].1 = u32::MAX;
        }
    });
    reject(shape_error(), |b| {
        if let Terminator::Host { shape, .. } = &mut b.term {
            shape.ok = shape.err;
        }
    });
    reject(shape_error(), |b| {
        if let Terminator::Host { shape, .. } = &mut b.term {
            shape.err = 2;
        }
    });
    for slot in [0, 1] {
        let mut program = InstKind::Host.example();
        let b = &mut program.functions[0].blocks[0];
        b.insts
            .extend([Inst::Drop { slot: Slot(slot) }, scalar(slot, 0)]);
        cases.push(Case {
            kind: InstKind::Host,
            rejection: Error::ClassMismatch {
                slot: Slot(slot),
                expected: ExpectedClass::Ref,
                found: ValueClass::Scalar(ScalarClass::I64),
            },
            program,
            at: FIRST_BLOCK,
        });
    }
    cases
}

#[test]
fn atk_native_verify_host() {
    let mut accepted = InstKind::Host.example();
    // Both inputs remain full across the checkpoint.
    accepted.functions[0].slots += 2;
    accepted.functions[0].blocks[1].insts.extend([
        Inst::Copy {
            dst: Slot(3),
            src: Slot(0),
        },
        Inst::Copy {
            dst: Slot(4),
            src: Slot(1),
        },
    ]);
    assert_eq!(verify(&accepted), Ok(()));
    assert_eq!(accepted.host_symbols(), BTreeSet::from(["fs.readText"]));
    assert!(accepted.to_string().contains("ok=0 err=1 [notFound=0, "));
    for case in host_cases() {
        assert_eq!(verify(&case.program).unwrap_err().kind, case.rejection);
    }
}

/// The violations of the type table's rule, which is no part of a function.
fn type_cases() -> Vec<Case> {
    super::types::refused_tables()
        .into_iter()
        .map(|(_, nodes, heads, rejection)| Case {
            kind: InstKind::Types,
            rejection,
            program: super::types::with_table(nodes, heads),
            at: (None, None),
        })
        .collect()
}

/// The example of a selection with its `main` cut after the selection, which
/// `change` then makes faulty.
fn select_case(rejection: VerifyErrorKind, change: impl FnOnce(&mut Block)) -> Case {
    let mut program = InstKind::Select.example();
    let main = &mut program.functions[0].blocks[0];
    main.insts.truncate(2);
    change(main);
    Case {
        kind: InstKind::Select,
        rejection,
        program,
        at: FIRST_BLOCK,
    }
}

/// The fields of the selection of `block`, the last instruction.
fn selection(
    block: &mut Block,
) -> (&mut Slot, &mut u32, &mut Part, &mut Slot, &mut Vec<Slot>) {
    let Some(Inst::Select {
        dst,
        interface,
        part,
        receiver,
        arguments,
    }) = block.insts.last_mut()
    else {
        panic!("the example selects")
    };
    (dst, interface, part, receiver, arguments)
}

/// The violations of the rule of a selection.
fn select_cases() -> Vec<Case> {
    vec![
        select_case(VerifyErrorKind::UnknownInterface(5), |b| {
            *selection(b).1 = 5;
        }),
        select_case(
            VerifyErrorKind::Arity {
                expected: 0,
                found: 1,
            },
            |b| selection(b).4.push(Slot(0)),
        ),
        select_case(
            VerifyErrorKind::MissingMember {
                interface: 0,
                member: 1,
            },
            |b| *selection(b).2 = Part::Member(1),
        ),
        select_case(
            VerifyErrorKind::UnknownChoice {
                interface: 0,
                choice: 0,
            },
            |b| *selection(b).2 = Part::Choice(0),
        ),
        select_case(unknown_slot(), |b| *selection(b).3 = Slot(9)),
        select_case(VerifyErrorKind::ReadOfEmpty(Slot(1)), |b| {
            *selection(b).3 = Slot(1);
        }),
        select_case(
            VerifyErrorKind::ClassMismatch {
                slot: Slot(0),
                expected: ExpectedClass::Type,
                found: ValueClass::Scalar(ScalarClass::I64),
            },
            |b| b.insts[0] = scalar(0, 0),
        ),
        select_case(VerifyErrorKind::WriteOfFull(Slot(0)), |b| {
            *selection(b).0 = Slot(0);
        }),
    ]
}

/// The example of an implementation table over `I32` (0), the first type
/// parameter (1) and a list of it (2), with a function of one operand and an
/// environment (2), whose one row `change` then makes faulty.
fn implementation_case(
    rejection: VerifyErrorKind,
    change: impl FnOnce(&mut Vec<Implementation>),
) -> Case {
    let mut program = InstKind::Implementations.example();
    let node = |form, components: &[u32]| TypeNode {
        form,
        head: 0,
        components: components.iter().copied().map(TypeRef).collect(),
    };
    program = program.with_types(
        vec![
            node(TypeForm::I32, &[]),
            node(TypeForm::Param, &[]),
            node(TypeForm::List, &[1]),
        ],
        Vec::new(),
    );
    program.functions.push(Function::new(
        "other",
        1,
        true,
        2,
        vec![block(Vec::new(), ret(0))],
    ));
    change(&mut program.implementations);
    Case {
        kind: InstKind::Implementations,
        rejection,
        program,
        at: (None, None),
    }
}

/// The violations of the rule of the implementation table, which is no part
/// of a function.
fn implementation_cases() -> Vec<Case> {
    let second = |rows: &mut Vec<Implementation>| {
        let mut row = rows[0].clone();
        row.receiver = TypeRef(2);
        row.binders = 1;
        rows.push(row);
    };
    vec![
        implementation_case(VerifyErrorKind::UnknownType(TypeRef(9)), |rows| {
            rows[0].receiver = TypeRef(9);
        }),
        implementation_case(
            VerifyErrorKind::ImplementationScope {
                implementation: 0,
                node: TypeRef(2),
            },
            |rows| rows[0].receiver = TypeRef(2),
        ),
        implementation_case(
            VerifyErrorKind::UnfixedBinder {
                implementation: 0,
                binder: 0,
            },
            |rows| {
                rows[0].binders = 1;
                rows[0].choices.push(TypeRef(1));
            },
        ),
        implementation_case(
            VerifyErrorKind::ImplementationShape { implementation: 1 },
            |rows| {
                second(rows);
                rows[1].arguments.push(TypeRef(0));
            },
        ),
        implementation_case(
            VerifyErrorKind::ImplementationShape { implementation: 0 },
            |rows| rows[0].members.push((0, FuncId(1))),
        ),
        implementation_case(VerifyErrorKind::UnknownFunction(FuncId(9)), |rows| {
            rows[0].members[0].1 = FuncId(9);
        }),
        implementation_case(
            VerifyErrorKind::FunctionValueWithoutEnvironment(FuncId(0)),
            |rows| rows[0].members[0].1 = FuncId(0),
        ),
        implementation_case(
            VerifyErrorKind::MemberSignature {
                interface: 0,
                member: 0,
            },
            |rows| {
                second(rows);
                rows[1].members[0].1 = FuncId(2);
            },
        ),
    ]
}

/// A program rejected for each rejection of a selection and of the
/// implementation table.
pub(crate) fn selection_rejections() -> Vec<(Program, VerifyErrorKind)> {
    select_cases()
        .into_iter()
        .chain(implementation_cases())
        .map(|case| (case.program, case.rejection))
        .collect()
}

#[test]
fn a_selected_choice_is_a_descriptor() {
    // The choice of a row whose choice is `I32`, passed where a descriptor
    // is required.
    let mut program = InstKind::Select.example();
    program.implementations[0].choices.push(TypeRef(0));
    let main = &mut program.functions[0];
    main.slots = 4;
    let insts = &mut main.blocks[0].insts;
    *selection_at(insts, 1) = Part::Choice(0);
    insts.insert(
        2,
        Inst::Instantiate {
            dst: Slot(2),
            ty: TypeRef(0),
            args: Vec::new(),
        },
    );
    assert_eq!(verify(&program), Ok(()), "{program}");
    assert!(
        program
            .to_string()
            .contains("select interface=0 choice=0 s0 []")
    );
    // A choice is no function value: it cannot be called.
    let mut called = program.clone();
    called.functions[0].blocks[0].term = Terminator::TailCall {
        callee: Callee::Indirect(Slot(1), vibra_exec::OriginId::NONE),
        args: Vec::new(),
    };
    assert!(matches!(
        verify(&called).unwrap_err().kind,
        VerifyErrorKind::ClassMismatch {
            found: ValueClass::Type,
            ..
        }
    ));
}

fn selection_at(insts: &mut [Inst], at: usize) -> &mut Part {
    let Some(Inst::Select { part, .. }) = insts.get_mut(at) else {
        panic!("a selection")
    };
    part
}

#[test]
fn two_keys_sharing_a_receiver_are_two_rows_and_a_valid_second_row_verifies() {
    // A second row of the interface for `List(T)` beside the one for `I32`,
    // with a binder its receiver key fixes, verifies.
    let case = implementation_case(VerifyErrorKind::NoFunctions, |rows| {
        let mut row = rows[0].clone();
        row.receiver = TypeRef(2);
        row.binders = 1;
        row.choices = Vec::new();
        rows.push(row);
    });
    assert_eq!(verify(&case.program), Ok(()), "{}", case.program);
    assert!(case.program.to_string().contains(
        "i1 interface=0 binders=1 receiver=t2 arguments=[] choices=[] members=[0=f1]"
    ));
}

#[test]
fn the_verifier_suite_has_a_rejected_program_for_every_rejection_of_every_rule() {
    // One row per kind, and every name is a rejection the verifier has.
    let rows: Vec<InstKind> = RULES.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(rows, InstKind::ALL, "one row of RULES per kind, in order");
    let mut listed = BTreeSet::new();
    for (kind, rejections) in RULES {
        assert_eq!(rejections.is_empty(), *kind == InstKind::Reduce, "{kind:?}");
        for rejection in *rejections {
            assert!(
                super::kinds::NAMES.contains(rejection),
                "{kind:?} lists `{rejection}`, which is no rejection"
            );
            assert!(
                listed.insert((*kind, *rejection)),
                "{kind:?} lists `{rejection}` twice"
            );
        }
    }

    // Each case is rejected where it says, for exactly its rejection. A case
    // of an instruction or a terminator is rejected in block 0 of `main`, and
    // the faulty instruction or terminator is the last of that block.
    let mut covered = BTreeSet::new();
    let cases = instruction_cases()
        .into_iter()
        .chain(terminator_cases())
        .chain(entry_param_cases())
        .chain(plan_cases())
        .chain(world_cases())
        .chain(host_cases())
        .chain(frame_bound_cases())
        .chain(type_cases())
        .chain(select_cases())
        .chain(implementation_cases());
    for case in cases {
        let Case {
            kind,
            rejection,
            program,
            at,
        } = case;
        let error = verify(&program).expect_err("the case is invalid");
        assert_eq!(error.kind, rejection, "{kind:?}:\n{program}");
        assert_eq!((error.function, error.block), at, "{kind:?}:\n{program}");
        if !matches!(
            kind,
            InstKind::EntryParams | InstKind::Types | InstKind::Implementations
        ) {
            assert_eq!(at, FIRST_BLOCK, "{kind:?}:\n{program}");
        }
        assert!(program.kinds().contains(&kind));
        assert!(
            listed.contains(&(kind, rejection.name())),
            "{kind:?} is rejected for `{}`, which its row of RULES does not list",
            rejection.name()
        );
        covered.insert((kind, rejection.name()));
    }
    assert_eq!(
        covered, listed,
        "a rejection of RULES has no rejected program in the suite"
    );
}

#[test]
fn every_host_row_requires_its_reply_shape_and_arity() {
    use vibra_ir::external::host::HostType;
    for op in HostOp::ALL {
        let row = op.row();
        let mut program = InstKind::Host.example();
        let f = &mut program.functions[0];
        // Slot 0 holds the grant, 1 a reference and 2 a U64.
        f.slots = 4;
        f.blocks[0].insts.push(scalar(2, 0));
        f.blocks[1].term = ret(3);
        let args: Vec<_> = row
            .parameters
            .iter()
            .map(|p| match p.ty {
                HostType::U64 => Slot(2),
                HostType::Str | HostType::Bytes | HostType::RelativePath => Slot(1),
                _ => panic!("unclassified host parameter of {op:?}"),
            })
            .collect();
        let expected = args.len();
        f.blocks[0].term = Terminator::Host {
            op,
            grant: Slot(0),
            args,
            dst: Slot(3),
            resume: BlockId(1),
            shape: vibra_exec::ReplyShape {
                ok: 0,
                err: 1,
                cases: row.error.cases().into_iter().zip(0..).collect(),
            },
        };
        assert_eq!(verify(&program), Ok(()), "{op:?}");
        let mut bad = program.clone();
        if let Terminator::Host { shape, .. } = &mut bad.functions[0].blocks[0].term {
            shape.cases.pop().expect("each host error has cases");
        }
        assert_eq!(
            verify(&bad).unwrap_err().kind,
            VerifyErrorKind::InvalidReplyShape(op)
        );
        if let Terminator::Host { args, .. } = &mut program.functions[0].blocks[0].term
        {
            args.push(Slot(1));
        }
        assert_eq!(
            verify(&program).unwrap_err().kind,
            VerifyErrorKind::Arity {
                expected,
                found: expected + 1
            },
            "{op:?}"
        );
    }
}

#[test]
fn every_world_row_requires_the_receiver_and_labelled_arguments() {
    use vibra_ir::external::host::TestWorldOp;
    for op in TestWorldOp::ALL {
        let expected = 1 + op.row().labelled.len();
        let mut program = InstKind::Host.example();
        let f = &mut program.functions[0];
        f.blocks[0].insts.clear();
        f.blocks[0].term = Terminator::TestWorld {
            op: Some(op),
            args: vec![Slot(0); expected],
            dst: Slot(2),
            resume: BlockId(1),
        };
        assert_eq!(verify(&program), Ok(()), "{op:?}");
        if let Terminator::TestWorld { args, .. } =
            &mut program.functions[0].blocks[0].term
        {
            args.pop();
        }
        assert_eq!(
            verify(&program).unwrap_err().kind,
            VerifyErrorKind::Arity {
                expected,
                found: expected - 1
            },
            "{op:?}"
        );
    }
}
