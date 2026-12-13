//! The same programs as execution IR, run by the reference stepper: the
//! expectation the bridge must reproduce. These are the programs of
//! `crates/vibra-nexus-eval/tests/it/main.rs`, and `docs/roadmap/nexus/validation.md`
//! maps their tests to the exit clauses.

use vibra_exec::{
    Block, BlockId, Callee, ConstId, Constant, FuncId, Function, GlobalId, Inst,
    ObjectKind, OriginId, Program, ScalarClass, ScalarOp, Slot, Terminator,
};
use vibra_ir::external::CompilerIntrinsic;
use vibra_ir::{SourceOrigin, Trap};
use vibra_nexus::{Cell, Context, Outcome, UNBOUNDED, admit, run};
use vibra_nexus_eval::Evaluator;

use crate::fixture::{self, LIMIT, Ran, Refusing, run_bridge};

fn scalar(dst: u32, bits: u64) -> Inst {
    Inst::Scalar {
        dst: Slot(dst),
        class: ScalarClass::I64,
        bits,
    }
}

fn op(dst: u32, op: ScalarOp, left: u32, right: u32) -> Inst {
    Inst::Op {
        dst: Slot(dst),
        op,
        args: vec![Slot(left), Slot(right)],
    }
}

fn drop(slot: u32) -> Inst {
    Inst::Drop { slot: Slot(slot) }
}

fn block(insts: Vec<Inst>, term: Terminator) -> Block {
    Block { insts, term }
}

fn ret(slot: u32) -> Terminator {
    Terminator::Return { value: Slot(slot) }
}

fn function(
    name: &str,
    params: u32,
    env: bool,
    slots: u32,
    blocks: Vec<Block>,
) -> Function {
    Function::new(name, params, env, slots, blocks)
}

fn origin(start: usize) -> SourceOrigin {
    SourceOrigin::new(
        "app/main.vib",
        vibra_diagnostics::ByteSpan::new(start, start + 1),
    )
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
                    callee: Callee::Indirect(Slot(6)),
                    args: vec![Slot(5)],
                },
            ),
        ],
    )
}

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
                    callee: Callee::Indirect(Slot(0)),
                    args: vec![Slot(1)],
                    dst: Slot(2),
                    resume: BlockId(1),
                },
            ),
            block(vec![drop(0)], Terminator::Jump(BlockId(2))),
            end,
        ],
    );
    Program::new(vec![main, hop("even", 2), hop("odd", 1)], FuncId(0))
        .with_origins(vec![origin(10), origin(20)])
}

pub fn demo_with_arity_defect() -> Program {
    let mut program = demo(1, false);
    program.functions[1].params = 2;
    program.functions[1].slots = 8;
    program.functions[1].blocks = vec![block(Vec::new(), ret(0))];
    program.functions[2] =
        function("odd", 0, false, 1, vec![block(Vec::new(), ret(0))]);
    program.functions.truncate(2);
    program
}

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
    Program::new(vec![main, count], FuncId(0))
}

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
                vec![
                    Inst::Build {
                        dst: Slot(2),
                        kind: ObjectKind::Tuple,
                        variant: 0,
                        cells: vec![Slot(0), Slot(1)],
                    },
                    scalar(3, 7),
                ],
                ret(3),
            ),
        ],
    );
    let initializer = function(
        "greeting",
        0,
        false,
        2,
        vec![block(
            vec![Inst::Constant {
                dst: Slot(0),
                constant: ConstId(0),
            }],
            ret(0),
        )],
    );
    Program::new(vec![main, initializer], FuncId(0))
        .with_globals(vec![FuncId(1)])
        .with_constants(vec![Constant::Str("init\n".to_owned())])
}

/// Runs `program` on the stepper to its end, continuing after every yield.
pub fn execute(program: &Program, limit: u64, quota: u64) -> Ran {
    let code = Evaluator::new(program).expect("valid execution IR");
    admit(&code.requirements()).expect("an admissible program");
    let mut host = Refusing::default();
    let mut ctx = Context::new(limit, code.globals(), &mut host);
    code.start(&mut ctx).expect("room for the entry frame");
    let outcome = loop {
        match run(&mut ctx, &code, quota) {
            Outcome::Yielded => {}
            other => break other,
        }
    };
    let (result, stats, live) = (ctx.result(), ctx.stats(), ctx.live_size());
    Ran {
        outcome,
        requests: host.requests,
        result,
        stats,
        live,
    }
}

