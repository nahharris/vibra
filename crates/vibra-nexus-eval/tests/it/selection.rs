//! The selection of an implementation: the stepper matches the descriptors of
//! a call against the keys of the implementation table, calls the member of
//! the one row that matches, and instantiates its choices over the binders the
//! match fixed. No row, or two, traps as a defect of the program.

use vibra_exec::{
    Callee, FUNCTION_CAPTURES, FuncId, Function, Implementation, Inst, Part, Program,
    ScalarClass, Slot, Terminator, TypeForm, TypeNode, TypeRef,
};
use vibra_nexus::{Outcome, UNBOUNDED};
use vibra_nexus_eval::Evaluator;

use super::execute;
use super::stepper::{LIMIT, block, function, ret};

/// `U8` (0), `U16` (1), `I32` (2), the first binder (3), a list of it (4),
/// `List(U8)` (5).
fn nodes() -> Vec<TypeNode> {
    let node = |form, head, components: &[u32]| TypeNode {
        form,
        head,
        components: components.iter().copied().map(TypeRef).collect(),
    };
    vec![
        node(TypeForm::U8, 0, &[]),
        node(TypeForm::U16, 0, &[]),
        node(TypeForm::I32, 0, &[]),
        node(TypeForm::Param, 0, &[]),
        node(TypeForm::List, 0, &[3]),
        node(TypeForm::List, 0, &[0]),
    ]
}

/// A member entry with no operand that answers `bits`.
fn answer(bits: u64) -> Function {
    function(
        "member",
        0,
        true,
        2,
        vec![block(
            vec![Inst::Scalar {
                dst: Slot(1),
                class: ScalarClass::I64,
                bits,
            }],
            ret(1),
        )],
    )
}

/// A member entry with no operand that answers the descriptor of its first
/// binder, read from its environment.
fn first_binder() -> Function {
    function(
        "binder",
        0,
        true,
        2,
        vec![block(
            vec![Inst::Cell {
                dst: Slot(1),
                object: Slot(0),
                index: FUNCTION_CAPTURES,
            }],
            ret(1),
        )],
    )
}

/// `Read(U8)` and `Read(U16)` of `I32`, whose choices are `U8` and `U16`,
/// and `Read(T)` of `List(T)`, whose choice is `List(T)`.
fn rows() -> Vec<Implementation> {
    let row = |binders, receiver, argument, choice, entry| Implementation {
        interface: 0,
        binders,
        receiver: TypeRef(receiver),
        arguments: vec![TypeRef(argument)],
        choices: vec![TypeRef(choice)],
        members: vec![(0, FuncId(entry))],
    };
    vec![row(0, 2, 0, 0, 1), row(0, 2, 1, 1, 2), row(1, 4, 3, 4, 3)]
}

/// `main` selects `part` of interface 0 with the descriptors of `receiver`
/// and `argument`: it calls a member, and answers a choice.
fn selecting(receiver: u32, argument: u32, part: Part) -> Program {
    let insts = vec![
        Inst::Type {
            dst: Slot(0),
            ty: TypeRef(receiver),
        },
        Inst::Type {
            dst: Slot(1),
            ty: TypeRef(argument),
        },
        Inst::Select {
            dst: Slot(2),
            interface: 0,
            part,
            receiver: Slot(0),
            arguments: vec![Slot(1)],
        },
        Inst::Drop { slot: Slot(0) },
        Inst::Drop { slot: Slot(1) },
    ];
    let term = match part {
        Part::Member(_) => Terminator::TailCall {
            callee: Callee::Indirect(Slot(2), vibra_exec::OriginId::NONE),
            args: Vec::new(),
        },
        Part::Choice(_) => ret(2),
    };
    Program::new(
        vec![
            function("main", 0, false, 3, vec![block(insts, term)]),
            answer(8),
            answer(16),
            first_binder(),
        ],
        FuncId(0),
    )
    .with_types(nodes(), Vec::new())
    .with_implementations(rows())
}

fn completed(program: &Program) -> vibra_nexus::Cell {
    let ran = execute(program, LIMIT, UNBOUNDED);
    assert_eq!(ran.outcome, Outcome::Completed, "{program}");
    ran.result
}

#[test]
fn the_stepper_installs_the_implementation_table() {
    let program = selecting(2, 0, Part::Member(0));
    let evaluator = Evaluator::new(&program).unwrap();
    let rows = evaluator.implementations().rows();
    assert_eq!(rows.len(), 3);
    // Each entry carries the frame and the operand count of its function.
    assert_eq!(
        rows[2].members,
        [vibra_nexus::select::Member {
            member: 0,
            function: 3,
            slots: 2,
            params: 0,
        }]
    );
}

#[test]
fn two_keys_sharing_a_receiver_select_two_members_and_two_choices() {
    assert_eq!(completed(&selecting(2, 0, Part::Member(0))).bits, 8);
    assert_eq!(completed(&selecting(2, 1, Part::Member(0))).bits, 16);
    assert_eq!(
        completed(&selecting(2, 0, Part::Choice(0))).as_type(),
        Some(0)
    );
    assert_eq!(
        completed(&selecting(2, 1, Part::Choice(0))).as_type(),
        Some(1)
    );
}

