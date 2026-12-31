//! The `@claim.v2` record of a declaration and its identity
//! (`docs/spec/05-tooling.md`, "Snapshot, claim and witness identity").
//!
//! A claim is the public contract of a declaration as written, resolved to
//! identities: its signature record with its binders and bounds, the
//! canonical source text of its labelled defaults and guards, its
//! representation's visibility, the implementations written in it, its
//! members, and the binding facts of every target it is the entry of. Its
//! identity is `sha256:` and the SHA-256 of `vibraClaimIdentityV2`, one zero
//! byte, and the record's canonical bytes.
//!
//! The canonical bytes come from the VIBON canonical serializer of
//! `vibra-syntax`: a record is written as VIBON in any field order, read
//! back under the closed [`claim_schema`], and the decoded document writes
//! its bytes, fields in schema order. The signature and implementation
//! records inside it are the open encodings of
//! `docs/spec/06-runtime.md`, "Open signatures", typed by the same schema.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use sha2::{Digest, Sha256};
use vibra_diagnostics::{ByteSpan, Diagnostic};
use vibra_fmt::fragment::CanonicalDocument;
use vibra_ir::{
    Binder, CheckedModuleSet, InterfaceDefinition, IrError, NamedTypes,
    SignatureRecord, SourceOrigin, Type, TypeDefinition, TypeId, Visibility,
    encode_binders,
};
use vibra_resolve::{
    Anchor, DeclarationKind, Resolution, ResolveInput, ResolvedDeclaration,
};
use vibra_syntax::source::{Callable, Expr, Ident, TypeBody, TypeExpr, TypeForm};
use vibra_syntax::{
    Declaration, Document, FieldSchema, IntegerSuffix, Module, RecordSchema, Schema,
    Slot, SourceOptions, TypeDecl, TypedDocument, TypedNode, VariantSchema,
    canonical_string, decode, module, parse_source, parse_source_with,
};
use vibra_types::{CheckResult, Facts, WrittenImplementation};

use crate::entry::EntryFacts;
use crate::project::TargetKind;
use crate::snapshot::SourceSnapshot;

/// The format atom of a claim record.
pub const CLAIM_FORMAT: &str = "@claim.v2";

/// The framing text a claim identity hashes before its zero byte.
pub const CLAIM_IDENTITY_TAG: &str = "vibraClaimIdentityV2";

/// The declaration kind atoms of `docs/spec/02-type-system.md`, "Declared
/// types".
pub const DECLARATION_KINDS: [&str; 9] = [
    "@module",
    "@type",
    "@interface",
    "@case",
    "@fn",
    "@proc",
    "@value",
    "@test",
    "@associatedType",
];

/// The bare atoms of the type encoding: the compiler-owned scalar types and
/// `Any` (`docs/spec/06-runtime.md`, "Types").
const WIRE_ATOMS: [&str; 15] = [
    "@i8", "@i16", "@i32", "@i64", "@u8", "@u16", "@u32", "@u64", "@f32", "@f64",
    "@char", "@atom", "@void", "@never", "@any",
];

const ACCESS: [&str; 2] = ["@public", "@private"];

const GUARD_KINDS: [&str; 3] = ["@requires", "@ensures", "@where"];

/// `sha256:` and 64 lower-case hexadecimal digits.
fn identity_spelling(spelling: &str) -> Option<&'static str> {
    (!vibra_ir::is_identity(spelling))
        .then_some("an identity is `sha256:` and 64 lower-case hexadecimal digits")
}

fn record(fields: Vec<FieldSchema>) -> Slot {
    Slot::Record(RecordSchema::new(fields))
}

fn tag(kind: &'static str) -> FieldSchema {
    FieldSchema::required("kind", Slot::AtomOf(vec![kind]))
}

fn path() -> FieldSchema {
    FieldSchema::required("path", Slot::Atom(None))
}

fn seed() -> FieldSchema {
    FieldSchema::required("seed", Slot::Str(Some(identity_spelling)))
}

/// An entity reference record `{path seed}`.
fn entity() -> Slot {
    record(vec![path(), seed()])
}

/// A list of open type encodings.
fn types() -> Slot {
    Slot::list(Slot::Lazy(open_type))
}

/// A dict from `Str` names to open type encodings.
fn named_types() -> Slot {
    Slot::dict(Slot::Str(None), Slot::Lazy(open_type))
}

/// A row `{roots}`: entity references of operation interfaces.
fn row() -> Slot {
    record(vec![FieldSchema::required("roots", Slot::list(entity()))])
}

/// The open type encoding: the type encoding of
/// `docs/spec/06-runtime.md`, "Types", each record's fields in the order of
/// its table, with the binder reference, the receiver slot, and the
/// association slot of "Open signatures".
#[must_use]
pub fn open_type() -> Slot {
    let case = |kind: &'static str, fields: Vec<FieldSchema>| {
        let mut all = vec![tag(kind)];
        all.extend(fields);
        (kind, RecordSchema::new(all))
    };
    Slot::Variant(VariantSchema::with_atoms(
        "kind",
        WIRE_ATOMS.to_vec(),
        vec![
            case(
                "@declared",
                vec![path(), seed(), FieldSchema::required("arguments", types())],
            ),
            case("@list", vec![FieldSchema::required("arguments", types())]),
            case("@tuple", vec![FieldSchema::required("arguments", types())]),
            case(
                "@record",
                vec![FieldSchema::required(
                    "fields",
                    Slot::Fields(Box::new(Slot::Lazy(open_type))),
                )],
            ),
            case(
                "@atomSingleton",
                vec![FieldSchema::required("atom", Slot::Atom(None))],
            ),
            case(
                "@interface",
                vec![
                    path(),
                    seed(),
                    FieldSchema::required("arguments", types()),
                    FieldSchema::required("choices", named_types()),
                ],
            ),
            case(
                "@fn",
                vec![
                    FieldSchema::required("parameters", types()),
                    FieldSchema::required("labels", named_types()),
                    FieldSchema::required("result", Slot::Lazy(open_type)),
                ],
            ),
            case(
                "@proc",
                vec![
                    FieldSchema::required("parameters", types()),
                    FieldSchema::required("labels", named_types()),
                    FieldSchema::required("result", Slot::Lazy(open_type)),
                    FieldSchema::required("effects", row()),
                ],
            ),
            case(
                "@intent",
                vec![
                    FieldSchema::required("result", Slot::Lazy(open_type)),
                    FieldSchema::required("effects", row()),
                ],
            ),
            case(
                "@binder",
                vec![FieldSchema::required(
                    "index",
                    Slot::Integer(IntegerSuffix::U64),
                )],
            ),
            case("@self", Vec::new()),
            case(
                "@associated",
                vec![FieldSchema::required("name", Slot::Str(None))],
            ),
        ],
    ))
}

