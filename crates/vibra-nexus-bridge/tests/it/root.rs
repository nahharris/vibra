//! The object of a harness root: one whose record field holds a root record
//! where the object of a binary holds its launch record. The `system` profile
//! refuses it at the fact of the launch record, before any step, and the
//! `harness` profile runs it and writes one frame.

use vibra_host::exit::RuntimeEnding;
use vibra_host::root_data::{RootKind, RootRecord, encode_record};
use vibra_nexus_bridge::{Exit, Fact, Refusal, exit_status};

use crate::fixture::{self, Fixture, steps};
use crate::launch::{Profile, Script, launched};

/// `fixture` as the object of an expression root.
fn rooted(mut fixture: Fixture) -> Fixture {
    fixture.launch_record = encode_record(&RootRecord {
        root: RootKind::Expression,
        tests: Vec::new(),
    })
    .into_bytes();
    fixture
}

/// `fixture` as the object of a table of tests: the functions `tests`.
fn tested(mut fixture: Fixture, tests: Vec<u32>) -> Fixture {
    fixture.launch_record = encode_record(&RootRecord {
        root: RootKind::Test,
        tests,
    })
    .into_bytes();
    fixture
}

/// 06 Native execution, and the M1 README: "The system archive therefore
/// refuses it at the launch record fact, before startup, with code it already
/// has."
#[test]
fn the_system_profile_refuses_the_object_of_a_root_at_its_launch_record() {
    for fixture in [
        rooted(fixture::entry_code(7)),
        rooted(fixture::entry_enum(1)),
        tested(fixture::entry_code(7), vec![0]),
        rooted(fixture::entry_trap(vibra_ir::Trap::InvalidHostValue)),
    ] {
        let before = steps();
        let seen = launched(Profile::System, &fixture, Script::Faithful);
        let Exit::Refused(refusal) = &seen.exit else {
            panic!("{:?}", seen.exit);
        };
        assert_eq!((seen.log.built, seen.log.calls), (0, 0));
        assert!(seen.counters.is_none());
        assert_eq!(refusal.fact(), Fact::LaunchRecord);
        assert!(matches!(refusal, Refusal::LaunchRecord(_)));
        assert_eq!(
            exit_status(&seen.exit),
            RuntimeEnding::RefusedAdmission.status()
        );
        assert_eq!(steps(), before, "no step of a refused object runs");
        assert_eq!(seen.stdout, "");
        let [line] = seen.lines.as_slice() else {
            panic!("{:?}", seen.lines);
        };
        assert!(
            line.starts_with("@tool.incompatibleArtifact launch record: "),
            "{line}"
        );
    }
}

#[cfg(feature = "harness")]
mod harness {
    use std::ffi::OsString;

    use vibra_host::root_data::{Frame, FrameDiagnostic, RootEnding, decode_frame};
    use vibra_ir::Trap;
    use vibra_ir::arena::tree::Node;
    use vibra_nexus::tree::NODE_LIMIT;
    use vibra_nexus_bridge::harness::{HARNESS_FAILURE, launch_harness};
    use vibra_nexus_bridge::{CLASS_I32, VibraParam, VibraTable};

    use super::*;
    use crate::fixture::{function, origin};
    use crate::sys::{self, Ctx, ok, status};

    const KIND_TUPLE: u32 = 3;
    const KIND_VARIANT: u8 = 7;
    const KIND_WRAPPER: u8 = 8;
    const QUOTAS: [&str; 2] = ["unbounded", "one"];

    /// The status, the standard output, and the lines of standard error of the
    /// harness given `arguments` and `input`.
    fn process(
        fixture: &Fixture,
        arguments: &[&str],
        mut input: &[u8],
    ) -> (i32, String, Vec<String>) {
        process_from(fixture, arguments, &mut input)
    }

