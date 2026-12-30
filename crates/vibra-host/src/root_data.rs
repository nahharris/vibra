//! The two private formats of a harness root: the root record an object holds
//! where the object of a binary holds its launch record, and the frame a
//! harness process writes of the run of a root.
//!
//! `docs/roadmap/v0.0.3/m1/README.md`, "Harness roots and private
//! observation". Neither is a schema of the tool, a chapter of the
//! specification or a part of the manual: the one writer of a record is the
//! build of a harness executable, the one writer of a frame is the harness
//! profile of the runtime archive, and the one reader of a frame is the
//! conformance harness. The layout of both is in the documentation of
//! `vibra-nexus-bridge`, beside the descriptor's.
//!
//! A decoder reads the bytes its encoder writes and no others: after the
//! closed schema, the decoded value is written again and compared.

use vibra_diagnostics::{ByteSpan, DiagnosticCode, Level};
use vibra_ir::arena::tree::{Node, Tree, TypeRow};
use vibra_ir::authority::{
    GrantToken, HostCompletion, HostContext, HostFault, HostRequest, Issued,
    NarrowRequest, Narrowed, Receipt,
};
use vibra_ir::external::CompilerIntrinsic;
use vibra_ir::external::host::TestWorldOp;
use vibra_ir::{SourceOrigin, Trap, Value};
use vibra_syntax::{
    FieldSchema, IntegerSuffix, RecordSchema, Schema, Slot, TypedNode, VariantSchema,
    canonical_string, span_record,
};

use crate::exit::RuntimeEnding;

const RECORD_FORMAT: &str = "@rootRecord.v1";
const FRAME_FORMAT: &str = "@rootFrame.v4";

/// What every root record starts with, of whatever version: the bytes that
/// tell it from a launch record.
const RECORD_TAG: &[u8] = b"{format = @rootRecord.";

/// The most bytes of a root record: those of a launch record.
pub const MAX_ROOT_RECORD_BYTES: usize = crate::launch_data::MAX_RECORD_BYTES;

/// The most tests of one test table.
pub const MAX_TESTS: usize = 1 << 16;

/// Which root of a harness an object holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RootKind {
    /// A checked expression: a function without parameters whose result, of
    /// any type, is the observation.
    Expression,
    /// A test table: the functions of the selected tests of a workspace, in
    /// discovery order, each run in a context of its own, whose reports are
    /// the observation.
    Test,
}

impl RootKind {
    /// Every root, in the order of the layout.
    pub const ALL: [Self; 2] = [Self::Expression, Self::Test];

    /// The atom of the root in a record and in a frame.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Expression => "@expression",
            Self::Test => "@test",
        }
    }

    fn from_atom(atom: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|root| root.as_atom() == atom)
    }
}

/// The record a harness object holds in the record field of its descriptor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootRecord {
    /// The root the entry function of the object is.
    pub root: RootKind,
    /// The test table of a test root: the function of each test, in
    /// discovery order, at least one and at most [`MAX_TESTS`]. Empty for an
    /// expression root, whose root is the entry function.
    pub tests: Vec<u32>,
}

fn u32_list(values: &[u32]) -> String {
    let values = values
        .iter()
        .map(|value| number(value, "u32"))
        .collect::<Vec<_>>();
    format!("[{}]", values.join(" "))
}

/// Writes a root record.
#[must_use]
pub fn encode_record(record: &RootRecord) -> String {
    let mut out = format!("{{format = {RECORD_FORMAT}");
    field(&mut out, "root", record.root.as_atom());
    if record.root == RootKind::Test {
        field(&mut out, "tests", &u32_list(&record.tests));
    }
    out.push('}');
    out
}

/// Reads a list of `u32`s: of the table of a record or of a frame.
fn read_u32_list(
    node: &TypedNode,
    name: &'static str,
) -> Result<Vec<u32>, &'static str> {
    node.as_list()
        .ok_or(name)?
        .iter()
        .map(|value| {
            value
                .as_integer()
                .and_then(|value| u32::try_from(value).ok())
                .ok_or(name)
        })
        .collect()
}

/// Whether `tests` is a test table: at least one test, at most
/// [`MAX_TESTS`], and no function twice.
fn is_table(tests: &[u32]) -> bool {
    let distinct = tests.iter().collect::<std::collections::BTreeSet<_>>();
    !tests.is_empty() && tests.len() <= MAX_TESTS && distinct.len() == tests.len()
}

/// Whether `bytes` are those of a root record of some version, and so of no
/// launch record: a harness then reads them as a root record or refuses them,
/// and never launches them.
#[must_use]
pub fn is_root_record(bytes: &[u8]) -> bool {
    bytes.starts_with(RECORD_TAG)
}

