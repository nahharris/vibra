//! The rows of the `@compiler` registry a context executes.
//!
//! [`Context::intrinsic`] is the one place the runtime runs a compiler row.
//! The reference stepper and generated code both reach it, so the two cannot
//! disagree on a row, and it holds no algorithm of its own: `fs.validNames` is
//! [`vibra_ir::names::valid_names`], the function the reference interpreter's
//! row and the broker call, and every integer row uses [`crate::arith`],
//! the one place the runtime computes an integer operation.
//!
//! # Assertions
//!
//! `assert.true` and `assert.false` hold when their `Bool` is the one they
//! name, and `assert.equal` when its two operands have the same structural
//! tree ([`crate::tree::walk`]). An assertion that holds answers `Void`. One
//! that does not records a [`Failure`] at the origin of its call and halts
//! with [`Halt::Failed`], which ends the running test and nothing else: the
//! failure of `assert.equal` keeps the trees of both operands, which whoever
//! reads it renders at the checked type of the operands.
//!
//! Two values of one encodable type have the same canonical encoding exactly
//! when they have the same tree. A scalar is one node of its bits, a NaN read
//! as the one canonical NaN and the two zeros kept apart, as the encoding
//! does; a `Str`, an atom and a `Bytes` are their content. Every other value
//! is an object whose kind, variant and cells its type fixes: a product keeps
//! its fields in one order for its type, a variant names its case by index,
//! and a dict holds its entries in key order. An interface value is an object
//! of two cells, the held value and the descriptor of its type, and one type
//! is one index of the type table: two interface values have one tree when
//! their held types are one type and their held values have one tree, so
//! equal values of different types are unequal. At a type open in its
//! activation the lowering widens both operands with the one descriptor of
//! their type at run time, which changes neither answer.
//!
//! # Representation
//!
//! A `List` is a reference to an object of kind `LIST` whose cells are its
//! elements, a `str` a reference to an object of kind `STR`, a `Bool` an `I32`
//! cell holding `0` for `false` and `1` for `true`, and a `Void` the `I32` zero. An integer is the
//! cell [`crate::arith`] describes: a type of at most 32 bits an `I32` cell
//! holding the value sign- or zero-extended, a 64-bit one an `I64` cell. An
//! `Ordering` is a reference to an object of kind `VARIANT` that has no cell,
//! whose variant is the index of its case in the declaration the checked
//! module set holds for the type, which is `less`, `equal`, `greater`
//! (`vibra_ir`'s check of the library types), so `0`, `1` and `2`. An `F32` is
//! an `F32` cell holding its IEEE bits in the low 32 bits and an `F64` an
//! `F64` cell holding its 64 bits, as [`crate::float`] describes; every float
//! row is computed there.
//!
//! # Lists
//!
//! `list.length` reads the component count of its list, a `U64` in an `I64`
//! cell. `list.append`, `list.concat` and `list.slice` are the native routines
//! of `vibra-native` over the store's bytes, by the protocol of a building
//! row: the routine measures what it would build, the store allocates a list
//! of that length, and the routine fills it. Filling takes one reference to
//! each value a copied cell names, once for every copy, so an element held
//! twice, or a list concatenated with itself, is counted for each place it
//! holds. Nothing is filled before every allocation of the row succeeded: a
//! row that cannot allocate is the memory host event and leaves every count
//! as it was. The operands stay borrowed.
//!
//! `list.slice` answers an `Option`, an object of kind `VARIANT` whose
//! variant is the index of its case in the declaration of the library's
//! `Option`: `none` (`0`, no cell) or `some` (`1`, one cell). A bound past the
//! length, or a start past the end, is `none`, decided on the two `U64`
//! values before anything is narrowed and before any element is read. A row
//! that copies charges each copied element as quota once it completed, as a
//! long primitive does (06, "Scheduling").
//!
//! # Iteration
//!
//! `list.next` and `dict.next` answer `Option({Item Self})`: `none` for an empty
//! sequence, decided on its length before any element is read, and otherwise
//! `some` of a tuple of two cells, the first element and the remainder. The
//! remainder is a list of its own that holds its own references, so the source
//! never changes and every consumer of it takes the same steps. A dict is the
//! list of its `{K V}` entries in key order, so its item is an entry, itself a
//! tuple. Every object of a step is allocated before any reference is taken.
//! A step charges one unit for each element of the remainder.
//!
//! # Text equality
//!
//! `str.equal` answers whether two text objects of one kind hold the same
//! characters, through the native routine of the row, without normalization.
//! A literal pattern of an atom compares with it too: an atom is its one
//! canonical text (01, "Atoms"), so two atoms are one atom exactly when their
//! texts are equal. Two objects of different kinds are a toolchain defect. It
//! charges one unit for each character of the shorter text.
//!
//! # Characters and number text
//!
//! A `Char` is an `I32` cell holding its Unicode scalar value. `char.toU32`
//! answers that value. `char.fromU32` answers `Option(Char)`: `none` for a
//! surrogate (U+D800 to U+DFFF) or a value above U+10FFFF, decided before any
//! scalar is made, and `some` holding the scalar otherwise.
//!
//! `toStr` and `parse` of every integer type and of `F32` and `F64` are the
//! algorithms of [`vibra_native::number`], written once. `toStr` runs the
//! native routine of its row by the protocol of a building row: measured, a
//! `Str` of that length allocated, then filled; every NaN is written `nan`.
//! `parse` reads the scalars of its `Str` through a [`vibra_native::Source`]
//! and answers `Result(T ConversionError)`: `invalidFormat` for text outside
//! the grammar of its type, and `outOfRange` for a well-formed value outside
//! the type. Each charges one unit for each character of the text it wrote or
//! read, once it completed; a store that cannot hold the result is the memory
//! host event, with nothing left allocated.
//!
//! # Text
//!
//! A `Str` is an object of kind `STR` whose components are its Unicode scalar
//! values. `str.length` counts them, and `str.concat`, `str.slice`,
//! `str.toChars`, `str.fromChars`, `str.toUtf8` and `str.fromUtf8` are the
//! native routines of `vibra-native` by the protocol of a building row, as the
//! list rows are. A slice's bounds count scalars, so a non-BMP scalar or a
//! combining mark is one component, and are decided as a list slice's are.
//! `str.toChars` also reads an atom, which is its one canonical text, for the
//! structural order of atoms the lowering writes.
//! `str.fromChars` checks that every element of its list is a scalar before it
//! makes any text. `str.fromUtf8` answers `Result(Str ConversionError)`: bytes
//! that are no well-formed UTF-8 (an overlong form, a truncated sequence, an
//! encoded surrogate, a value past U+10FFFF) are `invalidFormat`, decided by
//! the measuring pass before anything is allocated, so no partial text
//! exists. A building row charges one unit for each component it built, and a
//! decoding at least one for each byte it read, once it completed.

use vibra_ir::Trap;
use vibra_ir::arena::{STRIDE_BYTES, STRIDE_CELLS, STRIDE_CHARS, kind};
use vibra_ir::external::{
    CompilerIntrinsic, FloatOp, FloatType, IntegerOp, IntegerType,
};
use vibra_ir::names;
use vibra_native::number::Parsed;

use crate::arith::{self, IntOp};
use crate::context::{Context, Failure, Halt};
use crate::float;
use crate::store::{Cell, Ref, Store, StoreError};
use crate::tree::{NODE_LIMIT, Node, Tree, walk};

/// The rows of [`INTRINSICS`]: the two of the slice, the three assertion
/// rows, the integer rows listed by type, the four list rows, the integer
/// conversions, `str.equal`, the float rows listed by type, six byte rows,
/// `dict.entries`, the two character rows and `toStr` and `parse` of each
/// number type, the three grant narrowings, the seven other text rows, then
/// `list.next` and `dict.next`.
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

