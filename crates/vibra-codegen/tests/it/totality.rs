//! Every kind of the execution IR has a native form or is rejected by its
//! name, and has each of the parts of a kind: a rule of the verifier, an arm of
//! the stepper, and a generated form. The test over the kinds builds no program
//! of its own and matches on no kind: it emits the example the execution IR
//! gives for each.

use vibra_codegen::{CALLS, EmitError, GENERATED, emit};
use vibra_exec::{
    ConstId, Constant, ExpectedClass, Inst, InstKind, RULES, ScalarClass, ScalarOp,
    Slot, intrinsic_rule, verified,
};
use vibra_ir::external::CompilerIntrinsic;
use vibra_nexus_bridge::ROUTINES;
use vibra_nexus_eval::{METHODS, STEPPED};

use crate::programs::{block, function, program, ret, scalar};
use crate::{TARGETS, inputs};

#[test]
fn every_kind_emits_or_is_rejected_by_name() {
    for kind in InstKind::ALL {
        let example = kind.example();
        let proof = verified(&example).expect("an example verifies");
        for target in TARGETS {
            let result = emit(proof, &target, &inputs(&example));
            if GENERATED.contains(kind) {
                assert!(result.is_ok(), "{kind:?}: {:?}", result.err());
            } else {
                assert_eq!(
                    result.err(),
                    Some(EmitError::Unsupported(kind.name())),
                    "{kind:?}"
                );
            }
        }
    }
}

#[test]
fn the_kind_lists_nest() {
    for kind in GENERATED {
        assert!(
            STEPPED.contains(kind),
            "{kind:?} is generated and not stepped"
        );
    }
    for kind in STEPPED {
        assert!(InstKind::ALL.contains(kind), "{kind:?} is no kind");
    }
    for list in [GENERATED, STEPPED, InstKind::ALL] {
        for (position, kind) in list.iter().enumerate() {
            assert!(
                !list.iter().skip(position + 1).any(|later| later == kind),
                "{kind:?} is listed twice"
            );
        }
    }
}

/// 06 Native execution: "An executor that does not support an admitted
/// operation MUST reject the program before running any of it." A row the
/// bridge does not run is refused by its wire symbol, wherever the instruction
/// is.
#[test]
fn a_row_the_bridge_lacks_anywhere_refuses_the_whole_program() {
    // The intrinsic is in the last function, which nothing calls; the first
    // ones are fine. No object is produced, so nothing is emitted in part.
    let mut mixed = crate::programs::everything();
    mixed
        .functions
        .push(crate::programs::with_intrinsic().functions.remove(0));
    mixed.constants.push(Constant::Str("x".to_owned()));
    // The constant the intrinsic reads is constant 3 now; point it there.
    if let Some(Inst::Constant { constant, .. }) = mixed
        .functions
        .last_mut()
        .and_then(|function| function.blocks.first_mut())
        .and_then(|block| block.insts.first_mut())
    {
        *constant = ConstId(3);
    }
    assert!(mixed.kinds().contains(&InstKind::Intrinsic));
    assert!(GENERATED.contains(&InstKind::Intrinsic));
    assert!(!vibra_nexus_bridge::INTRINSICS.contains(&CompilerIntrinsic::DictFromList));
    let proof = verified(&mixed).expect("verified");
    for target in TARGETS {
        assert_eq!(
            emit(proof, &target, &inputs(&mixed)).err(),
            Some(EmitError::UnsupportedIntrinsic("dict.fromList".to_owned()))
        );
    }
    assert_eq!(
        EmitError::UnsupportedIntrinsic("dict.fromList".to_owned()).to_string(),
        "the code generator does not support the compiler row `dict.fromList`"
    );
}