/// An interface key `{path seed arguments}`.
fn interface_key() -> Slot {
    record(vec![
        path(),
        seed(),
        FieldSchema::required("arguments", types()),
    ])
}

/// The binders of a signature or implementation record: `{name bound}`,
/// `bound` absent for `Any`.
fn binders() -> Slot {
    Slot::list(record(vec![
        FieldSchema::required("name", Slot::Str(None)),
        FieldSchema::optional(
            "bound",
            record(vec![
                FieldSchema::required("contract", interface_key()),
                FieldSchema::required("choices", named_types()),
            ]),
        ),
    ]))
}
/// The signature record `{binders receiver typeInfo}` of
/// The signature record `{binders receiver typeInfo}` of
/// `docs/spec/06-runtime.md`, "Open signatures"; `typeInfo` is absent for an
/// interface and for a variant type.
#[must_use]
pub fn signature_record() -> Slot {
    record(vec![
        FieldSchema::required("binders", binders()),
        FieldSchema::optional("receiver", Slot::Integer(IntegerSuffix::U64)),
        FieldSchema::optional("typeInfo", open_type()),
    ])
}

/// The implementation record `{binders contract receiver choices}` of
/// `docs/spec/06-runtime.md`, "Open signatures".
#[must_use]
pub fn implementation_record() -> Slot {
    record(vec![
        FieldSchema::required("binders", binders()),
        FieldSchema::required("contract", interface_key()),
        FieldSchema::required("receiver", open_type()),
        FieldSchema::required("choices", named_types()),
    ])
}

/// The closed schema of `@claim.v2`: the fields of the chapter's table in
/// order, `members` after `implementations`.
#[must_use]
pub fn claim_schema() -> Schema {
    let kind = || Slot::AtomOf(DECLARATION_KINDS.to_vec());
    let access = || Slot::AtomOf(ACCESS.to_vec());
    Schema::new(
        CLAIM_FORMAT,
        vec![
            FieldSchema::required("declaration", Slot::Str(None)),
            FieldSchema::required("kind", kind()),
            FieldSchema::required("access", access()),
            FieldSchema::optional("representationAccess", access()),
            FieldSchema::optional("signature", signature_record()),
            FieldSchema::optional("order", Slot::list(Slot::Str(None))),
            FieldSchema::required(
                "defaults",
                Slot::dict(Slot::Str(None), Slot::Str(None)),
            ),
            FieldSchema::required(
                "guards",
                Slot::list(record(vec![
                    FieldSchema::required("kind", Slot::AtomOf(GUARD_KINDS.to_vec())),
                    FieldSchema::required("predicate", Slot::Str(None)),
                    FieldSchema::optional("consequence", Slot::Str(None)),
                ])),
            ),
            FieldSchema::required(
                "implementations",
                Slot::list(implementation_record()),
            ),
            FieldSchema::optional(
                "members",
                Slot::list(record(vec![
                    FieldSchema::required("name", Slot::Str(None)),
                    FieldSchema::required("claim", Slot::Str(Some(identity_spelling))),
                ])),
            ),
            FieldSchema::required(
                "targets",
                Slot::list(record(vec![
                    FieldSchema::required("target", Slot::Atom(None)),
                    FieldSchema::required("effects", Slot::list(entity())),
                    FieldSchema::required(
                        "bindings",
                        Slot::list(record(vec![
                            FieldSchema::required("leaf", Slot::Atom(None)),
                            FieldSchema::required(
                                "recipe",
                                Slot::Str(Some(identity_spelling)),
                            ),
                        ])),
                    ),
                ])),
            ),
        ],
    )
}

/// One guard of a claim: its kind and the canonical source text of its
/// predicate and of its consequence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimGuard {
    /// `@requires`, `@ensures`, or `@where`.
    pub kind: &'static str,
    /// The canonical source text of the predicate.
    pub predicate: String,
    /// The canonical source text of the consequence after `else`, if any.
    pub consequence: Option<String>,
}

/// One member of a type or an interface: its name and its own claim
/// identity, which determines its kind, access, signature, defaults, and
/// guards, so the owner's claim tells apart every two members whose claims
/// differ.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimMember {
    /// The member's name.
    pub name: String,
    /// The member's claim identity.
    pub claim: String,
}

/// One binding of a target fact: a leaf and its recipe identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimBinding {
    /// The leaf, its atom with `@`.
    pub leaf: String,
    /// The recipe identity.
    pub recipe: String,
}

/// The target fact of one binary target whose entry the declaration is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetFact {
    /// The target's name, its atom with `@`.
    pub target: String,
    /// The admission ceiling: the canonical path atom and the identity of
    /// each entry of the `effects` list.
    pub effects: Vec<(String, String)>,
    /// The bindings.
    pub bindings: Vec<ClaimBinding>,
}

/// The parts of a claim, before its canonical bytes exist. The record
/// lists are written in the order the chapter fixes: `members` by the UTF-8
/// bytes of `name`, `targets` by `target`, a target's `effects` by path and
/// `bindings` by leaf, and `implementations` by the canonical bytes of
/// `contract` and then of `receiver`, which the caller gives with each
/// record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClaimParts {
    /// The declaration's identity.
    pub declaration: String,
    /// The declaration kind atom.
    pub kind: String,
    /// `@public` or `@private`.
    pub access: String,
    /// For a type, the resolved access of its representation
    /// (`representationAccess`).
    pub representation_access: Option<String>,
    /// The canonical bytes of the signature record.
    pub signature: Option<String>,
    /// For a type, the names of the fields of its record representation or
    /// of its cases, and for a case the names of its fields, in declaration
    /// order (`order`); `None` for any other declaration.
    pub order: Option<Vec<String>>,
    /// Each labelled default: the label and the canonical source text of
    /// its constant.
    pub defaults: Vec<(String, String)>,
    /// The guards, in written order.
    pub guards: Vec<ClaimGuard>,
    /// Each implementation written in the declaration: the canonical bytes
    /// of its `contract`, of its `receiver`, and of the whole record.
    pub implementations: Vec<(String, String, String)>,
    /// The members, for a declaration that has any.
    pub members: Option<Vec<ClaimMember>>,
    /// One fact per binary target the declaration is the entry of.
    pub targets: Vec<TargetFact>,
}

/// Why a claim record could not be written or read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClaimError {
    /// The record does not satisfy the `@claim.v2` schema: the faults of
    /// its reading.
    Schema(Vec<Diagnostic>),
}

