//! The insertion of a dict's pairs in key order (`docs/spec/02-type-system.md`,
//! "Dict keys, equality, and order"; `docs/spec/06-runtime.md`, "Evaluation").
//!
//! A `Dict(K V)` is held as the `List({K V})` of its entries in key order: the
//! representation its wrapper declaration gives it, which the runtime
//! chapter's "Representation latitude" lets a toolchain hold directly. A dict
//! literal evaluates its keys and values in written order into a list of
//! pairs, then hands that list and the comparison of its key type to one
//! function of the program, written here, which inserts the pairs one by one.
//!
//! Each pair is placed by a binary search of the entries already placed: the
//! comparison is called with the new key on the left and the key at the
//! middle of the bounds on the right, exactly as the interpreter calls it, so
//! a comparison that traps or does not end does so at the same pair on every
//! executor. `less` keeps the lower half, `greater` the upper one, and
//! `equal` replaces the value of the entry found: the earlier key stays, with
//! the later value, at its place. Every comparison is a call through the
//! function value the function was passed, so it is a checkpoint: a
//! comparison that suspends resumes the same search, whose pending pair and
//! bounds live in the frame.
//!
//! The entries are read and rebuilt with the list rows of the registry: an
//! entry at an index is the one item of a slice of length one, and a placed
//! pair makes a new list of the prefix, the pair and the suffix. Each rebuilt
//! list releases the one before it, and with it a replaced entry.
//!
//! A lookup is one more function of the program, [`find`]: the same search of
//! the entries of a dict for one key, with the key looked up on the left. It
//! answers `some` of the value of the entry whose key compares `equal`, and
//! `none` when the bounds meet. It reads nothing of an entry but its key
//! until the comparison has answered `equal`.

use vibra_exec::{
    Block, BlockId, Callee, Function, Inst, IntOp, ObjectKind, OriginId, ScalarClass,
    ScalarOp, Slot, Terminator,
};
use vibra_ir::external::{CompilerIntrinsic, IntegerType};
use vibra_ir::{CheckedModuleSet, SourceOrigin, Trap};

use super::LowerError::{self, Malformed};
use super::layout;

type Result<T> = std::result::Result<T, LowerError>;

/// The comparison, a function value of two keys answering an `Ordering`.
const COMPARE: Slot = Slot(0);
/// The pairs in written order, a `List({K V})`.
const PENDING: Slot = Slot(1);
/// The entries placed so far, in key order.
const BUILT: Slot = Slot(2);
/// The number of pairs, and the index of the next one.
const COUNT: Slot = Slot(3);
const NEXT: Slot = Slot(4);
/// The bounds of the search, and its middle.
const LOW: Slot = Slot(5);
const HIGH: Slot = Slot(6);
const MIDDLE: Slot = Slot(7);
/// The pair being placed.
const ENTRY: Slot = Slot(8);
/// The two keys compared, and the answer.
const LEFT: Slot = Slot(9);
const RIGHT: Slot = Slot(10);
const ORDER: Slot = Slot(11);
const CASE: Slot = Slot(12);
/// Temporaries.
const FOUND: Slot = Slot(13);
const OPTION: Slot = Slot(14);
const SINGLE: Slot = Slot(15);
const PREFIX: Slot = Slot(16);
const SUFFIX: Slot = Slot(17);
const GROWN: Slot = Slot(18);
const REBUILT: Slot = Slot(19);
const PAIR: Slot = Slot(20);
const COND: Slot = Slot(21);
const ONE: Slot = Slot(22);
const BOUND: Slot = Slot(23);
const ZERO: Slot = Slot(24);
const LENGTH: Slot = Slot(25);
const SPAN: Slot = Slot(26);
const AMOUNT: Slot = Slot(27);
const HALF: Slot = Slot(28);
const SLOTS: u32 = 29;

/// What [`find`] takes in place of [`PENDING`] and [`BUILT`]: the entries in
/// key order, and the key looked up.
const ENTRIES: Slot = PENDING;
const KEY: Slot = BUILT;
/// What [`find`] answers with, and the value it holds.
const VALUE: Slot = PAIR;
const ANSWER: Slot = REBUILT;

