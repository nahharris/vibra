//! The same programs as execution IR, run by the reference stepper: the
//! expectation the bridge must reproduce. These are the programs of
//! `crates/vibra-nexus-eval/tests/it/main.rs`, and `docs/roadmap/nexus/validation.md`
//! maps their tests to the exit clauses. The programs whose entry has
//! parameters are those of `crates/vibra-nexus-eval/tests/it/grants.rs`.
//!
//! The stepper and the step functions of `fixture` are both entered by
//! `vibra_nexus::entry::Run`, through `fixture::run_entry`.

use vibra_exec::{
    Block, BlockId, Callee, ConstId, Constant, EntryParam, FuncId, Function, GlobalId,
    Inst, ObjectKind, OriginId, Program, ScalarClass, ScalarOp, Slot, Terminator,
};
use vibra_host::exit::RuntimeEnding;
use vibra_ir::authority::{Entered, GrantToken};
use vibra_ir::external::CompilerIntrinsic;
use vibra_ir::{SourceOrigin, Trap};
use vibra_nexus::{Cell, Halt, Outcome, UNBOUNDED, admit};
use vibra_nexus_bridge::{
    CLASS_F32, CLASS_F64, CLASS_I32, CLASS_I64, Exit, KIND_LIST, KIND_RECORD,
    KIND_TUPLE, KIND_VARIANT, KIND_WRAPPER, Mismatch, Refusal, exit_status,
};
use vibra_nexus_eval::Evaluator;

use crate::fixture::{self, Binding, End, Fixture, Hold, LIMIT, Left, Ran, run_bridge};
use crate::launch::{Script, launched, profiles};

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
                    callee: Callee::Indirect(Slot(6), vibra_exec::OriginId::NONE),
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

/// `main` builds a function value of `body` in slot 0 and the operand 5 in
/// slot 1, makes a call of `pause` so that a step ends there, then tail-calls
/// the value in slot 0 with slot 1. `body` returns its operand; `plain` has its
/// shape and takes no environment.
pub fn held_callee() -> Program {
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
                    scalar(1, 5),
                ],
                Terminator::Call {
                    callee: Callee::Direct(FuncId(2)),
                    args: Vec::new(),
                    dst: Slot(2),
                    resume: BlockId(1),
                },
            ),
            block(
                vec![drop(2)],
                Terminator::TailCall {
                    callee: Callee::Indirect(Slot(0), vibra_exec::OriginId::NONE),
                    args: vec![Slot(1)],
                },
            ),
        ],
    );
    let body = function("body", 1, true, 3, vec![block(Vec::new(), ret(0))]);
    let pause = function(
        "pause",
        0,
        false,
        1,
        vec![block(vec![scalar(0, 0)], ret(0))],
    );
    // The shape of `body`, with no environment.
    let plain = function("plain", 1, false, 3, vec![block(Vec::new(), ret(0))]);
    Program::new(vec![main, body, pause, plain], FuncId(0))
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

/// Runs `program`, whose entry has no parameter, on the stepper to its end,
/// continuing after every yield.
pub fn execute(program: &Program, limit: u64, quota: u64) -> Ran {
    enter_stepper(program, &[], limit, quota).ran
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

// -- the entry through `Run` ---------------------------------------------------

/// The two quotas every case runs at: a yield at every checkpoint, and none.
const QUOTAS: [u64; 2] = [1, UNBOUNDED];

const DIR: GrantToken = GrantToken::new(41, 3, 1);
const LOG: GrantToken = GrantToken::new(41, 8, 5);

fn bound(leaf: &str, token: GrantToken) -> Binding {
    (leaf.to_owned(), Some(token))
}

fn absent(leaf: &str) -> Binding {
    (leaf.to_owned(), None)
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

/// The scalar class a code of the routines names.
fn class_of(code: u32) -> ScalarClass {
    match code {
        CLASS_I32 => ScalarClass::I32,
        CLASS_I64 => ScalarClass::I64,
        CLASS_F32 => ScalarClass::F32,
        CLASS_F64 => ScalarClass::F64,
        other => panic!("{other} is no class code"),
    }
}

/// The object kind a code of the routines names.
fn kind_of(code: u32) -> ObjectKind {
    match code {
        KIND_TUPLE => ObjectKind::Tuple,
        KIND_LIST => ObjectKind::List,
        KIND_RECORD => ObjectKind::Record,
        KIND_VARIANT => ObjectKind::Enum,
        KIND_WRAPPER => ObjectKind::Wrapper,
        other => panic!("{other} is no kind code"),
    }
}

/// An `I32` scalar, the class of a `U8`.
fn code(dst: u32, bits: u64) -> Inst {
    Inst::Scalar {
        dst: Slot(dst),
        class: ScalarClass::I32,
        bits,
    }
}

fn build(dst: u32, kind: ObjectKind, cells: &[u32]) -> Inst {
    Inst::Build {
        dst: Slot(dst),
        kind,
        variant: 0,
        cells: cells.iter().copied().map(Slot).collect(),
    }
}

/// An `ExitCode` in `dst`: the wrapper of the code in `src`, which it consumes.
fn wrap(dst: u32, src: u32) -> Inst {
    build(dst, ObjectKind::Wrapper, &[src])
}

fn cell(dst: u32, object: u32) -> Inst {
    Inst::Cell {
        dst: Slot(dst),
        object: Slot(object),
        index: 0,
    }
}

fn call(function: u32, args: &[u32], dst: u32, resume: u32) -> Terminator {
    Terminator::Call {
        callee: Callee::Direct(FuncId(function)),
        args: args.iter().copied().map(Slot).collect(),
        dst: Slot(dst),
        resume: BlockId(resume),
    }
}

fn tail_call(function: u32, args: &[u32]) -> Terminator {
    Terminator::TailCall {
        callee: Callee::Direct(FuncId(function)),
        args: args.iter().copied().map(Slot).collect(),
    }
}

/// An entry with no parameter that calls a function and returns what it
/// answers; `end` says what that function does.
pub fn ending(end: End) -> Program {
    let value = |class: u32, bits: u64| Inst::Scalar {
        dst: Slot(0),
        class: class_of(class),
        bits,
    };
    let (insts, term) = match end {
        End::Returns(class, bits) => (vec![value(class, bits)], ret(0)),
        End::Wraps(class, bits) => (vec![value(class, bits), wrap(1, 0)], ret(1)),
        End::WrapsReference => (
            vec![code(0, 7), build(1, ObjectKind::Tuple, &[0]), wrap(2, 1)],
            ret(2),
        ),
        End::Builds(kind) => (vec![code(0, 7), build(1, kind_of(kind), &[0])], ret(1)),
        End::Traps(trap, origin) => (
            Vec::new(),
            Terminator::Trap {
                trap,
                origin: OriginId(origin),
            },
        ),
    };
    let main = function(
        "main",
        0,
        false,
        1,
        vec![
            block(Vec::new(), call(1, &[], 0, 1)),
            block(Vec::new(), ret(0)),
        ],
    );
    let end = function("end", 0, false, 3, vec![block(insts, term)]);
    Program::new(vec![main, end], FuncId(0)).with_origins(vec![origin(10), origin(20)])
}

/// An entry of one optional leaf that returns the `ExitCode` 1 in the branch
/// of `some`, 2 in the branch of `none`, and 3 for any other variant.
pub fn chooses(some: u32, none: u32) -> Program {
    let targets = (0..=some.max(none))
        .map(|variant| {
            BlockId(if variant == some {
                1
            } else if variant == none {
                2
            } else {
                3
            })
        })
        .collect();
    let answer = |bits: u64| block(vec![code(2, bits), wrap(3, 2)], ret(3));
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
                    targets,
                    default: BlockId(3),
                },
            ),
            answer(1),
            answer(2),
            answer(3),
        ],
    );
    Program::new(vec![main], FuncId(0))
        .with_entry_params(vec![optional("@log", some, none)])
}