    /// As [`process`], leaving in `input` what the harness did not read.
    fn process_from(
        fixture: &Fixture,
        arguments: &[&str],
        input: &mut &[u8],
    ) -> (i32, String, Vec<String>) {
        let descriptor = fixture.descriptor();
        let arguments = arguments.iter().map(OsString::from).collect::<Vec<_>>();
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        // SAFETY: the fixture owns every table the descriptor addresses, and
        // its step functions call the routines as `sys` documents.
        let status = unsafe {
            launch_harness(&descriptor, &arguments, input, &mut stdout, &mut stderr)
        };
        let stderr = String::from_utf8(stderr).unwrap();
        (
            status,
            String::from_utf8(stdout).unwrap(),
            stderr.lines().map(str::to_owned).collect(),
        )
    }

    /// A test table's input with a whole world.
    const TEST_INPUT: &[u8] = b"@testInput.v1\nr\nstd\n0.0.2\n{format = @hostWorld.v2}";

    /// Standard inputs of a refused object: none, the valid input of each kind
    /// of object, and bytes that are the input of no kind.
    const INPUTS: [&[u8]; 5] = [
        b"",
        TEST_INPUT,
        b"{format = @hostWorld.v2}",
        b"@testInput.v1\nr\nstd\n0.0.2\n{",
        b"\xff\xfe",
    ];

    /// Exercise the same descriptor mutations as the entry launcher. The
    /// refusal is the same whatever the standard input holds, and leaves it
    /// unread.
    fn refused_before_execution(fixture: &Fixture, fact: Fact, how: &str) {
        let mut diagnostics = std::collections::BTreeSet::new();
        for quota in QUOTAS {
            for input in INPUTS {
                let before = steps();
                let mut rest = input;
                let (status, out, lines) = process_from(fixture, &[quota], &mut rest);
                assert_eq!(
                    status,
                    RuntimeEnding::RefusedAdmission.status(),
                    "{how}: {lines:?}"
                );
                assert_eq!(steps(), before, "{how}");
                assert!(out.is_empty(), "{how}: {out}");
                assert_eq!(rest, input, "{how}: a refusal reads no input");
                let [line] = lines.as_slice() else {
                    panic!("{how}: {lines:?}");
                };
                assert!(
                    line.starts_with(&format!("@tool.incompatibleArtifact {fact}: ")),
                    "{how}: {line}"
                );
                diagnostics.insert(line.clone());
            }
        }
        assert_eq!(diagnostics.len(), 1, "{how}: {diagnostics:?}");
    }

    /// An admitted root with an input that is not its own ends with its input
    /// fault, before any step.
    #[test]
    fn an_admitted_root_still_reports_a_malformed_input() {
        for quota in QUOTAS {
            for (kind, input, reason) in [
                (RootKind::Expression, TEST_INPUT, "a root reads no input"),
                (RootKind::Expression, b"\xff\xfe", "a root reads no input"),
                (RootKind::Test, b"\xff\xfe", "invalid test input"),
                (
                    RootKind::Test,
                    b"@testInput.v1\nr\nstd\n0.0.2\n{",
                    "the standard input is no host world",
                ),
            ] {
                let before = steps();
                let (status, out, lines) = process(&object(kind), &[quota], input);
                assert_eq!(status, HARNESS_FAILURE, "{lines:?}");
                assert_eq!(out, "");
                assert_eq!(steps(), before);
                let [line] = lines.as_slice() else {
                    panic!("{lines:?}");
                };
                assert!(line.contains(reason), "{line}");
            }
        }
    }
    fn object(kind: RootKind) -> Fixture {
        let mut fixture = fixture::entry_code(0);
        let tables = crate::admission::whole();
        fixture.types = tables.types;
        fixture.type_components = tables.type_components;
        match kind {
            RootKind::Expression => rooted(fixture),
            RootKind::Test => tested(fixture, vec![0]),
        }
    }