/// Reads the bytes [`encode_record`] writes, and no others.
///
/// # Errors
///
/// The field or the bound that rejects the bytes.
pub fn decode_record(bytes: &[u8]) -> Result<RootRecord, &'static str> {
    if bytes.len() > MAX_ROOT_RECORD_BYTES {
        return Err("size");
    }
    let schema = Schema::new(
        RECORD_FORMAT,
        vec![
            FieldSchema::required("root", Slot::Atom(None)),
            FieldSchema::optional(
                "tests",
                Slot::list(Slot::Integer(IntegerSuffix::U32)),
            ),
        ],
    );
    let (document, diagnostics) =
        vibra_syntax::decode(&schema, None, bytes).into_parts();
    let document = document
        .filter(|_| diagnostics.is_empty())
        .ok_or("record")?;
    let root = document
        .root()
        .get("root")
        .and_then(TypedNode::as_atom)
        .and_then(RootKind::from_atom)
        .ok_or("root")?;
    let tests = match (root, document.root().get("tests")) {
        (RootKind::Expression, None) => Vec::new(),
        (RootKind::Test, Some(tests)) => Some(read_u32_list(tests, "tests")?)
            .filter(|tests| is_table(tests))
            .ok_or("tests")?,
        _ => return Err("tests"),
    };
    let record = RootRecord { root, tests };
    if encode_record(&record).as_bytes() != bytes {
        return Err("canonical spelling");
    }
    Ok(record)
}

/// How the run of a root ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RootEnding {
    /// The root returned: the frame has its payload.
    Returned,
    /// A defect trap: no payload.
    Trap,
    /// Memory exhaustion, the host event: no payload.
    MemoryExhausted,
}

impl RootEnding {
    /// Every ending, in the order of the layout.
    pub const ALL: [Self; 3] = [Self::Returned, Self::Trap, Self::MemoryExhausted];

    /// The atom of the ending in a frame.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Returned => "@returned",
            Self::Trap => "@trap",
            Self::MemoryExhausted => "@memoryExhausted",
        }
    }

    /// The status of a harness process whose root ended so: zero for a root
    /// that returned, and for the two others the fixed statuses an executable
    /// has for them (`docs/spec/06-runtime.md`, "Entry outcome").
    #[must_use]
    pub const fn status(self) -> i32 {
        match self {
            Self::Returned => 0,
            Self::Trap => RuntimeEnding::DefectTrap.status(),
            Self::MemoryExhausted => RuntimeEnding::MemoryExhausted.status(),
        }
    }
}

/// One diagnostic of a frame: what a comparison needs of it, and no text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameDiagnostic {
    /// The code.
    pub code: DiagnosticCode,
    /// The level, which is the registry's for the code.
    pub level: Level,
    /// The source origin, when the runtime knows the failing operation.
    pub origin: Option<SourceOrigin>,
}

impl FrameDiagnostic {
    /// A conflicting directory fixture at its await.
    #[must_use]
    pub const fn conflict(origin: SourceOrigin) -> Self {
        let code = DiagnosticCode::TestConflictingFixture;
        Self {
            code,
            level: code.level(),
            origin: Some(origin),
        }
    }

    /// The diagnostic of the defect trap `trap` at `origin`.
    #[must_use]
    pub const fn trap(trap: Trap, origin: Option<SourceOrigin>) -> Self {
        let code = trap.code();
        Self {
            code,
            level: code.level(),
            origin,
        }
    }

    /// The originless diagnostic of a test's work limit.
    #[must_use]
    pub const fn reductions() -> Self {
        let code = DiagnosticCode::ToolLimitExceeded;
        Self {
            code,
            level: code.level(),
            origin: None,
        }
    }

    /// The diagnostic of memory exhaustion, which has no location.
    #[must_use]
    pub const fn memory_exhausted() -> Self {
        let code = DiagnosticCode::RuntimeMemoryExhausted;
        Self {
            code,
            level: code.level(),
            origin: None,
        }
    }
}

/// What the context of a root counted until the root ended and its result was
/// dropped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RootCounters {
    /// How often the root yielded to the scheduler.
    pub yields: u64,
    /// The most frames the context held.
    pub peak_frames: u64,
    /// The tail transfers.
    pub tail_transfers: u64,
    /// The most bytes the context held.
    pub peak_live: u64,
    /// The bytes the context holds after the run.
    pub live: u64,
    /// The bytes the module values keep after the run and the bytes of the
    /// type nodes the context interned, which it holds until it ends: all a
    /// run may leave.
    pub retained: u64,
}

/// One host dispatch of a root, as a frame lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameDispatch {
    /// The registry symbol of the operation.
    pub symbol: String,
    /// The invocation ordinal.
    pub invocation: u64,
    /// The room of the reply.
    pub room: u64,
}

/// The frame of one run of a root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// The root that ran.
    pub root: RootKind,
    /// How it ended. A test table has no context of its own and always
    /// returns: each of its tests ends in its report.
    pub ending: RootEnding,
    /// The diagnostics of the run: none for a root that returned, and the one
    /// of the ending otherwise.
    pub diagnostics: Vec<FrameDiagnostic>,
    /// The counters: zero for a test table, whose reports have those of each
    /// test.
    pub counters: RootCounters,
    /// The host dispatches, in order: none for a test table.
    pub dispatches: Vec<FrameDispatch>,
    /// The payload: for an expression root that returned, the structural tree
    /// of its result. A root that did not return has none, and neither has a
    /// test table.
    pub payload: Option<Tree>,
    /// The type nodes the context interned that the descriptor leaves of the
    /// payload reach, in index order, each after its components: what a
    /// reader that holds the type table of the program needs beside it to
    /// name the type of every leaf. None without a payload.
    pub types: Vec<TypeRow>,
    /// The reports of a test table, which an expression root has not.
    pub tests: Option<TestTable>,
}

