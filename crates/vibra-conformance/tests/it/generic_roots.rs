//! `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Generic activations":
//! roots written by hand in the execution IR whose functions take their type
//! arguments as leading descriptors, each stepped as a root and linked against
//! the `harness` archive, at both quotas.

use vibra_build::{
    ArchiveProfile, BuildOptions, LinkTools, archive, build_root_program, native_target,
};
use vibra_conformance::INTERPRET_BUDGET;
use vibra_conformance::differential::{Quota, native_root_frame};
use vibra_conformance::process::DEFAULT_DEADLINE;
use vibra_conformance::root::{leaves, stepper_frame};
use vibra_exec::{
    Block, BlockId, Callee, FuncId, Function, Inst, IntOp, ObjectKind, Program,
    ScalarClass, ScalarOp, Slot, Terminator, TypeForm, TypeNode, TypeRef, verified,
};
use vibra_host::root_data::{
    Frame, FrameDiagnostic, RootEnding, RootKind, RootRecord, decode_frame,
    encode_frame,
};
use vibra_interp::MemoryBudget;
use vibra_ir::Type;
use vibra_ir::arena::kind;
use vibra_ir::arena::tree::{Node, TypeRow};
use vibra_ir::external::IntegerType;
use vibra_nexus::UNBOUNDED;
use vibra_nexus::types::interned_bytes;
use vibra_nexus_eval::Evaluator;

use crate::support::scratch_directory;

/// `I32` (0), `I64` (1), `List(I32)` (2), the first type parameter (3), a
/// list of it (4), the second type parameter (5), the tuple of the first and
/// a list of it (6), and the tuple of both (7).
fn table() -> Vec<TypeNode> {
    let node = |form, head, components: &[u32]| TypeNode {
        form,
        head,
        components: components.iter().copied().map(TypeRef).collect(),
    };
    vec![
        node(TypeForm::I32, 0, &[]),
        node(TypeForm::I64, 0, &[]),
        node(TypeForm::List, 0, &[0]),
        node(TypeForm::Param, 0, &[]),
        node(TypeForm::List, 0, &[3]),
        node(TypeForm::Param, 1, &[]),
        node(TypeForm::Tuple, 2, &[3, 4]),
        node(TypeForm::Tuple, 2, &[3, 5]),
    ]
}

/// The number of nodes of [`table`]: the first index a context interns at.
const HELD: u32 = 8;

fn slots(list: &[u32]) -> Vec<Slot> {
    list.iter().copied().map(Slot).collect()
}

fn block(insts: Vec<Inst>, term: Terminator) -> Block {
    Block { insts, term }
}

fn descriptor(dst: u32, ty: u32) -> Inst {
    Inst::Type {
        dst: Slot(dst),
        ty: TypeRef(ty),
    }
}

fn instantiate(dst: u32, ty: u32, args: &[u32]) -> Inst {
    Inst::Instantiate {
        dst: Slot(dst),
        ty: TypeRef(ty),
        args: slots(args),
    }
}

fn scalar(dst: u32, class: ScalarClass, bits: u64) -> Inst {
    Inst::Scalar {
        dst: Slot(dst),
        class,
        bits,
    }
}

fn tuple(dst: u32, cells: &[u32]) -> Inst {
    Inst::Build {
        dst: Slot(dst),
        kind: ObjectKind::Tuple,
        variant: 0,
        cells: slots(cells),
    }
}

fn call(args: &[u32], dst: u32, resume: u32) -> Terminator {
    Terminator::Call {
        callee: Callee::Direct(FuncId(1)),
        args: slots(args),
        dst: Slot(dst),
        resume: BlockId(resume),
    }
}

fn tail(args: &[u32]) -> Terminator {
    Terminator::TailCall {
        callee: Callee::Direct(FuncId(1)),
        args: slots(args),
    }
}

fn returns(slot: u32) -> Terminator {
    Terminator::Return { value: Slot(slot) }
}

fn program(main: Function, generic: Function) -> Program {
    Program::new(vec![main, generic], FuncId(0)).with_types(table(), Vec::new())
}

