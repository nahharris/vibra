//! The `@build.v3` manifest on two fixed pairs.
//!
//! `docs/spec/04-programs-and-packages.md`, "Build products", defines the
//! record, its order, its relations, and the preimage of every digest. The
//! pairs are under `tests/fixtures/build`: `first` and `second` are two
//! generations of one target and triple, whose executables are short texts. No
//! toolchain wrote them. Their digests were calculated outside this workspace
//! and are constants here, and each is recomputed below from its stated
//! preimage.
//!
//! The reader here is the schema reader under [`manifest_schema`] and the
//! relations the chapter lists. A producer is held to the same vectors: this
//! file reads nothing of the conformance crate, so the tests of another crate
//! can include it by path.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use sha2::{Digest, Sha256};
use vibra_diagnostics::DiagnosticCode;
use vibra_fmt::format_document;
use vibra_syntax::{
    FieldSchema, IntegerSuffix, RecordSchema, Schema, Slot, TypedDocument, TypedNode,
    VariantSchema, decode, parse_data,
};

// ---------------------------------------------------------------------------
// The vectors.

/// One fixed pair and its independently calculated digests.
#[derive(Debug)]
pub(crate) struct Vector {
    /// The word its own synthetic payloads carry.
    pub(crate) number: &'static str,
    /// The exact bytes of `program.exe`.
    pub(crate) executable: &'static [u8],
    /// The exact bytes of `program.build.vibon`.
    pub(crate) manifest: &'static [u8],
    /// The digest of `executable`.
    pub(crate) executable_digest: &'static str,
    /// The digest of `manifest`, its layout and its LF included.
    pub(crate) manifest_digest: &'static str,
    /// The digest of the canonical bytes, which have neither.
    pub(crate) canonical_digest: &'static str,
    /// The workspace revision.
    pub(crate) revision: &'static str,
    /// The hash of the portable record.
    pub(crate) semantic_identity: &'static str,
    /// Whether its snapshot holds an approval of the target.
    pub(crate) approved: bool,
}

/// The first generation, whose manifest the chapter shows.
pub(crate) const FIRST: Vector = Vector {
    number: "one",
    executable: include_bytes!("../fixtures/build/first/program.exe"),
    manifest: include_bytes!("../fixtures/build/first/program.build.vibon"),
    executable_digest: "sha256:c4eb738fc8fbb6120ed9e3e539dde0bfef83ed892ae22c5fad2da161fc050412",
    manifest_digest: "sha256:e8f760f939655518c0f296d657868adf52489f53af608ce6094c37e36bb818b7",
    canonical_digest: "sha256:d1125806b3512de04ea46f60c3f01b6fd902cfef3f6071c9560fb9ac2282da01",
    revision: "sha256:c42c9f47eb59553d9022647c4581b7cfc47faaaf10b5a5c9689ff31c2f7bac92",
    semantic_identity: "sha256:32f17e8333255b92534bc951ef9008a253458dcf39292366463bbd92523d9ddf",
    approved: true,
};

/// A later generation of the same target and triple: another source, so other
/// executable bytes, and no approval in its snapshot.
pub(crate) const SECOND: Vector = Vector {
    number: "two",
    executable: include_bytes!("../fixtures/build/second/program.exe"),
    manifest: include_bytes!("../fixtures/build/second/program.build.vibon"),
    executable_digest: "sha256:8c894994dbdcfdaa1ecb01e12b4306f4ec28f337a8b14ef089ea5cbad99aed51",
    manifest_digest: "sha256:9d5e327461449c915d8b00f64a518b92d2f26d61833066a9fa79afdf05699581",
    canonical_digest: "sha256:559b6e4f770d80551d6ae065ac58a6b0d2554bd2e962da63d4046fb8cf8ee718",
    revision: "sha256:33dc22396bd8162ebb77410a0b61e3f994984daed9700462d6fc7c4926ade567",
    semantic_identity: "sha256:7544cf7b5f5af363fd0967b5718b6b6ddea9bccf38d8d9103dcd526d914dad99",
    approved: false,
};

/// The bytes behind a synthetic digest of the pairs.
fn synthetic(name: &str) -> Vec<u8> {
    format!("synthetic {name}\n").into_bytes()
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

pub(super) fn digest() -> Slot {
    Slot::Str(Some(digest_form))
}

fn line() -> Slot {
    Slot::Str(Some(line_form))
}

fn digest_form(text: &str) -> Option<&'static str> {
    let holds = text.strip_prefix("sha256:").is_some_and(|digits| {
        digits.len() == 64
            && digits
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    });
    (!holds).then_some("a digest is `sha256:` and 64 lower-case hex digits")
}