/// How one test of a test table ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TestEnding {
    /// The directory fixture conflicts at the reported await.
    Invalid,
    /// The body returned: no diagnostic and no failure.
    Passed,
    /// An assertion did not hold: its failure, and no diagnostic.
    Failed,
    /// A defect trap: its diagnostic.
    Trap,
    /// Memory exhaustion, the host event: its diagnostic.
    MemoryExhausted,
    /// This item reached testReductions.
    Reductions,
}

impl TestEnding {
    /// Every ending, in the order of the layout.
    pub const ALL: [Self; 6] = [
        Self::Invalid,
        Self::Passed,
        Self::Failed,
        Self::Trap,
        Self::MemoryExhausted,
        Self::Reductions,
    ];

    /// The atom of the ending in a report.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Reductions => "@reductions",
            Self::Invalid => "@invalid",
            Self::Passed => "@passed",
            Self::Failed => "@failed",
            Self::Trap => "@trap",
            Self::MemoryExhausted => "@memoryExhausted",
        }
    }
}

/// The assertion that ended a test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameFailure {
    /// The row: `assert.true`, `assert.false` or `assert.equal`.
    pub row: CompilerIntrinsic,
    /// Where the assertion was called, when the runtime knows it.
    pub origin: Option<SourceOrigin>,
    /// The structural trees of the two operands of `assert.equal`, expected
    /// first, which the reader renders at the checked operand type. The two
    /// other rows have none.
    pub operands: Option<(Tree, Tree)>,
    /// The type nodes the context of the test interned that the descriptor
    /// leaves of the operands reach, in index order, each after its
    /// components: what the reader needs beside the program's table to name
    /// the type of every leaf. None without operands.
    pub types: Vec<TypeRow>,
}

/// The assertion rows, the only ones whose failure ends a test.
const ASSERTIONS: [CompilerIntrinsic; 3] = [
    CompilerIntrinsic::AssertTrue,
    CompilerIntrinsic::AssertFalse,
    CompilerIntrinsic::AssertEqual,
];

/// Inputs shared by value across a table. The driver and broker are always fresh.
#[derive(Clone, Debug, Default)]
pub struct TestInput {
    /// The case's initial resources.
    pub world: crate::world::HostWorld,
    /// The runner's identity for audit values. Absent for standalone probes.
    pub header: Option<crate::trace::TraceHeader>,
}

impl TestInput {
    /// Run one test, recording submissions independently of completed events.
    ///
    /// # Errors
    /// Failure to issue the sealed root, or the executor's error.
    pub fn run<E>(
        &self,
        issue: impl FnOnce(&mut crate::broker::Context<'_>) -> Result<GrantToken, HostFault>,
        error: impl FnOnce(String) -> E,
        execute: impl FnOnce(&mut dyn HostContext, GrantToken) -> Result<TestReport, E>,
    ) -> Result<TestReport, E> {
        use crate::world::{DRIVER_VERSION, WORLD_FORMAT, WorldDriver};
        let mut driver = WorldDriver::new(&self.world);
        let header = self
            .header
            .clone()
            .unwrap_or_else(|| crate::trace::TraceHeader {
                revision: String::new(),
                target: None,
                library: crate::trace::StdlibIdentity {
                    package: "std".into(),
                    version: DRIVER_VERSION.into(),
                },
            });
        let mut broker = crate::broker::Context::for_world(&mut driver, header);
        let token = match issue(&mut broker) {
            Ok(token) => token,
            Err(fault) => {
                return Err(error(format!("cannot issue the test root: {fault:?}")));
            }
        };
        let mut submissions = Vec::new();
        let mut commits = Vec::new();
        let mut report = execute(
            &mut crate::launch::Recording {
                host: &mut broker,
                dispatches: &mut submissions,
                commits: Some(&mut commits),
            },
            token,
        )?;
        // Refusals before delivery have no receipt. Check committed calls
        // independently, retaining every submission in the frame.
        let events = &broker.trace().events;
        if events.len() != commits.len() || !events.iter().zip(commits).all(|(event, call)| {
            matches!(event, crate::trace::Event::Host(e) if e.op == call.op && e.invocation == call.invocation)
        }) {
            return Err(error("test commits and completed events differ".into()));
        }
        report.dispatches = submissions
            .into_iter()
            .map(|d| FrameDispatch {
                symbol: d.op.symbol().into(),
                invocation: d.invocation,
                room: d.room,
            })
            .collect();
        if !broker.trace().events.is_empty() {
            let mut trace = broker.trace().clone();
            trace.bind_driver(crate::driver::DriverIdentity {
                provider: WORLD_FORMAT.into(),
                version: DRIVER_VERSION.into(),
            });
            report.trace = Some(trace);
        }
        Ok(report)
    }
}

/// The report of one test of a test table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestReport {
    /// How the test ended.
    pub ending: TestEnding,
    /// The diagnostic of a trap or of memory exhaustion, and none otherwise.
    pub diagnostics: Vec<FrameDiagnostic>,
    /// What the context of the test counted.
    pub counters: RootCounters,
    /// The broker trace when the test reached the host.
    pub trace: Option<crate::trace::AuditTrace>,
    /// The host dispatches of the test, in order.
    pub dispatches: Vec<FrameDispatch>,
    /// The failure of a test that failed, and none otherwise.
    pub failure: Option<FrameFailure>,
}