    #[test]
    fn admission_matrix() {
        use crate::admission::{FACTS, breaks};

        for kind in [RootKind::Expression, RootKind::Test] {
            let control = object(kind);
            let (status, out, lines) = process(&control, &["one"], b"");
            assert_eq!(status, 0, "{lines:?}");
            assert_eq!(frame(&out).root, kind);

            for (_, fact) in FACTS {
                match fact {
                    Fact::Registry => {
                        let mut stale = object(kind);
                        stale.registry_major -= 1;
                        refused_before_execution(&stale, fact, "previous major");
                        let mut minor = object(kind);
                        minor.registry_minor += 1;
                        refused_before_execution(&minor, fact, "later minor");
                        let unknown = object(kind).symbols(&["net.connect"]);
                        refused_before_execution(&unknown, fact, "unknown symbol");
                    }
                    Fact::LaunchRecord => {
                        // Flip only the tag. The test table is now missing
                        // or is present where an expression forbids it.
                        let mut wrong = object(kind);
                        let (from, to) = match kind {
                            RootKind::Expression => ("@expression", "@test"),
                            RootKind::Test => ("@test", "@expression"),
                        };
                        wrong.launch_record = String::from_utf8(wrong.launch_record)
                            .unwrap()
                            .replacen(from, to, 1)
                            .into_bytes();
                        refused_before_execution(&wrong, fact, "wrong root");
                    }
                    Fact::Policy => {
                        // Tests have a world and no launch policy ceiling.
                        if kind == RootKind::Expression {
                            let host = object(kind).symbols(&["fs.readText"]);
                            refused_before_execution(&host, fact, "host requirement");
                        }
                    }
                    Fact::EntryShape => {
                        let mut operand = object(kind);
                        operand.functions[0].params = 1;
                        refused_before_execution(&operand, fact, "root operand");
                    }
                    _ => {
                        for (how, change) in breaks(fact) {
                            let mut fixture = object(kind);
                            change(&mut fixture);
                            refused_before_execution(&fixture, fact, how);
                        }
                    }
                }
            }
        }
    }

    /// The one frame of a standard output: one line, ended.
    fn frame(stdout: &str) -> Frame {
        let line = stdout.strip_suffix('\n').expect("an ended line");
        assert!(!line.contains('\n'), "{stdout}");
        decode_frame(line.as_bytes()).unwrap()
    }

    /// The frame of a root that ran with no input, whose status is the one of
    /// its ending and which left nothing but what its module values keep.
    fn ran(fixture: &Fixture, arguments: &[&str]) -> (Frame, Vec<String>) {
        let (status, stdout, stderr) = process(fixture, arguments, b"");
        let frame = frame(&stdout);
        assert_eq!(status, frame.ending.status(), "{stdout}");
        assert_eq!(frame.root, RootKind::Expression);
        assert_eq!(frame.dispatches, []);
        assert_eq!(frame.counters.live, frame.counters.retained, "{stdout}");
        (frame, stderr)
    }

    #[test]
    fn a_root_that_returns_writes_the_tree_of_its_result_at_both_quotas() {
        let scalar = |bits| Node::Scalar { class: 0, bits };
        for quota in QUOTAS {
            // A wrapper of one scalar, which an entry returns as its code.
            let (frame, stderr) = ran(&rooted(fixture::entry_code(7)), &[quota]);
            assert_eq!(frame.ending, RootEnding::Returned);
            assert_eq!(frame.diagnostics, []);
            assert_eq!(
                frame.payload.unwrap().nodes(),
                [
                    Node::Object {
                        kind: KIND_WRAPPER,
                        variant: 0,
                        cells: 1..2
                    },
                    scalar(7)
                ]
            );
            assert_eq!(stderr, Vec::<String>::new());
            // One step never yields; an unbounded run never does.
            assert_eq!(frame.counters.yields, 0);
            assert_eq!(frame.counters.retained, 0);

            // A variant without a field.
            let (frame, _) = ran(&rooted(fixture::entry_enum(1)), &[quota]);
            assert_eq!(
                frame.payload.unwrap().nodes(),
                [Node::Object {
                    kind: KIND_VARIANT,
                    variant: 1,
                    cells: 1..1
                }]
            );

            // The answer of a row of the registry.
            for (left, right) in [(3, 3), (3, 4)] {
                let (frame, _) = ran(&rooted(fixture::u8_equal(left, right)), &[quota]);
                let payload = frame.payload.unwrap();
                assert_eq!(payload.nodes().len(), 1, "{payload:?}");
            }
        }
    }