/// The blocks, in order.
const START: BlockId = BlockId(0);
const OUTER: BlockId = BlockId(1);
const TAKE: BlockId = BlockId(2);
const SEARCH: BlockId = BlockId(3);
const PROBE: BlockId = BlockId(4);
const ANSWERED: BlockId = BlockId(5);
const LESS: BlockId = BlockId(6);
const GREATER: BlockId = BlockId(7);
const EQUAL: BlockId = BlockId(8);
const INSERT: BlockId = BlockId(9);
const ADVANCE: BlockId = BlockId(10);
const DONE: BlockId = BlockId(11);
const DEFECT: BlockId = BlockId(12);
const BLOCKS: usize = 13;

/// The instructions of one block.
#[derive(Default)]
struct Insts(Vec<Inst>);

impl Insts {
    fn push(&mut self, inst: Inst) {
        self.0.push(inst);
    }

    fn drop(&mut self, slot: Slot) {
        self.push(Inst::Drop { slot });
    }

    fn wide(&mut self, dst: Slot, bits: u64) {
        self.push(Inst::Scalar {
            dst,
            class: ScalarClass::I64,
            bits,
        });
    }

    fn op(&mut self, dst: Slot, op: ScalarOp, args: [Slot; 2]) {
        self.push(Inst::Op {
            dst,
            op,
            args: args.to_vec(),
        });
    }

    fn row(&mut self, dst: Slot, intrinsic: CompilerIntrinsic, args: &[Slot]) {
        self.push(Inst::Intrinsic {
            dst,
            intrinsic,
            args: args.to_vec(),
            origin: OriginId::NONE,
        });
    }

    fn cell(&mut self, dst: Slot, object: Slot, index: u32) {
        self.push(Inst::Cell { dst, object, index });
    }

    /// `dst` = `at` + 1, for an `at` below a list's length.
    fn successor(&mut self, dst: Slot, at: Slot) {
        self.wide(ONE, 1);
        self.op(dst, ScalarOp::I64Add, [at, ONE]);
        self.drop(ONE);
    }

    /// The list of the cells of `list` from `start` to `end`, which name a
    /// range of it: the one cell of the `some` of a slice.
    fn range(&mut self, dst: Slot, list: Slot, start: Slot, end: Slot) {
        self.row(OPTION, CompilerIntrinsic::ListSlice, &[list, start, end]);
        self.cell(dst, OPTION, 0);
        self.drop(OPTION);
    }

    /// The item of `list` at `at`, an index below its length.
    fn item(&mut self, dst: Slot, list: Slot, at: Slot) {
        self.successor(BOUND, at);
        self.range(SINGLE, list, at, BOUND);
        self.drop(BOUND);
        self.cell(dst, SINGLE, 0);
        self.drop(SINGLE);
    }

    /// [`MIDDLE`] is the middle of the bounds, `low + (high - low) / 2`,
    /// which never overflows.
    fn middle(&mut self) {
        let u64_op = |op| ScalarOp::Int(op, IntegerType::U64);
        self.op(SPAN, u64_op(IntOp::Sub), [HIGH, LOW]);
        self.push(Inst::Scalar {
            dst: AMOUNT,
            class: ScalarClass::I32,
            bits: 1,
        });
        self.op(HALF, u64_op(IntOp::ShiftRight), [SPAN, AMOUNT]);
        self.drop(SPAN);
        self.drop(AMOUNT);
        self.op(MIDDLE, u64_op(IntOp::Add), [LOW, HALF]);
        self.drop(HALF);
    }

    /// The search goes on in the half below [`MIDDLE`].
    fn lower_half(&mut self) {
        self.drop(CASE);
        self.drop(HIGH);
        self.push(Inst::Move {
            dst: HIGH,
            src: MIDDLE,
        });
    }

    /// The search goes on in the half above [`MIDDLE`].
    fn upper_half(&mut self) {
        self.drop(CASE);
        self.drop(LOW);
        self.successor(LOW, MIDDLE);
        self.drop(MIDDLE);
    }

    /// Replaces the entries of [`BUILT`] from `start` to `end` by the pair
    /// `pair`, which stays borrowed.
    fn splice(&mut self, start: Slot, end: Slot, pair: Slot) {
        self.wide(ZERO, 0);
        self.range(PREFIX, BUILT, ZERO, start);
        self.drop(ZERO);
        self.row(LENGTH, CompilerIntrinsic::ListLength, &[BUILT]);
        self.range(SUFFIX, BUILT, end, LENGTH);
        self.drop(LENGTH);
        self.row(GROWN, CompilerIntrinsic::ListAppend, &[PREFIX, pair]);
        self.drop(PREFIX);
        self.row(REBUILT, CompilerIntrinsic::ListConcat, &[GROWN, SUFFIX]);
        self.drop(GROWN);
        self.drop(SUFFIX);
        self.drop(BUILT);
        self.push(Inst::Move {
            dst: BUILT,
            src: REBUILT,
        });
    }
}

