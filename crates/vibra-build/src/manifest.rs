//! The `@build.v3` manifest of a pair: its writer and an independent reader.
//!
//! `docs/spec/04-programs-and-packages.md`, "Build products", defines the
//! record, its order, the relations between its fields, and the preimage of
//! every digest. [`assemble`] forms the manifest file of an executable from
//! records the driver already holds. [`read`] decodes a file through the typed
//! VIBON reader and holds it to the chapter, and [`verify`] holds a pair to
//! the target and the triple that were asked for.
//!
//! The reader takes nothing from the writer. It decodes the bytes it is given
//! under the closed schema, lays the decoded value out again and compares the
//! file with that layout, checks each relation from the decoded fields, and
//! hashes the executable itself. The writer ends by reading what it wrote, so
//! it returns no file that the reader refuses.
//!
//! Nothing here reads or writes a file. A refusal is a name:
//!
//! - the registered code of the schema reader's first fault, such as
//!   `@data.invalidShape`;
//! - `layout`, for a file that is not its canonical text laid out;
//! - the field of the first relation that does not hold: `triple`, `cpu`,
//!   `callingConvention`, `sources`, `dependencies`, `effects`, `symbols`,
//!   `declarations`, `entry`, `grants`, `bindings`, `inputs`, `outputs`,
//!   `artifactIdentity`, or `semanticIdentity`;
//! - `target`, `triple`, or `executable`, for a valid manifest of another
//!   target, triple, or executable;
//! - `portable`, `evidence`, or `platform`, for an input of the writer that is
//!   not the canonical bytes of its record.

use std::collections::BTreeSet;

use sha2::{Digest, Sha256};
use vibra_fmt::format_document;
use vibra_host::recipe;
use vibra_syntax::{
    FieldSchema, IntegerSuffix, RecordSchema, Schema, Slot, TypedDocument, TypedEntry,
    TypedNode, VariantSchema, canonical_string, decode, parse_data,
};

/// A value, or the name of what refuses it.
type Checked<T> = Result<T, &'static str>;

/// The refusal for a value that the schema admitted and that is not where the
/// schema puts it. No file causes it: it would be a defect of this module.
const RECORD: &str = "manifest";

/// The text that starts the hashed bytes of a semantic identity.
const SEMANTIC_TAG: &str = "vibraSemanticIdentityV2";

/// The text that starts the hashed bytes of a recipe identity.
const RECIPE_TAG: &str = "vibraRecipeIdentityV2";

/// The fields of `@buildIdentity.v2` after its format, in its order. The
/// manifest holds them in the same order, with `triple` after `target`.
const PORTABLE: [&str; 8] = [
    "toolchain",
    "revision",
    "target",
    "sources",
    "dependencies",
    "effects",
    "grants",
    "registry",
];

/// The lists sorted by one key of their records, each with that key.
const SORTED: [(&str, &str); 3] = [
    ("sources", "sourceId"),
    ("dependencies", "name"),
    ("effects", "path"),
];

/// The entry's closure.
const DECLARATIONS: &str = "evidence.declarations";

/// One row of the platform table of the chapter.
#[derive(Debug)]
struct Platform {
    triple: &'static str,
    executable: &'static str,
    cpu: &'static str,
    convention: &'static str,
}

/// The platform table of the chapter. No other triple is valid.
static PLATFORMS: [Platform; 3] = [
    Platform {
        triple: "x86_64-pc-windows-msvc",
        executable: "program.exe",
        cpu: "x86-64",
        convention: "windows_fastcall",
    },
    Platform {
        triple: "x86_64-unknown-linux-gnu",
        executable: "program",
        cpu: "x86-64",
        convention: "system_v",
    },
    Platform {
        triple: "aarch64-apple-darwin",
        executable: "program",
        cpu: "aarch64",
        convention: "apple_aarch64",
    },
];

/// The row of `triple`, which is refused when the table has none.
fn platform_of(triple: &str) -> Checked<&'static Platform> {
    let row = PLATFORMS.iter().find(|row| row.triple == triple);
    row.ok_or("triple")
}

// ---------------------------------------------------------------------------
// The schema.

fn required(name: &'static str, slot: Slot) -> FieldSchema {
    FieldSchema::required(name, slot)
}

fn optional(name: &'static str, slot: Slot) -> FieldSchema {
    FieldSchema::optional(name, slot)
}

fn record(fields: Vec<FieldSchema>) -> Slot {
    Slot::Record(RecordSchema::new(fields))
}

/// One case of a record selected by its `kind`.
fn case(kind: &'static str, rest: Vec<FieldSchema>) -> (&'static str, RecordSchema) {
    let mut all = vec![required("kind", Slot::AtomOf(vec![kind]))];
    all.extend(rest);
    (kind, RecordSchema::new(all))
}

fn by_kind(cases: Vec<(&'static str, RecordSchema)>) -> Slot {
    Slot::Variant(VariantSchema::new("kind", cases))
}

fn string() -> Slot {
    Slot::Str(None)
}

fn atom() -> Slot {
    Slot::Atom(None)
}

fn u32() -> Slot {
    Slot::Integer(IntegerSuffix::U32)
}

fn u64() -> Slot {
    Slot::Integer(IntegerSuffix::U64)
}

fn digest() -> Slot {
    Slot::Str(Some(digest_form))
}

fn line() -> Slot {
    Slot::Str(Some(line_form))
}

fn digest_form(text: &str) -> Option<&'static str> {
    let lower = |digit: u8| matches!(digit, b'0'..=b'9' | b'a'..=b'f');
    let digits = text.strip_prefix("sha256:").unwrap_or_default();
    let holds = digits.len() == 64 && digits.bytes().all(lower);
    (!holds).then_some("a digest is `sha256:` and 64 lower-case hex digits")
}