/// An entry of one optional leaf that returns the payload of its parameter.
pub fn payload(some: u32, none: u32) -> Program {
    let main = function("main", 1, false, 2, vec![block(vec![cell(1, 0)], ret(1))]);
    Program::new(vec![main], FuncId(0))
        .with_entry_params(vec![optional("@log", some, none)])
}

/// An entry of one required leaf; `hold` says what it does with the grant.
pub fn holds(hold: Hold) -> Program {
    let pass = || function("pass", 1, false, 1, vec![block(Vec::new(), ret(0))]);
    let hands_on = || {
        function(
            "handsOn",
            1,
            false,
            1,
            vec![block(Vec::new(), tail_call(2, &[0]))],
        )
    };
    let after = || vec![block(Vec::new(), ret(1))];
    let (slots, insts, term, more, functions) = match hold {
        Hold::Returned => (1, Vec::new(), ret(0), Vec::new(), Vec::new()),
        Hold::Moved => {
            let moved = Inst::Move {
                dst: Slot(1),
                src: Slot(0),
            };
            (2, vec![moved], ret(1), Vec::new(), Vec::new())
        }
        Hold::Copied => {
            let copied = Inst::Copy {
                dst: Slot(1),
                src: Slot(0),
            };
            (2, vec![copied, drop(0)], ret(1), Vec::new(), Vec::new())
        }
        Hold::Called => (2, Vec::new(), call(1, &[0], 1, 1), after(), vec![pass()]),
        Hold::TailCalled => {
            (1, Vec::new(), tail_call(1, &[0]), Vec::new(), vec![pass()])
        }
        Hold::CalledThenTailCalled => (
            2,
            Vec::new(),
            call(1, &[0], 1, 1),
            after(),
            vec![hands_on(), pass()],
        ),
        Hold::InTuple => (
            3,
            vec![build(1, ObjectKind::Tuple, &[0]), cell(2, 1), drop(1)],
            ret(2),
            Vec::new(),
            Vec::new(),
        ),
        Hold::Released => (
            3,
            vec![drop(0), code(1, 4), wrap(2, 1)],
            ret(2),
            Vec::new(),
            Vec::new(),
        ),
        Hold::ReadAsTuple => (2, vec![cell(1, 0)], ret(1), Vec::new(), Vec::new()),
        Hold::Trapped => (
            1,
            Vec::new(),
            Terminator::Trap {
                trap: Trap::InvalidCheckedProgram,
                origin: OriginId(1),
            },
            Vec::new(),
            Vec::new(),
        ),
    };
    let mut blocks = vec![block(insts, term)];
    blocks.extend(more);
    let mut all = vec![function("main", 1, false, slots, blocks)];
    all.extend(functions);
    Program::new(all, FuncId(0))
        .with_entry_params(vec![required("@dir")])
        .with_origins(vec![origin(10)])
}

/// An entry of two leaves, the second optional, that returns the parameter
/// `kept`, 0 or 1, and releases the other.
pub fn two(kept: u32) -> Program {
    let main = function(
        "main",
        2,
        false,
        2,
        vec![block(vec![drop(1 - kept)], ret(kept))],
    );
    Program::new(vec![main], FuncId(0))
        .with_entry_params(vec![required("@dir"), optional("@log", 1, 0)])
}

