//! The execution IR: checked Vibra IR lowered to explicit blocks, frame slots,
//! transfers, and resume points, verified before anything executes it.
//!
//! `docs/roadmap/nexus/design.md`, "Execution IR", is the design this crate
//! implements, and `docs/roadmap/nexus/decisions.md` records why it has this
//! shape. In short:
//!
//! - a [`Program`] is a flat list of [`Function`]s; a function is a list of
//!   [`Block`]s over the **slots** of one runtime frame;
//! - every value that lives across a block lives in a slot, so a function can
//!   stop at the end of any block and continue later from the frame alone;
//! - a block ends in exactly one [`Terminator`]. The terminators that hand
//!   control to the runtime ([`Terminator::Call`], [`Terminator::TailCall`],
//!   [`Terminator::Host`], [`Terminator::Global`], and [`Terminator::Return`]) are the
//!   **checkpoints**: the only places where execution may yield, and the only
//!   places a frame is pushed, replaced, or popped;
//! - [`verify`] proves the structural and ownership rules below, so neither
//!   the reference stepper nor a code generator has to defend against a
//!   malformed program; and
//! - [`InstKind`] names every kind of instruction and terminator, and every
//!   property of a program an executor must support, so an executor can say
//!   which kinds it supports and reject a program that holds any other before
//!   it runs or emits anything.
//!
//! # Ownership of slots
//!
//! A slot is *empty* or *full*. An instruction that writes a slot requires it
//! to be empty; an instruction that reads one requires it to be full. Operands
//! are **consumed** (moved out, leaving the slot empty) by [`Inst::Move`],
//! [`Inst::Build`], [`Inst::Function`], [`Inst::Plan`], [`Terminator::Call`],
//! [`Terminator::TailCall`], and [`Terminator::Return`], and **borrowed** by
//! everything else. A callee slot is always borrowed, including a plan at
//! either kind of call. [`Inst::Drop`] accepts a slot in any state and leaves it
//! empty, which is how a lowering reconciles the two arms of a branch. A frame
//! that ends, by a return or a tail transfer, releases whatever it still owns.
//!
//! # Growing the IR
//!
//! [`Inst`], [`Terminator`], [`Callee`], [`ObjectKind`], and [`InstKind`] are
//! `#[non_exhaustive]`, and a [`Program`] and a [`Function`] are built through
//! their constructors, so a variant or a field added here breaks no other
//! crate's build. A crate that matches on one of the enums has an arm for
//! what it does not name, and reaches that arm for no program it accepted:
//! it compares [`Program::kinds`] with its own list of kinds first.
//!
//! This crate knows no value layout, no runtime, and no target. It depends on
//! `vibra-ir` for source origins, the traps, the closed registries, and the
//! checked types and entity references a [`Program`]'s type table describes.

mod kinds;
mod text;
mod types;
mod verify;

use std::collections::BTreeSet;

use vibra_ir::external::host::HostOp;
use vibra_ir::external::{
    CompilerIntrinsic, FloatOp, FloatType, IntegerOp, IntegerType,
};
use vibra_ir::{SourceOrigin, Trap};

pub use kinds::{InstKind, RULES};
pub use types::{
    MAX_RESOLVED_NODES, MAX_TYPE_DEPTH, MAX_TYPE_PARAMS, ResolveError, TypeForm,
    TypeHead, TypeInterner, TypeNode, TypeRef, resolve_type,
};
pub use verify::{
    ExpectedClass, ValueClass, Verified, VerifyError, VerifyErrorKind, verified, verify,
};

/// The rows of [`INTRINSIC_ROWS`]: the two of the slice, the three assertion
/// rows, the integer rows listed by type, the four list rows, the integer
/// conversions, `str.equal`, the float rows listed by type, six byte rows,
/// `dict.entries`, the two character rows, `toStr` and `parse` of each number
/// type, the three grant narrowings, the seven text rows other than
/// `str.equal`, then `list.next` and `dict.next`.
macro_rules! integer_rows {
    ($($integer:ident: $($op:ident)*;)* | $($source:ident => $($target:ident)*;)* | $($float:ident: $($float_op:ident)*;)*) => {
        &[
            CompilerIntrinsic::FsValidNames,
            CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::Equal),
            CompilerIntrinsic::AssertTrue,
            CompilerIntrinsic::AssertFalse,
            CompilerIntrinsic::AssertEqual,
            $($(CompilerIntrinsic::Integer(IntegerType::$integer, IntegerOp::$op),)*)*
            CompilerIntrinsic::ListLength,
            CompilerIntrinsic::ListAppend,
            CompilerIntrinsic::ListConcat,
            CompilerIntrinsic::ListSlice,
            $($(CompilerIntrinsic::Convert(IntegerType::$source, IntegerType::$target),)*)*
            CompilerIntrinsic::StrEqual,
            $($(CompilerIntrinsic::Float(FloatType::$float, FloatOp::$float_op),)*)*
            CompilerIntrinsic::BytesConcat,
            CompilerIntrinsic::BytesEqual,
            CompilerIntrinsic::BytesFromList,
            CompilerIntrinsic::BytesLength,
            CompilerIntrinsic::BytesSlice,
            CompilerIntrinsic::BytesToList,
            CompilerIntrinsic::DictEntries,
            CompilerIntrinsic::CharToU32,
            CompilerIntrinsic::CharFromU32,
            CompilerIntrinsic::Integer(IntegerType::I8, IntegerOp::ToStr),
            CompilerIntrinsic::Integer(IntegerType::I8, IntegerOp::Parse),
            CompilerIntrinsic::Integer(IntegerType::I16, IntegerOp::ToStr),
            CompilerIntrinsic::Integer(IntegerType::I16, IntegerOp::Parse),
            CompilerIntrinsic::Integer(IntegerType::I32, IntegerOp::ToStr),
            CompilerIntrinsic::Integer(IntegerType::I32, IntegerOp::Parse),
            CompilerIntrinsic::Integer(IntegerType::I64, IntegerOp::ToStr),
            CompilerIntrinsic::Integer(IntegerType::I64, IntegerOp::Parse),
            CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::ToStr),
            CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::Parse),
            CompilerIntrinsic::Integer(IntegerType::U16, IntegerOp::ToStr),
            CompilerIntrinsic::Integer(IntegerType::U16, IntegerOp::Parse),
            CompilerIntrinsic::Integer(IntegerType::U32, IntegerOp::ToStr),
            CompilerIntrinsic::Integer(IntegerType::U32, IntegerOp::Parse),
            CompilerIntrinsic::Integer(IntegerType::U64, IntegerOp::ToStr),
            CompilerIntrinsic::Integer(IntegerType::U64, IntegerOp::Parse),
            CompilerIntrinsic::Float(FloatType::F32, FloatOp::ToStr),
            CompilerIntrinsic::Float(FloatType::F32, FloatOp::Parse),
            CompilerIntrinsic::Float(FloatType::F64, FloatOp::ToStr),
            CompilerIntrinsic::Float(FloatType::F64, FloatOp::Parse),
            CompilerIntrinsic::GrantLimit,
            CompilerIntrinsic::GrantRestrict,
            CompilerIntrinsic::GrantSub,
            CompilerIntrinsic::StrConcat,
            CompilerIntrinsic::StrLength,
            CompilerIntrinsic::StrSlice,
            CompilerIntrinsic::StrToChars,
            CompilerIntrinsic::StrFromChars,
            CompilerIntrinsic::StrToUtf8,
            CompilerIntrinsic::StrFromUtf8,
            CompilerIntrinsic::ListNext,
            CompilerIntrinsic::DictNext,
        ]
    };
}

