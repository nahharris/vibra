//! The rule of the intrinsic instruction: the row is a row of the registry;
//! for a row of `INTRINSIC_ROWS` the operand count and the cell class of each
//! operand are the row's; the destination is empty; and an operand that was
//! consumed is not read again.
//!
//! `docs/spec/06-runtime.md`, "Native execution": "A new IR operation arrives
//! together with its verification rule, its accepted and rejected tests, its
//! stepper semantics, and its code generation."

use vibra_exec::{
    BlockId, Callee, ExpectedClass, FuncId, INTRINSIC_ROWS, Inst, InstKind, ObjectKind,
    OriginId, Program, ScalarClass, Slot, Terminator, ValueClass, VerifyErrorKind,
    intrinsic_rule, verify,
};
use vibra_ir::external::{CompilerIntrinsic, IntegerOp, IntegerType};

use super::{block, entry, function, program, rejected, ret};

const W32: ExpectedClass = ExpectedClass::Scalar(ScalarClass::I32);
const W64: ExpectedClass = ExpectedClass::Scalar(ScalarClass::I64);
const BOOL: ExpectedClass = W32;
const VOID: ExpectedClass = W32;
const LIST: ExpectedClass = ExpectedClass::Object;

/// What the registry and the cell layout say of each row with a rule, written
/// here by hand and not read from the crate.
///
/// `fs.validNames` is `Fn({List(Str)} Bool)`. Of `docs/spec/06-runtime.md`,
/// "Integer operations": `add`, `sub` and `mul` are `Fn({T T} T)`, `neg`
/// `Fn({T} T)` for a signed `T` only, `shiftLeft` and `shiftRight`
/// `Fn({T U32} T)`, `equal` `Fn({T T} Bool)` and `compare`
/// `Fn({T T} Ordering)`. `assert.true` and `assert.false` are `Fn({Bool} Void)`,
/// and `assert.equal` is `Fn({T T} Void)` for an encodable `T`. A `List` is a
/// reference, a `Bool` an `I32` cell of `0` or `1`, a `Void` the `I32` zero, an
/// encodable value any cell that is no plan, an integer of 8, 16 or 32 bits an `I32` cell, one of 64 bits an
/// `I64` cell, and an `Ordering` a reference to the object of its case.
///
/// `docs/spec/02-type-system.md`, "Dict keys, equality, and order":
/// `list.length` is `Fn({List(T)} U64)`, `list.append`
/// `Fn({List(T) T} List(T))`, `list.concat` `Fn({List(T) List(T)} List(T))`
/// and `list.slice` `Fn({List(T) U64 U64} Option(List(T)))`. A list and an
/// `Option` are objects that are no plan, a `U64` an `I64` cell, and an element
/// of a list any cell but a type descriptor, a plan included.
///
/// `str.equal` is `Fn({Str Str} Bool)`, and a `Str` an object that is no plan.
///
/// `dict.entries` is `Fn({Dict(K V)} List({K V}))` of 06 `"Character sequence
/// and dictionary operations`", and a `Dict` an object that is no plan. `list.next`
/// is `Fn({List(T)} Option({T List(T)}))` and `dict.next`
/// `Fn({Dict(K V)} Option({{K V} Dict(K V)}))`.
///
/// 06 "Character, sequence and dictionary operations": `char.toU32` is
/// `Fn({Char} U32)` and `char.fromU32` `Fn({U32} Option(Char))`; a `Char` is an
/// `I32` cell. `toStr` of a number type `T` is `Fn({T} Str)` and `parse`
/// `Fn({Str} Result(T ConversionError))`. `str.length` is `Fn({Str} U64)`,
/// `str.concat` `Fn({Str Str} Str)`, `str.slice` `Fn({Str U64 U64}
/// Option(Str))`, `str.toChars` `Fn({Str} List(Char))`, `str.fromChars`
/// `Fn({List(Char)} Str)`, `str.toUtf8` `Fn({Str} Bytes)` and
/// `str.fromUtf8` `Fn({Bytes} Result(Str ConversionError))`.
///
/// A row of `INTRINSIC_ROWS` this table does not name stops every test of
/// this file, so a row cannot gain a rule without its programs.
fn owed(row: CompilerIntrinsic) -> (Vec<ExpectedClass>, ExpectedClass) {
    let symbol = row.symbol();
    match symbol.as_str() {
        "fs.validNames" => return (vec![ExpectedClass::Ref], BOOL),
        "assert.true" | "assert.false" => return (vec![BOOL], VOID),
        "assert.equal" => {
            return (vec![ExpectedClass::Value, ExpectedClass::Value], VOID);
        }
        "grant.limit" | "grant.restrict" | "grant.sub" => {
            return (vec![LIST, LIST], LIST);
        }
        "bytes.equal" => return (vec![LIST, LIST], BOOL),
        "bytes.fromList" | "bytes.toList" => return (vec![LIST], LIST),
        "bytes.length" | "list.length" => return (vec![LIST], W64),
        "list.append" => return (vec![LIST, ExpectedClass::Element], LIST),
        "bytes.concat" | "list.concat" => return (vec![LIST, LIST], LIST),
        "bytes.slice" | "list.slice" => {
            return (vec![LIST, W64, W64], ExpectedClass::Object);
        }
        "dict.entries" => return (vec![ExpectedClass::Object], LIST),
        "list.next" | "dict.next" => return (vec![LIST], ExpectedClass::Object),
        "str.equal" => {
            return (vec![ExpectedClass::Object, ExpectedClass::Object], BOOL);
        }
        "char.toU32" => return (vec![W32], W32),
        "char.fromU32" => return (vec![W32], ExpectedClass::Object),
        "str.length" => return (vec![ExpectedClass::Object], W64),
        "str.concat" => {
            return (
                vec![ExpectedClass::Object, ExpectedClass::Object],
                ExpectedClass::Object,
            );
        }
        "str.slice" => {
            return (vec![ExpectedClass::Object, W64, W64], ExpectedClass::Object);
        }
        "str.toChars" | "str.fromChars" | "str.toUtf8" | "str.fromUtf8" => {
            return (vec![ExpectedClass::Object], ExpectedClass::Object);
        }
        _ => {}
    }
    let (owner, member) = symbol.split_once('.').expect("a dotted symbol");
    // 06 "Floating-point operations": `add`, `sub`, `mul` and `div` are
    // `Fn({T T} T)`, `neg` `Fn({T} T)`, `equal` `Fn({T T} Bool)` and
    // `compareTotal` `Fn({T T} Ordering)`. An `F32` is an `F32` cell and an
    // `F64` an `F64` cell.
    if let Some(t) = match owner {
        "f32" => Some(ExpectedClass::Scalar(ScalarClass::F32)),
        "f64" => Some(ExpectedClass::Scalar(ScalarClass::F64)),
        _ => None,
    } {
        return match member {
            "add" | "sub" | "mul" | "div" => (vec![t, t], t),
            "neg" => (vec![t], t),
            "equal" => (vec![t, t], BOOL),
            "compareTotal" => (vec![t, t], ExpectedClass::Object),
            "toStr" => (vec![t], ExpectedClass::Object),
            "parse" => (vec![ExpectedClass::Object], ExpectedClass::Object),
            _ => panic!("`{symbol}` has a rule and no programs in this suite"),
        };
    }
    let (t, signed) = match owner {
        "i8" | "i16" | "i32" => (W32, true),
        "u8" | "u16" | "u32" => (W32, false),
        "i64" => (W64, true),
        "u64" => (W64, false),
        other => panic!("`{other}` has a rule and no programs in this suite"),
    };
    if let CompilerIntrinsic::Convert(source, target) = row {
        let (min, max) = source.range();
        let (low, high) = target.range();
        let result = if min < low || max > high {
            ExpectedClass::Object
        } else if target.bits() == 64 {
            W64
        } else {
            W32
        };
        return (vec![t], result);
    }
    match member {
        "add" | "sub" | "mul" => (vec![t, t], t),
        "neg" if signed => (vec![t], t),
        "shiftLeft" | "shiftRight" => (vec![t, W32], t),
        "equal" => (vec![t, t], BOOL),
        "negChecked" if signed => (vec![t], ExpectedClass::Object),
        "shiftLeftChecked" | "shiftRightChecked" => {
            (vec![t, W32], ExpectedClass::Object)
        }
        "addChecked" | "subChecked" | "mulChecked" | "divChecked" | "remChecked"
        | "compare" => (vec![t, t], ExpectedClass::Object),
        "toStr" => (vec![t], ExpectedClass::Object),
        "parse" => (vec![ExpectedClass::Object], ExpectedClass::Object),
        _ => panic!("`{symbol}` has a rule and no programs in this suite"),
    }
}

