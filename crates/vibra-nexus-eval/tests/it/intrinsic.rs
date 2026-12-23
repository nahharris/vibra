//! The intrinsic instruction on the stepper: each position of the context's
//! method through a stepped program, the rejection of a row the context has
//! no method for, the quota a long row charges, and random programs over the
//! rows.
//!
//! `docs/spec/06-runtime.md`, "Native execution": "A new IR operation arrives
//! together with its verification rule, its accepted and rejected tests, its
//! stepper semantics, and its code generation."

#![allow(clippy::panic)]

use std::panic::{AssertUnwindSafe, catch_unwind};

use vibra_exec::{
    Block, BlockId, Callee, ConstId, Constant, FuncId, INTRINSIC_ROWS, Inst, InstKind,
    ObjectKind, OriginId, Program, ScalarClass, Slot, Terminator, verified, verify,
};
use vibra_ir::Value;
use vibra_ir::external::{
    CompilerIntrinsic, IntegerOp, IntegerType, Outcome as Specified,
};
use vibra_nexus::{Cell, INTRINSICS, Outcome, Trap, UNBOUNDED};
use vibra_nexus_eval::{EvalError, Evaluator, STEPPED};

use super::{LIMIT, block, execute, function, ret, scalar};

const VALID_NAMES: CompilerIntrinsic = CompilerIntrinsic::FsValidNames;
const U8_EQUAL: CompilerIntrinsic =
    CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::Equal);

const TRUE: Cell = Cell::i32(1);
const FALSE: Cell = Cell::i32(0);

/// The trap of a toolchain defect, which has no origin.
const DEFECT: Outcome = Outcome::Trapped(Trap {
    trap: vibra_ir::Trap::InvalidCheckedProgram,
    origin: 0,
});

fn intrinsic(dst: u32, row: CompilerIntrinsic, args: &[u32]) -> Inst {
    Inst::Intrinsic {
        dst: Slot(dst),
        intrinsic: row,
        args: args.iter().copied().map(Slot).collect(),
        origin: OriginId::NONE,
    }
}

