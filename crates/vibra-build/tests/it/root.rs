//! The object and the executable of a harness root: a checked program whose
//! entry takes nothing, emitted with a root record where the object of a
//! target holds its launch record. The `system` archive refuses it at that
//! record, and the `harness` archive runs it and writes its frame.

use vibra_build::{
    ArchiveProfile, BuildError, Target, build_object, build_root, build_root_object,
    build_root_program,
};
use vibra_codegen::{Inputs, emit};
use vibra_exec::{
    Block, FuncId, Function, Inst, Program, ScalarClass, Slot, Terminator, verified,
};
use vibra_host::exit::{RuntimeEnding, StatusTarget};
use vibra_host::launch::LaunchInputs;
use vibra_host::launch_data::{LaunchRecord, encode, encode_origins, origins_digest};
use vibra_host::root_data::{
    Frame, RootEnding, RootKind, RootRecord, TestEnding, decode_frame, decode_record,
    encode_record, is_root_record,
};
use vibra_ir::arena::tree::Node;
use vibra_lower::{lower, lower_with_leaves};
use vibra_nexus_bridge::{ARCHIVE_BASELINE, ARCHIVE_TRIPLE, Fact};
use vibra_workspace::identity::build::required_symbols;
use vibra_workspace::run::PreparedTarget;

use crate::discovery::Tree;
use crate::image::descriptor;
use crate::linked::{native, run};
use crate::targets::{SLICE_CASES, directories, leaves, project, slice_case, target};

const WINDOWS: &str = Target::WINDOWS_X64.triple();
const EXPRESSION: RootKind = RootKind::Expression;

/// A target whose entry takes no leaf, and so a program that is a root: it
/// ends as `body` does.
fn rooted(body: &str) -> PreparedTarget {
    target(
        &project("", "[=]"),
        &format!(
            "use @std.process.ExitCode enduse
            proc main returns code: ExitCode do {body} endproc"
        ),
    )
}

/// The first work item of the step: the object of a root holds the record of
/// its root, no host symbol and no parameter row, and the origin table of its
/// own lowering.
#[test]
fn the_object_of_a_root_holds_its_record_where_a_target_holds_a_launch_record() {
    let prepared = rooted("return ExitCode(7u8)");
    let object = build_root_object(&prepared.program, EXPRESSION, WINDOWS).unwrap();
    let again = build_root_object(&prepared.program, EXPRESSION, WINDOWS).unwrap();
    assert!(
        object.as_bytes() == again.as_bytes(),
        "a function of its input"
    );

    let mut found = descriptor(object.as_bytes());
    assert!(is_root_record(&found.launch_record));
    assert_eq!(
        decode_record(&found.launch_record),
        Ok(RootRecord {
            root: EXPRESSION,
            tests: Vec::new(),
        })
    );
    assert_eq!(
        found.launch_record,
        encode_record(&RootRecord {
            root: EXPRESSION,
            tests: Vec::new(),
        })
        .into_bytes()
    );
    assert!(found.symbols.is_empty() && found.params.is_empty());
    let origins = lower(&prepared.program).unwrap().origins;
    assert_eq!(found.origins, encode_origins(&origins).into_bytes());

    // The object of the same program as a target differs in that record, and
    // the runtime admits it where it refuses the root's.
    let as_target = build_object(&prepared, WINDOWS).unwrap();
    assert!(as_target.as_bytes() != object.as_bytes());
    let mut admitted = descriptor(as_target.as_bytes());
    for descriptor in [&mut found, &mut admitted] {
        descriptor.triple = ARCHIVE_TRIPLE.into();
        descriptor.baseline = ARCHIVE_BASELINE.into();
    }
    assert!(admitted.admit().is_ok());
    let refusal = found.admit().expect_err("a root is no program to launch");
    assert_eq!(refusal.fact(), Fact::LaunchRecord, "{refusal}");
}

/// A root has no host, and its entry takes nothing.
#[test]
fn a_program_that_is_no_root_has_no_root_object() {
    for name in SLICE_CASES {
        // Each program of the slice takes a leaf.
        let error = build_root_object(&slice_case(name).program, EXPRESSION, WINDOWS)
            .expect_err(name);
        assert!(matches!(error, BuildError::Lower(_)), "{name}: {error}");
    }
    let error = build_root_object(
        &rooted("return ExitCode(0u8)").program,
        EXPRESSION,
        "no-such-triple",
    )
    .expect_err("no generator for the triple");
    assert!(matches!(error, BuildError::Unsupported { .. }), "{error}");

    // A build for a triple this host links nothing for writes nothing.
    let tree = Tree::new("root-unsupported");
    let mut options =
        crate::unsupported::options(crate::unsupported::foreign().triple());
    options.work_dir = tree.path("work");
    options.output = tree.path("root.exe");
    let prepared = rooted("return ExitCode(0u8)");
    let error = build_root(&prepared.program, EXPRESSION, "root", &options)
        .expect_err("this host links nothing for the triple");
    assert!(matches!(error, BuildError::Unsupported { .. }), "{error}");
    assert!(!options.work_dir.exists() && !options.output.exists());
}

