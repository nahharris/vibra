//! Plain and checked integer operations.
//!
//! `docs/spec/06-runtime.md`, "Integer operations", defines the plain integer
//! operations: a result past the type saturates at its nearest bound, so
//! overflow never wraps. This module is the only place the
//! runtime computes them. The reference stepper and generated code both reach it
//! through [`crate::Context::scalar_op`] and [`crate::Context::intrinsic`].
//!
//! # Representation
//!
//! A value of an integer type lives in a [`Cell`]. A type of at most 32 bits is
//! an `I32` cell holding the value canonically: a signed type sign-extended to
//! 32 bits, an unsigned one zero-extended. A 64-bit type is an `I64` cell
//! holding all 64 bits. This is the representation the lowering writes for a
//! literal.
//!
//! Operands widen to `i128`. Plain operations clamp to the type bounds.
//! Checked operations test the exact result before encoding. A product
//! beyond `i128` also exceeds every integer type.
//!
//! # What has no answer
//!
//! [`apply`] answers `None` when an operand precondition fails: an operand
//! whose class is not the type's class, an operand outside the type's range,
//! or a zero divisor. A caller must ensure a non-zero divisor before invoking
//! internal [`IntOp::Div`] or [`IntOp::Rem`], so a zero divisor here is a
//! defect of the program, and [`crate::Context::scalar_op`] records the trap
//! of a toolchain defect for every `None`. Internal [`IntOp::Div`] saturates
//! the signed minimum divided by `-1` to the signed maximum; the source-level
//! checked operation `divChecked` reports `overflow` (06 Integer operations)
//! and is distinct from this internal scalar operation.

use vibra_ir::arena::class;
use vibra_ir::external::{IntegerOp, IntegerType};

use crate::store::Cell;

/// An operation over two integers of one type. A shift takes a `u32` amount as
/// its second operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntOp {
    /// `add`: the sum, saturated at the bounds of the type.
    Add,
    /// `sub`: the difference, saturated at the bounds of the type.
    Sub,
    /// `mul`: the product, saturated at the bounds of the type.
    Mul,
    /// `div`: the quotient truncated toward zero, saturated, so the signed
    /// minimum divided by `-1` is the maximum.
    Div,
    /// `rem`: the remainder with the dividend's sign, so the signed minimum and
    /// `-1` give `0`.
    Rem,
    /// `shiftLeft`: `left * 2^amount` saturated, for every amount.
    ShiftLeft,
    /// `shiftRight`: `floor(left / 2^amount)`, for every amount.
    ShiftRight,
    /// Equality, an `I32` `0` or `1`.
    Equal,
    /// Less-than in the order of the type, an `I32` `0` or `1`.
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

    /// Whether the second operand is a `u32` shift amount instead of a value of
    /// the operation's type.
    #[must_use]
    pub const fn takes_amount(self) -> bool {
        matches!(self, Self::ShiftLeft | Self::ShiftRight)
    }
}

/// The exact integer a cell holds as a value of `integer`, or `None` when the
/// cell is not a canonical value of the type.
pub(crate) fn decode(cell: Cell, integer: IntegerType) -> Option<i128> {
    let signed = integer.is_signed();
    let value = if integer.bits() == 64 {
        if cell.class != class::I64 {
            return None;
        }
        if signed {
            i128::from(i64::from_ne_bytes(cell.bits.to_ne_bytes()))
        } else {
            i128::from(cell.bits)
        }
    } else {
        if cell.class != class::I32 {
            return None;
        }
        let bits = u32::try_from(cell.bits).ok()?;
        if signed {
            i128::from(i32::from_ne_bytes(bits.to_ne_bytes()))
        } else {
            i128::from(bits)
        }
    };
    let (low, high) = integer.range();
    (low..=high).contains(&value).then_some(value)
}