/// Enters `program` on the stepper through `Run`, with `bindings`.
pub fn enter_stepper(
    program: &Program,
    bindings: &[Binding],
    limit: u64,
    quota: u64,
) -> Left {
    let code = Evaluator::new(program).expect("valid execution IR");
    admit(&code.requirements()).expect("an admissible program");
    let params = code.entry_params();
    let run = code.entry(&params, quota, limit);
    fixture::run_entry(&run, code.globals(), bindings)
}

/// Enters `program` on the stepper and the step functions `generated` builds
/// on the bridge, each through `Run` with `bindings`, at a quota of one and
/// unbounded. The two observations are equal at each quota: the `Entered`
/// value, the result, its token, the counters, and the bytes left live. A
/// quota changes the count of yields and nothing else. Answers what the
/// unbounded run left.
fn both_ways(
    name: &str,
    program: &Program,
    generated: impl Fn() -> Fixture,
    bindings: &[Binding],
    limit: u64,
) -> Left {
    let params = Evaluator::new(program)
        .expect("valid execution IR")
        .entry_params();
    let [sliced, whole] = QUOTAS.map(|quota| {
        let stepped = enter_stepper(program, bindings, limit, quota);
        let generated = generated();
        // The descriptor carries the parameters and the origin table of the
        // program the stepper runs.
        // SAFETY: the fixture owns every table the descriptor addresses.
        let admitted = unsafe { vibra_nexus_bridge::admit(&generated.descriptor()) }
            .expect("an admissible program");
        assert_eq!(admitted.entry_params(), params, "{name}");
        assert_eq!(admitted.origins(), program.origins, "{name}");
        let ran = fixture::enter_bridge(&generated, bindings, limit, quota);
        assert_eq!(
            ran, stepped,
            "{name}, quota {quota}: generated code and the stepper differ"
        );
        assert_eq!(ran.ran.requests, 0, "{name}: entering asks nothing");
        ran
    });
    assert_eq!(sliced.entered, whole.entered, "{name}: the quota's ending");
    assert_eq!(sliced.token, whole.token, "{name}: the quota's result");
    assert_eq!(sliced.ran.result, whole.ran.result, "{name}");
    assert_eq!(sliced.ran.live, whole.ran.live, "{name}");
    assert_eq!(
        (sliced.ran.stats.max_depth, sliced.ran.stats.tail_transfers),
        (whole.ran.stats.max_depth, whole.ran.stats.tail_transfers),
        "{name}: the quota's counters"
    );
    assert_eq!(whole.ran.stats.yields, 0, "{name}: no quota, no yield");
    whole
}

/// The defect of a toolchain, with no origin.
const DEFECT: (Trap, Option<SourceOrigin>) = (Trap::InvalidCheckedProgram, None);

/// The code an entry returned, or the trap and the origin it stopped with.
type Ending = Result<u8, (Trap, Option<SourceOrigin>)>;

/// The ending of a run that did not reach its limit, and `None` for one that
/// did.
fn ended(entered: &Entered) -> Option<Ending> {
    match entered {
        Entered::Returned(code) => Some(Ok(*code)),
        Entered::Trap { trap, origin, .. } => Some(Err((*trap, origin.clone()))),
        Entered::MemoryExhausted => None,
    }
}

/// 06 Native execution: "The stepper and generated code share these
/// transfers." Every ending of a run, on step functions written by hand and
/// on the stepper: an entry that returns an `ExitCode` is `Returned` of its
/// code and leaves nothing live; one that returns anything else is the defect
/// of an invalid checked program with no origin (06 Entry outcome: the
/// entry's "result is `ExitCode`, a wrapper over `U8`"); a trap keeps its
/// code and the origin record its ordinal names; and a run past its limit is
/// memory exhaustion.
#[test]
fn a_run_ends_the_same_on_generated_code_and_on_the_stepper() {
    let host_value = Trap::InvalidHostValue;
    let checked = Trap::InvalidCheckedProgram;
    let cases: [(&str, End, Ending); 15] = [
        ("the code 0", End::Wraps(CLASS_I32, 0), Ok(0)),
        ("the code 7", End::Wraps(CLASS_I32, 7), Ok(7)),
        (
            "the code 7, built as a wrapper",
            End::Builds(KIND_WRAPPER),
            Ok(7),
        ),
        ("the code 255", End::Wraps(CLASS_I32, 255), Ok(255)),
        ("a bare 7", End::Returns(CLASS_I32, 7), Err(DEFECT)),
        ("a bare 0", End::Returns(CLASS_I32, 0), Err(DEFECT)),
        ("a wrapper of 256", End::Wraps(CLASS_I32, 256), Err(DEFECT)),
        (
            "a wrapper of the greatest 32-bit scalar",
            End::Wraps(CLASS_I32, u64::from(u32::MAX)),
            Err(DEFECT),
        ),
        (
            "a wrapper of a 64-bit 7",
            End::Wraps(CLASS_I64, 7),
            Err(DEFECT),
        ),
        (
            "a wrapper of a float",
            End::Wraps(CLASS_F64, 0),
            Err(DEFECT),
        ),
        ("a wrapper of a reference", End::WrapsReference, Err(DEFECT)),
        ("a tuple of 7", End::Builds(KIND_TUPLE), Err(DEFECT)),
        (
            "a trap at the second origin",
            End::Traps(host_value, 2),
            Err((host_value, Some(origin(20)))),
        ),
        (
            "a trap at the first origin",
            End::Traps(checked, 1),
            Err((checked, Some(origin(10)))),
        ),
        (
            "a trap with no origin",
            End::Traps(host_value, 0),
            Err((host_value, None)),
        ),
    ];
    for (name, end, expected) in cases {
        let before = fixture::steps();
        let left = both_ways(name, &ending(end), || fixture::ending(end), &[], LIMIT);
        // Two steps of the entry and one of the function it calls, or the one
        // step that traps after the entry's first, at each of the two quotas.
        let steps = if matches!(end, End::Traps(..)) { 4 } else { 6 };
        assert_eq!(fixture::steps() - before, steps, "{name}");
        if expected.is_ok() {
            assert_eq!(left.ran.live, 0, "{name}: the run released the wrapper");
        }
        assert_eq!(ended(&left.entered), Some(expected), "{name}");
    }
    let exhausted = both_ways(
        "a recursion past the limit",
        &deep(100_000),
        || fixture::deep(100_000),
        &[],
        64 * 1024,
    );
    assert_eq!(exhausted.entered, Entered::MemoryExhausted);
}

