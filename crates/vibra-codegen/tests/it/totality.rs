//! Every kind of the execution IR has a native form or is rejected by its
//! name, and the generator's list of kinds is within the stepper's. The test
//! over the kinds builds no program of its own and matches on no kind: it
//! emits the example the execution IR gives for each.

use vibra_codegen::{EmitError, GENERATED, emit};
use vibra_exec::{
    ConstId, Constant, Inst, InstKind, ScalarClass, ScalarOp, Slot, verified,
};
use vibra_ir::external::CompilerIntrinsic;
use vibra_nexus_eval::STEPPED;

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
    assert!(!vibra_nexus_bridge::INTRINSICS.contains(&CompilerIntrinsic::StrLength));
    let proof = verified(&mixed).expect("verified");
    for target in TARGETS {
        assert_eq!(
            emit(proof, &target, &inputs(&mixed)).err(),
            Some(EmitError::UnsupportedIntrinsic("str.length".to_owned()))
        );
    }
    assert_eq!(
        EmitError::UnsupportedIntrinsic("str.length".to_owned()).to_string(),
        "the code generator does not support the compiler row `str.length`"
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
    assert_eq!(refused, rows.len() - 2);
    let both = crate::programs::compiler_rows();
    let proof = verified(&both).expect("verified");
    for target in TARGETS {
        let result = emit(proof, &target, &inputs(&both));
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