    /// The status of a root that returned is zero whatever it returned: the
    /// code of an entry is no part of a root.
    #[test]
    fn the_status_of_a_returned_root_is_zero_whatever_it_returned() {
        for code in [0, 1, 255] {
            let (status, stdout, _) =
                process(&rooted(fixture::entry_code(code)), &["one"], b"");
            assert_eq!(status, 0);
            assert_eq!(frame(&stdout).ending, RootEnding::Returned);
        }
    }

    /// "A failure without a value is a complete frame."
    #[test]
    fn a_root_that_stops_writes_a_frame_with_its_diagnostic_and_no_payload() {
        for quota in QUOTAS {
            for trap in Trap::ALL {
                let (frame, stderr) = ran(&rooted(fixture::entry_trap(trap)), &[quota]);
                assert_eq!(frame.ending, RootEnding::Trap);
                assert_eq!(frame.ending.status(), RuntimeEnding::DefectTrap.status());
                assert_eq!(frame.payload, None);
                let at = origin("app/main.vib", 3, 9);
                assert_eq!(frame.diagnostics, [FrameDiagnostic::trap(trap, Some(at))]);
                let [line] = stderr.as_slice() else {
                    panic!("{stderr:?}");
                };
                assert!(line.starts_with(&format!("{} ", trap.atom())), "{line}");
                assert!(line.ends_with(" app/main.vib:3..9"), "{line}");

                let fixture = rooted(fixture::entry_trap_without_origin(trap));
                let (frame, stderr) = ran(&fixture, &[quota]);
                assert_eq!(frame.diagnostics, [FrameDiagnostic::trap(trap, None)]);
                assert!(!stderr[0].contains(".."), "{stderr:?}");
            }

            // The limit is the second argument, as for a program.
            let deep = rooted(fixture::deep(100_000));
            let (frame, stderr) = ran(&deep, &[quota, "65536"]);
            assert_eq!(frame.ending, RootEnding::MemoryExhausted);
            assert_eq!(
                frame.ending.status(),
                RuntimeEnding::MemoryExhausted.status()
            );
            assert_eq!(frame.payload, None);
            assert_eq!(frame.diagnostics, [FrameDiagnostic::memory_exhausted()]);
            assert_eq!(stderr.len(), 1, "{stderr:?}");
            // Without it the root returns: a count is a value as any other.
            let (frame, _) = ran(&rooted(fixture::deep(1000)), &[quota]);
            assert_eq!(
                frame.payload.unwrap().nodes(),
                [Node::Scalar {
                    class: 1,
                    bits: 1000
                }]
            );
        }
    }

    /// A root that reads a module value leaves it in the context: the frame
    /// counts what the module values keep, and the run left nothing else.
    #[test]
    fn what_a_root_leaves_is_what_its_module_values_keep() {
        for quota in QUOTAS {
            let (frame, _) = ran(&rooted(fixture::module_value()), &[quota]);
            assert_eq!(frame.ending, RootEnding::Returned, "{frame:?}");
            assert_eq!(frame.counters.live, frame.counters.retained);
            assert!(frame.counters.peak_live >= frame.counters.live);
        }
    }

