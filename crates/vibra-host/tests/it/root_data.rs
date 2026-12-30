//! The root record and the frame of a harness root: each decoder reads the
//! bytes its encoder writes and no others.

use vibra_diagnostics::{ByteSpan, DiagnosticCode, Level};
use vibra_host::exit::RuntimeEnding;
use vibra_host::launch_data;
use vibra_host::root_data::{
    Frame, FrameDiagnostic, FrameDispatch, FrameError, FrameFailure,
    MAX_ROOT_RECORD_BYTES, MAX_TESTS, NoHost, RootCounters, RootEnding, RootKind,
    RootRecord, TestEnding, TestReport, TestTable, decode_frame, decode_record,
    encode_frame, encode_record, is_root_record,
};
use vibra_ir::arena::tree::{Node, Tree, TypeRow};
use vibra_ir::authority::{HostContext, HostFault, Receipt};
use vibra_ir::external::CompilerIntrinsic;
use vibra_ir::{SourceOrigin, Trap};

const RECORD: &str = "{format = @rootRecord.v1 root = @expression}";

#[test]
fn a_root_record_is_read_as_written_and_is_no_launch_record() {
    let record = RootRecord {
        root: RootKind::Expression,
        tests: Vec::new(),
    };
    assert_eq!(encode_record(&record), RECORD);
    assert_eq!(decode_record(RECORD.as_bytes()), Ok(record));
    assert!(is_root_record(RECORD.as_bytes()));
    // The reader of a launch record refuses it at its envelope, which is what
    // the system archive refuses an object of a root with.
    assert!(matches!(
        launch_data::decode(RECORD.as_bytes()),
        Err(launch_data::RecordError::Field(_))
    ));
}

#[test]
fn bytes_that_are_no_root_record_are_rejected_by_their_field() {
    for (bytes, field) in [
        ("{format = @rootRecord.v2 root = @expression}", "record"),
        ("{format = @rootRecord.v1 root = @tests}", "root"),
        ("{format = @rootRecord.v1 root = \"expression\"}", "record"),
        ("{format = @rootRecord.v1}", "record"),
        (
            "{format = @rootRecord.v1 root = @expression entry = 0u32}",
            "record",
        ),
        (
            "{format = @rootRecord.v1  root = @expression}",
            "canonical spelling",
        ),
        (
            "{format = @rootRecord.v1 root = @expression}\n",
            "canonical spelling",
        ),
        ("", "record"),
    ] {
        assert_eq!(decode_record(bytes.as_bytes()), Err(field), "{bytes}");
    }
    let long = format!("{RECORD}{}", " ".repeat(MAX_ROOT_RECORD_BYTES));
    assert_eq!(decode_record(long.as_bytes()), Err("size"));
    // A record of another version is still a root record: a harness refuses
    // it and never launches it.
    assert!(is_root_record(
        b"{format = @rootRecord.v2 root = @expression}"
    ));
    for other in [
        &b"{format = @launchRecord.v1 target = @app}"[..],
        b"",
        b"{format = @rootFrame.v4}",
    ] {
        assert!(!is_root_record(other));
    }
}

const COUNTERS: RootCounters = RootCounters {
    yields: 3,
    peak_frames: 2,
    tail_transfers: 1,
    peak_live: 4096,
    live: 64,
    retained: 64,
};

fn returned(nodes: Vec<Node>) -> Frame {
    Frame {
        root: RootKind::Expression,
        ending: RootEnding::Returned,
        diagnostics: Vec::new(),
        counters: COUNTERS,
        dispatches: Vec::new(),
        payload: Some(Tree::new(nodes).unwrap()),
        types: Vec::new(),
        tests: None,
    }
}

fn stopped(ending: RootEnding, diagnostic: FrameDiagnostic) -> Frame {
    Frame {
        root: RootKind::Expression,
        ending,
        diagnostics: vec![diagnostic],
        counters: COUNTERS,
        dispatches: Vec::new(),
        payload: None,
        types: Vec::new(),
        tests: None,
    }
}

fn origin() -> SourceOrigin {
    SourceOrigin::new("case \"a\".vib", ByteSpan::new(3, 9))
}