/// An optional leaf is `some` of its grant when it is bound and `none` when
/// it is absent, through the variant indices given beside the program, in
/// either order.
#[test]
fn an_optional_leaf_is_some_or_none_both_ways() {
    for (some, none) in [(1, 0), (0, 1)] {
        let at = format!("some {some}, none {none}");
        let chosen = |bindings: &[Binding]| {
            both_ways(
                &at,
                &chooses(some, none),
                || fixture::chooses(some, none),
                bindings,
                LIMIT,
            )
        };
        let read = |bindings: &[Binding]| {
            both_ways(
                &at,
                &payload(some, none),
                || fixture::payload(some, none),
                bindings,
                LIMIT,
            )
        };
        let taken = chosen(&[bound("@log", LOG)]);
        assert_eq!(taken.entered, Entered::Returned(1), "a bound leaf: {at}");
        assert_eq!(taken.ran.live, 0, "{at}");
        let left_out = chosen(&[absent("@log")]);
        assert_eq!(
            left_out.entered,
            Entered::Returned(2),
            "an absent leaf: {at}"
        );
        assert_eq!(left_out.ran.live, 0, "{at}");
        // The payload of `some` is the grant startup bound.
        assert_eq!(read(&[bound("@log", LOG)]).token, Ok(LOG), "{at}");
        // `none` has no payload to read.
        let nothing = read(&[absent("@log")]);
        assert_eq!(nothing.trap(), Some(DEFECT), "{at}");
        assert_eq!(nothing.token, Err(Halt::Trap), "{at}");
    }
}

/// A grant that a program returns, moves, copies, passes to a call and to a
/// tail call, and holds in an object is the grant it was given: the entry
/// returns it, which is no `ExitCode`, and the context answers the installed
/// token for the result.
#[test]
fn a_grant_survives_every_transfer_both_ways() {
    for hold in [
        Hold::Returned,
        Hold::Moved,
        Hold::Copied,
        Hold::Called,
        Hold::TailCalled,
        Hold::CalledThenTailCalled,
        Hold::InTuple,
    ] {
        let name = format!("{hold:?}");
        let left = both_ways(
            &name,
            &holds(hold),
            || fixture::holds(hold),
            &[bound("@dir", DIR)],
            LIMIT,
        );
        assert_eq!(left.trap(), Some(DEFECT), "{name}: no `ExitCode`");
        assert_eq!(left.token, Ok(DIR), "{name}");
        let tail_transfers = match hold {
            Hold::TailCalled | Hold::CalledThenTailCalled => 1,
            _ => 0,
        };
        assert_eq!(left.ran.stats.tail_transfers, tail_transfers, "{name}");
    }
}

/// A released grant leaves nothing live, and the run goes on to its code.
#[test]
fn a_released_grant_leaves_nothing_live_both_ways() {
    let left = both_ways(
        "released",
        &holds(Hold::Released),
        || fixture::holds(Hold::Released),
        &[bound("@dir", DIR)],
        LIMIT,
    );
    assert_eq!(left.entered, Entered::Returned(4));
    assert_eq!(left.ran.live, 0);
}

/// The entry's parameters at each count: none, one, and two, each parameter
/// the grant of its own leaf whatever the order of the bindings.
#[test]
fn each_parameter_is_the_grant_of_its_own_leaf_both_ways() {
    // No parameter: bindings name no leaf of the program and are not read.
    let five = End::Wraps(CLASS_I32, 5);
    for bindings in [Vec::new(), vec![bound("@dir", DIR)]] {
        let left = both_ways(
            "no parameter",
            &ending(five),
            || fixture::ending(five),
            &bindings,
            LIMIT,
        );
        assert_eq!(left.entered, Entered::Returned(5));
    }
    // One required leaf.
    let one = both_ways(
        "one parameter",
        &holds(Hold::Returned),
        || fixture::holds(Hold::Returned),
        &[bound("@dir", DIR)],
        LIMIT,
    );
    assert_eq!(one.token, Ok(DIR));
    // Two: the program returns one and releases the other.
    let kept = |kept: u32, bindings: &[Binding]| {
        both_ways(
            "two parameters",
            &two(kept),
            || fixture::two(kept),
            bindings,
            LIMIT,
        )
    };
    let orders = [
        [bound("@dir", DIR), bound("@log", LOG)],
        [bound("@log", LOG), bound("@dir", DIR)],
    ];
    for bindings in orders {
        assert_eq!(kept(0, &bindings).token, Ok(DIR), "the first is `@dir`");
        // The second is `some` of the grant of `@log`: an object, no grant.
        let second = kept(1, &bindings);
        assert_eq!(second.trap(), Some(DEFECT));
        assert_eq!(second.token, Err(Halt::Trap), "an `Option` is no grant");
    }
    // One required and one optional leaf, the optional absent.
    let both = [bound("@dir", DIR), absent("@log")];
    assert_eq!(kept(0, &both).token, Ok(DIR));
}