/// An implementation member or associated choice retains the name after
/// its block's digest, as in the index of chapter 05.
fn seed_form(text: &str) -> Option<&'static str> {
    let Some((block, name)) = text.split_once('.') else {
        return digest_form(text);
    };
    if !vibra_syntax::is_identifier(name) {
        return Some("expected a member identifier after the block identity");
    }
    digest_form(block)
}

fn line_form(text: &str) -> Option<&'static str> {
    let holds = !text.is_empty() && !text.contains(char::is_control);
    (!holds).then_some("the text is one non-empty line")
}

/// The version of a host registry: all a toolchain record states of it, and
/// what the registry of a build holds before its symbols.
fn registry_version() -> Vec<FieldSchema> {
    vec![required("major", u32()), required("minor", u32())]
}

/// The `@toolchain.v2` record of chapter 05.
fn toolchain() -> Slot {
    record(vec![
        required("format", Slot::AtomOf(vec!["@toolchain.v2"])),
        required("version", line()),
        required("grammar", line()),
        required("checker", line()),
        required("stdlib", digest()),
        required("drivers", line()),
        required("policy", line()),
        required("registry", record(registry_version())),
    ])
}

/// A grant binding of the chapter's "Targets", with its policy typed, so that
/// its canonical bytes are those its identity hashes.
fn grant() -> Slot {
    let source = || required("source", atom());
    let names = Slot::list(string());
    let resource = by_kind(vec![
        case("@fixedPath", vec![required("path", string())]),
        case("@argumentPath", vec![required("index", u64()), source()]),
        case("@variablePath", vec![required("name", string()), source()]),
        case("@variableSet", vec![required("names", names)]),
        case("@processStream", Vec::new()),
        case("@processArguments", Vec::new()),
        case("@systemClock", Vec::new()),
        case("@systemRandom", Vec::new()),
    ]);
    let limits = Slot::Record(RecordSchema::at_least_one(vec![
        optional("invocations", u64()),
        optional("inputBytes", u64()),
        optional("outputBytes", u64()),
    ]));
    record(vec![
        required("provider", atom()),
        required("resource", resource),
        optional("policy", policy()),
        optional("limits", limits),
        required("after", Slot::list(atom())),
    ])
}

/// The `@scopePolicy.v1` document of chapter 03, "The wire form".
fn policy() -> Slot {
    record(vec![
        required("format", Slot::AtomOf(vec!["@scopePolicy.v1"])),
        required("family", Slot::AtomOf(vec!["@filesystem"])),
        required("expression", Slot::Lazy(expression)),
    ])
}

fn expression() -> Slot {
    let items = || required("items", Slot::list(Slot::Lazy(expression)));
    let rule = |depths: Vec<&'static str>, actions: Vec<&'static str>| {
        vec![
            required("root", atom()),
            required("prefix", Slot::list(string())),
            required("depth", Slot::AtomOf(depths)),
            required("actions", Slot::list(Slot::AtomOf(actions))),
        ]
    };
    let mut file = rule(
        vec!["@children", "@tree"],
        vec!["@create", "@read", "@replace", "@stat"],
    );
    file.push(required("names", Slot::Lazy(names)));
    let depths = vec!["@self", "@children", "@tree"];
    let directory = rule(depths, vec!["@list", "@stat"]);
    by_kind(vec![
        case("@none", Vec::new()),
        case("@allOf", vec![items()]),
        case("@anyOf", vec![items()]),
        case("@fileRule", file),
        case("@directoryRule", directory),
    ])
}

fn names() -> Slot {
    let items = || required("items", Slot::list(Slot::Lazy(names)));
    by_kind(vec![
        case("@anyName", Vec::new()),
        case("@exact", vec![required("names", Slot::list(string()))]),
        case("@suffix", vec![required("value", string())]),
        case("@allOf", vec![items()]),
        case("@anyOf", vec![items()]),
    ])
}

/// The record of the chapter's "Target evidence".
fn evidence_record() -> Slot {
    let declaration = record(vec![
        required("path", atom()),
        required("seed", Slot::Str(Some(seed_form))),
        optional("claim", digest()),
        optional("witness", digest()),
    ]);
    let binding = record(vec![
        required("leaf", atom()),
        required("recipe", digest()),
        optional("policy", digest()),
    ]);
    let approval = record(vec![
        required("identity", digest()),
        required("state", Slot::AtomOf(vec!["@current", "@stale"])),
    ]);
    record(vec![
        required("entry", digest()),
        required("declarations", Slot::list(declaration)),
        required("bindings", Slot::list(binding)),
        optional("approval", approval),
    ])
}

/// The record of the chapter's "Platform provenance".
fn platform_record() -> Slot {
    let generator = record(vec![
        required("name", line()),
        required("version", line()),
        required("settings", Slot::dict(line(), line())),
    ]);
    let descriptor = record(vec![
        required("runtimeAbi", u32()),
        required("launchRecord", digest()),
        required("origins", digest()),
    ]);
    let archive = vec![
        required("profile", Slot::AtomOf(vec!["@system"])),
        required("digest", digest()),
    ];
    let input = by_kind(vec![
        case("@object", vec![required("digest", digest())]),
        case("@archive", archive),
        case("@library", vec![required("argument", line())]),
    ]);
    record(vec![
        required("cpu", line()),
        required("callingConvention", line()),
        required("generator", generator),
        required("descriptor", descriptor),
        required("sdk", line()),
        required("compiler", line()),
        required("linker", line()),
        required("options", Slot::list(line())),
        required("inputs", Slot::list(input)),
    ])
}

