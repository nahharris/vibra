//! The host tests of `vibra-lower`: no checked program lowers, and each is
//! refused by the name of the first form the walk meets.
//!
//! Every checked program here is built by hand with `vibra-ir`, as that
//! crate's own tests build theirs; none comes from the checker.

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

mod closed;
mod programs;

use std::collections::BTreeSet;

use vibra_ir::{CheckedProgram, Expr, MatchArm, Pattern, Type};
use vibra_lower::{LowerError, form, lower};

use crate::fixtures::{function, int, node, signature};
use crate::programs::{main_function, parts, program};

/// The name `program` is refused by.
#[track_caller]
fn refusal(program: &CheckedProgram) -> &'static str {
    match lower(program) {
        Err(LowerError::NotLowered(name)) => name,
        other => panic!("expected a refusal by a form's name, got {other:?}"),
    }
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

/// 06 Native execution: "An executor that does not support an admitted
/// operation MUST reject the program before running any of it." No form is
/// lowered, so a program is refused by the first form it reaches, and no
/// `Program` comes back.
#[test]
fn nothing_lowers() {
    let programs = programs::first_forms();
    for (name, program) in &programs {
        assert_eq!(
            lower(program),
            Err(LowerError::NotLowered(name)),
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
    assert_eq!(covered, form::ALL.iter().copied().collect::<BTreeSet<_>>());
}

/// A program whose first reachable form is a literal is refused for the
/// literal, and for nothing after it.
#[test]
fn the_refusal_is_the_first_form() {
    let literal_then_match = node(Expr::Sequence(vec![int(1), a_match()]));
    assert_eq!(
        refusal(&program(parts(), main_function(Type::I32, int(1), 0))),
        form::LITERAL
    );
    // The sequence is met before the literal it holds, and the literal
    // before the `match` after it.
    assert_eq!(
        refusal(&program(
            parts(),
            main_function(Type::I32, literal_then_match, 0)
        )),
        form::SEQUENCE
    );
}

/// `match 0 { _ => 1 }`.
fn a_match() -> vibra_ir::Node {
    node(Expr::Match {
        subject: Box::new(int(0)),
        arms: vec![MatchArm {
            pattern: Pattern::Discard,
            body: int(1),
        }],
        value_type: Type::I32,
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
            signature(Vec::new(), Type::I32),
            a_match(),
            0,
        ));
        parts
    };
    let literal_entry = program(beside(), main_function(Type::I32, int(1), 0));
    assert_eq!(refusal(&literal_entry), form::LITERAL);

    let set = literal_entry.module_set().clone();
    let match_entry = CheckedProgram::for_entry(set, 0).unwrap();
    assert_eq!(refusal(&match_entry), form::MATCH);
}