    /// A refused root writes no frame, runs no step, and has the status of a
    /// refused descriptor.
    #[test]
    fn a_root_record_the_harness_does_not_admit_is_refused_before_any_step() {
        let with = |record: &str| {
            let mut fixture = fixture::entry_code(0);
            fixture.launch_record = record.as_bytes().to_vec();
            fixture
        };
        let mut with_rows = rooted(fixture::entry_code(0));
        with_rows.params = vec![VibraParam {
            leaf: VibraTable::new(b"@dir"),
            optional: 0,
            some: 0,
            none: 0,
            reserved: 0,
        }];
        let mut with_env = rooted(fixture::entry_code(0));
        with_env.functions[0].env = 1;
        for (fixture, fact, found) in [
            // Another version, another root, and bytes that are no record.
            (
                with("{format = @rootRecord.v2 root = @expression}"),
                "launch record",
                "bytes whose record is rejected",
            ),
            (
                with("{format = @rootRecord.v1 root = @tests}"),
                "launch record",
                "bytes whose root is rejected",
            ),
            (
                with("{format = @rootRecord.v1 root = @expression} "),
                "launch record",
                "bytes whose canonical spelling is rejected",
            ),
            (
                with("{format = @rootRecord.v1"),
                "launch record",
                "bytes whose record is rejected",
            ),
            // A root has no host.
            (
                rooted(fixture::entry_code(0)).symbols(&["fs.readText"]),
                "binding policy requirements",
                "`fs.readText`",
            ),
            // The entry of a root takes no operand, by its function and by its
            // table, and no environment.
            (
                rooted(fixture::entry_declaring_a_parameter()),
                "entry's shape",
                "a function that takes operands",
            ),
            (with_rows, "entry's shape", "1 rows"),
            (
                with_env,
                "entry's shape",
                "a function that takes an environment",
            ),
        ] {
            for quota in QUOTAS {
                let before = steps();
                let (status, stdout, stderr) = process(&fixture, &[quota], b"");
                assert_eq!(
                    status,
                    RuntimeEnding::RefusedAdmission.status(),
                    "{stderr:?}"
                );
                assert_eq!(stdout, "", "a refused object writes no frame");
                assert_eq!(steps(), before, "no step of a refused object runs");
                let [line] = stderr.as_slice() else {
                    panic!("{stderr:?}");
                };
                assert!(
                    line.starts_with(&format!("@tool.incompatibleArtifact {fact}: ")),
                    "{line}"
                );
                assert!(line.contains(found), "{line}");
            }
        }
    }

    /// "The harness archive reads the root from that record and never from an
    /// argument, the environment or its input."
    #[test]
    fn no_argument_and_no_input_names_a_root() {
        let record = encode_record(&RootRecord {
            root: RootKind::Expression,
            tests: Vec::new(),
        });
        let world = b"{format = @hostWorld.v2}";
        // A root given an argument or an input: the failure is the harness's.
        for (arguments, input, reason) in [
            (
                &["one", "65536", "expression"][..],
                &b""[..],
                "expected a quota",
            ),
            (&["expression"], b"", "neither `one` nor `unbounded`"),
            (&["one", "@expression"], b"", "no number of bytes"),
            (&["one"], record.as_bytes(), "a root reads no input"),
            (&["one", "driver=observed"], b"", "a root has no driver"),
            (&["one"], world, "a root reads no input"),
            (&["one"], b"\n", "a root reads no input"),
        ] {
            let before = steps();
            let (status, stdout, stderr) =
                process(&rooted(fixture::entry_code(0)), arguments, input);
            assert_eq!(status, HARNESS_FAILURE, "{arguments:?}");
            assert_eq!(stdout, "", "{arguments:?}");
            assert_eq!(steps(), before, "{arguments:?}");
            let [line] = stderr.as_slice() else {
                panic!("{stderr:?}");
            };
            assert!(line.contains(reason), "{line}");
        }
        // A program given the record of a root as its input, or its name as an
        // argument, is no root: the input is no world.
        for (arguments, input, reason) in [
            (&["one"][..], record.as_bytes(), "no host world"),
            (&["one", "expression"], &world[..], "no number of bytes"),
            (&["expression"], world, "neither `one` nor `unbounded`"),
        ] {
            let before = steps();
            let (status, stdout, stderr) =
                process(&fixture::entry_code(0), arguments, input);
            assert_eq!(status, HARNESS_FAILURE, "{arguments:?}");
            assert_eq!(stdout, "", "{arguments:?}");
            assert_eq!(steps(), before, "{arguments:?}");
            assert!(stderr[0].contains(reason), "{stderr:?}");
        }
        // And the program itself still runs as a program, with its document.
        let (status, stdout, _) = process(&fixture::entry_code(3), &["one"], world);
        assert_eq!(status, 3);
        assert!(stdout.starts_with("{format = @targetRun.v2 "), "{stdout}");
    }

