//! The private launch record embedded in an executable. Recipes are strings
//! so their exact bytes can be checked before any policy is interpreted.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use vibra_diagnostics::ByteSpan;
use vibra_ir::external::host::HostInterface;
use vibra_ir::{EntityRef, Row, SourceOrigin, is_identity};
use vibra_syntax::{
    FieldSchema, IntegerSuffix, RecordSchema, Schema, Slot, TypedNode, TypedValue,
    canonical_string, is_identifier, is_reserved_word, span_record,
};

use crate::launch::LaunchInputs;
use crate::policy::sha256;
use crate::recipe::{self, BindingPlan, Leaf, LeafName};
use crate::startup::{EntryLeaf, EntryShape};
use crate::trace::{INTERFACE_KIND, StdlibIdentity, TraceHeader};

const FORMAT: &str = "@launchRecord.v1";
const ORIGINS_FORMAT: &str = "@originTable.v1";

/// The target, identities and authority descriptions needed before startup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchRecord {
    /// Target name as an atom.
    pub target: String,
    /// The name value in the project file.
    pub target_origin: SourceOrigin,
    /// Workspace revision of the checked target.
    pub revision: String,
    /// Package anchoring the standard library's declarations.
    pub library: StdlibIdentity,
    /// The entry's written effects.
    pub row: Row,
    /// The target's static admission ceiling.
    pub ceiling: Row,
    /// One record per grant leaf, in the entry shape's parameter order.
    pub leaves: Vec<RecordedLeaf>,
}

/// The entry's description of a leaf together with its binding recipe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedLeaf {
    /// The full grant leaf atom.
    pub name: LeafName,
    /// Interface of the grant. The wire key is `operationInterface`
    /// because `interface` is a reserved word in VIBON.
    pub interface: HostInterface,
    /// Whether the grant may be absent.
    pub optional: bool,
    /// The exact canonical recipe bytes.
    pub recipe: String,
    /// The recipe identity the build recorded.
    pub recipe_identity: String,
}

impl From<&Leaf> for RecordedLeaf {
    fn from(leaf: &Leaf) -> Self {
        Self {
            name: leaf.name.clone(),
            interface: leaf.interface,
            optional: leaf.optional,
            recipe: recipe::recipe_bytes(
                leaf.provider,
                &leaf.resource,
                leaf.policy.as_ref(),
                &leaf.limits,
                &leaf.after,
            ),
            recipe_identity: leaf.recipe_identity.clone(),
        }
    }
}

impl LaunchRecord {
    /// Captures a checked target in parameter order, matching recipes by name.
    ///
    /// # Errors
    ///
    /// The dependencies prevent startup from reaching every leaf, or the
    /// bindings do not match the entry's names, interfaces and optionality.
    pub fn from_inputs(
        inputs: &LaunchInputs<'_>,
        target_origin: SourceOrigin,
    ) -> Result<Self, &'static str> {
        let order = inputs.plan.order();
        if order.len() != inputs.plan.leaves.len() {
            return Err("after");
        }
        let mut bindings = order
            .into_iter()
            .map(|leaf| (&leaf.name, leaf))
            .collect::<BTreeMap<_, _>>();
        if bindings.len() != inputs.plan.leaves.len()
            || bindings.len() != inputs.shape.leaves.len()
        {
            return Err("leaves");
        }
        let mut leaves = Vec::with_capacity(bindings.len());
        for parameter in &inputs.shape.leaves {
            let leaf = bindings.remove(&parameter.name).ok_or("name")?;
            if leaf.interface != parameter.interface
                || leaf.optional != parameter.optional
            {
                return Err("leaves");
            }
            leaves.push(RecordedLeaf::from(leaf));
        }
        Ok(Self {
            target: inputs.plan.target.clone(),
            target_origin,
            revision: inputs.header.revision.clone(),
            library: inputs.header.library.clone(),
            row: inputs.shape.row.clone(),
            ceiling: inputs.ceiling.clone(),
            leaves,
        })
    }

    /// The trace header of this target.
    #[must_use]
    pub fn header(&self) -> TraceHeader {
        TraceHeader {
            target: Some(self.target.clone()),
            revision: self.revision.clone(),
            library: self.library.clone(),
        }
    }
}

