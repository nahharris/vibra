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
//! last is compared in tail position. An atom compares its text by
//! `str.equal`; no row of the execution IR orders two texts, so an atom has
//! no `Ordered` row.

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

    /// Whether the shape is an atom, whose text no row of the execution IR
    /// orders.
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
        let Comparison::Equal = comparison else {
            return Err(Malformed("an atom has no Ordered row"));
        };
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
                    callee: Callee::Indirect(callee),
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
                callee: Callee::Indirect(callee),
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