/// The cell for `value`, which lies in the range of `integer`.
pub(crate) fn encode(integer: IntegerType, value: i128) -> Option<Cell> {
    if integer.bits() == 64 {
        let bits = u64::try_from(value & i128::from(u64::MAX)).ok()?;
        Some(Cell::i64(bits))
    } else {
        let bits = u32::try_from(value & i128::from(u32::MAX)).ok()?;
        Some(Cell::i32(bits))
    }
}

/// Declaration indices of the cases of the checked library type.
pub(crate) enum ArithmeticError {
    Overflow = 0,
    DivisionByZero = 1,
    InvalidShift = 2,
}

/// A malformed operand has no answer. Arithmetic failures are ordinary
/// values. Widening before division makes even I64::MIN / -1 representable.
pub(crate) fn checked(
    op: IntegerOp,
    integer: IntegerType,
    left: Cell,
    right: Option<Cell>,
) -> Option<Result<Cell, ArithmeticError>> {
    use ArithmeticError::{DivisionByZero, InvalidShift, Overflow};
    let a = decode(left, integer)?;
    let exact = match (op, right) {
        (IntegerOp::NegChecked, None) if integer.is_signed() => -a,
        (IntegerOp::ShiftLeftChecked | IntegerOp::ShiftRightChecked, Some(cell)) => {
            let amount = u32::try_from(decode(cell, IntegerType::U32)?).ok()?;
            if amount >= integer.bits() {
                return Some(Err(InvalidShift));
            }
            // A U64 shifted by at most 63 still fits in signed i128.
            if op == IntegerOp::ShiftLeftChecked {
                a << amount
            } else {
                a >> amount
            }
        }
        (_, Some(cell)) => {
            let b = decode(cell, integer)?;
            match op {
                IntegerOp::AddChecked => a + b,
                IntegerOp::SubChecked => a - b,
                IntegerOp::MulChecked => {
                    let Some(product) = a.checked_mul(b) else {
                        return Some(Err(Overflow));
                    };
                    product
                }
                IntegerOp::DivChecked | IntegerOp::RemChecked if b == 0 => {
                    return Some(Err(DivisionByZero));
                }
                IntegerOp::DivChecked => a.checked_div(b)?,
                IntegerOp::RemChecked => a.checked_rem(b)?,
                _ => return None,
            }
        }
        _ => return None,
    };
    let (low, high) = integer.range();
    if (low..=high).contains(&exact) {
        Some(Ok(encode(integer, exact)?))
    } else {
        Some(Err(Overflow))
    }
}

/// Applies `op` at `integer` to the cells `left` and `right`.
///
/// `None` for an input a verified program never gives: see the module
/// documentation. The result of every operation is a cell of the type, except
/// that [`IntOp::Equal`] and [`IntOp::Less`] answer an `I32` `0` or `1`.
#[must_use]
pub fn apply(op: IntOp, integer: IntegerType, left: Cell, right: Cell) -> Option<Cell> {
    let (low, high) = integer.range();
    let left = decode(left, integer)?;
    let saturated = |exact: i128| exact.clamp(low, high);
    let result = if op.takes_amount() {
        let amount = decode(right, IntegerType::U32)?;
        match op {
            IntOp::ShiftLeft => {
                if left == 0 {
                    0
                } else if amount >= 64 {
                    // Any nonzero value shifted by 64 is past every bound.
                    if left < 0 { low } else { high }
                } else {
                    saturated(left << u32::try_from(amount).ok()?)
                }
            }
            // `floor(left / 2^amount)` is the arithmetic shift, and past the
            // width of the widest carrier it is `0` or `-1` by the sign.
            _ => left >> u32::try_from(amount.min(127)).ok()?,
        }
    } else {
        let right = decode(right, integer)?;
        match op {
            IntOp::Add => saturated(left + right),
            IntOp::Sub => saturated(left - right),
            // The product of two 64-bit values can leave `i128`; the saturating
            // product keeps its sign, and the clamp does the rest.
            IntOp::Mul => saturated(left.saturating_mul(right)),
            IntOp::Div => saturated(left.checked_div(right)?),
            IntOp::Rem => left.checked_rem(right)?,
            IntOp::Equal => return Some(Cell::i32(u32::from(left == right))),
            _ => return Some(Cell::i32(u32::from(left < right))),
        }
    };
    encode(integer, result)
}