fn line_form(text: &str) -> Option<&'static str> {
    let holds = !text.is_empty() && !text.contains(char::is_control);
    (!holds).then_some("the text is one non-empty line")
}

fn toolchain() -> Slot {
    record(vec![
        required("format", Slot::AtomOf(vec!["@toolchain.v2"])),
        required("version", line()),
        required("grammar", line()),
        required("checker", line()),
        required("stdlib", digest()),
        required("drivers", line()),
        required("policy", line()),
        required(
            "registry",
            record(vec![required("major", u32()), required("minor", u32())]),
        ),
    ])
}

/// A grant binding of chapter 04, "Targets", with its policy typed, so that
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

fn declaration_seed(text: &str) -> Option<&'static str> {
    match text.split_once('.') {
        None => digest_form(text),
        Some((block, name)) if vibra_syntax::is_identifier(name) => digest_form(block),
        Some(_) => Some("expected an implementation member name"),
    }
}

fn evidence() -> Slot {
    let declaration = record(vec![
        required("path", atom()),
        required("seed", Slot::Str(Some(declaration_seed))),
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

fn platform() -> Slot {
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

/// The closed schema of `@build.v3`, its fields in the chapter's order.
pub(crate) fn manifest_schema() -> Schema {
    let source = record(vec![
        required("sourceId", line()),
        required("digest", digest()),
    ]);
    let dependency = record(vec![
        required("name", line()),
        required("contentHash", digest()),
    ]);
    let effect = record(vec![required("path", atom()), required("seed", digest())]);
    let registry = record(vec![
        required("major", u32()),
        required("minor", u32()),
        required("symbols", Slot::list(line())),
    ]);
    let output = record(vec![required("path", line()), required("digest", digest())]);
    Schema::new(
        "@build.v3",
        vec![
            required("toolchain", toolchain()),
            required("revision", digest()),
            required("target", atom()),
            required("triple", line()),
            required("sources", Slot::list(source)),
            required("dependencies", Slot::list(dependency)),
            required("effects", Slot::list(effect)),
            required("grants", Slot::dict(atom(), grant())),
            required("registry", registry),
            required("evidence", evidence()),
            required("platform", platform()),
            required("outputs", Slot::list(output)),
            required("semanticIdentity", digest()),
            required("artifactIdentity", digest()),
        ],
    )
}

// ---------------------------------------------------------------------------
// The reader.

/// The platform table of the chapter: the triple, the executable's name, the
/// CPU baseline, and the calling convention.
const PLATFORMS: [[&str; 4]; 3] = [
    [
        "x86_64-pc-windows-msvc",
        "program.exe",
        "x86-64",
        "windows_fastcall",
    ],
    ["x86_64-unknown-linux-gnu", "program", "x86-64", "system_v"],
    [
        "aarch64-apple-darwin",
        "program",
        "aarch64",
        "apple_aarch64",
    ],
];

/// The fields of `@buildIdentity.v2` after its format, in its order.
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

/// Why a pair is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// The first diagnostic of the schema reader.
    Schema(DiagnosticCode),
    /// A relation of the chapter that does not hold, by the field that breaks
    /// it: `@data.invalidValue`.
    Relation(&'static str),
    /// The executable is not the one the manifest names.
    Executable,
}

/// A manifest that decoded and whose relations hold.
#[derive(Debug)]
pub(crate) struct Manifest {
    /// The canonical bytes, which `document` was read from: a span of a node
    /// is the place of its own canonical bytes.
    canonical: String,
    document: TypedDocument,
}

fn hash(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

/// The digest of `tag`, a zero byte, and `bytes`.
fn tagged(tag: &str, bytes: &[u8]) -> String {
    hash(&[tag.as_bytes(), b"\0", bytes].concat())
}

/// The value at `path`, field names joined by `.`.
fn at<'a>(node: &'a TypedNode, path: &str) -> &'a TypedNode {
    path.split('.').fold(node, |node, name| {
        node.get(name)
            .unwrap_or_else(|| panic!("the field `{name}` of `{path}`"))
    })
}

/// The string or the atom at `path`.
pub(crate) fn text<'a>(node: &'a TypedNode, path: &str) -> &'a str {
    let value = at(node, path);
    value
        .as_str()
        .or_else(|| value.as_atom())
        .expect("a string or an atom")
}

/// The list at `path`.
fn items<'a>(node: &'a TypedNode, path: &str) -> &'a [TypedNode] {
    at(node, path).as_list().expect("a list")
}

