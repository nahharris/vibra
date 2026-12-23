//! The text form of a program: exact, complete, and deterministic.

use vibra_diagnostics::ByteSpan;
use vibra_exec::{
    Block, BlockId, Callee, ConstId, Constant, EntryParam, FuncId, Function, GlobalId,
    Inst, ObjectKind, OriginId, Program, ScalarClass, ScalarOp, Slot, Terminator,
    TypeForm, TypeHead, TypeNode, TypeRef,
};
use vibra_ir::external::CompilerIntrinsic;
use vibra_ir::{SourceOrigin, Trap};

fn node(form: TypeForm, head: u32, components: &[u32]) -> TypeNode {
    TypeNode {
        form,
        head,
        components: components.iter().copied().map(TypeRef).collect(),
    }
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// Every form of head row, and nodes that name a row, a count and a position.
fn types() -> (Vec<TypeNode>, Vec<TypeHead>) {
    let io = || super::types::entity("std.io.Io", '0');
    (
        vec![
            node(TypeForm::I32, 0, &[]),
            node(TypeForm::List, 0, &[0]),
            node(TypeForm::Record, 0, &[0, 1]),
            node(TypeForm::Tuple, 2, &[1, 1]),
            node(TypeForm::Param, 1, &[]),
        ],
        vec![
            TypeHead::Record(names(&["a", "b"])),
            TypeHead::AtomSingleton("ok".to_owned()),
            TypeHead::Fn {
                positional: 1,
                labels: names(&["x"]),
            },
            TypeHead::Proc {
                positional: 0,
                labels: Vec::new(),
                effects: vec![io()],
            },
            TypeHead::Intent {
                effects: vec![io()],
            },
            TypeHead::Declared {
                entity: super::types::entity("std.option.Option", '1'),
                arguments: 1,
            },
            TypeHead::Interface {
                entity: super::types::entity("std.iter.Iter", '2'),
                positional: 0,
                associated: names(&["Item"]),
            },
        ],
    )
}

/// A program that uses every instruction, every terminator, and every table.
/// It is not meant to verify; the text form must print it all the same.
fn everything() -> Program {
    let main = Function::new(
        "main",
        0,
        false,
        6,
        vec![
            Block {
                insts: vec![
                    Inst::Scalar {
                        dst: Slot(0),
                        class: ScalarClass::I64,
                        bits: 7,
                    },
                    Inst::Constant {
                        dst: Slot(1),
                        constant: ConstId(0),
                    },
                    Inst::Copy {
                        dst: Slot(2),
                        src: Slot(0),
                    },
                    Inst::Move {
                        dst: Slot(3),
                        src: Slot(2),
                    },
                    Inst::Drop { slot: Slot(3) },
                    Inst::Op {
                        dst: Slot(2),
                        op: ScalarOp::I64Add,
                        args: vec![Slot(0), Slot(0)],
                    },
                    Inst::Intrinsic {
                        dst: Slot(3),
                        intrinsic: CompilerIntrinsic::StrLength,
                        args: vec![Slot(1)],
                        origin: OriginId(1),
                    },
                    Inst::Build {
                        dst: Slot(4),
                        kind: ObjectKind::Enum,
                        variant: 1,
                        cells: vec![Slot(3)],
                    },
                    Inst::Cell {
                        dst: Slot(5),
                        object: Slot(4),
                        index: 0,
                    },
                    Inst::Variant {
                        dst: Slot(3),
                        object: Slot(4),
                    },
                    Inst::Function {
                        dst: Slot(1),
                        function: FuncId(1),
                        captures: vec![Slot(0)],
                    },
                    Inst::Type {
                        dst: Slot(5),
                        ty: TypeRef(1),
                    },
                    Inst::Instantiate {
                        dst: Slot(4),
                        ty: TypeRef(4),
                        args: vec![Slot(5), Slot(5)],
                    },
                ],
                term: Terminator::Branch {
                    cond: Slot(0),
                    then_block: BlockId(1),
                    else_block: BlockId(2),
                },
            },
            Block {
                insts: Vec::new(),
                term: Terminator::Switch {
                    value: Slot(0),
                    targets: vec![BlockId(2), BlockId(3)],
                    default: BlockId(3),
                },
            },
            Block {
                insts: Vec::new(),
                term: Terminator::Call {
                    callee: Callee::Direct(FuncId(1)),
                    args: vec![Slot(0), Slot(1)],
                    dst: Slot(2),
                    resume: BlockId(3),
                },
            },
            Block {
                insts: Vec::new(),
                term: Terminator::Global {
                    global: GlobalId(0),
                    dst: Slot(2),
                    resume: BlockId(4),
                },
            },
            Block {
                insts: Vec::new(),
                term: Terminator::TailCall {
                    callee: Callee::Indirect(Slot(2), vibra_exec::OriginId::NONE),
                    args: vec![Slot(3)],
                },
            },
            Block {
                insts: Vec::new(),
                term: Terminator::Trap {
                    trap: Trap::InvalidHostValue,
                    origin: OriginId(1),
                },
            },
            Block {
                insts: Vec::new(),
                term: Terminator::Return { value: Slot(0) },
            },
            Block {
                insts: Vec::new(),
                term: Terminator::Jump(BlockId(6)),
            },
        ],
    );
    let closure = Function::new(
        "closure",
        1,
        true,
        3,
        vec![Block {
            insts: Vec::new(),
            term: Terminator::Return { value: Slot(1) },
        }],
    );
    Program::new(vec![main, closure], FuncId(0))
        .with_entry_params(vec![
            EntryParam {
                leaf: "@dir".to_owned(),
                optional: None,
            },
            EntryParam {
                leaf: "@log".to_owned(),
                optional: Some((1, 0)),
            },
        ])
        .with_globals(vec![FuncId(0)])
        .with_constants(vec![
            Constant::Str("hi\n".to_owned()),
            Constant::Bytes(vec![1, 255]),
            Constant::Atom("ok".to_owned()),
        ])
        .with_origins(vec![
            SourceOrigin::new("a.vib", ByteSpan::new(0, 4)),
            SourceOrigin::new("dir/b.vib", ByteSpan::new(10, 12)),
        ])
        .with_types(types().0, types().1)
}

/// The text of [`everything`], with `<0>`, `<1>` and `<2>` where an
/// identity of that digit stands.
const TEMPLATE: &str = r#"program entry=f0 globals=[f0]
  params
    p0 "@dir" required
    p1 "@log" optional some=1 none=0
  constants
    c0 str "hi\n"
    c1 bytes [1, 255]
    c2 atom "ok"
  origins
    o1 "a.vib" 0..4
    o2 "dir/b.vib" 10..12
  heads
    h0 record ["a", "b"]
    h1 atomSingleton "ok"
    h2 fn positional=1 ["x"]
    h3 proc positional=0 [] ["std.io.Io" "<0>"]
    h4 intent ["std.io.Io" "<0>"]
    h5 declared "std.option.Option" "<1>" arguments=1
    h6 interface "std.iter.Iter" "<2>" positional=0 ["Item"]
  types
    t0 i32 0 []
    t1 list 0 [t0]
    t2 record h0 [t0, t1]
    t3 tuple 2 [t1, t1]
    t4 param 1 []
fn f0 "main" params=0 env=false slots=6
  b0:
    s0 = scalar I64 7
    s1 = const c0
    s2 = copy s0
    s3 = move s2
    drop s3
    s2 = op I64Add [s0, s0]
    s3 = intrinsic "str.length" [s1] o1
    s4 = build Enum variant=1 [s3]
    s5 = cell s4 .0
    s3 = variant s4
    s1 = function f1 [s0]
    s5 = type t1
    s4 = instantiate t4 [s5, s5]
    branch s0 then b1 else b2
  b1:
    switch s0 [b2, b3] default b3
  b2:
    s2 = call f1 [s0, s1] -> b3
  b3:
    s2 = global g0 -> b4
  b4:
    tailcall *s2 [s3]
  b5:
    trap InvalidHostValue o1
  b6:
    return s0
  b7:
    jump b6
fn f1 "closure" params=1 env=true slots=3
  b0:
    return s1
"#;

fn expected() -> String {
    let mut text = TEMPLATE.to_owned();
    for digit in ['0', '1', '2'] {
        let seed = format!("sha256:{}", digit.to_string().repeat(64));
        text = text.replace(&format!("<{digit}>"), &seed);
    }
    text
}

type Change = fn(&mut Program);

/// One change to one field each; every one must change the text.
fn changes() -> Vec<(&'static str, Change)> {
    fn main(program: &mut Program) -> &mut Function {
        program.functions.first_mut().unwrap()
    }
    fn first_inst(program: &mut Program, index: usize) -> &mut Inst {
        main(program)
            .blocks
            .first_mut()
            .unwrap()
            .insts
            .get_mut(index)
            .unwrap()
    }
    fn term(program: &mut Program, block: usize) -> &mut Terminator {
        &mut main(program).blocks.get_mut(block).unwrap().term
    }
    vec![
        ("entry", |p| p.entry = FuncId(1)),
        ("globals", |p| p.globals.push(FuncId(1))),
        ("global target", |p| p.globals = vec![FuncId(1)]),
        ("entry param leaf", |p| {
            p.entry_params[0].leaf = "@log".to_owned();
        }),
        ("entry param becomes optional", |p| {
            p.entry_params[0].optional = Some((1, 0));
        }),
        ("entry param becomes required", |p| {
            p.entry_params[1].optional = None;
        }),
        ("entry param some", |p| {
            p.entry_params[1].optional = Some((2, 0));
        }),
        ("entry param none", |p| {
            p.entry_params[1].optional = Some((1, 2));
        }),
        ("entry param count", |p| {
            p.entry_params.pop();
        }),
        ("entry params", |p| p.entry_params.clear()),
        ("constant text", |p| {
            p.constants[0] = Constant::Str("hi".to_owned());
        }),
        ("constant kind", |p| {
            p.constants[0] = Constant::Atom("hi\n".to_owned());
        }),
        ("constant bytes", |p| {
            p.constants[1] = Constant::Bytes(vec![1, 254]);
        }),
        ("constant atom", |p| {
            p.constants[2] = Constant::Atom("no".to_owned());
        }),
        ("constant count", |p| {
            p.constants.pop();
        }),
        ("origin source", |p| {
            p.origins[0] = SourceOrigin::new("b.vib", ByteSpan::new(0, 4));
        }),
        ("origin span start", |p| {
            p.origins[1] = SourceOrigin::new("dir/b.vib", ByteSpan::new(11, 12));
        }),
        ("origin span end", |p| {
            p.origins[1] = SourceOrigin::new("dir/b.vib", ByteSpan::new(10, 13));
        }),
        ("origin count", |p| {
            p.origins.pop();
        }),
        ("function name", |p| main(p).name = "main2".to_owned()),
        ("function params", |p| main(p).params = 1),
        ("function env", |p| main(p).env = true),
        ("function slots", |p| main(p).slots = 7),
        ("function count", |p| {
            p.functions.pop();
        }),
        ("block count", |p| {
            main(p).blocks.pop();
        }),
        ("scalar dst", |p| {
            if let Inst::Scalar { dst, .. } = first_inst(p, 0) {
                *dst = Slot(1);
            }
        }),
        ("scalar class", |p| {
            if let Inst::Scalar { class, .. } = first_inst(p, 0) {
                *class = ScalarClass::F64;
            }
        }),
        ("scalar bits", |p| {
            if let Inst::Scalar { bits, .. } = first_inst(p, 0) {
                *bits = 8;
            }
        }),
        ("constant ref", |p| {
            if let Inst::Constant { constant, .. } = first_inst(p, 1) {
                *constant = ConstId(1);
            }
        }),
        ("copy src", |p| {
            if let Inst::Copy { src, .. } = first_inst(p, 2) {
                *src = Slot(1);
            }
        }),
        ("move src", |p| {
            if let Inst::Move { src, .. } = first_inst(p, 3) {
                *src = Slot(1);
            }
        }),
        ("drop slot", |p| {
            if let Inst::Drop { slot } = first_inst(p, 4) {
                *slot = Slot(2);
            }
        }),
        ("op kind", |p| {
            if let Inst::Op { op, .. } = first_inst(p, 5) {
                *op = ScalarOp::I64Sub;
            }
        }),
        ("op args", |p| {
            if let Inst::Op { args, .. } = first_inst(p, 5) {
                args.reverse();
                args.push(Slot(1));
            }
        }),
        ("intrinsic", |p| {
            if let Inst::Intrinsic { intrinsic, .. } = first_inst(p, 6) {
                *intrinsic = CompilerIntrinsic::StrConcat;
            }
        }),
        ("intrinsic origin", |p| {
            if let Inst::Intrinsic { origin, .. } = first_inst(p, 6) {
                *origin = OriginId::NONE;
            }
        }),
        ("build kind", |p| {
            if let Inst::Build { kind, .. } = first_inst(p, 7) {
                *kind = ObjectKind::Wrapper;
            }
        }),
        ("build variant", |p| {
            if let Inst::Build { variant, .. } = first_inst(p, 7) {
                *variant = 2;
            }
        }),
        ("build cells", |p| {
            if let Inst::Build { cells, .. } = first_inst(p, 7) {
                cells.clear();
            }
        }),
        ("cell index", |p| {
            if let Inst::Cell { index, .. } = first_inst(p, 8) {
                *index = 1;
            }
        }),
        ("variant object", |p| {
            if let Inst::Variant { object, .. } = first_inst(p, 9) {
                *object = Slot(5);
            }
        }),
        ("function value target", |p| {
            if let Inst::Function { function, .. } = first_inst(p, 10) {
                *function = FuncId(0);
            }
        }),
        ("function value captures", |p| {
            if let Inst::Function { captures, .. } = first_inst(p, 10) {
                captures.push(Slot(2));
            }
        }),
        ("descriptor destination", |p| {
            if let Inst::Type { dst, .. } = first_inst(p, 11) {
                *dst = Slot(4);
            }
        }),
        ("descriptor node", |p| {
            if let Inst::Type { ty, .. } = first_inst(p, 11) {
                *ty = TypeRef(0);
            }
        }),
        ("instantiation destination", |p| {
            if let Inst::Instantiate { dst, .. } = first_inst(p, 12) {
                *dst = Slot(3);
            }
        }),
        ("instantiation node", |p| {
            if let Inst::Instantiate { ty, .. } = first_inst(p, 12) {
                *ty = TypeRef(3);
            }
        }),
        ("instantiation operands", |p| {
            if let Inst::Instantiate { args, .. } = first_inst(p, 12) {
                args.pop();
            }
        }),
        ("branch else", |p| {
            if let Terminator::Branch { else_block, .. } = term(p, 0) {
                *else_block = BlockId(3);
            }
        }),
        ("switch targets", |p| {
            if let Terminator::Switch { targets, .. } = term(p, 1) {
                targets.swap(0, 1);
            }
        }),
        ("switch default", |p| {
            if let Terminator::Switch { default, .. } = term(p, 1) {
                *default = BlockId(2);
            }
        }),
        ("call callee", |p| {
            if let Terminator::Call { callee, .. } = term(p, 2) {
                *callee = Callee::Indirect(Slot(1), vibra_exec::OriginId::NONE);
            }
        }),
        ("call args", |p| {
            if let Terminator::Call { args, .. } = term(p, 2) {
                args.reverse();
            }
        }),
        ("call dst", |p| {
            if let Terminator::Call { dst, .. } = term(p, 2) {
                *dst = Slot(3);
            }
        }),
        ("call resume", |p| {
            if let Terminator::Call { resume, .. } = term(p, 2) {
                *resume = BlockId(4);
            }
        }),
        ("global id", |p| {
            if let Terminator::Global { global, .. } = term(p, 3) {
                *global = GlobalId(1);
            }
        }),
        ("tail call callee", |p| {
            if let Terminator::TailCall { callee, .. } = term(p, 4) {
                *callee = Callee::Direct(FuncId(2));
            }
        }),
        ("trap", |p| {
            if let Terminator::Trap { trap, .. } = term(p, 5) {
                *trap = Trap::InvalidCheckedProgram;
            }
        }),
        ("trap origin", |p| {
            if let Terminator::Trap { origin, .. } = term(p, 5) {
                *origin = OriginId::NONE;
            }
        }),
        ("return value", |p| {
            if let Terminator::Return { value } = term(p, 6) {
                *value = Slot(1);
            }
        }),
        ("type form", |p| p.types[0].form = TypeForm::I64),
        ("type head", |p| p.types[3].head = 3),
        ("type head row", |p| p.types[2].head = 1),
        ("type head row becomes a number", |p| {
            p.types[2].form = TypeForm::Tuple;
        }),
        ("type component", |p| p.types[3].components[1] = TypeRef(0)),
        ("type component count", |p| {
            p.types[3].components.pop();
        }),
        ("type count", |p| {
            p.types.pop();
        }),
        ("types", |p| p.types.clear()),
        ("head row count", |p| {
            p.type_heads.pop();
        }),
        ("head rows", |p| p.type_heads.clear()),
        ("field name", |p| {
            p.type_heads[0] = TypeHead::Record(names(&["a", "c"]));
        }),
        ("atom text", |p| {
            p.type_heads[1] = TypeHead::AtomSingleton("no".to_owned());
        }),
        ("positional count", |p| {
            if let TypeHead::Fn { positional, .. } = &mut p.type_heads[2] {
                *positional = 2;
            }
        }),
        ("label", |p| {
            if let TypeHead::Fn { labels, .. } = &mut p.type_heads[2] {
                labels.push("y".to_owned());
            }
        }),
        ("fn becomes proc", |p| {
            p.type_heads[2] = TypeHead::Proc {
                positional: 1,
                labels: names(&["x"]),
                effects: Vec::new(),
            };
        }),
        ("row", |p| {
            if let TypeHead::Proc { effects, .. } = &mut p.type_heads[3] {
                effects.clear();
            }
        }),
        ("row identity", |p| {
            p.type_heads[4] = TypeHead::Intent {
                effects: vec![super::types::entity("std.io.Io", '9')],
            };
        }),
        ("entity path", |p| {
            if let TypeHead::Declared { entity, .. } = &mut p.type_heads[5] {
                *entity = super::types::entity("std.result.Result", '1');
            }
        }),
        ("entity identity", |p| {
            if let TypeHead::Declared { entity, .. } = &mut p.type_heads[5] {
                *entity = super::types::entity("std.option.Option", '8');
            }
        }),
        ("argument count", |p| {
            if let TypeHead::Declared { arguments, .. } = &mut p.type_heads[5] {
                *arguments = 2;
            }
        }),
        ("associated name", |p| {
            if let TypeHead::Interface { associated, .. } = &mut p.type_heads[6] {
                associated.clear();
            }
        }),
        ("jump target", |p| {
            if let Terminator::Jump(target) = term(p, 7) {
                *target = BlockId(0);
            }
        }),
    ]
}

#[test]
fn every_scalar_operation_prints_its_own_line() {
    let mut lines = std::collections::BTreeSet::new();
    let all = ScalarOp::all();
    // Four 64-bit operations, and each integer operation at each integer type.
    assert_eq!(all.len(), 4 + 9 * 8);
    for scalar_op in all {
        let mut program = everything();
        let function = program.functions.first_mut().unwrap();
        let Inst::Op { op, .. } = &mut function.blocks[0].insts[5] else {
            panic!("the sixth instruction is an operation");
        };
        *op = scalar_op;
        let text = program.to_string();
        let line = text
            .lines()
            .find(|line| line.starts_with("    s2 = op "))
            .unwrap()
            .to_owned();
        assert!(line.ends_with(" [s0, s0]"), "{line}");
        assert!(lines.insert(line.clone()), "{line} is printed twice");
        if let ScalarOp::Int(int, numeric) = scalar_op {
            assert_eq!(
                line,
                format!("    s2 = op Int({int:?}, {numeric:?}) [s0, s0]")
            );
        }
    }
}

#[test]
fn an_entry_without_parameters_prints_no_params_section() {
    let mut program = everything();
    program.entry_params.clear();
    let text = program.to_string();
    assert_eq!(
        text,
        expected().replace(
            "  params\n    p0 \"@dir\" required\n    p1 \"@log\" optional some=1 none=0\n",
            ""
        )
    );
    assert!(text.starts_with("program entry=f0 globals=[f0]\n  constants\n"));
}

/// A float scalar prints its class and every bit of its cell, so the sign of
/// a zero and the sign and payload of a NaN are in the text: two programs
/// that differ in one of them have different texts.
#[test]
fn a_float_scalar_prints_its_class_and_every_bit() {
    for (class, bits, line) in [
        (ScalarClass::F32, 1 << 31, "s0 = scalar F32 2147483648"),
        (ScalarClass::F32, 0xFFC0_0001, "s0 = scalar F32 4290772993"),
        (
            ScalarClass::F64,
            1 << 63,
            "s0 = scalar F64 9223372036854775808",
        ),
        (
            ScalarClass::F64,
            0x7FF0_0000_0000_0001,
            "s0 = scalar F64 9218868437227405313",
        ),
        (ScalarClass::F64, 0, "s0 = scalar F64 0"),
    ] {
        let mut program = everything();
        let Inst::Scalar {
            class: written,
            bits: held,
            ..
        } = &mut program.functions[0].blocks[0].insts[0]
        else {
            panic!("the first instruction is a scalar");
        };
        (*written, *held) = (class, bits);
        let text = program.to_string();
        assert!(
            text.lines().any(|found| found.trim() == line),
            "{line}\n{text}"
        );
        assert_eq!(text, program.clone().to_string());
    }
}

#[test]
fn text_form_is_deterministic() {
    let program = everything();
    let text = program.to_string();
    assert_eq!(text, expected());

    // The same program built again, and a clone, print the same text.
    assert_eq!(everything().to_string(), text);
    assert_eq!(program.clone().to_string(), text);
    assert_eq!(format!("{program}"), text);

    // Changing any one field changes the text.
    for (name, change) in changes() {
        let mut changed = everything();
        change(&mut changed);
        assert_ne!(changed, program, "the change `{name}` changed nothing");
        assert_ne!(
            changed.to_string(),
            text,
            "the change `{name}` left the text as it was"
        );
    }
}