/// Writes a launch record in canonical schema order. Stored identities are
/// written verbatim so the reader checks exactly what the build supplied.
#[must_use]
pub fn encode(record: &LaunchRecord) -> String {
    let origin = &record.target_origin;
    let mut out = format!(
        "{{format = {FORMAT} target = {} targetOrigin = {} revision = {} library = {{package = {} version = {}}} row = ",
        record.target,
        span_record(origin.source_id(), origin.span()),
        canonical_string(&record.revision),
        canonical_string(&record.library.package),
        canonical_string(&record.library.version),
    );
    write_row(&mut out, &record.row);
    out.push_str(" ceiling = ");
    write_row(&mut out, &record.ceiling);
    out.push_str(" leaves = [");
    for (index, leaf) in record.leaves.iter().enumerate() {
        if index != 0 {
            out.push(' ');
        }
        let _ = write!(
            out,
            "{{name = {} operationInterface = {} optional = {} recipe = {} recipeIdentity = {}}}",
            leaf.name,
            leaf.interface.owner().path(),
            leaf.optional,
            canonical_string(&leaf.recipe),
            canonical_string(&leaf.recipe_identity),
        );
    }
    out.push_str("]}");
    out
}

fn write_row(out: &mut String, row: &Row) {
    out.push('[');
    for (index, root) in row.roots().iter().enumerate() {
        if index != 0 {
            out.push(' ');
        }
        let _ = write!(
            out,
            "{{path = @{} seed = {}}}",
            root.path(),
            canonical_string(root.seed())
        );
    }
    out.push(']');
}

/// Maximum size of the entire launch record, including the escaped recipes.
pub const MAX_RECORD_BYTES: usize = 1 << 20;
/// Maximum number of records in any of the three lists.
pub const MAX_LEAVES: usize = 1024;

const ENVELOPE_DEPTH: usize = 3;
const RECIPE_DEPTH: usize = 2 + 2 * crate::policy::MAX_DEPTH;
const MAX_STRUCTURE: usize = 131_072;

/// Maximum size of an encoded origin table.
pub const MAX_ORIGIN_BYTES: usize = 1 << 24;
/// Maximum number of rows of an origin table.
pub const MAX_ORIGINS: usize = 1 << 16;

/// What [`preflight`] lets a document hold.
struct Bounds {
    /// Nested compounds.
    depth: usize,
    /// Records of one list of an envelope; a recipe's lists have the
    /// bounds of the policy they belong to.
    records: Option<usize>,
    /// Structural bytes and token starts.
    structure: usize,
}

const ENVELOPE: Bounds = Bounds {
    depth: ENVELOPE_DEPTH,
    records: Some(MAX_LEAVES),
    structure: MAX_STRUCTURE,
};
const RECIPE: Bounds = Bounds {
    depth: RECIPE_DEPTH,
    records: None,
    structure: MAX_STRUCTURE,
};
// A canonical row has thirteen structural bytes, its separator included.
const ORIGINS: Bounds = Bounds {
    depth: ENVELOPE_DEPTH,
    records: Some(MAX_ORIGINS),
    structure: 16 * (MAX_ORIGINS + 1),
};