/// Whether `keys` ascend with no repeat.
fn ascending<T: Ord>(keys: impl Iterator<Item = T>) -> bool {
    keys.collect::<Vec<_>>()
        .is_sorted_by(|left, right| left < right)
}

fn typed(bytes: &[u8]) -> Result<TypedDocument, Refusal> {
    let (document, diagnostics) = decode(&manifest_schema(), None, bytes).into_parts();
    document.ok_or_else(|| Refusal::Schema(diagnostics[0].code()))
}

/// Reads a manifest, laid out or canonical: the schema, then the relations.
pub(crate) fn read_manifest(bytes: &[u8]) -> Result<Manifest, Refusal> {
    let canonical = typed(bytes)?.canonical_bytes();
    let document = typed(canonical.as_bytes())?;
    let manifest = Manifest {
        canonical,
        document,
    };
    match manifest.broken_relation() {
        Some(field) => Err(Refusal::Relation(field)),
        None => Ok(manifest),
    }
}

/// Reads a pair: the manifest, then the executable against it.
pub(crate) fn read_pair(
    executable: &[u8],
    manifest: &[u8],
) -> Result<Manifest, Refusal> {
    let manifest = read_manifest(manifest)?;
    if manifest.text("artifactIdentity") != hash(executable) {
        return Err(Refusal::Executable);
    }
    Ok(manifest)
}

impl Manifest {
    /// The canonical bytes: one line, no trailing newline.
    pub(crate) fn canonical(&self) -> &str {
        &self.canonical
    }

    /// The string or the atom at `path`.
    pub(crate) fn text(&self, path: &str) -> &str {
        text(self.document.root(), path)
    }

    /// The canonical bytes of one value.
    fn slice(&self, node: &TypedNode) -> &str {
        &self.canonical[node.span().start()..node.span().end()]
    }

    /// The canonical `@buildIdentity.v2` record of this manifest's fields.
    pub(crate) fn portable_record(&self) -> String {
        let root = self.document.root();
        let fields = PORTABLE
            .map(|name| format!("{name} = {}", self.slice(at(root, name))))
            .join(" ");
        format!("{{format = @buildIdentity.v2 {fields}}}")
    }

