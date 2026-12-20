//! Floating-point operations.
//!
//! `docs/spec/06-runtime.md`, "Floating-point operations", defines them: `add`,
//! `sub`, `mul` and `div` are IEEE 754, round to nearest, ties to even, at the
//! precision of the operand type; `neg` is IEEE negation; `equal` is IEEE
//! equality, so a NaN is unequal to itself and the two zeros are equal; and
//! `compareTotal` is the IEEE `totalOrder` over canonicalized values, so the
//! negative zero is below the positive one and the one NaN is above positive
//! infinity. This module is the only place the runtime computes them. The
//! reference stepper and generated code both reach it through
//! [`crate::Context::intrinsic`].
//!
//! # Representation
//!
//! An `F32` lives in an `F32` cell that holds its IEEE bits in the low 32
//! bits, with the high 32 bits zero. An `F64` lives in an `F64` cell that
//! holds its 64 IEEE bits. This is the representation the lowering writes for
//! a literal: the bits of the checked constant, never a numeric cast.
//!
//! # NaN
//!
//! The sign and payload of a NaN are not observable. [`canonical`] replaces a
//! NaN by the positive quiet NaN with a zero payload of its width
//! ([`CANONICAL_NAN_F32`], [`CANONICAL_NAN_F64`]). `compareTotal` canonicalizes
//! its operands, and the value walk ([`crate::tree::walk`]) every float it
//! reads, so `assert.equal` and whoever renders a result see one NaN.
//! Arithmetic keeps the NaN the processor produced, as the chapter allows.
//!
//! # What has no answer
//!
//! [`apply`] answers `None` for an operand that is no value of the type: a
//! cell of another class, or an `F32` cell with a high bit set. It answers
//! `None` as well for an operand count that is not the row's, and for `toStr`
//! and `parse`, which are no rows of this module.

use std::cmp::Ordering;

use vibra_ir::arena::class;
use vibra_ir::external::{FloatOp, FloatType};
use vibra_ir::{CANONICAL_NAN_F32, CANONICAL_NAN_F64};

use crate::store::Cell;

/// What a float row answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// A float of the row's type.
    Value(Cell),
    /// The `Bool` of `equal`.
    Bool(bool),
    /// The order of `compareTotal`.
    Order(Ordering),
}

/// `cell`, with a NaN of either float class replaced by the one canonical NaN
/// of its width. Every other cell is answered as it is, an `F32` cell with a
/// high bit set included: it is no value, and its reader refuses it.
#[must_use]
pub fn canonical(cell: Cell) -> Cell {
    let bits = match cell.class {
        class::F32 => match u32::try_from(cell.bits) {
            Ok(bits) if f32::from_bits(bits).is_nan() => u64::from(CANONICAL_NAN_F32),
            _ => cell.bits,
        },
        class::F64 if f64::from_bits(cell.bits).is_nan() => CANONICAL_NAN_F64,
        _ => cell.bits,
    };
    Cell {
        class: cell.class,
        bits,
    }
}

/// The class of the cell of a value of `float`.
#[must_use]
pub const fn class_of(float: FloatType) -> u8 {
    match float {
        FloatType::F32 => class::F32,
        FloatType::F64 => class::F64,
    }
}

fn f32_of(cell: Cell) -> Option<f32> {
    if cell.class != class::F32 {
        return None;
    }
    u32::try_from(cell.bits).ok().map(f32::from_bits)
}

fn f64_of(cell: Cell) -> Option<f64> {
    (cell.class == class::F64).then(|| f64::from_bits(cell.bits))
}

fn cell_f32(value: f32) -> Cell {
    Cell {
        class: class::F32,
        bits: u64::from(value.to_bits()),
    }
}

fn cell_f64(value: f64) -> Cell {
    Cell {
        class: class::F64,
        bits: value.to_bits(),
    }
}