fn byte(dst: u32, bits: u64) -> Inst {
    Inst::Scalar {
        dst: Slot(dst),
        class: ScalarClass::I32,
        bits,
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
    let mut insts: Vec<Inst> = (0..list)
        .map(|index| Inst::Constant {
            dst: Slot(index),
            constant: ConstId(index),
        })
        .collect();
    insts.push(Inst::Build {
        dst: Slot(list),
        kind: ObjectKind::List,
        variant: 0,
        cells: (0..list).map(Slot).collect(),
    });
    insts.push(intrinsic(list + 1, VALID_NAMES, &[list]));
    insts
}

fn strings(names: &[&str]) -> Vec<Constant> {
    names
        .iter()
        .map(|name| Constant::Str((*name).to_owned()))
        .collect()
}

/// A program that returns the answer of `fs.validNames` over `names`.
fn valid_names(names: &[&str]) -> Program {
    let list = count(names);
    let body = block(ask_valid_names(names), ret(list + 1));
    let main = function("main", 0, false, list + 2, vec![body]);
    Program::new(vec![main], FuncId(0)).with_constants(strings(names))
}

/// A program that returns the answer of `u8.equal` over two cells.
fn u8_equal(left: u64, right: u64) -> Program {
    let insts = vec![
        byte(0, left),
        byte(1, right),
        intrinsic(2, U8_EQUAL, &[0, 1]),
    ];
    let main = function("main", 0, false, 3, vec![block(insts, ret(2))]);
    Program::new(vec![main], FuncId(0))
}

/// Steps `program` whole and with a yield at every checkpoint, and answers
/// the result both runs give.
fn answer(program: &Program) -> Cell {
    let whole = execute(program, LIMIT, UNBOUNDED);
    let sliced = execute(program, LIMIT, 1);
    for ran in [&whole, &sliced] {
        assert_eq!(ran.outcome, Outcome::Completed, "{program}");
        assert_eq!(ran.requests, 0, "{program}");
        assert_eq!(ran.live, 0, "a finished run holds nothing: {program}");
    }
    assert_eq!(whole.result, sliced.result, "{program}");
    whole.result
}

/// The stepper against the reference interpreter, at each position of
/// `fs.validNames`. The expected answers are those of
/// `docs/spec/03-effects.md`, "Filesystem policies": a name "is rejected if
/// it is `.` or `..`, contains `/`, `\`, `:`, NUL, or a control character,
/// ends in a dot or a space, or is a reserved device name", and is non-empty.
/// The interpreter's row is `vibra_ir::names::valid_names` over the list's
/// strings, so the stepped answer is compared with that function too.
#[test]
fn the_stepper_answers_valid_names_as_the_interpreter_does() {
    for (names, valid) in [
        (&["src", "main.vib"][..], true),
        (&["a"], true),
        (&[], true),
        (&["."], false),
        (&[".."], false),
        (&["a/b"], false),
        (&["a\\b"], false),
        (&[""], false),
        (&["src", "..", "main.vib"], false),
        (&["src", "main.vib", ""], false),
    ] {
        let expected = if valid { TRUE } else { FALSE };
        assert_eq!(answer(&valid_names(names)), expected, "{names:?}");
        assert_eq!(vibra_ir::names::valid_names(names), valid, "{names:?}");
    }
}

/// `docs/spec/06-runtime.md`, "Integer operations": `equal` compares two
/// values of the type.
#[test]
fn the_stepper_answers_u8_equal_at_the_bounds_of_a_byte() {
    for (left, right, equal) in [
        (0, 0, true),
        (255, 255, true),
        (0, 255, false),
        (255, 0, false),
        (7, 7, true),
        (7, 8, false),
    ] {
        let expected = if equal { TRUE } else { FALSE };
        assert_eq!(answer(&u8_equal(left, right)), expected, "{left}, {right}");
    }
}

/// The registry's vectors of `u8.equal` are the samples every implementation
/// of the row is held to, the interpreter's among them.
#[test]
fn the_stepper_answers_u8_equal_as_the_vectors_of_the_registry_do() {
    let mut compared = 0;
    for vector in U8_EQUAL.vectors() {
        let [Value::U8(left), Value::U8(right)] = vector.operands[..] else {
            panic!("a vector of `u8.equal` has two `U8` operands");
        };
        let expected = if vector.outcome == Specified::Value(Value::bool(true)) {
            TRUE
        } else {
            assert_eq!(vector.outcome, Specified::Value(Value::bool(false)));
            FALSE
        };
        let program = u8_equal(u64::from(left), u64::from(right));
        assert_eq!(answer(&program), expected, "{left}, {right}");
        compared += 1;
    }
    assert!(compared > 0, "the registry has no vector of `u8.equal`");
    assert!(VALID_NAMES.vectors().is_empty());
}

/// The example the execution IR gives for the kind steps to its answer.
#[test]
fn the_example_of_the_intrinsic_kind_steps() {
    assert!(STEPPED.contains(&InstKind::Intrinsic));
    // `u8.equal` over two cells that hold `7`.
    assert_eq!(answer(&InstKind::Intrinsic.example()), TRUE);
}

/// The rows the verifier has a rule for are the rows the context has a
/// method for.
#[test]
fn the_rows_with_a_rule_are_the_rows_with_a_method() {
    assert_eq!(INTRINSIC_ROWS, INTRINSICS);
}

/// A program that asks `row`, a row without a rule, of one scalar. With
/// `called` false the instruction is in a function nothing calls.
fn asks(row: CompilerIntrinsic, called: bool) -> Program {
    let asking = vec![block(vec![scalar(0, 1), intrinsic(1, row, &[0])], ret(1))];
    if called {
        return Program::new(vec![function("main", 0, false, 2, asking)], FuncId(0));
    }
    let main = function("main", 0, false, 1, vec![block(vec![scalar(0, 1)], ret(0))]);
    let unused = function("unused", 0, false, 2, asking);
    Program::new(vec![main, unused], FuncId(0))
}

/// 06 Native execution: "An executor that does not support an admitted
/// operation MUST reject the program before running any of it." A verified
/// program that holds a registered row the context has no method for is
/// refused by the row's name, and no evaluator exists to step any of it.
#[test]
fn a_row_the_context_has_no_method_for_is_refused_whole() {
    let row = CompilerIntrinsic::DictFromList;
    assert!(row.is_row());
    assert!(!INTRINSICS.contains(&row));
    let refusal = Some(EvalError::UnsupportedIntrinsic("dict.fromList".to_owned()));
    for called in [true, false] {
        let program = asks(row, called);
        assert_eq!(verify(&program), Ok(()));
        assert!(STEPPED.contains(&InstKind::Intrinsic));
        assert_eq!(Evaluator::new(&program).err(), refusal);
        let proof = verified(&program).expect("the program verifies");
        assert_eq!(Evaluator::from_verified(proof).err(), refusal);
    }
}

/// Every row of the registry is stepped or refused by its own name.
#[test]
fn every_row_is_stepped_or_refused_by_name() {
    let mut refused = 0;
    for row in CompilerIntrinsic::all() {
        if INTRINSICS.contains(&row) {
            continue;
        }
        let program = asks(row, true);
        assert_eq!(verify(&program), Ok(()), "{}", row.symbol());
        assert_eq!(
            Evaluator::new(&program).err(),
            Some(EvalError::UnsupportedIntrinsic(row.symbol())),
            "{}",
            row.symbol()
        );
        refused += 1;
    }
    // `fs.validNames`, `u8.equal`, the three assertion rows, the 59 plain and 60 checked
    // integer rows, the four list rows, the 56 conversions, `str.equal`, the 14
    // float rows, six byte rows, `dict.entries`, the two character rows and the
    // 20 number text rows, the three grant narrowings, the seven other text rows and
    // the two steps of `Iter` are stepped.
    assert_eq!(
        INTRINSICS.len(),
        5 + 59 + 60 + 4 + 56 + 1 + 14 + 6 + 1 + 2 + 20 + 3 + 7 + 2
    );
    assert_eq!(refused, CompilerIntrinsic::all().len() - INTRINSICS.len());
    assert!(Evaluator::new(&valid_names(&["a"])).is_ok());
    assert!(Evaluator::new(&u8_equal(1, 1)).is_ok());
}

/// The verifier checks the cell class of an operand, and the checker its
/// type. A program that passes a value of the right class and another type
/// is a defect of the toolchain, and the run stops with that trap.
#[test]
fn an_operand_of_the_right_class_and_another_type_is_a_toolchain_defect() {
    // A `str` where the `List(Str)` is owed: both are references.
    let insts = vec![
        Inst::Constant {
            dst: Slot(0),
            constant: ConstId(0),
        },
        intrinsic(1, VALID_NAMES, &[0]),
    ];
    let main = function("main", 0, false, 2, vec![block(insts, ret(1))]);
    let no_list = Program::new(vec![main], FuncId(0)).with_constants(strings(&["a"]));
    // A 32-bit cell that is no byte.
    let no_byte = u8_equal(256, 0);
    for program in [no_list, no_byte] {
        assert_eq!(verify(&program), Ok(()), "{program}");
        for quota in [UNBOUNDED, 1] {
            let ran = execute(&program, LIMIT, quota);
            assert_eq!(ran.outcome, DEFECT, "{program}");
            assert_eq!(ran.requests, 0);
        }
    }
}

/// `main` asks `fs.validNames` of the list of `names`, calls a function that
/// returns at once, and returns the answer: two checkpoints before the last
/// step, the first of them after the row.
fn asks_before_a_call(names: &[&str]) -> Program {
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

/// A long row charges its work: one unit for each name and one for each of
/// its characters, paid at the checkpoint after the row. The two checkpoints
/// cost one unit each, so a quota that covers them and the charge never
/// yields, and a quota one unit smaller yields once.
#[test]
fn a_long_row_charges_its_work_at_the_next_checkpoint() {
    for (names, charge) in
        [(&[][..], 0), (&["ab", "c"], 2 + 3), (&["..", "abc"], 2 + 5)]
    {
        let program = asks_before_a_call(names);
        let whole = execute(&program, LIMIT, UNBOUNDED);
        assert_eq!(whole.outcome, Outcome::Completed);
        assert_eq!(whole.stats.yields, 0);
        let cost = 2 + charge;
        for (quota, yields) in [(cost + 1, 0), (cost, 1)] {
            let ran = execute(&program, LIMIT, quota);
            assert_eq!(ran.outcome, Outcome::Completed, "{names:?}, quota {quota}");
            assert_eq!(ran.result, whole.result, "{names:?}, quota {quota}");
            assert_eq!(ran.stats.yields, yields, "{names:?}, quota {quota}");
            assert_eq!(ran.live, 0, "{names:?}, quota {quota}");
        }
    }
}

/// A splitmix64 generator.
struct Rng(u64);

impl Rng {
    fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number below `bound`, or `0` when `bound` is `0`.
    fn below(&mut self, bound: usize) -> usize {
        let bound = u64::try_from(bound).unwrap().max(1);
        usize::try_from(self.draw() % bound).unwrap()
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        items.get(self.below(items.len())).copied()
    }
}

/// The names a random program draws from, each with whether the profile of
/// "Filesystem policies" admits it.
const POOL: [(&str, bool); 8] = [
    ("a", true),
    ("src", true),
    ("main.vib", true),
    (".", false),
    ("..", false),
    ("a/b", false),
    ("a\\b", false),
    ("", false),
];

/// What a slot of a random program holds.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Held {
    Byte(u8),
    Bool,
    /// A `str`: an index of [`POOL`].
    Name(usize),
    /// A `List(Str)`: indices of [`POOL`].
    List(Vec<usize>),
}

/// The slots a random program computes in. One more slot holds its result.
const FRAME: u32 = 12;

/// One function under construction and the value of each of its slots. Every
/// instruction it emits has operands of the types its row owes, and every
/// answer of a row selects a branch whose wrong side is a trap, so a program
/// that returns has given every answer the model expects.
struct Model {
    slots: Vec<Option<Held>>,
    insts: Vec<Inst>,
    blocks: Vec<Block>,
    /// The answers checked so far.
    checks: u64,
}

impl Model {
    fn matching(&self, wanted: impl Fn(Option<&Held>) -> bool) -> Vec<u32> {
        (0..FRAME)
            .filter(|slot| wanted(self.slots[usize::try_from(*slot).unwrap()].as_ref()))
            .collect()
    }

    fn empty(&self, rng: &mut Rng) -> Option<u32> {
        rng.pick(&self.matching(|held| held.is_none()))
    }

    fn full(&self, rng: &mut Rng) -> Option<u32> {
        rng.pick(&self.matching(|held| held.is_some()))
    }

    fn get(&self, slot: u32) -> Option<Held> {
        self.slots[usize::try_from(slot).unwrap()].clone()
    }

    fn set(&mut self, slot: u32, held: Option<Held>) {
        self.slots[usize::try_from(slot).unwrap()] = held;
    }

    /// Ends the block with a branch on the answer in `cond`: the side the
    /// model does not expect is a trap, and the other continues.
    fn check(&mut self, cond: u32, expected: bool) {
        let here = u32::try_from(self.blocks.len()).unwrap();
        let (wrong, next) = (BlockId(here + 1), BlockId(here + 2));
        let (then_block, else_block) = if expected {
            (next, wrong)
        } else {
            (wrong, next)
        };
        let insts = std::mem::take(&mut self.insts);
        self.blocks.push(block(
            insts,
            Terminator::Branch {
                cond: Slot(cond),
                then_block,
                else_block,
            },
        ));
        self.blocks.push(block(
            Vec::new(),
            Terminator::Trap {
                trap: vibra_ir::Trap::InvalidHostValue,
                origin: OriginId::NONE,
            },
        ));
        self.checks += 1;
    }

    fn step(&mut self, rng: &mut Rng) {
        match rng.below(8) {
            0 => {
                if let Some(dst) = self.empty(rng) {
                    let value = match rng.below(3) {
                        0 => 0,
                        1 => 255,
                        _ => u8::try_from(rng.below(256)).unwrap(),
                    };
                    self.insts.push(byte(dst, u64::from(value)));
                    self.set(dst, Some(Held::Byte(value)));
                }
            }
            1 => {
                if let Some(dst) = self.empty(rng) {
                    let name = rng.below(POOL.len());
                    self.insts.push(Inst::Constant {
                        dst: Slot(dst),
                        constant: ConstId(u32::try_from(name).unwrap()),
                    });
                    self.set(dst, Some(Held::Name(name)));
                }
            }
            2 => {
                let Some(dst) = self.empty(rng) else {
                    return;
                };
                let mut names =
                    self.matching(|held| matches!(held, Some(Held::Name(_))));
                let mut cells = Vec::new();
                for _ in 0..rng.below(4) {
                    if names.is_empty() {
                        break;
                    }
                    cells.push(names.swap_remove(rng.below(names.len())));
                }
                let mut list = Vec::new();
                for cell in &cells {
                    if let Some(Held::Name(name)) = self.get(*cell) {
                        list.push(name);
                    }
                    self.set(*cell, None);
                }
                self.insts.push(Inst::Build {
                    dst: Slot(dst),
                    kind: ObjectKind::List,
                    variant: 0,
                    cells: cells.into_iter().map(Slot).collect(),
                });
                self.set(dst, Some(Held::List(list)));
            }
            3 => {
                let lists = self.matching(|held| matches!(held, Some(Held::List(_))));
                if let Some(list) = rng.pick(&lists)
                    && let Some(dst) = self.empty(rng)
                    && let Some(Held::List(names)) = self.get(list)
                {
                    self.insts.push(intrinsic(dst, VALID_NAMES, &[list]));
                    self.set(dst, Some(Held::Bool));
                    self.check(dst, names.iter().all(|name| POOL[*name].1));
                }
            }
            4 => {
                let bytes = self.matching(|held| matches!(held, Some(Held::Byte(_))));
                if let Some(left) = rng.pick(&bytes)
                    && let Some(right) = rng.pick(&bytes)
                    && let Some(dst) = self.empty(rng)
                {
                    self.insts.push(intrinsic(dst, U8_EQUAL, &[left, right]));
                    self.set(dst, Some(Held::Bool));
                    self.check(dst, self.get(left) == self.get(right));
                }
            }
            5 => {
                if let Some(src) = self.full(rng)
                    && let Some(dst) = self.empty(rng)
                {
                    self.insts.push(Inst::Copy {
                        dst: Slot(dst),
                        src: Slot(src),
                    });
                    self.set(dst, self.get(src));
                }
            }
            6 => {
                if let Some(slot) = self.full(rng) {
                    self.insts.push(Inst::Drop { slot: Slot(slot) });
                    self.set(slot, None);
                }
            }
            _ => {
                if let Some(src) = self.full(rng)
                    && let Some(dst) = self.empty(rng)
                {
                    self.insts.push(Inst::Move {
                        dst: Slot(dst),
                        src: Slot(src),
                    });
                    self.set(dst, self.get(src));
                    self.set(src, None);
                }
            }
        }
    }
}

/// A random program whose every operand has the type its instruction owes,
/// and the number of answers it checks, which it returns.
fn generate(rng: &mut Rng) -> (Program, u64) {
    let mut model = Model {
        slots: vec![None; usize::try_from(FRAME).unwrap()],
        insts: Vec::new(),
        blocks: Vec::new(),
        checks: 0,
    };
    for _ in 0..4 + rng.below(40) {
        model.step(rng);
    }
    model.insts.push(scalar(FRAME, model.checks));
    model.blocks.push(block(model.insts, ret(FRAME)));
    let main = function("main", 0, false, FRAME + 1, model.blocks);
    let names: Vec<&str> = POOL.iter().map(|(name, _)| *name).collect();
    let program = Program::new(vec![main], FuncId(0)).with_constants(strings(&names));
    (program, model.checks)
}

/// Where each intrinsic instruction of the entry function is: its block and
/// its index.
fn sites(program: &Program) -> Vec<(usize, usize)> {
    let mut sites = Vec::new();
    for (b, block) in program.functions[0].blocks.iter().enumerate() {
        for (i, inst) in block.insts.iter().enumerate() {
            if matches!(inst, Inst::Intrinsic { .. }) {
                sites.push((b, i));
            }
        }
    }
    sites
}

/// Changes one field of one intrinsic instruction of `program`, if it has
/// one: its row, an operand, its operand count, or its destination.
fn mutate(program: &mut Program, rng: &mut Rng) {
    let Some((b, i)) = rng.pick(&sites(program)) else {
        return;
    };
    let wild = |rng: &mut Rng| {
        Slot(u32::try_from(rng.below(usize::try_from(FRAME).unwrap() + 3)).unwrap())
    };
    if let Inst::Intrinsic {
        dst,
        intrinsic,
        args,
        ..
    } = &mut program.functions[0].blocks[b].insts[i]
    {
        match rng.below(7) {
            0 => {
                *intrinsic = if *intrinsic == VALID_NAMES {
                    U8_EQUAL
                } else {
                    VALID_NAMES
                };
            }
            1 => *intrinsic = CompilerIntrinsic::DictFromList,
            2 => {
                *intrinsic =
                    CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::Neg);
            }
            3 => {
                let at = rng.below(args.len());
                args[at] = wild(rng);
            }
            4 => args.push(wild(rng)),
            5 => {
                args.pop();
            }
            _ => *dst = wild(rng),
        }
    }
}