/// The object of a target is the one the pipeline made before there was a root:
/// the launch record of the target in the record field, and every other input
/// as it was. The copy below is that pipeline, written out.
#[test]
fn the_object_of_every_slice_case_is_unchanged() {
    for name in SLICE_CASES {
        let prepared = slice_case(name);
        let program = lower_with_leaves(&prepared.program, &leaves(&prepared)).unwrap();
        let inputs = LaunchInputs {
            plan: prepared.plan(),
            shape: &prepared.shape,
            ceiling: &prepared.ceiling(),
            header: prepared.header.clone(),
        };
        let record =
            LaunchRecord::from_inputs(&inputs, prepared.target_origin.clone()).unwrap();
        let origins = encode_origins(&program.origins).into_bytes();
        let inputs = Inputs {
            registry_minor: 0,
            symbols: required_symbols(&prepared.program, prepared.plan()),
            launch_record: encode(&record).into_bytes(),
            origins_digest: origins_digest(&origins),
            origins,
        };
        let copy =
            emit(verified(&program).unwrap(), &Target::WINDOWS_X64, &inputs).unwrap();
        let object = build_object(&prepared, WINDOWS).unwrap();
        assert!(object.as_bytes() == copy.as_bytes(), "{name}");
        let found = descriptor(object.as_bytes());
        assert!(!is_root_record(&found.launch_record), "{name}");
        assert_eq!(found.head.abi, vibra_nexus_bridge::ABI_VERSION, "{name}");
    }
    // A leaf of a directory is no part of a root either.
    let _ = directories(&[], "");
}

/// The one frame of a standard output.
fn frame(stdout: &str) -> Frame {
    let line = stdout.strip_suffix('\n').expect("an ended line");
    assert!(!line.contains('\n'), "{stdout}");
    decode_frame(line.as_bytes()).unwrap()
}

/// 06 Native execution, and the M1 README: the `system` archive refuses the
/// object of a root at the launch record fact, before startup, with the code
/// it already has; the `harness` archive runs it and writes one frame.
#[test]
fn a_linked_root_is_refused_by_the_system_archive_and_run_by_the_harness() {
    let tree = Tree::new("root");
    let returns = rooted("return ExitCode(7u8)");

    let Some((_, options)) = native(&tree.path("system"), ArchiveProfile::System)
    else {
        return;
    };
    let built = build_root(&returns.program, EXPRESSION, "root", &options).unwrap();
    for (arguments, input) in
        [(&[][..], &b""[..]), (&["one"], b"{format = @hostWorld.v2}")]
    {
        let ran = run(&built.executable, arguments, input);
        assert_eq!(
            ran.status,
            Some(RuntimeEnding::RefusedAdmission.status()),
            "{:?}",
            ran.stderr
        );
        assert_eq!(ran.stdout, "");
        let [line] = ran.stderr.as_slice() else {
            panic!("{:?}", ran.stderr);
        };
        assert!(
            line.starts_with("@tool.incompatibleArtifact launch record: "),
            "{line}"
        );
    }

    let (_, options) = native(&tree.path("harness"), ArchiveProfile::Harness).unwrap();
    let built = build_root(&returns.program, EXPRESSION, "root", &options).unwrap();
    let frames = ["one", "unbounded"].map(|quota| {
        let ran = run(&built.executable, &[quota], b"");
        assert_eq!(ran.status, Some(0), "{:?}", ran.stderr);
        assert_eq!(ran.stderr, Vec::<String>::new());
        let frame = frame(&ran.stdout);
        assert_eq!(frame.root, EXPRESSION);
        assert_eq!(frame.ending, RootEnding::Returned);
        assert_eq!(frame.counters.live, frame.counters.retained);
        let payload = frame.payload.expect("the tree of the result");
        let [Node::Object { cells, .. }, Node::Scalar { bits: 7, .. }] =
            payload.nodes()
        else {
            panic!("{payload:?}");
        };
        assert_eq!(cells.clone(), 1..2);
        payload
    });
    assert_eq!(frames[0], frames[1]);

    // No argument and no input names a root, and the root reads neither.
    for (arguments, input) in [
        (&["one", "65536", "expression"][..], &b""[..]),
        (&["expression"], b""),
        (&["one"], b"{format = @rootRecord.v1 root = @expression}"),
        (&["one"], b"{format = @hostWorld.v2}"),
    ] {
        let ran = run(&built.executable, arguments, input);
        assert_eq!(
            ran.status,
            Some(StatusTarget::HOST.harness_failure()),
            "{arguments:?}: {:?}",
            ran.stderr
        );
        assert_eq!(ran.stdout, "", "{arguments:?}");
    }

    // A failure without a value is a complete frame: the limit is the second
    // argument, and one byte holds no result.
    for quota in ["one", "unbounded"] {
        let ran = run(&built.executable, &[quota, "1"], b"");
        assert_eq!(
            ran.status,
            Some(RuntimeEnding::MemoryExhausted.status()),
            "{:?}",
            ran.stderr
        );
        let frame = frame(&ran.stdout);
        assert_eq!(frame.ending, RootEnding::MemoryExhausted);
        assert_eq!(frame.payload, None);
        let [diagnostic] = frame.diagnostics.as_slice() else {
            panic!("{:?}", frame.diagnostics);
        };
        assert_eq!(diagnostic.origin, None);
        assert_eq!(ran.stderr.len(), 1, "{:?}", ran.stderr);
        assert!(
            ran.stderr[0].starts_with(diagnostic.code.as_atom()),
            "{:?}",
            ran.stderr
        );
    }
}