/// `identity[T](x)` answers `{T x}`: the descriptor it was passed beside the
/// value. The root calls it at `I32` and at `I64`.
fn identity_program() -> Program {
    let identity = Function::new(
        "identity",
        2,
        false,
        3,
        vec![block(vec![tuple(2, &[0, 1])], returns(2))],
    );
    let main = Function::new(
        "main",
        0,
        false,
        5,
        vec![
            block(
                vec![descriptor(0, 0), scalar(1, ScalarClass::I32, 7)],
                call(&[0, 1], 2, 1),
            ),
            block(
                vec![descriptor(0, 1), scalar(1, ScalarClass::I64, 9)],
                call(&[0, 1], 3, 2),
            ),
            block(vec![tuple(4, &[2, 3])], returns(4)),
        ],
    );
    program(main, identity)
}

/// `nest[T](x)` answers `{List(T) List(List(T)) {T List(T)} x}`, each type as
/// its descriptor. The root calls it at `I32` twice and at `I64` once.
fn nest_program() -> Program {
    let nest = Function::new(
        "nest",
        2,
        false,
        6,
        vec![block(
            vec![
                instantiate(2, 4, &[0]),
                instantiate(3, 4, &[2]),
                instantiate(4, 6, &[0]),
                tuple(5, &[2, 3, 4, 1]),
                Inst::Drop { slot: Slot(0) },
            ],
            returns(5),
        )],
    );
    let main = Function::new(
        "main",
        0,
        false,
        6,
        vec![
            block(
                vec![descriptor(0, 0), scalar(1, ScalarClass::I32, 7)],
                call(&[0, 1], 2, 1),
            ),
            block(
                vec![descriptor(0, 0), scalar(1, ScalarClass::I32, 8)],
                call(&[0, 1], 3, 2),
            ),
            block(
                vec![descriptor(0, 1), scalar(1, ScalarClass::I64, 9)],
                call(&[0, 1], 4, 3),
            ),
            block(vec![tuple(5, &[2, 3, 4])], returns(5)),
        ],
    );
    program(main, nest)
}

/// `spin[T U](n)`: while `n` is not zero it builds `List(T)` and transfers to
/// `spin[U T](n - 1)`, and at zero it answers `{{T U} List(T)}` as
/// descriptors. The root transfers to it at `I32`, `I64` and `rounds`.
fn spin_program(rounds: u64) -> Program {
    let spin = Function::new(
        "spin",
        3,
        false,
        6,
        vec![
            block(
                Vec::new(),
                Terminator::Branch {
                    cond: Slot(2),
                    then_block: BlockId(1),
                    else_block: BlockId(2),
                },
            ),
            block(
                vec![
                    scalar(3, ScalarClass::I64, 1),
                    Inst::Op {
                        dst: Slot(4),
                        op: ScalarOp::Int(IntOp::Sub, IntegerType::I64),
                        args: slots(&[2, 3]),
                    },
                    instantiate(5, 4, &[0]),
                    Inst::Drop { slot: Slot(5) },
                    Inst::Drop { slot: Slot(2) },
                    Inst::Drop { slot: Slot(3) },
                ],
                tail(&[1, 0, 4]),
            ),
            block(
                vec![
                    instantiate(3, 7, &[0, 1]),
                    instantiate(4, 4, &[0]),
                    tuple(5, &[3, 4]),
                ],
                returns(5),
            ),
        ],
    );
    let main = Function::new(
        "main",
        0,
        false,
        3,
        vec![block(
            vec![
                descriptor(0, 0),
                descriptor(1, 1),
                scalar(2, ScalarClass::I64, rounds),
            ],
            tail(&[0, 1, 2]),
        )],
    );
    program(main, spin)
}

/// A root that answers the descriptor of `List(I64)`, which the context
/// interns: one node and nothing else beside the frame.
fn one_node_program() -> Program {
    let unused =
        Function::new("unused", 0, false, 1, vec![block(Vec::new(), returns(0))]);
    let main = Function::new(
        "main",
        0,
        false,
        2,
        vec![block(
            vec![descriptor(0, 1), instantiate(1, 4, &[0])],
            returns(1),
        )],
    );
    let mut program = program(main, unused);
    program.functions.pop();
    program
}