    /// The field of the first relation that does not hold.
    fn broken_relation(&self) -> Option<&'static str> {
        let root = self.document.root();
        let Some([_, executable, cpu, convention]) = PLATFORMS
            .iter()
            .find(|[triple, ..]| *triple == self.text("triple"))
        else {
            return Some("triple");
        };
        let sorted = |list: &str, key: &str| {
            ascending(items(root, list).iter().map(|item| text(item, key)))
        };
        let symbols = items(root, "registry.symbols");
        let outputs = items(root, "outputs")
            .iter()
            .map(|output| (text(output, "path"), text(output, "digest")))
            .collect::<Vec<_>>();
        let artifact = self.text("artifactIdentity");
        let portable = self.portable_record();
        let semantic = tagged("vibraSemanticIdentityV2", portable.as_bytes());
        let relations = [
            ("cpu", self.text("platform.cpu") == *cpu),
            (
                "callingConvention",
                self.text("platform.callingConvention") == *convention,
            ),
            ("sources", sorted("sources", "sourceId")),
            ("dependencies", sorted("dependencies", "name")),
            ("effects", sorted("effects", "path")),
            ("symbols", ascending(symbols.iter().map(TypedNode::as_str))),
            ("declarations", self.declarations_hold()),
            ("entry", self.entry_is_listed()),
            (
                "bindings",
                sorted("evidence.bindings", "leaf") && self.bindings_hold(),
            ),
            ("inputs", self.inputs_hold()),
            (
                "outputs",
                matches!(outputs.as_slice(), [(path, _)] if path == executable),
            ),
            (
                "artifactIdentity",
                outputs.iter().all(|(_, digest)| *digest == artifact),
            ),
            (
                "semanticIdentity",
                self.text("semanticIdentity") == semantic,
            ),
        ];
        relations
            .into_iter()
            .find(|(_, holds)| !holds)
            .map(|(field, _)| field)
    }

    /// The declarations are in order, and no identity repeats.
    fn declarations_hold(&self) -> bool {
        let list = items(self.document.root(), "evidence.declarations");
        let seeds = list
            .iter()
            .map(|item| text(item, "seed"))
            .collect::<BTreeSet<_>>();
        seeds.len() == list.len()
            && ascending(
                list.iter()
                    .map(|item| (text(item, "path"), text(item, "seed"))),
            )
    }

    fn entry_is_listed(&self) -> bool {
        items(self.document.root(), "evidence.declarations")
            .iter()
            .any(|item| text(item, "seed") == self.text("evidence.entry"))
    }

    /// The bindings are those of `grants`, by the identities each hashes to.
    fn bindings_hold(&self) -> bool {
        let root = self.document.root();
        let expected = at(root, "grants")
            .as_entries()
            .expect("a dict")
            .iter()
            .map(|entry| {
                let recipe = self.slice(entry.value()).as_bytes();
                let policy = entry.value().get("policy");
                (
                    entry.key().as_atom().expect("a leaf").to_owned(),
                    tagged("vibraRecipeIdentityV2", recipe),
                    policy.map(|policy| hash(self.slice(policy).as_bytes())),
                )
            })
            .collect::<BTreeSet<_>>();
        let recorded = items(root, "evidence.bindings")
            .iter()
            .map(|item| {
                let policy = item.get("policy").and_then(TypedNode::as_str);
                (
                    text(item, "leaf").to_owned(),
                    text(item, "recipe").to_owned(),
                    policy.map(str::to_owned),
                )
            })
            .collect::<BTreeSet<_>>();
        expected == recorded
    }

    /// The object, the archive, and then libraries only.
    fn inputs_hold(&self) -> bool {
        let kinds = items(self.document.root(), "platform.inputs")
            .iter()
            .map(|input| text(input, "kind"))
            .collect::<Vec<_>>();
        match kinds.as_slice() {
            ["@object", "@archive", rest @ ..] => {
                rest.iter().all(|kind| *kind == "@library")
            }
            _ => false,
        }
    }
}

// ---------------------------------------------------------------------------
// The tests.

fn read(vector: &Vector) -> Manifest {
    read_pair(vector.executable, vector.manifest).expect("the fixed pair is valid")
}

/// `text` with the one occurrence of `from` replaced by `to`.
fn edited(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "`{from}` occurs once");
    text.replace(from, to)
}

/// `fields`, each preceded by its length, after `tag` and a zero byte: the
/// framing of chapters 02 and 05, which counts the records of a revision.
fn framed(tag: &str, count: Option<u64>, fields: &[&[u8]]) -> String {
    let mut bytes = count.map_or_else(Vec::new, |count| count.to_be_bytes().to_vec());
    for field in fields {
        let length = u64::try_from(field.len()).expect("a length");
        bytes.extend(length.to_be_bytes());
        bytes.extend(*field);
    }
    tagged(tag, &bytes)
}

#[test]
fn the_files_have_their_registered_digests() {
    for vector in [&FIRST, &SECOND] {
        let name = format!("executable {}", vector.number);
        assert_eq!(vector.executable, synthetic(&name));
        assert_eq!(hash(vector.executable), vector.executable_digest);
        assert_eq!(hash(vector.manifest), vector.manifest_digest);
    }
}

#[test]
fn each_file_is_the_canonical_text_laid_out() {
    for vector in [&FIRST, &SECOND] {
        let manifest = read(vector);
        let canonical = manifest.canonical().as_bytes();
        assert_eq!(hash(canonical), vector.canonical_digest);
        assert!(!canonical.contains(&b'\n'));

        // Decoding the canonical bytes and encoding them again gives them.
        let again = read_manifest(canonical).expect("the canonical bytes");
        assert_eq!(again.canonical().as_bytes(), canonical);

        let file = format_document(&parse_data(None, canonical)).expect("a layout");
        assert_eq!(file.as_bytes(), vector.manifest);
    }
}

#[test]
fn the_chapter_shows_the_first_manifest_and_its_digest() {
    let chapter = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/spec/04-programs-and-packages.md");
    let chapter = std::fs::read_to_string(chapter).expect("chapter 04");
    let example = std::str::from_utf8(FIRST.manifest).expect("UTF-8");
    assert!(chapter.contains(&format!("```vibon\n{example}```\n")));
    assert!(chapter.contains(&format!("`{}`", FIRST.manifest_digest)));
    assert!(!chapter.contains("format = @build.v2"));
}