/// The rows [`Context::intrinsic`] executes: `fs.validNames`, the three
/// assertions, the plain and checked integer operations of `docs/spec/06-runtime.md`, "Integer operations", with
/// `equal` and `compare`, for every integer type, `list.length`,
/// `list.append`, `list.concat` and `list.slice`, then the distinct integer
/// conversions, then `add`, `sub`, `mul`, `div`, `neg`, `equal` and
/// `compareTotal` of "Floating-point operations" for `F32` and `F64`, then
/// the six byte rows and `dict.entries`, then `char.toU32` and `char.fromU32`,
/// then `toStr` and `parse` of every integer type and of `F32` and `F64`,
/// then the three grant narrowings, then the seven `str` rows other than
/// `str.equal`, then `list.next` and `dict.next`. An executor rejects a program
/// that holds any other row, by the row's name, before it runs any of it.
///
/// A row's position is the number generated code passes for it, so a row is
/// added at the end and never moves.
pub const INTRINSICS: &[CompilerIntrinsic] = integer_rows! {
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

/// The index of each case of `Ordering` in its declaration.
const LESS: u32 = 0;
const EQUAL: u32 = 1;
const GREATER: u32 = 2;

/// The index of each case of `Option` in its declaration.
const NONE: u32 = 0;
const SOME: u32 = 1;

/// The index of the `ok` case of `Result` in its declaration.
const OK: u32 = 0;

/// The index of each case of `ConversionError` a `parse` row answers, in its
/// declaration: `outOfRange`, `invalidFormat`, `unrepresentable`.
const OUT_OF_RANGE: u32 = 0;
const INVALID_FORMAT: u32 = 1;

impl Context<'_> {
    /// Runs the compiler row `row` over the borrowed slots `operands` of the
    /// top frame and writes its result to `dst`. The operands stay full.
    /// `origin` is the ordinal of the call in the program's origin table, `0`
    /// for none: an assertion that does not hold records it.
    ///
    /// A row whose work grows with its operands charges that work as quota,
    /// once it has completed: `fs.validNames` charges one unit for each name
    /// and one for each character of a name.
    ///
    /// # Errors
    ///
    /// [`Halt::Failed`] for an assertion that does not hold. A trap for a slot
    /// outside the frame, and the trap of a toolchain defect for what
    /// verification and the checker rule out: a row outside [`INTRINSICS`], an
    /// operand count that is not the row's, an operand that is not a value of
    /// the row's parameter type, and an operand of `assert.equal` the walk
    /// cannot read.
    pub fn intrinsic(
        &mut self,
        row: CompilerIntrinsic,
        operands: &[u32],
        dst: u32,
        origin: u32,
    ) -> Result<(), Halt> {
        if !INTRINSICS.contains(&row) {
            return Err(self.trap(Trap::InvalidCheckedProgram, 0));
        }
        let result = match (row, operands) {
            (
                CompilerIntrinsic::AssertTrue | CompilerIntrinsic::AssertFalse,
                [condition],
            ) => {
                let condition = self.slot(*condition)?;
                let wanted = u64::from(row == CompilerIntrinsic::AssertTrue);
                if condition.class != vibra_ir::arena::class::I32 || condition.bits > 1
                {
                    return Err(self.trap(Trap::InvalidCheckedProgram, 0));
                }
                if condition.bits != wanted {
                    return Err(self.fail(Failure {
                        row,
                        origin,
                        operands: None,
                    }));
                }
                Cell::i32(0)
            }
            (CompilerIntrinsic::AssertEqual, [expected, actual]) => {
                let expected = self.slot(*expected)?;
                let actual = self.slot(*actual)?;
                let trees =
                    walk(self.store(), expected, NODE_LIMIT).and_then(|expected| {
                        Ok((expected, walk(self.store(), actual, NODE_LIMIT)?))
                    });
                let Ok((expected, actual)) = trees else {
                    return Err(self.trap(Trap::InvalidCheckedProgram, 0));
                };
                // An operand that holds a function, a plan or a grant cannot
                // be observed: the comparison fails whatever the trees say,
                // and the reader of the report names the observation error
                // (`docs/spec/06-runtime.md`, "Test assertions").
                let sealed = |tree: &Tree| {
                    tree.nodes()
                        .iter()
                        .any(|node| matches!(node, Node::Opaque { .. }))
                };
                if expected != actual || sealed(&expected) || sealed(&actual) {
                    return Err(self.fail(Failure {
                        row,
                        origin,
                        operands: Some((expected, actual)),
                    }));
                }
                Cell::i32(0)
            }
            (
                CompilerIntrinsic::GrantLimit
                | CompilerIntrinsic::GrantRestrict
                | CompilerIntrinsic::GrantSub,
                [grant, operand],
            ) => {
                self.slot(dst)?;
                let receiver = self.slot(*grant)?;
                let operand = self.slot(*operand)?;
                self.narrow_grant(row, receiver, operand, origin)?
            }
            (CompilerIntrinsic::FsValidNames, [list]) => {
                let list = self.slot(*list)?;
                let read = names_of(self.store(), list);
                let names = self.check(read)?;
                let valid = names::valid_names(&names);
                self.add_charge(work(&names));
                Cell::i32(u32::from(valid))
            }
            (CompilerIntrinsic::Convert(source, target), [slot]) => {
                self.slot(dst)?; // Validate before allocating a Result.
                let value = arith::decode(self.slot(*slot)?, source)
                    .ok_or_else(|| self.trap(Trap::InvalidCheckedProgram, 0))?;
                let (low, high) = target.range();
                let converted = if (low..=high).contains(&value) {
                    Ok(arith::encode(target, value)
                        .ok_or_else(|| self.trap(Trap::InvalidCheckedProgram, 0))?)
                } else {
                    Err(0) // ConversionError.outOfRange
                };
                if CompilerIntrinsic::conversion_is_total(source, target) {
                    converted.map_err(|_| self.trap(Trap::InvalidCheckedProgram, 0))?
                } else {
                    let built = owned_result(self.store(), converted);
                    self.check(built)?
                }
            }
            (CompilerIntrinsic::CharToU32, [value]) => {
                let value = self.slot(*value)?;
                Cell::i32(
                    scalar_of(value)
                        .ok_or_else(|| self.trap(Trap::InvalidCheckedProgram, 0))?,
                )
            }
            (CompilerIntrinsic::CharFromU32, [scalar]) => {
                // Validate the destination before allocating an `Option`.
                self.slot(dst)?;
                let scalar = self.slot(*scalar)?;
                let value = arith::decode(scalar, IntegerType::U32)
                    .and_then(|value| u32::try_from(value).ok())
                    .ok_or_else(|| self.trap(Trap::InvalidCheckedProgram, 0))?;
                // `char::from_u32` refuses exactly a surrogate and a value
                // above U+10FFFF, before any scalar is made.
                let character = char::from_u32(value).map(|c| Cell::i32(u32::from(c)));
                let built = option_of(self.store(), character);
                self.check(built)?
            }
            (
                CompilerIntrinsic::Integer(_, IntegerOp::ToStr)
                | CompilerIntrinsic::Float(_, FloatOp::ToStr),
                [value],
            ) => {
                // Validate the destination before allocating the text.
                self.slot(dst)?;
                let value = self.slot(*value)?;
                self.render(row, value)?
            }
            (
                CompilerIntrinsic::Integer(_, IntegerOp::Parse)
                | CompilerIntrinsic::Float(_, FloatOp::Parse),
                [text],
            ) => {
                // Validate the destination before allocating a `Result`.
                self.slot(dst)?;
                let text = self.slot(*text)?;
                self.parse(row, text)?
            }
            (CompilerIntrinsic::Integer(integer, op), operands) => {
                // Validate the destination before allocating an owned result.
                self.slot(dst)?;
                self.integer(integer, op, operands)?
            }
            (CompilerIntrinsic::Float(float, op), operands) => {
                // Validate the destination before allocating an `Ordering`.
                self.slot(dst)?;
                let mut cells = Vec::with_capacity(operands.len());
                for slot in operands {
                    cells.push(self.slot(*slot)?);
                }
                match float::apply(float, op, &cells) {
                    Some(float::Answer::Value(cell)) => cell,
                    Some(float::Answer::Bool(equal)) => Cell::i32(u32::from(equal)),
                    Some(float::Answer::Order(order)) => {
                        let case = match order {
                            std::cmp::Ordering::Less => LESS,
                            std::cmp::Ordering::Equal => EQUAL,
                            std::cmp::Ordering::Greater => GREATER,
                        };
                        let built =
                            self.store().alloc(kind::VARIANT, STRIDE_CELLS, 0, case);
                        Cell::reference(self.check(built)?)
                    }
                    None => return Err(self.trap(Trap::InvalidCheckedProgram, 0)),
                }
            }
            (CompilerIntrinsic::ListLength, [list]) => {
                let list = self.slot(*list)?;
                let read =
                    list_of(self.store(), list).and_then(|list| self.store().len(list));
                Cell::i64(u64::from(self.check(read)?))
            }
            (
                CompilerIntrinsic::ListAppend
                | CompilerIntrinsic::ListConcat
                | CompilerIntrinsic::ListSlice
                | CompilerIntrinsic::BytesConcat
                | CompilerIntrinsic::BytesEqual
                | CompilerIntrinsic::BytesFromList
                | CompilerIntrinsic::BytesLength
                | CompilerIntrinsic::BytesSlice
                | CompilerIntrinsic::BytesToList
                | CompilerIntrinsic::DictEntries
                | CompilerIntrinsic::StrConcat
                | CompilerIntrinsic::StrLength
                | CompilerIntrinsic::StrSlice
                | CompilerIntrinsic::StrToChars
                | CompilerIntrinsic::StrFromChars
                | CompilerIntrinsic::StrToUtf8
                | CompilerIntrinsic::StrFromUtf8,
                operands,
            ) => {
                // Validate the destination before allocating an owned result.
                self.slot(dst)?;
                self.sequence(row, operands)?
            }
            (CompilerIntrinsic::ListNext | CompilerIntrinsic::DictNext, [source]) => {
                // Validate the destination before allocating a step.
                self.slot(dst)?;
                let source = self.slot(*source)?;
                self.step(row, source)?
            }
            (CompilerIntrinsic::StrEqual, [left, right]) => {
                let (left, right) = (self.slot(*left)?, self.slot(*right)?);
                let read = text_pair(self.store(), left, right);
                let (parameters, units) = self.check(read)?;
                let native = row
                    .native_import()
                    .ok_or_else(|| self.trap(Trap::InvalidCheckedProgram, 0))?;
                let same = self.native(&native, &parameters, None)?;
                // A long primitive charges its work once it completed: one
                // unit for each character the shorter text holds.
                self.add_charge(u64::from(units));
                match same {
                    0 | 1 => Cell::i32(u32::from(same == 1)),
                    _ => return Err(self.trap(Trap::InvalidCheckedProgram, 0)),
                }
            }
            _ => return Err(self.trap(Trap::InvalidCheckedProgram, 0)),
        };
        self.set_slot(dst, result)
    }

    /// The integer row `op` at `integer` over the borrowed slots
    /// `operands`, which [`INTRINSICS`] lists.
    fn integer(
        &mut self,
        integer: IntegerType,
        op: IntegerOp,
        operands: &[u32],
    ) -> Result<Cell, Halt> {
        let binary = match op {
            IntegerOp::Add => Some(IntOp::Add),
            IntegerOp::Sub => Some(IntOp::Sub),
            IntegerOp::Mul => Some(IntOp::Mul),
            IntegerOp::ShiftLeft => Some(IntOp::ShiftLeft),
            IntegerOp::ShiftRight => Some(IntOp::ShiftRight),
            IntegerOp::Equal => Some(IntOp::Equal),
            _ => None,
        };
        let answer = match (op, operands) {
            (_, [left, right]) if binary.is_some() => {
                let left = self.slot(*left)?;
                let right = self.slot(*right)?;
                binary.and_then(|op| arith::apply(op, integer, left, right))
            }
            // `neg` is `0 - value`, which saturates the signed minimum to the
            // maximum (06 "Integer operations").
            (IntegerOp::Neg, [value]) => {
                let value = self.slot(*value)?;
                let zero = if integer.bits() == 64 {
                    Cell::i64(0)
                } else {
                    Cell::i32(0)
                };
                arith::apply(IntOp::Sub, integer, zero, value)
            }
            (IntegerOp::Compare, [left, right]) => {
                let left = self.slot(*left)?;
                let right = self.slot(*right)?;
                let less = arith::apply(IntOp::Less, integer, left, right);
                let equal = arith::apply(IntOp::Equal, integer, left, right);
                match (less, equal) {
                    (Some(less), Some(equal)) => {
                        let case = if less.bits == 1 {
                            LESS
                        } else if equal.bits == 1 {
                            EQUAL
                        } else {
                            GREATER
                        };
                        let built =
                            self.store().alloc(kind::VARIANT, STRIDE_CELLS, 0, case);
                        let value = self.check(built)?;
                        return Ok(Cell::reference(value));
                    }
                    _ => None,
                }
            }
            (_, [left, rest @ ..]) if rest.len() <= 1 => {
                let left = self.slot(*left)?;
                let right = rest.first().map(|slot| self.slot(*slot)).transpose()?;
                if let Some(outcome) = arith::checked(op, integer, left, right) {
                    let built = owned_result(
                        self.store(),
                        outcome.map_err(|error| error as u32),
                    );
                    return self.check(built);
                }
                None
            }
            _ => None,
        };
        match answer {
            Some(cell) => Ok(cell),
            None => Err(self.trap(Trap::InvalidCheckedProgram, 0)),
        }
    }

    /// List, dictionary and byte operations over the borrowed slots
    /// `operands`, through the native routine of `row`: measured, allocated,
    /// then filled.
    fn sequence(
        &mut self,
        row: CompilerIntrinsic,
        operands: &[u32],
    ) -> Result<Cell, Halt> {
        let Some(native) = row.native_import() else {
            return Err(self.trap(Trap::InvalidCheckedProgram, 0));
        };
        let mut cells = Vec::with_capacity(operands.len());
        for slot in operands {
            cells.push(self.slot(*slot)?);
        }
        let parameters = self.sequence_parameters(row, &cells);
        let parameters = self.check(parameters)?;
        // A decoding reads every byte of its operand, whether or not they are
        // UTF-8; every other row's work is what it builds.
        let read = match (row, cells.first()) {
            (CompilerIntrinsic::StrFromUtf8, Some(bytes)) => {
                let object = bytes
                    .as_ref()
                    .ok_or_else(|| self.trap(Trap::InvalidCheckedProgram, 0))?;
                let len = self.store().len(object);
                self.check(len)?
            }
            _ => 0,
        };
        if matches!(
            row,
            CompilerIntrinsic::BytesLength
                | CompilerIntrinsic::BytesEqual
                | CompilerIntrinsic::StrLength
        ) {
            let answer = vibra_native::arena::call(
                &native,
                self.store().native_memory(),
                &parameters,
            )
            .map_err(|_| self.trap(Trap::InvalidCheckedProgram, 0))?;
            if row == CompilerIntrinsic::BytesEqual {
                let mut work = u32::MAX;
                for cell in cells {
                    let object = cell
                        .as_ref()
                        .ok_or_else(|| self.trap(Trap::InvalidCheckedProgram, 0))?;
                    let len = self.store().len(object);
                    work = work.min(self.check(len)?);
                }
                self.add_charge(u64::from(work));
                return Ok(Cell::i32(u32::from(answer != 0)));
            }
            return Ok(Cell::i64(answer.cast_unsigned()));
        }
        let measured = self.native(&native, &parameters, None)?;
        // Only a slice and a decoding have no object to build: a slice for
        // bounds that name no range of its sequence, and a decoding for bytes
        // that are no UTF-8, which nothing was written for.
        let built = match (row, measured) {
            (
                CompilerIntrinsic::ListSlice
                | CompilerIntrinsic::BytesSlice
                | CompilerIntrinsic::StrSlice,
                -1,
            ) => {
                let none = self.store().alloc(kind::VARIANT, STRIDE_CELLS, 0, NONE);
                return Ok(Cell::reference(self.check(none)?));
            }
            (CompilerIntrinsic::StrFromUtf8, -1) => {
                let failed = owned_result(self.store(), Err(INVALID_FORMAT));
                let failed = self.check(failed)?;
                self.add_charge(u64::from(read));
                return Ok(failed);
            }
            (_, measured) => u32::try_from(measured).map_err(|_| StoreError::Exhausted),
        };
        let len = self.check(built)?;
        let (kind, stride) = match row {
            CompilerIntrinsic::BytesConcat
            | CompilerIntrinsic::BytesSlice
            | CompilerIntrinsic::BytesFromList
            | CompilerIntrinsic::StrToUtf8 => (kind::BYTES, STRIDE_BYTES),
            CompilerIntrinsic::StrConcat
            | CompilerIntrinsic::StrSlice
            | CompilerIntrinsic::StrFromChars
            | CompilerIntrinsic::StrFromUtf8 => (kind::STR, STRIDE_CHARS),
            _ => (kind::LIST, STRIDE_CELLS),
        };
        let list = self.store().alloc(kind, stride, len, 0);
        let list = self.check(list)?;
        // The `some` that holds a slice, and the `ok` that holds a decoded
        // text, is allocated before anything is filled: a store that cannot
        // hold it leaves every count as it was.
        let holder = match row {
            CompilerIntrinsic::ListSlice
            | CompilerIntrinsic::BytesSlice
            | CompilerIntrinsic::StrSlice => Some(SOME),
            CompilerIntrinsic::StrFromUtf8 => Some(OK),
            _ => None,
        };
        let some = if let Some(case) = holder {
            match self.store().alloc(kind::VARIANT, STRIDE_CELLS, 1, case) {
                Ok(some) => Some(some),
                Err(error) => {
                    let released = self.store().release(list);
                    self.check(released)?;
                    return self.check(Err(error));
                }
            }
        } else {
            None
        };
        let filled = self.native(&native, &parameters, Some(list))?;
        if filled != measured {
            return Err(self.trap(Trap::InvalidCheckedProgram, 0));
        }
        self.add_charge(u64::from(len.max(read)));
        let Some(some) = some else {
            return Ok(Cell::reference(list));
        };
        let held = self.store().set_cell(some, 0, Cell::reference(list));
        self.check(held)?;
        Ok(Cell::reference(some))
    }

    /// The parameters of the native routine of the sequence row `row` over the
    /// operand cells `cells`, each widened to an `i64`, without the
    /// destination.
    fn sequence_parameters(
        &mut self,
        row: CompilerIntrinsic,
        cells: &[Cell],
    ) -> Result<Vec<i64>, StoreError> {
        let store = self.store();
        let at = |cell: Cell| list_of(store, cell).map(|list| i64::from(list.offset()));
        let bytes = |cell: Cell| {
            let object = cell.as_ref().ok_or(StoreError::Fault)?;
            if store.kind(object)? != kind::BYTES {
                return Err(StoreError::Fault);
            }
            Ok(i64::from(object.offset()))
        };
        let text = |cell: Cell| {
            let object = cell.as_ref().ok_or(StoreError::Fault)?;
            if store.kind(object)? != kind::STR {
                return Err(StoreError::Fault);
            }
            Ok(i64::from(object.offset()))
        };
        let bound = |cell: Cell| {
            if cell.class == vibra_ir::arena::class::I64 {
                Ok(cell.bits.cast_signed())
            } else {
                Err(StoreError::Fault)
            }
        };
        match (row, cells) {
            (CompilerIntrinsic::BytesFromList, [cell]) => {
                let list = list_of(store, *cell)?;
                // The native narrowing adapter assumes checked U8 cells.
                for index in 0..store.len(list)? {
                    let item = store.cell(list, index)?;
                    if item.class != vibra_ir::arena::class::I32
                        || u8::try_from(item.bits).is_err()
                    {
                        return Err(StoreError::Fault);
                    }
                }
                Ok(vec![i64::from(list.offset())])
            }
            (
                CompilerIntrinsic::BytesToList | CompilerIntrinsic::BytesLength,
                [value],
            ) => Ok(vec![bytes(*value)?]),
            (
                CompilerIntrinsic::BytesConcat | CompilerIntrinsic::BytesEqual,
                [a, b],
            ) => Ok(vec![bytes(*a)?, bytes(*b)?]),
            (CompilerIntrinsic::BytesSlice, [value, start, end]) => {
                Ok(vec![bytes(*value)?, bound(*start)?, bound(*end)?])
            }
            (CompilerIntrinsic::ListAppend, [list, item]) => {
                if item.class == vibra_ir::arena::class::TYPE {
                    return Err(StoreError::Fault);
                }
                Ok(vec![
                    at(*list)?,
                    item.bits.cast_signed(),
                    i64::from(item.class),
                ])
            }
            (CompilerIntrinsic::ListConcat, [first, second]) => {
                Ok(vec![at(*first)?, at(*second)?])
            }
            (CompilerIntrinsic::DictEntries, [dict]) => Ok(vec![at(*dict)?]),
            (CompilerIntrinsic::StrFromChars, [cell]) => {
                let list = list_of(store, *cell)?;
                // A `Str` holds Unicode scalar values only: each element is
                // checked before any text is made.
                for index in 0..store.len(list)? {
                    if scalar_of(store.cell(list, index)?).is_none() {
                        return Err(StoreError::Fault);
                    }
                }
                Ok(vec![i64::from(list.offset())])
            }
            (CompilerIntrinsic::StrLength | CompilerIntrinsic::StrToUtf8, [value]) => {
                Ok(vec![text(*value)?])
            }
            // An atom is its one canonical text: the structural order of
            // atoms reads it as its scalars.
            (CompilerIntrinsic::StrToChars, [value]) => {
                let object = value.as_ref().ok_or(StoreError::Fault)?;
                if !matches!(store.kind(object)?, kind::STR | kind::ATOM) {
                    return Err(StoreError::Fault);
                }
                Ok(vec![i64::from(object.offset())])
            }
            (CompilerIntrinsic::StrFromUtf8, [value]) => Ok(vec![bytes(*value)?]),
            (CompilerIntrinsic::StrConcat, [a, b]) => Ok(vec![text(*a)?, text(*b)?]),
            (CompilerIntrinsic::StrSlice, [value, start, end]) => {
                Ok(vec![text(*value)?, bound(*start)?, bound(*end)?])
            }
            (CompilerIntrinsic::ListSlice, [list, start, end]) => {
                Ok(vec![at(*list)?, bound(*start)?, bound(*end)?])
            }
            _ => Err(StoreError::Fault),
        }
    }

    /// `list.next` and `dict.next` over the sequence in `source`, which stays
    /// borrowed: `none` when it is empty, or `some` of its first element and
    /// the list of the others. A store that cannot hold every object of the
    /// step is the memory host event and leaves every count as it was.
    fn step(&mut self, row: CompilerIntrinsic, source: Cell) -> Result<Cell, Halt> {
        let read = list_of(self.store(), source)
            .and_then(|list| Ok((list, self.store().len(list)?)));
        let (list, len) = self.check(read)?;
        let Some(rest) = len.checked_sub(1) else {
            let none = option_of(self.store(), None);
            return self.check(none);
        };
        let read = first_of(self.store(), row, list);
        let item = self.check(read)?;
        // The remainder is the slice from the second element to the end.
        let Some(native) = CompilerIntrinsic::ListSlice.native_import() else {
            return Err(self.trap(Trap::InvalidCheckedProgram, 0));
        };
        let parameters = [i64::from(list.offset()), 1, i64::from(len)];
        let objects = step_objects(self.store(), rest);
        let (some, pair, remainder) = self.check(objects)?;
        let filled = self.native(&native, &parameters, Some(remainder))?;
        if filled != i64::from(rest) {
            return Err(self.trap(Trap::InvalidCheckedProgram, 0));
        }
        let store = self.store();
        let held = store
            .dup_cell(item)
            .and_then(|()| store.set_cell(pair, 0, item))
            .and_then(|()| store.set_cell(pair, 1, Cell::reference(remainder)))
            .and_then(|()| store.set_cell(some, 0, Cell::reference(pair)));
        self.check(held)?;
        self.add_charge(u64::from(rest));
        Ok(Cell::reference(some))
    }

    /// `toStr` of an integer or float `row` over the number in `value`,
    /// through the native routine of the row: measured, allocated as a `Str`
    /// of that length, then filled. A store that cannot hold the text is the
    /// memory host event, with nothing allocated. The text's length is
    /// charged once it is built.
    fn render(&mut self, row: CompilerIntrinsic, value: Cell) -> Result<Cell, Halt> {
        let fits = match row {
            CompilerIntrinsic::Integer(integer, _) => {
                arith::decode(value, integer).is_some()
            }
            CompilerIntrinsic::Float(FloatType::F32, _) => {
                value.class == float::class_of(FloatType::F32)
                    && u32::try_from(value.bits).is_ok()
            }
            CompilerIntrinsic::Float(FloatType::F64, _) => {
                value.class == float::class_of(FloatType::F64)
            }
            _ => false,
        };
        let native = row.native_import().filter(|_| fits);
        let Some(native) = native else {
            return Err(self.trap(Trap::InvalidCheckedProgram, 0));
        };
        let parameters = [value.bits.cast_signed()];
        let measured = self.native(&native, &parameters, None)?;
        let len = u32::try_from(measured).map_err(|_| StoreError::Exhausted);
        let len = self.check(len)?;
        let text = self.store().alloc(kind::STR, STRIDE_CHARS, len, 0);
        let text = self.check(text)?;
        let filled = self.native(&native, &parameters, Some(text))?;
        if filled != measured {
            let released = self.store().release(text);
            self.check(released)?;
            return Err(self.trap(Trap::InvalidCheckedProgram, 0));
        }
        self.add_charge(u64::from(len));
        Ok(Cell::reference(text))
    }

    /// `parse` of an integer or float `row` over the `Str` in `text`: the
    /// `Result` of the row, `ok` with the number or `err` with
    /// `invalidFormat` for text outside the grammar and `outOfRange` for a
    /// well-formed value outside the type. The text's length is charged once
    /// the row completed; a store that cannot hold the `Result` is the memory
    /// host event and leaves every count as it was.
    fn parse(&mut self, row: CompilerIntrinsic, text: Cell) -> Result<Cell, Halt> {
        let read = text_of(self.store(), text);
        let scalars = self.check(read)?;
        let source = Scalars(&scalars);
        let parsed = match row {
            CompilerIntrinsic::Integer(integer, _) => {
                match vibra_native::number::parse_integer(integer, &source) {
                    Parsed::Value(value) => {
                        Parsed::Value(arith::encode(integer, value))
                    }
                    Parsed::InvalidFormat => Parsed::InvalidFormat,
                    Parsed::OutOfRange => Parsed::OutOfRange,
                }
            }
            CompilerIntrinsic::Float(float, _) => {
                match vibra_native::number::parse_float(float, &source) {
                    Parsed::Value(bits) => Parsed::Value(Some(Cell {
                        class: float::class_of(float),
                        bits,
                    })),
                    Parsed::InvalidFormat => Parsed::InvalidFormat,
                    Parsed::OutOfRange => Parsed::OutOfRange,
                }
            }
            _ => return Err(self.trap(Trap::InvalidCheckedProgram, 0)),
        };
        let outcome = match parsed {
            Parsed::Value(Some(cell)) => Ok(cell),
            Parsed::Value(None) => {
                return Err(self.trap(Trap::InvalidCheckedProgram, 0));
            }
            Parsed::InvalidFormat => Err(INVALID_FORMAT),
            Parsed::OutOfRange => Err(OUT_OF_RANGE),
        };
        let built = owned_result(self.store(), outcome);
        let result = self.check(built)?;
        self.add_charge(u64::try_from(scalars.len()).unwrap_or(u64::MAX));
        Ok(result)
    }

    /// Runs the native routine `row` over the store's bytes with
    /// `parameters`, and `into` as its destination, or none to measure.
    fn native(
        &mut self,
        row: &vibra_ir::external::NativeRow,
        parameters: &[i64],
        into: Option<Ref>,
    ) -> Result<i64, Halt> {
        let mut scalars = parameters.to_vec();
        scalars.push(into.map_or(0, |list| i64::from(list.offset())));
        let answer =
            vibra_native::arena::call(row, self.store().native_memory(), &scalars);
        answer.map_err(|_| self.trap(Trap::InvalidCheckedProgram, 0))
    }
}

/// The offsets of the two text objects `left` and `right` refer to, which are
/// of one kind: two `Str`, or two atoms, whose identity is their one
/// canonical text.
/// With them, the length of the shorter.
fn text_pair(
    store: &Store,
    left: Cell,
    right: Cell,
) -> Result<(Vec<i64>, u32), StoreError> {
    let left = left.as_ref().ok_or(StoreError::Fault)?;
    let right = right.as_ref().ok_or(StoreError::Fault)?;
    let kind = store.kind(left)?;
    if !matches!(kind, kind::STR | kind::ATOM) || store.kind(right)? != kind {
        return Err(StoreError::Fault);
    }
    let units = store.len(left)?.min(store.len(right)?);
    Ok((
        vec![i64::from(left.offset()), i64::from(right.offset())],
        units,
    ))
}

/// The Unicode scalar value a `Char` cell holds: an `I32` cell whose bits are
/// a scalar, neither a surrogate nor above U+10FFFF.
fn scalar_of(cell: Cell) -> Option<u32> {
    if cell.class != vibra_ir::arena::class::I32 {
        return None;
    }
    let value = u32::try_from(cell.bits).ok()?;
    char::from_u32(value).map(u32::from)
}

/// `Option.some(value)` or `Option.none()`, in library declaration order.
fn option_of(store: &mut Store, value: Option<Cell>) -> Result<Cell, StoreError> {
    let Some(value) = value else {
        return Ok(Cell::reference(store.alloc(
            kind::VARIANT,
            STRIDE_CELLS,
            0,
            NONE,
        )?));
    };
    let some = store.alloc(kind::VARIANT, STRIDE_CELLS, 1, SOME)?;
    if let Err(failure) = store.set_cell(some, 0, value) {
        store.release(some)?;
        return Err(failure);
    }
    Ok(Cell::reference(some))
}

/// The first element of the nonempty `list`, which for `dict.next` is an
/// entry: a tuple of a key and a value.
fn first_of(
    store: &Store,
    row: CompilerIntrinsic,
    list: Ref,
) -> Result<Cell, StoreError> {
    let item = store.cell(list, 0)?;
    if row == CompilerIntrinsic::DictNext {
        let entry = item.as_ref().ok_or(StoreError::Fault)?;
        if store.kind(entry)? != kind::TUPLE || store.len(entry)? != 2 {
            return Err(StoreError::Fault);
        }
    }
    Ok(item)
}

/// The three empty objects of a step whose remainder has `rest` elements: the
/// `some`, its pair and the remainder. When one cannot be allocated, the ones
/// before it are released.
fn step_objects(store: &mut Store, rest: u32) -> Result<(Ref, Ref, Ref), StoreError> {
    let some = store.alloc(kind::VARIANT, STRIDE_CELLS, 1, SOME)?;
    let pair = match store.alloc(kind::TUPLE, STRIDE_CELLS, 2, 0) {
        Ok(pair) => pair,
        Err(failure) => {
            store.release(some)?;
            return Err(failure);
        }
    };
    match store.alloc(kind::LIST, STRIDE_CELLS, rest, 0) {
        Ok(remainder) => Ok((some, pair, remainder)),
        Err(failure) => {
            store.release(pair)?;
            store.release(some)?;
            Err(failure)
        }
    }
}

/// The scalars of the `Str` a cell refers to.
fn text_of(store: &Store, text: Cell) -> Result<Vec<u32>, StoreError> {
    let text = text.as_ref().ok_or(StoreError::Fault)?;
    if store.kind(text)? != kind::STR {
        return Err(StoreError::Fault);
    }
    Ok(store.text(text)?.chars().map(u32::from).collect())
}

/// The scalars of a stored `Str`, read as the [`vibra_native::Source`] the
/// number rows take.
struct Scalars<'a>(&'a [u32]);

impl vibra_native::Source for Scalars<'_> {
    type Unit = u32;
    type Iter<'a>
        = std::iter::Copied<std::slice::Iter<'a, u32>>
    where
        Self: 'a;

    fn len(&self) -> u64 {
        u64::try_from(self.0.len()).unwrap_or(u64::MAX)
    }

    fn range(&self, from: u64, to: u64) -> Self::Iter<'_> {
        let from = usize::try_from(from).unwrap_or(usize::MAX);
        let to = usize::try_from(to).unwrap_or(usize::MAX);
        self.0.get(from..to).unwrap_or(&[]).iter().copied()
    }
}

/// The list a cell refers to.
fn list_of(store: &Store, list: Cell) -> Result<Ref, StoreError> {
    let list = list.as_ref().ok_or(StoreError::Fault)?;
    if store.kind(list)? != kind::LIST {
        return Err(StoreError::Fault);
    }
    Ok(list)
}

/// Result.ok(value) or Result.err(error), in library declaration order.
/// Until set_cell transfers ownership, each allocation belongs to this call.
pub(crate) fn owned_result(
    store: &mut Store,
    outcome: Result<Cell, u32>,
) -> Result<Cell, StoreError> {
    let outer = match store.alloc(
        kind::VARIANT,
        STRIDE_CELLS,
        1,
        u32::from(outcome.is_err()),
    ) {
        Ok(value) => value,
        Err(error) => {
            if let Ok(value) = outcome {
                store.drop_cell(value)?;
            }
            return Err(error);
        }
    };
    let payload = match outcome {
        Ok(value) => value,
        Err(error) => match store.alloc(kind::VARIANT, STRIDE_CELLS, 0, error) {
            Ok(inner) => Cell::reference(inner),
            Err(failure) => {
                store.release(outer)?;
                return Err(failure);
            }
        },
    };
    if let Err(failure) = store.set_cell(outer, 0, payload) {
        store.drop_cell(payload)?;
        store.release(outer)?;
        return Err(failure);
    }
    Ok(Cell::reference(outer))
}