/// The frames of `program` as a root: on the stepper and, where this machine
/// links, in a process, at each quota and under `budget`, each named.
struct Runs {
    directory: std::path::PathBuf,
    native: Option<(LinkTools, std::path::PathBuf, String)>,
    built: usize,
}

impl Runs {
    fn new(name: &str) -> Self {
        let native = match native_target() {
            Ok(target) => Some((
                LinkTools::from_machine().expect("the linker of this machine"),
                archive(ArchiveProfile::Harness).expect("the harness archive"),
                target.triple().to_owned(),
            )),
            Err(reason) => {
                crate::differential::not_run(name, reason);
                None
            }
        };
        Self {
            directory: scratch_directory(name),
            native,
            built: 0,
        }
    }

    /// The executable of `program`, where this machine links.
    fn build(&mut self, name: &str, program: &Program) -> Option<std::path::PathBuf> {
        let (toolchain, archive, triple) = self.native.clone()?;
        self.built += 1;
        let options = BuildOptions {
            triple,
            toolchain,
            archive,
            profile: ArchiveProfile::Harness,
            work_dir: self.directory.join(format!("{}-work", self.built)),
            output: self.directory.join(format!("{}.exe", self.built)),
        };
        let record = RootRecord {
            root: RootKind::Expression,
            tests: Vec::new(),
        };
        let built = build_root_program(program, &record, name, &options)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        Some(built.executable)
    }

    fn frames(
        &mut self,
        name: &str,
        program: &Program,
        budget: MemoryBudget,
    ) -> Vec<(String, Frame)> {
        let code = Evaluator::from_verified(
            verified(program).unwrap_or_else(|error| panic!("{name}: {error:?}")),
        )
        .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let executable = self.build(name, program);
        let mut frames = Vec::new();
        for &quota in Quota::ALL {
            let checkpoints = match quota {
                Quota::Unbounded => UNBOUNDED,
                Quota::One => 1,
            };
            let root = code.root(checkpoints).expect("the entry takes nothing");
            let stepped = stepper_frame(&root, budget)
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            frames.push((format!("{name}: the stepper at {quota}"), stepped));
            if let Some(executable) = &executable {
                let (linked, process) =
                    native_root_frame(executable, quota, budget, DEFAULT_DEADLINE)
                        .unwrap_or_else(|error| panic!("{name} at {quota}: {error}"));
                assert_eq!(process.status, linked.ending.status(), "{name}");
                frames.push((format!("{name}: linked at {quota}"), linked));
            }
        }
        frames
    }
}

fn row(index: u32, form: TypeForm, head: u32, components: &[u32]) -> TypeRow {
    TypeRow {
        index,
        form: form.code(),
        head,
        components: components.to_vec(),
    }
}

fn leaf(index: u32) -> Node {
    Node::Type { index }
}

fn object(cells: std::ops::Range<usize>) -> Node {
    Node::Object {
        kind: kind::TUPLE,
        variant: 0,
        cells,
    }
}

fn list(element: Type) -> Type {
    Type::List(Box::new(element))
}

/// What every frame of a root that returned holds to: its payload and rows,
/// the leaves resolved over the table and the rows, the bytes it retains,
/// and the line a process writes of it read back.
fn assert_returned(
    frame: &Frame,
    what: &str,
    nodes: &[Node],
    rows: &[TypeRow],
    types: &[(u32, Type)],
    retained: u64,
) {
    assert_eq!(frame.ending, RootEnding::Returned, "{what}");
    let tree = frame.payload.as_ref().expect("a returned root has a tree");
    assert_eq!(tree.nodes(), nodes, "{what}");
    assert_eq!(frame.types, rows, "{what}");
    assert_eq!(
        leaves(tree, &table(), &[], &frame.types).as_deref(),
        Ok(types),
        "{what}"
    );
    assert_eq!(frame.counters.retained, retained, "{what}");
    assert_eq!(frame.counters.live, retained, "{what}");
    assert_eq!(
        decode_frame(encode_frame(frame).as_bytes()).as_ref(),
        Ok(frame),
        "{what}"
    );
}