/// Admission distinguishes the launch envelope from a recipe that cannot
/// be interpreted under the broker's binding policy requirements.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordError {
    /// Invalid field or structural limit of the envelope.
    Field(&'static str),
    /// A named leaf violates an envelope constraint.
    Leaf(LeafName, &'static str),
    /// The recipe bytes passed the integrity check but did not decode.
    Recipe(LeafName),
}

use RecordError::Field;

// Count before asking the VIBON reader to allocate any nodes. A launch list
// contains only records, and its depth is always two. A recipe is a separate
// document: two outer records and up to two compounds per policy level.
// Count structural bytes too, so malformed input cannot use the entire byte
// budget for individual tokens. Quoted data never contributes to the counts.
fn preflight(bytes: &[u8], bounds: &Bounds) -> Result<(), RecordError> {
    let mut depth = 0usize;
    let mut records = 0;
    let mut budget = bounds.structure;
    let mut quoted = false;
    let mut iter = bytes.iter().copied();
    while let Some(byte) = iter.next() {
        if quoted {
            match byte {
                b'\\' => {
                    iter.next();
                }
                b'"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match byte {
            b'"' => quoted = true,
            b'[' | b'{' => {
                depth += 1;
                if depth > bounds.depth {
                    return Err(Field("nesting"));
                }
                if let Some(limit) = bounds.records {
                    if byte == b'[' {
                        records = 0;
                    } else if depth == ENVELOPE_DEPTH {
                        records += 1;
                        if records > limit {
                            return Err(Field("list length"));
                        }
                    }
                }
            }
            b']' | b'}' => depth = depth.checked_sub(1).ok_or(Field("record"))?,
            b' ' | b'=' | b'@' | b'.' => {}
            _ if byte.is_ascii_alphanumeric() => continue,
            _ => return Err(Field("record")),
        }
        budget = budget.checked_sub(1).ok_or(Field("structure"))?;
    }
    if quoted || depth != 0 {
        return Err(Field("record"));
    }
    Ok(())
}

fn origin_slot() -> Slot {
    let field = FieldSchema::required;
    Slot::Record(RecordSchema::new(vec![
        field("sourceId", Slot::Str(None)),
        field("start", Slot::Integer(IntegerSuffix::U64)),
        field("end", Slot::Integer(IntegerSuffix::U64)),
    ]))
}

fn schema() -> Schema {
    let field = FieldSchema::required;
    let record = |fields| Slot::Record(RecordSchema::new(fields));
    let row = Slot::list(record(vec![
        field("path", Slot::Atom(None)),
        field("seed", Slot::Str(None)),
    ]));
    Schema::new(
        FORMAT,
        vec![
            field("target", Slot::Atom(None)),
            field("targetOrigin", origin_slot()),
            field("revision", Slot::Str(None)),
            field(
                "library",
                record(vec![
                    field("package", Slot::Str(None)),
                    field("version", Slot::Str(None)),
                ]),
            ),
            field("row", row.clone()),
            field("ceiling", row),
            field(
                "leaves",
                Slot::list(record(vec![
                    field("name", Slot::Atom(None)),
                    field("operationInterface", Slot::Atom(None)),
                    field("optional", Slot::Bool),
                    field("recipe", Slot::Str(None)),
                    field("recipeIdentity", Slot::Str(None)),
                ])),
            ),
        ],
    )
}

fn text<'a>(node: &'a TypedNode, field: &'static str) -> Result<&'a str, RecordError> {
    node.get(field)
        .and_then(|n| n.as_str().or_else(|| n.as_atom()))
        .ok_or(Field(field))
}

fn list<'a>(
    node: &'a TypedNode,
    field: &'static str,
) -> Result<&'a [TypedNode], RecordError> {
    node.get(field)
        .and_then(TypedNode::as_list)
        .ok_or(Field(field))
}

/// Reads the span record `node`, which the field `place` holds.
fn read_origin(
    node: &TypedNode,
    place: &'static str,
) -> Result<SourceOrigin, RecordError> {
    let offset = |field| {
        node.get(field)
            .and_then(TypedNode::as_integer)
            .and_then(|i| usize::try_from(i).ok())
            .ok_or(Field(field))
    };
    let source = text(node, "sourceId")?;
    let start = offset("start")?;
    let end = offset("end")?;
    if source.is_empty() || end < start {
        return Err(Field(place));
    }
    Ok(SourceOrigin::new(source, ByteSpan::new(start, end)))
}

// A row may also contain user-defined operations. Their declaration
// anchors are not in the record, so only registry seeds can be recomputed.
fn read_row(nodes: &[TypedNode], library: &StdlibIdentity) -> Result<Row, RecordError> {
    let mut roots = Vec::with_capacity(nodes.len());
    for node in nodes {
        let path = text(node, "path")?;
        let seed = text(node, "seed")?;
        if let Some(interface) = HostInterface::by_owner_path(path)
            && library.seed(interface.module(), INTERFACE_KIND, interface.name())
                != seed
        {
            return Err(Field("seed"));
        }
        roots.push(
            EntityRef::new(path.trim_start_matches('@'), seed)
                .map_err(|_| Field("path"))?,
        );
    }
    Row::new(roots).map_err(|_| Field("row"))
}

fn read_leaves(nodes: &[TypedNode]) -> Result<Vec<RecordedLeaf>, RecordError> {
    let mut names = BTreeSet::new();
    let mut leaves = Vec::with_capacity(nodes.len());
    for node in nodes {
        let atom = text(node, "name")?;
        let name = LeafName::new(atom);
        let word = |part: &str| is_identifier(part) && !is_reserved_word(part);
        if !atom.trim_start_matches('@').split('.').all(word) || !names.insert(atom) {
            return Err(RecordError::Leaf(name, "name"));
        }
        let interface = HostInterface::by_owner_path(text(node, "operationInterface")?)
            .ok_or_else(|| RecordError::Leaf(name.clone(), "operationInterface"))?;
        let Some(TypedValue::Bool(optional)) =
            node.get("optional").map(TypedNode::value)
        else {
            return Err(RecordError::Leaf(name, "optional"));
        };
        let recipe = text(node, "recipe")?;
        let recipe_identity = text(node, "recipeIdentity")?;
        if recipe::identity_of_bytes(recipe.as_bytes()) != recipe_identity {
            return Err(RecordError::Leaf(name, "recipeIdentity"));
        }
        leaves.push(RecordedLeaf {
            name,
            interface,
            optional: *optional,
            recipe: recipe.into(),
            recipe_identity: recipe_identity.into(),
        });
    }
    Ok(leaves)
}

