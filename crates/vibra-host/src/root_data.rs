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
use vibra_ir::arena::tree::{Node, Tree};
use vibra_ir::authority::{
    GrantToken, HostCompletion, HostContext, HostFault, HostRequest, Issued,
    NarrowRequest, Narrowed, Receipt,
};
use vibra_ir::external::host::TestWorldOp;
use vibra_ir::{SourceOrigin, Trap, Value};
use vibra_syntax::{
    FieldSchema, IntegerSuffix, RecordSchema, Schema, Slot, TypedNode, VariantSchema,
    canonical_string, span_record,
};

const RECORD_FORMAT: &str = "@rootRecord.v1";
const FRAME_FORMAT: &str = "@rootFrame.v1";

/// What every root record starts with, of whatever version: the bytes that
/// tell it from a launch record.
const RECORD_TAG: &[u8] = b"{format: @rootRecord.";

/// The most bytes of a root record.
pub const MAX_ROOT_RECORD_BYTES: usize = 256;

/// Which root of a harness an object holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RootKind {
    /// A checked expression: a function without parameters whose result, of
    /// any type, is the observation.
    Expression,
}

impl RootKind {
    /// Every root, in the order of the layout.
    pub const ALL: [Self; 1] = [Self::Expression];

    /// The atom of the root in a record and in a frame.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Expression => "@expression",
        }
    }

    fn from_atom(atom: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|root| root.as_atom() == atom)
    }
}

/// The record a harness object holds in the record field of its descriptor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RootRecord {
    /// The root the entry function of the object is.
    pub root: RootKind,
}

/// Writes a root record.
#[must_use]
pub fn encode_record(record: &RootRecord) -> String {
    format!(
        "{{format: {RECORD_FORMAT} root: {}}}",
        record.root.as_atom()
    )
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
        vec![FieldSchema::required("root", Slot::Atom(None))],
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
    let record = RootRecord { root };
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
            Self::Trap => 1001,
            Self::MemoryExhausted => 1002,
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
    /// The bytes the module values keep after the run, which is all a run
    /// may leave.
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
    /// How it ended.
    pub ending: RootEnding,
    /// The diagnostics of the run: none for a root that returned, and the one
    /// of the ending otherwise.
    pub diagnostics: Vec<FrameDiagnostic>,
    /// The counters.
    pub counters: RootCounters,
    /// The host dispatches, in order.
    pub dispatches: Vec<FrameDispatch>,
    /// The payload: for an expression root that returned, the structural tree
    /// of its result. A root that did not return has none.
    pub payload: Option<Tree>,
}

/// Writes `name: value` after a space, so that no field is spelled where its
/// value is formatted.
fn field(out: &mut String, name: &str, value: &str) {
    out.push(' ');
    out.push_str(name);
    out.push_str(": ");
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
    out.push_str("{node:");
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
    }
    out.push('}');
}

/// Writes a frame, on one line and without its line end.
#[must_use]
pub fn encode_frame(frame: &Frame) -> String {
    let mut out = format!("{{format: {FRAME_FORMAT}");
    field(&mut out, "root", frame.root.as_atom());
    field(&mut out, "ending", frame.ending.as_atom());
    let mut diagnostics = String::from("[");
    for (index, diagnostic) in frame.diagnostics.iter().enumerate() {
        if index != 0 {
            diagnostics.push(' ');
        }
        diagnostics.push_str("{code: ");
        diagnostics.push_str(diagnostic.code.as_atom());
        field(&mut diagnostics, "level", diagnostic.level.as_atom());
        if let Some(origin) = &diagnostic.origin {
            let record = span_record(origin.source_id(), origin.span());
            field(&mut diagnostics, "origin", &record);
        }
        diagnostics.push('}');
    }
    diagnostics.push(']');
    field(&mut out, "diagnostics", &diagnostics);
    let RootCounters {
        yields,
        peak_frames,
        tail_transfers,
        peak_live,
        live,
        retained,
    } = frame.counters;
    let counters = format!(
        "{{yields: {yields}u64 peakFrames: {peak_frames}u64 tailTransfers: \
         {tail_transfers}u64 peakLive: {peak_live}u64 live: {live}u64 retained: \
         {retained}u64}}"
    );
    field(&mut out, "counters", &counters);
    let mut dispatches = String::from("[");
    for (index, dispatch) in frame.dispatches.iter().enumerate() {
        if index != 0 {
            dispatches.push(' ');
        }
        dispatches.push_str("{op: ");
        dispatches.push_str(&canonical_string(&dispatch.symbol));
        field(
            &mut dispatches,
            "invocation",
            &number(dispatch.invocation, "u64"),
        );
        field(&mut dispatches, "room", &number(dispatch.room, "u64"));
        dispatches.push('}');
    }
    dispatches.push(']');
    field(&mut out, "dispatches", &dispatches);
    if let Some(tree) = &frame.payload {
        let mut payload = String::from("[");
        for (index, node) in tree.nodes().iter().enumerate() {
            if index != 0 {
                payload.push(' ');
            }
            write_node(&mut payload, node);
        }
        payload.push(']');
        field(&mut out, "payload", &payload);
    }
    out.push('}');
    out
}

