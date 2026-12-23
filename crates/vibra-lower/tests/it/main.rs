//! Whole-program admission, checked sources, verification and execution.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    missing_docs
)]

// The hand-built IR the tests of `vibra-ir` build on.
#[allow(dead_code)]
#[path = "../../../vibra-ir/tests/it/fixtures.rs"]
mod fixtures;

mod adapters;
mod callables;
mod captures;
mod closed;
mod conversion;
mod destructure;
mod fallback;
mod generics;
mod globals;
mod guards;
mod held;
mod host;
mod interface_plans;
mod invocation_guards;
mod iteration;
mod lookup;
mod matches;
mod plans;
mod private;
mod products;
mod programs;
mod projections;
mod residual;
mod selection;
mod source;
mod tail_matrix;
mod tail_values;
// The programs of the tail matrix, shared with `vibra-build` and
// `vibra-conformance`.
#[allow(dead_code)]
#[path = "../support/tails.rs"]
mod tails;
// Checked sources and the positions of a plan, shared with `vibra-conformance`.
#[path = "../support/plans.rs"]
mod support;
// Prepared targets, shared with the unit tests and `vibra-conformance`.
#[allow(dead_code)]
#[path = "../support/targets.rs"]
mod targets;

use std::collections::BTreeSet;

use vibra_ir::{CheckedProgram, Expr, MatchArm, Pattern, Type};
use vibra_lower::{LowerError, Refusal, form, lower};

use crate::fixtures::{function, node, signature};
use crate::programs::{lit, main_function, parts, program};

fn reason(error: LowerError) -> Refusal {
    let LowerError::Refused(reason, _) = error else {
        panic!("{error}")
    };
    reason
}

/// The first refused form reached by the program.
#[track_caller]
fn refusal(program: &CheckedProgram) -> &'static str {
    match lower(program).map_err(reason) {
        Err(Refusal::NotLowered(name)) => name,
        other => panic!("expected a refusal by a form's name, got {other:?}"),
    }
}

/// What the lowering answers for the program of `source`, whose entry is
/// `sample` and where `$REFUSED` stands for the statement
/// [`targets::REFUSED`]: the form it refuses. The same source with a constant
/// the checker admits there lowers, so nothing else in it is refused.
#[track_caller]
fn refusal_in(source: &str) -> &'static str {
    let source = source.replace("$REFUSED", targets::REFUSED) + targets::REFUSED_TYPE;
    let (_, program) = support::checked(&source);
    lower(&program).unwrap_or_else(|error| panic!("{source}\n{error}"));
    refusal(&targets::refusing(&program))
}

/// The names no program has as its first form, each with what the walk
/// meets before it.
const NEVER_FIRST: [(&str, &str); 9] = [
    (
        form::VARIABLE,
        "a slot holds a value after a parameter of the entry, a `let`, a pattern, \
         or an exit guard bound it, and each of those is a form met first",
    ),
    (
        form::CAPTURED,
        "an environment is read inside a closure, whose own form is met first",
    ),
    (
        form::CONSTRUCT,
        "the construction it holds is named before it",
    ),
    (form::CALL, "the target it holds is named before it"),
    (form::TAIL_CALL, "the target it holds is named before it"),
    (
        form::DEFAULT,
        "it stands only as a labelled argument of a call, which is met first",
    ),
    (form::BODY_EXPR, "a source body is named after its nodes"),
    (
        form::BODY_INTRINSIC,
        "every row of the `@compiler` registry takes an operand that is no \
         grant, so a function bound to one is no entry",
    ),
    (
        form::BODY_HOST,
        "it is the body of an interface member, which is no entry",
    ),
];