fn envelope(bytes: &[u8]) -> Result<LaunchRecord, RecordError> {
    if bytes.len() > MAX_RECORD_BYTES {
        return Err(Field("size"));
    }
    preflight(bytes, &ENVELOPE)?;
    let (document, diagnostics) =
        vibra_syntax::decode(&schema(), None, bytes).into_parts();
    let document = document
        .filter(|_| diagnostics.is_empty())
        .ok_or(Field("record"))?;
    let root = document.root();
    let target = text(root, "target")?;
    let word = target.trim_start_matches('@');
    if !is_identifier(word) || is_reserved_word(word) {
        return Err(Field("target"));
    }
    let revision = text(root, "revision")?;
    if !is_identity(revision) {
        return Err(Field("revision"));
    }
    let lib = root.get("library").ok_or(Field("library"))?;
    let library = StdlibIdentity {
        package: text(lib, "package")?.into(),
        version: text(lib, "version")?.into(),
    };
    if library.package != "std" || library.version.is_empty() {
        return Err(Field("library"));
    }
    let record = LaunchRecord {
        target: target.into(),
        target_origin: read_origin(
            root.get("targetOrigin").ok_or(Field("targetOrigin"))?,
            "targetOrigin",
        )?,
        revision: revision.into(),
        row: read_row(list(root, "row")?, &library)?,
        ceiling: read_row(list(root, "ceiling")?, &library)?,
        library,
        leaves: read_leaves(list(root, "leaves")?)?,
    };
    if encode(&record).as_bytes() != bytes {
        return Err(Field("canonical spelling"));
    }
    Ok(record)
}

/// Checks the complete envelope and every recipe identity before reading
/// any recipe. The project spans of the recipes are not embedded. Only the
/// target's name has a known project location. The shape retains parameter
/// order for descriptor admission. The plan follows [`BindingPlan::order`],
/// and the recorded order when that one does not reach every leaf.
///
/// The decoder holds the bytes to their spelling and the recipes to their
/// identities. Whether the parts make a plan that may start, the `after` lists
/// among them, is decided by [`crate::startup::admit`] and by nothing here.
///
/// # Errors
///
/// [`RecordError::Recipe`] identifies an undecodable recipe. All other
/// errors reject the launch record itself.
pub fn decode(
    bytes: &[u8],
) -> Result<(LaunchRecord, BindingPlan, EntryShape), RecordError> {
    let record = envelope(bytes)?;
    let mut plan = BindingPlan {
        target: record.target.clone(),
        leaves: Vec::with_capacity(record.leaves.len()),
    };
    let mut shape = EntryShape {
        row: record.row.clone(),
        leaves: Vec::with_capacity(record.leaves.len()),
    };
    for leaf in &record.leaves {
        let invalid = || RecordError::Recipe(leaf.name.clone());
        let bytes = leaf.recipe.as_bytes();
        preflight(bytes, &RECIPE).map_err(|_| invalid())?;
        let parts = recipe::decode(bytes).map_err(|_| invalid())?;
        plan.leaves.push(Leaf {
            name: leaf.name.clone(),
            interface: leaf.interface,
            optional: leaf.optional,
            provider: parts.provider,
            resource: parts.resource,
            policy: parts.policy,
            limits: parts.limits,
            after: parts.after,
            recipe_identity: leaf.recipe_identity.clone(),
            span: ByteSpan::new(0, 0),
        });
        shape.leaves.push(EntryLeaf {
            name: leaf.name.clone(),
            interface: leaf.interface,
            optional: leaf.optional,
        });
    }
    // A plan whose `after` names no leaf or closes a cycle has no order that
    // reaches every leaf. Its leaves stay as recorded, all of them, so that
    // startup admission sees the fault.
    let order = plan.order();
    if order.len() == plan.leaves.len() {
        plan.leaves = order.into_iter().cloned().collect();
    }
    Ok((record, plan, shape))
}