/// Guide 24, the first acceptance line: a generic identity at two types
/// answers each value beside the descriptor of its type argument.
#[test]
fn a_generic_identity_is_passed_the_descriptor_of_each_type_argument() {
    let mut runs = Runs::new("generic-identity");
    let frames = runs.frames("identity", &identity_program(), INTERPRET_BUDGET);
    assert!(frames.len() >= 2);
    for (what, frame) in &frames {
        assert_returned(
            frame,
            what,
            // The walk lays out the cells of a later object first.
            &[
                object(1..3),
                object(5..7),
                object(3..5),
                leaf(1),
                Node::Scalar { class: 1, bits: 9 },
                leaf(0),
                Node::Scalar { class: 0, bits: 7 },
            ],
            &[],
            &[(1, Type::I64), (0, Type::I32)],
            0,
        );
    }
}

/// Guide 24, the first and second acceptance lines: a nested generic
/// container. `List` of the type argument at `I32` is the index the program
/// holds for `List(I32)`; a type the program does not hold has a new index,
/// the same the second time; and the frame carries every such node.
#[test]
fn an_instantiated_type_has_the_held_index_or_one_new_index() {
    let mut runs = Runs::new("generic-nest");
    let frames = runs.frames("nest", &nest_program(), INTERPRET_BUDGET);
    let i32_pair = Type::Tuple(vec![Type::I32, list(Type::I32)]);
    let i64_pair = Type::Tuple(vec![Type::I64, list(Type::I64)]);
    for (what, frame) in &frames {
        assert_returned(
            frame,
            what,
            // The walk lays out the cells of a later object first.
            &[
                object(1..4),
                object(12..16),
                object(8..12),
                object(4..8),
                leaf(HELD + 2),
                leaf(HELD + 3),
                leaf(HELD + 4),
                Node::Scalar { class: 1, bits: 9 },
                leaf(2),
                leaf(HELD),
                leaf(HELD + 1),
                Node::Scalar { class: 0, bits: 8 },
                leaf(2),
                leaf(HELD),
                leaf(HELD + 1),
                Node::Scalar { class: 0, bits: 7 },
            ],
            &[
                row(HELD, TypeForm::List, 0, &[2]),
                row(HELD + 1, TypeForm::Tuple, 2, &[0, 2]),
                row(HELD + 2, TypeForm::List, 0, &[1]),
                row(HELD + 3, TypeForm::List, 0, &[HELD + 2]),
                row(HELD + 4, TypeForm::Tuple, 2, &[1, HELD + 2]),
            ],
            &[
                (HELD + 2, list(Type::I64)),
                (HELD + 3, list(list(Type::I64))),
                (HELD + 4, i64_pair.clone()),
                (2, list(Type::I32)),
                (HELD, list(list(Type::I32))),
                (HELD + 1, i32_pair.clone()),
                (2, list(Type::I32)),
                (HELD, list(list(Type::I32))),
                (HELD + 1, i32_pair.clone()),
            ],
            3 * interned_bytes(1) + 2 * interned_bytes(2),
        );
    }
}

/// Guide 24, the third acceptance line: a tail loop that swaps its type
/// arguments at each transfer runs in one frame, whatever its length, and
/// leaves live exactly what the nodes it interned charge.
#[test]
fn a_tail_loop_that_changes_its_type_arguments_runs_in_a_constant_frame() {
    let mut runs = Runs::new("generic-spin");
    let mut peaks = Vec::new();
    for rounds in [2_u64, 10, 1000] {
        let name = format!("spin {rounds}");
        let frames = runs.frames(&name, &spin_program(rounds), INTERPRET_BUDGET);
        for (what, frame) in &frames {
            assert_returned(
                frame,
                what,
                &[object(1..3), leaf(HELD + 1), leaf(2)],
                // `List(I64)`, node 8, is interned and no leaf reaches it.
                &[row(HELD + 1, TypeForm::Tuple, 2, &[0, 1])],
                &[
                    (HELD + 1, Type::Tuple(vec![Type::I32, Type::I64])),
                    (2, list(Type::I32)),
                ],
                interned_bytes(1) + interned_bytes(2),
            );
            assert_eq!(frame.counters.peak_frames, 1, "{what}");
            assert_eq!(frame.counters.tail_transfers, rounds + 1, "{what}");
            peaks.push(frame.counters.peak_live);
        }
    }
    peaks.dedup();
    assert_eq!(
        peaks.len(),
        1,
        "the peak does not grow with the loop: {peaks:?}"
    );
}