/// One instruction that leaves a value of `class` in `slot`: a scalar, or an
/// empty list for a reference.
fn value(slot: u32, class: ValueClass) -> Inst {
    match class {
        ValueClass::Scalar(class) => Inst::Scalar {
            dst: Slot(slot),
            class,
            bits: 7,
        },
        ValueClass::Ref => Inst::Build {
            dst: Slot(slot),
            kind: ObjectKind::List,
            variant: 0,
            cells: Vec::new(),
        },
        // No row owes or answers a descriptor, and the programs of this file
        // carry no type table to name one of.
        ValueClass::Type => panic!("no program of this suite writes a descriptor"),
    }
}

/// A value class that satisfies `class`.
fn fitting(class: ExpectedClass) -> ValueClass {
    match class {
        ExpectedClass::Scalar(class) => ValueClass::Scalar(class),
        ExpectedClass::IntScalar | ExpectedClass::Value | ExpectedClass::Element => {
            ValueClass::Scalar(ScalarClass::I32)
        }
        ExpectedClass::Ref | ExpectedClass::Object | ExpectedClass::Plan => {
            ValueClass::Ref
        }
        ExpectedClass::Type => ValueClass::Type,
    }
}

/// The value classes that violate `class`: every class but the one owed. A
/// value of any class but a plan fits [`ExpectedClass::Value`], and `value`
/// makes no plan, so none of them violates it: see
/// [`a_plan_is_no_operand_of_assert_equal`]. Every value fits
/// [`ExpectedClass::Element`]: see [`a_plan_is_an_item_of_a_list_and_no_list`].
fn unfitting(class: ExpectedClass) -> Vec<ValueClass> {
    if matches!(class, ExpectedClass::Value | ExpectedClass::Element) {
        return Vec::new();
    }
    [
        ValueClass::Scalar(ScalarClass::I32),
        ValueClass::Scalar(ScalarClass::I64),
        ValueClass::Scalar(ScalarClass::F32),
        ValueClass::Scalar(ScalarClass::F64),
        ValueClass::Ref,
    ]
    .into_iter()
    .filter(|found| *found != fitting(class))
    .collect()
}

