//! The structural implementations of `Equatable` and `Ordered`
//! (`docs/spec/02-type-system.md`, "Dict keys, equality, and order").
//!
//! `Atom`, every atom singleton type, and an anonymous tuple or record conform
//! to the two interfaces with no declaration. The selection table gives each
//! such shape a row of its own, as a declared implementation has one: an atom
//! and an atom singleton a closed key, a tuple of `n` components the key
//! `{B0 .. Bn-1}` and a record the record of its field names over one binder
//! each. The entry of a row's `equal` or `compare` is written here; every
//! other member, a default of `Ordered`, is entered as a declared row's
//! inherited default is.
//!
//! A component of a tuple or a record is compared by the member a selection
//! gives for the descriptor of its binder, in storage order, which is the
//! order of the key: the first component that is not equal decides, and the
//! last is compared in tail position.
//!
//! An atom is its one canonical text (01, "Atoms"). Its `equal` is
//! `str.equal` of the two texts. Its `compare` is the canonical order of
//! atoms, lexicographic by the UTF-8 bytes of the spelling: `str.toChars`
//! reads both texts as their scalars, and a loop compares them from the
//! front, each step a `U32` comparison of the first scalars and a
//! `list.slice` of the rest. UTF-8 keeps the order of scalar values (a
//! smaller scalar has a smaller first byte, or the same first byte and a
//! smaller continuation), so the order of the scalars is the order of the
//! bytes. A text that is a prefix of the other is `less`.

use vibra_exec::{
    Block, BlockId, Callee, FUNCTION_CAPTURES, Function, Inst, ObjectKind, OriginId,
    Part, ScalarClass, Slot, Terminator,
};
use vibra_ir::external::CompilerIntrinsic;
use vibra_ir::{NamedTypes, SourceOrigin, Trap, Type};

use super::LowerError::{self, Malformed};

type Result<T> = std::result::Result<T, LowerError>;

fn index(value: usize) -> Result<u32> {
    u32::try_from(value).map_err(|_| Malformed("index exceeds the execution IR range"))
}

/// A type that conforms to `Equatable` and `Ordered` structurally, as the key
/// of its row.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Shape {
    /// `Atom`.
    Atom,
    /// The atom singleton type of this text.
    Singleton(String),
    /// A tuple of this many components.
    Tuple(usize),
    /// A record of these field names, in canonical order.
    Record(Vec<String>),
}

impl Shape {
    /// The number of binders the key is open in: one for each component.
    pub(super) fn binders(&self) -> usize {
        match self {
            Self::Atom | Self::Singleton(_) => 0,
            Self::Tuple(count) => *count,
            Self::Record(names) => names.len(),
        }
    }

    /// The key: the shape over one binder for each component, in order.
    pub(super) fn receiver(&self) -> Result<Type> {
        Ok(match self {
            Self::Atom => Type::Atom,
            Self::Singleton(text) => Type::AtomSingleton(text.clone()),
            Self::Tuple(count) => Type::Tuple((0..*count).map(Type::Binder).collect()),
            Self::Record(names) => {
                Type::Record(
                    NamedTypes::new(names.iter().enumerate().map(
                        |(position, name)| (name.clone(), Type::Binder(position)),
                    ))
                    .map_err(|_| Malformed("a record shape with a repeated field"))?,
                )
            }
        })
    }

    /// Whether the shape is an atom, which has no component.
    pub(super) const fn is_atom(&self) -> bool {
        matches!(self, Self::Atom | Self::Singleton(_))
    }

    fn describe(&self) -> String {
        match self {
            Self::Atom => "Atom".to_owned(),
            Self::Singleton(text) => format!("@{text}"),
            Self::Tuple(count) => format!("a tuple of {count}"),
            Self::Record(names) => format!("{{{}}}", names.join(" ")),
        }
    }
}

/// Which of the two members an entry compares by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Comparison {
    /// `Equatable.equal`, answering a `Bool`.
    Equal,
    /// `Ordered.compare`, answering an `Ordering`; the cases `less`,
    /// `equal` and `greater` have these variant indices.
    Order([u32; 3]),
}

/// The slots of an entry: the two operands, the environment, the binders,
/// then the temporaries.
const LEFT: Slot = Slot(0);
const RIGHT: Slot = Slot(1);
const ENV: Slot = Slot(2);
const FIRST_BINDER: u32 = 3;