fn frame_schema() -> Schema {
    let required = FieldSchema::required;
    let record = |fields| Slot::Record(RecordSchema::new(fields));
    let u8_slot = || Slot::Integer(IntegerSuffix::U8);
    let u64_slot = || Slot::Integer(IntegerSuffix::U64);
    let node = |atom: &'static str, mut fields: Vec<FieldSchema>| {
        fields.insert(0, required("node", Slot::AtomOf(vec![atom])));
        (atom, RecordSchema::new(fields))
    };
    let origin = record(vec![
        required("sourceId", Slot::Str(None)),
        required("start", u64_slot()),
        required("end", u64_slot()),
    ]);
    Schema::new(
        FRAME_FORMAT,
        vec![
            required("root", Slot::Atom(None)),
            required("ending", Slot::Atom(None)),
            required(
                "diagnostics",
                Slot::list(record(vec![
                    required("code", Slot::Atom(None)),
                    required("level", Slot::Atom(None)),
                    FieldSchema::optional("origin", origin),
                ])),
            ),
            required(
                "counters",
                record(vec![
                    required("yields", u64_slot()),
                    required("peakFrames", u64_slot()),
                    required("tailTransfers", u64_slot()),
                    required("peakLive", u64_slot()),
                    required("live", u64_slot()),
                    required("retained", u64_slot()),
                ]),
            ),
            required(
                "dispatches",
                Slot::list(record(vec![
                    required("op", Slot::Str(None)),
                    required("invocation", u64_slot()),
                    required("room", u64_slot()),
                ])),
            ),
            FieldSchema::optional(
                "payload",
                Slot::list(Slot::Variant(VariantSchema::new(
                    "node",
                    vec![
                        node(
                            "@scalar",
                            vec![
                                required("class", u8_slot()),
                                required("bits", u64_slot()),
                            ],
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
                    ],
                ))),
            ),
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
        _ => return Err(FrameError("node")),
    })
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
    let origin = match node.get("origin") {
        None => None,
        Some(origin) => {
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
            Some(SourceOrigin::new(source, ByteSpan::new(start, end)))
        }
    };
    Ok(FrameDiagnostic {
        code,
        level,
        origin,
    })
}

/// Reads the bytes [`encode_frame`] writes, and no others: one frame without
/// its line end, of this version, with no unknown field, whose payload is a
/// tree, and whose parts agree. A root that returned has its payload and no
/// diagnostic. A root that did not has no payload and the one diagnostic of
/// its ending: one of the two defect traps, or memory exhaustion, which has no
/// origin.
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
    let list = |name: &'static str| {
        root.get(name)
            .and_then(TypedNode::as_list)
            .ok_or(FrameError(name))
    };
    let kind = RootKind::from_atom(atom("root")?).ok_or(FrameError("root"))?;
    let ending = RootEnding::ALL
        .into_iter()
        .find(|ending| Some(ending.as_atom()) == atom("ending").ok())
        .ok_or(FrameError("ending"))?;
    let diagnostics = list("diagnostics")?
        .iter()
        .map(read_diagnostic)
        .collect::<Result<Vec<_>, _>>()?;
    let counted = root.get("counters").ok_or(FrameError("counters"))?;
    let counters = RootCounters {
        yields: integer(counted, "yields")?,
        peak_frames: integer(counted, "peakFrames")?,
        tail_transfers: integer(counted, "tailTransfers")?,
        peak_live: integer(counted, "peakLive")?,
        live: integer(counted, "live")?,
        retained: integer(counted, "retained")?,
    };
    let dispatches = list("dispatches")?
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
        .collect::<Result<Vec<_>, FrameError>>()?;
    let payload = match root.get("payload") {
        None => None,
        Some(payload) => {
            let nodes = payload
                .as_list()
                .ok_or(FrameError("payload"))?
                .iter()
                .map(read_node)
                .collect::<Result<Vec<_>, _>>()?;
            Some(Tree::new(nodes).ok_or(FrameError("payload"))?)
        }
    };
    let rejected = match (ending, diagnostics.as_slice(), &payload) {
        (RootEnding::Returned, [], Some(_)) => None,
        (RootEnding::Returned, [], None) | (_, _, Some(_)) => Some("payload"),
        (RootEnding::Trap, [diagnostic], None)
            if Trap::ALL.iter().any(|trap| trap.code() == diagnostic.code) =>
        {
            None
        }
        (RootEnding::MemoryExhausted, [diagnostic], None)
            if *diagnostic == FrameDiagnostic::memory_exhausted() =>
        {
            None
        }
        _ => Some("diagnostics"),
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