/// Calls the comparison on [`LEFT`] and [`RIGHT`].
fn compare(resume: BlockId) -> Terminator {
    Terminator::Call {
        callee: Callee::Indirect(COMPARE, vibra_exec::OriginId::NONE),
        args: vec![LEFT, RIGHT],
        dst: ORDER,
        resume,
    }
}

/// The block that reads the answer of the comparison and goes on at the block
/// of its case, those of `less`, `equal` and `greater` in `ways`.
fn answered(
    set: &CheckedModuleSet,
    ways: [BlockId; 3],
    defect: BlockId,
) -> Result<(Insts, Terminator)> {
    let cases = layout::ordering_cases(set).ok_or(Malformed("no Ordering"))?;
    let mut insts = Insts::default();
    insts.push(Inst::Variant {
        dst: CASE,
        object: ORDER,
    });
    insts.drop(ORDER);
    let mut targets = vec![defect; 3];
    for (case, block) in cases.into_iter().zip(ways) {
        *targets
            .get_mut(usize::try_from(case).map_err(|_| Malformed("Ordering"))?)
            .ok_or(Malformed("an Ordering of more than three cases"))? = block;
    }
    let switch = Terminator::Switch {
        value: CASE,
        targets,
        default: defect,
    };
    Ok((insts, switch))
}

/// The block an answer that is no `Ordering` reaches: the comparison of a
/// verified program answers one.
fn defect() -> (Insts, Terminator) {
    let mut insts = Insts::default();
    insts.drop(CASE);
    let trap = Terminator::Trap {
        trap: Trap::InvalidCheckedProgram,
        origin: OriginId::NONE,
    };
    (insts, trap)
}

/// `blocks` with the origin `origin` on every instruction and terminator,
/// which `origins` gains.
fn stamp(
    blocks: Vec<Option<Block>>,
    origin: &SourceOrigin,
    origins: &mut Vec<SourceOrigin>,
) -> Result<Vec<Block>> {
    let mut finished = Vec::with_capacity(blocks.len());
    for block in blocks {
        let mut block = block.ok_or(Malformed("unwritten block"))?;
        let first = origins.len();
        for (offset, inst) in block.insts.iter_mut().enumerate() {
            if let Inst::Intrinsic { origin, .. } = inst {
                *origin =
                    OriginId(u32::try_from(first + offset + 1).map_err(|_| {
                        Malformed("index exceeds the execution IR range")
                    })?);
            }
        }
        // The span of the terminator is the last of the block.
        let spans = block.insts.len() + 1;
        if let Terminator::Trap { origin, .. } = &mut block.term {
            *origin = OriginId(
                u32::try_from(first + spans)
                    .map_err(|_| Malformed("index exceeds the execution IR range"))?,
            );
        }
        origins.extend(std::iter::repeat_n(origin.clone(), spans));
        finished.push(block);
    }
    Ok(finished)
}