#[test]
fn the_semantic_identity_hashes_the_portable_record() {
    for vector in [&FIRST, &SECOND] {
        let manifest = read(vector);
        let portable = manifest.portable_record();
        assert_eq!(
            tagged("vibraSemanticIdentityV2", portable.as_bytes()),
            vector.semantic_identity
        );
        assert_eq!(manifest.text("semanticIdentity"), vector.semantic_identity);
        for absent in [
            "triple =",
            "evidence =",
            "platform =",
            "outputs =",
            "Identity =",
        ] {
            assert!(!portable.contains(absent), "{absent}");
        }
    }
}

/// Every other digest of the pairs, from the bytes it covers.
#[test]
fn each_digest_has_its_stated_preimage() {
    for vector in [&FIRST, &SECOND] {
        let manifest = read(vector);
        let root = manifest.document.root();
        let own = |name: &str| synthetic(&format!("{name} {}", vector.number));

        let toolchain = manifest.slice(at(root, "toolchain"));
        let (project, source) = (synthetic("project"), own("source"));
        let approval = synthetic("approval");
        let mut records: Vec<[&[u8]; 3]> = Vec::new();
        if vector.approved {
            records.push([b"approval", b"approvals/hello.vibon", &approval]);
        }
        records.push([b"project", b"project.vibon", &project]);
        records.push([b"source", b"src/hello/main.vib", &source]);
        records.push([b"toolchain", b"@toolchain", toolchain.as_bytes()]);
        let count = u64::try_from(records.len()).expect("a count");
        let revision =
            framed("vibraWorkspaceRevisionV2", Some(count), &records.concat());
        assert_eq!(revision, vector.revision);
        assert_eq!(manifest.text("revision"), vector.revision);

        let stdlib = hash(&synthetic("stdlib"));
        assert_eq!(manifest.text("toolchain.stdlib"), stdlib);
        let sources = items(root, "sources");
        assert_eq!(text(&sources[0], "digest"), hash(&source));
        for name in ["launchRecord", "origins"] {
            let path = format!("platform.descriptor.{name}");
            assert_eq!(manifest.text(&path), hash(&own(name)));
        }
        let inputs = items(root, "platform.inputs");
        assert_eq!(text(&inputs[0], "digest"), hash(&own("object")));
        assert_eq!(text(&inputs[1], "digest"), hash(&synthetic("archive")));

        // The approval is absent exactly when the snapshot holds none.
        let recorded = at(root, "evidence").get("approval");
        assert_eq!(
            recorded.map(|recorded| text(recorded, "identity").to_owned()),
            vector.approved.then(|| hash(&approval))
        );
    }
}

/// The declarations carry the identities of chapter 02. The `impl` block has
/// a witness and no claim.
#[test]
fn the_evidence_names_declarations_by_path_and_identity() {
    let anchors = [
        (
            "@hello.main.Note.impl.\"Equatable\"",
            [
                "hello",
                "0.1.0",
                "@hello.main",
                "Note",
                "@impl",
                "Equatable",
            ],
        ),
        (
            "@hello.main.main",
            ["hello", "0.1.0", "@hello.main", "", "@proc", "main"],
        ),
        (
            "@std.fs.DirReadText",
            ["std", "0.0.2", "@std.fs", "", "@interface", "DirReadText"],
        ),
        (
            "@std.io.StdoutText",
            ["std", "0.0.2", "@std.io", "", "@interface", "StdoutText"],
        ),
        (
            "@std.process.ExitCode",
            ["std", "0.0.2", "@std.process", "", "@type", "ExitCode"],
        ),
    ];
    for vector in [&FIRST, &SECOND] {
        let manifest = read(vector);
        let root = manifest.document.root();
        let mut seeds = BTreeMap::new();
        let declarations = items(root, "evidence.declarations");
        assert_eq!(declarations.len(), anchors.len());
        for (declaration, (path, anchor)) in declarations.iter().zip(&anchors) {
            let seed = framed(
                "vibraDeclarationIdentityV2",
                None,
                &anchor.map(str::as_bytes),
            );
            assert_eq!(text(declaration, "path"), *path);
            assert_eq!(text(declaration, "seed"), seed);
            let block = path.contains(".impl.");
            let claim = declaration.get("claim").and_then(TypedNode::as_str);
            let expected = hash(&synthetic(&format!("claim {path}")));
            assert_eq!(claim, (!block).then_some(expected.as_str()));
            let own = match *path {
                "@hello.main.main" => format!("witness {path} {}", vector.number),
                _ => format!("witness {path}"),
            };
            assert_eq!(text(declaration, "witness"), hash(&synthetic(&own)));
            seeds.insert(*path, seed);
        }
        assert_eq!(manifest.text("evidence.entry"), seeds["@hello.main.main"]);
        for effect in items(root, "effects") {
            assert_eq!(text(effect, "seed"), seeds[text(effect, "path")]);
        }
    }
}