impl std::fmt::Display for ClaimError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Schema(faults) => {
                formatter.write_str("the record is not a `@claim.v2` document:")?;
                for fault in faults {
                    write!(
                        formatter,
                        " {} {};",
                        fault.code().as_atom(),
                        fault.message()
                    )?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ClaimError {}

/// A `@claim.v2` record validated against [`claim_schema`].
#[derive(Clone, Debug, PartialEq)]
pub struct ClaimRecord {
    document: TypedDocument,
}

impl ClaimRecord {
    /// The record of `parts`.
    ///
    /// # Errors
    ///
    /// A part does not satisfy the schema: an identity that is no
    /// `sha256:` digest, a kind that is no declaration kind, or a signature
    /// or implementation record that is no open encoding.
    pub fn new(parts: &ClaimParts) -> Result<Self, ClaimError> {
        Self::decode(written(parts).as_bytes())
    }

    /// Reads `bytes` as a `@claim.v2` document, in any field order and
    /// layout.
    ///
    /// # Errors
    ///
    /// The faults of the reading, in the validation order of
    /// `docs/spec/04-programs-and-packages.md`, "Schemas".
    pub fn decode(bytes: &[u8]) -> Result<Self, ClaimError> {
        let (document, faults) = decode(&claim_schema(), None, bytes).into_parts();
        document
            .map(|document| Self { document })
            .ok_or(ClaimError::Schema(faults))
    }

    /// The validated document.
    #[must_use]
    pub const fn document(&self) -> &TypedDocument {
        &self.document
    }

    /// The canonical bytes: one line, fields in schema order, no trailing
    /// newline.
    #[must_use]
    pub fn canonical_bytes(&self) -> String {
        self.document.canonical_bytes()
    }

    /// The claim identity: `sha256:` and the SHA-256 of
    /// `vibraClaimIdentityV2`, one zero byte, and the canonical bytes.
    #[must_use]
    pub fn identity(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(CLAIM_IDENTITY_TAG.as_bytes());
        hasher.update([0]);
        hasher.update(self.canonical_bytes().as_bytes());
        let mut out = String::from("sha256:");
        for byte in hasher.finalize() {
            let _ = write!(out, "{byte:02x}");
        }
        out
    }
}

/// `parts` written as a VIBON record for [`ClaimRecord::decode`] to read.
/// The field order here is irrelevant: the canonical bytes are the decoded
/// document's.
fn written(parts: &ClaimParts) -> String {
    let mut fields = vec![
        format!("format = {CLAIM_FORMAT}"),
        format!("declaration = {}", canonical_string(&parts.declaration)),
        format!("kind = {}", parts.kind),
        format!("access = {}", parts.access),
    ];
    if let Some(access) = &parts.representation_access {
        fields.push(format!("representationAccess = {access}"));
    }
    if let Some(signature) = &parts.signature {
        fields.push(format!("signature = {signature}"));
    }
    if let Some(order) = &parts.order {
        fields.push(format!(
            "order = [{}]",
            order
                .iter()
                .map(|name| canonical_string(name))
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    let defaults = parts
        .defaults
        .iter()
        .map(|(label, text)| {
            format!("{} = {}", canonical_string(label), canonical_string(text))
        })
        .collect::<Vec<_>>();
    fields.push(if defaults.is_empty() {
        "defaults = [=]".to_owned()
    } else {
        format!("defaults = [{}]", defaults.join(" "))
    });
    let guards = parts
        .guards
        .iter()
        .map(|guard| {
            let mut text = format!(
                "{{kind = {} predicate = {}",
                guard.kind,
                canonical_string(&guard.predicate)
            );
            if let Some(consequence) = &guard.consequence {
                let _ =
                    write!(text, " consequence = {}", canonical_string(consequence));
            }
            text.push('}');
            text
        })
        .collect::<Vec<_>>();
    fields.push(format!("guards = [{}]", guards.join(" ")));
    let mut implementations = parts.implementations.iter().collect::<Vec<_>>();
    implementations.sort_by(|left, right| {
        (left.0.as_bytes(), left.1.as_bytes())
            .cmp(&(right.0.as_bytes(), right.1.as_bytes()))
    });
    fields.push(format!(
        "implementations = [{}]",
        implementations
            .iter()
            .map(|(_, _, record)| record.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    ));
    if let Some(members) = &parts.members {
        let mut members = members.iter().collect::<Vec<_>>();
        members.sort_by(|left, right| left.name.as_bytes().cmp(right.name.as_bytes()));
        let members = members
            .iter()
            .map(|member| {
                format!(
                    "{{name = {} claim = {}}}",
                    canonical_string(&member.name),
                    canonical_string(&member.claim)
                )
            })
            .collect::<Vec<_>>();
        fields.push(format!("members = [{}]", members.join(" ")));
    }
    let mut targets = parts.targets.iter().collect::<Vec<_>>();
    targets.sort_by(|left, right| left.target.as_bytes().cmp(right.target.as_bytes()));
    let targets = targets
        .iter()
        .map(|fact| {
            let mut effects = fact.effects.iter().collect::<Vec<_>>();
            effects.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
            let mut bindings = fact.bindings.iter().collect::<Vec<_>>();
            bindings
                .sort_by(|left, right| left.leaf.as_bytes().cmp(right.leaf.as_bytes()));
            format!(
                "{{target = {} effects = [{}] bindings = [{}]}}",
                fact.target,
                effects
                    .iter()
                    .map(|(path, seed)| format!(
                        "{{path = {path} seed = {}}}",
                        canonical_string(seed)
                    ))
                    .collect::<Vec<_>>()
                    .join(" "),
                bindings
                    .iter()
                    .map(|binding| format!(
                        "{{leaf = {} recipe = {}}}",
                        binding.leaf,
                        canonical_string(&binding.recipe)
                    ))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        })
        .collect::<Vec<_>>();
    fields.push(format!("targets = [{}]", targets.join(" ")));
    format!("{{{}}}", fields.join(" "))
}

// ---------------------------------------------------------------------
// What a claim reads, and the claim of each kind of declaration.
// ---------------------------------------------------------------------

/// The closed schema of the `@types.v2` document the checker writes
/// (`docs/spec/07-diagnostics-and-conformance.md`, "Persistent
/// observations"), read here so that a claim embeds the very records the
/// document holds.
fn types_schema() -> Schema {
    Schema::new(
        "@types.v2",
        vec![
            FieldSchema::required(
                "moduleValues",
                Slot::list(record(vec![
                    FieldSchema::required("declaration", Slot::Str(None)),
                    FieldSchema::required("typeInfo", open_type()),
                ])),
            ),
            FieldSchema::required(
                "callables",
                Slot::list(record(vec![
                    FieldSchema::required("declaration", Slot::Str(None)),
                    FieldSchema::required("signature", signature_record()),
                ])),
            ),
            FieldSchema::required(
                "implementations",
                Slot::list(implementation_record()),
            ),
            FieldSchema::required("obligations", Slot::list(Slot::Opaque)),
        ],
    )
}

/// One implementation record of the `@types.v2` document, with where its
/// `impl` block is written.
#[derive(Clone, Debug)]
struct ImplementationEntry {
    /// The canonical bytes of `contract`.
    contract: String,
    /// The canonical bytes of `receiver`.
    receiver: String,
    /// The canonical bytes of the record.
    record: String,
    /// The source identity of the module the block is written in.
    source_id: String,
    /// The block's head.
    head: ByteSpan,
}

/// The implementation records the check could build, each as its canonical
/// bytes, read as the `@types.v2` document lists them.
#[derive(Clone, Debug, Default)]
struct TypesIndex {
    /// The implementation records, in the order the check lists them.
    implementations: Vec<ImplementationEntry>,
}

impl TypesIndex {
    /// The index of the encoded implementation records `written`, read under
    /// [`types_schema`]; `None` when one is no implementation record.
    fn read(written: &[WrittenImplementation]) -> Option<Self> {
        let schema = types_schema();
        let document = format!(
            "{{format = @types.v2 moduleValues = [] callables = [] implementations = [{}] obligations = []}}",
            written
                .iter()
                .map(|implementation| implementation.record.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        );
        // The slices below are taken from the canonical bytes, so that each
        // is the canonical bytes of its record.
        let first = decode(&schema, None, document.as_bytes()).into_parts().0?;
        let canonical = first.canonical_bytes();
        let decoded = decode(&schema, None, canonical.as_bytes()).into_parts().0?;
        let slice = |node: &TypedNode| -> Option<String> {
            canonical
                .get(node.span().start()..node.span().end())
                .map(str::to_owned)
        };
        let root = decoded.root();
        let entries = root.get("implementations")?.as_list()?;
        if entries.len() != written.len() {
            return None;
        }
        let mut index = Self::default();
        for (entry, site) in entries.iter().zip(written) {
            index.implementations.push(ImplementationEntry {
                contract: slice(entry.get("contract")?)?,
                receiver: slice(entry.get("receiver")?)?,
                record: slice(entry)?,
                source_id: site.source_id.as_ref().to_owned(),
                head: site.head,
            });
        }
        Some(index)
    }
}

/// One module of the snapshot, parsed, with its canonical form.
#[derive(Debug)]
struct ParsedModule {
    document: Document,
    canonical: Option<CanonicalDocument>,
}

/// Where a declaration is written: its module's source identity and its
/// span.
type Site<'a> = (&'a str, usize, usize);

fn site(origin: &SourceOrigin) -> Site<'_> {
    let span = origin.span();
    (origin.source_id(), span.start(), span.end())
}

/// What the claims of the embedded library's declarations read
/// ([`ClaimInputs::with_library`]). The checker keeps the header records of
/// the local modules only, so these come from the checked module set, which
/// holds every function, value, type, interface, and implementation of the
/// library under the same records.
#[derive(Debug)]
struct LibraryInputs<'a> {
    set: &'a CheckedModuleSet,
    modules: BTreeMap<String, ParsedModule>,
    /// The record of each function, by where it is declared.
    functions: BTreeMap<Site<'a>, &'a SignatureRecord>,
    /// The type of each module value, by where it is declared.
    values: BTreeMap<Site<'a>, &'a Type>,
    types: Option<TypesIndex>,
}

impl<'a> LibraryInputs<'a> {
    fn new(set: &'a CheckedModuleSet, input: &ResolveInput) -> Self {
        let options = SourceOptions {
            standard_library: true,
        };
        let modules = input
            .embedded()
            .modules()
            .iter()
            .map(|source| {
                let document = parse_source_with(
                    Some(source.source_id()),
                    source.bytes(),
                    options,
                );
                let canonical = CanonicalDocument::of_with(&document, options);
                (
                    source.source_id().to_owned(),
                    ParsedModule {
                        document,
                        canonical,
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        let functions = set
            .functions()
            .iter()
            .filter(|function| modules.contains_key(function.origin.source_id()))
            .map(|function| (site(&function.origin), &function.signature))
            .collect();
        let values = set
            .globals()
            .iter()
            .filter(|value| modules.contains_key(value.origin.source_id()))
            .map(|value| (site(&value.origin), &value.value_type))
            .collect();
        let types = library_implementations(set, &modules)
            .and_then(|written| TypesIndex::read(&written));
        Self {
            set,
            modules,
            functions,
            values,
            types,
        }
    }

    /// The identity of the type or interface `name` of `kind` in the module
    /// of `anchor`.
    fn type_id(anchor: &Anchor, kind: DeclarationKind, name: &str) -> Option<TypeId> {
        let seed = Anchor::new(
            anchor.package(),
            anchor.version(),
            anchor.module(),
            "",
            kind,
            name,
        )
        .identity();
        let module = anchor.module().strip_prefix('@')?;
        TypeId::new(format!("{module}.{name}"), seed.as_str()).ok()
    }

    /// The checked definition of the type `anchor` anchors.
    fn definition(&self, anchor: &Anchor) -> Option<&TypeDefinition> {
        let id = Self::type_id(anchor, DeclarationKind::Type, anchor.name())?;
        self.set.types().definition(&id)
    }

    /// The checked interface `name` of the module of `anchor`.
    fn interface(&self, anchor: &Anchor, name: &str) -> Option<&InterfaceDefinition> {
        let id = Self::type_id(anchor, DeclarationKind::Interface, name)?;
        self.set.interfaces().get(&id)
    }

    /// The signature record of `declaration`, as the check of a local module
    /// would keep it: a callable's, a module value's, or an interface's.
    fn signature(&self, declaration: &ResolvedDeclaration) -> Result<String, Omission> {
        let unknown = || {
            Omission::new(
                "the `signature` field is not decided: the checked library holds no signature record of it",
            )
        };
        let encoded = |record: &SignatureRecord| {
            record
                .encode()
                .map_err(|error| Omission::new(error.to_string()))
        };
        let span = declaration.span();
        let at = (declaration.source_id(), span.start(), span.end());
        if let Some(record) = self.functions.get(&at).copied() {
            return encoded(record);
        }
        if let Some(value) = self.values.get(&at) {
            let record = SignatureRecord::new(Vec::new(), (*value).clone())
                .map_err(|error| Omission::new(error.to_string()))?;
            return encoded(&record);
        }
        let anchor = declaration.anchor();
        if anchor.kind() == DeclarationKind::Interface {
            let interface =
                self.interface(anchor, anchor.name()).ok_or_else(unknown)?;
            return binders_signature(interface_binders(interface)?);
        }
        // An abstract member has no function of its own.
        if declaration.implementation().is_some() {
            return Err(unknown());
        }
        self.interface(anchor, anchor.owner())
            .and_then(|interface| interface.member(anchor.name()))
            .ok_or_else(unknown)
            .and_then(|member| encoded(&member.signature))
    }
}

/// The type parameters of `interface` with their bounds. The definition
/// keeps the names alone, and the binders of each member start with the
/// interface's own.
fn interface_binders(interface: &InterfaceDefinition) -> Result<&[Binder], Omission> {
    let count = interface.parameters().len();
    if count == 0 {
        return Ok(&[]);
    }
    interface
        .members()
        .first()
        .and_then(|member| member.signature.binders().get(..count))
        .ok_or_else(|| {
            Omission::new(
                "the `signature` field is not decided: no member states the bounds of the interface",
            )
        })
}

/// The implementation record of every `impl` block written in `modules`,
/// with where the block is written: a block's record is that of the
/// implementation a member of which is declared in it. `None` when a block
/// has none, so that no claim is written without one of its records.
fn library_implementations(
    set: &CheckedModuleSet,
    modules: &BTreeMap<String, ParsedModule>,
) -> Option<Vec<WrittenImplementation>> {
    let mut written = Vec::new();
    for (source_id, parsed) in modules {
        for declaration in module(&parsed.document)?.declarations() {
            let blocks = match declaration {
                Declaration::Type(owner) => owner.impls(),
                Declaration::Interface(owner) => owner.impls(),
                _ => continue,
            };
            for block in blocks {
                let span = block.node().span();
                let declares = |function: usize| {
                    set.functions().get(function).is_some_and(|function| {
                        function.origin.source_id() == source_id
                            && span.contains_span(function.origin.span())
                    })
                };
                let implementation = set.implementations().iter().find(|found| {
                    found.members().iter().any(|(_, member)| declares(*member))
                })?;
                written.push(WrittenImplementation {
                    source_id: Arc::from(source_id.as_str()),
                    head: span,
                    record: implementation.record().encode().ok()?,
                });
            }
        }
    }
    Some(written)
}

/// Why a declaration has no claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Omission(pub String);

impl Omission {
    fn new(reason: impl Into<String>) -> Self {
        Self(reason.into())
    }
}

/// What the claims of one checked snapshot read: the resolution, the records
/// the checker kept of each declaration ([`Facts::signature`]) and which of
/// them it decided ([`Facts::decided`]), the parsed modules with their
/// canonical forms, the entry facts of every binary target the check
/// covered, and the entry each binary target names.
#[derive(Debug)]
pub struct ClaimInputs<'a> {
    resolution: &'a Resolution,
    check: Option<&'a CheckResult>,
    entries: &'a [EntryFacts],
    types: Option<TypesIndex>,
    modules: BTreeMap<String, ParsedModule>,
    /// Each binary target of the project and the entry atom it names.
    targets: Vec<(String, String)>,
    /// The binary targets the check covered ([`ClaimInputs::covering`]).
    covered: Vec<String>,
    /// The embedded library ([`ClaimInputs::with_library`]).
    library: Option<LibraryInputs<'a>>,
}

impl<'a> ClaimInputs<'a> {
    /// The inputs of `snapshot` as `resolution` resolved it and the checker
    /// checked it: `check` is the checker's result, `None` when nothing was
    /// checked ([`crate::WorkspaceCheck::check`]), and `entries` the entry
    /// facts of the binary targets it covered
    /// ([`crate::WorkspaceCheck::entries`]).
    #[must_use]
    pub fn new(
        snapshot: &SourceSnapshot,
        resolution: &'a Resolution,
        check: Option<&'a CheckResult>,
        entries: &'a [EntryFacts],
    ) -> Self {
        let modules = snapshot
            .modules()
            .map(|file| {
                let document = parse_source(Some(file.source_id()), file.bytes());
                let canonical = CanonicalDocument::of(&document);
                (
                    file.source_id().to_owned(),
                    ParsedModule {
                        document,
                        canonical,
                    },
                )
            })
            .collect();
        let targets = snapshot
            .project()
            .project()
            .targets()
            .iter()
            .filter(|target| target.kind() == TargetKind::Bin)
            .filter_map(|target| {
                let (entry, _) = target.entry()?;
                Some((target.name().to_owned(), entry.to_owned()))
            })
            .collect();
        Self {
            resolution,
            check,
            entries,
            types: check
                .map(|check| check.facts().implementations())
                .and_then(TypesIndex::read),
            modules,
            targets,
            covered: Vec::new(),
            library: None,
        }
    }

    /// These inputs, with what the claims of the embedded library of `input`
    /// read, `input` being what the resolution resolved. Without it a
    /// declaration of the library has no claim, and so it is when the check
    /// lowered no module set.
    #[must_use]
    pub fn with_library(mut self, input: &ResolveInput) -> Self {
        self.library = self
            .check
            .and_then(CheckResult::module_set)
            .map(|set| LibraryInputs::new(set, input));
        self
    }

    /// The library's inputs, when `declaration` is one of its declarations.
    fn library_of(
        &self,
        declaration: &ResolvedDeclaration,
    ) -> Option<&LibraryInputs<'a>> {
        self.library
            .as_ref()
            .filter(|library| library.modules.contains_key(declaration.source_id()))
    }

    /// Every declaration these inputs claim: the snapshot's, and the
    /// library's when they hold it.
    fn declarations(&self) -> impl Iterator<Item = &'a ResolvedDeclaration> {
        let resolution = self.resolution;
        let library = match &self.library {
            Some(_) => resolution.library_declarations(),
            None => &[],
        };
        resolution.declarations().iter().chain(library)
    }

    /// These inputs, knowing that the check covered the binary targets named
    /// `covered`: the `targets` field of the entry of one of them whose entry
    /// facts the check did not decide is not decided either.
    #[must_use]
    pub fn covering(mut self, covered: &[String]) -> Self {
        self.covered = covered.to_vec();
        self
    }

    /// Whether `declaration` is declared in a module of the snapshot: a
    /// local unit or a dependency's, not the embedded standard library.
    #[must_use]
    pub fn declares(&self, declaration: &ResolvedDeclaration) -> bool {
        self.modules.contains_key(declaration.source_id())
    }

    /// The facts of the check.
    fn facts(&self) -> Result<&Facts, Omission> {
        self.check
            .map(CheckResult::facts)
            .ok_or_else(|| Omission::new("the snapshot was not checked"))
    }

    /// The implementation records of the modules `declaration` is one of:
    /// the snapshot's, or the library's.
    fn types(
        &self,
        declaration: &ResolvedDeclaration,
    ) -> Result<&TypesIndex, Omission> {
        let types = match self.library_of(declaration) {
            Some(library) => &library.types,
            None => &self.types,
        };
        types.as_ref().ok_or_else(|| {
            Omission::new(
                "the `implementations` field is not decided: an implementation record is no open encoding",
            )
        })
    }

    /// Whether every field of `declaration`'s claim computed from a header
    /// is decided ([`Facts::decided`]); the omission names the first field
    /// that is not: `members` when the header of a member is not decided,
    /// `implementations` when that of a member of one of its `impl` blocks
    /// is not, `signature` otherwise. An error in a body, or in another
    /// declaration, leaves every field decided.
    fn decided(&self, declaration: &ResolvedDeclaration) -> Result<(), Omission> {
        let facts = self.facts()?;
        if facts.decided(declaration.source_id(), declaration.span()) {
            return Ok(());
        }
        let undecided = |implemented: bool| {
            self.declarations().any(|inner| {
                inner.identity() != declaration.identity()
                    && inner.source_id() == declaration.source_id()
                    && declaration.span().contains_span(inner.span())
                    && inner.implementation().is_some() == implemented
                    && !facts.decided(inner.source_id(), inner.span())
            })
        };
        let field = if undecided(false) {
            "members"
        } else if undecided(true) {
            "implementations"
        } else {
            "signature"
        };
        Err(Omission::new(format!(
            "the `{field}` field is not decided: the check found an error it is computed from"
        )))
    }

    /// The signature record the check kept of `declaration`.
    fn signature(&self, declaration: &ResolvedDeclaration) -> Result<String, Omission> {
        if let Some(library) = self.library_of(declaration) {
            return library.signature(declaration);
        }
        self.facts()?
            .signature(declaration.identity().as_str())
            .map(str::to_owned)
            .ok_or_else(|| {
                Omission::new(
                    "the `signature` field is not decided: the check built no signature record of it",
                )
            })
    }

    /// The definition the check kept of the type `declaration`.
    fn definition(
        &self,
        declaration: &ResolvedDeclaration,
    ) -> Result<&TypeDefinition, Omission> {
        let definition = match self.library_of(declaration) {
            Some(library) => library.definition(declaration.anchor()),
            None => self.facts()?.definition(declaration.identity().as_str()),
        };
        definition.ok_or_else(|| {
            Omission::new(
                "the `signature` field is not decided: the check built no definition of the type",
            )
        })
    }

    /// The parsed module and canonical form `declaration` is written in.
    fn source(
        &self,
        declaration: &ResolvedDeclaration,
    ) -> Result<(Module<'_>, &CanonicalDocument), Omission> {
        let modules = match self.library_of(declaration) {
            Some(library) => &library.modules,
            None => &self.modules,
        };
        let parsed = modules.get(declaration.source_id()).ok_or_else(|| {
            Omission::new("the declaration is in no module of the snapshot")
        })?;
        let module = module(&parsed.document)
            .ok_or_else(|| Omission::new("the module is no source document"))?;
        let canonical = parsed
            .canonical
            .as_ref()
            .ok_or_else(|| Omission::new("the module has no canonical form"))?;
        Ok((module, canonical))
    }
}

/// A written declaration a claim reads from source.
enum Written<'a> {
    Callable(Callable<'a>),
    Type(TypeDecl<'a>),
}

/// The callable or type of `module` written at exactly `span`, members and
/// the members of an `impl` block included.
fn written_at<'a>(module: &Module<'a>, span: ByteSpan) -> Option<Written<'a>> {
    let callable = |callables: Vec<Callable<'a>>| {
        callables
            .into_iter()
            .find(|callable| callable.node().span() == span)
            .map(Written::Callable)
    };
    for declaration in module.declarations() {
        let found = match declaration {
            Declaration::Fn(c) | Declaration::Proc(c) if c.node().span() == span => {
                Some(Written::Callable(c))
            }
            Declaration::Type(t) if t.node().span() == span => Some(Written::Type(t)),
            Declaration::Type(t) => callable(t.members()).or_else(|| {
                t.impls()
                    .into_iter()
                    .find_map(|block| callable(block.members()))
            }),
            Declaration::Interface(i) => callable(i.members()).or_else(|| {
                i.impls()
                    .into_iter()
                    .find_map(|block| callable(block.members()))
            }),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

/// The canonical source text of `expression`, its prefixes included.
fn expression_text(canonical: &CanonicalDocument, expression: &Expr<'_>) -> String {
    let end = expression.node().span().end();
    let start = expression
        .prefixes()
        .first()
        .map_or(expression.node().span().start(), |prefix| {
            prefix.span().start()
        });
    canonical.text_at(ByteSpan::new(start, end))
}

/// The guard of `kind` with `predicate` and `consequence`.
fn guard(
    canonical: &CanonicalDocument,
    kind: &'static str,
    predicate: Option<Expr<'_>>,
    consequence: Option<Expr<'_>>,
) -> Result<ClaimGuard, Omission> {
    let predicate =
        predicate.ok_or_else(|| Omission::new("a guard has no predicate"))?;
    Ok(ClaimGuard {
        kind,
        predicate: expression_text(canonical, &predicate),
        consequence: consequence
            .map(|consequence| expression_text(canonical, &consequence)),
    })
}

/// Writes the labelled defaults and the guards of a written callable into
/// `parts`.
fn callable_parts(
    canonical: &CanonicalDocument,
    callable: &Callable<'_>,
    parts: &mut ClaimParts,
) -> Result<(), Omission> {
    parts.defaults = callable
        .labelled()
        .iter()
        .map(|(label, _, default)| {
            (label.text().to_owned(), expression_text(canonical, default))
        })
        .collect();
    for requires in callable.preconditions() {
        parts.guards.push(guard(
            canonical,
            "@requires",
            requires.predicate(),
            requires.consequence(),
        )?);
    }
    if let Some(ensures) = callable.ensures() {
        parts.guards.push(guard(
            canonical,
            "@ensures",
            ensures.predicate(),
            ensures.consequence(),
        )?);
    }
    Ok(())
}

/// The canonical bytes of the signature record of `definition`'s case
/// `name`: its owner's binders (06, "those of each enclosing declaration")
/// and, as `typeInfo`, the record of its fields, or the empty tuple for a
/// fieldless case.
fn case_signature(definition: &TypeDefinition, name: &str) -> Result<String, Omission> {
    let case = definition
        .case(name)
        .ok_or_else(|| Omission::new("the checked type has no such case"))?;
    let type_info = if let Some(arg) = case.positional() {
        Type::Tuple(vec![arg.clone()])
    } else if case.fields.is_empty() {
        Type::Tuple(Vec::new())
    } else {
        Type::Record(
            NamedTypes::new(case.fields.iter().cloned())
                .map_err(|error| Omission::new(error.to_string()))?,
        )
    };
    SignatureRecord::new(definition.parameters().to_vec(), type_info)
        .and_then(|record| {
            record
                .encode()
                .map_err(|error| IrError::InvalidType(error.to_string()))
        })
        .map_err(|error| Omission::new(error.to_string()))
}

/// The declarations whose owner is `owner` in `owner`'s module, outside
/// `impl` blocks: the members and cases of a type.
fn members_of<'a>(
    inputs: &'a ClaimInputs<'_>,
    owner: &ResolvedDeclaration,
) -> impl Iterator<Item = &'a ResolvedDeclaration> {
    let anchor = owner.anchor().clone();
    inputs.declarations().filter(move |member| {
        member.implementation().is_none()
            && member.anchor().package() == anchor.package()
            && member.anchor().version() == anchor.version()
            && member.anchor().module() == anchor.module()
            && member.anchor().owner() == anchor.name()
            && anchor.owner().is_empty()
    })
}

/// The implementation records of the `impl` blocks written in
/// `declaration`, as a claim lists them: every block whose head lies in the
/// declaration, each with the receiver the checker decided, whether or not
/// that receiver has a declaration.
fn implementations(
    inputs: &ClaimInputs<'_>,
    declaration: &ResolvedDeclaration,
) -> Result<Vec<(String, String, String)>, Omission> {
    Ok(inputs
        .types(declaration)?
        .implementations
        .iter()
        .filter(|entry| {
            entry.source_id == declaration.source_id()
                && declaration.span().contains_span(entry.head)
        })
        .map(|entry| {
            (
                entry.contract.clone(),
                entry.receiver.clone(),
                entry.record.clone(),
            )
        })
        .collect())
}

/// The `members` entry of each member of `owner`: a case, a `fn` or `proc`
/// member, or an associated type, each with its name and its own claim
/// identity. A member's claim reads its owner's definition and never its
/// owner's claim, so no claim depends on itself; a member with no claim
/// leaves the field undecided.
fn member_entries(
    inputs: &ClaimInputs<'_>,
    owner: &ResolvedDeclaration,
) -> Result<Option<Vec<ClaimMember>>, Omission> {
    let mut members = Vec::new();
    for member in members_of(inputs, owner) {
        let kind = member.anchor().kind().as_atom();
        if !matches!(kind, "@case" | "@fn" | "@proc" | "@associatedType") {
            continue;
        }
        let name = member.anchor().name();
        let claim = claim_of(member, inputs).map_err(|omission| {
            Omission::new(format!(
                "the `members` field is not decided: the member `{name}` has no claim: {}",
                omission.0
            ))
        })?;
        members.push(ClaimMember {
            name: name.to_owned(),
            claim: claim.identity(),
        });
    }
    Ok((!members.is_empty()).then_some(members))
}

/// The names of `fields`, in written order.
fn field_names(fields: &[(Ident<'_>, TypeExpr<'_>)]) -> Vec<String> {
    fields
        .iter()
        .map(|(name, _)| name.text().to_owned())
        .collect()
}

/// The `order` of the written type `written`: the fields of a record
/// written after `of`, or the cases, in declaration order; empty for any
/// other body.
fn type_order(written: &TypeDecl<'_>) -> Result<Vec<String>, Omission> {
    match written.body() {
        Some(TypeBody::Cases(cases)) => cases
            .iter()
            .map(|case| {
                case.name()
                    .map(|name| name.text().to_owned())
                    .ok_or_else(|| Omission::new("a case has no name"))
            })
            .collect(),
        Some(TypeBody::Of(of)) => Ok(match of.form() {
            Some(TypeForm::Record(fields)) => field_names(&fields),
            _ => Vec::new(),
        }),
        _ => Ok(Vec::new()),
    }
}

/// The `order` of the case `name` of the type written at `owner`'s span:
/// its fields in declaration order, empty for a case without fields.
fn case_order(
    inputs: &ClaimInputs<'_>,
    owner: &ResolvedDeclaration,
    name: &str,
) -> Result<Vec<String>, Omission> {
    let (module, _) = inputs.source(owner)?;
    let Some(Written::Type(written)) = written_at(&module, owner.span()) else {
        return Err(Omission::new("the case's type is not written at its span"));
    };
    let case = written
        .cases()
        .into_iter()
        .find(|case| case.name().is_some_and(|written| written.text() == name))
        .ok_or_else(|| Omission::new("the case is not written in its type"))?;
    Ok(case
        .fields()
        .map(|fields| field_names(&fields))
        .unwrap_or_default())
}

/// The canonical bytes of the signature record `{binders: …}` of a
/// declaration with no type to state: an interface or a variant type.
fn binders_signature(binders: &[Binder]) -> Result<String, Omission> {
    let binders =
        encode_binders(binders).map_err(|error| Omission::new(error.to_string()))?;
    Ok(format!("{{binders = {binders}}}"))
}

/// The claim parts of the interface `declaration`: its binders with their
/// bounds and no `typeInfo`, the implementations written in it, and its
/// members.
fn interface_parts(
    inputs: &ClaimInputs<'_>,
    declaration: &ResolvedDeclaration,
    parts: &mut ClaimParts,
) -> Result<(), Omission> {
    parts.signature = Some(inputs.signature(declaration)?);
    parts.implementations = implementations(inputs, declaration)?;
    parts.members = member_entries(inputs, declaration)?;
    Ok(())
}

/// The access of the representation of the type `declaration`, and the
/// canonical bytes of its signature record.
fn representation(
    inputs: &ClaimInputs<'_>,
    declaration: &ResolvedDeclaration,
) -> Result<(Visibility, String), Omission> {
    let definition = match inputs.definition(declaration) {
        Ok(definition) => definition,
        Err(omission) => {
            return compiler_type(inputs, declaration)?.ok_or(omission);
        }
    };
    let signature = match definition.representation_type() {
        Some(representation) => {
            SignatureRecord::new(definition.parameters().to_vec(), representation)
                .map_err(|error| Omission::new(error.to_string()))?
                .encode()
                .map_err(|error| Omission::new(error.to_string()))?
        }
        None => binders_signature(definition.parameters())?,
    };
    Ok((definition.representation(), signature))
}

/// The [`representation`] of a type of the library written
/// `of Intrinsic(@tag)`; `None` for any other. The compiler owns what it
/// holds, so the check has no definition of it and its signature has no type
/// to state: the record is its binders, as a variant type's is. Its
/// representation has the access written, else the type's own.
fn compiler_type(
    inputs: &ClaimInputs<'_>,
    declaration: &ResolvedDeclaration,
) -> Result<Option<(Visibility, String)>, Omission> {
    if inputs.library_of(declaration).is_none() {
        return Ok(None);
    }
    let (module, _) = inputs.source(declaration)?;
    let Some(Written::Type(written)) = written_at(&module, declaration.span()) else {
        return Ok(None);
    };
    if !matches!(written.body(), Some(TypeBody::Intrinsic(_))) {
        return Ok(None);
    }
    if written.given().is_some() {
        return Err(Omission::new(
            "the `signature` field is not decided: the check kept no bound of a compiler-owned type",
        ));
    }
    let binders = written
        .params()
        .iter()
        .map(|name| Binder::new(name.text(), None))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| Omission::new(error.to_string()))?;
    let public = written
        .representation()
        .or(written.visibility())
        .and_then(|section| section.tag())
        .is_some_and(|tag| tag.text() == "@public");
    let access = if public {
        Visibility::Public
    } else {
        Visibility::Private
    };
    Ok(Some((access, binders_signature(&binders)?)))
}

/// The claim parts of the type `declaration`.
fn type_parts(
    inputs: &ClaimInputs<'_>,
    declaration: &ResolvedDeclaration,
    parts: &mut ClaimParts,
) -> Result<(), Omission> {
    let (access, signature) = representation(inputs, declaration)?;
    parts.representation_access = Some(
        match access {
            Visibility::Public => "@public",
            Visibility::Private => "@private",
        }
        .to_owned(),
    );
    parts.signature = Some(signature);
    let (module, canonical) = inputs.source(declaration)?;
    let Some(Written::Type(written)) = written_at(&module, declaration.span()) else {
        return Err(Omission::new("the type is not written at its span"));
    };
    if let Some(invariant) = written.invariant() {
        parts.guards.push(guard(
            canonical,
            "@where",
            invariant.predicate(),
            invariant.consequence(),
        )?);
    }
    parts.order = Some(type_order(&written)?);
    parts.implementations = implementations(inputs, declaration)?;
    parts.members = member_entries(inputs, declaration)?;
    Ok(())
}

/// The target facts of every binary target whose entry is `declaration`.
fn target_facts(
    inputs: &ClaimInputs<'_>,
    declaration: &ResolvedDeclaration,
) -> Vec<TargetFact> {
    inputs
        .entries
        .iter()
        .filter(|facts| {
            let name = facts.signature().declaration();
            facts.signature().source_id() == declaration.source_id()
                && declaration.anchor().owner().is_empty()
                && declaration.span().start() <= name.start()
                && name.end() <= declaration.span().end()
        })
        .map(|facts| TargetFact {
            target: facts.target().to_owned(),
            effects: facts
                .ceiling()
                .roots()
                .iter()
                .map(|root| (format!("@{}", root.path()), root.seed().to_owned()))
                .collect(),
            bindings: facts
                .plan()
                .leaves
                .iter()
                .map(|leaf| ClaimBinding {
                    leaf: leaf.name.as_str().to_owned(),
                    recipe: leaf.recipe_identity.clone(),
                })
                .collect(),
        })
        .collect()
}

/// Whether the binary target whose entry atom is `atom` names
/// `declaration`: a top-level declaration of the module and name the atom
/// spells.
fn names_entry(atom: &str, declaration: &ResolvedDeclaration) -> bool {
    let path = atom.strip_prefix('@').unwrap_or(atom);
    path.rsplit_once('.').is_some_and(|(module, name)| {
        let anchor = declaration.anchor();
        anchor.owner().is_empty()
            && anchor.module().strip_prefix('@') == Some(module)
            && anchor.name() == name
    })
}

/// The claim of `declaration`, filled by its kind as
/// `docs/roadmap/v0.0.2/m3/spec-questions.md` Q3 and Q41 rule; every
/// omitted documented default is written as its value. A test's signature
/// record describes it as the procedure the runner calls: `{binders: []
/// typeInfo: {kind: @proc parameters: P labels: [:] result: @void effects:
/// R}}`, where `P` is the resolved `TestWorld` when `takes` is written and
/// `R` the resolved row.
///
/// A claim exists exactly when every field of its record is decided: each
/// is computed from the declaration's header, its members' headers, the
/// headers of the declarations those refer to, its canonical source text,
/// and the entry facts of each target it is the entry of. An error in a
/// body, or in another declaration, decides no field.
///
/// # Errors
///
/// The declaration has no claim, and the [`Omission`] says why, naming the
/// field that is not decided, or saying that the chapters do not fix the
/// claim of its kind.
pub fn claim_of(
    declaration: &ResolvedDeclaration,
    inputs: &ClaimInputs<'_>,
) -> Result<ClaimRecord, Omission> {
    let identity = declaration.identity().as_str();
    let kind = declaration.anchor().kind().as_atom();
    let mut parts = ClaimParts {
        declaration: identity.to_owned(),
        kind: kind.to_owned(),
        access: declaration.access().as_atom().to_owned(),
        ..ClaimParts::default()
    };
    inputs.decided(declaration)?;
    match kind {
        "@fn" | "@proc" => {
            parts.signature = Some(inputs.signature(declaration)?);
            let (module, canonical) = inputs.source(declaration)?;
            let Some(Written::Callable(written)) =
                written_at(&module, declaration.span())
            else {
                return Err(Omission::new("the callable is not written at its span"));
            };
            callable_parts(canonical, &written, &mut parts)?;
        }
        "@value" | "@test" => parts.signature = Some(inputs.signature(declaration)?),
        "@type" => type_parts(inputs, declaration, &mut parts)?,
        "@case" => {
            let owner = inputs
                .declarations()
                .find(|owner| {
                    owner.anchor().kind().as_atom() == "@type"
                        && owner.anchor().package() == declaration.anchor().package()
                        && owner.anchor().version() == declaration.anchor().version()
                        && owner.anchor().module() == declaration.anchor().module()
                        && owner.anchor().owner().is_empty()
                        && owner.anchor().name() == declaration.anchor().owner()
                })
                .ok_or_else(|| Omission::new("the case has no owning type"))?;
            let definition = inputs.definition(owner)?;
            parts.signature =
                Some(case_signature(definition, declaration.anchor().name())?);
            parts.order = Some(case_order(inputs, owner, declaration.anchor().name())?);
        }
        "@associatedType" => {}
        "@interface" => interface_parts(inputs, declaration, &mut parts)?,
        _ => {
            return Err(Omission::new(format!(
                "the chapters fix no claim of a declaration of kind `{kind}`"
            )));
        }
    }
    parts.targets = target_facts(inputs, declaration);
    if let Some((target, _)) = inputs.targets.iter().find(|(target, entry)| {
        inputs.covered.contains(target)
            && names_entry(entry, declaration)
            && parts.targets.iter().all(|fact| fact.target != *target)
    }) {
        return Err(Omission::new(format!(
            "the `targets` field is not decided: the check decided no entry facts of the target `{target}`"
        )));
    }
    ClaimRecord::new(&parts).map_err(|error| Omission::new(error.to_string()))
}