/// A required leaf with no binding is the trap of an invalid host value with
/// no origin, and no step function is called: the entry here would trap with
/// another code and an origin at its first step.
#[test]
fn a_required_leaf_with_no_binding_stops_both_before_any_step() {
    let enter = |bindings: &[Binding]| {
        both_ways(
            "a required leaf",
            &holds(Hold::Trapped),
            || fixture::holds(Hold::Trapped),
            bindings,
            LIMIT,
        )
    };
    let unbound = Some((Trap::InvalidHostValue, None));
    let before = fixture::steps();
    assert_eq!(enter(&[]).trap(), unbound, "no binding");
    assert_eq!(enter(&[absent("@dir")]).trap(), unbound, "bound to absence");
    assert_eq!(
        enter(&[bound("@log", LOG)]).trap(),
        unbound,
        "only another leaf is bound"
    );
    assert_eq!(fixture::steps(), before, "no step function was called");
    let stepped = Some((Trap::InvalidCheckedProgram, Some(origin(10))));
    assert_eq!(enter(&[bound("@dir", DIR)]).trap(), stepped, "bound");
    assert_eq!(fixture::steps(), before + 2, "one step at each quota");
}

/// A program that reads a cell of its grant, as of a tuple, stops with the
/// defect of an invalid checked program, on both.
#[test]
fn a_grant_read_as_a_tuple_is_the_same_defect_both_ways() {
    let left = both_ways(
        "read as a tuple",
        &holds(Hold::ReadAsTuple),
        || fixture::holds(Hold::ReadAsTuple),
        &[bound("@dir", DIR)],
        LIMIT,
    );
    assert_eq!(left.trap(), Some(DEFECT));
    assert_eq!(left.token, Err(Halt::Trap));
}

/// 06 Entry outcome: "The entry of a binary target is a `proc` whose
/// parameters are grants". A descriptor whose entry declares a parameter and
/// that carries no leaf for it is refused by the name of that fact, before any
/// step and before any request of the host.
#[test]
fn the_launcher_refuses_an_entry_that_declares_a_parameter() {
    let fixture = fixture::entry_declaring_a_parameter();
    let refusal =
        Refusal::EntryShape(Mismatch::new("the parameter count of the entry", 1, 0));
    let code = vibra_diagnostics::DiagnosticCode::ToolIncompatibleArtifact;
    for profile in profiles() {
        let before = fixture::steps();
        let seen = launched(profile, &fixture, Script::Faithful);
        assert_eq!(seen.exit, Exit::Refused(refusal.clone()));
        assert_eq!(
            exit_status(&seen.exit),
            RuntimeEnding::RefusedAdmission.status()
        );
        let [line] = seen.lines.as_slice() else {
            panic!("{:?}", seen.lines);
        };
        assert_eq!(*line, format!("{} {refusal}", code.as_atom()));
        assert!(
            line.contains(
                "entry's shape: the parameter count of the entry: found 1, wanted 0"
            ),
            "{line}"
        );
        assert_eq!(fixture::steps(), before, "no step function was called");
        assert_eq!(seen.log.calls, 0, "no request was made of the host");
        // The same row with no parameter is admitted and runs: the refusal is
        // of the parameter.
        let mut admitted = fixture::entry_declaring_a_parameter();
        admitted.functions[0].params = 0;
        let seen = launched(profile, &admitted, Script::Faithful);
        assert!(matches!(seen.exit, Exit::Launched(_)), "{:?}", seen.exit);
        assert_eq!(fixture::steps(), before + 1);
    }
}
/// 06 Startup: an entry with a required leaf whose descriptor carries it is
/// admitted, and the launcher gives it the grant the launch sequence acquired.
/// The same entry given no binding ends in the trap of an invalid host value
/// before the first step, which is the driver's defect and not the program's.
#[test]
fn the_launcher_binds_the_leaf_of_an_admitted_entry() {
    for profile in profiles() {
        let fixture = fixture::holds(Hold::Released);
        let before = fixture::steps();
        let seen = launched(profile, &fixture, Script::Faithful);
        let returned = vibra_host::launch::Ending::Entered(Entered::Returned(4));
        assert_eq!(seen.exit, Exit::Launched(returned));
        assert!(fixture::steps() > before);
        assert_eq!(seen.log.acquired.len(), 1);
    }

    let before = fixture::steps();
    let program = fixture::holds(Hold::Released);
    let left = fixture::enter_bridge(&program, &[], LIMIT, UNBOUNDED);
    assert_eq!(left.trap(), Some((Trap::InvalidHostValue, None)));
    assert_eq!(fixture::steps(), before, "no step function was called");
    assert_eq!(left.ran.requests, 0, "no request was made of the host");
}

// -- plans ---------------------------------------------------------------------
//
// The programs of `crates/vibra-nexus-eval/tests/it/plans.rs` and of its
// support module, as execution IR and as the step functions of `fixture`.

use crate::fixture::{Planned, Visit};
use vibra_nexus::Invocation;