fn slot_of(position: usize) -> u32 {
    u32::try_from(position).unwrap()
}

/// The frame every program of [`Case`] runs in: one slot per operand, then
/// the destination, then two spare slots.
struct Case {
    row: CompilerIntrinsic,
    classes: Vec<ExpectedClass>,
}

impl Case {
    fn new(row: CompilerIntrinsic) -> Self {
        Self {
            row,
            classes: owed(row).0,
        }
    }

    fn count(&self) -> u32 {
        slot_of(self.classes.len())
    }

    fn dst(&self) -> u32 {
        self.count()
    }

    fn spare(&self) -> u32 {
        self.count() + 1
    }

    fn slots(&self) -> u32 {
        self.count() + 3
    }

    /// The operands, each of the class the row owes, in slots `0..count`.
    fn operands(&self) -> Vec<Inst> {
        self.classes
            .iter()
            .enumerate()
            .map(|(position, class)| value(slot_of(position), fitting(*class)))
            .collect()
    }

    fn args(&self) -> Vec<Slot> {
        (0..self.count()).map(Slot).collect()
    }

    fn inst(&self, row: CompilerIntrinsic, args: Vec<Slot>) -> Inst {
        Inst::Intrinsic {
            dst: Slot(self.dst()),
            intrinsic: row,
            args,
            origin: OriginId::NONE,
        }
    }

    /// `setup`, then the instruction over `args`, then a return of its result.
    fn program(&self, mut setup: Vec<Inst>, args: Vec<Slot>) -> Program {
        setup.push(self.inst(self.row, args));
        entry(self.slots(), vec![block(setup, ret(self.dst()))])
    }

    fn accepted(&self) -> Program {
        self.program(self.operands(), self.args())
    }
}

fn assert_rejected(program: &Program, expected: &VerifyErrorKind, what: &str) {
    assert_eq!(&rejected(program), expected, "{what}:\n{program}");
}

fn assert_accepted(program: &Program, what: &str) {
    assert_eq!(verify(program), Ok(()), "{what}:\n{program}");
}