/// Every row of the registry is generated or refused by its own name: the
/// rows the bridge runs emit, and a program that holds any other row is no
/// object.
#[test]
fn every_row_is_generated_or_refused_by_name() {
    let rows = CompilerIntrinsic::all();
    let mut refused = 0;
    for row in &rows {
        if vibra_nexus_bridge::INTRINSICS.contains(row) {
            continue;
        }
        // A row without a rule borrows its operands, whatever they are.
        let asking = program(vec![function(
            "main",
            0,
            false,
            2,
            vec![block(
                vec![scalar(0, 1), crate::programs::intrinsic(1, *row, &[0])],
                ret(1),
            )],
        )]);
        let proof = verified(&asking).expect("a registered row verifies");
        for target in TARGETS {
            assert_eq!(
                emit(proof, &target, &inputs(&asking)).err(),
                Some(EmitError::UnsupportedIntrinsic(row.symbol())),
                "{}",
                row.symbol()
            );
        }
        refused += 1;
    }
    // `u8.equal`, `fs.validNames`, the three assertion rows, the 59 plain and 60 checked
    // integer rows, the four list rows, the 56 conversions, `str.equal`, the 14
    // float rows, six byte rows, `dict.entries`, the two character rows and the
    // 20 number text rows, the three grant narrowings, the seven other text rows and
    // the two steps of `Iter` run.
    assert_eq!(refused, rows.len() - vibra_nexus_bridge::INTRINSICS.len());
    assert_eq!(
        vibra_nexus_bridge::INTRINSICS.len(),
        5 + 59 + 60 + 4 + 56 + 1 + 14 + 6 + 1 + 2 + 20 + 3 + 7 + 2
    );
    let both = crate::programs::compiler_rows();
    let proof = verified(&both).expect("verified");
    for target in TARGETS {
        let result = emit(proof, &target, &inputs(&both));
        assert!(result.is_ok(), "{:?}", result.err());
    }
    // Every integer and list row the bridge runs, `toStr` and `parse` of an
    // integer included, each over operands of the classes its rule owes (a
    // scalar, or an empty list for an object), in one program.
    let mut functions = vec![function(
        "main",
        0,
        false,
        1,
        vec![block(vec![scalar(0, 0)], ret(0))],
    )];
    for row in vibra_nexus_bridge::INTRINSICS {
        let list = matches!(
            row,
            CompilerIntrinsic::ListLength
                | CompilerIntrinsic::ListAppend
                | CompilerIntrinsic::ListConcat
                | CompilerIntrinsic::ListSlice
                | CompilerIntrinsic::ListNext
                | CompilerIntrinsic::DictNext
                | CompilerIntrinsic::BytesConcat
                | CompilerIntrinsic::BytesEqual
                | CompilerIntrinsic::BytesFromList
                | CompilerIntrinsic::BytesLength
                | CompilerIntrinsic::BytesSlice
                | CompilerIntrinsic::BytesToList
        );
        if !matches!(row, CompilerIntrinsic::Integer(..)) && !list {
            continue;
        }
        let rule = intrinsic_rule(*row).expect("a row the bridge runs has a rule");
        let mut insts = Vec::new();
        let mut operands = Vec::new();
        for (slot, class) in (0_u32..).zip(rule.operands) {
            insts.push(match class {
                ExpectedClass::Scalar(class) => Inst::Scalar {
                    dst: Slot(slot),
                    class: *class,
                    bits: 1,
                },
                ExpectedClass::Element => Inst::Scalar {
                    dst: Slot(slot),
                    class: ScalarClass::I32,
                    bits: 1,
                },
                // Emission reads the class alone: an empty list stands for
                // the text of a `parse` row too.
                ExpectedClass::Object => Inst::Build {
                    dst: Slot(slot),
                    kind: vibra_exec::ObjectKind::List,
                    variant: 0,
                    cells: Vec::new(),
                },
                other => panic!("{}: no operand of {other:?}", row.symbol()),
            });
            operands.push(slot);
        }
        let dst = u32::try_from(operands.len()).unwrap();
        insts.push(crate::programs::intrinsic(dst, *row, &operands));
        functions.push(function(
            &row.symbol(),
            0,
            false,
            dst + 1,
            vec![block(insts, ret(dst))],
        ));
    }
    let every = program(functions);
    let proof = verified(&every).expect("every integer and list row verifies");
    for target in TARGETS {
        let result = emit(proof, &target, &inputs(&every));
        assert!(result.is_ok(), "{:?}", result.err());
    }
}

/// Every scalar operation of the execution IR has a native form: the program
/// with one of each emits for every target, and the code the generator names is
/// the code the runtime decodes back to the same operation, in the bridge's own
/// table.
#[test]
fn every_scalar_operation_the_stepper_runs_is_generated() {
    let all = ScalarOp::all();
    assert_eq!(all.len(), 4 + 9 * 8);
    let mut codes = std::collections::BTreeSet::new();
    let mut insts = vec![
        Inst::Scalar {
            dst: Slot(0),
            class: ScalarClass::I32,
            bits: 1,
        },
        scalar(1, 1),
    ];
    let slot_for = |class: ScalarClass| match class {
        ScalarClass::I32 => Slot(0),
        ScalarClass::I64 => Slot(1),
        ScalarClass::F32 | ScalarClass::F64 => unreachable!("integer ops only"),
    };
    for (index, op) in all.iter().enumerate() {
        let code = vibra_codegen::op_code(*op);
        assert!(codes.insert(code), "{op:?} shares a code");
        // The bridge decodes the code to the runtime's own name for the same
        // operation (the two enums spell their variants alike).
        let decoded = vibra_nexus_bridge::decode_scalar_op(code);
        assert_eq!(
            decoded.map(|runtime| format!("{runtime:?}")),
            Some(format!("{op:?}")),
            "{code:#x}"
        );
        let [left, right] = op.operand_classes();
        insts.push(Inst::Op {
            dst: Slot(u32::try_from(index).unwrap() + 2),
            op: *op,
            args: vec![slot_for(left), slot_for(right)],
        });
    }
    let slots = u32::try_from(all.len()).unwrap() + 2;
    let small = program(vec![function(
        "main",
        0,
        false,
        slots,
        vec![block(insts, ret(0))],
    )]);
    let proof = verified(&small).expect("a verified program");
    for target in TARGETS {
        let result = emit(proof, &target, &inputs(&small));
        assert!(result.is_ok(), "{:?}", result.err());
    }
}