/// Guide 24, the fourth acceptance line: a limit one byte short of a node
/// the context would intern is the host event, on every executor.
#[test]
fn a_limit_one_node_short_is_the_host_event() {
    let mut runs = Runs::new("generic-limit");
    let program = one_node_program();
    let whole = runs.frames("one node", &program, INTERPRET_BUDGET);
    let mut peaks = Vec::new();
    for (what, frame) in &whole {
        assert_returned(
            frame,
            what,
            &[leaf(HELD)],
            &[row(HELD, TypeForm::List, 0, &[1])],
            &[(HELD, list(Type::I64))],
            interned_bytes(1),
        );
        peaks.push(frame.counters.peak_live);
    }
    peaks.dedup();
    let [peak] = peaks[..] else {
        panic!("the executors disagree on the peak: {peaks:?}");
    };
    for (what, frame) in runs.frames("the peak", &program, MemoryBudget::new(peak)) {
        assert_eq!(frame.ending, RootEnding::Returned, "{what}");
    }
    for (what, frame) in runs.frames("one short", &program, MemoryBudget::new(peak - 1))
    {
        assert_eq!(frame.ending, RootEnding::MemoryExhausted, "{what}");
        assert_eq!(
            frame.diagnostics,
            [FrameDiagnostic::memory_exhausted()],
            "{what}"
        );
        assert_eq!((&frame.payload, frame.types.len()), (&None, 0), "{what}");
    }
}

/// A frame whose rows are not what a run over the table leaves fails the
/// harness: it is no observation, and it is not unavailable.
#[test]
fn rows_no_run_leaves_fail_the_harness() {
    let tree = vibra_ir::arena::tree::Tree::new(vec![leaf(HELD + 1)]).expect("a tree");
    let good = vec![
        row(HELD, TypeForm::List, 0, &[1]),
        row(HELD + 1, TypeForm::List, 0, &[HELD]),
    ];
    assert_eq!(
        leaves(&tree, &table(), &[], &good),
        Ok(vec![(HELD + 1, list(list(Type::I64)))])
    );
    let altered = |change: &dyn Fn(&mut Vec<TypeRow>)| {
        let mut rows = good.clone();
        change(&mut rows);
        rows
    };
    let cases: Vec<(&str, Vec<TypeRow>)> = vec![
        ("no row for the leaf", Vec::new()),
        (
            "no row for a component",
            altered(&|rows| drop(rows.remove(0))),
        ),
        (
            "an index of the program",
            altered(&|rows| rows[0].index = 2),
        ),
        ("out of order", altered(&|rows| rows.swap(0, 1))),
        ("twice", altered(&|rows| rows.insert(1, rows[0].clone()))),
        ("no form", altered(&|rows| rows[0].form = 99)),
        (
            "a node the program holds",
            altered(&|rows| rows[0].components = vec![0]),
        ),
        (
            "a node an earlier row holds",
            altered(&|rows| rows[1].components = vec![1]),
        ),
        (
            "an open node",
            altered(&|rows| rows[1].components = vec![4]),
        ),
        (
            "a component count its form does not have",
            altered(&|rows| rows[1].components = vec![HELD, 0]),
        ),
        (
            "a row no leaf reaches",
            altered(&|rows| rows.push(row(HELD + 2, TypeForm::List, 0, &[HELD + 1]))),
        ),
    ];
    for (what, rows) in cases {
        let error = leaves(&tree, &table(), &[], &rows).expect_err(what);
        assert!(
            matches!(error, vibra_conformance::root::RootError::Frame(_)),
            "{what}: {error:?}"
        );
        assert!(!error.is_unavailable(), "{what}");
    }
}