/// `ATK-native-verify-intrinsic`: one hand-built program per rejection of the
/// rule, each rejected for exactly its kind, beside an accepted twin.
#[test]
fn atk_native_verify_intrinsic() {
    let mut scalar_for_reference = 0;
    for row in INTRINSIC_ROWS {
        let case = Case::new(*row);
        let name = row.symbol();
        let count = case.classes.len();

        // Each row accepted, with exactly its operands.
        assert_accepted(&case.accepted(), &name);

        // An unregistered row in the place of the row.
        let unregistered = CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::Neg);
        let mut replaced = case.operands();
        replaced.push(case.inst(unregistered, case.args()));
        assert_rejected(
            &entry(case.slots(), vec![block(replaced, ret(case.dst()))]),
            &VerifyErrorKind::UnknownIntrinsic(unregistered),
            &format!("{name}: an unregistered row"),
        );

        // One operand too few.
        let mut fewer = case.args();
        fewer.pop();
        assert_rejected(
            &case.program(case.operands(), fewer),
            &VerifyErrorKind::Arity {
                expected: count,
                found: count - 1,
            },
            &format!("{name}: one operand too few"),
        );

        // One operand too many: the extra operand is full and of the first
        // operand's class, so only its count is wrong.
        let mut setup = case.operands();
        setup.push(value(case.spare(), fitting(case.classes[0])));
        let mut more = case.args();
        more.push(Slot(case.spare()));
        assert_rejected(
            &case.program(setup.clone(), more),
            &VerifyErrorKind::Arity {
                expected: count,
                found: count + 1,
            },
            &format!("{name}: one operand too many"),
        );
        // The twin: the same frame, the extra slot not passed.
        assert_accepted(&case.program(setup, case.args()), &name);

        for (position, class) in case.classes.iter().enumerate() {
            let slot = Slot(slot_of(position));

            // A value of every other class at this position.
            for found in unfitting(*class) {
                let mut setup = case.operands();
                setup[position] = value(slot.0, found);
                assert_rejected(
                    &case.program(setup, case.args()),
                    &VerifyErrorKind::ClassMismatch {
                        slot,
                        expected: *class,
                        found,
                    },
                    &format!("{name}: {found:?} at operand {position}"),
                );
                if *class == ExpectedClass::Ref
                    && matches!(found, ValueClass::Scalar(_))
                {
                    scalar_for_reference += 1;
                }
            }

            // The class is the value's, wherever it was written: a scalar
            // moved into the operand's slot is still a scalar.
            if let Some(&wrong) = unfitting(*class).first() {
                let mut setup = case.operands();
                setup[position] = value(case.spare(), wrong);
                setup.push(Inst::Move {
                    dst: slot,
                    src: Slot(case.spare()),
                });
                assert_rejected(
                    &case.program(setup, case.args()),
                    &VerifyErrorKind::ClassMismatch {
                        slot,
                        expected: *class,
                        found: wrong,
                    },
                    &format!("{name}: a moved {wrong:?} at operand {position}"),
                );
            }

            // A consumed operand reused: the operand was moved away, so its
            // slot is empty where the instruction reads it.
            let mut setup = case.operands();
            setup.push(Inst::Move {
                dst: Slot(case.spare()),
                src: slot,
            });
            assert_rejected(
                &case.program(setup.clone(), case.args()),
                &VerifyErrorKind::ReadOfEmpty(slot),
                &format!("{name}: operand {position} consumed before"),
            );
            // The twin reads the value where it now is.
            let mut args = case.args();
            args[position] = Slot(case.spare());
            assert_accepted(&case.program(setup, args), &name);
        }

        // A full destination.
        let mut setup = case.operands();
        setup.push(value(case.dst(), ValueClass::Scalar(ScalarClass::I32)));
        assert_rejected(
            &case.program(setup, case.args()),
            &VerifyErrorKind::WriteOfFull(Slot(case.dst())),
            &format!("{name}: a full destination"),
        );

        // The operands are borrowed: a second instruction reads them again.
        let mut twice = case.operands();
        twice.push(case.inst(*row, case.args()));
        twice.push(Inst::Intrinsic {
            dst: Slot(case.spare()),
            intrinsic: *row,
            args: case.args(),
            origin: OriginId::NONE,
        });
        assert_accepted(
            &entry(case.slots(), vec![block(twice, ret(case.dst()))]),
            &format!("{name}: read twice"),
        );
    }
    assert!(
        scalar_for_reference > 0,
        "no row owes a reference, so no scalar stood where one is owed"
    );
}