/// The strings of the `List(Str)` in `list`, in order.
pub(crate) fn names_of(store: &Store, list: Cell) -> Result<Vec<String>, StoreError> {
    let list = list.as_ref().ok_or(StoreError::Fault)?;
    if store.kind(list)? != kind::LIST {
        return Err(StoreError::Fault);
    }
    (0..store.len(list)?)
        .map(|index| {
            let name = store.cell(list, index)?.as_ref().ok_or(StoreError::Fault)?;
            if store.kind(name)? != kind::STR {
                return Err(StoreError::Fault);
            }
            store.text(name)
        })
        .collect()
}

/// The quota `fs.validNames` charges for `names`: one unit for each name and
/// one for each of its characters.
fn work(names: &[String]) -> u64 {
    names.iter().fold(0_u64, |units, name| {
        let chars = u64::try_from(name.chars().count()).unwrap_or(u64::MAX);
        units.saturating_add(1).saturating_add(chars)
    })
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::indexing_slicing,
        clippy::panic,
        clippy::unwrap_used,
        clippy::expect_used
    )]

    use vibra_ir::Value;
    use vibra_ir::arena::class;
    use vibra_ir::authority::{
        GrantToken, HostCompletion, HostContext, HostFault, HostRequest, Issued,
        NarrowRequest, Narrowed, Receipt,
    };
    use vibra_ir::external::Outcome;
    use vibra_ir::external::host::TestWorldOp;

    use super::*;

    /// A host that grants nothing and counts what it is asked.
    #[derive(Default)]
    struct Refusing {
        requests: u32,
    }

    impl Refusing {
        fn fault<T>(&mut self) -> Result<T, HostFault> {
            self.requests += 1;
            Err(HostFault::InvalidHostValue(
                "a compiler row has no host".to_owned(),
            ))
        }
    }

    impl HostContext for Refusing {
        fn host(&mut self, _: HostRequest<'_>) -> Result<HostCompletion, HostFault> {
            self.fault()
        }

        fn commit(&mut self, _: Receipt) -> Result<(), HostFault> {
            self.fault()
        }

        fn narrow(&mut self, _: NarrowRequest<'_>) -> Result<Narrowed, HostFault> {
            self.fault()
        }

        fn test_world(
            &mut self,
            _: TestWorldOp,
            _: GrantToken,
            _: &[Value],
            _: u64,
        ) -> Result<Issued, HostFault> {
            self.fault()
        }
    }

    const LIMIT: u64 = 1024 * 1024;
    /// The slots of the one frame each test runs in.
    const SLOTS: u32 = 40;
    /// The slot a row's result is written to.
    const DST: u32 = SLOTS - 1;
    const VALID_NAMES: CompilerIntrinsic = CompilerIntrinsic::FsValidNames;
    const U8_EQUAL: CompilerIntrinsic =
        CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::Equal);
    const DEFECT: crate::Trap = crate::Trap {
        trap: Trap::InvalidCheckedProgram,
        origin: 0,
    };

    /// Runs `body` in a context that has one frame of [`SLOTS`] empty slots,
    /// and checks that the context asked nothing of its host.
    fn in_frame<T>(body: impl FnOnce(&mut Context<'_>) -> T) -> T {
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        ctx.enter(0, SLOTS).unwrap();
        let answer = body(&mut ctx);
        assert_eq!(host.requests, 0, "a compiler row has no host operation");
        answer
    }

    /// Builds the `List(Str)` of `names` in slot `0`, through slots `1..`.
    fn list(ctx: &mut Context<'_>, names: &[&str]) {
        let mut cells = Vec::new();
        for (slot, name) in (1_u32..).zip(names) {
            ctx.constant_text(slot, kind::STR, name).unwrap();
            cells.push(slot);
        }
        ctx.build(0, kind::LIST, 0, &cells).unwrap();
    }

    /// The answer of `fs.validNames` over `names`, and the quota it charged.
    fn valid_names(names: &[&str]) -> (Cell, u64) {
        in_frame(|ctx| {
            list(ctx, names);
            let before = ctx.slot(0).unwrap();
            ctx.intrinsic(VALID_NAMES, &[0], DST, 0).unwrap();
            assert_eq!(ctx.slot(0).unwrap(), before, "the operand is borrowed");
            assert_eq!(ctx.trap_record(), None);
            (ctx.slot(DST).unwrap(), ctx.take_charge())
        })
    }

    /// The answer of `u8.equal` over two `U8` values.
    fn u8_equal(left: u8, right: u8) -> Cell {
        in_frame(|ctx| {
            ctx.scalar(0, class::I32, u64::from(left)).unwrap();
            ctx.scalar(1, class::I32, u64::from(right)).unwrap();
            ctx.intrinsic(U8_EQUAL, &[0, 1], DST, 0).unwrap();
            assert_eq!(ctx.slot(0).unwrap(), Cell::i32(u32::from(left)));
            assert_eq!(ctx.slot(1).unwrap(), Cell::i32(u32::from(right)));
            assert_eq!(ctx.take_charge(), 0, "a comparison is not long work");
            ctx.slot(DST).unwrap()
        })
    }

    const TRUE: Cell = Cell::i32(1);
    const FALSE: Cell = Cell::i32(0);

    /// `docs/spec/03-effects.md`, "Filesystem policies": a name "is rejected
    /// if it is `.` or `..`, contains `/`, `\`, `:`, NUL, or a control
    /// character, ends in a dot or a space, or is a reserved device name",
    /// and is non-empty. The empty list is valid.
    #[test]
    fn valid_names_answers_the_profile_of_every_name() {
        for (names, valid) in [
            (&["src", "main.vib"][..], true),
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
            (&["nul.txt"], false),
            (&["src", "..", "main.vib"], false),
            (&["src", "main.vib", ""], false),
        ] {
            let expected = if valid { TRUE } else { FALSE };
            assert_eq!(valid_names(names).0, expected, "{names:?}");
        }
    }

    #[test]
    fn valid_names_charges_a_unit_for_each_name_and_each_character() {
        assert_eq!(valid_names(&[]).1, 0);
        assert_eq!(valid_names(&["ab", "c"]).1, 2 + 3);
        // A character is one unit whatever its encoded length.
        assert_eq!(valid_names(&["\u{e9}t\u{e9}"]).1, 1 + 3);
        // The work is the list's, whatever the answer.
        assert_eq!(valid_names(&["..", "abc"]), (FALSE, 2 + 5));
    }

    #[test]
    fn u8_equal_compares_two_bytes() {
        assert_eq!(u8_equal(0, 0), TRUE);
        assert_eq!(u8_equal(255, 255), TRUE);
        assert_eq!(u8_equal(0, 255), FALSE);
        assert_eq!(u8_equal(255, 0), FALSE);
        assert_eq!(u8_equal(7, 7), TRUE);
        assert_eq!(u8_equal(7, 8), FALSE);
    }

    /// The registry's own vectors of `u8.equal`, where it has any, agree.
    #[test]
    fn u8_equal_agrees_with_the_vectors_of_the_registry() {
        let mut compared = 0;
        for vector in U8_EQUAL.vectors() {
            let [Value::U8(left), Value::U8(right)] = vector.operands[..] else {
                panic!("a vector of `u8.equal` has two `U8` operands");
            };
            let expected = if vector.outcome == Outcome::Value(Value::bool(true)) {
                TRUE
            } else {
                assert_eq!(vector.outcome, Outcome::Value(Value::bool(false)));
                FALSE
            };
            assert_eq!(u8_equal(left, right), expected, "{left} and {right}");
            compared += 1;
        }
        assert!(compared > 0, "the registry has no vector of `u8.equal`");
    }

    const STR_EQUAL: CompilerIntrinsic = CompilerIntrinsic::StrEqual;

    /// The answer of `str.equal` over two text objects of `kind`, and the
    /// quota it charged. Both operands stay borrowed.
    fn text_equal(kind: u8, left: &str, right: &str) -> (Cell, u64) {
        in_frame(|ctx| {
            ctx.constant_text(0, kind, left).unwrap();
            ctx.constant_text(1, kind, right).unwrap();
            let before = (ctx.slot(0).unwrap(), ctx.slot(1).unwrap());
            ctx.intrinsic(STR_EQUAL, &[0, 1], DST, 0).unwrap();
            assert_eq!((ctx.slot(0).unwrap(), ctx.slot(1).unwrap()), before);
            assert_eq!(ctx.trap_record(), None);
            (ctx.slot(DST).unwrap(), ctx.take_charge())
        })
    }

    /// `docs/spec/06-runtime.md`, "Character, sequence and dictionary
    /// operations": two `Str` are equal when they hold the same scalar values,
    /// with no normalization. An atom is its one canonical text, so a literal
    /// pattern of an atom compares the same way.
    #[test]
    fn str_equal_compares_the_characters() {
        for kind in [kind::STR, kind::ATOM] {
            for (left, right, same) in [
                ("", "", true),
                ("a", "a", true),
                ("a", "b", false),
                ("a", "ab", false),
                ("ab", "a", false),
                ("", "a", false),
                ("\u{e9}", "\u{e9}", true),
                // A precomposed and a combining spelling are different texts.
                ("\u{e9}", "e\u{301}", false),
                ("\u{1f600}x", "\u{1f600}x", true),
                ("k.(1)", "k.(2)", false),
            ] {
                let expected = if same { TRUE } else { FALSE };
                assert_eq!(
                    text_equal(kind, left, right).0,
                    expected,
                    "{left:?} {right:?}"
                );
            }
        }
    }

    /// The work is one unit for each character of the shorter text, whatever
    /// the answer.
    #[test]
    fn str_equal_charges_the_shorter_text() {
        assert_eq!(text_equal(kind::STR, "", "abc").1, 0);
        assert_eq!(text_equal(kind::STR, "abc", "abd"), (FALSE, 3));
        assert_eq!(text_equal(kind::STR, "abcd", "ab"), (FALSE, 2));
        assert_eq!(text_equal(kind::ATOM, "\u{1f600}", "\u{1f600}"), (TRUE, 1));
    }

    /// The registry's own vectors of `str.equal` agree.
    #[test]
    fn str_equal_agrees_with_the_vectors_of_the_registry() {
        let mut compared = 0;
        for vector in STR_EQUAL.vectors() {
            let [Value::Str(left), Value::Str(right)] = &vector.operands[..] else {
                panic!("a vector of `str.equal` has two `Str` operands");
            };
            let Outcome::Value(Value::Variant { case, .. }) = &vector.outcome else {
                panic!("a vector of `str.equal` answers a `Bool`");
            };
            let expected = if case == "true" { TRUE } else { FALSE };
            assert_eq!(text_equal(kind::STR, left, right).0, expected);
            compared += 1;
        }
        assert!(compared > 0, "the registry has no vector of `str.equal`");
    }

    /// A `Str` beside an atom, a list, a scalar or an empty slot is no pair of
    /// one text type: the checker and the verifier rule it out.
    #[test]
    fn str_equal_over_other_values_is_a_toolchain_defect() {
        defect(
            "a `Str` and an atom",
            |ctx| {
                ctx.constant_text(0, kind::STR, "a").unwrap();
                ctx.constant_text(1, kind::ATOM, "a").unwrap();
            },
            STR_EQUAL,
            &[0, 1],
        );
        defect(
            "an atom and a `Str`",
            |ctx| {
                ctx.constant_text(0, kind::ATOM, "a").unwrap();
                ctx.constant_text(1, kind::STR, "a").unwrap();
            },
            STR_EQUAL,
            &[0, 1],
        );
        defect(
            "a list",
            |ctx| {
                ctx.constant_text(0, kind::STR, "a").unwrap();
                ctx.build(1, kind::LIST, 0, &[]).unwrap();
            },
            STR_EQUAL,
            &[0, 1],
        );
        defect(
            "a scalar",
            |ctx| {
                ctx.scalar(0, class::I32, 0).unwrap();
                ctx.constant_text(1, kind::STR, "a").unwrap();
            },
            STR_EQUAL,
            &[0, 1],
        );
        defect(
            "one operand",
            |ctx| ctx.constant_text(0, kind::STR, "a").unwrap(),
            STR_EQUAL,
            &[0],
        );
    }
    /// Runs `row` over `operands` in a frame `prepare` filled, and expects the
    /// trap of a toolchain defect, an empty destination, and no charge.
    fn defect(
        what: &str,
        prepare: impl FnOnce(&mut Context<'_>),
        row: CompilerIntrinsic,
        operands: &[u32],
    ) {
        in_frame(|ctx| {
            prepare(ctx);
            assert_eq!(
                ctx.intrinsic(row, operands, DST, 0),
                Err(Halt::Trap),
                "{what}"
            );
            assert_eq!(ctx.trap_record(), Some(DEFECT), "{what}");
            assert_eq!(ctx.slot(DST).unwrap(), Cell::EMPTY, "{what}");
            assert_eq!(ctx.take_charge(), 0, "{what}");
        });
    }

    #[test]
    fn an_operand_that_is_no_value_of_the_row_is_a_toolchain_defect() {
        defect(
            "a scalar for the list",
            |ctx| ctx.scalar(0, class::I32, 1).unwrap(),
            VALID_NAMES,
            &[0],
        );
        defect(
            "a `str` for the list",
            |ctx| ctx.constant_text(0, kind::STR, "a").unwrap(),
            VALID_NAMES,
            &[0],
        );
        defect(
            "a tuple for the list",
            |ctx| {
                ctx.constant_text(1, kind::STR, "a").unwrap();
                ctx.build(0, kind::TUPLE, 0, &[1]).unwrap();
            },
            VALID_NAMES,
            &[0],
        );
        defect(
            "a list of scalars",
            |ctx| {
                ctx.scalar(1, class::I32, 1).unwrap();
                ctx.build(0, kind::LIST, 0, &[1]).unwrap();
            },
            VALID_NAMES,
            &[0],
        );
        defect(
            "a list of atoms",
            |ctx| {
                ctx.constant_text(1, kind::ATOM, "a").unwrap();
                ctx.build(0, kind::LIST, 0, &[1]).unwrap();
            },
            VALID_NAMES,
            &[0],
        );
        defect(
            "a byte past 255",
            |ctx| {
                ctx.scalar(0, class::I32, 256).unwrap();
                ctx.scalar(1, class::I32, 0).unwrap();
            },
            U8_EQUAL,
            &[0, 1],
        );
        defect(
            "a 64-bit cell for a byte",
            |ctx| {
                ctx.scalar(0, class::I32, 0).unwrap();
                ctx.scalar(1, class::I64, 0).unwrap();
            },
            U8_EQUAL,
            &[0, 1],
        );
        defect(
            "a reference for a byte",
            |ctx| {
                ctx.constant_text(0, kind::STR, "a").unwrap();
                ctx.scalar(1, class::I32, 0).unwrap();
            },
            U8_EQUAL,
            &[0, 1],
        );
        for row in [ASSERT_TRUE, ASSERT_FALSE] {
            defect(
                "a scalar past `true` for a `Bool`",
                |ctx| ctx.scalar(0, class::I32, 2).unwrap(),
                row,
                &[0],
            );
            defect(
                "a 64-bit cell for a `Bool`",
                |ctx| ctx.scalar(0, class::I64, 1).unwrap(),
                row,
                &[0],
            );
            defect(
                "a reference for a `Bool`",
                |ctx| ctx.constant_text(0, kind::STR, "a").unwrap(),
                row,
                &[0],
            );
        }
    }

    /// The operand counts each row of [`INTRINSICS`] is run with, written from
    /// the signatures of 06 "Integer operations".
    fn operand_count(row: CompilerIntrinsic) -> usize {
        match row {
            VALID_NAMES
            | ASSERT_TRUE
            | ASSERT_FALSE
            | LENGTH
            | CompilerIntrinsic::CharToU32
            | CompilerIntrinsic::CharFromU32
            | CompilerIntrinsic::Integer(_, IntegerOp::ToStr | IntegerOp::Parse)
            | CompilerIntrinsic::Float(_, FloatOp::ToStr | FloatOp::Parse)
            | CompilerIntrinsic::BytesLength
            | CompilerIntrinsic::BytesFromList
            | CompilerIntrinsic::BytesToList
            | CompilerIntrinsic::DictEntries
            | CompilerIntrinsic::ListNext
            | CompilerIntrinsic::DictNext
            | CompilerIntrinsic::StrLength
            | CompilerIntrinsic::StrToChars
            | CompilerIntrinsic::StrFromChars
            | CompilerIntrinsic::StrToUtf8
            | CompilerIntrinsic::StrFromUtf8
            | CompilerIntrinsic::Convert(_, _) => 1,
            ASSERT_EQUAL
            | STR_EQUAL
            | APPEND
            | CONCAT
            | CompilerIntrinsic::BytesEqual
            | CompilerIntrinsic::GrantLimit
            | CompilerIntrinsic::GrantRestrict
            | CompilerIntrinsic::GrantSub
            | CompilerIntrinsic::BytesConcat
            | CompilerIntrinsic::StrConcat => 2,
            SLICE | CompilerIntrinsic::BytesSlice | CompilerIntrinsic::StrSlice => 3,
            CompilerIntrinsic::Integer(_, IntegerOp::Neg | IntegerOp::NegChecked)
            | CompilerIntrinsic::Float(_, FloatOp::Neg) => 1,
            CompilerIntrinsic::Float(
                _,
                FloatOp::Add
                | FloatOp::Sub
                | FloatOp::Mul
                | FloatOp::Div
                | FloatOp::Equal
                | FloatOp::CompareTotal,
            ) => 2,
            CompilerIntrinsic::Integer(
                _,
                IntegerOp::Add
                | IntegerOp::Sub
                | IntegerOp::Mul
                | IntegerOp::ShiftLeft
                | IntegerOp::ShiftRight
                | IntegerOp::Equal
                | IntegerOp::AddChecked
                | IntegerOp::SubChecked
                | IntegerOp::MulChecked
                | IntegerOp::DivChecked
                | IntegerOp::RemChecked
                | IntegerOp::ShiftLeftChecked
                | IntegerOp::ShiftRightChecked
                | IntegerOp::Compare,
            ) => 2,
            other => panic!("`{}` has no test of its own", other.symbol()),
        }
    }

    /// The class of the cell of a value of `integer`.
    fn class_of(integer: IntegerType) -> u8 {
        if integer.bits() == 64 {
            class::I64
        } else {
            class::I32
        }
    }

    /// Whether the slot `slot` holds the `Ordering` whose case has index
    /// `case`: a `VARIANT` object without a cell.
    fn is_order(ctx: &mut Context<'_>, slot: u32, case: u32) -> bool {
        let value = ctx.slot(slot).unwrap().as_ref().expect("a reference");
        let store = ctx.store();
        store.kind(value).unwrap() == kind::VARIANT
            && store.len(value).unwrap() == 0
            && store.variant(value).unwrap() == case
    }

    fn put_bytes(ctx: &mut Context<'_>, slot: u32, bytes: &[u8]) {
        let object = ctx.store().new_bytes(kind::BYTES, bytes).unwrap();
        ctx.set_slot(slot, Cell::reference(object)).unwrap();
    }

    #[test]
    fn all_bytes_round_trip_and_concatenate_after_the_input_is_released() {
        in_frame(|ctx| {
            let bytes: Vec<_> = (0..=u8::MAX).collect();
            put_bytes(ctx, 0, &bytes);
            ctx.intrinsic(CompilerIntrinsic::BytesToList, &[0], 1, 0)
                .unwrap();
            let source = ctx.take_slot(0).unwrap();
            ctx.store().drop_cell(source).unwrap();
            assert_eq!(
                elements(ctx, 1),
                bytes
                    .iter()
                    .map(|&b| Cell::i32(u32::from(b)))
                    .collect::<Vec<_>>()
            );
            ctx.intrinsic(CompilerIntrinsic::BytesFromList, &[1], 2, 0)
                .unwrap();
            let source = ctx.take_slot(1).unwrap();
            ctx.store().drop_cell(source).unwrap();
            put_bytes(ctx, 3, &bytes);
            ctx.intrinsic(CompilerIntrinsic::BytesEqual, &[2, 3], 4, 0)
                .unwrap();
            assert_eq!(ctx.slot(4).unwrap(), TRUE);
            let mut different = bytes.clone();
            *different.last_mut().unwrap() = 0;
            put_bytes(ctx, 5, &different);
            ctx.intrinsic(CompilerIntrinsic::BytesEqual, &[2, 5], 6, 0)
                .unwrap();
            assert_eq!(ctx.slot(6).unwrap(), Cell::i32(0));
            run_list(ctx, CompilerIntrinsic::BytesConcat, &[2, 2]);
            let source = ctx.take_slot(2).unwrap();
            ctx.store().drop_cell(source).unwrap();
            let joined = ctx.slot(DST).unwrap().as_ref().unwrap();
            assert_eq!(ctx.store().byte_values(joined).unwrap(), bytes.repeat(2));
            assert_eq!(released(ctx), frame_only());
        });
    }

    #[test]
    fn bytes_slice_keeps_the_range_and_checks_full_width_bounds() {
        for (start, end, expected) in [
            (0, 3, Some(&[0, 195, 169][..])),
            (1, 2, Some(&[195][..])),
            (3, 3, Some(&[][..])),
            (2, 1, None),
            (0, (1_u64 << 32) + 1, None),
            (u64::MAX, u64::MAX, None),
        ] {
            in_frame(|ctx| {
                put_bytes(ctx, 0, &[0, 195, 169]);
                bound(ctx, 1, start);
                bound(ctx, 2, end);
                run_list(ctx, CompilerIntrinsic::BytesSlice, &[0, 1, 2]);
                let source = ctx.take_slot(0).unwrap();
                ctx.store().drop_cell(source).unwrap();
                let value = some(ctx, DST).map(|cell| {
                    ctx.store().byte_values(cell.as_ref().unwrap()).unwrap()
                });
                assert_eq!(value.as_deref(), expected);
                assert_eq!(released(ctx), frame_only());
            });
        }
    }

    #[test]
    fn bytes_reject_invalid_cells_before_narrowing() {
        for (tag, bits) in [(class::I32, 256), (class::I64, 1), (class::I32, u64::MAX)]
        {
            defect(
                "bad second byte",
                |ctx| {
                    ctx.scalar(1, class::I32, 255).unwrap();
                    ctx.scalar(2, tag, bits).unwrap();
                    ctx.build(0, kind::LIST, 0, &[1, 2]).unwrap();
                },
                CompilerIntrinsic::BytesFromList,
                &[0],
            );
        }
        defect(
            "list for bytes",
            |ctx| ctx.build(0, kind::LIST, 0, &[]).unwrap(),
            CompilerIntrinsic::BytesToList,
            &[0],
        );
    }

    /// What a text row wrote, read back from the store.
    #[derive(Debug, PartialEq, Eq)]
    enum Read {
        Count(u64),
        Text(String),
        Bytes(Vec<u8>),
        Some(String),
        None,
        Ok(String),
        Err(u32),
    }

    /// The text of the `Str` a cell refers to.
    fn text_at(ctx: &mut Context<'_>, cell: Cell) -> String {
        let text = cell.as_ref().expect("a reference");
        assert_eq!(ctx.store().kind(text).unwrap(), kind::STR);
        ctx.store().text(text).unwrap()
    }

    /// Fills slot `0..` with `operands`: a `Str` as text, a `Bytes` as bytes
    /// and a `U64` as its cell.
    fn put_values(ctx: &mut Context<'_>, operands: &[Value]) -> Vec<u32> {
        let mut slots = Vec::new();
        for (slot, value) in (0_u32..).zip(operands) {
            match value {
                Value::Str(text) => ctx.constant_text(slot, kind::STR, text).unwrap(),
                Value::Bytes(bytes) => put_bytes(ctx, slot, bytes),
                Value::U64(bound) => ctx.scalar(slot, class::I64, *bound).unwrap(),
                other => panic!("no text operand {other:?}"),
            }
            slots.push(slot);
        }
        slots
    }

    /// Reads the result of the text row `row` in [`DST`].
    fn read_text_row(ctx: &mut Context<'_>, row: CompilerIntrinsic) -> Read {
        let cell = ctx.slot(DST).unwrap();
        match row {
            CompilerIntrinsic::StrLength => {
                assert_eq!(cell.class, class::I64);
                Read::Count(cell.bits)
            }
            CompilerIntrinsic::StrConcat | CompilerIntrinsic::StrFromChars => {
                Read::Text(text_at(ctx, cell))
            }
            CompilerIntrinsic::StrToUtf8 => {
                let object = cell.as_ref().unwrap();
                assert_eq!(ctx.store().kind(object).unwrap(), kind::BYTES);
                Read::Bytes(ctx.store().byte_values(object).unwrap())
            }
            CompilerIntrinsic::StrSlice => match some(ctx, DST) {
                Some(text) => Read::Some(text_at(ctx, text)),
                None => Read::None,
            },
            CompilerIntrinsic::StrFromUtf8 => match read_checked(ctx) {
                Ok(text) => Read::Ok(text_at(ctx, text)),
                Err(error) => Read::Err(error),
            },
            other => panic!("no text row {}", other.symbol()),
        }
    }

    /// Runs the text row `row` over `operands`, which stay borrowed, and
    /// answers what it wrote and the quota it charged. Dropping the result
    /// leaves the store as it was: the result is all the row allocated.
    fn run_text_row(row: CompilerIntrinsic, operands: &[Value]) -> (Read, u64) {
        in_frame(|ctx| {
            let slots = put_values(ctx, operands);
            let cells: Vec<Cell> =
                slots.iter().map(|slot| ctx.slot(*slot).unwrap()).collect();
            let before = ctx.store().live_size();
            ctx.intrinsic(row, &slots, DST, 0).unwrap();
            let after: Vec<Cell> =
                slots.iter().map(|slot| ctx.slot(*slot).unwrap()).collect();
            assert_eq!(cells, after, "operands are borrowed");
            assert_eq!(ctx.trap_record(), None);
            let charge = ctx.take_charge();
            let read = read_text_row(ctx, row);
            ctx.drop_slot(DST).unwrap();
            assert_eq!(ctx.store().live_size(), before, "{}", row.symbol());
            (read, charge)
        })
    }

    /// Every sample vector of the registry for `str.length`, `str.concat`,
    /// `str.slice`, `str.toUtf8` and `str.fromUtf8`, run through
    /// [`Context::intrinsic`], the code the stepper and generated code both
    /// reach. The vectors hold multibyte and non-BMP text, empty text, and
    /// malformed UTF-8. A building row charges one unit for each component it
    /// built, and a decoding at least one for each byte it read; a length
    /// charges nothing.
    #[test]
    fn every_vector_of_every_text_row_matches_through_the_context() {
        let rows = [
            CompilerIntrinsic::StrLength,
            CompilerIntrinsic::StrConcat,
            CompilerIntrinsic::StrSlice,
            CompilerIntrinsic::StrToUtf8,
            CompilerIntrinsic::StrFromUtf8,
        ];
        let mut errors = 0;
        for row in rows {
            assert!(INTRINSICS.contains(&row), "{}", row.symbol());
            let mut ran = 0;
            for vector in row.vectors() {
                let (got, charge) = run_text_row(row, &vector.operands);
                let want = match &vector.outcome {
                    Outcome::Value(Value::U64(count)) => Read::Count(*count),
                    Outcome::Value(Value::Str(text)) => Read::Text(text.clone()),
                    Outcome::Value(Value::Bytes(bytes)) => Read::Bytes(bytes.clone()),
                    Outcome::Some(Value::Str(text)) => Read::Some(text.clone()),
                    Outcome::None => Read::None,
                    Outcome::Ok(Value::Str(text)) => Read::Ok(text.clone()),
                    Outcome::Err("invalidFormat") => {
                        errors += 1;
                        Read::Err(INVALID_FORMAT)
                    }
                    other => panic!("unaccounted vector {other:?}"),
                };
                assert_eq!(got, want, "{} {vector:?}", row.symbol());
                let built = match &want {
                    Read::Text(text) | Read::Some(text) | Read::Ok(text) => {
                        text.chars().count()
                    }
                    Read::Bytes(bytes) => bytes.len(),
                    Read::Count(_) | Read::None | Read::Err(_) => 0,
                };
                let read = match vector.operands.first() {
                    Some(Value::Bytes(bytes)) => bytes.len(),
                    _ => 0,
                };
                let units = u64::try_from(built.max(read)).unwrap();
                assert_eq!(charge, units, "{} {vector:?}", row.symbol());
                ran += 1;
            }
            assert!(ran > 0, "`{}` has no vector", row.symbol());
        }
        assert!(errors > 0, "a vector decodes malformed UTF-8");
    }

    /// 06 "Character, sequence and dictionary operations": a `Str` is a
    /// sequence of Unicode scalar values. Length and slices count scalars, so
    /// a non-BMP scalar and a combining mark are one each, and text survives
    /// unpacking to its characters and packing back after the source is
    /// released.
    #[test]
    fn text_counts_and_slices_scalars_and_survives_its_characters() {
        let text = "a\u{e9}e\u{301}\u{1f600}z";
        let scalars: Vec<char> = text.chars().collect();
        assert_eq!(scalars.len(), 6);
        let (count, _) =
            run_text_row(CompilerIntrinsic::StrLength, &[Value::Str(text.to_owned())]);
        assert_eq!(count, Read::Count(6));
        for (start, end, want) in [
            (1, 2, Some("\u{e9}")),
            (2, 4, Some("e\u{301}")),
            (3, 4, Some("\u{301}")),
            (4, 5, Some("\u{1f600}")),
            (6, 6, Some("")),
            (0, 7, None),
            (5, 4, None),
        ] {
            let (got, _) = run_text_row(
                CompilerIntrinsic::StrSlice,
                &[
                    Value::Str(text.to_owned()),
                    Value::U64(start),
                    Value::U64(end),
                ],
            );
            let want = want.map_or(Read::None, |piece| Read::Some(piece.to_owned()));
            assert_eq!(got, want, "{start}..{end}");
        }
        in_frame(|ctx| {
            ctx.constant_text(0, kind::STR, text).unwrap();
            ctx.intrinsic(CompilerIntrinsic::StrToChars, &[0], 1, 0)
                .unwrap();
            assert_eq!(ctx.take_charge(), 6);
            let source = ctx.take_slot(0).unwrap();
            ctx.store().drop_cell(source).unwrap();
            assert_eq!(
                elements(ctx, 1),
                scalars
                    .iter()
                    .map(|&c| Cell::i32(u32::from(c)))
                    .collect::<Vec<_>>()
            );
            ctx.intrinsic(CompilerIntrinsic::StrFromChars, &[1], 2, 0)
                .unwrap();
            let source = ctx.take_slot(1).unwrap();
            ctx.store().drop_cell(source).unwrap();
            assert_eq!(text_in(ctx, 2), text);
            run_list(ctx, CompilerIntrinsic::StrConcat, &[2, 2]);
            let source = ctx.take_slot(2).unwrap();
            ctx.store().drop_cell(source).unwrap();
            assert_eq!(text_in(ctx, DST), text.repeat(2));
            assert_eq!(released(ctx), frame_only());
        });
        // The empty text packs and unpacks too.
        in_frame(|ctx| {
            ctx.constant_text(0, kind::STR, "").unwrap();
            ctx.intrinsic(CompilerIntrinsic::StrToChars, &[0], 1, 0)
                .unwrap();
            assert_eq!(elements(ctx, 1), []);
            ctx.intrinsic(CompilerIntrinsic::StrFromChars, &[1], 2, 0)
                .unwrap();
            assert_eq!(text_in(ctx, 2), "");
        });
    }

    /// UTF-8 encodes each scalar in its shortest form and decodes only well
    /// formed sequences: an overlong form, a truncated sequence, an encoded
    /// surrogate and a value past U+10FFFF are `invalidFormat`, and nothing of
    /// the text they began is left allocated.
    #[test]
    fn utf8_round_trips_and_malformed_sequences_are_typed_errors() {
        let text = "\u{0}\u{7f}\u{80}\u{7ff}\u{800}\u{ffff}\u{10000}\u{10ffff}";
        let (encoded, _) =
            run_text_row(CompilerIntrinsic::StrToUtf8, &[Value::Str(text.to_owned())]);
        assert_eq!(encoded, Read::Bytes(text.as_bytes().to_vec()));
        let (decoded, _) = run_text_row(
            CompilerIntrinsic::StrFromUtf8,
            &[Value::Bytes(text.as_bytes().to_vec())],
        );
        assert_eq!(decoded, Read::Ok(text.to_owned()));
        for malformed in [
            &[0xC0, 0xAF][..],
            &[0xE0, 0x80, 0xAF],
            &[0xF0, 0x80, 0x80, 0xAF],
            &[0x61, 0xC3],
            &[0xE2, 0x82],
            &[0xF0, 0x9F, 0x98],
            &[0xED, 0xA0, 0x80],
            &[0xF4, 0x90, 0x80, 0x80],
            &[0x80],
            &[0xFF],
        ] {
            let (got, charge) = run_text_row(
                CompilerIntrinsic::StrFromUtf8,
                &[Value::Bytes(malformed.to_vec())],
            );
            assert_eq!(got, Read::Err(INVALID_FORMAT), "{malformed:x?}");
            assert_eq!(charge, u64::try_from(malformed.len()).unwrap());
        }
    }

    /// A text row builds its result, and the `some` or `ok` that holds it, before
    /// anything is filled: a store that cannot hold them ends the run with
    /// the host event, leaves every count as it was and the destination
    /// empty, and the same call succeeds once the memory is back.
    #[test]
    fn a_text_building_row_that_cannot_allocate_is_the_memory_host_event() {
        let text = || Value::Str("\u{e9}\u{1f600}".to_owned());
        let cases: [(CompilerIntrinsic, Vec<Value>); 6] = [
            (CompilerIntrinsic::StrConcat, vec![text(), text()]),
            (
                CompilerIntrinsic::StrSlice,
                vec![text(), Value::U64(0), Value::U64(1)],
            ),
            (CompilerIntrinsic::StrToUtf8, vec![text()]),
            (
                CompilerIntrinsic::StrFromUtf8,
                vec![Value::Bytes("\u{e9}".as_bytes().to_vec())],
            ),
            (
                CompilerIntrinsic::StrFromUtf8,
                vec![Value::Bytes(vec![0xC3])],
            ),
            (CompilerIntrinsic::StrToChars, vec![text()]),
        ];
        for (row, operands) in cases {
            let mut host = Refusing::default();
            let mut ctx = Context::new(LIMIT, 0, &mut host);
            ctx.enter(0, SLOTS).unwrap();
            let slots = put_values(&mut ctx, &operands);
            let baseline = ctx.store().live_size();
            ctx.intrinsic(row, &slots, DST, 0).unwrap();
            let fits = ctx.store().live_size();
            ctx.drop_slot(DST).unwrap();
            assert_eq!(ctx.store().live_size(), baseline);
            let mut host = Refusing::default();
            let mut ctx = Context::new(fits, 0, &mut host);
            ctx.enter(0, SLOTS).unwrap();
            let slots = put_values(&mut ctx, &operands);
            let held = ctx
                .store()
                .alloc(kind::VARIANT, STRIDE_CELLS, 0, 0)
                .unwrap();
            let before = ctx.store().live_size();
            assert_eq!(
                ctx.intrinsic(row, &slots, DST, 0),
                Err(Halt::Exhausted),
                "{}",
                row.symbol()
            );
            assert_eq!(ctx.store().live_size(), before, "{}", row.symbol());
            assert_eq!(ctx.slot(DST).unwrap(), Cell::EMPTY);
            assert_eq!(ctx.trap_record(), None);
            assert_eq!(
                ctx.take_charge(),
                0,
                "a row that did not complete charges nothing"
            );
            ctx.store().release(held).unwrap();
            ctx.intrinsic(row, &slots, DST, 0).unwrap();
        }
    }

    /// A text row's operands are what the checker gives it: a list that holds
    /// a surrogate, a value past U+10FFFF or a 64-bit cell is no `List(Char)`,
    /// and an atom, a `Bytes` or a list is no `Str`. Each is a toolchain
    /// defect, found before any text is made.
    #[test]
    fn a_text_row_over_a_wrong_operand_is_a_toolchain_defect() {
        for (tag, bits) in [
            (class::I32, 0xD800),
            (class::I32, 0x11_0000),
            (class::I64, 65),
        ] {
            defect(
                "a list that holds no scalar",
                |ctx| {
                    ctx.scalar(1, class::I32, 65).unwrap();
                    ctx.scalar(2, tag, bits).unwrap();
                    ctx.build(0, kind::LIST, 0, &[1, 2]).unwrap();
                },
                CompilerIntrinsic::StrFromChars,
                &[0],
            );
        }
        for row in [CompilerIntrinsic::StrLength, CompilerIntrinsic::StrToUtf8] {
            defect(
                "an atom",
                |ctx| ctx.constant_text(0, kind::ATOM, "a").unwrap(),
                row,
                &[0],
            );
            defect(
                "a list",
                |ctx| ctx.build(0, kind::LIST, 0, &[]).unwrap(),
                row,
                &[0],
            );
        }
        defect(
            "a `Str` to decode",
            |ctx| ctx.constant_text(0, kind::STR, "a").unwrap(),
            CompilerIntrinsic::StrFromUtf8,
            &[0],
        );
        defect(
            "a `Bytes` to join",
            |ctx| {
                ctx.constant_text(0, kind::STR, "a").unwrap();
                put_bytes(ctx, 1, b"a");
            },
            CompilerIntrinsic::StrConcat,
            &[0, 1],
        );
    }

    const LENGTH: CompilerIntrinsic = CompilerIntrinsic::ListLength;
    const APPEND: CompilerIntrinsic = CompilerIntrinsic::ListAppend;
    const CONCAT: CompilerIntrinsic = CompilerIntrinsic::ListConcat;
    const SLICE: CompilerIntrinsic = CompilerIntrinsic::ListSlice;

    /// The cells of the list in slot `slot`.
    fn elements(ctx: &mut Context<'_>, slot: u32) -> Vec<Cell> {
        let list = ctx.slot(slot).unwrap().as_ref().expect("a reference");
        let store = ctx.store();
        assert_eq!(store.kind(list).unwrap(), kind::LIST);
        (0..store.len(list).unwrap())
            .map(|index| store.cell(list, index).unwrap())
            .collect()
    }

    /// The text of the `Str` in slot `slot`.
    fn text_in(ctx: &mut Context<'_>, slot: u32) -> String {
        let text = ctx.slot(slot).unwrap().as_ref().expect("a reference");
        let store = ctx.store();
        assert_eq!(store.kind(text).unwrap(), kind::STR);
        store.text(text).unwrap()
    }

    /// The `Option` in slot `slot`: `None` for `none`, and the cell `some`
    /// holds.
    fn some(ctx: &mut Context<'_>, slot: u32) -> Option<Cell> {
        let option = ctx.slot(slot).unwrap().as_ref().expect("a reference");
        let store = ctx.store();
        assert_eq!(store.kind(option).unwrap(), kind::VARIANT);
        match store.variant(option).unwrap() {
            NONE => {
                assert_eq!(store.len(option).unwrap(), 0, "`none` has no cell");
                None
            }
            SOME => {
                assert_eq!(store.len(option).unwrap(), 1, "`some` has one cell");
                Some(store.cell(option, 0).unwrap())
            }
            other => panic!("no case {other} of `Option`"),
        }
    }

    const ASSERT_TRUE: CompilerIntrinsic = CompilerIntrinsic::AssertTrue;
    const ASSERT_FALSE: CompilerIntrinsic = CompilerIntrinsic::AssertFalse;
    const ASSERT_EQUAL: CompilerIntrinsic = CompilerIntrinsic::AssertEqual;
    const VOID: Cell = Cell::i32(0);
    /// The origin ordinal the assertion tests pass.
    const AT: u32 = 7;

    /// Runs `row` over `operands` in a frame `prepare` filled, at the origin
    /// [`AT`], and answers its result and the failure it recorded.
    fn assertion(
        prepare: impl FnOnce(&mut Context<'_>),
        row: CompilerIntrinsic,
        operands: &[u32],
    ) -> (Result<Cell, Halt>, Option<Failure>) {
        in_frame(|ctx| {
            prepare(ctx);
            let before: Vec<Cell> = operands
                .iter()
                .map(|slot| ctx.slot(*slot).unwrap())
                .collect();
            let answer = ctx
                .intrinsic(row, operands, DST, AT)
                .map(|()| ctx.slot(DST).unwrap());
            let after: Vec<Cell> = operands
                .iter()
                .map(|slot| ctx.slot(*slot).unwrap())
                .collect();
            assert_eq!(before, after, "the operands are borrowed");
            assert_eq!(ctx.trap_record(), None, "an assertion is no trap");
            (answer, ctx.failure().cloned())
        })
    }

    fn bool_in(slot: u32, value: bool) -> impl FnOnce(&mut Context<'_>) {
        move |ctx| ctx.scalar(slot, class::I32, u64::from(value)).unwrap()
    }

    /// `docs/spec/04-programs-and-packages.md`, "Assertions": `assert.true`
    /// holds for `true` and `assert.false` for `false`, and each answers
    /// `Void`; the other `Bool` ends the test with the failure of the row at
    /// the origin of its call, which has no operand to show.
    #[test]
    fn a_bool_assertion_holds_or_records_its_row_and_its_origin() {
        for (row, holds) in [(ASSERT_TRUE, true), (ASSERT_FALSE, false)] {
            assert_eq!(assertion(bool_in(0, holds), row, &[0]), (Ok(VOID), None));
            assert_eq!(
                assertion(bool_in(0, !holds), row, &[0]),
                (
                    Err(Halt::Failed),
                    Some(Failure {
                        row,
                        origin: AT,
                        operands: None
                    })
                ),
                "{}",
                row.symbol()
            );
        }
    }

    /// `assert.equal` holds when its two operands have one tree, and keeps
    /// both trees, expected first, when they do not: two bytes, two `Bool`s,
    /// two strings.
    #[test]
    fn assert_equal_compares_the_trees_of_its_operands() {
        let scalars = |left: u64, right: u64| {
            move |ctx: &mut Context<'_>| {
                ctx.scalar(0, class::I32, left).unwrap();
                ctx.scalar(1, class::I32, right).unwrap();
            }
        };
        let texts = |left: &'static str, right: &'static str| {
            move |ctx: &mut Context<'_>| {
                ctx.constant_text(0, kind::STR, left).unwrap();
                ctx.constant_text(1, kind::STR, right).unwrap();
            }
        };
        assert_eq!(
            assertion(scalars(7, 7), ASSERT_EQUAL, &[0, 1]),
            (Ok(VOID), None)
        );
        assert_eq!(
            assertion(scalars(1, 1), ASSERT_EQUAL, &[0, 1]),
            (Ok(VOID), None)
        );
        assert_eq!(
            assertion(texts("ab", "ab"), ASSERT_EQUAL, &[0, 1]),
            (Ok(VOID), None)
        );
        assert_eq!(
            assertion(texts("", ""), ASSERT_EQUAL, &[0, 1]),
            (Ok(VOID), None)
        );
        let scalar = |bits| {
            crate::tree::Tree::new(vec![crate::tree::Node::Scalar {
                class: class::I32,
                bits,
            }])
            .unwrap()
        };
        let text = |text: &str| {
            crate::tree::Tree::new(vec![crate::tree::Node::Text {
                kind: kind::STR,
                text: text.to_owned(),
            }])
            .unwrap()
        };
        for (prepare, expected, actual) in [
            (
                Box::new(scalars(4, 3)) as Box<dyn FnOnce(&mut Context<'_>)>,
                scalar(4),
                scalar(3),
            ),
            (Box::new(scalars(0, 1)), scalar(0), scalar(1)),
            (Box::new(texts("a", "b")), text("a"), text("b")),
            (Box::new(texts("a", "")), text("a"), text("")),
        ] {
            assert_eq!(
                assertion(prepare, ASSERT_EQUAL, &[0, 1]),
                (
                    Err(Halt::Failed),
                    Some(Failure {
                        row: ASSERT_EQUAL,
                        origin: AT,
                        operands: Some((expected, actual)),
                    })
                )
            );
        }
    }

    /// `docs/spec/06-runtime.md`, "Test assertions": an operand that holds a
    /// function or a plan is not observed, so `assert.equal` fails with both
    /// trees even when they are one tree, and never traps.
    #[test]
    fn assert_equal_fails_for_an_operand_that_cannot_be_observed() {
        let sealed = |code| crate::tree::Tree::new(vec![Node::Opaque { kind: code }]);
        for (code, prepare) in [
            (
                kind::FUNCTION,
                Box::new(|ctx: &mut Context<'_>| {
                    ctx.make_function(0, 1, 2, 0, &[]).unwrap();
                    ctx.copy(1, 0).unwrap();
                }) as Box<dyn FnOnce(&mut Context<'_>)>,
            ),
            (
                kind::PLAN,
                Box::new(|ctx: &mut Context<'_>| {
                    ctx.plan(0, 1, 2, &[]).unwrap();
                    ctx.copy(1, 0).unwrap();
                }),
            ),
        ] {
            let tree = sealed(code).expect("one node");
            assert_eq!(
                assertion(prepare, ASSERT_EQUAL, &[0, 1]),
                (
                    Err(Halt::Failed),
                    Some(Failure {
                        row: ASSERT_EQUAL,
                        origin: AT,
                        operands: Some((tree.clone(), tree)),
                    })
                )
            );
        }
    }

    /// A failure is recorded once: a later halt keeps the first.
    #[test]
    fn the_first_failure_is_the_one_recorded() {
        in_frame(|ctx| {
            ctx.scalar(0, class::I32, 0).unwrap();
            assert_eq!(ctx.intrinsic(ASSERT_TRUE, &[0], DST, 3), Err(Halt::Failed));
            assert_eq!(ctx.intrinsic(ASSERT_TRUE, &[0], DST, 4), Err(Halt::Failed));
            assert_eq!(ctx.failure().map(|failure| failure.origin), Some(3));
        });
    }

    #[test]
    fn a_row_runs_over_exactly_its_operand_count() {
        for row in INTRINSICS {
            for count in 0..=3_usize {
                let operands: Vec<u32> = (0..count)
                    .map(|slot| u32::try_from(slot).unwrap())
                    .collect();
                // Zeros of the row's type in every slot, but an empty list in
                // the first of `fs.validNames`, of a list row and of
                // `dict.entries` and in the
                // second of `list.concat`, a `U32` amount in the second of a
                // shift, `U64` bounds of `list.slice`, `1` in the first of
                // `assert.true`, and empty `Str` in every slot of `str.equal`.
                let prepare = |ctx: &mut Context<'_>| {
                    for slot in 0..3 {
                        let class = match row {
                            CompilerIntrinsic::Integer(
                                _,
                                IntegerOp::ShiftLeft
                                | IntegerOp::ShiftRight
                                | IntegerOp::ShiftLeftChecked
                                | IntegerOp::ShiftRightChecked,
                            ) if slot == 1 => class::I32,
                            CompilerIntrinsic::Integer(integer, _)
                            | CompilerIntrinsic::Convert(integer, _) => {
                                class_of(*integer)
                            }
                            CompilerIntrinsic::Float(float, _) => {
                                float::class_of(*float)
                            }
                            &SLICE
                            | CompilerIntrinsic::BytesSlice
                            | CompilerIntrinsic::StrSlice => class::I64,
                            _ => class::I32,
                        };
                        let list = (matches!(
                            *row,
                            VALID_NAMES
                                | LENGTH
                                | APPEND
                                | SLICE
                                | CompilerIntrinsic::BytesFromList
                                | CompilerIntrinsic::DictEntries
                                | CompilerIntrinsic::ListNext
                                | CompilerIntrinsic::DictNext
                                | CompilerIntrinsic::StrFromChars
                        ) && slot == 0)
                            || (*row == CONCAT && slot < 2);
                        let parse = matches!(
                            row,
                            CompilerIntrinsic::Integer(_, IntegerOp::Parse)
                                | CompilerIntrinsic::Float(_, FloatOp::Parse)
                        );
                        if (slot == 0
                            && matches!(
                                row,
                                CompilerIntrinsic::BytesLength
                                    | CompilerIntrinsic::BytesSlice
                                    | CompilerIntrinsic::BytesToList
                                    | CompilerIntrinsic::StrFromUtf8
                            ))
                            || (slot < 2
                                && matches!(
                                    row,
                                    CompilerIntrinsic::BytesEqual
                                        | CompilerIntrinsic::BytesConcat
                                ))
                        {
                            put_bytes(ctx, slot, &[]);
                        } else if list {
                            ctx.build(slot, kind::LIST, 0, &[]).unwrap();
                        } else if parse {
                            let zero = match row {
                                CompilerIntrinsic::Float(..) => "0.0",
                                _ => "0",
                            };
                            ctx.constant_text(slot, kind::STR, zero).unwrap();
                        } else if *row == STR_EQUAL
                            || (*row == CompilerIntrinsic::StrConcat && slot < 2)
                            || (slot == 0
                                && matches!(
                                    row,
                                    CompilerIntrinsic::StrLength
                                        | CompilerIntrinsic::StrSlice
                                        | CompilerIntrinsic::StrToChars
                                        | CompilerIntrinsic::StrToUtf8
                                ))
                        {
                            ctx.constant_text(slot, kind::STR, "").unwrap();
                        } else {
                            let bits = u64::from(*row == ASSERT_TRUE && slot == 0);
                            ctx.scalar(slot, class, bits).unwrap();
                        }
                    }
                };
                if count == operand_count(*row)
                    && matches!(
                        row,
                        CompilerIntrinsic::GrantLimit
                            | CompilerIntrinsic::GrantRestrict
                            | CompilerIntrinsic::GrantSub
                    )
                {
                    let mut host = Refusing::default();
                    let mut ctx = Context::new(LIMIT, 0, &mut host);
                    ctx.enter(0, SLOTS).unwrap();
                    let grant = ctx.install_grant(GrantToken::new(1, 2, 3)).unwrap();
                    ctx.set_slot(0, grant).unwrap();
                    match row {
                        CompilerIntrinsic::GrantLimit => {
                            for index in 2..5 {
                                ctx.build(index, kind::VARIANT, 0, &[]).unwrap();
                            }
                            ctx.build(1, kind::RECORD, 0, &[2, 3, 4]).unwrap();
                        }
                        CompilerIntrinsic::GrantSub => {
                            ctx.build(2, kind::LIST, 0, &[]).unwrap();
                            ctx.build(1, kind::WRAPPER, 0, &[2]).unwrap();
                        }
                        _ => ctx.build(1, kind::VARIANT, 0, &[]).unwrap(),
                    }
                    assert_eq!(ctx.intrinsic(*row, &operands, DST, 0), Err(Halt::Trap));
                    assert_eq!(ctx.trap_record().unwrap().trap, Trap::InvalidHostValue);
                    assert_eq!(host.requests, 1);
                    continue;
                }
                if count == operand_count(*row) {
                    in_frame(|ctx| {
                        prepare(ctx);
                        assert_eq!(ctx.intrinsic(*row, &operands, DST, 0), Ok(()));
                        match *row {
                            VALID_NAMES
                            | STR_EQUAL
                            | CompilerIntrinsic::Integer(_, IntegerOp::Equal)
                            | CompilerIntrinsic::Float(_, FloatOp::Equal) => {
                                assert_eq!(ctx.slot(DST).unwrap(), TRUE);
                            }
                            // Over a zero: `toStr` writes `0` or `0.0`,
                            // `parse` of that text reads the zero back, and
                            // U+0000 is a scalar.
                            CompilerIntrinsic::Integer(_, IntegerOp::ToStr) => {
                                assert_eq!(text_in(ctx, DST), "0", "{}", row.symbol());
                            }
                            CompilerIntrinsic::Float(_, FloatOp::ToStr) => {
                                assert_eq!(
                                    text_in(ctx, DST),
                                    "0.0",
                                    "{}",
                                    row.symbol()
                                );
                            }
                            CompilerIntrinsic::Integer(integer, IntegerOp::Parse) => {
                                let zero = Cell {
                                    class: class_of(integer),
                                    bits: 0,
                                };
                                assert_eq!(
                                    read_checked(ctx),
                                    Ok(zero),
                                    "{}",
                                    row.symbol()
                                );
                            }
                            CompilerIntrinsic::Float(float, FloatOp::Parse) => {
                                let zero = Cell {
                                    class: float::class_of(float),
                                    bits: 0,
                                };
                                assert_eq!(
                                    read_checked(ctx),
                                    Ok(zero),
                                    "{}",
                                    row.symbol()
                                );
                            }
                            CompilerIntrinsic::CharToU32 => {
                                assert_eq!(ctx.slot(DST).unwrap(), Cell::i32(0));
                            }
                            CompilerIntrinsic::CharFromU32 => {
                                assert_eq!(some(ctx, DST), Some(Cell::i32(0)));
                            }
                            // Over positive zeros: a sum, a difference and a
                            // product are the positive zero, the negation the
                            // negative one, and the quotient a NaN.
                            CompilerIntrinsic::Float(float, op) => {
                                let got = float::canonical(ctx.slot(DST).unwrap());
                                let class = float::class_of(float);
                                let wide = float == FloatType::F64;
                                let bits = match op {
                                    FloatOp::Neg if wide => 1 << 63,
                                    FloatOp::Neg => 1 << 31,
                                    FloatOp::Div if wide => vibra_ir::CANONICAL_NAN_F64,
                                    FloatOp::Div => {
                                        u64::from(vibra_ir::CANONICAL_NAN_F32)
                                    }
                                    FloatOp::CompareTotal => {
                                        assert!(
                                            is_order(ctx, DST, EQUAL),
                                            "{}",
                                            row.symbol()
                                        );
                                        return;
                                    }
                                    _ => 0,
                                };
                                assert_eq!(
                                    got,
                                    Cell { class, bits },
                                    "{}",
                                    row.symbol()
                                );
                            }
                            CompilerIntrinsic::Integer(_, IntegerOp::Compare) => {
                                assert!(is_order(ctx, DST, EQUAL), "{}", row.symbol());
                            }
                            CompilerIntrinsic::Convert(source, target) => {
                                let zero = Cell {
                                    class: class_of(target),
                                    bits: 0,
                                };
                                if CompilerIntrinsic::conversion_is_total(
                                    source, target,
                                ) {
                                    assert_eq!(ctx.slot(DST).unwrap(), zero);
                                } else {
                                    assert_eq!(read_checked(ctx), Ok(zero));
                                }
                            }
                            CompilerIntrinsic::Integer(integer, _) => {
                                let zero = Cell {
                                    class: class_of(integer),
                                    bits: 0,
                                };
                                if row.symbol().ends_with("Checked") {
                                    let expected = if matches!(
                                        row,
                                        CompilerIntrinsic::Integer(
                                            _,
                                            IntegerOp::DivChecked
                                                | IntegerOp::RemChecked
                                        )
                                    ) {
                                        Err(1)
                                    } else {
                                        Ok(zero)
                                    };
                                    assert_eq!(read_checked(ctx), expected);
                                } else {
                                    assert_eq!(ctx.slot(DST).unwrap(), zero);
                                }
                            }
                            ASSERT_TRUE | ASSERT_FALSE | ASSERT_EQUAL => {
                                assert_eq!(ctx.slot(DST).unwrap(), VOID);
                            }
                            CompilerIntrinsic::BytesEqual => {
                                assert_eq!(ctx.slot(DST).unwrap(), TRUE)
                            }
                            CompilerIntrinsic::BytesToList => {
                                assert_eq!(elements(ctx, DST), [])
                            }
                            CompilerIntrinsic::BytesFromList
                            | CompilerIntrinsic::BytesConcat => {
                                let value = ctx.slot(DST).unwrap().as_ref().unwrap();
                                assert_eq!(
                                    ctx.store().byte_values(value).unwrap(),
                                    Vec::<u8>::new()
                                );
                            }
                            LENGTH | CompilerIntrinsic::BytesLength => {
                                assert_eq!(ctx.slot(DST).unwrap(), Cell::i64(0))
                            }
                            APPEND => {
                                assert_eq!(elements(ctx, DST), [Cell::i32(0)]);
                            }
                            CONCAT | CompilerIntrinsic::DictEntries => {
                                assert_eq!(elements(ctx, DST), [])
                            }
                            SLICE
                            | CompilerIntrinsic::BytesSlice
                            | CompilerIntrinsic::StrSlice => {
                                assert_eq!(some(ctx, DST).map(|_| ()), Some(()))
                            }
                            // An empty sequence has no first element.
                            CompilerIntrinsic::ListNext
                            | CompilerIntrinsic::DictNext => {
                                assert_eq!(some(ctx, DST), None)
                            }
                            // Over empty text, an empty list and empty bytes.
                            CompilerIntrinsic::StrLength => {
                                assert_eq!(ctx.slot(DST).unwrap(), Cell::i64(0))
                            }
                            CompilerIntrinsic::StrConcat
                            | CompilerIntrinsic::StrFromChars => {
                                assert_eq!(text_in(ctx, DST), "")
                            }
                            CompilerIntrinsic::StrToChars => {
                                assert_eq!(elements(ctx, DST), [])
                            }
                            CompilerIntrinsic::StrToUtf8 => {
                                let value = ctx.slot(DST).unwrap().as_ref().unwrap();
                                assert_eq!(
                                    ctx.store().byte_values(value).unwrap(),
                                    Vec::<u8>::new()
                                );
                            }
                            CompilerIntrinsic::StrFromUtf8 => {
                                let text =
                                    read_checked(ctx).expect("empty bytes decode");
                                assert_eq!(text_at(ctx, text), "");
                            }
                            other => panic!("{other:?}"),
                        }
                    });
                } else {
                    let what = format!("{} over {count} operands", row.symbol());
                    defect(&what, prepare, *row, &operands);
                }
            }
        }
    }

    /// The cell of an integer sample of the registry.
    fn sample(value: &Value) -> Cell {
        let narrow = |value: i32| Cell::i32(value.cast_unsigned());
        match value {
            Value::I8(value) => narrow(i32::from(*value)),
            Value::I16(value) => narrow(i32::from(*value)),
            Value::I32(value) => narrow(*value),
            Value::U8(value) => Cell::i32(u32::from(*value)),
            Value::U16(value) => Cell::i32(u32::from(*value)),
            Value::U32(value) => Cell::i32(*value),
            Value::I64(value) => Cell::i64(value.cast_unsigned()),
            Value::U64(value) => Cell::i64(*value),
            other => panic!("{other:?} is not an integer sample"),
        }
    }

    fn read_checked(ctx: &mut Context<'_>) -> Result<Cell, u32> {
        let result = ctx.slot(DST).unwrap().as_ref().unwrap();
        let store = ctx.store();
        assert_eq!(store.kind(result).unwrap(), kind::VARIANT);
        assert_eq!(store.len(result).unwrap(), 1);
        let payload = store.cell(result, 0).unwrap();
        match store.variant(result).unwrap() {
            0 => Ok(payload),
            1 => {
                let error = payload.as_ref().unwrap();
                assert_eq!(store.kind(error).unwrap(), kind::VARIANT);
                assert_eq!(store.len(error).unwrap(), 0);
                Err(store.variant(error).unwrap())
            }
            tag => panic!("unexpected Result tag {tag}"),
        }
    }

    /// Runs the integer row `row` over the cells `operands` and answers what
    /// it wrote: a scalar success or the index of an error or ordering.
    fn run_integer(row: CompilerIntrinsic, operands: &[Cell]) -> Result<Cell, u32> {
        in_frame(|ctx| {
            let mut slots = Vec::new();
            for (slot, cell) in (0_u32..).zip(operands) {
                ctx.scalar(slot, cell.class, cell.bits).unwrap();
                slots.push(slot);
            }
            let before = ctx.store().live_size();
            ctx.intrinsic(row, &slots, DST, 0).unwrap();
            for (slot, cell) in slots.iter().zip(operands) {
                assert_eq!(ctx.slot(*slot).unwrap(), *cell, "operands are borrowed");
            }
            assert_eq!(ctx.take_charge(), 0, "an integer row is not long work");
            let result = ctx.slot(DST).unwrap();
            if row.symbol().ends_with("Checked")
                || matches!(row, CompilerIntrinsic::Convert(s,t) if !CompilerIntrinsic::conversion_is_total(s,t))
            {
                let answer = read_checked(ctx);
                ctx.drop_slot(DST).unwrap();
                assert_eq!(ctx.store().live_size(), before);
                return answer;
            }
            if matches!(row, CompilerIntrinsic::Integer(_, IntegerOp::Compare)) {
                for case in [LESS, EQUAL, GREATER] {
                    if is_order(ctx, DST, case) {
                        return Err(case);
                    }
                }
                panic!("{}: no case of `Ordering`", row.symbol());
            }
            Ok(result)
        })
    }

    /// Every sample vector of the registry for every integer row of
    /// [`INTRINSICS`], run through [`Context::intrinsic`]: the operation the
    /// stepper and generated code both reach. Each row has vectors, the three
    /// orderings are each answered for every type, and every type is run.
    #[test]
    fn every_vector_of_every_integer_row_matches_through_the_context() {
        let mut orders = std::collections::BTreeSet::new();
        for row in INTRINSICS {
            let CompilerIntrinsic::Integer(integer, op) = *row else {
                continue;
            };
            // Text rows are long work over objects: their own test runs them.
            if matches!(op, IntegerOp::ToStr | IntegerOp::Parse) {
                continue;
            }
            let mut ran = 0;
            for vector in row.vectors() {
                let operands: Vec<Cell> = vector.operands.iter().map(sample).collect();
                let got = run_integer(*row, &operands);
                match (op, &vector.outcome) {
                    (IntegerOp::Equal, Outcome::Value(want)) => {
                        let want = if *want == Value::bool(true) {
                            TRUE
                        } else {
                            FALSE
                        };
                        assert_eq!(got, Ok(want), "{vector:?}");
                    }
                    (IntegerOp::Compare, Outcome::Order(order)) => {
                        let case = match *order {
                            "less" => LESS,
                            "equal" => EQUAL,
                            "greater" => GREATER,
                            other => panic!("{other}"),
                        };
                        assert_eq!(got, Err(case), "{vector:?}");
                        orders.insert((integer.bits(), integer.is_signed(), case));
                    }
                    (_, Outcome::Err(error)) => {
                        let tag = match *error {
                            "overflow" => 0,
                            "divisionByZero" => 1,
                            "invalidShift" => 2,
                            other => panic!("{other}"),
                        };
                        assert_eq!(got, Err(tag), "{vector:?}");
                    }
                    (_, Outcome::Ok(want) | Outcome::Value(want)) => {
                        assert_eq!(got, Ok(sample(want)), "{vector:?}");
                    }
                    other => panic!("unaccounted vector {other:?}"),
                }
                ran += 1;
            }
            assert!(ran > 0, "`{}` has no vector", row.symbol());
        }
        assert_eq!(orders.len(), 8 * 3, "every ordering at every type");
    }

    /// 06 "Integer operations" at the limits, written from the table for every
    /// width: the minimum negates to the maximum, zero shifted by any amount
    /// stays zero, an amount of at least the width gives zero or -1 to the
    /// right and saturates to the left, and a sum past a bound clamps.
    #[test]
    fn the_limits_of_every_width_follow_the_specification() {
        let row = |integer, op| CompilerIntrinsic::Integer(integer, op);
        let cell = |integer: IntegerType, value: i128| {
            let bits = if integer.bits() == 64 {
                u64::try_from(value & i128::from(u64::MAX)).unwrap()
            } else {
                u64::try_from(value & i128::from(u32::MAX)).unwrap()
            };
            Cell {
                class: class_of(integer),
                bits,
            }
        };
        let amount = |value: u32| Cell::i32(value);
        for integer in IntegerType::ALL {
            let (low, high) = integer.range();
            let width = integer.bits();
            let int = |value| cell(integer, value);
            if integer.is_signed() {
                assert_eq!(
                    run_integer(row(integer, IntegerOp::Neg), &[int(low)]),
                    Ok(int(high)),
                    "{integer:?} neg min"
                );
                assert_eq!(
                    run_integer(row(integer, IntegerOp::Neg), &[int(high)]),
                    Ok(int(-high)),
                    "{integer:?} neg max"
                );
                for shift in [width, width + 1, 1000, u32::MAX] {
                    assert_eq!(
                        run_integer(
                            row(integer, IntegerOp::ShiftRight),
                            &[int(low), amount(shift)]
                        ),
                        Ok(int(-1)),
                        "{integer:?} min >> {shift}"
                    );
                    assert_eq!(
                        run_integer(
                            row(integer, IntegerOp::ShiftLeft),
                            &[int(-1), amount(shift)]
                        ),
                        Ok(int(low)),
                        "{integer:?} -1 << {shift}"
                    );
                }
            }
            for shift in [0, 1, width - 1, width, width + 1, 1000, u32::MAX] {
                for op in [IntegerOp::ShiftLeft, IntegerOp::ShiftRight] {
                    assert_eq!(
                        run_integer(row(integer, op), &[int(0), amount(shift)]),
                        Ok(int(0)),
                        "{integer:?} 0 {op:?} {shift}"
                    );
                }
            }
            for shift in [width, width + 1, 1000, u32::MAX] {
                assert_eq!(
                    run_integer(
                        row(integer, IntegerOp::ShiftRight),
                        &[int(high), amount(shift)]
                    ),
                    Ok(int(0)),
                    "{integer:?} max >> {shift}"
                );
                assert_eq!(
                    run_integer(
                        row(integer, IntegerOp::ShiftLeft),
                        &[int(1), amount(shift)]
                    ),
                    Ok(int(high)),
                    "{integer:?} 1 << {shift}"
                );
            }
            let add = row(integer, IntegerOp::Add);
            let sub = row(integer, IntegerOp::Sub);
            let mul = row(integer, IntegerOp::Mul);
            assert_eq!(run_integer(add, &[int(high), int(1)]), Ok(int(high)));
            assert_eq!(run_integer(sub, &[int(low), int(1)]), Ok(int(low)));
            assert_eq!(run_integer(mul, &[int(high), int(high)]), Ok(int(high)));
            let compare = row(integer, IntegerOp::Compare);
            assert_eq!(run_integer(compare, &[int(low), int(high)]), Err(LESS));
            assert_eq!(run_integer(compare, &[int(high), int(high)]), Err(EQUAL));
            assert_eq!(run_integer(compare, &[int(high), int(low)]), Err(GREATER));
        }
    }

    #[test]
    fn integer_conversion_boundaries() {
        for source in IntegerType::ALL {
            let (min, max) = source.range();
            for target in IntegerType::ALL {
                let row = CompilerIntrinsic::Convert(source, target);
                assert_eq!(INTRINSICS.contains(&row), source != target);
                if source == target {
                    continue;
                }
                let vectors = row.vectors();
                assert!(!vectors.is_empty());
                for vector in vectors {
                    let want = match &vector.outcome {
                        Outcome::Ok(value) | Outcome::Value(value) => Ok(sample(value)),
                        Outcome::Err("outOfRange") => Err(0),
                        other => panic!("{other:?}"),
                    };
                    assert_eq!(
                        run_integer(row, &[sample(&vector.operands[0])]),
                        want,
                        "{vector:?}"
                    );
                }
                let (low, high) = target.range();
                for value in [min, max, min.max(low), max.min(high), low - 1, high + 1]
                {
                    if !(min..=max).contains(&value) {
                        continue;
                    }
                    let input = arith::encode(source, value).unwrap();
                    let want = if (low..=high).contains(&value) {
                        Ok(arith::encode(target, value).unwrap())
                    } else {
                        Err(0)
                    };
                    assert_eq!(run_integer(row, &[input]), want, "{row:?} {value}");
                }
            }
        }
    }

    #[test]
    fn checked_arithmetic_at_each_width() {
        for ty in IntegerType::ALL {
            let cell = |n| arith::encode(ty, n).unwrap();
            let run = |op, a, b| {
                run_integer(CompilerIntrinsic::Integer(ty, op), &[cell(a), b])
            };
            let (low, high) = ty.range();
            for op in [IntegerOp::DivChecked, IntegerOp::RemChecked] {
                assert_eq!(run(op, high, cell(0)), Err(1));
            }
            for op in [IntegerOp::ShiftLeftChecked, IntegerOp::ShiftRightChecked] {
                assert_eq!(run(op, 0, Cell::i32(ty.bits())), Err(2));
                assert_eq!(run(op, 0, Cell::i32(u32::MAX)), Err(2));
            }
            assert_eq!(run(IntegerOp::ShiftLeftChecked, high, Cell::i32(1)), Err(0));
            assert_eq!(run(IntegerOp::MulChecked, high, cell(high)), Err(0));
            if ty.is_signed() {
                assert_eq!(run(IntegerOp::DivChecked, low, cell(-1)), Err(0));
                assert_eq!(run(IntegerOp::RemChecked, low, cell(-1)), Ok(cell(0)));
                assert_eq!(run(IntegerOp::RemChecked, -7, cell(3)), Ok(cell(-1)));
                assert_eq!(run(IntegerOp::DivChecked, -7, cell(3)), Ok(cell(-2)));
                assert_eq!(
                    run(IntegerOp::ShiftRightChecked, -7, Cell::i32(1)),
                    Ok(cell(-4))
                );
            }
        }
    }

    #[test]
    fn checked_arithmetic_releases_a_partial_result_before_retry() {
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        ctx.enter(0, SLOTS).unwrap();
        let baseline = ctx.store().live_size();
        let row = CompilerIntrinsic::Integer(IntegerType::I32, IntegerOp::DivChecked);
        let prepare = |ctx: &mut Context<'_>| {
            ctx.scalar(0, class::I32, 1).unwrap();
            ctx.scalar(1, class::I32, 0).unwrap();
        };
        prepare(&mut ctx);
        ctx.intrinsic(row, &[0, 1], DST, 0).unwrap();
        let fits = ctx.store().live_size();
        ctx.drop_slot(DST).unwrap();
        assert_eq!(ctx.store().live_size(), baseline);
        let mut host = Refusing::default();
        let mut ctx = Context::new(fits, 0, &mut host);
        ctx.enter(0, SLOTS).unwrap();
        prepare(&mut ctx);
        let held = ctx
            .store()
            .alloc(kind::VARIANT, STRIDE_CELLS, 0, 0)
            .unwrap();
        let before = ctx.store().live_size();
        assert_eq!(ctx.intrinsic(row, &[0, 1], DST, 0), Err(Halt::Exhausted));
        assert_eq!(ctx.store().peak_size(), fits);
        assert_eq!(ctx.store().live_size(), before);
        assert_eq!(ctx.slot(DST).unwrap(), Cell::EMPTY);
        assert_eq!(ctx.trap_record(), None);
        ctx.store().release(held).unwrap();
        ctx.intrinsic(row, &[0, 1], DST, 0).unwrap();
        assert_eq!(read_checked(&mut ctx), Err(1));
        ctx.drop_slot(DST).unwrap();
        assert_eq!(ctx.store().live_size(), baseline);
    }

    /// The object of an `Ordering` is the one allocation of a comparison:
    /// a store that admits nothing more ends the run with the host event, and
    /// the destination stays empty.
    #[test]
    fn a_comparison_that_cannot_allocate_is_the_host_event() {
        let compare = CompilerIntrinsic::Integer(IntegerType::I32, IntegerOp::Compare);
        let add = CompilerIntrinsic::Integer(IntegerType::I32, IntegerOp::Add);
        // The comparison at `limit`, in a frame that holds `1` and `2`, or
        // `None` when the frame itself does not fit.
        let at = |limit: u64, row: CompilerIntrinsic| {
            let mut host = Refusing::default();
            let mut ctx = Context::new(limit, 0, &mut host);
            ctx.enter(0, SLOTS).ok()?;
            ctx.scalar(0, class::I32, 1).unwrap();
            ctx.scalar(1, class::I32, 2).unwrap();
            let answer = ctx.intrinsic(row, &[0, 1], DST, 0);
            Some((answer, ctx.slot(DST).unwrap(), ctx.trap_record()))
        };
        let fits = (0..1_000_000_u64)
            .find(|limit| matches!(at(*limit, compare), Some((Ok(()), _, _))))
            .expect("a comparison fits some limit");
        let (answer, dst, trap) = at(fits - 1, compare).expect("the frame fits");
        assert_eq!(answer, Err(Halt::Exhausted));
        assert_eq!(dst, Cell::EMPTY);
        assert_eq!(trap, None);
        // Arithmetic allocates nothing, so it still runs there.
        let (answer, dst, _) = at(fits - 1, add).expect("the frame fits");
        assert_eq!(answer, Ok(()));
        assert_eq!(dst, Cell::i32(3));
    }

    /// [`INTRINSICS`] is exactly what the method runs: every other row of the
    /// registry, and every value that names no row, is a toolchain defect
    /// whatever its operand count.
    #[test]
    fn a_row_outside_the_list_is_a_toolchain_defect() {
        let symbols: Vec<String> = INTRINSICS.iter().map(|row| row.symbol()).collect();
        // The rows held before keep their positions; 59 integer rows, 60 checked
        // rows, the four list rows, the 56 conversions, `str.equal`, the 14
        // float rows, six byte rows, `dict.entries`, the two character rows, the
        // 20 number text rows, the grant rows, the seven other text rows and the
        // two steps of `Iter` follow.
        assert_eq!(
            symbols[..5],
            [
                "fs.validNames",
                "u8.equal",
                "assert.true",
                "assert.false",
                "assert.equal"
            ]
        );
        assert_eq!(
            symbols.len(),
            5 + 59 + 60 + 4 + 56 + 1 + 14 + 6 + 1 + 2 + 20 + 3 + 7 + 2
        );
        assert!(symbols.contains(&"i32.addChecked".to_owned()));
        assert_eq!(
            symbols[124..128],
            ["list.length", "list.append", "list.concat", "list.slice"]
        );
        assert_eq!(
            (symbols[128].as_str(), symbols[183].as_str()),
            ("i8.toI16", "u64.toU32")
        );
        assert_eq!(symbols[184], "str.equal");
        assert_eq!(
            symbols[185..199],
            [
                "f32.add",
                "f32.sub",
                "f32.mul",
                "f32.div",
                "f32.neg",
                "f32.equal",
                "f32.compareTotal",
                "f64.add",
                "f64.sub",
                "f64.mul",
                "f64.div",
                "f64.neg",
                "f64.equal",
                "f64.compareTotal",
            ]
        );
        assert_eq!(
            symbols[199..206],
            [
                "bytes.concat",
                "bytes.equal",
                "bytes.fromList",
                "bytes.length",
                "bytes.slice",
                "bytes.toList",
                "dict.entries"
            ]
        );
        assert_eq!(symbols[206..208], ["char.toU32", "char.fromU32"]);
        assert_eq!(
            (symbols[208].as_str(), symbols[209].as_str()),
            ("i8.toStr", "i8.parse")
        );
        assert_eq!(
            (symbols[226].as_str(), symbols[227].as_str()),
            ("f64.toStr", "f64.parse")
        );
        assert_eq!(
            symbols[228..238],
            [
                "grant.limit",
                "grant.restrict",
                "grant.sub",
                "str.concat",
                "str.length",
                "str.slice",
                "str.toChars",
                "str.fromChars",
                "str.toUtf8",
                "str.fromUtf8"
            ]
        );
        assert_eq!(symbols[238..], ["list.next", "dict.next"]);
        let mut others = CompilerIntrinsic::all();
        others.push(CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::Neg));
        others.push(CompilerIntrinsic::Convert(IntegerType::U8, IntegerType::U8));
        let mut outside = 0;
        for row in others {
            if INTRINSICS.contains(&row) {
                continue;
            }
            outside += 1;
            for count in 0..=3_u32 {
                let operands: Vec<u32> = (0..count).collect();
                let prepare = |ctx: &mut Context<'_>| {
                    for slot in 0..3 {
                        ctx.scalar(slot, class::I32, 0).unwrap();
                    }
                };
                defect(&format!("{row:?}"), prepare, row, &operands);
            }
        }
        assert_eq!(
            outside,
            CompilerIntrinsic::all().len() - INTRINSICS.len() + 2
        );
    }

    #[test]
    fn a_slot_outside_the_frame_is_a_toolchain_defect() {
        in_frame(|ctx| {
            ctx.scalar(0, class::I32, 300).unwrap();
            let before = ctx.store().live_size();
            let row = CompilerIntrinsic::Convert(IntegerType::I32, IntegerType::I8);
            assert_eq!(ctx.intrinsic(row, &[0], SLOTS, 0), Err(Halt::Trap));
            assert_eq!(ctx.store().live_size(), before);
            assert_eq!(ctx.trap_record(), Some(DEFECT));
        });
        defect("an operand past the frame", |_| {}, VALID_NAMES, &[SLOTS]);
        in_frame(|ctx| {
            ctx.scalar(0, class::I32, 1).unwrap();
            ctx.scalar(1, class::I32, 1).unwrap();
            assert_eq!(ctx.intrinsic(U8_EQUAL, &[0, 1], SLOTS, 0), Err(Halt::Trap));
            assert_eq!(ctx.trap_record(), Some(DEFECT));
        });
        in_frame(|ctx| {
            ctx.scalar(0, class::I32, 1).unwrap();
            ctx.scalar(1, class::I32, 0).unwrap();
            let before = ctx.store().live_size();
            let row =
                CompilerIntrinsic::Integer(IntegerType::I32, IntegerOp::DivChecked);
            assert_eq!(ctx.intrinsic(row, &[0, 1], SLOTS, 0), Err(Halt::Trap));
            assert_eq!(ctx.store().live_size(), before);
            assert_eq!(ctx.trap_record(), Some(DEFECT));
        });
    }

    /// The cell of a float sample of the registry.
    fn float_sample(value: &Value) -> Cell {
        match value {
            Value::F32(bits) => Cell {
                class: class::F32,
                bits: u64::from(*bits),
            },
            Value::F64(bits) => Cell {
                class: class::F64,
                bits: *bits,
            },
            other => panic!("{other:?} is not a float sample"),
        }
    }

    /// Runs the float row `row` over the cells `operands` and answers what it
    /// wrote: a scalar, or the index of an ordering. Nothing but an
    /// `Ordering` is allocated, and releasing it leaves the store as it was.
    fn run_float(row: CompilerIntrinsic, operands: &[Cell]) -> Result<Cell, u32> {
        in_frame(|ctx| {
            let mut slots = Vec::new();
            for (slot, cell) in (0_u32..).zip(operands) {
                ctx.scalar(slot, cell.class, cell.bits).unwrap();
                slots.push(slot);
            }
            let before = ctx.store().live_size();
            ctx.intrinsic(row, &slots, DST, 0).unwrap();
            for (slot, cell) in slots.iter().zip(operands) {
                assert_eq!(ctx.slot(*slot).unwrap(), *cell, "operands are borrowed");
            }
            assert_eq!(ctx.take_charge(), 0, "a float row is not long work");
            assert_eq!(ctx.trap_record(), None);
            if matches!(row, CompilerIntrinsic::Float(_, FloatOp::CompareTotal)) {
                let case = [LESS, EQUAL, GREATER]
                    .into_iter()
                    .find(|case| is_order(ctx, DST, *case))
                    .expect("a case of `Ordering`");
                ctx.drop_slot(DST).unwrap();
                assert_eq!(ctx.store().live_size(), before);
                return Err(case);
            }
            assert_eq!(ctx.store().live_size(), before, "a float is no object");
            Ok(ctx.slot(DST).unwrap())
        })
    }

    /// Every sample vector of the registry for every float row of
    /// [`INTRINSICS`], run through [`Context::intrinsic`]. A vector states a
    /// result as its observer sees it, so a NaN result is compared after
    /// canonicalization. Each row has vectors, each ordering is answered at
    /// each width, and both answers of `equal` are.
    #[test]
    fn every_vector_of_every_float_row_matches_through_the_context() {
        let mut orders = std::collections::BTreeSet::new();
        let mut equalities = std::collections::BTreeSet::new();
        let mut rows = 0;
        for row in INTRINSICS {
            let CompilerIntrinsic::Float(float, op) = *row else {
                continue;
            };
            // Text rows are long work over objects: their own test runs them.
            if matches!(op, FloatOp::ToStr | FloatOp::Parse) {
                continue;
            }
            rows += 1;
            let mut ran = 0;
            for vector in row.vectors() {
                let operands: Vec<Cell> =
                    vector.operands.iter().map(float_sample).collect();
                let got = run_float(*row, &operands).map(float::canonical);
                match (op, &vector.outcome) {
                    (FloatOp::Equal, Outcome::Value(want)) => {
                        let equal = *want == Value::bool(true);
                        assert!(equal || *want == Value::bool(false), "{vector:?}");
                        assert_eq!(got, Ok(Cell::i32(u32::from(equal))), "{vector:?}");
                        equalities.insert((float, equal));
                    }
                    (FloatOp::CompareTotal, Outcome::Order(order)) => {
                        let case = match *order {
                            "less" => LESS,
                            "equal" => EQUAL,
                            "greater" => GREATER,
                            other => panic!("{other}"),
                        };
                        assert_eq!(got, Err(case), "{vector:?}");
                        orders.insert((float, case));
                    }
                    (_, Outcome::Value(want)) => {
                        assert_eq!(got, Ok(float_sample(want)), "{vector:?}");
                    }
                    other => panic!("unaccounted vector {other:?}"),
                }
                ran += 1;
            }
            assert!(ran > 0, "`{}` has no vector", row.symbol());
        }
        assert_eq!(rows, 14);
        assert_eq!(orders.len(), 2 * 3, "every ordering at each width");
        assert_eq!(equalities.len(), 2 * 2, "both answers at each width");
    }

    /// The cell of a number or `Char` operand of a vector.
    fn any_sample(value: &Value) -> Cell {
        match value {
            Value::F32(_) | Value::F64(_) => float_sample(value),
            Value::Char(character) => Cell::i32(u32::from(*character)),
            other => sample(other),
        }
    }

    /// What a character or text row wrote, as the test compares it.
    #[derive(Debug, PartialEq, Eq)]
    enum Got {
        Cell(Cell),
        Text(String),
        Ok(Cell),
        Err(u32),
        Some(Cell),
        None,
    }

    const fn is_text_row(row: CompilerIntrinsic) -> bool {
        matches!(
            row,
            CompilerIntrinsic::Integer(_, IntegerOp::ToStr | IntegerOp::Parse)
                | CompilerIntrinsic::Float(_, FloatOp::ToStr | FloatOp::Parse)
        )
    }

    /// Fills slot `0..` with `operands`, a `Str` as a text object and any
    /// other value as its cell.
    fn fill(ctx: &mut Context<'_>, operands: &[Value]) -> Vec<u32> {
        let mut slots = Vec::new();
        for (slot, value) in (0_u32..).zip(operands) {
            if let Value::Str(text) = value {
                ctx.constant_text(slot, kind::STR, text).unwrap();
            } else {
                let cell = any_sample(value);
                ctx.scalar(slot, cell.class, cell.bits).unwrap();
            }
            slots.push(slot);
        }
        slots
    }

    /// Runs the character or text row `row` over `operands` and answers what
    /// it wrote and the quota it charged. The operands stay borrowed, and
    /// dropping the result leaves the store as it was: the result is all the
    /// row allocated.
    fn run_text(row: CompilerIntrinsic, operands: &[Value]) -> (Got, u64) {
        in_frame(|ctx| {
            let slots = fill(ctx, operands);
            let cells: Vec<Cell> =
                slots.iter().map(|slot| ctx.slot(*slot).unwrap()).collect();
            let before = ctx.store().live_size();
            ctx.intrinsic(row, &slots, DST, 0).unwrap();
            let after: Vec<Cell> =
                slots.iter().map(|slot| ctx.slot(*slot).unwrap()).collect();
            assert_eq!(cells, after, "operands are borrowed");
            assert_eq!(ctx.trap_record(), None);
            let charge = ctx.take_charge();
            let got = match row {
                CompilerIntrinsic::Integer(_, IntegerOp::ToStr)
                | CompilerIntrinsic::Float(_, FloatOp::ToStr) => {
                    Got::Text(text_in(ctx, DST))
                }
                CompilerIntrinsic::Integer(_, IntegerOp::Parse)
                | CompilerIntrinsic::Float(_, FloatOp::Parse) => {
                    match read_checked(ctx) {
                        Ok(cell) => Got::Ok(cell),
                        Err(error) => Got::Err(error),
                    }
                }
                CompilerIntrinsic::CharFromU32 => {
                    some(ctx, DST).map_or(Got::None, Got::Some)
                }
                _ => Got::Cell(ctx.slot(DST).unwrap()),
            };
            ctx.drop_slot(DST).unwrap();
            assert_eq!(ctx.store().live_size(), before, "{}", row.symbol());
            (got, charge)
        })
    }

    /// Every sample vector of the registry for `char.toU32`, `char.fromU32`
    /// and every `toStr` and `parse` row, run through [`Context::intrinsic`]:
    /// the code the stepper and generated code both reach. The vectors are
    /// written independently of `vibra_native::number`. A text row charges one
    /// unit for each character it wrote or read; a character row charges
    /// nothing. Both errors of `parse` are answered.
    #[test]
    fn every_vector_of_every_character_and_text_row_matches_through_the_context() {
        let mut rows = 0;
        let mut errors = std::collections::BTreeSet::new();
        for row in INTRINSICS {
            let text = is_text_row(*row);
            if !text
                && !matches!(
                    row,
                    CompilerIntrinsic::CharToU32 | CompilerIntrinsic::CharFromU32
                )
            {
                continue;
            }
            rows += 1;
            let mut ran = 0;
            for vector in row.vectors() {
                let (got, charge) = run_text(*row, &vector.operands);
                let want = match &vector.outcome {
                    Outcome::Value(Value::Str(text)) => Got::Text(text.clone()),
                    Outcome::Value(value) => Got::Cell(any_sample(value)),
                    Outcome::Ok(value) => Got::Ok(any_sample(value)),
                    Outcome::Err(error) => {
                        let tag = match *error {
                            "outOfRange" => OUT_OF_RANGE,
                            "invalidFormat" => INVALID_FORMAT,
                            other => panic!("{other}"),
                        };
                        errors.insert(tag);
                        Got::Err(tag)
                    }
                    Outcome::Some(value) => Got::Some(any_sample(value)),
                    Outcome::None => Got::None,
                    other => panic!("unaccounted vector {other:?}"),
                };
                assert_eq!(got, want, "{} {vector:?}", row.symbol());
                let units = match (&want, vector.operands.first()) {
                    (Got::Text(text), _) | (_, Some(Value::Str(text))) => {
                        u64::try_from(text.chars().count()).unwrap()
                    }
                    _ => 0,
                };
                assert_eq!(charge, units, "{} {vector:?}", row.symbol());
                ran += 1;
            }
            assert!(ran > 0, "`{}` has no vector", row.symbol());
        }
        assert_eq!(rows, 22);
        assert_eq!(errors.len(), 2, "both errors of `parse`");
    }

    /// 06 "Character, sequence and dictionary operations": `char.fromU32` is
    /// `none` for every surrogate and every value above U+10FFFF, and `some`
    /// on either side of the surrogates and at the largest scalar; `toU32`
    /// reads the scalar back.
    #[test]
    fn from_u32_checks_the_surrogates_and_the_upper_bound() {
        let from = CompilerIntrinsic::CharFromU32;
        let to = CompilerIntrinsic::CharToU32;
        for (scalar, valid) in [
            (0xD7FF, true),
            (0xD800, false),
            (0xDBFF, false),
            (0xDC00, false),
            (0xDFFF, false),
            (0xE000, true),
            (0x10_FFFF, true),
            (0x11_0000, false),
            (u32::MAX, false),
        ] {
            let (got, charge) = run_text(from, &[Value::U32(scalar)]);
            assert_eq!(charge, 0);
            if valid {
                assert_eq!(got, Got::Some(Cell::i32(scalar)), "{scalar:#x}");
                let character = char::from_u32(scalar).unwrap();
                let (back, _) = run_text(to, &[Value::Char(character)]);
                assert_eq!(back, Got::Cell(Cell::i32(scalar)), "{scalar:#x}");
            } else {
                assert_eq!(got, Got::None, "{scalar:#x}");
            }
        }
    }

    /// 06 "Integer operations": text outside the grammar is `invalidFormat`
    /// whatever its digits, and well-formed digits outside the type are
    /// `outOfRange`, at each bound of each type; `toStr` and `parse` round
    /// trip at both bounds.
    #[test]
    fn parse_tells_a_malformed_text_from_a_well_formed_overflow() {
        for integer in IntegerType::ALL {
            let (low, high) = integer.range();
            let parse = CompilerIntrinsic::Integer(integer, IntegerOp::Parse);
            let to_str = CompilerIntrinsic::Integer(integer, IntegerOp::ToStr);
            for bound in [low, high] {
                let cell = arith::encode(integer, bound).unwrap();
                let (text, _) = in_frame(|ctx| {
                    ctx.scalar(0, cell.class, cell.bits).unwrap();
                    ctx.intrinsic(to_str, &[0], DST, 0).unwrap();
                    (text_in(ctx, DST), ())
                });
                assert_eq!(text, bound.to_string());
                let (back, _) = run_text(parse, &[Value::Str(text)]);
                assert_eq!(back, Got::Ok(cell), "{integer:?}");
            }
            let above = (high + 1).to_string();
            let (got, _) = run_text(parse, &[Value::Str(above.clone())]);
            assert_eq!(got, Got::Err(OUT_OF_RANGE), "{above}");
            for malformed in [
                format!("{above}x"),
                format!(" {high}"),
                "+1".to_owned(),
                String::new(),
                "1_0".to_owned(),
            ] {
                let (got, _) = run_text(parse, &[Value::Str(malformed.clone())]);
                assert_eq!(got, Got::Err(INVALID_FORMAT), "{malformed:?}");
            }
            if integer.is_signed() {
                let below = (low - 1).to_string();
                let (got, _) = run_text(parse, &[Value::Str(below.clone())]);
                assert_eq!(got, Got::Err(OUT_OF_RANGE), "{below}");
            } else {
                let (got, _) = run_text(parse, &[Value::Str("-0".to_owned())]);
                assert_eq!(got, Got::Err(INVALID_FORMAT), "a minus for {integer:?}");
            }
        }
    }

    /// A value that is no value of the row's operand type is a toolchain
    /// defect: a surrogate or a 64-bit cell as a `Char`, a `U32` beyond 32
    /// bits, an atom or a scalar for the text of `parse`, and a cell of
    /// another class for `toStr`.
    #[test]
    fn a_character_or_text_operand_of_another_type_is_a_toolchain_defect() {
        let to_u32 = CompilerIntrinsic::CharToU32;
        defect(
            "a surrogate",
            |ctx| ctx.scalar(0, class::I32, 0xD800).unwrap(),
            to_u32,
            &[0],
        );
        defect(
            "past U+10FFFF",
            |ctx| ctx.scalar(0, class::I32, 0x11_0000).unwrap(),
            to_u32,
            &[0],
        );
        defect(
            "a 64-bit `Char`",
            |ctx| ctx.scalar(0, class::I64, 65).unwrap(),
            to_u32,
            &[0],
        );
        defect(
            "a 64-bit `U32`",
            |ctx| ctx.scalar(0, class::I64, 65).unwrap(),
            CompilerIntrinsic::CharFromU32,
            &[0],
        );
        let parse = CompilerIntrinsic::Integer(IntegerType::I32, IntegerOp::Parse);
        defect(
            "an atom",
            |ctx| ctx.constant_text(0, kind::ATOM, "1").unwrap(),
            parse,
            &[0],
        );
        defect(
            "a scalar",
            |ctx| ctx.scalar(0, class::I32, 1).unwrap(),
            parse,
            &[0],
        );
        let f32_text = CompilerIntrinsic::Float(FloatType::F32, FloatOp::ToStr);
        defect(
            "an `I32` for `F32`",
            |ctx| ctx.scalar(0, class::I32, 0).unwrap(),
            f32_text,
            &[0],
        );
        defect(
            "an `F64` for `F32`",
            |ctx| ctx.scalar(0, class::F64, 0).unwrap(),
            f32_text,
            &[0],
        );
        defect(
            "a byte past 255",
            |ctx| ctx.scalar(0, class::I32, 256).unwrap(),
            CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::ToStr),
            &[0],
        );
    }

    /// The text of `toStr` and the `Result` of `parse` are the allocations of
    /// their rows: a store that cannot hold them ends the run with the host
    /// event, leaves every count as it was and the destination empty, and the
    /// same call succeeds once the memory is back. For `invalidFormat` the
    /// second allocation fails after the first succeeded.
    #[test]
    fn a_text_row_that_cannot_allocate_is_the_memory_host_event() {
        let to_str = CompilerIntrinsic::Integer(IntegerType::I64, IntegerOp::ToStr);
        let parse = CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::Parse);
        let cases: [(CompilerIntrinsic, Value, Got); 3] = [
            (
                to_str,
                Value::I64(i64::MIN),
                Got::Text(i64::MIN.to_string()),
            ),
            (parse, Value::Str("x".to_owned()), Got::Err(INVALID_FORMAT)),
            (parse, Value::Str("7".to_owned()), Got::Ok(Cell::i32(7))),
        ];
        for (row, operand, want) in cases {
            let mut host = Refusing::default();
            let mut ctx = Context::new(LIMIT, 0, &mut host);
            ctx.enter(0, SLOTS).unwrap();
            let slots = fill(&mut ctx, std::slice::from_ref(&operand));
            let baseline = ctx.store().live_size();
            ctx.intrinsic(row, &slots, DST, 0).unwrap();
            let fits = ctx.store().live_size();
            ctx.drop_slot(DST).unwrap();
            assert_eq!(ctx.store().live_size(), baseline);
            let mut host = Refusing::default();
            let mut ctx = Context::new(fits, 0, &mut host);
            ctx.enter(0, SLOTS).unwrap();
            let slots = fill(&mut ctx, std::slice::from_ref(&operand));
            let held = ctx
                .store()
                .alloc(kind::VARIANT, STRIDE_CELLS, 0, 0)
                .unwrap();
            let before = ctx.store().live_size();
            assert_eq!(
                ctx.intrinsic(row, &slots, DST, 0),
                Err(Halt::Exhausted),
                "{}",
                row.symbol()
            );
            assert_eq!(ctx.store().live_size(), before);
            assert_eq!(ctx.slot(DST).unwrap(), Cell::EMPTY);
            assert_eq!(ctx.trap_record(), None);
            assert_eq!(
                ctx.take_charge(),
                0,
                "a row that did not complete charges nothing"
            );
            ctx.store().release(held).unwrap();
            ctx.intrinsic(row, &slots, DST, 0).unwrap();
            let got = match want {
                Got::Text(_) => Got::Text(text_in(&mut ctx, DST)),
                _ => match read_checked(&mut ctx) {
                    Ok(cell) => Got::Ok(cell),
                    Err(error) => Got::Err(error),
                },
            };
            assert_eq!(got, want);
        }
    }

    /// 06 "Floating-point operations" at the exceptional values, through the
    /// context: a NaN of either sign and of several payloads is unequal to
    /// itself and to every other, and is one value of the total order, above
    /// positive infinity; the two zeros are equal and ordered; and a sum that
    /// ties in `F32` is exact in `F64`.
    #[test]
    fn the_exceptional_values_of_each_width_follow_the_specification() {
        let row = |float, op| CompilerIntrinsic::Float(float, op);
        let f32 = |bits: u32| Cell {
            class: class::F32,
            bits: u64::from(bits),
        };
        let f64 = |bits: u64| Cell {
            class: class::F64,
            bits,
        };
        let nans_32 = [0x7FC0_0000, 0xFFC0_0000, 0x7F80_0001, 0xFFFF_FFFF].map(f32);
        let nans_64 = [
            0x7FF8_0000_0000_0000,
            0xFFF8_0000_0000_0000,
            0x7FF0_0000_0000_0001,
            u64::MAX,
        ]
        .map(f64);
        for (float, nans, zero, negative_zero, infinity) in [
            (
                FloatType::F32,
                nans_32,
                f32(0),
                f32(1 << 31),
                f32(0x7F80_0000),
            ),
            (
                FloatType::F64,
                nans_64,
                f64(0),
                f64(1 << 63),
                f64(0x7FF0_0000_0000_0000),
            ),
        ] {
            let equal = row(float, FloatOp::Equal);
            let total = row(float, FloatOp::CompareTotal);
            for left in nans {
                for right in nans {
                    assert_eq!(run_float(equal, &[left, right]), Ok(FALSE));
                    assert_eq!(run_float(total, &[left, right]), Err(EQUAL));
                }
                assert_eq!(run_float(total, &[infinity, left]), Err(LESS));
                assert_eq!(run_float(total, &[left, infinity]), Err(GREATER));
            }
            assert_eq!(run_float(equal, &[zero, negative_zero]), Ok(TRUE));
            assert_eq!(run_float(total, &[negative_zero, zero]), Err(LESS));
            assert_eq!(run_float(total, &[zero, negative_zero]), Err(GREATER));
            assert_eq!(run_float(total, &[zero, zero]), Err(EQUAL));
            assert_eq!(
                run_float(row(float, FloatOp::Neg), &[zero]),
                Ok(negative_zero)
            );
            // `1 / 0` is positive infinity, and `0 / 0` a NaN, as values.
            let div = row(float, FloatOp::Div);
            let one = if float == FloatType::F32 {
                f32(1.0_f32.to_bits())
            } else {
                f64(1.0_f64.to_bits())
            };
            assert_eq!(run_float(div, &[one, zero]), Ok(infinity));
            assert_eq!(
                run_float(div, &[zero, zero]).map(float::canonical),
                Ok(nans[0])
            );
        }
        // `2^24 + 1` ties in `F32` and rounds to the even `2^24`; in `F64` it
        // is exact.
        assert_eq!(
            run_float(
                row(FloatType::F32, FloatOp::Add),
                &[f32(16_777_216.0_f32.to_bits()), f32(1.0_f32.to_bits())]
            ),
            Ok(f32(16_777_216.0_f32.to_bits()))
        );
        assert_eq!(
            run_float(
                row(FloatType::F64, FloatOp::Add),
                &[f64(16_777_216.0_f64.to_bits()), f64(1.0_f64.to_bits())]
            ),
            Ok(f64(16_777_217.0_f64.to_bits()))
        );
    }

    /// `assert.equal` observes its operands, so two NaNs of different signs
    /// and payloads are equal and the two zeros are not (06 "NaN": "Negative
    /// zero is normalized only where an operation says so").
    #[test]
    fn assert_equal_sees_one_nan_and_two_zeros() {
        let floats = |class: u8, left: u64, right: u64| {
            move |ctx: &mut Context<'_>| {
                ctx.scalar(0, class, left).unwrap();
                ctx.scalar(1, class, right).unwrap();
            }
        };
        for (class, left, right) in [
            (class::F64, 0xFFF8_0000_0000_0001, 0x7FF0_0000_0000_0001),
            (class::F64, u64::MAX, 0x7FF8_0000_0000_0000),
            (class::F32, 0xFFC0_0001, 0x7F80_0001),
            (class::F32, 0xFFFF_FFFF, 0x7FC0_0000),
        ] {
            assert_eq!(
                assertion(floats(class, left, right), ASSERT_EQUAL, &[0, 1]),
                (Ok(VOID), None),
                "{left:#x} and {right:#x}"
            );
        }
        for (class, negative_zero) in [(class::F64, 1 << 63), (class::F32, 1 << 31)] {
            let (answer, failure) =
                assertion(floats(class, 0, negative_zero), ASSERT_EQUAL, &[0, 1]);
            assert_eq!(answer, Err(Halt::Failed));
            let scalar = |bits| {
                crate::tree::Tree::new(vec![crate::tree::Node::Scalar { class, bits }])
                    .unwrap()
            };
            assert_eq!(
                failure.and_then(|failure| failure.operands),
                Some((scalar(0), scalar(negative_zero)))
            );
        }
    }

    /// A float row over an operand that is no value of its type is a toolchain
    /// defect: the other width, an integer cell, a reference. An `F32` cell
    /// with a high bit set cannot be written at all.
    #[test]
    fn a_float_row_over_a_wrong_operand_is_a_toolchain_defect() {
        let add_32 = CompilerIntrinsic::Float(FloatType::F32, FloatOp::Add);
        let total_64 = CompilerIntrinsic::Float(FloatType::F64, FloatOp::CompareTotal);
        defect(
            "an `F64` for an `F32`",
            |ctx| {
                ctx.scalar(0, class::F32, 0).unwrap();
                ctx.scalar(1, class::F64, 0).unwrap();
            },
            add_32,
            &[0, 1],
        );
        defect(
            "an integer for an `F32`",
            |ctx| {
                ctx.scalar(0, class::I32, 0).unwrap();
                ctx.scalar(1, class::F32, 0).unwrap();
            },
            add_32,
            &[0, 1],
        );
        defect(
            "an `I64` for an `F64`",
            |ctx| {
                ctx.scalar(0, class::F64, 0).unwrap();
                ctx.scalar(1, class::I64, 0).unwrap();
            },
            total_64,
            &[0, 1],
        );
        defect(
            "a reference for an `F64`",
            |ctx| {
                ctx.constant_text(0, kind::STR, "a").unwrap();
                ctx.scalar(1, class::F64, 0).unwrap();
            },
            total_64,
            &[0, 1],
        );
        in_frame(|ctx| {
            assert_eq!(ctx.scalar(0, class::F32, 1 << 32), Err(Halt::Trap));
            assert_eq!(ctx.trap_record(), Some(DEFECT));
            assert_eq!(ctx.slot(0).unwrap(), Cell::EMPTY);
        });
        in_frame(|ctx| {
            ctx.scalar(0, class::F32, u64::from(u32::MAX)).unwrap();
            ctx.scalar(1, class::F64, u64::MAX).unwrap();
            assert_eq!(ctx.trap_record(), None);
        });
    }

    /// The object of an `Ordering` is the one allocation of a total
    /// comparison: a store that admits nothing more ends the run with the
    /// host event, the destination stays empty, and arithmetic still runs.
    #[test]
    fn a_total_comparison_that_cannot_allocate_is_the_host_event() {
        let compare = CompilerIntrinsic::Float(FloatType::F64, FloatOp::CompareTotal);
        let add = CompilerIntrinsic::Float(FloatType::F64, FloatOp::Add);
        let at = |limit: u64, row: CompilerIntrinsic| {
            let mut host = Refusing::default();
            let mut ctx = Context::new(limit, 0, &mut host);
            ctx.enter(0, SLOTS).ok()?;
            ctx.scalar(0, class::F64, 1.0_f64.to_bits()).unwrap();
            ctx.scalar(1, class::F64, 2.0_f64.to_bits()).unwrap();
            let answer = ctx.intrinsic(row, &[0, 1], DST, 0);
            Some((answer, ctx.slot(DST).unwrap(), ctx.trap_record()))
        };
        let fits = (0..1_000_000_u64)
            .find(|limit| matches!(at(*limit, compare), Some((Ok(()), _, _))))
            .expect("a comparison fits some limit");
        let (answer, dst, trap) = at(fits - 1, compare).expect("the frame fits");
        assert_eq!(answer, Err(Halt::Exhausted));
        assert_eq!(dst, Cell::EMPTY);
        assert_eq!(trap, None);
        let (answer, dst, _) = at(fits - 1, add).expect("the frame fits");
        assert_eq!(answer, Ok(()));
        assert_eq!(
            dst,
            Cell {
                class: class::F64,
                bits: 3.0_f64.to_bits()
            }
        );
    }

    /// Builds in slot `slot` the list of the strings `texts`, through the
    /// slots from `scratch`.
    fn texts(ctx: &mut Context<'_>, slot: u32, scratch: u32, texts: &[&str]) {
        let mut cells = Vec::new();
        for (at, text) in (scratch..).zip(texts) {
            ctx.constant_text(at, kind::STR, text).unwrap();
            cells.push(at);
        }
        ctx.build(slot, kind::LIST, 0, &cells).unwrap();
    }

    /// The strings of the list `cells` holds.
    fn strings(ctx: &mut Context<'_>, cells: &[Cell]) -> Vec<String> {
        cells
            .iter()
            .map(|cell| {
                let text = cell.as_ref().expect("a string");
                ctx.store().text(text).unwrap()
            })
            .collect()
    }

    /// Writes the `U64` `value` to slot `slot`.
    fn bound(ctx: &mut Context<'_>, slot: u32, value: u64) {
        ctx.scalar(slot, class::I64, value).unwrap();
    }

    /// Runs `row` over `operands` and checks they were borrowed.
    fn run_list(ctx: &mut Context<'_>, row: CompilerIntrinsic, operands: &[u32]) {
        let before: Vec<Cell> =
            operands.iter().map(|s| ctx.slot(*s).unwrap()).collect();
        ctx.intrinsic(row, operands, DST, 0).unwrap();
        let after: Vec<Cell> = operands.iter().map(|s| ctx.slot(*s).unwrap()).collect();
        assert_eq!(before, after, "the operands are borrowed");
        assert_eq!(ctx.trap_record(), None);
    }

    /// Releases every slot of the frame, then answers the bytes still live:
    /// the frame alone when every count was balanced.
    fn released(ctx: &mut Context<'_>) -> u64 {
        for slot in 0..SLOTS {
            let cell = ctx.take_slot(slot).unwrap();
            ctx.store().drop_cell(cell).unwrap();
        }
        ctx.live_size()
    }

    /// The bytes of the frame [`in_frame`] enters, with nothing in it.
    fn frame_only() -> u64 {
        in_frame(|ctx| ctx.live_size())
    }

    /// 02 "Dict keys, equality, and order": `list.length` is the number of
    /// elements, a `U64`.
    #[test]
    fn length_counts_the_elements() {
        for names in [&[][..], &["a"], &["a", "b", "a"]] {
            let length = in_frame(|ctx| {
                texts(ctx, 0, 1, names);
                run_list(ctx, LENGTH, &[0]);
                assert_eq!(ctx.take_charge(), 0, "a length is not long work");
                ctx.slot(DST).unwrap()
            });
            assert_eq!(length, Cell::i64(names.len() as u64), "{names:?}");
        }
    }

    /// `list.append` is a new list of the elements and then the item, and
    /// `list.concat` the elements of the left list and then the right one,
    /// each charging the elements it copied. The sources are unchanged.
    #[test]
    fn append_and_concat_keep_the_order_of_their_elements() {
        in_frame(|ctx| {
            texts(ctx, 0, 10, &["a", "b"]);
            ctx.constant_text(1, kind::STR, "c").unwrap();
            run_list(ctx, APPEND, &[0, 1]);
            assert_eq!(ctx.take_charge(), 3);
            let appended = elements(ctx, DST);
            assert_eq!(strings(ctx, &appended), ["a", "b", "c"]);
            let source = elements(ctx, 0);
            assert_eq!(strings(ctx, &source), ["a", "b"]);
        });
        in_frame(|ctx| {
            texts(ctx, 0, 10, &["a"]);
            texts(ctx, 1, 20, &["b", "c"]);
            run_list(ctx, CONCAT, &[0, 1]);
            assert_eq!(ctx.take_charge(), 3);
            let joined = elements(ctx, DST);
            assert_eq!(strings(ctx, &joined), ["a", "b", "c"]);
        });
        // A scalar item, and two empty lists.
        in_frame(|ctx| {
            ctx.build(0, kind::LIST, 0, &[]).unwrap();
            ctx.scalar(1, class::F64, 0x4000_0000_0000_0000).unwrap();
            run_list(ctx, APPEND, &[0, 1]);
            assert_eq!(
                elements(ctx, DST),
                [Cell {
                    class: class::F64,
                    bits: 0x4000_0000_0000_0000
                }]
            );
            ctx.build(2, kind::LIST, 0, &[]).unwrap();
            ctx.intrinsic(CONCAT, &[0, 2], 3, 0).unwrap();
            assert_eq!(elements(ctx, 3), []);
        });
    }

    /// 02 "Dict keys, equality, and order": `list.slice` is the half-open
    /// range `start..end` in `some`, or `none` when `start` exceeds `end` or
    /// `end` exceeds the length. An empty range at the end is `some` of the
    /// empty list. A bound that does not fit 32 bits is compared as the `U64`
    /// it is, so `2^32 + 1` is past the end, never `1`.
    #[test]
    fn slice_answers_the_half_open_range_or_none() {
        let slice = |start: u64, end: u64| {
            in_frame(|ctx| {
                texts(ctx, 0, 10, &["a", "b", "c"]);
                bound(ctx, 1, start);
                bound(ctx, 2, end);
                run_list(ctx, SLICE, &[0, 1, 2]);
                let charge = ctx.take_charge();
                let part = some(ctx, DST).map(|list| {
                    let list = list.as_ref().expect("a list");
                    let store = ctx.store();
                    assert_eq!(store.kind(list).unwrap(), kind::LIST);
                    let cells: Vec<Cell> = (0..store.len(list).unwrap())
                        .map(|index| store.cell(list, index).unwrap())
                        .collect();
                    strings(ctx, &cells)
                });
                (part, charge)
            })
        };
        let some = |items: &[&str]| {
            Some(
                items
                    .iter()
                    .map(|item| (*item).to_owned())
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(slice(1, 3), (some(&["b", "c"]), 2));
        assert_eq!(slice(0, 3), (some(&["a", "b", "c"]), 3));
        assert_eq!(slice(0, 0), (some(&[]), 0));
        assert_eq!(slice(3, 3), (some(&[]), 0), "an empty range at the end");
        assert_eq!(slice(1, 1), (some(&[]), 0));
        for (start, end) in [
            (2, 1),
            (0, 4),
            (4, 4),
            (3, 2),
            (0, u64::MAX),
            (u64::MAX, u64::MAX),
            (u64::MAX, 0),
            ((1 << 32) + 1, (1 << 32) + 2),
            (0, (1 << 32) + 1),
        ] {
            assert_eq!(slice(start, end), (None, 0), "{start}..{end}");
        }
    }

    /// A slice and a concatenation hold their own references: after every
    /// source is released, the result still reads its elements, and once it
    /// is released too, nothing but the frame is live. An element held twice,
    /// and a list concatenated with itself, are counted for each place.
    #[test]
    fn a_result_keeps_its_elements_after_the_sources_are_released() {
        let frame = frame_only();
        in_frame(|ctx| {
            texts(ctx, 0, 10, &["a", "b", "c"]);
            bound(ctx, 1, 1);
            bound(ctx, 2, 3);
            run_list(ctx, SLICE, &[0, 1, 2]);
            for slot in [0, 10, 11, 12] {
                let cell = ctx.take_slot(slot).unwrap();
                ctx.store().drop_cell(cell).unwrap();
            }
            let part = some(ctx, DST).expect("some");
            let held = ctx.store().len(part.as_ref().unwrap()).unwrap();
            assert_eq!(held, 2);
            let cells: Vec<Cell> = (0..held)
                .map(|index| ctx.store().cell(part.as_ref().unwrap(), index).unwrap())
                .collect();
            assert_eq!(strings(ctx, &cells), ["b", "c"]);
            assert_eq!(released(ctx), frame);
        });
        in_frame(|ctx| {
            // `[s s]` concatenated with itself holds `s` four times.
            ctx.constant_text(10, kind::STR, "s").unwrap();
            let s = ctx.slot(10).unwrap();
            ctx.store().dup_cell(s).unwrap();
            ctx.set_slot(11, s).unwrap();
            ctx.build(0, kind::LIST, 0, &[10, 11]).unwrap();
            run_list(ctx, CONCAT, &[0, 0]);
            let source = ctx.take_slot(0).unwrap();
            ctx.store().drop_cell(source).unwrap();
            let joined = elements(ctx, DST);
            assert_eq!(strings(ctx, &joined), ["s", "s", "s", "s"]);
            // Each of the four places releases one reference.
            assert_eq!(released(ctx), frame);
        });
        in_frame(|ctx| {
            texts(ctx, 0, 10, &["x"]);
            ctx.constant_text(1, kind::STR, "y").unwrap();
            run_list(ctx, APPEND, &[0, 1]);
            for slot in [0, 1] {
                let cell = ctx.take_slot(slot).unwrap();
                ctx.store().drop_cell(cell).unwrap();
            }
            let appended = elements(ctx, DST);
            assert_eq!(strings(ctx, &appended), ["x", "y"]);
            assert_eq!(released(ctx), frame);
        });
    }

    const NEXT: CompilerIntrinsic = CompilerIntrinsic::ListNext;
    const DICT_NEXT: CompilerIntrinsic = CompilerIntrinsic::DictNext;

    /// Builds in slot `slot` the dict of `entries`, a list of tuples in key
    /// order, through the slots from `scratch`.
    fn dict(ctx: &mut Context<'_>, slot: u32, scratch: u32, entries: &[(u32, &str)]) {
        let mut cells = Vec::new();
        for (at, (key, value)) in (scratch..).step_by(3).zip(entries) {
            ctx.scalar(at + 1, class::I32, u64::from(*key)).unwrap();
            ctx.constant_text(at + 2, kind::STR, value).unwrap();
            ctx.build(at, kind::TUPLE, 0, &[at + 1, at + 2]).unwrap();
            cells.push(at);
        }
        ctx.build(slot, kind::LIST, 0, &cells).unwrap();
    }

    /// The item and the elements of the remainder of the step in slot `slot`,
    /// or `None` when it is `none`.
    fn stepped(ctx: &mut Context<'_>, slot: u32) -> Option<(Cell, Vec<Cell>)> {
        let pair = some(ctx, slot)?.as_ref().expect("a pair");
        let store = ctx.store();
        assert_eq!(store.kind(pair).unwrap(), kind::TUPLE);
        assert_eq!(store.len(pair).unwrap(), 2);
        let item = store.cell(pair, 0).unwrap();
        let rest = store.cell(pair, 1).unwrap().as_ref().expect("a remainder");
        assert_eq!(store.kind(rest).unwrap(), kind::LIST);
        let rest = (0..store.len(rest).unwrap())
            .map(|index| store.cell(rest, index).unwrap())
            .collect();
        Some((item, rest))
    }

    /// 02 "Iteration": a step is the first element and the remaining
    /// iterator, or `none` when there is none; the same input takes the same
    /// step again.
    #[test]
    fn next_answers_the_first_element_and_the_remainder() {
        for names in [&[][..], &["a"], &["a", "b", "c"]] {
            in_frame(|ctx| {
                texts(ctx, 0, 10, names);
                for _ in 0..2 {
                    run_list(ctx, NEXT, &[0]);
                    let copied = names.len().saturating_sub(1);
                    assert_eq!(ctx.take_charge(), copied as u64, "{names:?}");
                    let read = stepped(ctx, DST).map(|(item, rest)| {
                        (strings(ctx, &[item]).remove(0), strings(ctx, &rest))
                    });
                    let expected = names.split_first().map(|(first, rest)| {
                        (
                            (*first).to_owned(),
                            rest.iter().map(|s| (*s).to_owned()).collect(),
                        )
                    });
                    assert_eq!(read, expected, "{names:?}");
                    let step = ctx.take_slot(DST).unwrap();
                    ctx.store().drop_cell(step).unwrap();
                }
                let source = elements(ctx, 0);
                assert_eq!(strings(ctx, &source), names, "the source is unchanged");
            });
        }
        // An element of a scalar class keeps its class.
        in_frame(|ctx| {
            ctx.scalar(1, class::F64, 1 << 62).unwrap();
            ctx.build(0, kind::LIST, 0, &[1]).unwrap();
            run_list(ctx, NEXT, &[0]);
            let item = Cell {
                class: class::F64,
                bits: 1 << 62,
            };
            assert_eq!(stepped(ctx, DST), Some((item, Vec::new())));
        });
    }

    /// The item of a dict is its first entry, a pair inside the pair of the
    /// step, and the remainder holds the later entries.
    #[test]
    fn dict_next_answers_the_first_entry_and_the_later_ones() {
        in_frame(|ctx| {
            dict(ctx, 0, 10, &[(1, "one"), (2, "two")]);
            run_list(ctx, DICT_NEXT, &[0]);
            let (item, rest) = stepped(ctx, DST).expect("an entry");
            assert_eq!(rest.len(), 1);
            for (entry, key, value) in [(item, 1, "one"), (rest[0], 2, "two")] {
                let entry = entry.as_ref().expect("an entry");
                assert_eq!(ctx.store().kind(entry).unwrap(), kind::TUPLE);
                assert_eq!(ctx.store().cell(entry, 0).unwrap(), Cell::i32(key));
                let text = ctx.store().cell(entry, 1).unwrap();
                assert_eq!(strings(ctx, &[text]), [value]);
            }
        });
        in_frame(|ctx| {
            dict(ctx, 0, 10, &[]);
            run_list(ctx, DICT_NEXT, &[0]);
            assert_eq!(stepped(ctx, DST), None);
        });
    }

    /// Two steps of one input are independent: each reads its elements after
    /// the input and the other step are released, and once every slot is
    /// empty nothing but the frame is live.
    #[test]
    fn a_step_outlives_its_input_and_the_other_consumers() {
        let frame = frame_only();
        in_frame(|ctx| {
            texts(ctx, 0, 10, &["a", "b", "c"]);
            ctx.intrinsic(NEXT, &[0], 1, 0).unwrap();
            ctx.intrinsic(NEXT, &[0], 2, 0).unwrap();
            for slot in [0, 1] {
                let cell = ctx.take_slot(slot).unwrap();
                ctx.store().drop_cell(cell).unwrap();
            }
            let (item, rest) = stepped(ctx, 2).expect("a step");
            assert_eq!(strings(ctx, &[item]), ["a"]);
            assert_eq!(strings(ctx, &rest), ["b", "c"]);
            assert_eq!(released(ctx), frame);
        });
        in_frame(|ctx| {
            dict(ctx, 0, 10, &[(1, "one"), (2, "two")]);
            run_list(ctx, DICT_NEXT, &[0]);
            assert_eq!(released(ctx), frame);
        });
    }

    /// A step over an operand that is no sequence, or `dict.next` over a list
    /// whose first element is no entry, is a toolchain defect.
    #[test]
    fn a_step_over_a_wrong_operand_is_a_toolchain_defect() {
        for row in [NEXT, DICT_NEXT] {
            defect(
                "a scalar for the sequence",
                |ctx| ctx.scalar(0, class::I32, 0).unwrap(),
                row,
                &[0],
            );
            defect(
                "a string for the sequence",
                |ctx| ctx.constant_text(0, kind::STR, "a").unwrap(),
                row,
                &[0],
            );
        }
        defect(
            "a scalar for an entry",
            |ctx| {
                ctx.scalar(1, class::I32, 0).unwrap();
                ctx.build(0, kind::LIST, 0, &[1]).unwrap();
            },
            DICT_NEXT,
            &[0],
        );
        defect(
            "a tuple of one cell for an entry",
            |ctx| {
                ctx.scalar(2, class::I32, 0).unwrap();
                ctx.build(1, kind::TUPLE, 0, &[2]).unwrap();
                ctx.build(0, kind::LIST, 0, &[1]).unwrap();
            },
            DICT_NEXT,
            &[0],
        );
    }

    /// The memory host event at every allocation a sequence row makes: the    /// destination stays empty, no quota is charged, and every count is as
    /// it was, so releasing the frame leaves nothing live.
    #[test]
    fn sequence_allocation_failure_is_the_host_event_and_balanced() {
        let frame = frame_only();
        // The row over a sequence, at the store limit `limit`,
        // or `None` when the operands themselves do not fit.
        let at = |limit: u64, row: CompilerIntrinsic| {
            let mut host = Refusing::default();
            let mut ctx = Context::new(limit, 0, &mut host);
            ctx.enter(0, SLOTS).ok()?;
            if matches!(
                row,
                CompilerIntrinsic::BytesToList
                    | CompilerIntrinsic::BytesSlice
                    | CompilerIntrinsic::BytesConcat
            ) {
                let source = ctx.store().new_bytes(kind::BYTES, &[0, 128, 255]).ok()?;
                ctx.set_slot(0, Cell::reference(source)).ok()?;
            } else if row == CompilerIntrinsic::BytesFromList {
                ctx.scalar(10, class::I32, 255).ok()?;
                ctx.build(0, kind::LIST, 0, &[10]).ok()?;
            } else {
                let mut cells = Vec::new();
                for (slot, text) in (10_u32..).zip(["a", "b", "c"]) {
                    ctx.constant_text(slot, kind::STR, text).ok()?;
                    cells.push(slot);
                }
                ctx.build(0, kind::LIST, 0, &cells).ok()?;
            }
            ctx.scalar(1, class::I64, 0).unwrap();
            ctx.scalar(2, class::I64, 3).unwrap();
            let operands: &[u32] = match row {
                APPEND => &[0, 1],
                NEXT
                | CompilerIntrinsic::BytesFromList
                | CompilerIntrinsic::BytesToList => &[0],
                CONCAT | CompilerIntrinsic::BytesConcat => &[0, 0],
                _ => &[0, 1, 2],
            };
            let answer = ctx.intrinsic(row, operands, DST, 0);
            let dst = ctx.slot(DST).unwrap();
            let charge = ctx.take_charge();
            let trap = ctx.trap_record();
            Some((answer, dst, charge, trap, released(&mut ctx)))
        };
        for row in [
            APPEND,
            CONCAT,
            SLICE,
            NEXT,
            CompilerIntrinsic::BytesFromList,
            CompilerIntrinsic::BytesToList,
            CompilerIntrinsic::BytesSlice,
            CompilerIntrinsic::BytesConcat,
        ] {
            let fits = (0..1_000_000_u64)
                .find(|limit| matches!(at(*limit, row), Some((Ok(()), ..))))
                .expect("the row fits some limit");
            let mut refused = 0;
            for limit in (0..fits).rev() {
                let Some((answer, dst, charge, trap, live)) = at(limit, row) else {
                    break;
                };
                assert_eq!(answer, Err(Halt::Exhausted), "{} at {limit}", row.symbol());
                assert_eq!(dst, Cell::EMPTY);
                assert_eq!(charge, 0);
                assert_eq!(trap, None);
                assert_eq!(live, frame, "{} at {limit}: balanced", row.symbol());
                refused += 1;
            }
            assert!(refused > 0, "{}: no limit refused it", row.symbol());
        }
    }

    /// A list row over an operand that is no value of its parameter is a
    /// toolchain defect: a scalar or a string for a list, a 32-bit bound, or a
    /// descriptor for an item.
    #[test]
    fn a_list_row_over_a_wrong_operand_is_a_toolchain_defect() {
        defect(
            "a scalar for the list of `list.length`",
            |ctx| ctx.scalar(0, class::I32, 0).unwrap(),
            LENGTH,
            &[0],
        );
        defect(
            "a string for the list of `list.concat`",
            |ctx| {
                ctx.constant_text(0, kind::STR, "a").unwrap();
                ctx.build(1, kind::LIST, 0, &[]).unwrap();
            },
            CONCAT,
            &[1, 0],
        );
        defect(
            "a 32-bit bound",
            |ctx| {
                ctx.build(0, kind::LIST, 0, &[]).unwrap();
                ctx.scalar(1, class::I32, 0).unwrap();
                ctx.scalar(2, class::I64, 0).unwrap();
            },
            SLICE,
            &[0, 1, 2],
        );
        defect(
            "a tuple for a list",
            |ctx| {
                ctx.build(0, kind::TUPLE, 0, &[]).unwrap();
                ctx.scalar(1, class::I32, 0).unwrap();
            },
            APPEND,
            &[0, 1],
        );
    }
}