/// A table of two tests written in the execution IR: each returns a scalar,
/// and neither takes anything.
fn two_tests() -> Program {
    let test = |name: &str, bits| {
        let block = Block {
            insts: vec![Inst::Scalar {
                dst: Slot(0),
                class: ScalarClass::I32,
                bits,
            }],
            term: Terminator::Return { value: Slot(0) },
        };
        Function::new(name, 0, false, 1, vec![block])
    };
    Program::new(vec![test("first", 1), test("second", 2)], FuncId(0))
}

/// The M1 README, "Harness roots and private observation": the `system`
/// archive refuses an object that holds a table of tests at the launch record
/// fact, as it refuses an expression root; the `harness` archive runs every
/// test of the table, in the table's order, and no argument or input selects
/// one.
#[test]
fn a_test_table_is_refused_by_the_system_archive_and_run_by_the_harness() {
    let tree = Tree::new("test-root");
    let program = two_tests();
    let record = RootRecord {
        root: RootKind::Test,
        tests: vec![1, 0],
    };

    let Some((_, options)) = native(&tree.path("system"), ArchiveProfile::System)
    else {
        return;
    };
    let built = build_root_program(&program, &record, "tests", &options).unwrap();
    let ran = run(&built.executable, &["one"], b"");
    assert_eq!(
        ran.status,
        Some(RuntimeEnding::RefusedAdmission.status()),
        "{:?}",
        ran.stderr
    );
    assert_eq!(ran.stdout, "");
    let [line] = ran.stderr.as_slice() else {
        panic!("{:?}", ran.stderr);
    };
    assert!(
        line.starts_with("@tool.incompatibleArtifact launch record: "),
        "{line}"
    );

    let (_, options) = native(&tree.path("harness"), ArchiveProfile::Harness).unwrap();
    let built = build_root_program(&program, &record, "tests", &options).unwrap();
    for quota in ["one", "unbounded"] {
        let ran = run(&built.executable, &[quota], b"");
        assert_eq!(ran.status, Some(0), "{:?}", ran.stderr);
        assert_eq!(ran.stderr, Vec::<String>::new());
        let frame = frame(&ran.stdout);
        assert_eq!(frame.root, RootKind::Test);
        assert_eq!(frame.ending, RootEnding::Returned);
        assert_eq!(frame.payload, None);
        let table = frame.tests.expect("the reports of the table");
        assert_eq!(table.table, [1, 0]);
        assert_eq!(table.reports.len(), 2);
        for report in &table.reports {
            assert_eq!(report.ending, TestEnding::Passed);
            assert_eq!(report.failure, None);
            assert_eq!(report.counters.live, report.counters.retained);
        }
    }

    // No argument and no input selects a test, or names a table.
    for (arguments, input) in [
        (&["one", "65536", "0"][..], &b""[..]),
        (&["0"], b""),
        (
            &["one"],
            b"{format = @rootRecord.v1 root = @test tests = [0u32]}",
        ),
    ] {
        let ran = run(&built.executable, arguments, input);
        assert_eq!(
            ran.status,
            Some(StatusTarget::HOST.harness_failure()),
            "{arguments:?}: {:?}",
            ran.stderr
        );
        assert_eq!(ran.stdout, "", "{arguments:?}");
    }

    // A table that names a function the program does not have, an empty
    // table and one that repeats a test make no object.
    for (tests, what) in [
        (vec![2], "a root is no function of the program"),
        (vec![], "the record names no table of tests"),
        (vec![0, 0], "the record names no table of tests"),
    ] {
        let record = RootRecord {
            root: RootKind::Test,
            tests,
        };
        let error =
            build_root_program(&program, &record, "tests", &options).expect_err(what);
        assert!(
            matches!(error, BuildError::Root(found) if found == what),
            "{error}"
        );
    }
}