/// The rows of the `@compiler` registry whose [`Inst::Intrinsic`] has a rule:
/// [`verify`] checks the operand count and the cell class of each operand of
/// one of these rows, and knows the class of its result.
///
/// An instruction that names any other row of the registry is checked for the
/// row's existence, its origin, and the occupancy of its slots only: nothing
/// is known of its operand count or of a cell class. An executor that has no
/// implementation of a row rejects a program that holds it before running
/// any of it.
///
/// The list keeps the position of every row it held before: a row is added at
/// its end, so the number generated code passes for a row never changes.
/// After `fs.validNames`, `u8.equal` and the three assertion rows come the plain
/// integer rows of `docs/spec/06-runtime.md`, "Integer operations", for each
/// type of [`IntegerType::ALL`] in order: `add`, `sub`, `mul`, `neg` for a signed
/// type, `shiftLeft`, `shiftRight`, `equal` (but for `U8`, listed already) and
/// `compare`, followed by the checked integer rows in ABI order. Then
/// `list.length`, `list.append`, `list.concat` and `list.slice` of
/// `docs/spec/02-type-system.md`, "Dict keys, equality, and order", then the
/// distinct integer conversions of 02 "Conversion", then `add`, `sub`, `mul`,
/// `div`, `neg`, `equal` and `compareTotal` of 06 "Floating-point operations"
/// for `F32` and then `F64`, the six `bytes` rows, and `dict.entries` of 06
/// "Character, sequence and dictionary operations". Then come `char.toU32` and
/// `char.fromU32` of the same section, and `toStr` then `parse` of every
/// integer type of [`IntegerType::ALL`] and of `F32` and `F64`, the bodies of
/// `From(T)` on `Str` and `TryFrom(Str)` on `T`. The three grant narrowings
/// follow, then `str.concat`, `str.length`, `str.slice`, `str.toChars`,
/// `str.fromChars`, `str.toUtf8` and `str.fromUtf8` of the same section, and
/// last `list.next` and `dict.next`, the bodies of `Iter.next` on `List` and `Dict`.
pub const INTRINSIC_ROWS: &[CompilerIntrinsic] = integer_rows! {
    I8: Add Sub Mul Neg ShiftLeft ShiftRight Equal Compare;
    I16: Add Sub Mul Neg ShiftLeft ShiftRight Equal Compare;
    I32: Add Sub Mul Neg ShiftLeft ShiftRight Equal Compare;
    I64: Add Sub Mul Neg ShiftLeft ShiftRight Equal Compare;
    U8: Add Sub Mul ShiftLeft ShiftRight Compare;
    U16: Add Sub Mul ShiftLeft ShiftRight Equal Compare;
    U32: Add Sub Mul ShiftLeft ShiftRight Equal Compare;
    U64: Add Sub Mul ShiftLeft ShiftRight Equal Compare;
    I8: AddChecked SubChecked MulChecked DivChecked RemChecked NegChecked ShiftLeftChecked ShiftRightChecked;
    I16: AddChecked SubChecked MulChecked DivChecked RemChecked NegChecked ShiftLeftChecked ShiftRightChecked;
    I32: AddChecked SubChecked MulChecked DivChecked RemChecked NegChecked ShiftLeftChecked ShiftRightChecked;
    I64: AddChecked SubChecked MulChecked DivChecked RemChecked NegChecked ShiftLeftChecked ShiftRightChecked;
    U8: AddChecked SubChecked MulChecked DivChecked RemChecked ShiftLeftChecked ShiftRightChecked;
    U16: AddChecked SubChecked MulChecked DivChecked RemChecked ShiftLeftChecked ShiftRightChecked;
    U32: AddChecked SubChecked MulChecked DivChecked RemChecked ShiftLeftChecked ShiftRightChecked;
    U64: AddChecked SubChecked MulChecked DivChecked RemChecked ShiftLeftChecked ShiftRightChecked;
    |
    I8 => I16 I32 I64 U8 U16 U32 U64;
    I16 => I8 I32 I64 U8 U16 U32 U64;
    I32 => I8 I16 I64 U8 U16 U32 U64;
    I64 => I8 I16 I32 U8 U16 U32 U64;
    U8 => I8 I16 I32 I64 U16 U32 U64;
    U16 => I8 I16 I32 I64 U8 U32 U64;
    U32 => I8 I16 I32 I64 U8 U16 U64;
    U64 => I8 I16 I32 I64 U8 U16 U32;
    |
    F32: Add Sub Mul Div Neg Equal CompareTotal;
    F64: Add Sub Mul Div Neg Equal CompareTotal;
};

