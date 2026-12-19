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
//! Two values of a type the walk renders have the same canonical encoding
//! exactly when they have the same tree: a `Bool`, a `U8` or a `Void` is one
//! scalar, and a `Str` one text node. An interface value is an object of two
//! cells, the held value and the descriptor of its type, and a descriptor is
//! a leaf of its index: two interface values have one tree when their
//! descriptors are one index and their held values have one tree, so equal
//! values of different types are unequal. The lowering refuses `assert.equal`
//! at every other type, so no other kind is compared here yet: a later kind
//! comes with its comparison.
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
//! (`vibra_ir`'s check of the library types), so `0`, `1` and `2`.

use vibra_ir::Trap;
use vibra_ir::arena::{STRIDE_CELLS, kind};
use vibra_ir::external::{CompilerIntrinsic, IntegerOp, IntegerType};
use vibra_ir::names;

use crate::arith::{self, IntOp};
use crate::context::{Context, Failure, Halt};
use crate::store::{Cell, Store, StoreError};
use crate::tree::{NODE_LIMIT, walk};

/// The rows of [`INTRINSICS`]: the two of the slice, the three assertion
/// rows, then the integer rows listed by type.
macro_rules! integer_rows {
    ($($integer:ident: $($op:ident)*;)*) => {
        &[
            CompilerIntrinsic::FsValidNames,
            CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::Equal),
            CompilerIntrinsic::AssertTrue,
            CompilerIntrinsic::AssertFalse,
            CompilerIntrinsic::AssertEqual,
            $($(CompilerIntrinsic::Integer(IntegerType::$integer, IntegerOp::$op),)*)*
        ]
    };
}

/// The rows [`Context::intrinsic`] executes: `fs.validNames`, the three
/// assertions, and the plain and checked integer operations of `docs/spec/06-runtime.md`, "Integer operations", with
/// `equal` and `compare`, for every integer type. An executor rejects a
/// program that holds any other row, by the row's name, before it runs any of
/// it.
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
};

/// The index of each case of `Ordering` in its declaration.
const LESS: u32 = 0;
const EQUAL: u32 = 1;
const GREATER: u32 = 2;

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
                if expected != actual {
                    return Err(self.fail(Failure {
                        row,
                        origin,
                        operands: Some((expected, actual)),
                    }));
                }
                Cell::i32(0)
            }
            (CompilerIntrinsic::FsValidNames, [list]) => {
                let list = self.slot(*list)?;
                let read = names_of(self.store(), list);
                let names = self.check(read)?;
                let valid = names::valid_names(&names);
                self.add_charge(work(&names));
                Cell::i32(u32::from(valid))
            }
            (CompilerIntrinsic::Integer(integer, op), operands) => {
                // Validate the destination before allocating an owned result.
                self.slot(dst)?;
                self.integer(integer, op, operands)?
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
                    let built = arithmetic_result(self.store(), outcome);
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
}

/// Result.ok(value) or Result.err(error), in library declaration order.
/// Until set_cell transfers ownership, each allocation belongs to this call.
fn arithmetic_result(
    store: &mut Store,
    outcome: Result<Cell, arith::ArithmeticError>,
) -> Result<Cell, StoreError> {
    let outer =
        store.alloc(kind::VARIANT, STRIDE_CELLS, 1, u32::from(outcome.is_err()))?;
    let payload = match outcome {
        Ok(value) => value,
        Err(error) => match store.alloc(kind::VARIANT, STRIDE_CELLS, 0, error as u32) {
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
            VALID_NAMES | ASSERT_TRUE | ASSERT_FALSE => 1,
            ASSERT_EQUAL => 2,
            CompilerIntrinsic::Integer(_, IntegerOp::Neg | IntegerOp::NegChecked) => 1,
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
                // the first of `fs.validNames`, a `U32` amount in the second of a
                // shift, and `1` in the first of `assert.true`.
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
                            CompilerIntrinsic::Integer(integer, _) => {
                                class_of(*integer)
                            }
                            _ => class::I32,
                        };
                        if *row == VALID_NAMES && slot == 0 {
                            ctx.build(0, kind::LIST, 0, &[]).unwrap();
                        } else {
                            let bits = u64::from(*row == ASSERT_TRUE && slot == 0);
                            ctx.scalar(slot, class, bits).unwrap();
                        }
                    }
                };
                if count == operand_count(*row) {
                    in_frame(|ctx| {
                        prepare(ctx);
                        assert_eq!(ctx.intrinsic(*row, &operands, DST, 0), Ok(()));
                        match *row {
                            VALID_NAMES
                            | CompilerIntrinsic::Integer(_, IntegerOp::Equal) => {
                                assert_eq!(ctx.slot(DST).unwrap(), TRUE);
                            }
                            CompilerIntrinsic::Integer(_, IntegerOp::Compare) => {
                                assert!(is_order(ctx, DST, EQUAL), "{}", row.symbol());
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
            if row.symbol().ends_with("Checked") {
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
        // The rows held before keep their positions; 59 integer rows follow.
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
        assert_eq!(symbols.len(), 5 + 59 + 60);
        assert!(symbols.contains(&"i32.addChecked".to_owned()));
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
}