// -- the compiler rows ---------------------------------------------------------

/// The registry row whose wire symbol is `symbol`.
fn row(symbol: &str) -> CompilerIntrinsic {
    CompilerIntrinsic::from_symbol(symbol).expect("a row of the registry")
}

fn intrinsic(dst: u32, symbol: &str, args: &[u32]) -> Inst {
    Inst::Intrinsic {
        dst: Slot(dst),
        intrinsic: row(symbol),
        args: args.iter().copied().map(Slot).collect(),
        origin: OriginId::NONE,
    }
}

fn count(names: &[&str]) -> u32 {
    u32::try_from(names.len()).unwrap()
}

/// The instructions that build the `List(Str)` of `names` in slot
/// `names.len()`, through one slot for each name, and ask `fs.validNames` of
/// it into the slot after.
fn ask_valid_names(names: &[&str]) -> Vec<Inst> {
    let list = count(names);
    let mut insts = (0..list)
        .map(|index| Inst::Constant {
            dst: Slot(index),
            constant: ConstId(index),
        })
        .collect::<Vec<_>>();
    insts.push(Inst::Build {
        dst: Slot(list),
        kind: ObjectKind::List,
        variant: 0,
        cells: (0..list).map(Slot).collect(),
    });
    insts.push(intrinsic(list + 1, "fs.validNames", &[list]));
    insts
}

fn strings(names: &[&str]) -> Vec<Constant> {
    names
        .iter()
        .map(|name| Constant::Str((*name).to_owned()))
        .collect()
}

/// A program that returns the answer of `fs.validNames` over `names`.
pub fn valid_names(names: &[&str]) -> Program {
    let list = count(names);
    let body = block(ask_valid_names(names), ret(list + 1));
    let main = function("main", 0, false, list + 2, vec![body]);
    Program::new(vec![main], FuncId(0)).with_constants(strings(names))
}

/// A program that asks `fs.validNames` of `names`, calls a function that
/// returns at once, and returns the answer.
pub fn valid_names_before_a_call(names: &[&str]) -> Program {
    let list = count(names);
    let main = function(
        "main",
        0,
        false,
        list + 3,
        vec![
            block(
                ask_valid_names(names),
                Terminator::Call {
                    callee: Callee::Direct(FuncId(1)),
                    args: Vec::new(),
                    dst: Slot(list + 2),
                    resume: BlockId(1),
                },
            ),
            block(Vec::new(), ret(list + 1)),
        ],
    );
    let unit = function("unit", 0, false, 1, vec![block(vec![scalar(0, 0)], ret(0))]);
    Program::new(vec![main, unit], FuncId(0)).with_constants(strings(names))
}

/// A program that returns the answer of `u8.equal` over two 32-bit cells.
pub fn u8_equal(left: u64, right: u64) -> Program {
    let byte = |dst: u32, bits: u64| Inst::Scalar {
        dst: Slot(dst),
        class: ScalarClass::I32,
        bits,
    };
    let insts = vec![
        byte(0, left),
        byte(1, right),
        intrinsic(2, "u8.equal", &[0, 1]),
    ];
    let main = function("main", 0, false, 3, vec![block(insts, ret(2))]);
    Program::new(vec![main], FuncId(0))
}

/// A `Bool` is an `I32` cell that holds `1` for `true` and `0` for `false`.
const TRUE: Cell = Cell::i32(1);
const FALSE: Cell = Cell::i32(0);