/// What [`verify`] requires of an [`Inst::Intrinsic`] over one row of
/// [`INTRINSIC_ROWS`], and what it knows of the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntrinsicRule {
    /// The cell class of each operand, in the registry's parameter order. Its
    /// length is the operand count.
    pub operands: &'static [ExpectedClass],
    /// The class of the cell the row writes: a scalar class, or
    /// [`ExpectedClass::Object`] for a reference to an object that is no plan.
    pub result: ExpectedClass,
}

/// The rule of `row`, and `None` for a row outside [`INTRINSIC_ROWS`].
///
/// A `Bool` is an `I32` cell holding `0` or `1`, a `Void` the `I32` zero, and a
/// `List` a reference. An integer type of at most 32 bits is an `I32` cell and a
/// 64-bit one an `I64` cell; the amount of a shift is a `U32`, so an `I32` cell. An
/// `Ordering` is a reference to the object of its case, which has no cell. An
/// `F32` is an `F32` cell and an `F64` an `F64` cell, each holding the IEEE
/// bits of the value.
///
/// The three assertion rows end the running test when they do not hold, and
/// answer `Void` when they do. `assert.equal` compares two values of one
/// checked type, which may be of any class but a plan.
///
/// A list row takes its lists as objects, which are no plans, and answers
/// one: a `List`, or the `Option` of `list.slice`. Its bounds and the length
/// of `list.length` are `U64`, so `I64` cells. The item `list.append` adds is
/// any element a list may hold ([`ExpectedClass::Element`]), a plan included.
///
/// `str.equal` takes two text objects, two `Str` or two atoms, and answers a
/// `Bool`.
///
/// `dict.entries` takes a `Dict` as an object and answers its entries, a
/// `List`: a `Dict(K V)` is held as the `List({K V})` of its entries in key
/// order, the representation its wrapper declaration gives it.
///
/// A `Char` is an `I32` cell holding its Unicode scalar value. `char.toU32`
/// answers that value, and `char.fromU32` an `Option(Char)`, an object. A
/// `toStr` row takes a number and answers a `Str`, and a `parse` row takes a
/// `Str` and answers a `Result`: both are objects.
///
/// The other text rows take a `Str`, an object, and answer an object but
/// `str.length`, whose count of scalars is a `U64`: `str.slice` takes two
/// `U64` bounds and answers an `Option(Str)`, `str.toChars` a
/// `List(Char)`, `str.fromChars` takes one and answers a `Str`,
/// `str.toUtf8` answers a `Bytes`, and `str.fromUtf8` takes one and
/// answers a `Result(Str ConversionError)`.
///
/// `list.next` and `dict.next` take a `List` or a `Dict` and answer an
/// `Option({Item Self})`, an object.
#[must_use]
pub const fn intrinsic_rule(row: CompilerIntrinsic) -> Option<IntrinsicRule> {
    const W32: ExpectedClass = ExpectedClass::Scalar(ScalarClass::I32);
    const W64: ExpectedClass = ExpectedClass::Scalar(ScalarClass::I64);
    const BOOL: ExpectedClass = W32;
    const VOID: ExpectedClass = W32;
    const LIST: ExpectedClass = ExpectedClass::Object;
    const X32: ExpectedClass = ExpectedClass::Scalar(ScalarClass::F32);
    const X64: ExpectedClass = ExpectedClass::Scalar(ScalarClass::F64);
    const TEXT: ExpectedClass = ExpectedClass::Object;
    match row {
        CompilerIntrinsic::CharToU32 => Some(IntrinsicRule {
            operands: &[W32],
            result: W32,
        }),
        CompilerIntrinsic::CharFromU32 => Some(IntrinsicRule {
            operands: &[W32],
            result: ExpectedClass::Object,
        }),
        CompilerIntrinsic::Float(float, op) => {
            let (value, pair, one): (_, &[ExpectedClass], &[ExpectedClass]) =
                match float {
                    FloatType::F32 => (X32, &[X32, X32], &[X32]),
                    FloatType::F64 => (X64, &[X64, X64], &[X64]),
                };
            let (operands, result): (&[ExpectedClass], _) = match op {
                FloatOp::Add | FloatOp::Sub | FloatOp::Mul | FloatOp::Div => {
                    (pair, value)
                }
                FloatOp::Neg => (one, value),
                FloatOp::Equal => (pair, BOOL),
                FloatOp::CompareTotal => (pair, ExpectedClass::Object),
                FloatOp::ToStr => (one, ExpectedClass::Object),
                FloatOp::Parse => (&[TEXT], ExpectedClass::Object),
            };
            Some(IntrinsicRule { operands, result })
        }
        CompilerIntrinsic::DictEntries => Some(IntrinsicRule {
            operands: &[ExpectedClass::Object],
            result: LIST,
        }),
        CompilerIntrinsic::ListNext | CompilerIntrinsic::DictNext => {
            Some(IntrinsicRule {
                operands: &[LIST],
                result: ExpectedClass::Object,
            })
        }
        CompilerIntrinsic::BytesLength | CompilerIntrinsic::ListLength => {
            Some(IntrinsicRule {
                operands: &[LIST],
                result: W64,
            })
        }
        CompilerIntrinsic::ListAppend => Some(IntrinsicRule {
            operands: &[LIST, ExpectedClass::Element],
            result: LIST,
        }),
        CompilerIntrinsic::BytesConcat | CompilerIntrinsic::ListConcat => {
            Some(IntrinsicRule {
                operands: &[LIST, LIST],
                result: LIST,
            })
        }
        CompilerIntrinsic::BytesEqual => Some(IntrinsicRule {
            operands: &[LIST, LIST],
            result: BOOL,
        }),
        CompilerIntrinsic::BytesFromList | CompilerIntrinsic::BytesToList => {
            Some(IntrinsicRule {
                operands: &[LIST],
                result: ExpectedClass::Object,
            })
        }
        CompilerIntrinsic::BytesSlice | CompilerIntrinsic::ListSlice => {
            Some(IntrinsicRule {
                operands: &[LIST, W64, W64],
                result: ExpectedClass::Object,
            })
        }
        CompilerIntrinsic::AssertTrue | CompilerIntrinsic::AssertFalse => {
            Some(IntrinsicRule {
                operands: &[W32],
                result: VOID,
            })
        }
        CompilerIntrinsic::AssertEqual => Some(IntrinsicRule {
            operands: &[ExpectedClass::Value, ExpectedClass::Value],
            result: VOID,
        }),
        CompilerIntrinsic::GrantLimit
        | CompilerIntrinsic::GrantRestrict
        | CompilerIntrinsic::GrantSub => Some(IntrinsicRule {
            operands: &[ExpectedClass::Object, ExpectedClass::Object],
            result: ExpectedClass::Object,
        }),
        CompilerIntrinsic::FsValidNames => Some(IntrinsicRule {
            operands: &[ExpectedClass::Ref],
            result: BOOL,
        }),
        CompilerIntrinsic::StrEqual => Some(IntrinsicRule {
            operands: &[ExpectedClass::Object, ExpectedClass::Object],
            result: BOOL,
        }),
        CompilerIntrinsic::StrLength => Some(IntrinsicRule {
            operands: &[TEXT],
            result: W64,
        }),
        CompilerIntrinsic::StrConcat => Some(IntrinsicRule {
            operands: &[TEXT, TEXT],
            result: TEXT,
        }),
        CompilerIntrinsic::StrSlice => Some(IntrinsicRule {
            operands: &[TEXT, W64, W64],
            result: ExpectedClass::Object,
        }),
        CompilerIntrinsic::StrToChars
        | CompilerIntrinsic::StrFromChars
        | CompilerIntrinsic::StrToUtf8
        | CompilerIntrinsic::StrFromUtf8 => Some(IntrinsicRule {
            operands: &[ExpectedClass::Object],
            result: ExpectedClass::Object,
        }),
        CompilerIntrinsic::Convert(source, target) if row.is_row() => {
            Some(IntrinsicRule {
                operands: if source.bits() == 64 { &[W64] } else { &[W32] },
                result: if !CompilerIntrinsic::conversion_is_total(source, target) {
                    ExpectedClass::Object
                } else if target.bits() == 64 {
                    W64
                } else {
                    W32
                },
            })
        }
        CompilerIntrinsic::Integer(integer, op) => {
            let wide = integer.bits() == 64;
            let (value, pair, amount): (_, &[ExpectedClass], &[ExpectedClass]) = if wide
            {
                (W64, &[W64, W64], &[W64, W32])
            } else {
                (W32, &[W32, W32], &[W32, W32])
            };
            let (operands, result): (&[ExpectedClass], _) = match op {
                IntegerOp::Add | IntegerOp::Sub | IntegerOp::Mul => (pair, value),
                IntegerOp::Neg if integer.is_signed() => {
                    (if wide { &[W64] } else { &[W32] }, value)
                }
                IntegerOp::ShiftLeft | IntegerOp::ShiftRight => (amount, value),
                IntegerOp::Equal => (pair, BOOL),
                IntegerOp::NegChecked if integer.is_signed() => {
                    (if wide { &[W64] } else { &[W32] }, ExpectedClass::Object)
                }
                IntegerOp::ShiftLeftChecked | IntegerOp::ShiftRightChecked => {
                    (amount, ExpectedClass::Object)
                }
                IntegerOp::AddChecked
                | IntegerOp::SubChecked
                | IntegerOp::MulChecked
                | IntegerOp::DivChecked
                | IntegerOp::RemChecked
                | IntegerOp::Compare => (pair, ExpectedClass::Object),
                IntegerOp::ToStr => {
                    (if wide { &[W64] } else { &[W32] }, ExpectedClass::Object)
                }
                IntegerOp::Parse => (&[TEXT], ExpectedClass::Object),
                _ => return None,
            };
            Some(IntrinsicRule { operands, result })
        }
        _ => None,
    }
}