/// A frame of every kind of node, with text and bytes no line holds as they
/// are.
fn every_node() -> Frame {
    returned(vec![
        Node::Object {
            kind: 6,
            variant: 0,
            cells: 1..7,
        },
        Node::Scalar {
            class: 1,
            bits: u64::MAX,
        },
        Node::Type { index: u32::MAX },
        Node::Text {
            kind: 1,
            text: "é\n\"quoted\" \u{1F600}\r}".to_owned(),
        },
        Node::Bytes {
            kind: 2,
            bytes: vec![0, 10, 255, b'}'],
        },
        Node::Opaque { kind: 9 },
        Node::Object {
            kind: 7,
            variant: u32::MAX,
            cells: 7..7,
        },
    ])
}

#[test]
fn a_frame_is_read_as_written_on_one_line() {
    let trapped = stopped(
        RootEnding::Trap,
        FrameDiagnostic::trap(Trap::InvalidHostValue, Some(origin())),
    );
    let unlocated = stopped(
        RootEnding::Trap,
        FrameDiagnostic::trap(Trap::InvalidCheckedProgram, None),
    );
    let exhausted = stopped(
        RootEnding::MemoryExhausted,
        FrameDiagnostic::memory_exhausted(),
    );
    let mut dispatched = every_node();
    dispatched.dispatches = vec![FrameDispatch {
        symbol: "fs.readText".to_owned(),
        invocation: 2,
        room: 4096,
    }];
    for frame in [every_node(), trapped, unlocated, exhausted, dispatched] {
        let line = encode_frame(&frame);
        assert!(!line.contains(['\n', '\r']), "{line}");
        assert_eq!(decode_frame(line.as_bytes()), Ok(frame), "{line}");
    }
    assert_eq!(
        encode_frame(&returned(vec![Node::Scalar { class: 0, bits: 7 }])),
        "{format = @rootFrame.v4 root = @expression ending = @returned diagnostics = [] \
         counters = {yields = 3u64 peakFrames = 2u64 tailTransfers = 1u64 peakLive = \
         4096u64 live = 64u64 retained = 64u64} dispatches = [] payload = [{node = \
         @scalar class = 0u8 bits = 7u64}]}"
    );
    // The leaf of a type descriptor is its index and nothing else.
    let leaf = encode_frame(&returned(vec![Node::Type { index: 3 }]));
    assert!(
        leaf.ends_with(" payload = [{node = @type index = 3u32}]}"),
        "{leaf}"
    );
    assert_eq!(
        encode_frame(&stopped(
            RootEnding::MemoryExhausted,
            FrameDiagnostic::memory_exhausted()
        )),
        format!(
            "{{format = @rootFrame.v4 root = @expression ending = @memoryExhausted \
             diagnostics = [{{code = {} level = @error}}] counters = {{yields = 3u64 \
             peakFrames = 2u64 tailTransfers = 1u64 peakLive = 4096u64 live = 64u64 \
             retained = 64u64}} dispatches = []}}",
            DiagnosticCode::RuntimeMemoryExhausted.as_atom()
        )
    );
}

/// A frame whose payload is the descriptor of node 5, which the context
/// interned over the nodes 1 and 4.
fn interned() -> Frame {
    let mut frame = returned(vec![Node::Type { index: 5 }]);
    frame.types = vec![
        TypeRow {
            index: 4,
            form: 14,
            head: 0,
            components: vec![1],
        },
        TypeRow {
            index: 5,
            form: 15,
            head: 2,
            components: vec![4, 1],
        },
    ];
    frame
}