fn plan(dst: u32, function: u32, captures: &[u32]) -> Inst {
    Inst::Plan {
        dst: Slot(dst),
        function: FuncId(function),
        captures: captures.iter().copied().map(Slot).collect(),
    }
}

fn await_plan(plan: u32, origin: u32, dst: u32, resume: u32) -> Terminator {
    Terminator::Call {
        callee: Callee::Plan {
            plan: Slot(plan),
            origin: OriginId(origin),
        },
        args: Vec::new(),
        dst: Slot(dst),
        resume: BlockId(resume),
    }
}

fn tail_await(plan: u32, origin: u32) -> Terminator {
    Terminator::TailCall {
        callee: Callee::Plan {
            plan: Slot(plan),
            origin: OriginId(origin),
        },
        args: Vec::new(),
    }
}

fn held_text(dst: u32) -> Inst {
    Inst::Constant {
        dst: Slot(dst),
        constant: ConstId(0),
    }
}

/// The blocks of the entry of [`plans`].
fn plans_main(planned: Planned) -> Vec<Block> {
    let captured = || vec![code(0, 7), held_text(1), plan(2, fixture::LEAF, &[0, 1])];
    let last = || block(Vec::new(), ret(0));
    let once = |term| vec![block(captured(), term), last()];
    match planned {
        Planned::Dropped => vec![block(
            vec![
                plan(0, fixture::TRAPS_0, &[]),
                drop(0),
                code(0, 9),
                held_text(1),
                plan(2, fixture::TRAPS_2, &[0, 1]),
                drop(2),
                code(0, 7),
                wrap(1, 0),
            ],
            ret(1),
        )],
        Planned::Rebuilt => vec![block(
            vec![scalar(0, fixture::REBUILT)],
            tail_call(fixture::REPEAT, &[0]),
        )],
        Planned::Empty => vec![
            block(
                vec![plan(2, fixture::EMPTY_LEAF, &[])],
                await_plan(2, 1, 0, 1),
            ),
            last(),
        ],
        Planned::Once => once(await_plan(2, 1, 0, 1)),
        Planned::Tail => vec![block(captured(), tail_await(2, 1))],
        Planned::Twice => vec![
            block(captured(), await_plan(2, 1, 0, 1)),
            block(vec![drop(0)], await_plan(2, 2, 0, 2)),
            last(),
        ],
        Planned::Nested | Planned::NestedTail => {
            let mut insts = captured();
            insts.push(plan(3, fixture::OUTER, &[2]));
            vec![block(insts, await_plan(3, 1, 0, 1)), last()]
        }
        Planned::Between => vec![
            block(captured(), await_plan(2, 1, 0, 1)),
            block(Vec::new(), call(fixture::PASS, &[0], 0, 2)),
            block(vec![drop(0)], await_plan(2, 2, 0, 3)),
            last(),
        ],
    }
}

/// A function that returns the `ExitCode` 7.
fn empty_leaf() -> Function {
    let body = block(vec![code(0, 7), wrap(1, 0)], ret(1));
    function("emptyLeaf", 0, false, 2, vec![body])
}

/// An entry that does what `planned` says.
fn plans(planned: Planned) -> Program {
    let outer = if planned == Planned::NestedTail {
        vec![block(Vec::new(), tail_await(0, 2))]
    } else {
        vec![
            block(Vec::new(), await_plan(0, 2, 1, 1)),
            block(Vec::new(), ret(1)),
        ]
    };
    let traps = |name: &str, params: u32| {
        let term = Terminator::Trap {
            trap: Trap::InvalidCheckedProgram,
            origin: OriginId::NONE,
        };
        function(name, params, false, params, vec![block(Vec::new(), term)])
    };
    let repeat = vec![
        block(
            vec![plan(1, fixture::TRAPS_0, &[])],
            Terminator::Branch {
                cond: Slot(0),
                then_block: BlockId(1),
                else_block: BlockId(2),
            },
        ),
        block(
            vec![scalar(2, 1), op(3, ScalarOp::I64Sub, 0, 2)],
            tail_call(fixture::REPEAT, &[3]),
        ),
        block(vec![code(2, 7), wrap(3, 2)], ret(3)),
    ];
    Program::new(
        vec![
            function("main", 0, false, 4, plans_main(planned)),
            function("leaf", 2, false, 3, vec![block(vec![wrap(2, 0)], ret(2))]),
            function("outer", 1, false, 2, outer),
            function("pass", 1, false, 1, vec![block(Vec::new(), ret(0))]),
            empty_leaf(),
            traps("traps0", 0),
            traps("traps2", 2),
            function("repeat", 1, false, 5, repeat),
        ],
        FuncId(0),
    )
    .with_constants(vec![Constant::Str("held".to_owned())])
    .with_origins(vec![origin(10), origin(20)])
}

/// `links` awaits, each in the body the one before it started, and each in
/// tail position or none.
fn chain(links: u64, tail: bool) -> Program {
    let awaits = || {
        if tail {
            tail_await(5, 1)
        } else {
            await_plan(5, 1, 6, 1)
        }
    };
    let mut main = vec![block(
        vec![scalar(4, links - 1), plan(5, 1, &[4])],
        awaits(),
    )];
    // A block an `await` goes on at exists only where one does: every block of
    // a program is reachable.
    let after = if tail { 0 } else { 1 };
    if !tail {
        main.push(block(Vec::new(), ret(6)));
    }
    let mut link = vec![block(
        vec![scalar(1, 0), op(2, ScalarOp::I64Eq, 0, 1)],
        Terminator::Branch {
            cond: Slot(2),
            then_block: BlockId(1 + after),
            else_block: BlockId(2 + after),
        },
    )];
    if !tail {
        link.push(block(Vec::new(), ret(6)));
    }
    link.push(block(vec![code(6, 7), wrap(7, 6)], ret(7)));
    link.push(block(
        vec![
            scalar(3, 1),
            op(4, ScalarOp::I64Sub, 0, 3),
            plan(5, 1, &[4]),
        ],
        awaits(),
    ));
    Program::new(
        vec![
            function("main", 0, false, 8, main),
            function("link", 1, false, 8, link),
        ],
        FuncId(0),
    )
    .with_origins(vec![origin(10), origin(20)])
}