#[cfg(test)]
#[allow(
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    clippy::expect_used
)]
mod tests {
    use std::collections::HashSet;

    use vibra_ir::Value;
    use vibra_ir::external::{CompilerIntrinsic, IntegerOp, Outcome};

    use super::*;

    /// The cell of a sample operand.
    fn cell(value: &Value) -> Cell {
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

    /// The zero of `integer`, in the cell of its class.
    fn zero(integer: IntegerType) -> Cell {
        if integer.bits() == 64 {
            Cell::i64(0)
        } else {
            Cell::i32(0)
        }
    }

    /// Minimum number of exercised sample vectors required beside full pair
    /// coverage, guarding against shrinking the vector suite to one point per
    /// pair.
    const MIN_EXERCISED_VECTORS: usize = 10_000;

    /// Verifies that the vector run covered all 72 `(op, integer)` pairs,
    /// exercised more than [`MIN_EXERCISED_VECTORS`] vectors, and checked the
    /// signed minimum / `-1` overflow vector for every signed width.
    fn check_vector_coverage(
        exercised: usize,
        covered: &HashSet<(IntOp, IntegerType)>,
        signed_min_overflows: &HashSet<IntegerType>,
    ) -> Result<(), String> {
        if exercised <= MIN_EXERCISED_VECTORS {
            return Err(format!(
                "exercised only {exercised} vectors; expected more than {MIN_EXERCISED_VECTORS}"
            ));
        }
        for integer in IntegerType::ALL {
            for op in IntOp::ALL {
                if !covered.contains(&(op, integer)) {
                    return Err(format!("no vector ran {op:?} at {integer:?}"));
                }
            }
            if integer.is_signed() && !signed_min_overflows.contains(&integer) {
                return Err(format!(
                    "no signed minimum / -1 overflow vector ran for {integer:?}"
                ));
            }
        }
        Ok(())
    }

    /// The sample vectors of `vibra_ir::external`, which every executor is
    /// held to, run through the Nexus operation.
    ///
    /// `neg` and `compare` are not operations of their own here: `neg` is
    /// checked as `0 - x` and `compare` as `less` and `equal`, so they are
    /// covered by the same vectors through those operations. The registry has
    /// no plain division, so internal `div` and `rem` are held to its checked
    /// rows: where `divChecked` or `remChecked` answers a value the operation
    /// answers that value, where the row answers `divisionByZero` the
    /// operation has no answer, and where `divChecked` answers `overflow` for
    /// a signed width's minimum divided by `-1` (06 Integer operations)
    /// internal saturating `IntOp::Div` answers the signed maximum.
    #[test]
    fn every_vector_of_the_plain_integer_operations_matches() {
        let mut covered = HashSet::new();
        let mut exercised: usize = 0;
        let mut signed_min_overflows = HashSet::new();
        for intrinsic in CompilerIntrinsic::all() {
            let CompilerIntrinsic::Integer(integer, op) = intrinsic else {
                continue;
            };
            // The rows whose samples are run below; the operands of every
            // other row are not all integers.
            if !matches!(
                op,
                IntegerOp::Add
                    | IntegerOp::Sub
                    | IntegerOp::Mul
                    | IntegerOp::Neg
                    | IntegerOp::ShiftLeft
                    | IntegerOp::ShiftRight
                    | IntegerOp::Equal
                    | IntegerOp::Compare
                    | IntegerOp::DivChecked
                    | IntegerOp::RemChecked
            ) {
                continue;
            }
            for vector in intrinsic.vectors() {
                let operands = vector.operands.iter().map(cell).collect::<Vec<_>>();
                let binary = |op: IntOp| apply(op, integer, operands[0], operands[1]);
                let ran = match (op, &vector.outcome) {
                    (IntegerOp::Add, Outcome::Value(want)) => {
                        assert_eq!(binary(IntOp::Add), Some(cell(want)), "{vector:?}");
                        IntOp::Add
                    }
                    (IntegerOp::Sub, Outcome::Value(want)) => {
                        assert_eq!(binary(IntOp::Sub), Some(cell(want)), "{vector:?}");
                        IntOp::Sub
                    }
                    (IntegerOp::Mul, Outcome::Value(want)) => {
                        assert_eq!(binary(IntOp::Mul), Some(cell(want)), "{vector:?}");
                        IntOp::Mul
                    }
                    (IntegerOp::ShiftLeft, Outcome::Value(want)) => {
                        let got = binary(IntOp::ShiftLeft);
                        assert_eq!(got, Some(cell(want)), "{vector:?}");
                        IntOp::ShiftLeft
                    }
                    (IntegerOp::ShiftRight, Outcome::Value(want)) => {
                        let got = binary(IntOp::ShiftRight);
                        assert_eq!(got, Some(cell(want)), "{vector:?}");
                        IntOp::ShiftRight
                    }
                    (IntegerOp::Neg, Outcome::Value(want)) => {
                        let got =
                            apply(IntOp::Sub, integer, zero(integer), operands[0]);
                        assert_eq!(got, Some(cell(want)), "{vector:?}");
                        IntOp::Sub
                    }
                    (IntegerOp::Equal, Outcome::Value(want)) => {
                        let want = Cell::i32(u32::from(*want == Value::bool(true)));
                        assert_eq!(binary(IntOp::Equal), Some(want), "{vector:?}");
                        IntOp::Equal
                    }
                    (IntegerOp::Compare, Outcome::Order(order)) => {
                        let got = match (binary(IntOp::Less), binary(IntOp::Equal)) {
                            (Some(less), _) if less.bits == 1 => "less",
                            (_, Some(equal)) if equal.bits == 1 => "equal",
                            _ => "greater",
                        };
                        assert_eq!(got, *order, "{vector:?}");
                        IntOp::Less
                    }
                    (IntegerOp::DivChecked, Outcome::Ok(want)) => {
                        assert_eq!(binary(IntOp::Div), Some(cell(want)), "{vector:?}");
                        IntOp::Div
                    }
                    (IntegerOp::RemChecked, Outcome::Ok(want)) => {
                        assert_eq!(binary(IntOp::Rem), Some(cell(want)), "{vector:?}");
                        IntOp::Rem
                    }
                    (IntegerOp::DivChecked, Outcome::Err("divisionByZero")) => {
                        assert_eq!(binary(IntOp::Div), None, "{vector:?}");
                        IntOp::Div
                    }
                    (IntegerOp::RemChecked, Outcome::Err("divisionByZero")) => {
                        assert_eq!(binary(IntOp::Rem), None, "{vector:?}");
                        IntOp::Rem
                    }
                    (IntegerOp::DivChecked, Outcome::Err("overflow")) => {
                        // 06 Integer operations: `divChecked` reports `overflow`
                        // for the signed minimum divided by `-1`; Nexus's
                        // internal saturating `IntOp::Div` clamps to the signed
                        // maximum.
                        let (_, high) = integer.range();
                        assert!(integer.is_signed(), "unsigned overflow: {vector:?}");
                        assert_eq!(
                            binary(IntOp::Div),
                            encode(integer, high),
                            "{vector:?}"
                        );
                        assert!(
                            signed_min_overflows.insert(integer),
                            "duplicate overflow vector for {integer:?}"
                        );
                        IntOp::Div
                    }
                    other => {
                        panic!("unaccounted integer vector: {other:?} ({vector:?})")
                    }
                };
                covered.insert((ran, integer));
                exercised += 1;
            }
        }
        if let Err(reason) =
            check_vector_coverage(exercised, &covered, &signed_min_overflows)
        {
            panic!("{reason}");
        }
    }

    #[test]
    fn shrinking_to_one_vector_per_pair_fails_the_size_safeguard() {
        let mut all_pairs = HashSet::new();
        for integer in IntegerType::ALL {
            for op in IntOp::ALL {
                all_pairs.insert((op, integer));
            }
        }
        let signed = HashSet::from([
            IntegerType::I8,
            IntegerType::I16,
            IntegerType::I32,
            IntegerType::I64,
        ]);
        let err = check_vector_coverage(all_pairs.len(), &all_pairs, &signed)
            .expect_err("72 vectors must not pass the size safeguard");
        assert!(err.contains("72"), "{err}");

        // Missing any signed width's minimum / -1 overflow vector fails too.
        let mut missing_i8 = signed;
        missing_i8.remove(&IntegerType::I8);
        let err =
            check_vector_coverage(MIN_EXERCISED_VECTORS + 1, &all_pairs, &missing_i8)
                .expect_err("missing I8 min/-1 must fail");
        assert!(err.contains("I8"), "{err}");
    }

    #[test]
    fn what_has_no_answer_is_none() {
        let one = Cell::i32(1);
        // A zero divisor, in a division and a remainder.
        let zero = Cell::i32(0);
        assert_eq!(apply(IntOp::Div, IntegerType::I32, one, zero), None);
        assert_eq!(apply(IntOp::Rem, IntegerType::U8, one, zero), None);
        // The wrong class: a 32-bit cell for a 64-bit type and the reverse.
        assert_eq!(apply(IntOp::Add, IntegerType::U64, one, one), None);
        assert_eq!(
            apply(IntOp::Add, IntegerType::U32, Cell::i64(1), Cell::i64(1)),
            None
        );
        // A value outside the type: 300 is not a `u8`, and a `u8` is not
        // sign-extended.
        assert_eq!(
            apply(IntOp::Add, IntegerType::U8, Cell::i32(300), one),
            None
        );
        assert_eq!(
            apply(IntOp::Add, IntegerType::I8, Cell::i32(200), one),
            None
        );
        // A shift amount that is not a `u32` cell.
        assert_eq!(
            apply(
                IntOp::ShiftLeft,
                IntegerType::U64,
                Cell::i64(1),
                Cell::i64(1)
            ),
            None
        );
    }

    #[test]
    fn the_exceptional_inputs_follow_the_specification() {
        // For every signed width, internal saturating `IntOp::Div` clamps the
        // signed minimum divided by `-1` to the signed maximum, and `IntOp::Rem`
        // answers `0` (distinct from `divChecked`, which reports `overflow` per
        // 06 Integer operations).
        for integer in [
            IntegerType::I8,
            IntegerType::I16,
            IntegerType::I32,
            IntegerType::I64,
        ] {
            let (low, high) = integer.range();
            let minimum = encode(integer, low).unwrap();
            let minus_one = encode(integer, -1).unwrap();
            let maximum = encode(integer, high).unwrap();
            assert_eq!(
                apply(IntOp::Div, integer, minimum, minus_one),
                Some(maximum),
                "{integer:?} min / -1"
            );
            assert_eq!(
                apply(IntOp::Rem, integer, minimum, minus_one),
                Some(zero(integer)),
                "{integer:?} min % -1"
            );
        }
        // A product past 128 bits still saturates by its sign.
        assert_eq!(
            apply(
                IntOp::Mul,
                IntegerType::U64,
                Cell::i64(u64::MAX),
                Cell::i64(u64::MAX)
            ),
            Some(Cell::i64(u64::MAX))
        );
        // A shift left by 63 of the largest `u64` stays inside `i128` and
        // saturates; zero stays zero for every amount.
        assert_eq!(
            apply(
                IntOp::ShiftLeft,
                IntegerType::U64,
                Cell::i64(u64::MAX),
                Cell::i32(63)
            ),
            Some(Cell::i64(u64::MAX))
        );
        assert_eq!(
            apply(
                IntOp::ShiftLeft,
                IntegerType::I8,
                Cell::i32(0),
                Cell::i32(u32::MAX)
            ),
            Some(Cell::i32(0))
        );
    }
}