/// The entry of the `equal` or `compare` of the row of `shape`: a function of
/// the two operands with the descriptors of the row's binders in its
/// environment. A component is compared by the member numbered `member` of
/// the interface numbered `interface`, selected for its binder. Every
/// instruction and terminator has the origin `origin`, which `origins` gains.
pub(super) fn entry(
    shape: &Shape,
    comparison: Comparison,
    (interface, member): (u32, u32),
    origin: &SourceOrigin,
    origins: &mut Vec<SourceOrigin>,
) -> Result<Function> {
    let binders = index(shape.binders())?;
    let component = FIRST_BINDER + binders;
    let (left, right, callee, answer, case) = (
        Slot(component),
        Slot(component + 1),
        Slot(component + 2),
        Slot(component + 3),
        Slot(component + 4),
    );
    let slots = component + 5;
    let mut blocks: Vec<Block> = Vec::new();
    if shape.is_atom() {
        if let Comparison::Order(cases) = comparison {
            let (blocks, slots) = atom_order(cases);
            return finish(shape, comparison, slots, blocks, origin, origins);
        }
        blocks.push(Block {
            insts: vec![Inst::Intrinsic {
                dst: answer,
                intrinsic: CompilerIntrinsic::StrEqual,
                args: vec![LEFT, RIGHT],
                origin: OriginId::NONE,
            }],
            term: Terminator::Return { value: answer },
        });
        return finish(shape, comparison, slots, blocks, origin, origins);
    }
    let count = shape.binders();
    if count == 0 {
        let inst = match comparison {
            Comparison::Equal => Inst::Scalar {
                dst: answer,
                class: ScalarClass::I32,
                bits: 1,
            },
            Comparison::Order([_, equal, _]) => Inst::Build {
                dst: answer,
                kind: ObjectKind::Enum,
                variant: equal,
                cells: Vec::new(),
            },
        };
        blocks.push(Block {
            insts: vec![inst],
            term: Terminator::Return { value: answer },
        });
        return finish(shape, comparison, slots, blocks, origin, origins);
    }
    // Each component but the last has four blocks: the call, its answer, the
    // way on to the next component and the return of a deciding answer. The
    // last is a tail call. The defect block of an `Ordering` of no case
    // comes last.
    let call_block = |position: usize| BlockId(index(position * 4).unwrap_or(u32::MAX));
    let defect = BlockId(index((count - 1) * 4 + 1)?);
    for position in 0..count {
        let mut insts = Vec::new();
        if position == 0 {
            for binder in 0..binders {
                insts.push(Inst::Cell {
                    dst: Slot(FIRST_BINDER + binder),
                    object: ENV,
                    index: FUNCTION_CAPTURES + binder,
                });
            }
        }
        let cell = index(position)?;
        insts.push(Inst::Cell {
            dst: left,
            object: LEFT,
            index: cell,
        });
        insts.push(Inst::Cell {
            dst: right,
            object: RIGHT,
            index: cell,
        });
        insts.push(Inst::Select {
            dst: callee,
            interface,
            part: Part::Member(member),
            receiver: Slot(FIRST_BINDER + cell),
            arguments: Vec::new(),
        });
        let last = position + 1 == count;
        if last {
            blocks.push(Block {
                insts,
                term: Terminator::TailCall {
                    callee: Callee::Indirect(callee, vibra_exec::OriginId::NONE),
                    args: vec![left, right],
                },
            });
            continue;
        }
        let answered = BlockId(index(position * 4 + 1)?);
        let onward = BlockId(index(position * 4 + 2)?);
        let decided = BlockId(index(position * 4 + 3)?);
        blocks.push(Block {
            insts,
            term: Terminator::Call {
                callee: Callee::Indirect(callee, vibra_exec::OriginId::NONE),
                args: vec![left, right],
                dst: answer,
                resume: answered,
            },
        });
        match comparison {
            Comparison::Equal => {
                blocks.push(Block {
                    insts: vec![Inst::Drop { slot: callee }],
                    term: Terminator::Branch {
                        cond: answer,
                        then_block: onward,
                        else_block: decided,
                    },
                });
                blocks.push(Block {
                    insts: vec![Inst::Drop { slot: answer }],
                    term: Terminator::Jump(call_block(position + 1)),
                });
                blocks.push(Block {
                    insts: Vec::new(),
                    term: Terminator::Return { value: answer },
                });
            }
            Comparison::Order(cases) => {
                let mut targets = vec![defect; 3];
                for (case, block) in cases.into_iter().zip([decided, onward, decided]) {
                    *targets
                        .get_mut(
                            usize::try_from(case).map_err(|_| Malformed("Ordering"))?,
                        )
                        .ok_or(Malformed("an Ordering of more than three cases"))? =
                        block;
                }
                blocks.push(Block {
                    insts: vec![
                        Inst::Drop { slot: callee },
                        Inst::Variant {
                            dst: case,
                            object: answer,
                        },
                    ],
                    term: Terminator::Switch {
                        value: case,
                        targets,
                        default: defect,
                    },
                });
                blocks.push(Block {
                    insts: vec![Inst::Drop { slot: case }, Inst::Drop { slot: answer }],
                    term: Terminator::Jump(call_block(position + 1)),
                });
                blocks.push(Block {
                    insts: vec![Inst::Drop { slot: case }],
                    term: Terminator::Return { value: answer },
                });
            }
        }
    }
    if let Comparison::Order(_) = comparison
        && count > 1
    {
        // The comparison of a verified program answers an `Ordering`.
        blocks.push(Block {
            insts: vec![Inst::Drop { slot: case }],
            term: Terminator::Trap {
                trap: Trap::InvalidCheckedProgram,
                origin: OriginId::NONE,
            },
        });
    }
    finish(shape, comparison, slots, blocks, origin, origins)
}