/// `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Generic activations":
/// a frame carries the nodes the context interned beside its payload, in
/// index order, and no list when there is none.
#[test]
fn the_interned_nodes_of_a_frame_are_read_as_written() {
    let frame = interned();
    let line = encode_frame(&frame);
    assert!(
        line.ends_with(
            " payload = [{node = @type index = 5u32}] types = [{index = 4u32 form = 14u32 \
             head = 0u32 components = [1u32]} {index = 5u32 form = 15u32 head = 2u32 \
             components = [4u32 1u32]}]}"
        ),
        "{line}"
    );
    assert_eq!(decode_frame(line.as_bytes()), Ok(frame));
    assert!(!encode_frame(&returned(vec![Node::Type { index: 1 }])).contains("types"));

    let altered = |from: &str, to: &str| {
        assert!(line.contains(from), "`{from}` is not in {line}");
        line.replacen(from, to, 1)
    };
    let trapped = encode_frame(&stopped(
        RootEnding::Trap,
        FrameDiagnostic::trap(Trap::InvalidCheckedProgram, None),
    ));
    let cases = [
        // An empty list, which is written as no list.
        (
            line.split(" types = ").next().unwrap().to_owned() + " types = []}",
            "canonical spelling",
        ),
        // A row without a field, with an unknown one, and of another width.
        (altered(" head = 0u32", ""), "record"),
        (
            altered(" head = 0u32", " head = 0u32 depth = 2u32"),
            "record",
        ),
        (altered("form = 14u32", "form = 14u8"), "record"),
        // Rows out of index order, and one twice.
        (altered("{index = 4u32", "{index = 6u32"), "types"),
        (altered("{index = 4u32", "{index = 5u32"), "types"),
        // A row that names itself, and one that names a later row.
        (
            altered("components = [4u32 1u32]", "components = [5u32 1u32]"),
            "types",
        ),
        (
            altered("components = [1u32]}", "components = [5u32]}"),
            "types",
        ),
        // Rows beside no payload.
        (
            trapped.trim_end_matches('}').to_owned()
                + " types = [{index = 4u32 form = 14u32 head = 0u32 components = []}]}",
            "types",
        ),
    ];
    for (bytes, field) in cases {
        assert_eq!(
            decode_frame(bytes.as_bytes()),
            Err(FrameError(field)),
            "{bytes}"
        );
    }
}

#[test]
fn the_status_of_an_ending_is_fixed() {
    assert_eq!(
        RootEnding::ALL.map(RootEnding::status),
        [
            0,
            RuntimeEnding::DefectTrap.status(),
            RuntimeEnding::MemoryExhausted.status()
        ],
        "a root that returned, a trap, memory exhaustion"
    );
    let exhausted = FrameDiagnostic::memory_exhausted();
    assert_eq!(
        (exhausted.code, exhausted.level, exhausted.origin),
        (DiagnosticCode::RuntimeMemoryExhausted, Level::Error, None)
    );
}