/// What a test table reports: the table it ran, which is the record's, and
/// one report for each of its tests, in its order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestTable {
    /// The function of each test, as the record names it.
    pub table: Vec<u32>,
    /// The report of each test.
    pub reports: Vec<TestReport>,
}

/// Writes `name: value` after a space, so that no field is spelled where its
/// value is formatted.
fn field(out: &mut String, name: &str, value: &str) {
    out.push(' ');
    out.push_str(name);
    out.push_str(" = ");
    out.push_str(value);
}

fn number(value: impl std::fmt::Display, suffix: &str) -> String {
    format!("{value}{suffix}")
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        for nibble in [byte >> 4, byte & 0x0f] {
            out.push(char::from(
                DIGITS.get(usize::from(nibble)).copied().unwrap_or(b'0'),
            ));
        }
    }
    out
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digit = |byte: u8| match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    };
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    bytes
        .chunks(2)
        .map(|pair| match pair {
            [high, low] => Some(digit(*high)? << 4 | digit(*low)?),
            _ => None,
        })
        .collect()
}

fn write_node(out: &mut String, node: &Node) {
    out.push_str("{node =");
    let kind = |out: &mut String, kind: &u8| field(out, "kind", &number(kind, "u8"));
    match node {
        Node::Scalar { class, bits } => {
            out.push_str(" @scalar");
            field(out, "class", &number(class, "u8"));
            field(out, "bits", &number(bits, "u64"));
        }
        Node::Object {
            kind: code,
            variant,
            cells,
        } => {
            out.push_str(" @object");
            kind(out, code);
            field(out, "variant", &number(variant, "u32"));
            field(out, "first", &number(cells.start, "u64"));
            field(out, "count", &number(cells.len(), "u64"));
        }
        Node::Text { kind: code, text } => {
            out.push_str(" @text");
            kind(out, code);
            field(out, "text", &canonical_string(text));
        }
        Node::Bytes { kind: code, bytes } => {
            out.push_str(" @bytes");
            kind(out, code);
            field(out, "bytes", &canonical_string(&hex(bytes)));
        }
        Node::Opaque { kind: code } => {
            out.push_str(" @opaque");
            kind(out, code);
        }
        Node::Type { index } => {
            out.push_str(" @type");
            field(out, "index", &number(index, "u32"));
        }
    }
    out.push('}');
}

/// Writes `items` as a list, each as `write` writes it.
fn list_of<T>(items: &[T], write: impl Fn(&mut String, &T)) -> String {
    let mut out = String::from("[");
    for (index, item) in items.iter().enumerate() {
        if index != 0 {
            out.push(' ');
        }
        write(&mut out, item);
    }
    out.push(']');
    out
}

fn diagnostics_text(diagnostics: &[FrameDiagnostic]) -> String {
    list_of(diagnostics, |out, diagnostic| {
        out.push_str("{code = ");
        out.push_str(diagnostic.code.as_atom());
        field(out, "level", diagnostic.level.as_atom());
        if let Some(origin) = &diagnostic.origin {
            field(
                out,
                "origin",
                &span_record(origin.source_id(), origin.span()),
            );
        }
        out.push('}');
    })
}

fn counters_text(counters: &RootCounters) -> String {
    let RootCounters {
        yields,
        peak_frames,
        tail_transfers,
        peak_live,
        live,
        retained,
    } = counters;
    format!(
        "{{yields = {yields}u64 peakFrames = {peak_frames}u64 tailTransfers = \
         {tail_transfers}u64 peakLive = {peak_live}u64 live = {live}u64 retained = \
         {retained}u64}}"
    )
}

fn dispatches_text(dispatches: &[FrameDispatch]) -> String {
    list_of(dispatches, |out, dispatch| {
        out.push_str("{op = ");
        out.push_str(&canonical_string(&dispatch.symbol));
        field(out, "invocation", &number(dispatch.invocation, "u64"));
        field(out, "room", &number(dispatch.room, "u64"));
        out.push('}');
    })
}

fn tree_text(tree: &Tree) -> String {
    list_of(tree.nodes(), write_node)
}

fn types_text(rows: &[TypeRow]) -> String {
    list_of(rows, |out, row| {
        out.push_str("{index = ");
        out.push_str(&number(row.index, "u32"));
        field(out, "form", &number(row.form, "u32"));
        field(out, "head", &number(row.head, "u32"));
        field(out, "components", &u32_list(&row.components));
        out.push('}');
    })
}

