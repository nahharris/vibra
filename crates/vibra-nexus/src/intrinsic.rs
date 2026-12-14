//! The rows of the `@compiler` registry a context executes.
//!
//! [`Context::intrinsic`] is the one place the runtime runs a compiler row.
//! The reference stepper and generated code both reach it, so the two cannot
//! disagree on a row, and it holds no algorithm of its own: `fs.validNames` is
//! [`vibra_ir::names::valid_names`], the function the reference interpreter's
//! row and the broker call, and `u8.equal` is the comparison of
//! [`crate::arith::apply`], the one a scalar operation at `U8` computes.
//!
//! # Representation
//!
//! A `List` is a reference to an object of kind `LIST` whose cells are its
//! elements, a `str` a reference to an object of kind `STR`, a `U8` an `I32`
//! cell holding the value zero-extended, and a `Bool` an `I32` cell holding
//! `0` for `false` and `1` for `true`.

use vibra_ir::Trap;
use vibra_ir::arena::kind;
use vibra_ir::external::{CompilerIntrinsic, IntegerOp, IntegerType};
use vibra_ir::names;

use crate::arith::{self, IntOp};
use crate::context::{Context, Halt};
use crate::store::{Cell, Store, StoreError};

/// The rows [`Context::intrinsic`] executes: `fs.validNames` and `u8.equal`.
/// An executor rejects a program that holds any other row, by the row's name,
/// before it runs any of it.
pub const INTRINSICS: &[CompilerIntrinsic] = &[
    CompilerIntrinsic::FsValidNames,
    CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::Equal),
];

impl Context<'_> {
    /// Runs the compiler row `row` over the borrowed slots `operands` of the
    /// top frame and writes its result to `dst`. The operands stay full.
    ///
    /// A row whose work grows with its operands charges that work as quota,
    /// once it has completed: `fs.validNames` charges one unit for each name
    /// and one for each character of a name.
    ///
    /// # Errors
    ///
    /// A trap for a slot outside the frame, and the trap of a toolchain defect
    /// for what verification and the checker rule out: a row outside
    /// [`INTRINSICS`], an operand count that is not the row's, and an operand
    /// that is not a value of the row's parameter type.
    pub fn intrinsic(
        &mut self,
        row: CompilerIntrinsic,
        operands: &[u32],
        dst: u32,
    ) -> Result<(), Halt> {
        let result = match (row, operands) {
            (CompilerIntrinsic::FsValidNames, [list]) => {
                let list = self.slot(*list)?;
                let read = names_of(self.store(), list);
                let names = self.check(read)?;
                let valid = names::valid_names(&names);
                self.add_charge(work(&names));
                Cell::i32(u32::from(valid))
            }
            (
                CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::Equal),
                [left, right],
            ) => {
                let left = self.slot(*left)?;
                let right = self.slot(*right)?;
                match arith::apply(IntOp::Equal, IntegerType::U8, left, right) {
                    Some(cell) => cell,
                    None => return Err(self.trap(Trap::InvalidCheckedProgram, 0)),
                }
            }
            _ => return Err(self.trap(Trap::InvalidCheckedProgram, 0)),
        };
        self.set_slot(dst, result)
    }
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
            ctx.intrinsic(VALID_NAMES, &[0], DST).unwrap();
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
            ctx.intrinsic(U8_EQUAL, &[0, 1], DST).unwrap();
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
            assert_eq!(ctx.intrinsic(row, operands, DST), Err(Halt::Trap), "{what}");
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
    }

    /// The operand counts each row of [`INTRINSICS`] is run with.
    fn operand_count(row: CompilerIntrinsic) -> usize {
        match row {
            VALID_NAMES => 1,
            U8_EQUAL => 2,
            other => panic!("`{}` has no test of its own", other.symbol()),
        }
    }

    #[test]
    fn a_row_runs_over_exactly_its_operand_count() {
        for row in INTRINSICS {
            for count in 0..=3_usize {
                let operands: Vec<u32> = (0..count)
                    .map(|slot| u32::try_from(slot).unwrap())
                    .collect();
                // Bytes in every slot but the first of `fs.validNames`, which
                // holds an empty list.
                let prepare = |ctx: &mut Context<'_>| {
                    for slot in 0..3 {
                        if *row == VALID_NAMES && slot == 0 {
                            ctx.build(0, kind::LIST, 0, &[]).unwrap();
                        } else {
                            ctx.scalar(slot, class::I32, 0).unwrap();
                        }
                    }
                };
                if count == operand_count(*row) {
                    in_frame(|ctx| {
                        prepare(ctx);
                        assert_eq!(ctx.intrinsic(*row, &operands, DST), Ok(()));
                        assert_eq!(ctx.slot(DST).unwrap(), TRUE);
                    });
                } else {
                    let what = format!("{} over {count} operands", row.symbol());
                    defect(&what, prepare, *row, &operands);
                }
            }
        }
    }

    /// [`INTRINSICS`] is exactly what the method runs: every other row of the
    /// registry, and every value that names no row, is a toolchain defect
    /// whatever its operand count.
    #[test]
    fn a_row_outside_the_list_is_a_toolchain_defect() {
        let symbols: Vec<String> = INTRINSICS.iter().map(|row| row.symbol()).collect();
        assert_eq!(symbols, ["fs.validNames", "u8.equal"]);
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
            assert_eq!(ctx.intrinsic(U8_EQUAL, &[0, 1], SLOTS), Err(Halt::Trap));
            assert_eq!(ctx.trap_record(), Some(DEFECT));
        });
    }
}