/// An entry that awaits what it reads from a wrapper, a plan or a tuple.
fn awaits_a_cell(valid: bool, tail: bool) -> Program {
    let value = if valid {
        plan(0, 1, &[])
    } else {
        build(0, ObjectKind::Tuple, &[])
    };
    let insts = vec![value, wrap(1, 0), cell(2, 1)];
    let blocks = if tail {
        vec![block(insts, tail_await(2, 1))]
    } else {
        vec![
            block(insts, await_plan(2, 1, 0, 1)),
            block(Vec::new(), ret(0)),
        ]
    };
    Program::new(
        vec![function("main", 0, false, 3, blocks), empty_leaf()],
        FuncId(0),
    )
    .with_origins(vec![origin(10), origin(20)])
}

/// [`both_ways`], and the frame of each step of the two runs at each quota:
/// the function, the block it resumes at, its invocation, and the depth. They
/// are one sequence, which is answered.
fn watched_ways(
    name: &str,
    program: &Program,
    generated: impl Fn() -> Fixture,
    limit: u64,
) -> (Left, Vec<Visit>) {
    let left = both_ways(name, program, &generated, &[], limit);
    let code = Evaluator::new(program).expect("valid execution IR");
    let [sliced, whole] = QUOTAS.map(|quota| {
        let run = code.entry(&[], quota, limit);
        let (stepped, expected) = fixture::watch_entry(&run, code.globals());
        let (ran, visits) = fixture::watch_bridge(&generated(), limit, quota);
        assert_eq!(ran, stepped, "{name}, quota {quota}");
        assert_eq!(visits.len(), expected.len(), "{name}, quota {quota}");
        for (step, pair) in visits.iter().zip(&expected).enumerate() {
            assert_eq!(pair.0, pair.1, "{name}, quota {quota}, step {step}");
        }
        visits
    });
    assert!(sliced == whole, "{name}: the quota's steps");
    (left, whole)
}

/// The activations among `visits`, each where its function starts: the
/// function, its invocation's ordinal, parent, and origin, and the depth.
fn activations(visits: &[Visit]) -> Vec<(u32, u64, Option<u64>, u32, usize)> {
    visits
        .iter()
        .filter(|visit| visit.resume == 0)
        .map(|visit| {
            let Invocation {
                ordinal,
                parent,
                origin,
            } = visit.invocation;
            (visit.function, ordinal, parent, origin, visit.depth)
        })
        .collect()
}

/// 06 Native execution: "The stepper and generated code share these
/// transfers." Each position of a plan, built and awaited, on step functions
/// written by hand and on the stepper. The ordinals and the parents are those
/// of questions Q14: building runs nothing, each `await` takes the next
/// ordinal, and its parent is the invocation whose body performed it, in tail
/// position too. A function called between two awaits is part of its caller's
/// invocation.
#[test]
fn a_plan_runs_the_same_on_generated_code_and_on_the_stepper() {
    use fixture::{EMPTY_LEAF, LEAF, OUTER, PASS, REPEAT};
    let entry = (0, 1, None, 0, 1);
    let first = (LEAF, 2, Some(1), 1, 2);
    for planned in fixture::PLANNED {
        let name = format!("{planned:?}");
        let (left, visits) =
            watched_ways(&name, &plans(planned), || fixture::plans(planned), LIMIT);
        assert_eq!(left.entered, Entered::Returned(7), "{name}");
        assert_eq!(left.ran.live, 0, "{name}: a finished run holds nothing");
        let expected = match planned {
            Planned::Dropped => vec![entry],
            Planned::Rebuilt => {
                let calls = usize::try_from(fixture::REBUILT).unwrap() + 1;
                let mut all = vec![entry];
                all.extend(vec![(REPEAT, 1, None, 0, 1); calls]);
                all
            }
            Planned::Empty => vec![entry, (EMPTY_LEAF, 2, Some(1), 1, 2)],
            Planned::Once => vec![entry, first],
            Planned::Tail => vec![entry, (LEAF, 2, Some(1), 1, 1)],
            Planned::Twice => vec![entry, first, (LEAF, 3, Some(1), 2, 2)],
            Planned::Between => vec![
                entry,
                first,
                (PASS, 1, None, 0, 2),
                (LEAF, 3, Some(1), 2, 2),
            ],
            Planned::Nested => {
                vec![entry, (OUTER, 2, Some(1), 1, 2), (LEAF, 3, Some(2), 2, 3)]
            }
            Planned::NestedTail => {
                vec![entry, (OUTER, 2, Some(1), 1, 2), (LEAF, 3, Some(2), 2, 2)]
            }
        };
        assert_eq!(activations(&visits), expected, "{name}");
        let tail_transfers = match planned {
            Planned::Rebuilt => fixture::REBUILT + 1,
            Planned::Tail | Planned::NestedTail => 1,
            _ => 0,
        };
        assert_eq!(left.ran.stats.tail_transfers, tail_transfers, "{name}");
    }
}