/// The function that inserts the pairs of a dict in key order: it takes the
/// comparison of the key type, a function value, and the list of pairs in
/// written order, and returns the entries. Every instruction and terminator
/// has the origin `origin`, which `origins` gains.
pub(super) fn insertion(
    set: &CheckedModuleSet,
    origin: &SourceOrigin,
    origins: &mut Vec<SourceOrigin>,
) -> Result<Function> {
    let mut blocks: Vec<Option<Block>> = vec![None; BLOCKS];
    let mut put = |id: BlockId, insts: Insts, term: Terminator| -> Result<()> {
        *blocks
            .get_mut(id.index())
            .ok_or(Malformed("unknown block"))? = Some(Block {
            insts: insts.0,
            term,
        });
        Ok(())
    };

    let mut start = Insts::default();
    start.push(Inst::Build {
        dst: BUILT,
        kind: ObjectKind::List,
        variant: 0,
        cells: Vec::new(),
    });
    start.row(COUNT, CompilerIntrinsic::ListLength, &[PENDING]);
    start.wide(NEXT, 0);
    put(START, start, Terminator::Jump(OUTER))?;

    let mut outer = Insts::default();
    outer.op(COND, ScalarOp::I64LtS, [NEXT, COUNT]);
    let branch = Terminator::Branch {
        cond: COND,
        then_block: TAKE,
        else_block: DONE,
    };
    put(OUTER, outer, branch)?;

    let mut take = Insts::default();
    take.drop(COND);
    take.item(ENTRY, PENDING, NEXT);
    take.wide(LOW, 0);
    take.row(HIGH, CompilerIntrinsic::ListLength, &[BUILT]);
    put(TAKE, take, Terminator::Jump(SEARCH))?;

    let mut search = Insts::default();
    search.op(COND, ScalarOp::I64LtS, [LOW, HIGH]);
    let branch = Terminator::Branch {
        cond: COND,
        then_block: PROBE,
        else_block: INSERT,
    };
    put(SEARCH, search, branch)?;

    let mut probe = Insts::default();
    probe.drop(COND);
    probe.middle();
    probe.item(FOUND, BUILT, MIDDLE);
    probe.cell(LEFT, ENTRY, 0);
    probe.cell(RIGHT, FOUND, 0);
    probe.drop(FOUND);
    put(PROBE, probe, compare(ANSWERED))?;

    let (insts, switch) = answered(set, [LESS, EQUAL, GREATER], DEFECT)?;
    put(ANSWERED, insts, switch)?;

    let mut less = Insts::default();
    less.lower_half();
    put(LESS, less, Terminator::Jump(SEARCH))?;

    let mut greater = Insts::default();
    greater.upper_half();
    put(GREATER, greater, Terminator::Jump(SEARCH))?;

    // The earlier key stays, with the later value.
    let mut equal = Insts::default();
    equal.drop(CASE);
    equal.item(FOUND, BUILT, MIDDLE);
    equal.cell(LEFT, FOUND, 0);
    equal.cell(RIGHT, ENTRY, 1);
    equal.drop(FOUND);
    equal.push(Inst::Build {
        dst: PAIR,
        kind: ObjectKind::Tuple,
        variant: 0,
        cells: vec![LEFT, RIGHT],
    });
    equal.successor(BOUND, MIDDLE);
    equal.splice(MIDDLE, BOUND, PAIR);
    equal.drop(BOUND);
    equal.drop(PAIR);
    for slot in [MIDDLE, LOW, HIGH, ENTRY] {
        equal.drop(slot);
    }
    put(EQUAL, equal, Terminator::Jump(ADVANCE))?;

    let mut insert = Insts::default();
    insert.drop(COND);
    insert.splice(LOW, LOW, ENTRY);
    for slot in [LOW, HIGH, ENTRY] {
        insert.drop(slot);
    }
    put(INSERT, insert, Terminator::Jump(ADVANCE))?;

    let mut advance = Insts::default();
    advance.successor(BOUND, NEXT);
    advance.drop(NEXT);
    advance.push(Inst::Move {
        dst: NEXT,
        src: BOUND,
    });
    put(ADVANCE, advance, Terminator::Jump(OUTER))?;

    let mut done = Insts::default();
    for slot in [COND, NEXT, COUNT] {
        done.drop(slot);
    }
    put(DONE, done, Terminator::Return { value: BUILT })?;

    let (insts, trap) = defect();
    put(DEFECT, insts, trap)?;

    Ok(Function::new(
        "insert the pairs of a dict in key order",
        2,
        false,
        SLOTS,
        stamp(blocks, origin, origins)?,
    ))
}