/// The class of a result is the rule's: it is accepted where that class is
/// owed and rejected where another is.
#[test]
fn the_result_of_a_row_has_the_class_of_its_rule() {
    let mut objects = 0;
    let mut floats = 0;
    for row in INTRINSIC_ROWS {
        let case = Case::new(*row);
        let (_, result) = owed(*row);
        let mut insts = case.operands();
        insts.push(case.inst(*row, case.args()));

        // An integer scalar selects a branch, and a reference does not.
        let branch = entry(
            case.slots(),
            vec![
                block(
                    insts.clone(),
                    Terminator::Branch {
                        cond: Slot(case.dst()),
                        then_block: BlockId(1),
                        else_block: BlockId(2),
                    },
                ),
                block(Vec::new(), ret(case.dst())),
                block(Vec::new(), ret(case.dst())),
            ],
        );
        let read = {
            let mut insts = insts.clone();
            insts.push(Inst::Cell {
                dst: Slot(case.spare()),
                object: Slot(case.dst()),
                index: 0,
            });
            entry(case.slots(), vec![block(insts, ret(case.spare()))])
        };
        match result {
            // A float selects no branch: only an integer scalar does.
            ExpectedClass::Scalar(class @ (ScalarClass::F32 | ScalarClass::F64)) => {
                floats += 1;
                assert_rejected(
                    &branch,
                    &VerifyErrorKind::ClassMismatch {
                        slot: Slot(case.dst()),
                        expected: ExpectedClass::IntScalar,
                        found: ValueClass::Scalar(class),
                    },
                    &row.symbol(),
                );
                assert_rejected(
                    &read,
                    &VerifyErrorKind::ClassMismatch {
                        slot: Slot(case.dst()),
                        expected: ExpectedClass::Object,
                        found: ValueClass::Scalar(class),
                    },
                    &row.symbol(),
                );
            }
            ExpectedClass::Scalar(class) => {
                assert_accepted(&branch, &row.symbol());
                // It is no object: a read of one of its cells is rejected.
                assert_rejected(
                    &read,
                    &VerifyErrorKind::ClassMismatch {
                        slot: Slot(case.dst()),
                        expected: ExpectedClass::Object,
                        found: ValueClass::Scalar(class),
                    },
                    &row.symbol(),
                );
            }
            ExpectedClass::Object => {
                objects += 1;
                // An object whose parts are read, and which is no plan.
                assert_accepted(&read, &row.symbol());
                assert_rejected(
                    &branch,
                    &VerifyErrorKind::ClassMismatch {
                        slot: Slot(case.dst()),
                        expected: ExpectedClass::IntScalar,
                        found: ValueClass::Ref,
                    },
                    &row.symbol(),
                );
                let mut awaited = insts.clone();
                awaited.push(Inst::Move {
                    dst: Slot(case.spare()),
                    src: Slot(case.dst()),
                });
                let await_it = entry(
                    case.slots(),
                    vec![
                        block(
                            awaited,
                            Terminator::Call {
                                callee: Callee::Plan {
                                    plan: Slot(case.spare()),
                                    origin: OriginId::NONE,
                                },
                                args: Vec::new(),
                                dst: Slot(case.dst()),
                                resume: BlockId(1),
                            },
                        ),
                        block(Vec::new(), ret(case.dst())),
                    ],
                );
                assert!(
                    matches!(
                        rejected(&await_it),
                        VerifyErrorKind::ClassMismatch {
                            expected: ExpectedClass::Plan,
                            ..
                        }
                    ),
                    "{}: an `Ordering` is no plan",
                    row.symbol()
                );
            }
            other => panic!("{}: no result is {other:?}", row.symbol()),
        }
    }
    assert_eq!(
        objects,
        8 + 60 + 3 + 38 + 2 + 4 + 1 + 1 + 20 + 3 + 6 + 2,
        "orderings, checked arithmetic, the three list rows that build, partial conversions, the two total orders, four byte builders, `dict.entries`, `char.fromU32`, the number text rows, the three grant narrowings, the six text rows that build and the two steps of `Iter`"
    );
    assert_eq!(
        floats,
        2 * 5,
        "`add`, `sub`, `mul`, `div` and `neg` of each width"
    );
}