/// 06 Native execution: "The dispatcher owns push, replace, and pop. No
/// generated Vibra call consumes another native stack frame directly." A chain
/// of 100,000 awaits in tail position runs in one frame of the context, and one
/// of 10,000 nested awaits in a frame of the context each; in both, every step,
/// the innermost with them, is at the native stack depth of the first.
#[test]
fn an_await_takes_no_native_frame() {
    for (links, tail) in [(100_000, true), (10_000, false)] {
        let name = format!("{links} awaits, tail {tail}");
        let left = both_ways(
            &name,
            &chain(links, tail),
            || fixture::chain(links, tail),
            &[],
            LIMIT,
        );
        assert_eq!(left.entered, Entered::Returned(7), "{name}");
        assert_eq!(left.ran.live, 0, "{name}");
        let (depth, tail_transfers) = if tail {
            (1, links)
        } else {
            (usize::try_from(links).unwrap() + 1, 0)
        };
        assert_eq!(left.ran.stats.max_depth, depth, "{name}");
        assert_eq!(left.ran.stats.tail_transfers, tail_transfers, "{name}");
        for quota in QUOTAS {
            let fixture = fixture::chain(links, tail);
            let before = fixture::steps();
            let ran = run_bridge(&fixture, LIMIT, quota);
            assert_eq!(ran.outcome, Outcome::Completed, "{name}");
            // One step of the entry and one of each link, and one more of each
            // but the innermost that goes on after its `await`.
            let steps = if tail { links + 1 } else { 2 * links + 1 };
            assert_eq!(fixture::steps() - before, steps, "{name}");
            assert_eq!(fixture::stack_spread(), 0, "{name}, quota {quota}");
        }
    }
    // The measure sees native frames where there are some.
    assert_eq!(fixture::native_spread(0), 0);
    let (one, ten) = (fixture::native_spread(1), fixture::native_spread(10));
    assert!(0 < one && one < ten, "{one} and {ten} bytes");
}

/// Awaits past the limit of the context are memory exhaustion on both.
#[test]
fn nested_awaits_past_the_limit_are_exhaustion_on_both() {
    let left = both_ways(
        "nested awaits past the limit",
        &chain(10_000, false),
        || fixture::chain(10_000, false),
        &[],
        64 * 1024,
    );
    assert_eq!(left.entered, Entered::MemoryExhausted);
}

/// A value read from an object may be any reference. Questions, Q14: "Awaiting
/// a value that is no plan is a defect of the toolchain", at the origin of the
/// `await`, on both; a plan read so is awaited.
#[test]
fn a_tuple_awaited_is_the_same_defect_on_both() {
    for tail in [false, true] {
        for valid in [true, false] {
            let name = format!("valid {valid}, tail {tail}");
            let (left, visits) = watched_ways(
                &name,
                &awaits_a_cell(valid, tail),
                || fixture::awaits_a_cell(valid, tail),
                LIMIT,
            );
            if valid {
                assert_eq!(left.entered, Entered::Returned(7), "{name}");
                assert_eq!(left.ran.live, 0, "{name}");
            } else {
                let defect = (Trap::InvalidCheckedProgram, Some(origin(10)));
                assert_eq!(left.trap(), Some(defect), "{name}");
                assert_eq!(visits.len(), 1, "{name}: no invocation started");
            }
        }
    }
}

// -- the host transfer ---------------------------------------------------------

use vibra_exec::ReplyShape;
use vibra_ir::external::host::HostOp;

/// The demo with its host transfer, as `fixture::reading_demo` describes it.
pub fn reading_demo(rounds: u64, trap: bool) -> Program {
    let end = if trap {
        block(
            Vec::new(),
            Terminator::Trap {
                trap: Trap::InvalidHostValue,
                origin: OriginId(2),
            },
        )
    } else {
        let variant = Inst::Variant {
            dst: Slot(7),
            object: Slot(6),
        };
        block(vec![variant, wrap(7, 7)], ret(7))
    };
    let main = vec![
        block(
            vec![
                Inst::Function {
                    dst: Slot(1),
                    function: FuncId(1),
                    captures: Vec::new(),
                },
                scalar(2, rounds),
            ],
            Terminator::Call {
                callee: Callee::Indirect(Slot(1), vibra_exec::OriginId::NONE),
                args: vec![Slot(2)],
                dst: Slot(3),
                resume: BlockId(1),
            },
        ),
        block(
            vec![
                drop(1),
                drop(3),
                held_text(4),
                build(4, ObjectKind::List, &[4]),
                wrap(4, 4),
                plan(5, 3, &[0, 4]),
            ],
            await_plan(5, 1, 6, 2),
        ),
        end,
    ];
    let op = HostOp::FsReadText;
    let read = Terminator::Host {
        op,
        grant: Slot(0),
        args: vec![Slot(1)],
        shape: ReplyShape {
            ok: 1,
            err: 0,
            cases: op.row().error.cases().into_iter().rev().zip(0..).collect(),
        },
        dst: Slot(2),
        resume: BlockId(1),
    };
    let member = vec![block(Vec::new(), read), block(Vec::new(), ret(2))];
    Program::new(
        vec![
            function("main", 1, false, 8, main),
            hop("even", 2),
            hop("odd", 1),
            function("read", 2, false, 3, member),
        ],
        FuncId(0),
    )
    .with_constants(vec![Constant::Str("a.txt".to_owned())])
    .with_origins(vec![origin(10), origin(20)])
    .with_entry_params(vec![required("@notes")])
}