macro_rules! index_type {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub u32);

        impl $name {
            /// The index as a `usize`, or `usize::MAX` where it cannot fit.
            #[must_use]
            pub fn index(self) -> usize {
                usize::try_from(self.0).unwrap_or(usize::MAX)
            }
        }
    };
}

index_type! {
    /// A function of a [`Program`], by position.
    FuncId
}
index_type! {
    /// A block of a [`Function`], by position. Block `0` is the entry block.
    BlockId
}
index_type! {
    /// A slot of the current frame, by position.
    Slot
}
index_type! {
    /// A module value of a [`Program`], by position.
    GlobalId
}
index_type! {
    /// A constant of a [`Program`], by position.
    ConstId
}

/// The most slots a [`Function`]'s frame may declare. A toolchain limit, not a
/// language rule: [`verify`] rejects a larger frame before it allocates any
/// state for it, so verification is total in bounded memory.
pub const MAX_SLOTS: u32 = 65_536;

/// A source origin of a [`Program`], by ordinal. Ordinal `0` is "no origin",
/// so ordinal `n` names `Program::origins[n - 1]`, exactly as the origin table
/// of the runtime chapter's "Traps" section numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OriginId(pub u32);

impl OriginId {
    /// No origin.
    pub const NONE: Self = Self(0);
}

/// The width class of a scalar cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScalarClass {
    /// `char`, `void`, and the integers up to 32 bits.
    I32,
    /// The 64-bit integers.
    I64,
    /// `f32`, as its bits.
    F32,
    /// `f64`, as its bits.
    F64,
}

/// A constant that is built in the value store when it is first needed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Constant {
    /// A `str`.
    Str(String),
    /// A `bytes`.
    Bytes(Vec<u8>),
    /// An atom, without its `@`.
    Atom(String),
}