/// Writes an origin table: one span record per row, in the table's order,
/// because an instruction names a row by its position.
#[must_use]
pub fn encode_origins(origins: &[SourceOrigin]) -> String {
    let mut out = format!("{{format = {ORIGINS_FORMAT} origins = [");
    for (index, origin) in origins.iter().enumerate() {
        if index != 0 {
            out.push(' ');
        }
        out.push_str(&span_record(origin.source_id(), origin.span()));
    }
    out.push_str("]}");
    out
}

/// Reads the bytes [`encode_origins`] writes, and no others. A table has at
/// most [`MAX_ORIGIN_BYTES`] bytes and [`MAX_ORIGINS`] rows, both checked
/// before any row is read.
///
/// # Errors
///
/// The field or the bound that rejects the bytes. A row whose source id is
/// empty, or whose span ends before it starts, is no origin.
pub fn decode_origins(bytes: &[u8]) -> Result<Vec<SourceOrigin>, RecordError> {
    if bytes.len() > MAX_ORIGIN_BYTES {
        return Err(Field("size"));
    }
    preflight(bytes, &ORIGINS)?;
    if let Some(rows) = common_origins(bytes) {
        return Ok(rows);
    }
    general_origins(bytes)
}

fn general_origins(bytes: &[u8]) -> Result<Vec<SourceOrigin>, RecordError> {
    let schema = Schema::new(
        ORIGINS_FORMAT,
        vec![FieldSchema::required("origins", Slot::list(origin_slot()))],
    );
    let (document, diagnostics) =
        vibra_syntax::decode(&schema, None, bytes).into_parts();
    let document = document
        .filter(|_| diagnostics.is_empty())
        .ok_or(Field("record"))?;
    let origins = list(document.root(), "origins")?
        .iter()
        .map(|row| read_origin(row, "origins"))
        .collect::<Result<Vec<_>, _>>()?;
    if encode_origins(&origins).as_bytes() != bytes {
        return Err(Field("canonical spelling"));
    }
    Ok(origins)
}

// Called after byte, nesting, structure and row preflight.
// Reject anything outside the common ASCII subset to the complete reader.
fn common_origins(bytes: &[u8]) -> Option<Vec<SourceOrigin>> {
    let mut body = std::str::from_utf8(bytes)
        .ok()?
        .strip_prefix("{format = @originTable.v1 origins = [")?
        .strip_suffix("]}")?;
    let mut rows = Vec::new();
    while !body.is_empty() {
        if !rows.is_empty() {
            body = body.strip_prefix(' ')?;
        }
        let (source, tail) = body
            .strip_prefix("{sourceId = \"")?
            .split_once("\" start = ")?;
        if source.is_empty()
            || !source
                .bytes()
                .all(|c| c.is_ascii_graphic() && c != b'"' && c != b'\\')
        {
            return None;
        }
        let (start, tail) = tail.split_once("u64 end = ")?;
        let (end, rest) = tail.split_once("u64}")?;
        let start = start.parse::<usize>().ok()?;
        let end = end.parse::<usize>().ok()?;
        if start > end {
            return None;
        }
        rows.push(SourceOrigin::new(source, ByteSpan::new(start, end)));
        body = rest;
    }
    (encode_origins(&rows).as_bytes() == bytes).then_some(rows)
}

#[test]
fn direct_reader_matches_the_schema_and_falls_back_on_unusual_strings() {
    for source in [
        "a",
        "src/app/main.vib",
        "x]}@:",
        "a b",
        "a\\b",
        "a\"b",
        "\u{e9}",
    ] {
        let rows = [SourceOrigin::new(source, ByteSpan::new(0, 19))];
        let bytes = encode_origins(&rows).into_bytes();
        assert_eq!(decode_origins(&bytes), general_origins(&bytes));
        assert_eq!(
            common_origins(&bytes).is_some(),
            matches!(source, "a" | "src/app/main.vib" | "x]}@:")
        );
        for i in 0..bytes.len() {
            let mut changed = bytes.clone();
            if let Some(byte) = changed.get_mut(i) {
                *byte = b'0';
            }
            if preflight(&changed, &ORIGINS).is_ok() {
                assert_eq!(decode_origins(&changed), general_origins(&changed));
            }
        }
    }
}

/// The identity of the source-origin mapping: `sha256:` and the SHA-256 of
/// the origin table's bytes, as they are.
#[must_use]
pub fn origins_digest(bytes: &[u8]) -> String {
    sha256(bytes)
}