/// The class of an operand is checked through a call: a function that passes
/// its parameter to a row owes its caller the row's class.
#[test]
fn an_operand_class_is_owed_by_the_caller_of_a_function_that_passes_its_parameter() {
    let checks = |argument: ValueClass| {
        program(vec![
            function(
                0,
                false,
                2,
                vec![
                    block(
                        vec![value(0, argument)],
                        Terminator::Call {
                            callee: Callee::Direct(FuncId(1)),
                            args: vec![Slot(0)],
                            dst: Slot(1),
                            resume: BlockId(1),
                        },
                    ),
                    block(Vec::new(), ret(1)),
                ],
            ),
            function(
                1,
                false,
                2,
                vec![block(
                    vec![Inst::Intrinsic {
                        dst: Slot(1),
                        intrinsic: CompilerIntrinsic::FsValidNames,
                        args: vec![Slot(0)],
                        origin: OriginId::NONE,
                    }],
                    ret(1),
                )],
            ),
        ])
    };
    assert_accepted(&checks(ValueClass::Ref), "a list");
    let scalar = ValueClass::Scalar(ScalarClass::I64);
    let error = verify(&checks(scalar)).expect_err("a scalar is no list");
    assert_eq!(error.function, Some(FuncId(0)), "the caller owes the class");
    assert_eq!(
        error.kind,
        VerifyErrorKind::ClassMismatch {
            slot: Slot(0),
            expected: ExpectedClass::Ref,
            found: scalar,
        }
    );
}

/// `INTRINSIC_ROWS` is exactly the rows that have a rule, each is a row of the
/// registry, and each rule is what the registry's signature and the cell
/// layout give.
#[test]
fn the_rows_with_a_rule_are_those_of_the_slice() {
    let symbols: Vec<String> = INTRINSIC_ROWS.iter().map(|row| row.symbol()).collect();
    // The rows held before keep their positions.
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
    // The plain integer rows of 06 "Integer operations": seven of each type,
    // `neg` of a signed one only.
    let mut integers = Vec::new();
    for owner in ["i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64"] {
        for member in [
            "add",
            "sub",
            "mul",
            "neg",
            "shiftLeft",
            "shiftRight",
            "equal",
            "compare",
        ] {
            let signed = owner.starts_with('i');
            if (member == "neg" && !signed) || (owner, member) == ("u8", "equal") {
                continue;
            }
            integers.push(format!("{owner}.{member}"));
        }
    }
    assert_eq!(integers.len(), 59);

    for owner in ["i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64"] {
        for member in [
            "add",
            "sub",
            "mul",
            "div",
            "rem",
            "neg",
            "shiftLeft",
            "shiftRight",
        ] {
            if member != "neg" || owner.starts_with('i') {
                integers.push(format!("{owner}.{member}Checked"));
            }
        }
    }
    assert_eq!(symbols[5..124], integers[..]);
    // The list rows of 02 "Dict keys, equality, and order" follow.
    assert_eq!(
        symbols[124..128],
        ["list.length", "list.append", "list.concat", "list.slice"]
    );
    // Then the distinct conversions of 02 "Conversion", by source and target.
    let mut conversions = Vec::new();
    for source in IntegerType::ALL {
        for target in IntegerType::ALL {
            if source != target {
                conversions.push(format!("{}.to{}", source.owner(), target.name()));
            }
        }
    }
    assert_eq!(symbols[128..184], conversions[..]);
    // Then `str.equal`, which literal patterns of a `Str` or an atom compare with.
    assert_eq!(symbols[184], "str.equal");
    // Then the float rows of 06 "Floating-point operations", `F32` first.
    let mut floats = Vec::new();
    for owner in ["f32", "f64"] {
        for member in ["add", "sub", "mul", "div", "neg", "equal", "compareTotal"] {
            floats.push(format!("{owner}.{member}"));
        }
    }
    assert_eq!(symbols[185..199], floats[..]);
    assert_eq!(
        symbols[199..205],
        [
            "bytes.concat",
            "bytes.equal",
            "bytes.fromList",
            "bytes.length",
            "bytes.slice",
            "bytes.toList"
        ]
    );
    assert_eq!(symbols[205], "dict.entries");
    // Then the character rows of 06 "Character, sequence and dictionary
    // operations", and `toStr` then `parse` of every number type.
    let mut text = vec!["char.toU32".to_owned(), "char.fromU32".to_owned()];
    for owner in [
        "i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "f32", "f64",
    ] {
        for member in ["toStr", "parse"] {
            text.push(format!("{owner}.{member}"));
        }
    }
    assert_eq!(symbols[206..228], text[..]);
    assert_eq!(
        symbols[228..231],
        ["grant.limit", "grant.restrict", "grant.sub"]
    );
    // Then the other text rows of the same section.
    assert_eq!(
        symbols[231..238],
        [
            "str.concat",
            "str.length",
            "str.slice",
            "str.toChars",
            "str.fromChars",
            "str.toUtf8",
            "str.fromUtf8"
        ]
    );
    // Then the two steps of `Iter` over a builtin sequence.
    assert_eq!(symbols[238..], ["list.next", "dict.next"]);
    for row in CompilerIntrinsic::all() {
        assert_eq!(
            intrinsic_rule(row).is_some(),
            INTRINSIC_ROWS.contains(&row),
            "{}",
            row.symbol()
        );
    }
    for row in INTRINSIC_ROWS {
        assert!(row.is_row(), "{}", row.symbol());
        let rule = intrinsic_rule(*row).expect("a row of the list has a rule");
        let (operands, result) = owed(*row);
        assert_eq!(rule.operands, operands, "{}", row.symbol());
        assert_eq!(rule.result, result, "{}", row.symbol());
        // The operand count is the registry's parameter count.
        let (parameters, _) = row.signature();
        assert_eq!(rule.operands.len(), parameters.len(), "{}", row.symbol());
    }
    // A value that is no row has no rule.
    let no_row = CompilerIntrinsic::Convert(IntegerType::I32, IntegerType::I32);
    assert!(!no_row.is_row());
    assert_eq!(intrinsic_rule(no_row), None);
}