/// The function of `blocks`, whose origins and the ids an intrinsic and a
/// trap name are those of `origin`.
fn finish(
    shape: &Shape,
    comparison: Comparison,
    slots: u32,
    mut blocks: Vec<Block>,
    origin: &SourceOrigin,
    origins: &mut Vec<SourceOrigin>,
) -> Result<Function> {
    for block in &mut blocks {
        let first = origins.len();
        for (offset, inst) in block.insts.iter_mut().enumerate() {
            if let Inst::Intrinsic { origin, .. } = inst {
                *origin = OriginId(index(first + offset + 1)?);
            }
        }
        let spans = block.insts.len() + 1;
        if let Terminator::Trap { origin, .. } = &mut block.term {
            *origin = OriginId(index(first + spans)?);
        }
        origins.extend(std::iter::repeat_n(origin.clone(), spans));
    }
    let member = match comparison {
        Comparison::Equal => "equal",
        Comparison::Order(_) => "compare",
    };
    Ok(Function::new(
        format!("the structural {member} of {}", shape.describe()),
        2,
        true,
        slots,
        blocks,
    ))
}

/// The blocks of the `compare` of two atoms, `LEFT` and `RIGHT`, and the
/// number of slots they use: the order of their scalars, lexicographic, as
/// the module documentation says. `cases` are the variant indices of
/// `less`, `equal` and `greater`.
///
/// Block 1 is the head of the loop: the scalars of each text not yet
/// compared are full in two slots, and nothing else is. Each way out drops
/// what it holds before it builds its answer.
fn atom_order([less, equal, greater]: [u32; 3]) -> (Vec<Block>, u32) {
    use vibra_exec::{IntOp, ScalarOp};
    use vibra_ir::external::IntegerType;
    let first = FIRST_BINDER;
    let (a, b, la, lb, zero, test, x, y, one, sa, sb, na, nb, answer) = (
        Slot(first),
        Slot(first + 1),
        Slot(first + 2),
        Slot(first + 3),
        Slot(first + 4),
        Slot(first + 5),
        Slot(first + 6),
        Slot(first + 7),
        Slot(first + 8),
        Slot(first + 9),
        Slot(first + 10),
        Slot(first + 11),
        Slot(first + 12),
        Slot(first + 13),
    );
    let row =
        |dst: Slot, intrinsic: CompilerIntrinsic, args: Vec<Slot>| Inst::Intrinsic {
            dst,
            intrinsic,
            args,
            origin: OriginId::NONE,
        };
    let op = |dst: Slot, op: ScalarOp, args: [Slot; 2]| Inst::Op {
        dst,
        op,
        args: args.to_vec(),
    };
    let drop = |slot: Slot| Inst::Drop { slot };
    let before = IntOp::Less;
    // A way out: drops `held` and answers the case `variant`.
    let answer_with = |variant: u32, held: &[Slot]| Block {
        insts: held
            .iter()
            .copied()
            .map(drop)
            .chain([Inst::Build {
                dst: answer,
                kind: ObjectKind::Enum,
                variant,
                cells: Vec::new(),
            }])
            .collect(),
        term: Terminator::Return { value: answer },
    };
    let lengths = [test, la, lb, zero, a, b];
    let scalars = [test, x, y, la, lb, zero, a, b];
    let blocks = vec![
        // 0: the scalars of both texts.
        Block {
            insts: vec![
                row(a, CompilerIntrinsic::StrToChars, vec![LEFT]),
                row(b, CompilerIntrinsic::StrToChars, vec![RIGHT]),
            ],
            term: Terminator::Jump(BlockId(1)),
        },
        // 1: the head: is the left text used up?
        Block {
            insts: vec![
                row(la, CompilerIntrinsic::ListLength, vec![a]),
                row(lb, CompilerIntrinsic::ListLength, vec![b]),
                Inst::Scalar {
                    dst: zero,
                    class: ScalarClass::I64,
                    bits: 0,
                },
                op(test, ScalarOp::I64Eq, [la, zero]),
            ],
            term: Terminator::Branch {
                cond: test,
                then_block: BlockId(2),
                else_block: BlockId(3),
            },
        },
        // 2: the left text is used up: `equal` if the right one is too,
        // else `less`.
        Block {
            insts: vec![drop(test), op(test, ScalarOp::I64Eq, [lb, zero])],
            term: Terminator::Branch {
                cond: test,
                then_block: BlockId(7),
                else_block: BlockId(8),
            },
        },
        // 3: only the right text is used up: `greater`.
        Block {
            insts: vec![drop(test), op(test, ScalarOp::I64Eq, [lb, zero])],
            term: Terminator::Branch {
                cond: test,
                then_block: BlockId(9),
                else_block: BlockId(4),
            },
        },
        // 4: the first scalars: a smaller left one is `less`.
        Block {
            insts: vec![
                drop(test),
                Inst::Cell {
                    dst: x,
                    object: a,
                    index: 0,
                },
                Inst::Cell {
                    dst: y,
                    object: b,
                    index: 0,
                },
                op(test, ScalarOp::Int(before, IntegerType::U32), [x, y]),
            ],
            term: Terminator::Branch {
                cond: test,
                then_block: BlockId(10),
                else_block: BlockId(5),
            },
        },
        // 5: a smaller right one is `greater`.
        Block {
            insts: vec![
                drop(test),
                op(test, ScalarOp::Int(before, IntegerType::U32), [y, x]),
            ],
            term: Terminator::Branch {
                cond: test,
                then_block: BlockId(11),
                else_block: BlockId(6),
            },
        },
        // 6: equal scalars: on with the rest of each text.
        Block {
            insts: vec![
                drop(test),
                drop(x),
                drop(y),
                Inst::Scalar {
                    dst: one,
                    class: ScalarClass::I64,
                    bits: 1,
                },
                row(sa, CompilerIntrinsic::ListSlice, vec![a, one, la]),
                row(sb, CompilerIntrinsic::ListSlice, vec![b, one, lb]),
                Inst::Cell {
                    dst: na,
                    object: sa,
                    index: 0,
                },
                Inst::Cell {
                    dst: nb,
                    object: sb,
                    index: 0,
                },
                drop(sa),
                drop(sb),
                drop(a),
                drop(b),
                drop(one),
                drop(la),
                drop(lb),
                drop(zero),
                Inst::Move { dst: a, src: na },
                Inst::Move { dst: b, src: nb },
            ],
            term: Terminator::Jump(BlockId(1)),
        },
        // 7 to 11: the answers.
        answer_with(equal, &lengths),
        answer_with(less, &lengths),
        answer_with(greater, &lengths),
        answer_with(less, &scalars),
        answer_with(greater, &scalars),
    ];
    (blocks, first + 14)
}