/// The recipes are canonical and their policies normalized, so the decoder of
/// the launch path accepts the exact bytes the identities cover.
#[test]
fn the_grants_hold_canonical_recipes() {
    let manifest = read(&FIRST);
    let grants = at(manifest.document.root(), "grants");
    let grants = grants.as_entries().expect("a dict");
    assert_eq!(grants.len(), 2);
    for grant in grants {
        let recipe = manifest.slice(grant.value());
        let decoded = vibra_host::recipe::decode(recipe.as_bytes());
        assert!(decoded.is_ok(), "{recipe}");
    }
}

#[test]
fn written_order_is_layout_and_not_value() {
    let manifest = read(&FIRST);
    let canonical = manifest.canonical();
    // The target before the format.
    let fields = edited(canonical, " target = @hello triple =", " triple =");
    let moved = "{target = @hello format = @build.v3";
    let fields = edited(&fields, "{format = @build.v3", moved);
    // Two entries of a dict.
    let verifier = "\"enable_verifier\" = \"true\"";
    let pic = "\"is_pic\" = \"true\"";
    let sorted = format!("{verifier} {pic}");
    let entries = edited(canonical, &sorted, &format!("{pic} {verifier}"));
    for written in [fields, entries] {
        assert_ne!(written, canonical);
        let decoded = read_manifest(written.as_bytes()).expect("the same value");
        assert_eq!(decoded.canonical(), canonical);
    }
}

#[test]
fn an_implementation_member_has_a_compound_seed() {
    let manifest = read(&FIRST);
    let declarations = items(manifest.document.root(), "evidence.declarations");
    let entry = manifest.text("evidence.entry");
    let seed = declarations
        .iter()
        .map(|item| text(item, "seed"))
        .find(|seed| *seed != entry)
        .expect("a dependency");
    let field = format!("seed = \"{seed}\"");
    for (suffix, valid) in [
        (".equal", true),
        (".Item", true),
        (".", false),
        (".a.b", false),
        (".1", false),
    ] {
        let member = format!("seed = \"{seed}{suffix}\"");
        let value = manifest.canonical().replacen(&field, &member, 1);
        assert_ne!(value, manifest.canonical());
        assert_eq!(read_manifest(value.as_bytes()).is_ok(), valid, "{suffix}");
    }
}

#[test]
fn the_schema_reader_refuses_each_malformed_manifest() {
    use DiagnosticCode::{
        DataDuplicateField, DataDuplicateKey, DataInvalidShape, DataInvalidValue,
    };
    let manifest = read(&FIRST);
    let canonical = manifest.canonical();
    let upper = FIRST.revision.to_uppercase().replace("SHA256", "sha256");
    let digest = format!("manifestDigest = \"{}\" outputs = [", FIRST.manifest_digest);
    for (from, to, code) in [
        // Another major is another format, whatever its fields.
        ("@build.v3", "@build.v2", DataInvalidValue),
        ("@build.v3", "@build.v4", DataInvalidValue),
        // The record has no field for its own digest, nor any other.
        ("outputs = [", digest.as_str(), DataInvalidShape),
        ("cpu = ", "host = \"build01\" cpu = ", DataInvalidShape),
        ("dependencies = [] ", "", DataInvalidShape),
        ("dependencies = []", "dependencies = [=]", DataInvalidShape),
        (
            "target = @hello ",
            "target = @hello target = @hello ",
            DataDuplicateField,
        ),
        (
            "\"is_pic\" = ",
            "\"opt_level\" = \"none\" \"is_pic\" = ",
            DataDuplicateKey,
        ),
        (" @out = {provider", " @notes = {provider", DataDuplicateKey),
        (FIRST.revision, upper.as_str(), DataInvalidValue),
        ("28u32", "28u64", DataInvalidValue),
        ("state = @current", "state = @unchecked", DataInvalidValue),
        ("profile = @system", "profile = @harness", DataInvalidValue),
        ("sdk = \"10.0.22621.0\"", "sdk = \"\"", DataInvalidValue),
    ] {
        let refused = read_manifest(edited(canonical, from, to).as_bytes());
        assert_eq!(refused.err(), Some(Refusal::Schema(code)), "{to}");
        // Only the fault was wrong: the same record without it is read.
        assert_eq!(read(&FIRST).canonical(), canonical);
    }
}

