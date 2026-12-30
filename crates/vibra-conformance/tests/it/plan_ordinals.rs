//! Compare the invocation and parent at each frame entry across both executors.

#[path = "../../../vibra-nexus-eval/tests/support/stepper.rs"]
mod stepper;

use stepper::{POSITIONS, Position, origin, pairs};
use vibra_interp::{MemoryBudget, run_test_probing};
use vibra_ir::{
    Arguments, BodyContext, CallTarget, CheckedFunction, CheckedModuleSet,
    CheckedProgram, Constant, Expr, FnType, FunctionBody, IntentType, ModuleSetParts,
    NamedTypes, Node, ProcType, Row, SignatureRecord, Type, Value,
};

const PROBE: usize = 0;
const LEAF: usize = 1;
const OUTER: usize = 2;
const BETWEEN: usize = 3;
const ENTRY: usize = 4;

fn node(expr: Expr) -> Node {
    Node::new(expr, origin(0))
}

fn void() -> Node {
    node(Expr::Literal(
        Constant::new(Type::Void, Value::Void).unwrap(),
    ))
}

fn call(function: usize, positional: Vec<Node>) -> Node {
    node(Expr::Call {
        target: CallTarget::Direct {
            function,
            type_arguments: vec![],
        },
        arguments: Arguments {
            positional,
            labelled: vec![],
        },
    })
}

fn function(name: &str, ty: Type, body: Node, slot_count: usize) -> CheckedFunction {
    CheckedFunction {
        name: name.to_owned(),
        context: BodyContext::Pure,
        signature: SignatureRecord::new(vec![], ty).unwrap(),
        defaults: vec![],
        entry_guard: Vec::new(),
        exit_guard: None,
        body: FunctionBody::Expr(Box::new(body)),
        slot_count,
        origin: origin(0),
    }
}

fn proc(name: &str, parameters: Vec<Type>, body: Node) -> CheckedFunction {
    let count = parameters.len();
    let ty = Type::Proc(Box::new(ProcType {
        parameters,
        labels: NamedTypes::empty(),
        result: Type::Void,
        effects: Row::empty(),
    }));
    CheckedFunction {
        context: BodyContext::Procedure(Row::empty()),
        ..function(name, ty, body, count)
    }
}

fn await_plan(plan: Node) -> Node {
    node(Expr::Await {
        plan: Box::new(plan),
    })
}

fn returning(value: Node) -> Node {
    node(Expr::Return(Box::new(value)))
}

/// Probe once at entry to each body, including the ordinary function.
/// The interpreter runs a test body as invocation one. Only the sequence
/// of invocation identities is compared, independently of result type.
fn checked(position: Position) -> CheckedProgram {
    use Position::*;
    let probe = || call(PROBE, vec![]);
    let sequence = |items| node(Expr::Sequence(items));
    let intent = Type::Intent(Box::new(IntentType {
        result: Type::Void,
        effects: Row::empty(),
    }));
    let plan = || {
        node(Expr::Variable {
            slot: 0,
            value_type: intent.clone(),
        })
    };
    let run = || await_plan(plan());
    let body = match position {
        Once => sequence(vec![run(), void()]),
        Twice => sequence(vec![run(), run(), void()]),
        Tail => returning(run()),
        Nested | NestedTail => {
            sequence(vec![await_plan(call(OUTER, vec![plan()])), void()])
        }
        Between => sequence(vec![run(), call(BETWEEN, vec![]), run(), void()]),
    };
    let entry = node(Expr::Let {
        slot: Some(0),
        value: Box::new(call(LEAF, vec![void(), void()])),
        body: Box::new(body),
    });
    let outer = if position == NestedTail {
        sequence(vec![probe(), returning(run())])
    } else {
        sequence(vec![probe(), run(), returning(void())])
    };
    let nullary = || Type::function(FnType::new(vec![], Type::Void));
    let functions = vec![
        function("probe", nullary(), void(), 0),
        proc(
            "leaf",
            vec![Type::Void, Type::Void],
            sequence(vec![probe(), returning(void())]),
        ),
        proc("outer", vec![intent], outer),
        function("between", nullary(), probe(), 0),
        CheckedFunction {
            context: BodyContext::Procedure(Row::empty()),
            ..function("entry", nullary(), sequence(vec![probe(), entry]), 1)
        },
    ];
    let set = CheckedModuleSet::try_new(ModuleSetParts {
        functions,
        ..Default::default()
    })
    .unwrap();
    CheckedProgram::for_entry(set, ENTRY).unwrap()
}

#[test]
fn ordinals_follow_the_reference() {
    for position in POSITIONS {
        let (execution, probes) =
            run_test_probing(&checked(position), MemoryBudget::DEFAULT, PROBE).unwrap();
        assert_eq!(execution.failure, None);
        let reference = probes
            .iter()
            .map(|i| (i.ordinal, i.parent))
            .collect::<Vec<_>>();
        for quota in [1, vibra_nexus::UNBOUNDED] {
            assert_eq!(
                pairs(position, quota),
                reference,
                "{position:?} quota {quota}"
            );
        }
    }
}