#[test]
fn the_example_of_the_intrinsic_kind_uses_a_row_with_a_rule() {
    let example = InstKind::Intrinsic.example();
    let rows: Vec<CompilerIntrinsic> = example
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.insts)
        .filter_map(|inst| match inst {
            Inst::Intrinsic { intrinsic, .. } => Some(*intrinsic),
            _ => None,
        })
        .collect();
    assert_eq!(rows.len(), 1, "{example}");
    assert!(INTRINSIC_ROWS.contains(&rows[0]), "{example}");
}

/// Every value that names no row is rejected, whatever its operands; the row
/// beside it in the registry is not.
#[test]
fn a_value_that_names_no_row_is_rejected() {
    let over_one_operand = |row: CompilerIntrinsic| {
        entry(
            2,
            vec![block(
                vec![
                    value(0, ValueClass::Scalar(ScalarClass::I32)),
                    Inst::Intrinsic {
                        dst: Slot(1),
                        intrinsic: row,
                        args: vec![Slot(0)],
                        origin: OriginId::NONE,
                    },
                ],
                ret(1),
            )],
        )
    };
    let mut unregistered = Vec::new();
    for integer in IntegerType::ALL {
        unregistered.push(CompilerIntrinsic::Convert(integer, integer));
        if !integer.is_signed() {
            unregistered.push(CompilerIntrinsic::Integer(integer, IntegerOp::Neg));
            unregistered
                .push(CompilerIntrinsic::Integer(integer, IntegerOp::NegChecked));
        }
    }
    assert_eq!(unregistered.len(), 8 + 2 * 4);
    for row in unregistered {
        assert!(!CompilerIntrinsic::all().contains(&row), "{row:?}");
        assert_rejected(
            &over_one_operand(row),
            &VerifyErrorKind::UnknownIntrinsic(row),
            &format!("{row:?}"),
        );
    }
    for row in [
        CompilerIntrinsic::Integer(IntegerType::I8, IntegerOp::Neg),
        CompilerIntrinsic::Convert(IntegerType::U8, IntegerType::I8),
    ] {
        assert!(CompilerIntrinsic::all().contains(&row), "{row:?}");
        assert_accepted(&over_one_operand(row), &row.symbol());
    }
}