/// The fields of [`PORTABLE`], each with the type it has in both records.
fn portable_fields() -> Vec<FieldSchema> {
    let source = record(vec![
        required("sourceId", line()),
        required("digest", digest()),
    ]);
    let dependency = record(vec![
        required("name", line()),
        required("contentHash", digest()),
    ]);
    let effect = record(vec![required("path", atom()), required("seed", digest())]);
    let mut registry = registry_version();
    registry.push(required("symbols", Slot::list(line())));
    vec![
        required("toolchain", toolchain()),
        required("revision", digest()),
        required("target", atom()),
        required("sources", Slot::list(source)),
        required("dependencies", Slot::list(dependency)),
        required("effects", Slot::list(effect)),
        required("grants", Slot::dict(atom(), grant())),
        required("registry", record(registry)),
    ]
}

/// The closed schema of `@buildIdentity.v2`, the preimage of the semantic
/// identity.
fn identity_schema() -> Schema {
    Schema::new("@buildIdentity.v2", portable_fields())
}

/// The closed schema of `@build.v3`, its fields in the chapter's order.
fn manifest_schema() -> Schema {
    let output = record(vec![required("path", line()), required("digest", digest())]);
    let mut fields = Vec::new();
    for field in portable_fields() {
        let is_target = field.name() == "target";
        fields.push(field);
        if is_target {
            fields.push(required("triple", line()));
        }
    }
    fields.extend([
        required("evidence", evidence_record()),
        required("platform", platform_record()),
        required("outputs", Slot::list(output)),
        required("semanticIdentity", digest()),
        required("artifactIdentity", digest()),
    ]);
    Schema::new("@build.v3", fields)
}

// ---------------------------------------------------------------------------
// Bytes, digests, and decoded values.

/// `sha256:` and the SHA-256 of `bytes`, in lower-case hexadecimal digits.
fn sha256(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

/// The digest of `tag`, a zero byte, and `bytes`.
fn tagged(tag: &str, bytes: &[u8]) -> String {
    sha256(&[tag.as_bytes(), b"\0", bytes].concat())
}

/// Reads `bytes` under `schema`: the document, or the code of its first fault.
fn typed(schema: &Schema, bytes: &[u8]) -> Checked<TypedDocument> {
    let (document, diagnostics) = decode(schema, None, bytes).into_parts();
    match (document, diagnostics.first()) {
        (Some(document), _) => Ok(document),
        (None, Some(fault)) => Err(fault.code().as_atom()),
        (None, None) => Err(RECORD),
    }
}

/// The file of `canonical`: the text laid out, with its LF.
fn laid_out(canonical: &str) -> Checked<String> {
    format_document(&parse_data(None, canonical.as_bytes())).ok_or(RECORD)
}

/// Adds the field `name`, whose canonical bytes are `value`, to an open
/// record.
fn push_field(record: &mut String, name: &str, value: &str) {
    record.push(' ');
    record.push_str(name);
    record.push_str(" = ");
    record.push_str(value);
}

/// The value at `path`, field names joined by `.`.
fn at<'a>(mut node: &'a TypedNode, path: &str) -> Option<&'a TypedNode> {
    for name in path.split('.') {
        node = node.get(name)?;
    }
    Some(node)
}

/// The string or the atom at `path`.
fn text<'a>(node: &'a TypedNode, path: &str) -> Option<&'a str> {
    let value = at(node, path)?;
    value.as_str().or_else(|| value.as_atom())
}

/// The elements of the list at `path`.
fn items<'a>(node: &'a TypedNode, path: &str) -> Checked<&'a [TypedNode]> {
    at(node, path).and_then(TypedNode::as_list).ok_or(RECORD)
}

/// The field `key` of each record of the list at `path`.
fn keys<'a>(node: &'a TypedNode, path: &str, key: &str) -> Checked<Vec<&'a str>> {
    let list = items(node, path)?.iter();
    list.map(|item| text(item, key).ok_or(RECORD)).collect()
}

/// Whether `keys` ascend with no repeat. Text is compared by its UTF-8 bytes.
fn ascending<T: Ord>(keys: &[T]) -> bool {
    keys.is_sorted_by(|left, right| left < right)
}

/// Refuses with `field` what does not hold.
fn holds(relation: bool, field: &'static str) -> Checked<()> {
    if relation { Ok(()) } else { Err(field) }
}

/// Whether the link inputs are the object, the archive, and then libraries
/// only.
fn inputs_hold(kinds: &[&str]) -> bool {
    let ["@object", "@archive", libraries @ ..] = kinds else {
        return false;
    };
    libraries.iter().all(|kind| *kind == "@library")
}

// ---------------------------------------------------------------------------
// The reader.

/// A manifest that decoded under the schema of `@build.v3`, whose file is its
/// canonical text laid out, and whose relations hold.
#[derive(Debug)]
pub struct Manifest {
    /// The canonical bytes, which `document` was read from: the span of a
    /// value is the place of its own canonical bytes.
    canonical: String,
    document: TypedDocument,
}

impl Manifest {
    /// The canonical bytes: one line, with no trailing newline.
    #[must_use]
    pub fn canonical(&self) -> &str {
        &self.canonical
    }

    /// The string or the atom at `path`, field names joined by `.`, such as
    /// `platform.descriptor.origins`. An atom has its `@`.
    #[must_use]
    pub fn text(&self, path: &str) -> Option<&str> {
        text(self.document.root(), path)
    }

    /// The canonical bytes of the value at `path`, such as those of
    /// `registry`.
    #[must_use]
    pub fn slice(&self, path: &str) -> Option<&str> {
        self.part(path).ok()
    }

    /// Digest of the system archive immediately after the object.
    #[must_use]
    pub fn archive_digest(&self) -> Option<&str> {
        let inputs = items(self.document.root(), "platform.inputs").ok()?;
        text(inputs.get(1)?, "digest")
    }