#[test]
fn the_reader_refuses_each_broken_relation() {
    let manifest = read(&FIRST);
    let canonical = manifest.canonical();
    let zeros = format!("sha256:{}", "0".repeat(64));
    let itself = format!(
        "outputs = [{{path = \"program.build.vibon\" digest = \"{}\"}} ",
        FIRST.manifest_digest
    );
    let source = format!("sources = [{{sourceId = \"src/z\" digest = \"{zeros}\"}} ");
    let dependencies = format!(
        "dependencies = [{{name = \"b\" contentHash = \"{zeros}\"}} \
         {{name = \"a\" contentHash = \"{zeros}\"}}]"
    );
    let entry = "entry = \"sha256:213e3a01";
    let artifact = format!("artifactIdentity = \"{}\"", FIRST.executable_digest);
    let foreign = format!("artifactIdentity = \"{}\"", SECOND.executable_digest);
    let swapped = "symbols = [\"io.stdoutText\" \"fs.readText\"]";
    let repeated = "symbols = [\"fs.readText\" \"fs.readText\"]";
    let symbols = "symbols = [\"fs.readText\" \"io.stdoutText\"]";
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
        ("leaf = @notes", "leaf = @zed", "bindings"),
        ("leaf = @notes", "leaf = @logs", "bindings"),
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
        let refused = read_manifest(edited(canonical, from, to).as_bytes());
        assert_eq!(refused.err(), Some(Refusal::Relation(field)), "{to}");
        assert_eq!(read(&FIRST).canonical(), canonical);
    }
}

#[test]
fn a_changed_or_mixed_pair_is_refused() {
    let mut changed = FIRST.executable.to_vec();
    changed[0] ^= 1;
    for (executable, manifest) in [
        (changed.as_slice(), FIRST.manifest),
        (SECOND.executable, FIRST.manifest),
        (FIRST.executable, SECOND.manifest),
    ] {
        let refused = read_pair(executable, manifest);
        assert_eq!(refused.err(), Some(Refusal::Executable));
    }
    read(&FIRST);
    read(&SECOND);
}

/// A platform is in `platform`, `triple`, and `outputs` only: the same inputs
/// have one semantic identity on every triple.
#[test]
fn the_semantic_identity_is_the_same_on_every_triple() {
    let manifest = read(&FIRST);
    for [triple, executable, cpu, convention] in PLATFORMS {
        let mut other = manifest.canonical().to_owned();
        for (from, to) in [
            ("\"x86_64-pc-windows-msvc\"", triple),
            ("\"program.exe\"", executable),
            ("\"x86-64\"", cpu),
            ("\"windows_fastcall\"", convention),
        ] {
            other = edited(&other, from, &format!("\"{to}\""));
        }
        let other = read_manifest(other.as_bytes()).expect("the other platform");
        assert_eq!(other.text("semanticIdentity"), FIRST.semantic_identity);
        assert_eq!(other.portable_record(), manifest.portable_record());
    }
}

/// Two manifests can name the same executable bytes: a changed pin that moved
/// no byte of the output moves the manifest alone.
#[test]
fn a_changed_pin_moves_the_manifest_and_neither_identity() {
    let manifest = read(&FIRST);
    let changed = edited(
        manifest.canonical(),
        " linker = \"14.43.34808\"",
        " linker = \"14.44.35207\"",
    );
    let changed = read_pair(FIRST.executable, changed.as_bytes()).expect("a pair");
    assert_ne!(changed.canonical(), manifest.canonical());
    for identity in ["semanticIdentity", "artifactIdentity"] {
        assert_eq!(changed.text(identity), manifest.text(identity));
    }
}