/// Each line is a whole frame with one fault, and is rejected by the field of
/// the fault.
#[test]
fn bytes_that_are_no_frame_are_rejected_by_their_field() {
    let good = encode_frame(&returned(vec![Node::Scalar { class: 0, bits: 7 }]));
    let trapped = encode_frame(&stopped(
        RootEnding::Trap,
        FrameDiagnostic::trap(Trap::InvalidCheckedProgram, Some(origin())),
    ));
    let exhausted = encode_frame(&stopped(
        RootEnding::MemoryExhausted,
        FrameDiagnostic::memory_exhausted(),
    ));
    let payload = " payload = [{node = @scalar class = 0u8 bits = 7u64}]";
    let trap_code = Trap::InvalidCheckedProgram.atom();
    let exhausted_code = DiagnosticCode::RuntimeMemoryExhausted.as_atom();
    let altered = |frame: &str, from: &str, to: &str| {
        assert!(frame.contains(from), "`{from}` is not in {frame}");
        frame.replacen(from, to, 1)
    };
    let cases = [
        // Another version, and another format.
        (altered(&good, "@rootFrame.v4", "@rootFrame.v2"), "record"),
        (altered(&good, "@rootFrame.v4", "@targetRun.v2"), "record"),
        // An unknown field, at the root, in the counters and in a node.
        (
            altered(&good, " ending =", " extra = 1u8 ending ="),
            "record",
        ),
        (altered(&good, " live =", " spare = 0u64 live ="), "record"),
        (
            altered(&good, " bits = 7u64", " bits = 7u64 more = 0u8"),
            "record",
        ),
        // A descriptor leaf without its index, with an index of another
        // width, with one no `u32` holds, and with a field of another node.
        (
            altered(&good, "@scalar class = 0u8 bits = 7u64", "@type"),
            "record",
        ),
        (
            altered(
                &good,
                "@scalar class = 0u8 bits = 7u64",
                "@type index = 3u64",
            ),
            "record",
        ),
        (
            altered(
                &good,
                "@scalar class = 0u8 bits = 7u64",
                "@type index = 4294967296u32",
            ),
            "record",
        ),
        (
            altered(
                &good,
                "@scalar class = 0u8 bits = 7u64",
                "@type index = 3u32 kind = 0u8",
            ),
            "record",
        ),
        // A missing field.
        (altered(&good, " dispatches = []", ""), "record"),
        (altered(&good, " retained = 64u64", ""), "record"),
        // A root and an ending the layout does not have.
        (altered(&good, "@expression", "@entry"), "root"),
        (altered(&good, "@returned", "@done"), "ending"),
        // A returned ending without a value, and with a diagnostic.
        (altered(&good, payload, ""), "payload"),
        (
            altered(
                &good,
                "diagnostics = []",
                &format!("diagnostics = [{{code = {trap_code} level = @error}}]"),
            ),
            "payload",
        ),
        // A value beside a failed ending.
        (altered(&trapped, "]}", &format!("]{payload}}}")), "payload"),
        (
            altered(&exhausted, "]}", &format!("]{payload}}}")),
            "payload",
        ),
        // A failed ending without its diagnostic, with two, and with another's.
        (
            altered(&exhausted, "[{code = ", "[] spare = [{code = "),
            "record",
        ),
        (
            exhausted.replace(
                &format!("[{{code = {exhausted_code} level = @error}}]"),
                "[]",
            ),
            "diagnostics",
        ),
        (
            exhausted.replace(
                &format!("{{code = {exhausted_code} level = @error}}"),
                &format!(
                    "{{code = {exhausted_code} level = @error}} {{code = \
                     {exhausted_code} level = @error}}"
                ),
            ),
            "diagnostics",
        ),
        (altered(&trapped, trap_code, exhausted_code), "diagnostics"),
        (
            altered(&exhausted, exhausted_code, trap_code),
            "diagnostics",
        ),
        (
            altered(
                &exhausted,
                "level = @error",
                "level = @error origin = {sourceId = \"a\" start = 0u64 end = 1u64}",
            ),
            "diagnostics",
        ),
        // A code the registry does not have, and a level that is not its own.
        (altered(&trapped, trap_code, "@runtime.unknown"), "code"),
        (altered(&trapped, "@error", "@warning"), "level"),
        (altered(&trapped, "@error", "@fatal"), "level"),
        // An origin that is none.
        (altered(&trapped, "start = 3u64", "start = 10u64"), "origin"),
        (
            altered(
                &trapped,
                "sourceId = \"case \\\"a\\\".vib\"",
                "sourceId = \"\"",
            ),
            "origin",
        ),
        // A payload that is no tree: no node, a node nothing holds, a cell
        // outside the list.
        (
            altered(&good, "{node = @scalar class = 0u8 bits = 7u64}", ""),
            "payload",
        ),
        (
            altered(
                &good,
                "bits = 7u64}",
                "bits = 7u64} {node = @scalar class = 0u8 bits = 8u64}",
            ),
            "payload",
        ),
        (
            altered(
                &good,
                "{node = @scalar class = 0u8 bits = 7u64}",
                "{node = @object kind = 3u8 variant = 0u32 first = 1u64 count = 2u64} \
                 {node = @scalar class = 0u8 bits = 7u64}",
            ),
            "payload",
        ),
        // A node of no kind, a number too wide for its field, bytes that are
        // no bytes.
        (altered(&good, "@scalar", "@float"), "record"),
        (altered(&good, "class = 0u8", "class = 256u8"), "record"),
        (altered(&good, "class = 0u8", "class = 0u64"), "record"),
        (
            altered(
                &good,
                "{node = @scalar class = 0u8 bits = 7u64}",
                "{node = @bytes kind = 2u8 bytes = \"0g\"}",
            ),
            "bytes",
        ),
        (
            altered(
                &good,
                "{node = @scalar class = 0u8 bits = 7u64}",
                "{node = @bytes kind = 2u8 bytes = \"0A\"}",
            ),
            "bytes",
        ),
        // Another spelling of the same frame, and a frame with its line end.
        (altered(&good, " root =", "  root ="), "canonical spelling"),
        (format!("{good}\n"), "canonical spelling"),
        (
            altered(&good, "bits = 7u64", "bits = 07u64"),
            "canonical spelling",
        ),
        // A frame cut anywhere.
        (good[..good.len() - 1].to_owned(), "record"),
        (good[..good.len() / 2].to_owned(), "record"),
        (String::new(), "record"),
    ];
    for (bytes, field) in cases {
        assert_eq!(
            decode_frame(bytes.as_bytes()),
            Err(FrameError(field)),
            "{bytes}"
        );
    }
    // Every proper prefix of each frame is no frame.
    for frame in [&good, &trapped, &exhausted] {
        for end in 0..frame.len() {
            if frame.is_char_boundary(end) {
                assert!(decode_frame(&frame.as_bytes()[..end]).is_err(), "{end}");
            }
        }
    }
}

