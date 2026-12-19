//! The type table of a program as the runtime holds it: the stepper installs
//! it before the first step, and the verifier and the runtime hold a table
//! to the same canonical rules.

use vibra_exec::{InstKind, Program, TypeForm, TypeNode, TypeRef, verify};
use vibra_nexus::types::form;
use vibra_nexus::{Context, TypeRule, TypeTable};
use vibra_nexus_eval::{Evaluator, type_table};

use super::scalar;
use super::stepper::{LIMIT, Refusing, block, function, ret};

/// A program that verifies but for its table, which has no head row.
fn with_table(nodes: Vec<TypeNode>) -> Program {
    Program::new(
        vec![function(
            "main",
            0,
            false,
            1,
            vec![block(vec![scalar(0, 0)], ret(0))],
        )],
        vibra_exec::FuncId(0),
    )
    .with_types(nodes, Vec::new())
}

/// The codes of the forms are one list: the runtime's are the execution
/// IR's, and the limits of the two agree.
#[test]
fn the_form_codes_and_the_limits_are_the_execution_irs() {
    let codes = [
        (TypeForm::I8, form::I8),
        (TypeForm::I16, form::I16),
        (TypeForm::I32, form::I32),
        (TypeForm::I64, form::I64),
        (TypeForm::U8, form::U8),
        (TypeForm::U16, form::U16),
        (TypeForm::U32, form::U32),
        (TypeForm::U64, form::U64),
        (TypeForm::F32, form::F32),
        (TypeForm::F64, form::F64),
        (TypeForm::Char, form::CHAR),
        (TypeForm::Atom, form::ATOM),
        (TypeForm::Void, form::VOID),
        (TypeForm::Never, form::NEVER),
        (TypeForm::Any, form::ANY),
        (TypeForm::AtomSingleton, form::ATOM_SINGLETON),
        (TypeForm::List, form::LIST),
        (TypeForm::Tuple, form::TUPLE),
        (TypeForm::Record, form::RECORD),
        (TypeForm::Fn, form::FN),
        (TypeForm::Proc, form::PROC),
        (TypeForm::Intent, form::INTENT),
        (TypeForm::Declared, form::DECLARED),
        (TypeForm::Interface, form::INTERFACE),
        (TypeForm::Param, form::PARAM),
    ];
    assert_eq!(codes.map(|(exec, _)| exec), TypeForm::ALL);
    for (position, (exec, runtime)) in codes.into_iter().enumerate() {
        assert_eq!(exec.code(), runtime, "{exec:?}");
        assert_eq!(usize::try_from(runtime).unwrap(), position, "{exec:?}");
    }
    assert_eq!(u32::try_from(codes.len()).unwrap(), form::COUNT);
    assert_eq!(
        vibra_exec::MAX_TYPE_DEPTH,
        vibra_nexus::types::MAX_TYPE_DEPTH
    );
    assert_eq!(vibra_exec::MAX_TYPE_PARAMS, vibra_nexus::MAX_FRAME_SLOTS);
}

/// The context of a run of the stepper holds the program's table before the
/// first step, node for node, and that of a program without a type holds
/// none.
#[test]
fn the_stepper_installs_the_table_before_the_first_step() {
    let program = InstKind::Types.example();
    let evaluator = Evaluator::new(&program).unwrap();
    let table = type_table(&program).unwrap();
    assert_eq!(evaluator.types(), &table);
    assert_eq!(table.len(), 2);
    assert_eq!(
        table
            .nodes()
            .iter()
            .map(|node| node.form)
            .collect::<Vec<_>>(),
        [form::I32, form::LIST]
    );
    assert_eq!(table.components(1), [0]);

    let mut host = Refusing::default();
    let mut ctx = Context::new(LIMIT, 0, &mut host);
    assert!(ctx.types().is_empty());
    evaluator.start(&mut ctx).unwrap();
    // `start` pushes the entry's frame and runs no step.
    assert_eq!(ctx.depth(), 1);
    assert_eq!(ctx.types(), &table);

    let run = evaluator.entry(&[], vibra_nexus::UNBOUNDED, LIMIT);
    assert_eq!(run.types, &table);
    let root = evaluator.root(vibra_nexus::UNBOUNDED).unwrap();
    assert_eq!(root.types, &table);

    let none = InstKind::Scalar.example();
    let evaluator = Evaluator::new(&none).unwrap();
    assert_eq!(evaluator.types(), TypeTable::empty());
}

/// A generator of reproducible numbers (xorshift64*).
struct Random(u64);

impl Random {
    fn below(&mut self, bound: u32) -> u32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let number = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33;
        u32::try_from(number % u64::from(bound)).unwrap()
    }
}

/// The forms whose head is no head row: what the runtime knows of them is
/// all the verifier knows.
const HEADLESS: [TypeForm; 5] = [
    TypeForm::I32,
    TypeForm::U8,
    TypeForm::List,
    TypeForm::Tuple,
    TypeForm::Param,
];

/// The verifier's rule VT1 and the runtime's canonical rules are one set of
/// rules: a random table of forms without a head row is refused by both or
/// by neither, and a table the verifier takes is the table the runtime
/// holds.
#[test]
fn the_verifier_and_the_runtime_refuse_the_same_tables() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let (mut taken, mut refused) = (0_u32, std::collections::BTreeSet::new());
    for trial in 0..20_000 {
        let length = 1 + random.below(5);
        let nodes = (0..length)
            .map(|index| {
                let form = HEADLESS[random.below(5) as usize];
                let count = match form {
                    TypeForm::List => 1,
                    TypeForm::Tuple => random.below(3),
                    _ => 0,
                };
                let count = if random.below(12) == 0 {
                    count + 1
                } else {
                    count
                };
                let head = match form {
                    TypeForm::Tuple => count,
                    TypeForm::Param => random.below(3),
                    _ => 0,
                };
                let head = match random.below(16) {
                    0 => head + 1,
                    1 if form == TypeForm::Param => 65_536,
                    _ => head,
                };
                let components = (0..count)
                    .map(|_| {
                        let bound = if random.below(12) == 0 {
                            length + 1
                        } else {
                            index
                        };
                        TypeRef(random.below(bound.max(1)))
                    })
                    .collect();
                TypeNode {
                    form,
                    head,
                    components,
                }
            })
            .collect::<Vec<_>>();
        let program = with_table(nodes);
        let verified = verify(&program);
        let held = type_table(&program);
        assert_eq!(
            verified.is_ok(),
            held.is_ok(),
            "trial {trial}: {verified:?} and {held:?}\n{program}"
        );
        match held {
            Ok(table) => {
                taken += 1;
                assert_eq!(Evaluator::new(&program).unwrap().types(), &table);
            }
            Err(fault) => {
                refused.insert(fault.rule);
            }
        }
    }
    assert!((1_000..19_000).contains(&taken), "{taken} were taken");
    // A table written as nodes with their own lists always tiles, and has
    // forms of the list alone.
    assert_eq!(
        refused.into_iter().collect::<Vec<_>>(),
        [
            TypeRule::Order,
            TypeRule::Count,
            TypeRule::Head,
            TypeRule::Distinct
        ]
    );
}