/// Every program whose first form we can construct. If that form is
/// admitted, check the exact later refusal (their literal is an interface value, which only constructed IR has as a constant).
#[test]
fn first_forms_and_refusals() {
    let programs = programs::first_forms();
    for (name, program) in &programs {
        if *name == form::WIDEN_ATOM {
            let code = lower(program).expect("widening preserves the singleton");
            assert_eq!(code.constants, [vibra_exec::Constant::Atom("a".into())]);
            vibra_exec::verified(&code).expect("verified widening");
            continue;
        }
        // The wrapper fixture holds an `F64` literal, which lowers: the cell
        // is the bits of the checked constant in the class of its width.
        if *name == form::CONSTRUCTION_WRAPPER {
            let code = lower(program).expect("a wrapper of an `F64` literal lowers");
            let scalars: Vec<_> = code
                .functions
                .iter()
                .flat_map(|function| &function.blocks)
                .flat_map(|block| &block.insts)
                .filter_map(|inst| match inst {
                    vibra_exec::Inst::Scalar { class, bits, .. } => {
                        Some((*class, *bits))
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(scalars, [(vibra_exec::ScalarClass::F64, 1.5_f64.to_bits())]);
            vibra_exec::verified(&code).expect("verified wrapper");
            continue;
        }
        // The dict fixture's key is an atom, which conforms to `Ordered`
        // structurally: no static call compares two of them.
        if *name == form::CONSTRUCTION_DICT {
            assert_eq!(
                lower(program).map_err(reason),
                Err(Refusal::NotLowered(form::OTHER_DICT_KEY))
            );
            continue;
        }
        // The intrinsic fixture is `str.length` over a `Str` constant, an
        // execution row: it lowers to the one instruction of the row.
        if *name == form::INTRINSIC {
            let code = lower(program).expect("`str.length` lowers");
            let rows: Vec<_> = code
                .functions
                .iter()
                .flat_map(|function| &function.blocks)
                .flat_map(|block| &block.insts)
                .filter_map(|inst| match inst {
                    vibra_exec::Inst::Intrinsic { intrinsic, .. } => Some(*intrinsic),
                    _ => None,
                })
                .collect();
            assert_eq!(rows, [vibra_ir::external::CompilerIntrinsic::StrLength]);
            vibra_exec::verified(&code).expect("verified text length");
            continue;
        }
        assert_eq!(
            lower(program).map_err(reason),
            Err(Refusal::NotLowered(if form::SLICE.contains(name) {
                form::OTHER_LITERAL
            } else {
                name
            })),
            "the program whose first form is {name}"
        );
    }
    let first: Vec<&str> = programs.iter().map(|(name, _)| *name).collect();
    let never: Vec<&str> = NEVER_FIRST.iter().map(|(name, _)| *name).collect();
    let covered: BTreeSet<&str> = first.iter().chain(&never).copied().collect();
    assert_eq!(
        covered.len(),
        first.len() + never.len(),
        "a name has two programs, or a program and a reason to have none"
    );
    assert_eq!(
        covered,
        form::SLICE
            .iter()
            .chain(form::REFUSED)
            .copied()
            .filter(|name| !SUBFORMS.contains(name))
            .collect::<BTreeSet<_>>()
    );
}

const SUBFORMS: [&str; 15] = [
    form::OTHER_DICT_KEY,
    form::OTHER_LITERAL,
    form::OTHER_PATTERN,
    form::INVARIANT,
    form::PRODUCT_PLAN,
    form::DYNAMIC_CONTRACT,
    form::VALUE_DEFAULT,
    form::OPEN_WIDENING,
    form::PROCEDURE_CALL,
    form::PROCEDURE_BODY,
    form::ENTRY_RECORD,
    form::TEST_WORLD,
    form::BYTES_CONSTRUCTOR,
    form::OTHER_EQUALITY,
    form::STR_CONSTRUCTOR,
];

/// A program whose first reachable form is a refused literal is refused for the
/// literal, and for nothing after it.
#[test]
fn the_refusal_is_the_first_form() {
    let literal_then_match = node(Expr::Sequence(vec![lit(1), a_match()]));
    assert_eq!(
        refusal(&program(
            parts(),
            main_function(programs::refused_type(), lit(1), 0)
        )),
        form::OTHER_LITERAL
    );
    // The sequence is met before the literal it holds, and the literal
    // before the `match` after it.
    assert_eq!(
        refusal(&program(
            parts(),
            main_function(programs::refused_type(), literal_then_match, 0)
        )),
        form::OTHER_LITERAL
    );
}

/// `match 0 { 0 => 1, _ => 2 }`.
fn a_match() -> vibra_ir::Node {
    node(Expr::Match {
        subject: Box::new(lit(0)),
        arms: vec![
            MatchArm {
                pattern: Pattern::Literal(
                    vibra_ir::Constant::new(
                        programs::refused_type(),
                        programs::refused_value(0),
                    )
                    .unwrap(),
                ),
                body: lit(1),
            },
            MatchArm {
                pattern: Pattern::Discard,
                body: lit(2),
            },
        ],
        value_type: programs::refused_type(),
    })
}

/// `match 0 { _ => 1 }`.
fn a_one_arm_match() -> vibra_ir::Node {
    node(Expr::Match {
        subject: Box::new(lit(0)),
        arms: vec![MatchArm {
            pattern: Pattern::Discard,
            body: lit(1),
        }],
        value_type: programs::refused_type(),
    })
}

/// A form in a function nothing reaches is never the reason: an entry of
/// one literal beside an unreachable function with a `match` is refused for
/// the literal. The same function as the entry is refused for its `match`,
/// so it is its place, not its form, that keeps it out of the answer.
#[test]
fn unreachable_forms_do_not_refuse() {
    let beside = || {
        let mut parts = parts();
        parts.functions.push(function(
            "unreachable",
            signature(Vec::new(), programs::refused_type()),
            a_match(),
            0,
        ));
        parts
    };
    let literal_entry =
        program(beside(), main_function(programs::refused_type(), lit(1), 0));
    assert_eq!(refusal(&literal_entry), form::OTHER_LITERAL);

    let set = literal_entry.module_set().clone();
    let match_entry = CheckedProgram::for_entry(set, 0).unwrap();
    assert_eq!(refusal(&match_entry), form::OTHER_PATTERN);
}

#[test]
fn slice_irrefutable_let_is_a_one_arm_match_distinguished_from_multi_arm_match() {
    let prepared = targets::slice_case("V2-RUNTIME-slice-reads-twice");
    assert!(form::SLICE.contains(&form::GLOBAL));
    let leaves = targets::leaves(&prepared);
    vibra_lower::lower_with_leaves(&prepared.program, &leaves).unwrap();
    let is_code = prepared
        .program
        .module_set()
        .functions()
        .iter()
        .find(|func| func.name.ends_with(".isCode"))
        .expect("slice program contains isCode");
    let vibra_ir::FunctionBody::Expr(body) = &is_code.body else {
        panic!("isCode has a source body");
    };
    let Expr::Match { arms, .. } = &body.expr else {
        panic!(
            "expected one-arm Expr::Match in isCode, got {:?}",
            body.expr
        );
    };
    assert_eq!(
        arms.len(),
        1,
        "let ExitCode(value) be code lowers to 1-arm Match"
    );
    assert!(
        matches!(arms[0].pattern, Pattern::Wrapper(_)),
        "expected Wrapper pattern in isCode, got {:?}",
        arms[0].pattern
    );

    let one_arm = program(
        parts(),
        main_function(programs::refused_type(), a_one_arm_match(), 0),
    );
    let two_arm = program(
        parts(),
        main_function(programs::refused_type(), a_match(), 0),
    );
    let refutable_one_arm = program(
        parts(),
        main_function(
            programs::refused_type(),
            node(Expr::Match {
                subject: Box::new(lit(0)),
                arms: vec![MatchArm {
                    pattern: Pattern::Literal(
                        vibra_ir::Constant::new(
                            programs::refused_type(),
                            programs::refused_value(0),
                        )
                        .unwrap(),
                    ),
                    body: lit(1),
                }],
                value_type: programs::refused_type(),
            }),
            0,
        ),
    );
    assert!(form::SLICE.contains(&form::MATCH_ONE_ARM));
    assert_eq!(refusal(&one_arm), form::OTHER_LITERAL);
    // Both are matches of the slice, refused for their literal pattern.
    assert!(form::SLICE.contains(&form::MATCH));
    assert_eq!(refusal(&two_arm), form::OTHER_PATTERN);
    assert_eq!(refusal(&refutable_one_arm), form::OTHER_PATTERN);
    assert_ne!(refusal(&one_arm), refusal(&two_arm));
}

/// ATK-native-lower-iterative
#[test]
fn atk_native_lower_iterative() {
    use fixtures::void;
    let mut deep = void();
    for _ in 0..vibra_workspace::source_nesting_limit() {
        deep = node(Expr::Let {
            slot: None,
            value: Box::new(void()),
            body: Box::new(deep),
        });
    }
    let long = node(Expr::Sequence((0..100_000).map(|_| void()).collect()));
    // Each binding holds what an await returned, and the last await leaves
    // every scope at once.
    let awaited = || {
        node(Expr::Await {
            plan: Box::new(fixtures::call(0, Vec::new())),
        })
    };
    let mut awaits = awaited();
    for _ in 0..vibra_workspace::source_nesting_limit() {
        awaits = node(Expr::Let {
            slot: Some(0),
            value: Box::new(awaited()),
            body: Box::new(awaits),
        });
    }
    let awaits = node(Expr::Return(Box::new(awaits)));
    // The last needs a slot for its value, one for each binding, and one for
    // the plan being awaited.
    let nested = u32::try_from(vibra_workspace::source_nesting_limit()).unwrap() + 2;
    for (body, bound, slots) in [(deep, 0, 1), (long, 0, 1), (awaits, 1, nested)] {
        let mut entry = main_function(Type::Void, body, bound);
        entry.context = vibra_ir::BodyContext::Procedure(vibra_ir::Row::empty());
        let checked = program(programs::with_procedure(), entry);
        std::thread::scope(|scope| {
            std::thread::Builder::new()
                .stack_size(256 * 1024)
                .spawn_scoped(scope, || {
                    let output = lower(&checked).unwrap();
                    vibra_exec::verified(&output).unwrap();
                    assert_eq!(output.functions[0].slots, slots);
                })
                .unwrap()
                .join()
                .unwrap();
        });
    }
}