#[test]
fn the_host_of_a_root_refuses_every_request() {
    let mut host = NoHost;
    assert!(matches!(
        host.commit(Receipt::new(1, 1)),
        Err(HostFault::InvalidHostValue(_))
    ));
}

const TEST_RECORD: &str =
    "{format = @rootRecord.v1 root = @test tests = [3u32 0u32 7u32]}";

#[test]
fn a_test_record_names_its_table_in_discovery_order() {
    let record = RootRecord {
        root: RootKind::Test,
        tests: vec![3, 0, 7],
    };
    assert_eq!(encode_record(&record), TEST_RECORD);
    assert_eq!(decode_record(TEST_RECORD.as_bytes()), Ok(record));
    assert!(is_root_record(TEST_RECORD.as_bytes()));
    assert!(launch_data::decode(TEST_RECORD.as_bytes()).is_err());
    let most = RootRecord {
        root: RootKind::Test,
        tests: (0..u32::try_from(MAX_TESTS).unwrap()).collect(),
    };
    assert_eq!(decode_record(encode_record(&most).as_bytes()), Ok(most));
}

#[test]
fn a_record_whose_table_does_not_fit_its_root_is_rejected() {
    let too_many = (0..=MAX_TESTS)
        .map(|test| format!("{test}u32"))
        .collect::<Vec<_>>()
        .join(" ");
    for bytes in [
        // A test root without a table, with an empty one, with a test twice.
        "{format = @rootRecord.v1 root = @test}".to_owned(),
        "{format = @rootRecord.v1 root = @test tests = []}".to_owned(),
        "{format = @rootRecord.v1 root = @test tests = [1u32 1u32]}".to_owned(),
        format!("{{format = @rootRecord.v1 root = @test tests = [{too_many}]}}"),
        // An expression root with a table.
        "{format = @rootRecord.v1 root = @expression tests = [0u32]}".to_owned(),
    ] {
        assert_eq!(decode_record(bytes.as_bytes()), Err("tests"), "{bytes}");
    }
    for (bytes, field) in [
        (
            "{format = @rootRecord.v1 root = @test tests = [1u64]}",
            "record",
        ),
        (
            "{format = @rootRecord.v1 root = @test tests = 1u32}",
            "record",
        ),
        (
            "{format = @rootRecord.v1 tests = [0u32] root = @test}",
            "canonical spelling",
        ),
    ] {
        assert_eq!(decode_record(bytes.as_bytes()), Err(field), "{bytes}");
    }
}

fn scalar(bits: u64) -> Tree {
    Tree::new(vec![Node::Scalar { class: 0, bits }]).unwrap()
}

fn report(ending: TestEnding) -> TestReport {
    let (diagnostics, failure) = match ending {
        TestEnding::Invalid => (vec![FrameDiagnostic::conflict(origin())], None),
        TestEnding::Passed => (Vec::new(), None),
        TestEnding::Failed => (
            Vec::new(),
            Some(FrameFailure {
                row: CompilerIntrinsic::AssertEqual,
                origin: Some(origin()),
                operands: Some((scalar(4), scalar(3))),
                types: Vec::new(),
            }),
        ),
        TestEnding::Trap => (
            vec![FrameDiagnostic::trap(
                Trap::InvalidCheckedProgram,
                Some(origin()),
            )],
            None,
        ),
        TestEnding::Reductions => (vec![FrameDiagnostic::reductions()], None),
        TestEnding::MemoryExhausted => {
            (vec![FrameDiagnostic::memory_exhausted()], None)
        }
    };
    TestReport {
        trace: None,
        ending,
        diagnostics,
        counters: COUNTERS,
        dispatches: Vec::new(),
        failure,
    }
}