/// The kinds of object [`Inst::Build`] assembles from cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ObjectKind {
    /// A tuple.
    Tuple,
    /// A list.
    List,
    /// A record, its fields in the order the layout fixes.
    Record,
    /// An enum value: no cell for a `void` payload, one otherwise.
    Enum,
    /// A wrapper-type value: one cell.
    Wrapper,
    /// An interface value: two cells, the held value and then the descriptor
    /// of its closed type.
    Interface,
    /// A sealed grant, which only the runtime makes: [`verify`] rejects an
    /// [`Inst::Build`] that names it.
    Grant,
}

impl ObjectKind {
    /// Whether only the runtime makes an object of this kind, so that no
    /// [`Inst::Build`] may name it.
    #[must_use]
    pub const fn is_sealed(self) -> bool {
        matches!(self, Self::Grant)
    }
}

/// An operation over two integers of one type. A shift takes a `u32` amount as
/// its second operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntOp {
    /// The sum, saturated at the bounds of the type.
    Add,
    /// The difference, saturated at the bounds of the type.
    Sub,
    /// The product, saturated at the bounds of the type.
    Mul,
    /// The quotient truncated toward zero, saturated, so the signed minimum
    /// divided by `-1` is the maximum. A zero divisor has no answer.
    Div,
    /// The remainder with the dividend's sign, so the signed minimum and `-1`
    /// give `0`. A zero divisor has no answer.
    Rem,
    /// `left * 2^amount`, saturated, for every amount: zero stays zero.
    ShiftLeft,
    /// `floor(left / 2^amount)`, for every amount.
    ShiftRight,
    /// Equality, answering an `I32` `0` or `1`.
    Equal,
    /// Less-than in the order of the type, answering an `I32` `0` or `1`.
    Less,
}

impl IntOp {
    /// Every operation, in declaration order.
    pub const ALL: [Self; 9] = [
        Self::Add,
        Self::Sub,
        Self::Mul,
        Self::Div,
        Self::Rem,
        Self::ShiftLeft,
        Self::ShiftRight,
        Self::Equal,
        Self::Less,
    ];
}

/// The integer types an [`IntOp`] may name, in the order of the wire encoding:
/// the integer types of the `@compiler` registry.
pub const INTEGER_TYPES: [IntegerType; 8] = IntegerType::ALL;

/// A machine-level operation over scalar cells. Each is total over the values
/// of its operand types: none traps, none allocates, and none is a registry
/// row. They are what a lowering needs to test a discriminant or count, and to
/// compute the unchecked integer family; a registry row is an
/// [`Inst::Intrinsic`].
///
/// # Integer operations
///
/// [`ScalarOp::Int`] names one operation at one integer type, so the type is
/// part of the instruction. That is the smallest table that keeps the
/// operand classes checkable: the type fixes the cell class of both operands
/// and of the result (`I32` up to 32 bits, `I64` at 64, and `I32` for a shift
/// amount or a comparison), and the width, signedness, and saturation bounds the
/// runtime applies. The alternative, generic 32-bit and 64-bit operations
/// followed by explicit normalization, needs an extra instruction after every
/// narrow result, and a program that leaves it out is valid and wrong.
///
/// A zero divisor has no answer, so the lowering tests a divisor and branches
/// around the division. The runtime treats a division it is asked to do by
/// zero as an invalid program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScalarOp {
    /// Wrapping 64-bit addition.
    I64Add,
    /// Wrapping 64-bit subtraction.
    I64Sub,
    /// 64-bit equality, answering an `I32` `0` or `1`.
    I64Eq,
    /// Signed 64-bit less-than, answering an `I32` `0` or `1`.
    I64LtS,
    /// An operation of the unchecked integer family at an integer type.
    Int(IntOp, IntegerType),
}

impl ScalarOp {
    /// The number of operands.
    #[must_use]
    pub const fn arity(self) -> usize {
        2
    }

    /// The scalar class each operand position requires.
    #[must_use]
    pub const fn operand_classes(self) -> [ScalarClass; 2] {
        match self {
            Self::I64Add | Self::I64Sub | Self::I64Eq | Self::I64LtS => {
                [ScalarClass::I64, ScalarClass::I64]
            }
            Self::Int(op, integer) => {
                let value = if integer.bits() == 64 {
                    ScalarClass::I64
                } else {
                    ScalarClass::I32
                };
                let right = match op {
                    IntOp::ShiftLeft | IntOp::ShiftRight => ScalarClass::I32,
                    _ => value,
                };
                [value, right]
            }
        }
    }

    /// The scalar class the operation writes to its destination slot.
    #[must_use]
    pub const fn result_class(self) -> ScalarClass {
        match self {
            Self::I64Add | Self::I64Sub => ScalarClass::I64,
            Self::I64Eq | Self::I64LtS | Self::Int(IntOp::Equal | IntOp::Less, _) => {
                ScalarClass::I32
            }
            Self::Int(_, integer) => {
                if integer.bits() == 64 {
                    ScalarClass::I64
                } else {
                    ScalarClass::I32
                }
            }
        }
    }

    /// Every operation, in a fixed order: the four 64-bit operations, then each
    /// [`IntOp`] at each of [`INTEGER_TYPES`].
    #[must_use]
    pub fn all() -> Vec<Self> {
        let mut all = vec![Self::I64Add, Self::I64Sub, Self::I64Eq, Self::I64LtS];
        for numeric in INTEGER_TYPES {
            for op in IntOp::ALL {
                all.push(Self::Int(op, numeric));
            }
        }
        all
    }
}