fn failure_text(failure: &FrameFailure) -> String {
    let mut out = String::from("{row = ");
    out.push_str(&canonical_string(&failure.row.symbol()));
    if let Some(origin) = &failure.origin {
        field(
            &mut out,
            "origin",
            &span_record(origin.source_id(), origin.span()),
        );
    }
    if let Some((expected, actual)) = &failure.operands {
        field(&mut out, "expected", &tree_text(expected));
        field(&mut out, "actual", &tree_text(actual));
    }
    if !failure.types.is_empty() {
        field(&mut out, "types", &types_text(&failure.types));
    }
    out.push('}');
    out
}

fn report_text(out: &mut String, report: &TestReport) {
    out.push_str("{ending = ");
    out.push_str(report.ending.as_atom());
    field(out, "diagnostics", &diagnostics_text(&report.diagnostics));
    field(out, "counters", &counters_text(&report.counters));
    field(out, "dispatches", &dispatches_text(&report.dispatches));
    if let Some(trace) = &report.trace {
        field(
            out,
            "trace",
            &canonical_string(&crate::trace::encode(trace)),
        );
    }
    if let Some(failure) = &report.failure {
        field(out, "failure", &failure_text(failure));
    }
    out.push('}');
}

/// Writes a frame, on one line and without its line end.
#[must_use]
pub fn encode_frame(frame: &Frame) -> String {
    let mut out = format!("{{format = {FRAME_FORMAT}");
    field(&mut out, "root", frame.root.as_atom());
    field(&mut out, "ending", frame.ending.as_atom());
    field(
        &mut out,
        "diagnostics",
        &diagnostics_text(&frame.diagnostics),
    );
    field(&mut out, "counters", &counters_text(&frame.counters));
    field(&mut out, "dispatches", &dispatches_text(&frame.dispatches));
    if let Some(tree) = &frame.payload {
        field(&mut out, "payload", &tree_text(tree));
    }
    if !frame.types.is_empty() {
        field(&mut out, "types", &types_text(&frame.types));
    }
    if let Some(tests) = &frame.tests {
        field(&mut out, "table", &u32_list(&tests.table));
        field(&mut out, "reports", &list_of(&tests.reports, report_text));
    }
    out.push('}');
    out
}

fn frame_schema() -> Schema {
    let required = FieldSchema::required;
    let optional = FieldSchema::optional;
    let record = |fields| Slot::Record(RecordSchema::new(fields));
    let u8_slot = || Slot::Integer(IntegerSuffix::U8);
    let u64_slot = || Slot::Integer(IntegerSuffix::U64);
    let node = |atom: &'static str, mut fields: Vec<FieldSchema>| {
        fields.insert(0, required("node", Slot::AtomOf(vec![atom])));
        (atom, RecordSchema::new(fields))
    };
    let origin = || {
        record(vec![
            required("sourceId", Slot::Str(None)),
            required("start", u64_slot()),
            required("end", u64_slot()),
        ])
    };
    let diagnostics = || {
        Slot::list(record(vec![
            required("code", Slot::Atom(None)),
            required("level", Slot::Atom(None)),
            optional("origin", origin()),
        ]))
    };
    let counters = || {
        record(vec![
            required("yields", u64_slot()),
            required("peakFrames", u64_slot()),
            required("tailTransfers", u64_slot()),
            required("peakLive", u64_slot()),
            required("live", u64_slot()),
            required("retained", u64_slot()),
        ])
    };
    let dispatches = || {
        Slot::list(record(vec![
            required("op", Slot::Str(None)),
            required("invocation", u64_slot()),
            required("room", u64_slot()),
        ]))
    };
    let tree = || {
        Slot::list(Slot::Variant(VariantSchema::new(
            "node",
            vec![
                node(
                    "@scalar",
                    vec![required("class", u8_slot()), required("bits", u64_slot())],
                ),
                node(
                    "@object",
                    vec![
                        required("kind", u8_slot()),
                        required("variant", Slot::Integer(IntegerSuffix::U32)),
                        required("first", u64_slot()),
                        required("count", u64_slot()),
                    ],
                ),
                node(
                    "@text",
                    vec![
                        required("kind", u8_slot()),
                        required("text", Slot::Str(None)),
                    ],
                ),
                node(
                    "@bytes",
                    vec![
                        required("kind", u8_slot()),
                        required("bytes", Slot::Str(None)),
                    ],
                ),
                node("@opaque", vec![required("kind", u8_slot())]),
                node(
                    "@type",
                    vec![required("index", Slot::Integer(IntegerSuffix::U32))],
                ),
            ],
        )))
    };
    let types = || {
        Slot::list(record(vec![
            required("index", Slot::Integer(IntegerSuffix::U32)),
            required("form", Slot::Integer(IntegerSuffix::U32)),
            required("head", Slot::Integer(IntegerSuffix::U32)),
            required("components", Slot::list(Slot::Integer(IntegerSuffix::U32))),
        ]))
    };
    let failure = record(vec![
        required("row", Slot::Str(None)),
        optional("origin", origin()),
        optional("expected", tree()),
        optional("actual", tree()),
        optional("types", types()),
    ]);
    let report = record(vec![
        required("ending", Slot::Atom(None)),
        required("diagnostics", diagnostics()),
        required("counters", counters()),
        required("dispatches", dispatches()),
        optional("trace", Slot::Str(None)),
        optional("failure", failure),
    ]);
    Schema::new(
        FRAME_FORMAT,
        vec![
            required("root", Slot::Atom(None)),
            required("ending", Slot::Atom(None)),
            required("diagnostics", diagnostics()),
            required("counters", counters()),
            required("dispatches", dispatches()),
            optional("payload", tree()),
            optional("types", types()),
            optional("table", Slot::list(Slot::Integer(IntegerSuffix::U32))),
            optional("reports", Slot::list(report)),
        ],
    )
}