fn table(reports: Vec<TestReport>) -> Frame {
    Frame {
        root: RootKind::Test,
        ending: RootEnding::Returned,
        diagnostics: Vec::new(),
        counters: RootCounters::default(),
        dispatches: Vec::new(),
        payload: None,
        types: Vec::new(),
        tests: Some(TestTable {
            table: (0..u32::try_from(reports.len()).unwrap())
                .map(|test| test * 2)
                .collect(),
            reports,
        }),
    }
}

#[test]
fn a_test_frame_has_one_report_for_each_test_of_its_table() {
    let mut bool_failure = report(TestEnding::Failed);
    bool_failure.failure = Some(FrameFailure {
        row: CompilerIntrinsic::AssertTrue,
        origin: None,
        operands: None,
        types: Vec::new(),
    });
    let frame = table(vec![
        report(TestEnding::Passed),
        report(TestEnding::Failed),
        report(TestEnding::Trap),
        report(TestEnding::MemoryExhausted),
        report(TestEnding::Reductions),
        report(TestEnding::Invalid),
        bool_failure,
    ]);
    let line = encode_frame(&frame);
    assert!(!line.contains(['\n', '\r']), "{line}");
    assert_eq!(decode_frame(line.as_bytes()), Ok(frame));
    assert_eq!(
        encode_frame(&table(vec![report(TestEnding::Failed)])),
        "{format = @rootFrame.v4 root = @test ending = @returned diagnostics = [] counters = \
         {yields = 0u64 peakFrames = 0u64 tailTransfers = 0u64 peakLive = 0u64 live = 0u64 \
         retained = 0u64} dispatches = [] table = [0u32] reports = [{ending = @failed \
         diagnostics = [] counters = {yields = 3u64 peakFrames = 2u64 tailTransfers = 1u64 \
         peakLive = 4096u64 live = 64u64 retained = 64u64} dispatches = [] failure = {row = \
         \"assert.equal\" origin = {sourceId = \"case \\\"a\\\".vib\" start = 3u64 end = 9u64} \
         expected = [{node = @scalar class = 0u8 bits = 4u64}] actual = [{node = @scalar class = \
         0u8 bits = 3u64}]}}]}"
    );
}

/// Step 45: the failure of `assert.equal` carries the type nodes its
/// context interned that the descriptors of its operands name, as a payload
/// does; a failure without operands carries none, and rows out of index
/// order or naming a later node are rejected.
#[test]
fn a_failure_carries_the_types_its_operands_name() {
    let held = Tree::new(vec![
        Node::Object {
            kind: 11,
            variant: 0,
            cells: 1..3,
        },
        Node::Scalar { class: 0, bits: 1 },
        Node::Type { index: 41 },
    ])
    .unwrap();
    let mut failed = report(TestEnding::Failed);
    failed.failure = Some(FrameFailure {
        row: CompilerIntrinsic::AssertEqual,
        origin: Some(origin()),
        operands: Some((held.clone(), held)),
        types: vec![
            TypeRow {
                index: 40,
                form: 2,
                head: 0,
                components: Vec::new(),
            },
            TypeRow {
                index: 41,
                form: 16,
                head: 0,
                components: vec![40],
            },
        ],
    });
    let frame = table(vec![failed]);
    let line = encode_frame(&frame);
    assert!(line.contains(" types = [{index = 40u32"), "{line}");
    assert_eq!(decode_frame(line.as_bytes()), Ok(frame));
    let altered = |from: &str, to: &str| {
        assert!(line.contains(from), "`{from}` is not in {line}");
        line.replacen(from, to, 1)
    };
    let swapped = altered("index = 40u32", "index = 42u32");
    let later = altered("components = [40u32]", "components = [41u32]");
    let bare = encode_frame(&table(vec![report(TestEnding::Failed)]));
    let without = bare.replacen("row = \"assert.equal\"", "row = \"assert.true\"", 1);
    let without = without
        .replacen(
            " expected = [{node = @scalar class = 0u8 bits = 4u64}]",
            "",
            1,
        )
        .replacen(
            " actual = [{node = @scalar class = 0u8 bits = 3u64}]",
            " types = [{index = 0u32 form = 2u32 head = 0u32 components = []}]",
            1,
        );
    for (bytes, what) in [
        (swapped, "order"),
        (later, "a later node"),
        (without, "no operands"),
    ] {
        assert_eq!(
            decode_frame(bytes.as_bytes()),
            Err(FrameError("types")),
            "{what}: {bytes}"
        );
    }
}
/// A cut report, a report missing, a report that does not agree with its
/// ending, and a table that is no table are each rejected by their field.
#[test]
fn reduction_reports_require_one_originless_limit_and_no_failure() {
    let item = report(TestEnding::Reductions);
    let valid = encode_frame(&table(vec![item.clone()]));
    assert!(decode_frame(valid.as_bytes()).is_ok());
    assert!(
        decode_frame(valid.replace("@rootFrame.v4", "@rootFrame.v3").as_bytes())
            .is_err()
    );
    assert!(decode_frame(&valid.as_bytes()[..valid.len() - 1]).is_err());
    for diagnostics in [
        vec![],
        vec![FrameDiagnostic::memory_exhausted()],
        vec![FrameDiagnostic::reductions(); 2],
        vec![FrameDiagnostic {
            origin: Some(origin()),
            ..FrameDiagnostic::reductions()
        }],
    ] {
        let bad = TestReport {
            diagnostics,
            ..item.clone()
        };
        assert!(decode_frame(encode_frame(&table(vec![bad])).as_bytes()).is_err());
    }
    let bad = TestReport {
        failure: report(TestEnding::Failed).failure,
        ..item
    };
    assert!(decode_frame(encode_frame(&table(vec![bad])).as_bytes()).is_err());
}