    thread_local! {
        /// How often the next step of [`doubled`] pairs its value with itself.
        static DOUBLINGS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }

    extern "C" fn doubles(ctx: Ctx, _resume: u32) -> u32 {
        fixture::counted();
        status((|| {
            ok(sys::scalar(ctx, 0, CLASS_I32, 5))?;
            for _ in 0..DOUBLINGS.with(std::cell::Cell::get) {
                ok(sys::copy(ctx, 1, 0))?;
                ok(sys::build(ctx, 0, KIND_TUPLE, 0, &[0, 1]))?;
            }
            Ok(sys::ret(ctx, 0))
        })())
    }

    /// A root whose result is a scalar paired with itself `doublings` times:
    /// the store holds one tuple for each pairing, and the tree a node for
    /// each cell that holds one.
    fn doubled(doublings: u32) -> Fixture {
        DOUBLINGS.with(|cell| cell.set(doublings));
        rooted(Fixture::new(vec![function(doubles, 2, 0, false)]))
    }

    /// A shared value is walked once for each cell that holds it, and a tree
    /// past the limit of nodes is a failure of the harness: no frame, and no
    /// ending of the program.
    #[test]
    fn a_shared_value_counts_for_each_cell_and_a_tree_past_the_limit_has_no_frame() {
        let (frame, _) = ran(&doubled(3), &["one"]);
        let payload = frame.payload.unwrap();
        // Three pairings: 2^4 - 1 nodes, eight of them the scalar.
        assert_eq!(payload.nodes().len(), 15);
        let scalars = payload
            .nodes()
            .iter()
            .filter(|node| matches!(node, Node::Scalar { bits: 5, .. }))
            .count();
        assert_eq!(scalars, 8);

        // Twenty pairings: 2^21 - 1 nodes of twenty objects.
        const { assert!(NODE_LIMIT < (1 << 21) - 1) };
        for quota in QUOTAS {
            let (status, stdout, stderr) = process(&doubled(20), &[quota], b"");
            assert_eq!(status, HARNESS_FAILURE);
            assert_eq!(stdout, "");
            let [line] = stderr.as_slice() else {
                panic!("{stderr:?}");
            };
            assert!(line.contains("the harness ran no program"), "{line}");
            assert!(
                line.contains(&format!("more than {NODE_LIMIT} nodes")),
                "{line}"
            );
        }
    }

    #[test]
    fn test_input_rejects_wrong_versions_and_truncation_before_any_test() {
        let table = tested(fixture::entry_code(7), vec![0]);
        for bytes in [
            b"@testInput.v2\nr\nstd\n0.0.2\n{format = @hostWorld.v2}".as_slice(),
            b"@testInput.v1\nr\nstd\n",
            b"@testInput.v1\nr\nstd\n0.0.2\n{",
        ] {
            let before = steps();
            let (status, out, _) = process(&table, &["one"], bytes);
            assert_eq!(status, HARNESS_FAILURE);
            assert!(out.is_empty());
            assert_eq!(steps(), before);
        }
        let (status, out, _) = process(
            &table,
            &["one"],
            b"@testInput.v1\nr\nstd\n0.0.2\n{format = @hostWorld.v2}",
        );
        assert_eq!(status, 0);
        assert_eq!(frame(&out).root, RootKind::Test);
    }