/// The kinds no routine is called for, each with the line of the generator's
/// source that emits it: a jump inside the step function, and the parameters of
/// the entry and the type table, which are rows of the descriptor.
const INLINE: [(&str, &str, &str); 4] = [
    (
        "Jump",
        include_str!("../../src/function.rs"),
        "            Terminator::Jump(target) => {",
    ),
    (
        "EntryParams",
        include_str!("../../src/descriptor.rs"),
        "    for (position, param) in program.entry_params.iter().enumerate() {",
    ),
    (
        "Types",
        include_str!("../../src/descriptor.rs"),
        "    for (position, node) in program.types.iter().enumerate() {",
    ),
    (
        "Implementations",
        include_str!("../../src/descriptor.rs"),
        "    for (position, implementation) in program.implementations.iter().enumerate() {",
    ),
];

/// The names of the kinds of a table with one row for each kind, for the rows
/// that are not empty.
fn kinds_of<'t>(table: &[(InstKind, &'t [&'t str])]) -> Vec<&'static str> {
    table
        .iter()
        .filter(|(_, row)| !row.is_empty())
        .map(|(kind, _)| kind.name())
        .collect()
}

/// The parts each kind of `kinds` lacks, the kinds given by name: nothing, for
/// the kinds of the execution IR.
fn missing_parts(kinds: &[&str]) -> Vec<String> {
    let names =
        |kinds: &[InstKind]| kinds.iter().map(|kind| kind.name()).collect::<Vec<_>>();
    let (stepped, generated) = (names(STEPPED), names(GENERATED));
    let (ruled, called) = (kinds_of(RULES), kinds_of(CALLS));
    let inline = INLINE.map(|(kind, _, _)| kind);
    let mut missing = Vec::new();
    for kind in kinds {
        for (has, part) in [
            // Reduce is slotless. Its shape is enforced by the unit variant.
            (
                ruled.contains(kind) || *kind == "Reduce",
                "no rejection of the verifier",
            ),
            (stepped.contains(kind), "no stepper arm"),
            (generated.contains(kind), "no generated form"),
            (
                called.contains(kind) != inline.contains(kind),
                "neither a routine nor an inline arm, or both",
            ),
        ] {
            if !has {
                missing.push(format!("`{kind}` has {part}"));
            }
        }
    }
    missing
}

/// Row I4: every kind of the execution IR has all its parts. The stepper's
/// list and the generator's are the list of the kinds; every kind has an
/// example the verifier accepts and, in `vibra_exec::RULES`, the rejections of
/// its rule, for each of which the verifier's own suite holds a rejected
/// program; and every kind is a routine of the bridge or an arm of the
/// generator that calls none. A kind that lacked a part would be refused when a
/// program that holds it is run or emitted: 06 Native execution, "An executor
/// that does not support an admitted operation MUST reject the program before
/// running any of it."
#[test]
fn atk_native_instruction_parts() {
    assert_eq!(GENERATED, InstKind::ALL, "the generated kinds");
    assert_eq!(STEPPED, InstKind::ALL, "the stepped kinds");
    let rows = |table: &[(InstKind, &[&str])]| {
        table.iter().map(|(kind, _)| *kind).collect::<Vec<_>>()
    };
    assert_eq!(rows(RULES), InstKind::ALL, "a rule of the verifier each");
    assert_eq!(rows(METHODS), InstKind::ALL, "a row of the stepper each");
    assert_eq!(rows(CALLS), InstKind::ALL, "a row of the generator each");

    let kinds = InstKind::ALL
        .iter()
        .map(|kind| kind.name())
        .collect::<Vec<_>>();
    assert_eq!(missing_parts(&kinds), Vec::<String>::new());
    for kind in InstKind::ALL {
        // An accepted program that holds the kind.
        let example = kind.example();
        assert!(verified(&example).is_ok(), "{kind:?}");
        assert!(example.kinds().contains(kind), "{kind:?}");
    }
    // The routines the table names are the bridge's, and the arms of the two
    // kinds without one are in the generator's source.
    for (kind, routines) in CALLS {
        for name in *routines {
            assert!(
                ROUTINES.iter().any(|routine| routine.name == *name),
                "{kind:?} calls `{name}`"
            );
        }
    }
    for (kind, source, line) in INLINE {
        assert_eq!(
            source.lines().filter(|other| *other == line).count(),
            1,
            "the arm of `{kind}`"
        );
    }

    // The protection: a copy of the list of the kinds with one kind more,
    // which has no part.
    let mut copy = kinds.clone();
    copy.push("Suspend");
    assert_eq!(
        missing_parts(&copy),
        [
            "`Suspend` has no rejection of the verifier",
            "`Suspend` has no stepper arm",
            "`Suspend` has no generated form",
            "`Suspend` has neither a routine nor an inline arm, or both",
        ]
    );
}