/// One float type's rows over its Rust type.
macro_rules! rows {
    ($op:expr, $operands:expr, $read:ident, $write:ident) => {{
        let mut values = $operands.iter().map(|cell| $read(*cell));
        let first = values.next()??;
        let second = values.next();
        if values.next().is_some() {
            return None;
        }
        // The canonical operand of a total comparison.
        let total = |value| $read(canonical($write(value)));
        match ($op, second) {
            (FloatOp::Neg, None) => Some(Answer::Value($write(-first))),
            (FloatOp::Add, Some(second)) => {
                Some(Answer::Value($write(first + second?)))
            }
            (FloatOp::Sub, Some(second)) => {
                Some(Answer::Value($write(first - second?)))
            }
            (FloatOp::Mul, Some(second)) => {
                Some(Answer::Value($write(first * second?)))
            }
            (FloatOp::Div, Some(second)) => {
                Some(Answer::Value($write(first / second?)))
            }
            (FloatOp::Equal, Some(second)) => Some(Answer::Bool(first == second?)),
            (FloatOp::CompareTotal, Some(second)) => {
                Some(Answer::Order(total(first)?.total_cmp(&total(second?)?)))
            }
            _ => None,
        }
    }};
}

/// The row `op` of `float` over `operands`, at the precision of `float`.
#[must_use]
pub fn apply(float: FloatType, op: FloatOp, operands: &[Cell]) -> Option<Answer> {
    match float {
        FloatType::F32 => rows!(op, operands, f32_of, cell_f32),
        FloatType::F64 => rows!(op, operands, f64_of, cell_f64),
    }
}