/// The fuzzer over the rule, on the stepper. Every program generated with
/// operands of the right types verifies and steps to its result with no
/// trap, whole and with a yield at every checkpoint. A program with one field
/// of an intrinsic instruction changed is rejected by the verifier, refused
/// by the row's name, or stepped without a panic to one of three endings: its
/// result, the trap of an answer the model did not expect, or the trap of a
/// toolchain defect.
#[test]
fn random_programs_over_the_rows_step_to_their_results() {
    const PROGRAMS: u64 = 2_000;
    let mut seeds = Rng(0x5EED_0012_F0E1);
    let (mut answers, mut by_row) = (0_u64, [0_u64; 2]);
    let (mut invalid, mut refused) = (0_u64, 0_u64);
    let (mut completed, mut wrong, mut defects) = (0_u64, 0_u64, 0_u64);
    for _ in 0..PROGRAMS {
        let seed = seeds.draw();
        let mut rng = Rng(seed);
        let (program, checks) = generate(&mut rng);
        assert_eq!(verify(&program), Ok(()), "seed {seed:#x}\n{program}");
        for quota in [UNBOUNDED, 1] {
            let ran = execute(&program, LIMIT, quota);
            assert_eq!(
                ran.outcome,
                Outcome::Completed,
                "seed {seed:#x}, quota {quota}\n{program}"
            );
            assert_eq!(ran.result, Cell::i64(checks), "seed {seed:#x}");
            assert_eq!(ran.requests, 0, "seed {seed:#x}");
            assert_eq!(ran.live, 0, "seed {seed:#x}");
        }
        answers += checks;
        for (b, i) in sites(&program) {
            if let Inst::Intrinsic { intrinsic, .. } =
                &program.functions[0].blocks[b].insts[i]
            {
                by_row[usize::from(*intrinsic == U8_EQUAL)] += 1;
            }
        }

        let mut mutant = program.clone();
        mutate(&mut mutant, &mut rng);
        if mutant == program {
            continue;
        }
        match Evaluator::new(&mutant) {
            Err(EvalError::Invalid(_)) => invalid += 1,
            Err(EvalError::UnsupportedIntrinsic(row)) => {
                assert_eq!(row, "dict.fromList", "seed {seed:#x}");
                refused += 1;
            }
            Err(EvalError::Unsupported(kind)) => {
                panic!("seed {seed:#x}: `{kind}` is a stepped kind")
            }
            Err(EvalError::Types(fault)) => {
                panic!("seed {seed:#x}: the runtime refuses a verified table: {fault}")
            }
            Err(EvalError::Implementations(fault)) => {
                panic!("seed {seed:#x}: the runtime refuses a verified table: {fault}")
            }
            Ok(_) => {
                let ran = catch_unwind(AssertUnwindSafe(|| {
                    execute(&mutant, LIMIT, UNBOUNDED)
                }));
                let Ok(ran) = ran else {
                    panic!("the stepper panicked: seed {seed:#x}\n{mutant}")
                };
                assert_eq!(ran.requests, 0, "seed {seed:#x}");
                let unexpected = Outcome::Trapped(Trap {
                    trap: vibra_ir::Trap::InvalidHostValue,
                    origin: 0,
                });
                if ran.outcome == Outcome::Completed {
                    completed += 1;
                } else if ran.outcome == unexpected {
                    wrong += 1;
                } else {
                    assert_eq!(ran.outcome, DEFECT, "seed {seed:#x}\n{mutant}");
                    defects += 1;
                }
            }
        }
    }
    println!(
        "{PROGRAMS} programs, {answers} answers checked ({} of fs.validNames, {} of u8.equal); mutants: {invalid} invalid, {refused} refused by row, {completed} completed, {wrong} with an unexpected answer, {defects} defect traps",
        by_row[0], by_row[1]
    );
    assert!(
        by_row[0] >= PROGRAMS,
        "fs.validNames ran {} times",
        by_row[0]
    );
    assert!(by_row[1] >= PROGRAMS, "u8.equal ran {} times", by_row[1]);
    assert!(invalid > 0, "no mutant was rejected by the verifier");
    assert!(refused > 0, "no mutant was refused by its row");
    assert!(
        completed + wrong + defects > 0,
        "no mutant passed the verifier"
    );
}