    /// The canonical bytes of one value.
    fn bytes(&self, node: &TypedNode) -> Checked<&str> {
        node.span().text(&self.canonical).ok_or(RECORD)
    }

    fn part(&self, path: &str) -> Checked<&str> {
        self.bytes(at(self.document.root(), path).ok_or(RECORD)?)
    }

    fn need(&self, path: &str) -> Checked<&str> {
        self.text(path).ok_or(RECORD)
    }

    fn grants(&self) -> Checked<&[TypedEntry]> {
        let grants = at(self.document.root(), "grants");
        grants.and_then(TypedNode::as_entries).ok_or(RECORD)
    }

    /// The canonical `@buildIdentity.v2` record of this manifest's own fields.
    fn portable(&self) -> Checked<String> {
        let mut record = String::from("{format = @buildIdentity.v2");
        for name in PORTABLE {
            push_field(&mut record, name, self.part(name)?);
        }
        record.push('}');
        Ok(record)
    }

    /// Refuses the first relation of the chapter that does not hold, by its
    /// field.
    fn relations(&self) -> Checked<()> {
        let root = self.document.root();
        let platform = platform_of(self.need("triple")?)?;
        holds(self.need("platform.cpu")? == platform.cpu, "cpu")?;
        let convention = self.need("platform.callingConvention")?;
        holds(convention == platform.convention, "callingConvention")?;
        for (list, key) in SORTED {
            holds(ascending(&keys(root, list, key)?), list)?;
        }
        let symbols = items(root, "registry.symbols")?;
        let symbols = symbols.iter().map(TypedNode::as_str).collect::<Vec<_>>();
        holds(ascending(&symbols), "symbols")?;
        holds(self.declarations_hold()?, "declarations")?;
        holds(self.entry_is_listed()?, "entry")?;
        holds(self.grants_decode()?, "grants")?;
        holds(self.bindings_hold()?, "bindings")?;
        let kinds = keys(root, "platform.inputs", "kind")?;
        holds(inputs_hold(&kinds), "inputs")?;
        let [output] = items(root, "outputs")? else {
            return Err("outputs");
        };
        let path = text(output, "path");
        holds(path == Some(platform.executable), "outputs")?;
        let artifact = self.text("artifactIdentity");
        holds(text(output, "digest") == artifact, "artifactIdentity")?;
        let semantic = tagged(SEMANTIC_TAG, self.portable()?.as_bytes());
        let recorded = self.need("semanticIdentity")?;
        holds(recorded == semantic, "semanticIdentity")
    }

    /// The declarations ascend by path and then by identity, and no identity
    /// repeats.
    fn declarations_hold(&self) -> Checked<bool> {
        let root = self.document.root();
        let paths = keys(root, DECLARATIONS, "path")?;
        let seeds = keys(root, DECLARATIONS, "seed")?;
        let pairs = paths.iter().zip(&seeds).collect::<Vec<_>>();
        let distinct = seeds.iter().collect::<BTreeSet<_>>();
        Ok(ascending(&pairs) && distinct.len() == seeds.len())
    }

    /// The entry is the identity of exactly one listed declaration.
    fn entry_is_listed(&self) -> Checked<bool> {
        let entry = self.need("evidence.entry")?;
        let seeds = keys(self.document.root(), DECLARATIONS, "seed")?;
        Ok(seeds.iter().filter(|seed| **seed == entry).count() == 1)
    }

    /// Each grant is a canonical recipe with its policy normalized: the
    /// decoder of the launch path reads the exact bytes its identity covers.
    fn grants_decode(&self) -> Checked<bool> {
        for grant in self.grants()? {
            let bytes = self.bytes(grant.value())?;
            if recipe::decode(bytes.as_bytes()).is_err() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The bindings are those of `grants`, one per key and in the order of the
    /// keys, with the identities each binding hashes to.
    fn bindings_hold(&self) -> Checked<bool> {
        let grants = self.grants()?;
        let bindings = items(self.document.root(), "evidence.bindings")?;
        if grants.len() != bindings.len() {
            return Ok(false);
        }
        for (grant, binding) in grants.iter().zip(bindings) {
            let bytes = self.bytes(grant.value())?;
            let identity = tagged(RECIPE_TAG, bytes.as_bytes());
            let policy = match grant.value().get("policy") {
                Some(policy) => Some(sha256(self.bytes(policy)?.as_bytes())),
                None => None,
            };
            let same = grant.key().as_atom() == text(binding, "leaf")
                && text(binding, "recipe") == Some(identity.as_str())
                && text(binding, "policy") == policy.as_deref();
            if !same {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// Reads a manifest file: the schema, the canonical file layout, and then the
/// relations of the chapter.
///
/// # Errors
///
/// The code of the schema reader's first fault, `layout` for a file that is not
/// its canonical text laid out with its LF, or the field of the first relation
/// that does not hold.
pub fn read(file: &[u8]) -> Result<Manifest, &'static str> {
    let schema = manifest_schema();
    let canonical = typed(&schema, file)?.canonical_bytes();
    if laid_out(&canonical)?.as_bytes() != file {
        return Err("layout");
    }
    let document = typed(&schema, canonical.as_bytes())?;
    let manifest = Manifest {
        canonical,
        document,
    };
    manifest.relations()?;
    Ok(manifest)
}

/// Reads a pair: the manifest file as [`read`] does, then its target and its
/// triple against those asked for, then the executable against its artifact
/// identity. `target` is the atom of the binary, with its `@`.
///
/// Returns the canonical bytes of the manifest: one line, with no trailing
/// newline.
///
/// # Errors
///
/// What [`read`] refuses, `target` or `triple` for a valid manifest of another,
/// or `executable` for bytes the manifest does not name.
pub fn verify(
    file: &[u8],
    executable: &[u8],
    target: &str,
    triple: &str,
) -> Result<String, &'static str> {
    let manifest = read(file)?;
    verify_image(&manifest, executable, target, triple)?;
    Ok(manifest.canonical)
}

/// One validated parse for a publication slot. Files are always reopened,
/// compared byte for byte, and bound to the current image and requested target.
#[derive(Debug, Default)]
pub(crate) struct LastManifest(std::sync::Mutex<Option<(Vec<u8>, Manifest)>>);

impl LastManifest {
    pub(crate) fn verify(
        &self,
        file: &[u8],
        executable: &[u8],
        target: &str,
        triple: &str,
    ) -> Result<(), &'static str> {
        let mut slot = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((bytes, parsed)) = slot.as_ref()
            && bytes == file
        {
            return verify_image(parsed, executable, target, triple);
        }
        let parsed = read(file)?;
        verify_image(&parsed, executable, target, triple)?;
        *slot = Some((file.to_vec(), parsed));
        Ok(())
    }
}

fn verify_image(
    manifest: &Manifest,
    executable: &[u8],
    target: &str,
    triple: &str,
) -> Result<(), &'static str> {
    holds(manifest.text("target") == Some(target), "target")?;
    holds(manifest.text("triple") == Some(triple), "triple")?;
    let artifact = sha256(executable);
    let named = manifest.text("artifactIdentity");
    holds(named == Some(artifact.as_str()), "executable")
}

// ---------------------------------------------------------------------------
// The writer.

/// Whether `text` is the canonical bytes of a value of `slot`. The value is
/// read as the one field of a record whose format is never written.
fn is_canonical(slot: Slot, text: &str) -> bool {
    let schema = Schema::new("@part", vec![required("value", slot)]);
    let written = format!("{{format = @part value = {text}}}");
    let document = typed(&schema, written.as_bytes());
    document.is_ok_and(|document| document.canonical_bytes() == written)
}

/// The canonical bytes of the field `name` of the portable record `text`.
fn field_of<'a>(record: &TypedNode, text: &'a str, name: &str) -> Checked<&'a str> {
    let field = record.get(name).ok_or("portable")?;
    field.span().text(text).ok_or("portable")
}