/// One instruction. It never transfers control and never yields.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Inst {
    /// Writes a scalar.
    Scalar {
        /// The slot written.
        dst: Slot,
        /// The scalar's class.
        class: ScalarClass,
        /// Its bits, zero-extended.
        bits: u64,
    },
    /// Writes a reference to a constant.
    Constant {
        /// The slot written.
        dst: Slot,
        /// The constant.
        constant: ConstId,
    },
    /// Enter one checked node, without touching slots or yielding.
    /// Operands are unrepresentable in the execution IR.
    ///
    /// ```compile_fail
    /// let _ = vibra_exec::Inst::Reduce { src: vibra_exec::Slot(0) };
    /// ```
    Reduce,
    /// Writes another reference to the value of `src`, which stays full.
    Copy {
        /// The slot written.
        dst: Slot,
        /// The slot read.
        src: Slot,
    },
    /// Moves the value of `src`, which becomes empty.
    Move {
        /// The slot written.
        dst: Slot,
        /// The slot consumed.
        src: Slot,
    },
    /// Releases whatever the slot holds and leaves it empty.
    Drop {
        /// The slot emptied.
        slot: Slot,
    },
    /// A scalar operation over borrowed operands.
    Op {
        /// The slot written.
        dst: Slot,
        /// The operation.
        op: ScalarOp,
        /// Its operands.
        args: Vec<Slot>,
    },
    /// A row of the closed `@compiler` registry over borrowed operands. A row
    /// of [`INTRINSIC_ROWS`] takes exactly the operands of its
    /// [`IntrinsicRule`].
    Intrinsic {
        /// The slot written.
        dst: Slot,
        /// The registry row.
        intrinsic: CompilerIntrinsic,
        /// Its operands, in the registry's order.
        args: Vec<Slot>,
        /// The origin of the call, for a row that can trap.
        origin: OriginId,
    },
    /// Assembles an object from consumed cells.
    Build {
        /// The slot written.
        dst: Slot,
        /// The object's kind.
        kind: ObjectKind,
        /// The variant index of an enum, and `0` for every other kind.
        variant: u32,
        /// The cells, in order.
        cells: Vec<Slot>,
    },
    /// Writes another reference to one cell of a borrowed object.
    Cell {
        /// The slot written.
        dst: Slot,
        /// The object read.
        object: Slot,
        /// The cell's position.
        index: u32,
    },
    /// Writes the variant index of a borrowed object as an `I32`.
    Variant {
        /// The slot written.
        dst: Slot,
        /// The object read.
        object: Slot,
    },
    /// Builds a function value: the function and the consumed captures.
    Function {
        /// The slot written.
        dst: Slot,
        /// The body, a function that takes an environment.
        function: FuncId,
        /// The captured values, in order.
        captures: Vec<Slot>,
    },
    /// Builds an immutable plan over a direct callee. No frame is entered.
    Plan {
        /// The empty slot that receives the plan.
        dst: Slot,
        /// The procedure body, with no environment.
        function: FuncId,
        /// Consumed operands, in parameter order.
        captures: Vec<Slot>,
    },
    /// Writes the descriptor of a closed type: a cell of its own class that
    /// holds the index of the node, which only this instruction writes.
    Type {
        /// The slot written.
        dst: Slot,
        /// The node of [`Program::types`], from which no parameter is
        /// reachable.
        ty: TypeRef,
    },
    /// Writes the descriptor of a node with the descriptor of the borrowed
    /// `args[i]` in the place of each parameter of position `i`: the type the
    /// node describes at the type arguments of the activation. The result is
    /// one index for one type, whether the program's table holds the type or
    /// the context interns it.
    Instantiate {
        /// The slot written.
        dst: Slot,
        /// The node of [`Program::types`].
        ty: TypeRef,
        /// Borrowed descriptors, one for each position below the arity of
        /// the node.
        args: Vec<Slot>,
    },
    /// Selects the implementation of interface `interface` that the borrowed
    /// descriptors name, the one row of [`Program::implementations`] of the
    /// interface whose receiver key matches the type of `receiver` and whose
    /// positional keys match the types of `arguments`, and writes the part
    /// of it `part` names. No row, or two, is a defect of the program, which
    /// the runtime traps.
    Select {
        /// The slot written.
        dst: Slot,
        /// The interface, as [`Implementation::interface`] numbers it.
        interface: u32,
        /// What of the row is written.
        part: Part,
        /// The borrowed descriptor of the receiver's type.
        receiver: Slot,
        /// The borrowed descriptors of the interface's positional arguments.
        arguments: Vec<Slot>,
    },
    /// Writes, as an `I32`, which of the two values of an interface value
    /// type the borrowed object is: `1` for a sealed grant, which is its
    /// interface's value itself, and `0` for an interface value, which
    /// holds a value and the descriptor of its type. Any other object is a
    /// defect of the program, which the runtime traps.
    Sealed {
        /// The slot written.
        dst: Slot,
        /// The object read.
        object: Slot,
    },
}

/// The part of a selected implementation an [`Inst::Select`] writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// A function value over the row's entry for the member of this number,
    /// as [`Implementation::members`] numbers it. The value captures, in
    /// order, the descriptor of each binder of the row as the match fixed it.
    Member(u32),
    /// The descriptor of the choice at this position of
    /// [`Implementation::choices`], with the descriptor of each binder as
    /// the match fixed it in the place of its parameter.
    Choice(u32),
}

/// The cell of a function value at which its captures start: its header is
/// the function, the size of its frame and its operand count. A body with an
/// environment reads capture `i` of the value in its environment slot as
/// [`Inst::Cell`] at `FUNCTION_CAPTURES + i`.
pub const FUNCTION_CAPTURES: u32 = 3;

/// One implementation of an interface, as [`Inst::Select`] matches it: a row
/// of [`Program::implementations`]. Its key and its choices are nodes of
/// [`Program::types`] open in the implementation's binders, the parameter of
/// position `i` being binder `i`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Implementation {
    /// The interface: a number the rows of one interface share, and the
    /// selections of its members name.
    pub interface: u32,
    /// The number of binders the key is open in. A match fixes each of them.
    pub binders: u32,
    /// The receiver key.
    pub receiver: TypeRef,
    /// The keys of the interface's positional arguments, in order.
    pub arguments: Vec<TypeRef>,
    /// The choices, one for each associated type of the interface, in
    /// canonical name order.
    pub choices: Vec<TypeRef>,
    /// The members the implementation supplies, by member number in
    /// ascending order, each with its entry: a function with an environment
    /// that reads the descriptors of the binders from it, then takes the
    /// operands of a call of the member.
    pub members: Vec<(u32, FuncId)>,
}