/// The function that looks a key up in a dict: it takes the comparison of the
/// key type, a function value, the entries in key order, and the key, and
/// returns the `Option` of the lookup. Every instruction and terminator has
/// the origin `origin`, which `origins` gains.
pub(super) fn find(
    set: &CheckedModuleSet,
    origin: &SourceOrigin,
    origins: &mut Vec<SourceOrigin>,
) -> Result<Function> {
    const SEARCH: BlockId = BlockId(1);
    const PROBE: BlockId = BlockId(2);
    const ANSWERED: BlockId = BlockId(3);
    const LESS: BlockId = BlockId(4);
    const GREATER: BlockId = BlockId(5);
    const EQUAL: BlockId = BlockId(6);
    const ABSENT: BlockId = BlockId(7);
    const DEFECT: BlockId = BlockId(8);
    let [some, none] = layout::option_cases(set).ok_or(Malformed("no Option"))?;
    let option = |variant, cells| Inst::Build {
        dst: ANSWER,
        kind: ObjectKind::Enum,
        variant,
        cells,
    };

    let mut start = Insts::default();
    start.wide(LOW, 0);
    start.row(HIGH, CompilerIntrinsic::ListLength, &[ENTRIES]);

    let mut search = Insts::default();
    search.op(COND, ScalarOp::I64LtS, [LOW, HIGH]);
    let branch = Terminator::Branch {
        cond: COND,
        then_block: PROBE,
        else_block: ABSENT,
    };

    let mut probe = Insts::default();
    probe.drop(COND);
    probe.middle();
    probe.item(FOUND, ENTRIES, MIDDLE);
    probe.push(Inst::Copy {
        dst: LEFT,
        src: KEY,
    });
    probe.cell(RIGHT, FOUND, 0);
    probe.drop(FOUND);

    let decided = answered(set, [LESS, EQUAL, GREATER], DEFECT)?;

    let mut less = Insts::default();
    less.lower_half();

    let mut greater = Insts::default();
    greater.upper_half();

    let mut equal = Insts::default();
    equal.item(FOUND, ENTRIES, MIDDLE);
    equal.cell(VALUE, FOUND, 1);
    equal.push(option(some, vec![VALUE]));

    let mut absent = Insts::default();
    absent.push(option(none, Vec::new()));

    // In the order of the block numbers above.
    let blocks = [
        (start, Terminator::Jump(SEARCH)),
        (search, branch),
        (probe, compare(ANSWERED)),
        decided,
        (less, Terminator::Jump(SEARCH)),
        (greater, Terminator::Jump(SEARCH)),
        (equal, Terminator::Return { value: ANSWER }),
        (absent, Terminator::Return { value: ANSWER }),
        defect(),
    ]
    .into_iter()
    .map(|(insts, term)| {
        Some(Block {
            insts: insts.0,
            term,
        })
    })
    .collect();
    Ok(Function::new(
        "look a key up in a dict",
        3,
        false,
        SLOTS,
        stamp(blocks, origin, origins)?,
    ))
}

/// Strict left fold. The callback borrows its callable and takes ownership
/// of the accumulator and item. Only its return advances the position.
/// The list and callback stay in the frame across suspension and unwind.
pub(super) fn fold(
    origin: &SourceOrigin,
    origins: &mut Vec<SourceOrigin>,
) -> Result<Function> {
    const LIST: Slot = Slot(0);
    const ACC: Slot = Slot(1);
    const STEP: Slot = Slot(2);
    const HEAD: BlockId = BlockId(1);
    const CALL: BlockId = BlockId(2);
    const RESUME: BlockId = BlockId(3);
    const FINISH: BlockId = BlockId(4);
    let mut start = Insts::default();
    start.row(COUNT, CompilerIntrinsic::ListLength, &[LIST]);
    start.wide(NEXT, 0);
    let mut head = Insts::default();
    head.op(COND, ScalarOp::I64LtS, [NEXT, COUNT]);
    let mut call = Insts::default();
    call.drop(COND);
    call.item(ENTRY, LIST, NEXT);
    let mut resume = Insts::default();
    resume.successor(BOUND, NEXT);
    resume.drop(NEXT);
    resume.push(Inst::Move {
        dst: NEXT,
        src: BOUND,
    });
    let mut finish = Insts::default();
    for slot in [COND, NEXT, COUNT, LIST, STEP] {
        finish.drop(slot);
    }
    let blocks = [
        (start, Terminator::Jump(HEAD)),
        (
            head,
            Terminator::Branch {
                cond: COND,
                then_block: CALL,
                else_block: FINISH,
            },
        ),
        (
            call,
            Terminator::Call {
                callee: Callee::Indirect(STEP, vibra_exec::OriginId::NONE),
                args: vec![ACC, ENTRY],
                dst: ACC,
                resume: RESUME,
            },
        ),
        (resume, Terminator::Jump(HEAD)),
        (finish, Terminator::Return { value: ACC }),
    ]
    .into_iter()
    .map(|(insts, term)| {
        Some(Block {
            insts: insts.0,
            term,
        })
    })
    .collect();
    Ok(Function::new(
        "list.fold",
        3,
        false,
        SLOTS,
        stamp(blocks, origin, origins)?,
    ))
}