/// Forms the manifest file of `executable`: the canonical `@build.v3` text
/// laid out, with its LF.
///
/// `portable` is the canonical `@buildIdentity.v2` text of the build and
/// `semantic_identity` its hash. `evidence` and `platform` are the canonical
/// bytes of those two records. The fields of `portable` are written as they
/// are, with `triple` after `target`, and the one output is the executable's
/// name on `triple` with the digest of `executable`.
///
/// The result was read back as [`verify`] reads it, so its relations hold.
///
/// # Errors
///
/// `triple` for a triple outside the platform table; `portable`, `evidence`, or
/// `platform` for an input that is not the canonical bytes of its record; or
/// what [`read`] refuses of the assembled record, such as `semanticIdentity`
/// for an identity that is not the hash of `portable`.
pub fn assemble(
    portable: &str,
    semantic_identity: &str,
    evidence: &str,
    platform: &str,
    triple: &str,
    executable: &[u8],
) -> Result<String, &'static str> {
    let row = platform_of(triple)?;
    let identity = typed(&identity_schema(), portable.as_bytes());
    let identity = identity.map_err(|_| "portable")?;
    holds(identity.canonical_bytes() == portable, "portable")?;
    holds(is_canonical(evidence_record(), evidence), "evidence")?;
    holds(is_canonical(platform_record(), platform), "platform")?;
    let root = identity.root();
    let artifact = canonical_string(&sha256(executable));
    let output = canonical_string(row.executable);
    let outputs = format!("[{{path = {output} digest = {artifact}}}]");
    let semantic = canonical_string(semantic_identity);
    let mut record = String::from("{format = @build.v3");
    for name in PORTABLE {
        push_field(&mut record, name, field_of(root, portable, name)?);
        if name == "target" {
            push_field(&mut record, "triple", &canonical_string(triple));
        }
    }
    push_field(&mut record, "evidence", evidence);
    push_field(&mut record, "platform", platform);
    push_field(&mut record, "outputs", &outputs);
    push_field(&mut record, "semanticIdentity", &semantic);
    push_field(&mut record, "artifactIdentity", &artifact);
    record.push('}');
    let file = laid_out(&record)?;
    let manifest = read(file.as_bytes())?;
    holds(manifest.canonical == record, RECORD)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    /// One fixed pair of the conformance fixtures, with the digests that were
    /// calculated outside this workspace.
    struct Vector {
        executable: &'static [u8],
        manifest: &'static [u8],
        executable_digest: &'static str,
        manifest_digest: &'static str,
        canonical_digest: &'static str,
        semantic_identity: &'static str,
    }

    /// The first generation, whose manifest chapter 04 shows.
    const FIRST: Vector = Vector {
        executable: include_bytes!(
            "../../vibra-conformance/tests/fixtures/build/first/program.exe"
        ),
        manifest: include_bytes!(
            "../../vibra-conformance/tests/fixtures/build/first/program.build.vibon"
        ),
        executable_digest: "sha256:c4eb738fc8fbb6120ed9e3e539dde0bfef83ed892ae22c5fad2da161fc050412",
        manifest_digest: "sha256:faf78a52b86056e08b1870f7baa6e6a9680117a2959cb0a01995d3647bc30149",
        canonical_digest: "sha256:4d3aa360e3900946e12e8b310f9807799179e6881fdcb9b5cbfd039786932bfc",
        semantic_identity: "sha256:122878e9e68e6c8d16916c51155843a820efbb2e59991fb23dd3d2810a7ab5b3",
    };

    /// A later generation of the same target and triple, with no approval.
    const SECOND: Vector = Vector {
        executable: include_bytes!(
            "../../vibra-conformance/tests/fixtures/build/second/program.exe"
        ),
        manifest: include_bytes!(
            "../../vibra-conformance/tests/fixtures/build/second/program.build.vibon"
        ),
        executable_digest: "sha256:8c894994dbdcfdaa1ecb01e12b4306f4ec28f337a8b14ef089ea5cbad99aed51",
        manifest_digest: "sha256:eb57edf8205b0d73d67d7eb66e5ac1ebcbe566cabbde9c1c125dc8b6e762c689",
        canonical_digest: "sha256:943c5e86cbf689a96c4ed4a8fc4ce08ce59fcb08c41dd21e25ea01c7678b629d",
        semantic_identity: "sha256:b4c9e40ce506e244819fea94a3014a26beb6678fe1483cdcd7abc32faa82ac72",
    };

    const TARGET: &str = "@hello";
    const TRIPLE: &str = "x86_64-pc-windows-msvc";
    const SHAPE: &str = "@data.invalidShape";
    const VALUE: &str = "@data.invalidValue";

    /// The inputs of the writer, as the records of a fixed pair give them.
    struct Inputs {
        portable: String,
        semantic: String,
        evidence: String,
        platform: String,
        triple: String,
        executable: Vec<u8>,
    }

    impl Inputs {
        fn of(vector: &Vector) -> Self {
            let manifest = read(vector.manifest).expect("the fixed manifest");
            let part = |path| manifest.slice(path).expect("a field").to_owned();
            Self {
                portable: manifest.portable().expect("the portable record"),
                semantic: vector.semantic_identity.to_owned(),
                evidence: part("evidence"),
                platform: part("platform"),
                triple: TRIPLE.to_owned(),
                executable: vector.executable.to_vec(),
            }
        }

        fn assemble(&self) -> Result<String, &'static str> {
            assemble(
                &self.portable,
                &self.semantic,
                &self.evidence,
                &self.platform,
                &self.triple,
                &self.executable,
            )
        }
    }

    /// `text` with its one occurrence of `from` replaced by `to`.
    fn edited(text: &str, from: &str, to: &str) -> String {
        assert_eq!(text.matches(from).count(), 1, "`{from}` occurs once");
        text.replace(from, to)
    }

    /// What the reader answers for the canonical text `text`, laid out.
    fn refusal(text: &str) -> Option<&'static str> {
        let file = laid_out(text).expect("a layout");
        read(file.as_bytes()).err()
    }

    /// What the reader answers for the first manifest beside `executable`.
    fn beside(executable: &[u8]) -> Result<String, &'static str> {
        verify(FIRST.manifest, executable, TARGET, TRIPLE)
    }

    /// The platform record of the first pair with the baseline of `row`.
    fn platform_for(platform: &str, row: &Platform) -> String {
        let cpu = format!("cpu = \"{}\"", row.cpu);
        let platform = edited(platform, "cpu = \"x86-64\"", &cpu);
        let convention = format!("\"{}\"", row.convention);
        edited(&platform, "\"windows_fastcall\"", &convention)
    }

    #[test]
    fn the_reader_accepts_each_fixed_pair() {
        for vector in [&FIRST, &SECOND] {
            let pair = verify(vector.manifest, vector.executable, TARGET, TRIPLE);
            let canonical = pair.expect("the fixed pair is valid");
            assert_eq!(sha256(canonical.as_bytes()), vector.canonical_digest);
            assert!(!canonical.contains('\n'));
            assert_eq!(sha256(vector.executable), vector.executable_digest);
        }
    }

    #[test]
    fn the_writer_gives_each_fixed_file() {
        for vector in [&FIRST, &SECOND] {
            let file = Inputs::of(vector).assemble().expect("a manifest");
            assert_eq!(file.as_bytes(), vector.manifest);
            assert_eq!(sha256(file.as_bytes()), vector.manifest_digest);
        }
    }

    #[test]
    fn the_portable_record_of_a_manifest_has_its_semantic_identity() {
        for vector in [&FIRST, &SECOND] {
            let portable = Inputs::of(vector).portable;
            let identity = tagged(SEMANTIC_TAG, portable.as_bytes());
            assert_eq!(identity, vector.semantic_identity);
            for absent in ["triple =", "evidence =", "platform =", "outputs ="] {
                assert!(!portable.contains(absent), "{absent}");
            }
        }
    }

    /// A platform is in `triple`, `platform`, and `outputs` only: the same
    /// portable record has one semantic identity on every triple.
    #[test]
    fn the_writer_names_the_executable_of_each_triple() {
        for row in &PLATFORMS {
            let mut inputs = Inputs::of(&FIRST);
            inputs.triple = row.triple.to_owned();
            inputs.platform = platform_for(&inputs.platform, row);
            let file = inputs.assemble().expect("a manifest");
            let manifest = read(file.as_bytes()).expect("a valid manifest");
            let path = format!("path = \"{}\"", row.executable);
            assert!(manifest.canonical().contains(&path), "{path}");
            assert_eq!(manifest.text("triple"), Some(row.triple));
            let semantic = manifest.text("semanticIdentity");
            assert_eq!(semantic, Some(FIRST.semantic_identity));
        }
    }

    #[test]
    fn the_writer_refuses_a_triple_that_is_not_that_of_its_platform() {
        let mut inputs = Inputs::of(&FIRST);
        inputs.triple = "x86_64-pc-windows-gnu".to_owned();
        assert_eq!(inputs.assemble(), Err("triple"));

        let mut inputs = Inputs::of(&FIRST);
        inputs.triple = "x86_64-unknown-linux-gnu".to_owned();
        assert_eq!(inputs.assemble(), Err("callingConvention"));

        let mut inputs = Inputs::of(&FIRST);
        inputs.triple = "aarch64-apple-darwin".to_owned();
        assert_eq!(inputs.assemble(), Err("cpu"));
    }

    #[test]
    fn the_writer_refuses_an_identity_of_another_portable_record() {
        let mut inputs = Inputs::of(&FIRST);
        inputs.semantic = SECOND.semantic_identity.to_owned();
        assert_eq!(inputs.assemble(), Err("semanticIdentity"));

        let mut inputs = Inputs::of(&FIRST);
        inputs.portable = Inputs::of(&SECOND).portable;
        assert_eq!(inputs.assemble(), Err("semanticIdentity"));

        let mut inputs = Inputs::of(&FIRST);
        inputs.semantic = "sha256:4368c09a".to_owned();
        assert_eq!(inputs.assemble(), Err(VALUE));
    }

    #[test]
    fn the_writer_refuses_an_input_that_is_not_canonical() {
        let mut inputs = Inputs::of(&FIRST);
        inputs.portable.push('\n');
        assert_eq!(inputs.assemble(), Err("portable"));

        let mut inputs = Inputs::of(&FIRST);
        let format = "@buildIdentity.v2";
        inputs.portable = edited(&inputs.portable, format, "@build.v3");
        assert_eq!(inputs.assemble(), Err("portable"));

        // The portable record depends on no triple.
        let mut inputs = Inputs::of(&FIRST);
        let triple = format!(" triple = \"{TRIPLE}\" sources = [");
        inputs.portable = edited(&inputs.portable, " sources = [", &triple);
        assert_eq!(inputs.assemble(), Err("portable"));

        let mut inputs = Inputs::of(&FIRST);
        inputs.evidence.push(' ');
        assert_eq!(inputs.assemble(), Err("evidence"));

        let mut inputs = Inputs::of(&FIRST);
        let host = "host = \"build01\" cpu = ";
        inputs.platform = edited(&inputs.platform, "cpu = ", host);
        assert_eq!(inputs.assemble(), Err("platform"));
    }

    #[test]
    fn the_writer_refuses_records_whose_relations_do_not_hold() {
        let mut inputs = Inputs::of(&FIRST);
        let leaf = "leaf = @notes";
        inputs.evidence = edited(&inputs.evidence, leaf, "leaf = @logs");
        assert_eq!(inputs.assemble(), Err("bindings"));

        let mut inputs = Inputs::of(&FIRST);
        let library = "inputs = [{kind = @library argument = \"ntdll.lib\"} ";
        inputs.platform = edited(&inputs.platform, "inputs = [", library);
        assert_eq!(inputs.assemble(), Err("inputs"));
    }

    #[test]
    fn the_manifest_names_the_executable_it_was_written_for() {
        let mut inputs = Inputs::of(&FIRST);
        inputs.executable = SECOND.executable.to_vec();
        let file = inputs.assemble().expect("a manifest");
        let first = verify(file.as_bytes(), FIRST.executable, TARGET, TRIPLE);
        assert_eq!(first, Err("executable"));
        let second = verify(file.as_bytes(), SECOND.executable, TARGET, TRIPLE);
        let canonical = second.expect("a valid pair");
        let artifact = format!("artifactIdentity = \"{}\"", SECOND.executable_digest);
        assert!(canonical.contains(&artifact));
    }

    #[test]
    fn cached_manifest_rechecks_bytes_target_and_executable() {
        let cache = super::LastManifest::default();
        let check = |file: &[u8], executable: &[u8], target: &str| {
            cache.verify(file, executable, target, TRIPLE)
        };
        assert_eq!(check(FIRST.manifest, FIRST.executable, TARGET), Ok(()));
        assert_eq!(
            check(FIRST.manifest, SECOND.executable, TARGET),
            Err("executable")
        );
        assert_eq!(
            check(FIRST.manifest, FIRST.executable, "@other"),
            Err("target")
        );
        assert!(check(b"{}", FIRST.executable, TARGET).is_err());
        assert_eq!(check(FIRST.manifest, FIRST.executable, TARGET), Ok(()));
    }

    #[test]
    fn a_changed_or_mixed_pair_is_refused() {
        let mut changed = FIRST.executable.to_vec();
        if let Some(byte) = changed.first_mut() {
            *byte ^= 1;
        }
        assert_eq!(beside(&changed), Err("executable"));
        assert_eq!(beside(SECOND.executable), Err("executable"));
        assert_eq!(beside(&[]), Err("executable"));
        assert!(beside(FIRST.executable).is_ok());
    }

    #[test]
    fn a_pair_of_another_target_or_triple_is_refused() {
        let other = verify(FIRST.manifest, FIRST.executable, "@other", TRIPLE);
        assert_eq!(other, Err("target"));
        // The target is an atom, with its `@`.
        let bare = verify(FIRST.manifest, FIRST.executable, "hello", TRIPLE);
        assert_eq!(bare, Err("target"));
        let linux = "x86_64-unknown-linux-gnu";
        let other = verify(FIRST.manifest, FIRST.executable, TARGET, linux);
        assert_eq!(other, Err("triple"));
    }

    #[test]
    fn the_reader_refuses_a_file_that_is_not_the_canonical_layout() {
        let manifest = read(FIRST.manifest).expect("the fixed manifest");
        let file = std::str::from_utf8(FIRST.manifest).expect("UTF-8");
        let line = manifest.canonical();
        let unended = file.trim_end();
        let blank = format!("{file}\n");
        let indented = edited(file, "\n  revision =", "\n    revision =");
        // Written order is layout and not value: the value is the same.
        let grammar = "    grammar = \"sourceV2\"\n";
        let checker = "    checker = \"staticV2\"\n";
        let written = format!("{grammar}{checker}");
        let moved = edited(file, &written, &format!("{checker}{grammar}"));
        let files: [&str; 5] = [line, unended, &blank, &indented, &moved];
        for file in files {
            assert_eq!(read(file.as_bytes()).err(), Some("layout"), "{file}");
        }
    }

    #[test]
    fn the_reader_answers_the_code_of_a_schema_fault() {
        let manifest = read(FIRST.manifest).expect("the fixed manifest");
        let canonical = manifest.canonical();
        for (from, to, code) in [
            // Another major is another format, whatever its fields.
            ("@build.v3", "@build.v2", VALUE),
            ("@build.v3", "@build.v4", VALUE),
            ("@build.v3", "@buildIdentity.v2", VALUE),
            // The record has no field for a host, nor any other.
            ("cpu = ", "host = \"build01\" cpu = ", SHAPE),
            ("dependencies = [] ", "", SHAPE),
            ("dependencies = []", "dependencies = [=]", SHAPE),
            ("28u32", "28u64", VALUE),
            ("state = @current", "state = @unchecked", VALUE),
            ("profile = @system", "profile = @harness", VALUE),
            ("sdk = \"10.0.22621.0\"", "sdk = \"\"", VALUE),
        ] {
            let refused = refusal(&edited(canonical, from, to));
            assert_eq!(refused, Some(code), "{to}");
        }
        let target = "target = @hello ";
        let twice = edited(canonical, target, &target.repeat(2));
        assert_eq!(refusal(&twice), Some("@data.duplicateField"));
        let keyed = edited(canonical, " @out = {provider", " @notes = {provider");
        assert_eq!(refusal(&keyed), Some("@data.duplicateKey"));
        assert_eq!(refusal(canonical), None);
    }

    #[test]
    fn the_reader_names_each_broken_relation() {
        let manifest = read(FIRST.manifest).expect("the fixed manifest");
        let canonical = manifest.canonical();
        let zeros = format!("\"sha256:{}\"", "0".repeat(64));
        let source = format!("sources = [{{sourceId = \"src/z\" digest = {zeros}}} ");
        let dependencies = format!(
            "dependencies = [{{name = \"b\" contentHash = {zeros}}} \
             {{name = \"a\" contentHash = {zeros}}}]"
        );
        let swapped = "symbols = [\"io.stdoutText\" \"fs.readText\"]";
        let repeated = "symbols = [\"fs.readText\" \"fs.readText\"]";
        let symbols = "symbols = [\"fs.readText\" \"io.stdoutText\"]";
        let entry = "entry = \"sha256:213e3a01";
        let policy = "policy = \"sha256:58c11444";
        let listed = format!("{{path = \"program.build.vibon\" digest = {zeros}}}");
        let itself = format!("outputs = [{listed} ");
        let artifact = format!("artifactIdentity = \"{}\"", FIRST.executable_digest);
        let foreign = format!("artifactIdentity = \"{}\"", SECOND.executable_digest);
        for (from, to, field) in [
            ("x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu", "triple"),
            ("cpu = \"x86-64\"", "cpu = \"native\"", "cpu"),
            ("windows_fastcall", "system_v", "callingConvention"),
            ("sources = [", source.as_str(), "sources"),
            ("dependencies = []", dependencies.as_str(), "dependencies"),
            (
                "effects = [{path = @std.fs.",
                "effects = [{path = @std.zed.",
                "effects",
            ),
            (symbols, swapped, "symbols"),
            (symbols, repeated, "symbols"),
            ("path = @hello.main.Note.", "path = @z.", "declarations"),
            (entry, "entry = \"sha256:213e3a02", "entry"),
            // A policy that is not in its normal form is no recipe.
            ("actions = [@read]", "actions = [@read @read]", "grants"),
            ("leaf = @notes", "leaf = @zed", "bindings"),
            ("leaf = @notes", "leaf = @logs", "bindings"),
            (policy, "policy = \"sha256:58c11445", "bindings"),
            (
                "inputs = [",
                "inputs = [{kind = @library argument = \"ntdll.lib\"} ",
                "inputs",
            ),
            // The manifest is no output of its own, and a path is a name alone.
            ("outputs = [", itself.as_str(), "outputs"),
            ("\"program.exe\"", "\"program\"", "outputs"),
            ("\"program.exe\"", "\"out/program.exe\"", "outputs"),
            (artifact.as_str(), foreign.as_str(), "artifactIdentity"),
            (
                FIRST.semantic_identity,
                SECOND.semantic_identity,
                "semanticIdentity",
            ),
            ("target = @hello", "target = @other", "semanticIdentity"),
        ] {
            let refused = refusal(&edited(canonical, from, to));
            assert_eq!(refused, Some(field), "{to}");
        }
    }

    /// Two manifests can name the same executable bytes: a changed pin that
    /// moved no byte of the output moves the manifest alone.
    #[test]
    fn a_changed_pin_moves_the_manifest_and_neither_identity() {
        let manifest = read(FIRST.manifest).expect("the fixed manifest");
        let pinned = " linker = \"14.43.34808\"";
        let moved = " linker = \"14.44.35207\"";
        let changed = edited(manifest.canonical(), pinned, moved);
        let file = laid_out(&changed).expect("a layout");
        let pair = verify(file.as_bytes(), FIRST.executable, TARGET, TRIPLE);
        assert_eq!(pair.as_deref(), Ok(changed.as_str()));
        let changed = read(file.as_bytes()).expect("a valid manifest");
        assert_ne!(changed.canonical(), manifest.canonical());
        for identity in ["semanticIdentity", "artifactIdentity"] {
            assert_eq!(changed.text(identity), manifest.text(identity));
        }
    }
}