/// What a call invokes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Callee {
    /// A function known at lowering time. It takes no environment.
    Direct(FuncId),
    /// The function value in a borrowed slot and the origin of its call.
    Indirect(Slot, OriginId),
    /// An `await` of a borrowed plan, with no further arguments.
    Plan {
        /// The slot holding the plan.
        plan: Slot,
        /// Where the `await` was written.
        origin: OriginId,
    },
}

/// The registered operations whose arguments and replies the native runtime
/// can represent. Verification rejects every other operation.
pub const HOST_ROWS: &[HostOp] = &[
    HostOp::IoStdinText,
    HostOp::IoStdinBytes,
    HostOp::IoStdoutText,
    HostOp::IoStdoutBytes,
    HostOp::IoStderrText,
    HostOp::IoStderrBytes,
    HostOp::FsReadFile,
    HostOp::FsReadText,
    HostOp::FsReadEntries,
    HostOp::FsWriteFile,
    HostOp::FsWriteText,
    HostOp::EnvReadVar,
    HostOp::EnvReadArgs,
    HostOp::RandomGenerateBytes,
    HostOp::TimeNowWall,
    HostOp::TimeNowMonotonic,
    HostOp::FsMetadataStat,
];

/// Variant indices as declared by the checked result and error types.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplyShape {
    /// The index of `Result.ok`.
    pub ok: u32,
    /// The index of `Result.err`.
    pub err: u32,
    /// Each case of the operation's error type and its declared index.
    pub cases: Vec<(&'static str, u32)>,
}

/// How a block ends.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Terminator {
    /// Continues at another block of this function.
    Jump(BlockId),
    /// Continues at `then_block` when the borrowed scalar is nonzero.
    Branch {
        /// The condition.
        cond: Slot,
        /// The block for a nonzero condition.
        then_block: BlockId,
        /// The block for zero.
        else_block: BlockId,
    },
    /// Continues at `targets[value]`, or at `default` past the list.
    Switch {
        /// The borrowed scalar selector.
        value: Slot,
        /// One block per value from zero.
        targets: Vec<BlockId>,
        /// The block for every other value.
        default: BlockId,
    },
    /// A non-tail call: pushes a frame, and continues at `resume` with the
    /// result in `dst` once the callee returns. A checkpoint.
    Call {
        /// The callee.
        callee: Callee,
        /// The consumed operands, in parameter order.
        args: Vec<Slot>,
        /// The slot the result is written to.
        dst: Slot,
        /// The block that continues.
        resume: BlockId,
    },
    /// A tail transfer: the callee replaces this frame. A checkpoint.
    TailCall {
        /// The callee.
        callee: Callee,
        /// The consumed operands, in parameter order.
        args: Vec<Slot>,
    },
    /// A harness-only grant transfer. None takes the sealed test root once.
    TestWorld {
        /// The registered member, or the initial world binding.
        op: Option<vibra_ir::external::host::TestWorldOp>,
        /// World first, then labelled arguments in canonical order.
        args: Vec<Slot>,
        /// Empty result slot.
        dst: Slot,
        /// Continuation after the transfer.
        resume: BlockId,
    },
    /// Borrows a grant and the other operands for one synchronous host
    /// operation. A checkpoint after the reply and its event are accepted.
    Host {
        /// The registered operation.
        op: HostOp,
        /// The receiver's slot.
        grant: Slot,
        /// Parameters after the grant, in registry order.
        args: Vec<Slot>,
        /// The variant indices for the reply.
        shape: ReplyShape,
        /// The empty slot that receives the result.
        dst: Slot,
        /// The block that continues with the result.
        resume: BlockId,
    },
    /// Reads a module value, evaluating its initializer first if this is the
    /// first read of the execution. A checkpoint when it evaluates.
    Global {
        /// The module value.
        global: GlobalId,
        /// The slot the value is written to.
        dst: Slot,
        /// The block that continues.
        resume: BlockId,
    },
    /// Leaves the frame with the consumed value. A checkpoint.
    Return {
        /// The returned value.
        value: Slot,
    },
    /// Stops execution with one of the two defect traps.
    Trap {
        /// The trap.
        trap: Trap,
        /// Its origin.
        origin: OriginId,
    },
}

/// A straight line of instructions and the terminator that ends it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// The instructions, in order.
    pub insts: Vec<Inst>,
    /// How the block ends.
    pub term: Terminator,
}

/// One function: the frame it needs and its blocks.
///
/// The frame is `[parameters][environment][everything else]`: slots
/// `0..params` are the operands, slot `params` is the function value itself
/// when `env` is set, and the rest are the lowering's bindings and temporaries.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Function {
    /// A name for diagnostics of the toolchain itself. It is not an identity.
    pub name: String,
    /// The number of operands.
    pub params: u32,
    /// Whether the function is entered through a function value, which it
    /// receives in the slot after its parameters.
    pub env: bool,
    /// The size of the frame in slots.
    pub slots: u32,
    /// The blocks. Block `0` is the entry block.
    pub blocks: Vec<Block>,
}

impl Function {
    /// The function `name` of `params` operands and `blocks`, whose frame has
    /// `slots` slots and which takes an environment when `env` is set.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        params: u32,
        env: bool,
        slots: u32,
        blocks: Vec<Block>,
    ) -> Self {
        Self {
            name: name.into(),
            params,
            env,
            slots,
            blocks,
        }
    }

    /// The slots a caller fills: the parameters and the environment.
    #[must_use]
    pub const fn entry_slots(&self) -> u32 {
        self.params.saturating_add(if self.env { 1 } else { 0 })
    }
}

/// One parameter of the entry: the grant leaf whose binding fills it.
///
/// The parameter's slot holds a reference: the sealed grant of a required
/// leaf, and for an optional leaf an `Option` built by the launcher, `some`
/// over the sealed grant or `none`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryParam {
    /// The leaf's name, as the binding plan spells it.
    pub leaf: String,
    /// For an optional leaf, the variant indices of `some` and of `none`, in
    /// that order, in the checked `Option`. `None` for a required leaf.
    pub optional: Option<(u32, u32)>,
}