#[test]
fn a_test_frame_whose_reports_do_not_fit_its_table_is_rejected() {
    let good = encode_frame(&table(vec![
        report(TestEnding::Passed),
        report(TestEnding::Failed),
    ]));
    let failed = report(TestEnding::Failed);
    let one = encode_frame(&table(vec![failed]));
    let altered = |frame: &str, from: &str, to: &str| {
        assert!(frame.contains(from), "`{from}` is not in {frame}");
        frame.replacen(from, to, 1)
    };
    let cases = [
        // A report missing, and one too many.
        (
            altered(&good, "table = [0u32 2u32]", "table = [0u32 2u32 4u32]"),
            "reports",
        ),
        (
            altered(&good, "table = [0u32 2u32]", "table = [0u32]"),
            "reports",
        ),
        // A table that is no table.
        (
            altered(&good, "table = [0u32 2u32]", "table = [0u32 0u32]"),
            "table",
        ),
        // A test frame without its reports, and an expression frame with them.
        (altered(&good, " table = [0u32 2u32]", ""), "reports"),
        (
            altered(&good, "root = @test", "root = @expression"),
            "reports",
        ),
        // A test table that did not return, or counted for itself.
        (
            altered(&good, "ending = @returned", "ending = @trap"),
            "ending",
        ),
        (altered(&good, "yields = 0u64", "yields = 1u64"), "ending"),
        // A report that does not agree with its ending.
        (
            altered(&good, "ending = @passed", "ending = @failed"),
            "report",
        ),
        (
            altered(&good, "ending = @failed", "ending = @passed"),
            "report",
        ),
        (
            altered(&good, "ending = @failed", "ending = @trap"),
            "report",
        ),
        (
            altered(&good, "ending = @passed", "ending = @done"),
            "ending",
        ),
        // A failure of a row that is no assertion, and operands that do not
        // fit the row.
        (altered(&one, "\"assert.equal\"", "\"u8.equal\""), "row"),
        (
            altered(&one, "\"assert.equal\"", "\"assert.true\""),
            "operands",
        ),
        (
            altered(
                &one,
                " actual = [{node = @scalar class = 0u8 bits = 3u64}]",
                "",
            ),
            "operands",
        ),
        // A report cut short, and a frame cut in its reports.
        (
            altered(&one, " dispatches = [] failure =", " failure ="),
            "record",
        ),
        (good[..good.len() - 3].to_owned(), "record"),
    ];
    for (bytes, field) in cases {
        assert_eq!(
            decode_frame(bytes.as_bytes()),
            Err(FrameError(field)),
            "{bytes}"
        );
    }
    for end in 0..good.len() {
        if good.is_char_boundary(end) {
            assert!(decode_frame(&good.as_bytes()[..end]).is_err(), "{end}");
        }
    }
}