/// Why bytes are no frame: the field that rejects them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameError(pub &'static str);

impl std::fmt::Display for FrameError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "the frame is rejected at its {}", self.0)
    }
}

impl std::error::Error for FrameError {}

fn integer<T: TryFrom<i128>>(
    node: &TypedNode,
    name: &'static str,
) -> Result<T, FrameError> {
    node.get(name)
        .and_then(TypedNode::as_integer)
        .and_then(|value| T::try_from(value).ok())
        .ok_or(FrameError(name))
}

fn read_node(node: &TypedNode) -> Result<Node, FrameError> {
    let text = |name: &'static str| {
        node.get(name)
            .and_then(TypedNode::as_str)
            .ok_or(FrameError(name))
    };
    let tag = node
        .get("node")
        .and_then(TypedNode::as_atom)
        .ok_or(FrameError("node"))?;
    Ok(match tag {
        "@scalar" => Node::Scalar {
            class: integer(node, "class")?,
            bits: integer(node, "bits")?,
        },
        "@object" => {
            let first: usize = integer(node, "first")?;
            let count: usize = integer(node, "count")?;
            let end = first.checked_add(count).ok_or(FrameError("count"))?;
            Node::Object {
                kind: integer(node, "kind")?,
                variant: integer(node, "variant")?,
                cells: first..end,
            }
        }
        "@text" => Node::Text {
            kind: integer(node, "kind")?,
            text: text("text")?.to_owned(),
        },
        "@bytes" => Node::Bytes {
            kind: integer(node, "kind")?,
            bytes: unhex(text("bytes")?).ok_or(FrameError("bytes"))?,
        },
        "@opaque" => Node::Opaque {
            kind: integer(node, "kind")?,
        },
        "@type" => Node::Type {
            index: integer(node, "index")?,
        },
        _ => return Err(FrameError("node")),
    })
}

/// The tree the list `name` of `node` holds, when it has the field.
fn read_tree(node: &TypedNode, name: &'static str) -> Result<Option<Tree>, FrameError> {
    let Some(list) = node.get(name) else {
        return Ok(None);
    };
    let nodes = list
        .as_list()
        .ok_or(FrameError(name))?
        .iter()
        .map(read_node)
        .collect::<Result<Vec<_>, _>>()?;
    Tree::new(nodes).ok_or(FrameError(name)).map(Some)
}

/// The rows of the list `types` of `node`, and none without the field: in
/// index order, each naming no node at or after itself.
fn read_types(node: &TypedNode) -> Result<Vec<TypeRow>, FrameError> {
    let Some(rows) = node.get("types") else {
        return Ok(Vec::new());
    };
    let rows = rows
        .as_list()
        .ok_or(FrameError("types"))?
        .iter()
        .map(|row| {
            let components = row.get("components").ok_or(FrameError("components"))?;
            Ok(TypeRow {
                index: integer(row, "index")?,
                form: integer(row, "form")?,
                head: integer(row, "head")?,
                components: read_u32_list(components, "components")
                    .map_err(FrameError)?,
            })
        })
        .collect::<Result<Vec<_>, FrameError>>()?;
    let ordered = rows.windows(2).all(|pair| match pair {
        [before, after] => before.index < after.index,
        _ => true,
    });
    let grounded = rows
        .iter()
        .all(|row| row.components.iter().all(|below| *below < row.index));
    if ordered && grounded {
        Ok(rows)
    } else {
        Err(FrameError("types"))
    }
}

fn read_origin(node: &TypedNode) -> Result<Option<SourceOrigin>, FrameError> {
    let Some(origin) = node.get("origin") else {
        return Ok(None);
    };
    let source = origin
        .get("sourceId")
        .and_then(TypedNode::as_str)
        .filter(|source| !source.is_empty())
        .ok_or(FrameError("origin"))?;
    let start: usize = integer(origin, "start")?;
    let end: usize = integer(origin, "end")?;
    if end < start {
        return Err(FrameError("origin"));
    }
    Ok(Some(SourceOrigin::new(source, ByteSpan::new(start, end))))
}