/// A complete program in execution IR.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Program {
    /// Every function.
    pub functions: Vec<Function>,
    /// The entry: a function with no environment, whose parameters are
    /// [`Program::entry_params`].
    pub entry: FuncId,
    /// The entry's parameters, one for each parameter of the entry function,
    /// in order.
    pub entry_params: Vec<EntryParam>,
    /// The initializer of each module value: a function with no parameter and
    /// no environment that returns the value.
    pub globals: Vec<FuncId>,
    /// The constants.
    pub constants: Vec<Constant>,
    /// The origin table: ordinal `n` is `origins[n - 1]`.
    pub origins: Vec<SourceOrigin>,
    /// The type table: the nodes, in index order. Rule VT1 of [`verify`]
    /// holds it to the canonical rules.
    pub types: Vec<TypeNode>,
    /// The head rows the nodes of [`Program::types`] name, in index order.
    pub type_heads: Vec<TypeHead>,
    /// The implementation table: the rows [`Inst::Select`] matches, in
    /// order. Rule VI1 of [`verify`] holds it to its scope and its shape.
    pub implementations: Vec<Implementation>,
}

impl Program {
    /// The program of `functions` that starts in `entry`, with no entry
    /// parameter, no module value, no constant, and no origin.
    #[must_use]
    pub const fn new(functions: Vec<Function>, entry: FuncId) -> Self {
        Self {
            functions,
            entry,
            entry_params: Vec::new(),
            globals: Vec::new(),
            constants: Vec::new(),
            origins: Vec::new(),
            types: Vec::new(),
            type_heads: Vec::new(),
            implementations: Vec::new(),
        }
    }

    /// This program with `implementations` as its implementation table.
    #[must_use]
    pub fn with_implementations(
        mut self,
        implementations: Vec<Implementation>,
    ) -> Self {
        self.implementations = implementations;
        self
    }

    /// This program with `params` as the parameters of its entry.
    #[must_use]
    pub fn with_entry_params(mut self, params: Vec<EntryParam>) -> Self {
        self.entry_params = params;
        self
    }

    /// This program with `globals` as the initializers of its module values.
    #[must_use]
    pub fn with_globals(mut self, globals: Vec<FuncId>) -> Self {
        self.globals = globals;
        self
    }

    /// This program with `constants` as its constants.
    #[must_use]
    pub fn with_constants(mut self, constants: Vec<Constant>) -> Self {
        self.constants = constants;
        self
    }

    /// This program with `origins` as its origin table.
    #[must_use]
    pub fn with_origins(mut self, origins: Vec<SourceOrigin>) -> Self {
        self.origins = origins;
        self
    }

    /// This program with `types` as its type table and `heads` as the head
    /// rows its nodes name: what [`TypeInterner::finish`] answers.
    #[must_use]
    pub fn with_types(mut self, types: Vec<TypeNode>, heads: Vec<TypeHead>) -> Self {
        self.types = types;
        self.type_heads = heads;
        self
    }

    /// The node a type index names.
    #[must_use]
    pub fn type_node(&self, id: TypeRef) -> Option<&TypeNode> {
        self.types.get(id.index())
    }

    /// For each node of the type table, in index order, its arity: one more
    /// than the highest parameter position reachable from it, and zero for a
    /// closed node. A component that does not precede its node, which rule
    /// VT1 of [`verify`] refuses, counts as closed.
    #[must_use]
    pub fn type_arities(&self) -> Vec<u32> {
        types::arities(&self.types)
    }

    /// The type the node `id` of the type table describes.
    ///
    /// # Errors
    ///
    /// As [`resolve_type`]. None for a node of a verified program whose type
    /// has at most [`MAX_RESOLVED_NODES`] nodes.
    pub fn resolve_type(&self, id: TypeRef) -> Result<vibra_ir::Type, ResolveError> {
        resolve_type(id, |node| self.type_node(node), &self.type_heads)
    }

    /// The function an ID names.
    #[must_use]
    pub fn function(&self, id: FuncId) -> Option<&Function> {
        self.functions.get(id.index())
    }

    /// The origin an ordinal names, and `None` for [`OriginId::NONE`].
    #[must_use]
    pub fn origin(&self, id: OriginId) -> Option<&SourceOrigin> {
        let index = usize::try_from(id.0).ok()?.checked_sub(1)?;
        self.origins.get(index)
    }

    /// The kinds the program holds: the kind of each instruction and of each
    /// terminator, [`InstKind::Await`] for plan callees,
    /// [`InstKind::EntryParams`] for entry parameters,
    /// [`InstKind::Types`] for a type table, and
    /// [`InstKind::Implementations`] for an implementation table, in the
    /// order of [`InstKind::ALL`].
    #[must_use]
    pub fn kinds(&self) -> BTreeSet<InstKind> {
        let entry_params =
            (!self.entry_params.is_empty()).then_some(InstKind::EntryParams);
        let types = (!self.types.is_empty() || !self.type_heads.is_empty())
            .then_some(InstKind::Types);
        let implementations =
            (!self.implementations.is_empty()).then_some(InstKind::Implementations);
        self.functions
            .iter()
            .flat_map(|function| &function.blocks)
            .flat_map(|block| {
                block
                    .insts
                    .iter()
                    .map(Inst::kind)
                    .chain(std::iter::once(block.term.kind()))
                    .chain(block.term.is_await().then_some(InstKind::Await))
            })
            .chain(entry_params)
            .chain(types)
            .chain(implementations)
            .collect()
    }

    /// The registry symbols named by the program's host transfers, sorted.
    #[must_use]
    pub fn host_symbols(&self) -> BTreeSet<&'static str> {
        self.functions
            .iter()
            .flat_map(|function| &function.blocks)
            .filter_map(|block| match &block.term {
                Terminator::Host { op, .. } => Some(op.symbol()),
                _ => None,
            })
            .collect()
    }

    /// The derived registry minor of the runtime chapter's "Registry
    /// versioning": the greatest `since` among the required symbols, and `0`
    /// for a program that requires none.
    #[must_use]
    pub const fn registry_minor(&self) -> u32 {
        0
    }
}