#[test]
fn a_binder_the_key_fixes_is_captured_and_instantiates_the_choice() {
    // `Read(U8)` of `List(U8)`: the member reads `U8` from its environment,
    // and the choice `List(T)` is `List(U8)`, the node the program holds.
    assert_eq!(
        completed(&selecting(5, 0, Part::Member(0))).as_type(),
        Some(0)
    );
    assert_eq!(
        completed(&selecting(5, 0, Part::Choice(0))).as_type(),
        Some(5)
    );
}

#[test]
fn missing_and_ambiguous_evidence_trap_as_a_defect() {
    // No row reads `I32` from `I32`, and `List(U8)` is read only as `U8`.
    for program in [
        selecting(2, 2, Part::Member(0)),
        selecting(5, 1, Part::Choice(0)),
    ] {
        let ran = execute(&program, LIMIT, UNBOUNDED);
        assert!(
            matches!(
                ran.outcome,
                Outcome::Trapped(trap) if trap.trap == vibra_ir::Trap::InvalidCheckedProgram
            ),
            "{program}"
        );
    }
    // A second row for `Read(U8)` of `I32`.
    let mut twice = selecting(2, 0, Part::Member(0));
    let first = twice.implementations[0].clone();
    twice.implementations.push(first);
    let ran = execute(&twice, LIMIT, UNBOUNDED);
    assert!(matches!(
        ran.outcome,
        Outcome::Trapped(trap) if trap.trap == vibra_ir::Trap::InvalidCheckedProgram
    ));
}

/// `main` selects member 0 of interface 0 with the descriptors of `receiver`
/// and `argument`, builds a plan over the selected value, as a plan through
/// an interface value is built, and awaits it.
fn planning(receiver: u32, argument: u32) -> Program {
    let insts = vec![
        Inst::Type {
            dst: Slot(0),
            ty: TypeRef(receiver),
        },
        Inst::Type {
            dst: Slot(1),
            ty: TypeRef(argument),
        },
        Inst::Select {
            dst: Slot(2),
            interface: 0,
            part: Part::Member(0),
            receiver: Slot(0),
            arguments: vec![Slot(1)],
        },
        Inst::Drop { slot: Slot(0) },
        Inst::Drop { slot: Slot(1) },
        Inst::Plan {
            dst: Slot(0),
            function: FuncId(4),
            captures: vec![Slot(2)],
        },
    ];
    let await_plan = Terminator::Call {
        callee: Callee::Plan {
            plan: Slot(0),
            origin: vibra_exec::OriginId(1),
        },
        args: Vec::new(),
        dst: Slot(1),
        resume: vibra_exec::BlockId(1),
    };
    // The plan's body passes nothing more to the selected value.
    let apply = function(
        "apply",
        1,
        false,
        1,
        vec![block(
            Vec::new(),
            Terminator::TailCall {
                callee: Callee::Indirect(Slot(0), vibra_exec::OriginId::NONE),
                args: Vec::new(),
            },
        )],
    );
    Program::new(
        vec![
            function(
                "main",
                0,
                false,
                3,
                vec![
                    block(insts, await_plan),
                    block(vec![Inst::Drop { slot: Slot(0) }], ret(1)),
                ],
            ),
            answer(8),
            answer(16),
            first_binder(),
            apply,
        ],
        FuncId(0),
    )
    .with_types(nodes(), Vec::new())
    .with_implementations(rows())
    .with_origins(vec![super::origin(10)])
}

/// A plan through an interface value selects where it is built. Evidence
/// that matches no row traps there, before any await, so no frame of a
/// member, or of the plan's body, is entered; evidence that matches enters
/// the plan's body and then the member in its place.
#[test]
fn a_plan_over_a_mismatched_row_traps_before_any_invocation() {
    for quota in [UNBOUNDED, 1] {
        let ran = execute(&planning(2, 0), LIMIT, quota);
        assert_eq!(ran.outcome, Outcome::Completed);
        assert_eq!(ran.result.bits, 8);
        assert_eq!(ran.stats.tail_transfers, 1);
        assert_eq!(ran.stats.max_depth, 2);
        let ran = execute(&planning(2, 2), LIMIT, quota);
        assert!(matches!(ran.outcome, Outcome::Trapped(trap)
            if trap.trap == vibra_ir::Trap::InvalidCheckedProgram));
        assert_eq!(ran.stats.tail_transfers, 0);
        assert_eq!(ran.stats.max_depth, 1);
    }
}

/// Only I32 from U8 exists. A different source or destination must fail
/// before the transfer to the entry, even after a successful selection.
#[test]
fn destination_dispatch_rejects_either_wrong_descriptor_before_transfer() {
    for quota in [UNBOUNDED, 1] {
        for (destination, source) in [(2, 0), (2, 1), (1, 0), (2, 0)] {
            let mut program = selecting(destination, source, Part::Member(0));
            program.implementations.truncate(1);
            let ran = execute(&program, LIMIT, quota);
            if (destination, source) == (2, 0) {
                assert_eq!(ran.outcome, Outcome::Completed);
                assert_eq!(ran.stats.tail_transfers, 1);
                assert_eq!(ran.result.bits, 8);
            } else {
                assert!(matches!(ran.outcome, Outcome::Trapped(trap)
                    if trap.trap == vibra_ir::Trap::InvalidCheckedProgram));
                assert_eq!(ran.stats.tail_transfers, 0);
            }
        }
    }
}