fn read_diagnostic(node: &TypedNode) -> Result<FrameDiagnostic, FrameError> {
    let atom = |name: &'static str| {
        node.get(name)
            .and_then(TypedNode::as_atom)
            .ok_or(FrameError(name))
    };
    let code: DiagnosticCode = atom("code")?.parse().map_err(|_| FrameError("code"))?;
    let level = [Level::Error, Level::Warning]
        .into_iter()
        .find(|level| Some(level.as_atom()) == atom("level").ok())
        .filter(|level| *level == code.level())
        .ok_or(FrameError("level"))?;
    Ok(FrameDiagnostic {
        code,
        level,
        origin: read_origin(node)?,
    })
}

fn list<'n>(
    node: &'n TypedNode,
    name: &'static str,
) -> Result<&'n [TypedNode], FrameError> {
    node.get(name)
        .and_then(TypedNode::as_list)
        .ok_or(FrameError(name))
}

fn read_diagnostics(node: &TypedNode) -> Result<Vec<FrameDiagnostic>, FrameError> {
    list(node, "diagnostics")?
        .iter()
        .map(read_diagnostic)
        .collect()
}

fn read_counters(node: &TypedNode) -> Result<RootCounters, FrameError> {
    let counted = node.get("counters").ok_or(FrameError("counters"))?;
    Ok(RootCounters {
        yields: integer(counted, "yields")?,
        peak_frames: integer(counted, "peakFrames")?,
        tail_transfers: integer(counted, "tailTransfers")?,
        peak_live: integer(counted, "peakLive")?,
        live: integer(counted, "live")?,
        retained: integer(counted, "retained")?,
    })
}

fn read_dispatches(node: &TypedNode) -> Result<Vec<FrameDispatch>, FrameError> {
    list(node, "dispatches")?
        .iter()
        .map(|dispatch| {
            Ok(FrameDispatch {
                symbol: dispatch
                    .get("op")
                    .and_then(TypedNode::as_str)
                    .ok_or(FrameError("op"))?
                    .to_owned(),
                invocation: integer(dispatch, "invocation")?,
                room: integer(dispatch, "room")?,
            })
        })
        .collect()
}

/// Whether `diagnostics` are the one diagnostic of a run that ended in a
/// defect trap.
fn is_trap(diagnostics: &[FrameDiagnostic]) -> bool {
    matches!(diagnostics, [diagnostic] if Trap::ALL.iter().any(|trap| trap.code() == diagnostic.code))
}

/// Whether `diagnostics` are the one diagnostic of memory exhaustion.
fn is_exhaustion(diagnostics: &[FrameDiagnostic]) -> bool {
    matches!(diagnostics, [diagnostic] if *diagnostic == FrameDiagnostic::memory_exhausted())
}

fn read_failure(node: &TypedNode) -> Result<FrameFailure, FrameError> {
    let symbol = node
        .get("row")
        .and_then(TypedNode::as_str)
        .ok_or(FrameError("row"))?;
    let row = ASSERTIONS
        .into_iter()
        .find(|row| row.symbol() == symbol)
        .ok_or(FrameError("row"))?;
    let operands = match (read_tree(node, "expected")?, read_tree(node, "actual")?) {
        (Some(expected), Some(actual)) if row == CompilerIntrinsic::AssertEqual => {
            Some((expected, actual))
        }
        (None, None) if row != CompilerIntrinsic::AssertEqual => None,
        _ => return Err(FrameError("operands")),
    };
    let types = read_types(node)?;
    if operands.is_none() && !types.is_empty() {
        return Err(FrameError("types"));
    }
    Ok(FrameFailure {
        row,
        origin: read_origin(node)?,
        operands,
        types,
    })
}

fn read_report(node: &TypedNode) -> Result<TestReport, FrameError> {
    let ending = node
        .get("ending")
        .and_then(TypedNode::as_atom)
        .and_then(|atom| {
            TestEnding::ALL
                .into_iter()
                .find(|ending| ending.as_atom() == atom)
        })
        .ok_or(FrameError("ending"))?;
    let diagnostics = read_diagnostics(node)?;
    let failure = node.get("failure").map(read_failure).transpose()?;
    let agrees = match ending {
        TestEnding::Invalid => {
            matches!(diagnostics.as_slice(),[d] if d.code==DiagnosticCode::TestConflictingFixture && d.origin.is_some())
                && failure.is_none()
        }
        TestEnding::Passed => diagnostics.is_empty() && failure.is_none(),
        TestEnding::Failed => diagnostics.is_empty() && failure.is_some(),
        TestEnding::Trap => is_trap(&diagnostics) && failure.is_none(),
        TestEnding::Reductions => {
            diagnostics == [FrameDiagnostic::reductions()] && failure.is_none()
        }
        TestEnding::MemoryExhausted => is_exhaustion(&diagnostics) && failure.is_none(),
    };
    if !agrees {
        return Err(FrameError("report"));
    }
    let trace = node
        .get("trace")
        .map(|value| {
            let text = value.as_str().ok_or(FrameError("trace"))?;
            crate::trace::decode(None, text.as_bytes()).map_err(|_| FrameError("trace"))
        })
        .transpose()?;
    Ok(TestReport {
        trace,
        ending,
        diagnostics,
        counters: read_counters(node)?,
        dispatches: read_dispatches(node)?,
        failure,
    })
}