#[cfg(test)]
#[allow(clippy::panic, clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn f32(bits: u32) -> Cell {
        Cell {
            class: class::F32,
            bits: u64::from(bits),
        }
    }

    fn f64(bits: u64) -> Cell {
        Cell {
            class: class::F64,
            bits,
        }
    }

    const F32: FloatType = FloatType::F32;
    const F64: FloatType = FloatType::F64;

    /// NaNs of both signs and several payloads, quiet and signaling.
    const NANS_32: [u32; 6] = [
        0x7FC0_0000,
        0xFFC0_0000,
        0x7FC0_0001,
        0x7F80_0001,
        0xFF80_0001,
        0xFFFF_FFFF,
    ];
    const NANS_64: [u64; 6] = [
        0x7FF8_0000_0000_0000,
        0xFFF8_0000_0000_0000,
        0x7FF8_0000_0000_0001,
        0x7FF0_0000_0000_0001,
        0xFFF0_0000_0000_0001,
        u64::MAX,
    ];

    /// 06 "NaN": any NaN becomes "the single positive quiet NaN with a zero
    /// payload of its width"; no other value changes, a signed zero included.
    #[test]
    fn every_nan_is_the_one_canonical_nan_and_nothing_else_changes() {
        for bits in NANS_32 {
            assert_eq!(canonical(f32(bits)), f32(0x7FC0_0000), "{bits:#x}");
        }
        for bits in NANS_64 {
            assert_eq!(
                canonical(f64(bits)),
                f64(0x7FF8_0000_0000_0000),
                "{bits:#x}"
            );
        }
        for bits in [0, 0x8000_0000, 0x7F80_0000, 0xFF80_0000, 0x3F80_0000, 1] {
            assert_eq!(canonical(f32(bits)), f32(bits), "{bits:#x}");
        }
        for bits in [
            0,
            1 << 63,
            0x7FF0_0000_0000_0000,
            0xFFF0_0000_0000_0000,
            0x3FF0_0000_0000_0000,
            1,
        ] {
            assert_eq!(canonical(f64(bits)), f64(bits), "{bits:#x}");
        }
        // No float: an integer cell, and an `F32` cell with a high bit.
        assert_eq!(canonical(Cell::i64(u64::MAX)), Cell::i64(u64::MAX));
        let wide = Cell {
            class: class::F32,
            bits: 0x1_7FC0_0001,
        };
        assert_eq!(canonical(wide), wide);
    }

    /// 06: "`equal` is IEEE equality, so a NaN is unequal to itself", and the
    /// two zeros are equal.
    #[test]
    fn equal_is_ieee_equality() {
        for left in NANS_32 {
            for right in NANS_32 {
                assert_eq!(
                    apply(F32, FloatOp::Equal, &[f32(left), f32(right)]),
                    Some(Answer::Bool(false))
                );
            }
            assert_eq!(
                apply(F32, FloatOp::Equal, &[f32(left), f32(0)]),
                Some(Answer::Bool(false))
            );
        }
        for left in NANS_64 {
            for right in NANS_64 {
                assert_eq!(
                    apply(F64, FloatOp::Equal, &[f64(left), f64(right)]),
                    Some(Answer::Bool(false))
                );
            }
        }
        assert_eq!(
            apply(F32, FloatOp::Equal, &[f32(0), f32(0x8000_0000)]),
            Some(Answer::Bool(true))
        );
        assert_eq!(
            apply(F64, FloatOp::Equal, &[f64(0), f64(1 << 63)]),
            Some(Answer::Bool(true))
        );
        assert_eq!(
            apply(
                F64,
                FloatOp::Equal,
                &[f64(1.5_f64.to_bits()), f64(2.5_f64.to_bits())]
            ),
            Some(Answer::Bool(false))
        );
    }

    /// 06: "`compareTotal` is the IEEE `totalOrder` over canonicalized
    /// values": negative infinity, a negative number, the negative zero, the
    /// positive zero, a positive number, positive infinity, then the one NaN,
    /// whatever its sign and payload were.
    #[test]
    fn compare_total_orders_the_zeros_and_puts_every_nan_last() {
        let order = |float, left, right| {
            let Some(Answer::Order(order)) =
                apply(float, FloatOp::CompareTotal, &[left, right])
            else {
                panic!("no order");
            };
            order
        };
        let ascending_32 = [
            0xFF80_0000,
            0xBF80_0000,
            0x8000_0000,
            0,
            0x3F80_0000,
            0x7F80_0000,
        ];
        for (i, left) in ascending_32.iter().enumerate() {
            for (j, right) in ascending_32.iter().enumerate() {
                assert_eq!(order(F32, f32(*left), f32(*right)), i.cmp(&j));
            }
            for nan in NANS_32 {
                assert_eq!(order(F32, f32(*left), f32(nan)), Ordering::Less);
                assert_eq!(order(F32, f32(nan), f32(*left)), Ordering::Greater);
            }
        }
        let ascending_64 = [
            0xFFF0_0000_0000_0000,
            0xBFF0_0000_0000_0000,
            1 << 63,
            0,
            0x3FF0_0000_0000_0000,
            0x7FF0_0000_0000_0000,
        ];
        for (i, left) in ascending_64.iter().enumerate() {
            for (j, right) in ascending_64.iter().enumerate() {
                assert_eq!(order(F64, f64(*left), f64(*right)), i.cmp(&j));
            }
            for nan in NANS_64 {
                assert_eq!(order(F64, f64(*left), f64(nan)), Ordering::Less);
                assert_eq!(order(F64, f64(nan), f64(*left)), Ordering::Greater);
            }
        }
        // Two NaNs are one value, a negative one included: without the
        // canonicalization `totalOrder` puts a negative NaN first.
        for left in NANS_32 {
            for right in NANS_32 {
                assert_eq!(order(F32, f32(left), f32(right)), Ordering::Equal);
            }
        }
        for left in NANS_64 {
            for right in NANS_64 {
                assert_eq!(order(F64, f64(left), f64(right)), Ordering::Equal);
            }
        }
    }

    /// 06: arithmetic is "round to nearest, ties to even" at the operand
    /// precision. `2^24 + 1` is a tie between `2^24` and `2^24 + 2` in `F32`
    /// and goes to the even `2^24`; in `F64` the sum is exact.
    #[test]
    fn arithmetic_rounds_at_the_precision_of_its_type() {
        let value = |answer| match answer {
            Some(Answer::Value(cell)) => cell,
            other => panic!("{other:?}"),
        };
        let sum = value(apply(
            F32,
            FloatOp::Add,
            &[f32(16_777_216.0_f32.to_bits()), f32(1.0_f32.to_bits())],
        ));
        assert_eq!(sum, f32(16_777_216.0_f32.to_bits()));
        let sum = value(apply(
            F64,
            FloatOp::Add,
            &[f64(16_777_216.0_f64.to_bits()), f64(1.0_f64.to_bits())],
        ));
        assert_eq!(sum, f64(16_777_217.0_f64.to_bits()));
        // A third is the nearest value of each width, and they differ.
        let third = value(apply(
            F32,
            FloatOp::Div,
            &[f32(1.0_f32.to_bits()), f32(3.0_f32.to_bits())],
        ));
        assert_eq!(third, f32(0x3EAA_AAAB));
        let third = value(apply(
            F64,
            FloatOp::Div,
            &[f64(1.0_f64.to_bits()), f64(3.0_f64.to_bits())],
        ));
        assert_eq!(third, f64(0x3FD5_5555_5555_5555));
    }

    /// 06: "Division produces infinities and NaNs as values; it never traps",
    /// and "`neg` is IEEE negation", which flips the sign of a zero.
    #[test]
    fn division_by_zero_and_negation_are_values() {
        let value = |answer| match answer {
            Some(Answer::Value(cell)) => cell,
            other => panic!("{other:?}"),
        };
        let one = f64(1.0_f64.to_bits());
        let zero = f64(0);
        let negative_zero = f64(1 << 63);
        assert_eq!(
            value(apply(F64, FloatOp::Div, &[one, zero])),
            f64(0x7FF0_0000_0000_0000)
        );
        assert_eq!(
            value(apply(F64, FloatOp::Div, &[one, negative_zero])),
            f64(0xFFF0_0000_0000_0000)
        );
        let nan = value(apply(F64, FloatOp::Div, &[zero, zero]));
        assert_eq!(canonical(nan), f64(0x7FF8_0000_0000_0000));
        assert_eq!(value(apply(F64, FloatOp::Neg, &[zero])), negative_zero);
        assert_eq!(value(apply(F64, FloatOp::Neg, &[negative_zero])), zero);
        assert_eq!(value(apply(F32, FloatOp::Neg, &[f32(0)])), f32(0x8000_0000));
        assert_eq!(
            value(apply(F32, FloatOp::Div, &[f32(1.0_f32.to_bits()), f32(0)])),
            f32(0x7F80_0000)
        );
    }

    #[test]
    fn an_operand_that_is_no_value_of_the_type_has_no_answer() {
        let wide = Cell {
            class: class::F32,
            bits: 1 << 32,
        };
        for op in [
            FloatOp::Add,
            FloatOp::Sub,
            FloatOp::Mul,
            FloatOp::Div,
            FloatOp::Equal,
            FloatOp::CompareTotal,
        ] {
            // An `F32` cell with a high bit, the other float class, an
            // integer cell, and each wrong operand count.
            assert_eq!(apply(F32, op, &[wide, f32(0)]), None, "{op:?}");
            assert_eq!(apply(F32, op, &[f32(0), wide]), None, "{op:?}");
            assert_eq!(apply(F32, op, &[f32(0), f64(0)]), None, "{op:?}");
            assert_eq!(apply(F64, op, &[f32(0), f64(0)]), None, "{op:?}");
            assert_eq!(apply(F64, op, &[f64(0), Cell::i64(0)]), None, "{op:?}");
            assert_eq!(apply(F64, op, &[]), None, "{op:?}");
            assert_eq!(apply(F64, op, &[f64(0)]), None, "{op:?}");
            assert_eq!(apply(F64, op, &[f64(0), f64(0), f64(0)]), None, "{op:?}");
            assert!(apply(F64, op, &[f64(0), f64(0)]).is_some(), "{op:?}");
        }
        assert_eq!(apply(F32, FloatOp::Neg, &[wide]), None);
        assert_eq!(apply(F32, FloatOp::Neg, &[]), None);
        assert_eq!(apply(F32, FloatOp::Neg, &[f32(0), f32(0)]), None);
        for op in [FloatOp::ToStr, FloatOp::Parse] {
            assert_eq!(apply(F64, op, &[f64(0)]), None);
        }
    }
}