    /// The M1 README, "Harness roots and private observation": a test table
    /// runs each test in a context of its own, and its frame ends `@returned`
    /// with status 0 whatever the test did; what the test did is its report,
    /// and what it writes to standard error names it.
    #[test]
    fn a_test_table_reports_each_test_and_ends_returned() {
        use vibra_host::root_data::TestEnding;

        let at = origin("app/main.vib", 3, 9);
        for quota in QUOTAS {
            for (fixture, arguments, ending, diagnostics) in [
                (
                    tested(fixture::entry_code(7), vec![0]),
                    vec![quota],
                    TestEnding::Passed,
                    Vec::new(),
                ),
                (
                    tested(fixture::entry_trap(Trap::InvalidHostValue), vec![0]),
                    vec![quota],
                    TestEnding::Trap,
                    vec![FrameDiagnostic::trap(
                        Trap::InvalidHostValue,
                        Some(at.clone()),
                    )],
                ),
                (
                    tested(fixture::deep(100_000), vec![0]),
                    vec![quota, "65536"],
                    TestEnding::MemoryExhausted,
                    vec![FrameDiagnostic::memory_exhausted()],
                ),
            ] {
                let (status, stdout, stderr) = process(&fixture, &arguments, b"");
                assert_eq!(status, 0, "{stderr:?}");
                let frame = frame(&stdout);
                assert_eq!(frame.root, RootKind::Test);
                assert_eq!(frame.ending, RootEnding::Returned);
                assert_eq!(frame.diagnostics, []);
                assert_eq!(frame.payload, None);
                let table = frame.tests.expect("the reports of the table");
                assert_eq!(table.table, [0]);
                let [report] = table.reports.as_slice() else {
                    panic!("{:?}", table.reports);
                };
                assert_eq!(report.ending, ending);
                assert_eq!(report.diagnostics, diagnostics);
                assert_eq!(report.failure, None);
                assert_eq!(report.dispatches, []);
                if ending == TestEnding::Passed {
                    assert!(stderr.is_empty(), "{stderr:?}");
                } else {
                    let [line] = stderr.as_slice() else {
                        panic!("{stderr:?}");
                    };
                    assert!(line.starts_with("test 0: "), "{line}");
                }
            }
        }
    }

    /// A table that names a function the program does not have, or one that
    /// takes an operand, and a test record with no table, are refused before
    /// any step, as an expression root is.
    #[test]
    fn a_test_table_the_harness_does_not_admit_is_refused_before_any_step() {
        let mut no_table = fixture::entry_code(0);
        no_table.launch_record = b"{format = @rootRecord.v1 root = @test}".to_vec();
        for (fixture, fact, found) in [
            (no_table, "launch record", "bytes whose tests is rejected"),
            (
                tested(fixture::entry_code(0), vec![4]),
                "entry's shape",
                "a test the program does not have",
            ),
            (
                tested(fixture::entry_declaring_a_parameter(), vec![0]),
                "entry's shape",
                "a function that takes operands",
            ),
        ] {
            for quota in QUOTAS {
                let before = steps();
                let (status, stdout, stderr) = process(&fixture, &[quota], b"");
                assert_eq!(
                    status,
                    RuntimeEnding::RefusedAdmission.status(),
                    "{stderr:?}"
                );
                assert_eq!(stdout, "");
                assert_eq!(steps(), before);
                let [line] = stderr.as_slice() else {
                    panic!("{stderr:?}");
                };
                assert!(
                    line.starts_with(&format!("@tool.incompatibleArtifact {fact}: ")),
                    "{line}"
                );
                assert!(line.contains(found), "{line}");
            }
        }
    }
}