/// Reads the bytes [`encode_frame`] writes, and no others: one frame without
/// its line end, of this version, with no unknown field, whose trees are
/// trees, and whose parts agree.
///
/// - The type nodes stand only beside a payload or the operands of a failure,
///   in index order, and each names only nodes before it.
/// - An expression root that returned has its payload and no diagnostic. One
///   that did not has no payload and the one diagnostic of its ending: one of
///   the defect traps, or memory exhaustion, which has no origin. It has no
///   table.
/// - A test table returned, with no diagnostic, zero counters, no dispatch
///   and no payload, and has its table and one report for each of its tests.
///   A test that passed has neither diagnostic nor failure, one that failed
///   its failure and no diagnostic, and one that trapped or exhausted its
///   memory the one diagnostic of its ending. The failure of `assert.equal`
///   has the trees of both operands, and that of another assertion none.
///
/// # Errors
///
/// The field that rejects the bytes.
pub fn decode_frame(bytes: &[u8]) -> Result<Frame, FrameError> {
    let (document, diagnostics) =
        vibra_syntax::decode(&frame_schema(), None, bytes).into_parts();
    let document = document
        .filter(|_| diagnostics.is_empty())
        .ok_or(FrameError("record"))?;
    let root = document.root();
    let atom = |name: &'static str| {
        root.get(name)
            .and_then(TypedNode::as_atom)
            .ok_or(FrameError(name))
    };
    let kind = RootKind::from_atom(atom("root")?).ok_or(FrameError("root"))?;
    let ending = RootEnding::ALL
        .into_iter()
        .find(|ending| Some(ending.as_atom()) == atom("ending").ok())
        .ok_or(FrameError("ending"))?;
    let diagnostics = read_diagnostics(root)?;
    let counters = read_counters(root)?;
    let dispatches = read_dispatches(root)?;
    let payload = read_tree(root, "payload")?;
    let types = read_types(root)?;
    if payload.is_none() && !types.is_empty() {
        return Err(FrameError("types"));
    }
    let tests = match (root.get("table"), root.get("reports")) {
        (None, None) => None,
        (Some(table), Some(reports)) => {
            let table = read_u32_list(table, "table").map_err(FrameError)?;
            let reports = reports
                .as_list()
                .ok_or(FrameError("reports"))?
                .iter()
                .map(read_report)
                .collect::<Result<Vec<_>, _>>()?;
            Some(TestTable { table, reports })
        }
        _ => return Err(FrameError("reports")),
    };
    let rejected = match kind {
        RootKind::Expression if tests.is_some() => Some("reports"),
        RootKind::Expression => match (ending, diagnostics.as_slice(), &payload) {
            (RootEnding::Returned, [], Some(_)) => None,
            (RootEnding::Returned, [], None) | (_, _, Some(_)) => Some("payload"),
            (RootEnding::Trap, diagnostics, None) if is_trap(diagnostics) => None,
            (RootEnding::MemoryExhausted, diagnostics, None)
                if is_exhaustion(diagnostics) =>
            {
                None
            }
            _ => Some("diagnostics"),
        },
        RootKind::Test => match &tests {
            None => Some("reports"),
            Some(_) if payload.is_some() => Some("payload"),
            Some(_)
                if ending != RootEnding::Returned
                    || !diagnostics.is_empty()
                    || counters != RootCounters::default()
                    || !dispatches.is_empty() =>
            {
                Some("ending")
            }
            Some(TestTable { table, .. }) if !is_table(table) => Some("table"),
            Some(TestTable { table, reports }) if reports.len() != table.len() => {
                Some("reports")
            }
            Some(_) => None,
        },
    };
    if let Some(rejected) = rejected {
        return Err(FrameError(rejected));
    }
    let frame = Frame {
        root: kind,
        ending,
        diagnostics,
        counters,
        dispatches,
        payload,
        types,
        tests,
    };
    if encode_frame(&frame).as_bytes() != bytes {
        return Err(FrameError("canonical spelling"));
    }
    Ok(frame)
}

/// The host of a root: it refuses every request, so a root that makes one
/// traps, and it holds nothing a request could reach.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoHost;

impl NoHost {
    fn refuse<T>() -> Result<T, HostFault> {
        Err(HostFault::InvalidHostValue(
            "a harness root has no host".to_owned(),
        ))
    }
}

impl HostContext for NoHost {
    fn host(&mut self, _: HostRequest<'_>) -> Result<HostCompletion, HostFault> {
        Self::refuse()
    }

    fn commit(&mut self, _: Receipt) -> Result<(), HostFault> {
        Self::refuse()
    }

    fn narrow(&mut self, _: NarrowRequest<'_>) -> Result<Narrowed, HostFault> {
        Self::refuse()
    }

    fn test_world(
        &mut self,
        _: TestWorldOp,
        _: GrantToken,
        _: &[Value],
        _: u64,
    ) -> Result<Issued, HostFault> {
        Self::refuse()
    }
}
