//! Checked registry calls, independent of the source implementation of Iter.fold.

use crate::fixtures::{
    call, fn_type, function, int, library_definitions, library_without, node, origin,
    signature, variable,
};
use vibra_ir::external::{CompilerIntrinsic, IntegerOp, IntegerType};
use vibra_ir::{
    CheckedFunction, CheckedModuleSet, CheckedProgram, ClosureBody, Constant, Expr,
    Library, MatchArm, ModuleSetParts, Pattern, Type, Value,
};

/// A subtraction from ten. A deliberately incomplete match in the failing
/// reducer exercises the runtime's invalid-program path on the second item.
pub(crate) fn fold(items: &[i32], registry_body: bool, fail: bool) -> CheckedProgram {
    let list = Type::list(Type::I32);
    let callback = fn_type(vec![Type::I32, Type::I32], Type::I32);
    let integer = |op, arguments| {
        node(Expr::Intrinsic {
            intrinsic: CompilerIntrinsic::Integer(IntegerType::I32, op),
            type_arguments: vec![],
            arguments,
        })
    };
    let item = || variable(1, Type::I32);
    let difference = integer(IntegerOp::Sub, vec![variable(0, Type::I32), item()]);
    let body = if fail {
        node(Expr::Match {
            subject: Box::new(integer(IntegerOp::Equal, vec![item(), int(2)])),
            // The single-arm form represents an irrefutable let. Use a
            // multi-arm match with no false arm to force the defect edge.
            arms: vec![
                MatchArm {
                    pattern: Pattern::Case {
                        case: "true".into(),
                        fields: vec![],
                    },
                    body: difference,
                };
                2
            ],
            value_type: Type::I32,
        })
    } else {
        difference
    };
    let step = node(Expr::Closure {
        closure: std::sync::Arc::new(ClosureBody {
            value_type: callback.clone(),
            slot_count: 2,
            captures: vec![],
            defaults: vec![],
            body,
            entry_guard: Vec::new(),
            exit_guard: None,
        }),
        captures: vec![],
    });
    let values = Value::List(items.iter().copied().map(Value::I32).collect());
    let arguments = vec![
        node(Expr::Literal(Constant::new(list.clone(), values).unwrap())),
        int(10),
        step,
    ];
    let intrinsic = CompilerIntrinsic::ListFold;
    let type_arguments = vec![Type::I32, Type::I32];
    let mut functions = Vec::new();
    let expression = if registry_body {
        functions.push(CheckedFunction::external(
            "fold",
            signature(vec![list, Type::I32, callback], Type::I32),
            intrinsic,
            type_arguments,
            origin(),
        ));
        call(0, arguments)
    } else {
        node(Expr::Intrinsic {
            intrinsic,
            type_arguments,
            arguments,
        })
    };
    let entry = functions.len();
    functions.push(function(
        "main",
        signature(vec![], Type::I32),
        expression,
        0,
    ));
    let set = CheckedModuleSet::try_new(ModuleSetParts {
        library: library_without(&[
            Library::Iter,
            Library::Equatable,
            Library::Ordered,
            Library::Encodable,
        ]),
        types: library_definitions(),
        functions,
        ..ModuleSetParts::default()
    })
    .unwrap();
    CheckedProgram::for_entry(set, entry).unwrap()
}

#[allow(dead_code)]
/// Saturation makes the order of the two extreme operands observable.
pub(crate) fn vectors() -> Vec<(Vec<i32>, Option<i32>)> {
    vec![
        (vec![], Some(10)),
        (vec![2, 5], Some(3)),
        (vec![i32::MIN, i32::MAX], Some(0)),
        (vec![1; 1024], Some(-1014)),
        (vec![2, 5, 2], None),
    ]
}