/// A row of the registry outside `INTRINSIC_ROWS` has no rule: its operands
/// are read, its destination is written, and nothing is known of its classes
/// or its count. An executor rejects the program by the row's name.
#[test]
fn a_registered_row_without_a_rule_is_checked_for_occupancy_only() {
    let row = CompilerIntrinsic::DictFromList;
    assert!(row.is_row());
    assert!(!INTRINSIC_ROWS.contains(&row));
    let over = |setup: Vec<Inst>, args: &[u32], dst: u32| {
        let mut insts = setup;
        insts.push(Inst::Intrinsic {
            dst: Slot(dst),
            intrinsic: row,
            args: args.iter().copied().map(Slot).collect(),
            origin: OriginId::NONE,
        });
        entry(4, vec![block(insts, ret(dst))])
    };
    let scalar = || value(0, ValueClass::Scalar(ScalarClass::F64));
    assert_accepted(&over(vec![scalar()], &[0], 3), "one operand of any class");
    assert_accepted(&over(vec![scalar()], &[], 3), "no operand");
    assert_accepted(&over(vec![scalar()], &[0, 0, 0], 3), "three operands");
    assert_rejected(
        &over(vec![scalar()], &[1], 3),
        &VerifyErrorKind::ReadOfEmpty(Slot(1)),
        "an empty operand",
    );
    assert_rejected(
        &over(vec![scalar()], &[0], 0),
        &VerifyErrorKind::WriteOfFull(Slot(0)),
        "a full destination",
    );
}

/// `assert.equal` compares two values of one encodable type, which may be of
/// any class but a plan: a plan at either operand is rejected as a reference
/// where a value is owed, and a scalar beside a list is accepted.
#[test]
fn a_plan_is_no_operand_of_assert_equal() {
    let with = |plan_at: Option<usize>| {
        let mut insts = vec![
            value(0, ValueClass::Scalar(ScalarClass::I32)),
            value(1, ValueClass::Ref),
        ];
        if let Some(position) = plan_at {
            insts[position] = Inst::Plan {
                dst: Slot(slot_of(position)),
                function: FuncId(1),
                captures: Vec::new(),
            };
        }
        insts.push(Inst::Intrinsic {
            dst: Slot(2),
            intrinsic: CompilerIntrinsic::AssertEqual,
            args: vec![Slot(0), Slot(1)],
            origin: OriginId::NONE,
        });
        program(vec![
            function(0, false, 3, vec![block(insts, ret(2))]),
            function(
                0,
                false,
                1,
                vec![block(
                    vec![value(0, ValueClass::Scalar(ScalarClass::I32))],
                    ret(0),
                )],
            ),
        ])
    };
    assert_accepted(&with(None), "a scalar and a list");
    for position in [0, 1] {
        assert_rejected(
            &with(Some(position)),
            &VerifyErrorKind::ClassMismatch {
                slot: Slot(slot_of(position)),
                expected: ExpectedClass::Value,
                found: ValueClass::Ref,
            },
            &format!("a plan at operand {position}"),
        );
    }
}

/// A list may hold a plan (`docs/spec/03-effects.md`: "A plan can be stored"),
/// so the item `list.append` adds may be one, while the list it adds to is an
/// object that is no plan: a plan in place of the list is rejected as a
/// reference where an object is owed.
#[test]
fn a_plan_is_an_item_of_a_list_and_no_list() {
    let plan = |slot: u32| Inst::Plan {
        dst: Slot(slot),
        function: FuncId(1),
        captures: Vec::new(),
    };
    let with = |item_is_plan: bool, list_is_plan: bool| {
        let insts = vec![
            if list_is_plan {
                plan(0)
            } else {
                value(0, ValueClass::Ref)
            },
            if item_is_plan {
                plan(1)
            } else {
                value(1, ValueClass::Scalar(ScalarClass::F64))
            },
            Inst::Intrinsic {
                dst: Slot(2),
                intrinsic: CompilerIntrinsic::ListAppend,
                args: vec![Slot(0), Slot(1)],
                origin: OriginId::NONE,
            },
        ];
        program(vec![
            function(0, false, 3, vec![block(insts, ret(2))]),
            function(
                0,
                false,
                1,
                vec![block(
                    vec![value(0, ValueClass::Scalar(ScalarClass::I32))],
                    ret(0),
                )],
            ),
        ])
    };
    assert_accepted(&with(false, false), "a float item");
    assert_accepted(&with(true, false), "a plan item");
    assert_rejected(
        &with(false, true),
        &VerifyErrorKind::ClassMismatch {
            slot: Slot(0),
            expected: ExpectedClass::Object,
            found: ValueClass::Ref,
        },
        "a plan for the list",
    );
}