/// 06 Native execution: "The stepper and generated code share these
/// transfers." A hand-written step function that calls `nexus_intrinsic` and
/// the same program on the stepper give one observation, counters included,
/// at each position of `fs.validNames`. The answers are those of
/// `docs/spec/03-effects.md`, "Filesystem policies": "A name is non-empty and
/// is rejected if it is `.` or `..`, contains `/`, `\`, `:`, NUL, or a control
/// character, ends in a dot or a space, or is a reserved device name."
#[test]
fn the_routine_answers_valid_names_as_the_stepper_does() {
    let positions: [(&[&'static str], bool); 15] = [
        (&["src", "main.vib"], true),
        (&["a"], true),
        (&[], true),
        (&["."], false),
        (&[".."], false),
        (&["a/b"], false),
        (&["a\\b"], false),
        (&[""], false),
        (&["a:b"], false),
        (&["a\0b"], false),
        (&["a\u{1f}"], false),
        (&["a."], false),
        (&["a "], false),
        (&["NUL"], false),
        (&["src", "..", "main.vib"], false),
    ];
    for (names, valid) in positions {
        for quota in [UNBOUNDED, 1] {
            let expected = execute(&valid_names(names), LIMIT, quota);
            let ran = run_bridge(&fixture::valid_names(names), LIMIT, quota);
            assert_eq!(ran, expected, "{names:?}, quota {quota}");
            assert_eq!(ran.outcome, Outcome::Completed, "{names:?}");
            let answer = if valid { TRUE } else { FALSE };
            assert_eq!(ran.result, answer, "{names:?}, quota {quota}");
            assert_eq!(ran.requests, 0, "a compiler row is no host operation");
            assert_eq!(ran.live, 0, "a finished run holds nothing: {names:?}");
        }
    }
}

/// As above, at each position of `u8.equal`: the bounds of a byte, and a pair
/// between them.
#[test]
fn the_routine_answers_u8_equal_as_the_stepper_does() {
    for (left, right, equal) in [
        (0, 0, true),
        (255, 255, true),
        (0, 255, false),
        (255, 0, false),
        (7, 7, true),
        (7, 8, false),
    ] {
        for quota in [UNBOUNDED, 1] {
            let expected = execute(&u8_equal(left, right), LIMIT, quota);
            let ran = run_bridge(&fixture::u8_equal(left, right), LIMIT, quota);
            assert_eq!(ran, expected, "{left}, {right}, quota {quota}");
            assert_eq!(ran.outcome, Outcome::Completed, "{left}, {right}");
            let answer = if equal { TRUE } else { FALSE };
            assert_eq!(ran.result, answer, "{left}, {right}, quota {quota}");
            assert_eq!(ran.requests, 0);
            assert_eq!(ran.live, 0);
        }
    }
}

/// A 32-bit cell that is no byte is a value the checker rules out: the
/// routine and the stepper both end in the trap of a toolchain defect.
#[test]
fn an_operand_that_is_no_byte_is_the_same_defect_on_both() {
    for quota in [UNBOUNDED, 1] {
        let expected = execute(&u8_equal(256, 0), LIMIT, quota);
        let ran = run_bridge(&fixture::u8_equal(256, 0), LIMIT, quota);
        assert_eq!(ran, expected, "quota {quota}");
        assert_eq!(
            ran.outcome,
            Outcome::Trapped(vibra_nexus::Trap {
                trap: Trap::InvalidCheckedProgram,
                origin: 0,
            })
        );
        assert_eq!(ran.requests, 0);
    }
}

/// 06 Native execution: "A long primitive charges its proportional work after
/// it completes." `fs.validNames` charges one unit for each name and one for
/// each of its characters, and each of the two checkpoints before the last
/// step costs one: a quota that covers them never yields, a quota one unit
/// smaller yields once, and the routine and the stepper agree at every quota
/// between none and more than enough.
#[test]
fn a_long_row_charges_the_same_quota_through_the_routine() {
    let positions: [(&[&'static str], u64); 3] =
        [(&[], 0), (&["ab", "c"], 2 + 3), (&["..", "abc"], 2 + 5)];
    for (names, charge) in positions {
        let cost = 2 + charge;
        for (quota, yields) in [(cost + 1, 0), (cost, 1)] {
            let ran =
                run_bridge(&fixture::valid_names_before_a_call(names), LIMIT, quota);
            assert_eq!(ran.outcome, Outcome::Completed, "{names:?}, quota {quota}");
            assert_eq!(ran.stats.yields, yields, "{names:?}, quota {quota}");
        }
        for quota in (1..=cost + 2).chain([UNBOUNDED]) {
            let expected = execute(&valid_names_before_a_call(names), LIMIT, quota);
            let ran =
                run_bridge(&fixture::valid_names_before_a_call(names), LIMIT, quota);
            assert_eq!(ran, expected, "{names:?}, quota {quota}");
            assert_eq!(ran.live, 0, "{names:?}, quota {quota}");
        }
    }
}
