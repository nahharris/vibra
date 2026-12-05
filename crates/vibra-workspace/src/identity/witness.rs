//! The `@witness.v2` record of a recursive group of declarations and its
//! witness identity.
//!
//! `docs/spec/05-tooling.md`, "Snapshot, claim and witness identity": a
//! record covers one recursive group, a maximal set of declarations each of
//! whose bodies reaches every other through resolved references, and every
//! member has the group's witness identity. A member carries its canonical
//! path, its identity, the canonical source text of the whole declaration,
//! one `uses` entry per name token of that text that resolution binds, and
//! one `choices` entry per site where the checker chose what the source does
//! not spell. `dependencies` names, with its group's witness, every
//! declaration outside the group that a use or a choice names, so a change to
//! anything a declaration resolves to or selects, however far, changes its
//! witness.
//!
//! The graph has a node per declaration of every unit, the embedded
//! library's and the dependency packages' included, and per `impl` block,
//! which a `@conformance` choice names. Its edges are the resolver's
//! references ([`Resolution::references`] and
//! [`Resolution::library_references`]) and the checker's checked edges
//! ([`CheckedEdge`]), each from every declaration whose span holds the
//! reference or the site, so a member's references and choices are also its
//! owner's: the owner's text holds the member's. The groups are the strongly
//! connected components of that graph, found by an iterative Tarjan over an
//! explicit stack and numbered in reverse topological order, so the witness
//! of a dependency exists before its dependent's and no witness depends on
//! itself.
//!
//! A body is the canonical text of step 07 (`vibra_fmt::fragment`), one
//! [`CanonicalDocument`] per module, and every ordinal a use or a choice
//! records is the ordinal that canonical text gives the first token of the
//! span resolution or the checker bound: an empty section the formatter drops
//! and an atom it respells change no surviving token's ordinal. The canonical
//! bytes are those of the record read back under [`witness_schema`].

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

use sha2::{Digest, Sha256};
use vibra_diagnostics::{ByteSpan, Diagnostic};
use vibra_fmt::fragment::CanonicalDocument;
use vibra_resolve::{
    DeclarationKind, Resolution, ResolveInput, ResolvedDeclaration, ResolvedReference,
    implementation_identity,
};
use vibra_syntax::source::Impl;
use vibra_syntax::{
    CstNode, Declaration, Document, FieldSchema, IntegerSuffix, RecordSchema, Schema,
    Slot, SourceOptions, TypedNode, canonical_string, decode, module,
    parse_source_with,
};
use vibra_types::{CheckedEdge, EdgeKind};

/// The format atom of a witness record.
pub const WITNESS_FORMAT: &str = "@witness.v2";

/// The framing text a witness identity hashes before its record.
const FRAMING: &[u8] = b"vibraWitnessIdentityV2";

/// The kind atoms of a choice, in the chapter's order.
const EDGE_KINDS: [&str; 4] = [
    "@implementationMember",
    "@defaultMember",
    "@conformance",
    "@generatedMember",
];

/// The schema of `@witness.v2`: `members`, then `dependencies`, each field
/// of a member and of a use, a choice, and a dependency in the chapter's
/// order.
#[must_use]
pub fn witness_schema() -> Schema {
    let text = || Slot::Str(None);
    let ordinal = || Slot::Integer(IntegerSuffix::U64);
    let used = Slot::Record(RecordSchema::new(vec![
        FieldSchema::required("token", ordinal()),
        FieldSchema::required("declaration", text()),
    ]));
    let choice = Slot::Record(RecordSchema::new(vec![
        FieldSchema::required("site", ordinal()),
        FieldSchema::required("kind", Slot::AtomOf(EDGE_KINDS.to_vec())),
        FieldSchema::required("declaration", text()),
        FieldSchema::required("instantiation", text()),
    ]));
    let member = Slot::Record(RecordSchema::new(vec![
        FieldSchema::required("path", Slot::Atom(None)),
        FieldSchema::required("declaration", text()),
        FieldSchema::required("body", text()),
        FieldSchema::required("uses", Slot::list(used)),
        FieldSchema::required("choices", Slot::list(choice)),
    ]));
    let dependency = Slot::Record(RecordSchema::new(vec![
        FieldSchema::required("declaration", text()),
        FieldSchema::required("witness", text()),
    ]));
    Schema::new(
        WITNESS_FORMAT,
        vec![
            FieldSchema::required("members", Slot::list(member)),
            FieldSchema::required("dependencies", Slot::list(dependency)),
        ],
    )
}

/// Why no witness could be computed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WitnessError {
    /// A module has no canonical form: its reader reported a diagnostic, or
    /// it is not valid UTF-8, so no declaration of it has a canonical text.
    NoCanonicalForm {
        /// The module's source identity.
        source_id: String,
    },
    /// No node of its module covers a declaration's span exactly.
    NoNode {
        /// The module's source identity.
        source_id: String,
        /// The declaration's span.
        span: ByteSpan,
    },
    /// An implementation block has the identity of another node. Two
    /// declarations of one identity are no nodes instead.
    DuplicateIdentity {
        /// The identity.
        declaration: String,
    },
    /// A record does not read back under [`witness_schema`].
    Schema(Vec<Diagnostic>),
    /// The groups do not form an acyclic graph in their order: the group at
    /// this position depends on itself or on a later group.
    Cyclic {
        /// The position of the group.
        group: usize,
    },
}

impl fmt::Display for WitnessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCanonicalForm { source_id } => {
                write!(formatter, "`{source_id}` has no canonical form")
            }
            Self::NoNode { source_id, span } => write!(
                formatter,
                "no node of `{source_id}` spans {}..{}",
                span.start(),
                span.end()
            ),
            Self::DuplicateIdentity { declaration } => {
                write!(formatter, "two declarations are `{declaration}`")
            }
            Self::Schema(diagnostics) => write!(
                formatter,
                "a witness record does not read back under its schema: {diagnostics:?}"
            ),
            Self::Cyclic { group } => {
                write!(
                    formatter,
                    "group {group} depends on itself or a later group"
                )
            }
        }
    }
}

impl std::error::Error for WitnessError {}

/// One name token of a body that resolution binds.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Use {
    /// The token's ordinal in the canonical text of the body.
    pub token: u64,
    /// The identity it binds to.
    pub declaration: String,
}

/// One choice the checker made in a body that the source does not spell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The ordinal of the first token of the site in the canonical text of
    /// the body.
    pub site: u64,
    /// What was chosen.
    pub kind: EdgeKind,
    /// The chosen identity.
    pub declaration: String,
    /// The canonical text of the receiver and type arguments the choice was
    /// made at.
    pub instantiation: String,
}

impl Choice {
    /// The order of choices: by site, then kind, identity, and
    /// instantiation.
    fn key(&self) -> (u64, &'static str, &str, &str) {
        (
            self.site,
            self.kind.as_atom(),
            &self.declaration,
            &self.instantiation,
        )
    }
}

/// One member of a witness record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    /// Its canonical path, an atom, `@` included.
    pub path: String,
    /// Its identity.
    pub declaration: String,
    /// The canonical source text of the whole declaration.
    pub body: String,
    /// The name tokens of `body` that resolution binds, in token order.
    pub uses: Vec<Use>,
    /// The choices of the checker in `body`, in site order.
    pub choices: Vec<Choice>,
}

/// One declaration outside a group that a use or a choice of a member
/// names.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Dependency {
    /// Its identity.
    pub declaration: String,
    /// The witness identity of its own group.
    pub witness: String,
}

/// A `@witness.v2` record and its canonical bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WitnessRecord {
    members: Vec<Member>,
    dependencies: Vec<Dependency>,
    bytes: String,
}

impl WitnessRecord {
    /// The record of `members` and `dependencies`, each list put in the
    /// chapter's order: members by the UTF-8 bytes of their path, a member's
    /// uses by token and its choices by site, dependencies by identity. Its
    /// canonical bytes are those of its text read back under
    /// [`witness_schema`].
    ///
    /// # Errors
    ///
    /// [`WitnessError::Schema`] when the text does not read back, such as for
    /// a path that is not an atom.
    pub fn new(
        mut members: Vec<Member>,
        mut dependencies: Vec<Dependency>,
    ) -> Result<Self, WitnessError> {
        members.sort_by(|left, right| left.path.as_bytes().cmp(right.path.as_bytes()));
        for member in &mut members {
            member.uses.sort();
            member.uses.dedup();
            member
                .choices
                .sort_by(|left, right| left.key().cmp(&right.key()));
            member.choices.dedup();
        }
        dependencies.sort();
        dependencies.dedup();
        let text = record_text(&members, &dependencies);
        let (document, diagnostics) =
            decode(&witness_schema(), None, text.as_bytes()).into_parts();
        let document = document.ok_or(WitnessError::Schema(diagnostics))?;
        Ok(Self {
            members,
            dependencies,
            bytes: document.canonical_bytes(),
        })
    }

    /// Reads a `@witness.v2` document.
    ///
    /// # Errors
    ///
    /// The diagnostics of a document that does not read under
    /// [`witness_schema`].
    pub fn decode(
        source_id: Option<&str>,
        bytes: &[u8],
    ) -> Result<Self, Vec<Diagnostic>> {
        let (document, diagnostics) =
            decode(&witness_schema(), source_id, bytes).into_parts();
        let document = document.ok_or(diagnostics)?;
        let root = document.root();
        let list = |node: &TypedNode, name: &str| -> Vec<TypedNode> {
            node.get(name)
                .and_then(TypedNode::as_list)
                .map(<[TypedNode]>::to_vec)
                .unwrap_or_default()
        };
        let text = |node: &TypedNode, name: &str| -> String {
            node.get(name)
                .and_then(|value| value.as_str().or_else(|| value.as_atom()))
                .unwrap_or_default()
                .to_owned()
        };
        let ordinal = |node: &TypedNode, name: &str| -> u64 {
            node.get(name)
                .and_then(TypedNode::as_integer)
                .and_then(|value| u64::try_from(value).ok())
                .unwrap_or_default()
        };
        let members = list(root, "members")
            .iter()
            .map(|member| Member {
                path: text(member, "path"),
                declaration: text(member, "declaration"),
                body: text(member, "body"),
                uses: list(member, "uses")
                    .iter()
                    .map(|used| Use {
                        token: ordinal(used, "token"),
                        declaration: text(used, "declaration"),
                    })
                    .collect(),
                choices: list(member, "choices")
                    .iter()
                    .filter_map(|choice| {
                        Some(Choice {
                            site: ordinal(choice, "site"),
                            kind: edge_kind(&text(choice, "kind"))?,
                            declaration: text(choice, "declaration"),
                            instantiation: text(choice, "instantiation"),
                        })
                    })
                    .collect(),
            })
            .collect();
        let dependencies = list(root, "dependencies")
            .iter()
            .map(|dependency| Dependency {
                declaration: text(dependency, "declaration"),
                witness: text(dependency, "witness"),
            })
            .collect();
        Ok(Self {
            members,
            dependencies,
            bytes: document.canonical_bytes(),
        })
    }

    /// The members, by path.
    #[must_use]
    pub fn members(&self) -> &[Member] {
        &self.members
    }

    /// The dependencies, by identity.
    #[must_use]
    pub fn dependencies(&self) -> &[Dependency] {
        &self.dependencies
    }

    /// The canonical bytes: one line, no trailing newline.
    #[must_use]
    pub fn canonical_bytes(&self) -> &str {
        &self.bytes
    }

    /// The witness identity: `sha256:` and the lower-case hexadecimal
    /// SHA-256 of `vibraWitnessIdentityV2`, one zero byte, and the canonical
    /// bytes.
    #[must_use]
    pub fn identity(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(FRAMING);
        hasher.update([0u8]);
        hasher.update(self.bytes.as_bytes());
        let mut text = String::from("sha256:");
        for byte in hasher.finalize() {
            let _ = write!(text, "{byte:02x}");
        }
        text
    }
}

/// The edge kind spelled `atom`.
fn edge_kind(atom: &str) -> Option<EdgeKind> {
    Some(match atom {
        "@implementationMember" => EdgeKind::ImplementationMember,
        "@defaultMember" => EdgeKind::DefaultMember,
        "@conformance" => EdgeKind::Conformance,
        "@generatedMember" => EdgeKind::GeneratedMember,
        _ => return None,
    })
}

/// The VIBON text of a record, which [`witness_schema`] reads back.
fn record_text(members: &[Member], dependencies: &[Dependency]) -> String {
    let mut out = format!("{{format: {WITNESS_FORMAT} members: [");
    for (index, member) in members.iter().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        let _ = write!(
            out,
            "{{path: {} declaration: {} body: {} uses: [",
            member.path,
            canonical_string(&member.declaration),
            canonical_string(&member.body)
        );
        for (index, used) in member.uses.iter().enumerate() {
            if index > 0 {
                out.push(' ');
            }
            let _ = write!(
                out,
                "{{token: {}u64 declaration: {}}}",
                used.token,
                canonical_string(&used.declaration)
            );
        }
        out.push_str("] choices: [");
        for (index, choice) in member.choices.iter().enumerate() {
            if index > 0 {
                out.push(' ');
            }
            let _ = write!(
                out,
                "{{site: {}u64 kind: {} declaration: {} instantiation: {}}}",
                choice.site,
                choice.kind.as_atom(),
                canonical_string(&choice.declaration),
                canonical_string(&choice.instantiation)
            );
        }
        out.push_str("]}");
    }
    out.push_str("] dependencies: [");
    for (index, dependency) in dependencies.iter().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        let _ = write!(
            out,
            "{{declaration: {} witness: {}}}",
            canonical_string(&dependency.declaration),
            canonical_string(&dependency.witness)
        );
    }
    out.push_str("]}");
    out
}

/// One recursive group: its members' identities, by path, and the
/// positions of the groups its members depend on, each earlier than its
/// own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// The members' identities, in the order of their paths.
    pub members: Vec<String>,
    /// The positions of the groups a use or a choice of a member names,
    /// other than this one.
    pub dependencies: BTreeSet<usize>,
}

/// The witness of every declaration of a workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Witnesses {
    groups: Vec<Group>,
    records: Vec<WitnessRecord>,
    identities: Vec<String>,
    group_of: BTreeMap<String, usize>,
    /// Why each group has no witness, by position: `None` for a group that
    /// has one ([`Witnesses::settle`]).
    undecided: Vec<Option<String>>,
}

impl Witnesses {
    /// Decides which groups have a witness, along the dependency graph in
    /// reverse topological order: a group has one exactly when `unsound`
    /// finds no reason against any of its members and every group it
    /// depends on has one. A group that depends on one with no witness has
    /// none, and the reason names the first member of that group.
    pub(crate) fn settle(&mut self, unsound: impl Fn(&str) -> Option<String>) {
        let mut undecided: Vec<Option<String>> = Vec::with_capacity(self.groups.len());
        for group in &self.groups {
            let reason = group
                .members
                .iter()
                .find_map(|member| unsound(member))
                .or_else(|| {
                    group.dependencies.iter().find_map(|dependency| {
                        undecided.get(*dependency)?.as_ref()?;
                        let named = self.groups.get(*dependency)?.members.first()?;
                        Some(format!("its dependency `{named}` has no witness"))
                    })
                });
            undecided.push(reason);
        }
        self.undecided = undecided;
    }

    /// Why the group of `declaration` has no witness, when it has none.
    #[must_use]
    pub fn undecided(&self, declaration: &str) -> Option<&str> {
        self.undecided.get(self.group(declaration)?)?.as_deref()
    }

    /// The groups, in reverse topological order: every group a group
    /// depends on comes before it.
    #[must_use]
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// The record of each group, in the order of [`groups`](Self::groups).
    #[must_use]
    pub fn records(&self) -> &[WitnessRecord] {
        &self.records
    }

    /// The position of the group of `declaration`, by its identity.
    #[must_use]
    pub fn group(&self, declaration: &str) -> Option<usize> {
        self.group_of.get(declaration).copied()
    }

    /// The record of the group of `declaration`: its members' text and the
    /// names they bind, written whether or not the group has a witness
    /// ([`witness`](Self::witness)).
    #[must_use]
    pub fn record(&self, declaration: &str) -> Option<&WitnessRecord> {
        self.records.get(self.group(declaration)?)
    }

    /// The witness identity of `declaration`: its group's, when it has one
    /// ([`undecided`](Self::undecided)).
    #[must_use]
    pub fn witness(&self, declaration: &str) -> Option<&str> {
        let group = self.group(declaration)?;
        self.decided(group)
            .then(|| self.identities.get(group).map(String::as_str))?
    }

    /// Every declaration that has a witness and its witness identity, by
    /// declaration.
    pub fn declarations(&self) -> impl Iterator<Item = (&str, &str)> {
        self.group_of.iter().filter_map(|(declaration, group)| {
            self.decided(*group).then(|| {
                Some((declaration.as_str(), self.identities.get(*group)?.as_str()))
            })?
        })
    }

    /// Whether the group at `group` has a witness.
    fn decided(&self, group: usize) -> bool {
        self.undecided.get(group).is_none_or(Option::is_none)
    }
}

/// One module the graph reads: its document and its canonical form.
struct Source {
    source_id: String,
    document: Document,
    canonical: Option<CanonicalDocument>,
}

/// One node of the graph: a declaration or an `impl` block.
struct Node {
    identity: String,
    path: String,
    source: usize,
    span: ByteSpan,
}

/// What a node's text binds: its uses, by span, and its choices, by site.
#[derive(Default)]
struct Bound<'a> {
    uses: Vec<&'a ResolvedReference>,
    choices: Vec<&'a CheckedEdge>,
}

/// The reference graph of a workspace: its nodes and, for each, what its
/// text binds and the nodes those name.
struct Graph<'a> {
    sources: Vec<Source>,
    nodes: Vec<Node>,
    bound: Vec<Bound<'a>>,
    edges: Vec<BTreeSet<usize>>,
    index: BTreeMap<String, usize>,
}

/// The canonical path of a resolved declaration: its module, its owner, the
/// `impl` block it is a member of, and its name, a test's as a string part.
fn declaration_path(declaration: &ResolvedDeclaration) -> String {
    let anchor = declaration.anchor();
    let mut path = anchor.module().to_owned();
    if !anchor.owner().is_empty() {
        let _ = write!(path, ".{}", anchor.owner());
    }
    if let Some(block) = declaration.implementation() {
        let _ = write!(path, ".impl.{}", canonical_string(block));
    }
    if anchor.kind() == DeclarationKind::Test {
        let _ = write!(path, ".{}", canonical_string(anchor.name()));
    } else {
        let _ = write!(path, ".{}", anchor.name());
    }
    path
}

/// Every module of `input`: the local units', read with the ordinary
/// reader, and the embedded library's, read with its own.
fn sources(input: &ResolveInput) -> Vec<Source> {
    let local = input
        .units()
        .iter()
        .flat_map(|unit| unit.modules())
        .map(|module| (module, SourceOptions::default()));
    let library = input.embedded().modules().iter().map(|module| {
        (
            module,
            SourceOptions {
                standard_library: true,
            },
        )
    });
    local
        .chain(library)
        .map(|(module, options)| {
            let document =
                parse_source_with(Some(module.source_id()), module.bytes(), options);
            let canonical = CanonicalDocument::of_with(&document, options);
            Source {
                source_id: module.source_id().to_owned(),
                document,
                canonical,
            }
        })
        .collect()
}

/// The `impl` blocks of the module `source`, each with its identity, its
/// path, and its span: the one derivation of the resolver's anchor
/// ([`crate::slot::block_name`], [`implementation_identity`]) under the
/// anchor of the type or interface that holds it, `owners` by span.
fn implementation_blocks(
    source: &Source,
    at: usize,
    owners: &BTreeMap<(usize, usize, usize), &ResolvedDeclaration>,
) -> Vec<Node> {
    let mut blocks = Vec::new();
    let Some(view) = module(&source.document) else {
        return blocks;
    };
    let text = view.text();
    for declaration in view.declarations() {
        let impls: Vec<Impl<'_>> = match &declaration {
            Declaration::Type(owner) => owner.impls(),
            Declaration::Interface(owner) => owner.impls(),
            _ => continue,
        };
        let span = declaration.construct().span();
        let Some(owner) = owners.get(&(at, span.start(), span.end())) else {
            continue;
        };
        let anchor = owner.anchor();
        for block in impls {
            let block_span = block.node().span();
            let Some(name) = crate::slot::block_name(text, block) else {
                continue;
            };
            let identity = implementation_identity(
                anchor.package(),
                anchor.version(),
                anchor.module(),
                anchor.name(),
                &name,
            );
            blocks.push(Node {
                identity: identity.as_str().to_owned(),
                path: format!(
                    "{}.{}.impl.{}",
                    anchor.module(),
                    anchor.name(),
                    canonical_string(&name)
                ),
                source: at,
                span: block_span,
            });
        }
    }
    blocks
}

/// The items of `items`, sorted by `(source, start)`, that lie in `span` of
/// the source `source`.
fn within<'a, T>(
    items: &[(usize, ByteSpan, &'a T)],
    source: usize,
    span: ByteSpan,
) -> impl Iterator<Item = &'a T> {
    let first = items
        .partition_point(|(at, item, _)| (*at, item.start()) < (source, span.start()));
    items
        .get(first..)
        .unwrap_or_default()
        .iter()
        .take_while(move |(at, item, _)| *at == source && item.start() <= span.end())
        .filter(move |(_, item, _)| item.end() <= span.end())
        .map(|(_, _, value)| *value)
}

impl<'a> Graph<'a> {
    /// The graph of `input`, resolved as `resolution`, with the checked
    /// `edges`: one pass over the references and one over the edges.
    fn build(
        input: &ResolveInput,
        resolution: &'a Resolution,
        edges: &'a [CheckedEdge],
    ) -> Result<Self, WitnessError> {
        let sources = sources(input);
        let source_of: BTreeMap<&str, usize> = sources
            .iter()
            .enumerate()
            .map(|(at, source)| (source.source_id.as_str(), at))
            .collect();
        let declarations: Vec<(usize, &ResolvedDeclaration)> = resolution
            .declarations()
            .iter()
            .chain(resolution.library_declarations())
            .filter_map(|declaration| {
                Some((*source_of.get(declaration.source_id())?, declaration))
            })
            .collect();
        // Two declarations of one identity, which only a rejected program
        // holds, are no node: neither is in a group, so neither has a
        // witness, and every other declaration keeps its own.
        let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
        for (_, declaration) in &declarations {
            *seen.entry(declaration.identity().as_str()).or_default() += 1;
        }
        let declarations = declarations
            .into_iter()
            .filter(|(_, declaration)| {
                seen.get(declaration.identity().as_str()).copied() == Some(1)
            })
            .collect::<Vec<_>>();
        let owners: BTreeMap<(usize, usize, usize), &ResolvedDeclaration> =
            declarations
                .iter()
                .filter(|(_, declaration)| {
                    matches!(
                        declaration.anchor().kind(),
                        DeclarationKind::Type | DeclarationKind::Interface
                    ) && declaration.anchor().owner().is_empty()
                })
                .map(|(at, declaration)| {
                    let span = declaration.span();
                    ((*at, span.start(), span.end()), *declaration)
                })
                .collect();
        let mut nodes: Vec<Node> = declarations
            .iter()
            .map(|(at, declaration)| Node {
                identity: declaration.identity().as_str().to_owned(),
                path: declaration_path(declaration),
                source: *at,
                span: declaration.span(),
            })
            .collect();
        for (at, source) in sources.iter().enumerate() {
            nodes.extend(implementation_blocks(source, at, &owners));
        }
        let mut index = BTreeMap::new();
        for (at, node) in nodes.iter().enumerate() {
            if index.insert(node.identity.clone(), at).is_some() {
                return Err(WitnessError::DuplicateIdentity {
                    declaration: node.identity.clone(),
                });
            }
        }

        // One pass over the references and one over the checked edges, each
        // keyed by its module and span.
        let mut references: Vec<(usize, ByteSpan, &ResolvedReference)> = resolution
            .references()
            .iter()
            .chain(resolution.library_references())
            .filter_map(|reference| {
                Some((
                    *source_of.get(reference.source_id())?,
                    reference.span(),
                    reference,
                ))
            })
            .collect();
        references.sort_by_key(|(at, span, _)| (*at, span.start(), span.end()));
        let mut sites: Vec<(usize, ByteSpan, &CheckedEdge)> = edges
            .iter()
            .filter_map(|edge| {
                Some((*source_of.get(&*edge.site.source_id)?, edge.site.span, edge))
            })
            .collect();
        sites.sort_by_key(|(at, span, _)| (*at, span.start(), span.end()));

        let mut bound = Vec::with_capacity(nodes.len());
        let mut graph_edges = Vec::with_capacity(nodes.len());
        for node in &nodes {
            let found = Bound {
                uses: within(&references, node.source, node.span).collect(),
                choices: within(&sites, node.source, node.span).collect(),
            };
            let targets = found
                .uses
                .iter()
                .map(|reference| reference.to().as_str())
                .chain(found.choices.iter().map(|edge| edge.to.as_str()))
                .filter_map(|to| index.get(to).copied())
                .collect::<BTreeSet<usize>>();
            bound.push(found);
            graph_edges.push(targets);
        }
        Ok(Self {
            sources,
            nodes,
            bound,
            edges: graph_edges,
            index,
        })
    }

    /// The strongly connected components, by an iterative Tarjan over an
    /// explicit stack: each component is complete when its root's search
    /// ends, after every component it reaches, so the components come in
    /// reverse topological order.
    fn components(&self) -> Vec<Vec<usize>> {
        const UNSEEN: usize = usize::MAX;
        let count = self.nodes.len();
        let mut order = vec![UNSEEN; count];
        let mut low = vec![0usize; count];
        let mut on_stack = vec![false; count];
        let mut stack: Vec<usize> = Vec::new();
        let mut components = Vec::new();
        let mut next = 0usize;
        // The search path: each node with the successors it has not yet
        // visited.
        let mut path: Vec<(usize, std::collections::btree_set::Iter<'_, usize>)> =
            Vec::new();
        for root in 0..count {
            if order.get(root) != Some(&UNSEEN) {
                continue;
            }
            let Some(successors) = self.edges.get(root) else {
                continue;
            };
            set(&mut order, root, next);
            set(&mut low, root, next);
            next += 1;
            stack.push(root);
            set(&mut on_stack, root, true);
            path.push((root, successors.iter()));
            while let Some((node, successors)) = path.last_mut() {
                let node = *node;
                if let Some(&successor) = successors.next() {
                    if order.get(successor) == Some(&UNSEEN) {
                        set(&mut order, successor, next);
                        set(&mut low, successor, next);
                        next += 1;
                        stack.push(successor);
                        set(&mut on_stack, successor, true);
                        if let Some(further) = self.edges.get(successor) {
                            path.push((successor, further.iter()));
                        }
                    } else if on_stack.get(successor) == Some(&true) {
                        let reached = order.get(successor).copied().unwrap_or(UNSEEN);
                        lower(&mut low, node, reached);
                    }
                    continue;
                }
                path.pop();
                let own = low.get(node).copied().unwrap_or(UNSEEN);
                if let Some((parent, _)) = path.last() {
                    lower(&mut low, *parent, own);
                }
                if Some(&own) == order.get(node) {
                    let mut component = Vec::new();
                    while let Some(member) = stack.pop() {
                        set(&mut on_stack, member, false);
                        component.push(member);
                        if member == node {
                            break;
                        }
                    }
                    components.push(component);
                }
            }
        }
        components
    }
}

/// Sets `values[at]` to `value`.
fn set<T>(values: &mut [T], at: usize, value: T) {
    if let Some(slot) = values.get_mut(at) {
        *slot = value;
    }
}

/// Lowers `low[at]` to `value` when `value` is lower.
fn lower(low: &mut [usize], at: usize, value: usize) {
    if let Some(slot) = low.get_mut(at)
        && value < *slot
    {
        *slot = value;
    }
}

/// The groups of `input`, resolved as `resolution`, with the checked
/// `edges`, in reverse topological order. The component graph is checked to
/// be acyclic in that order after construction.
///
/// # Errors
///
/// [`WitnessError::DuplicateIdentity`] for an implementation block with the
/// identity of another node; [`WitnessError::Cyclic`] if the components were not
/// found in reverse topological order.
pub fn groups(
    input: &ResolveInput,
    resolution: &Resolution,
    edges: &[CheckedEdge],
) -> Result<Vec<Group>, WitnessError> {
    let graph = Graph::build(input, resolution, edges)?;
    Ok(grouped(&graph)?.0)
}

/// The groups of `graph` and the group of each node.
fn grouped(graph: &Graph<'_>) -> Result<(Vec<Group>, Vec<usize>), WitnessError> {
    let components = graph.components();
    let mut group_of = vec![usize::MAX; graph.nodes.len()];
    for (at, component) in components.iter().enumerate() {
        for member in component {
            set(&mut group_of, *member, at);
        }
    }
    let mut groups = Vec::with_capacity(components.len());
    for (at, component) in components.iter().enumerate() {
        let mut members: Vec<&Node> = component
            .iter()
            .filter_map(|member| graph.nodes.get(*member))
            .collect();
        members.sort_by(|left, right| left.path.as_bytes().cmp(right.path.as_bytes()));
        let dependencies: BTreeSet<usize> = component
            .iter()
            .filter_map(|member| graph.edges.get(*member))
            .flatten()
            .filter_map(|target| group_of.get(*target).copied())
            .filter(|group| *group != at)
            .collect();
        if dependencies.iter().any(|group| *group >= at) {
            return Err(WitnessError::Cyclic { group: at });
        }
        groups.push(Group {
            members: members.iter().map(|node| node.identity.clone()).collect(),
            dependencies,
        });
    }
    Ok((groups, group_of))
}

/// The witness of every declaration of `input`, resolved as `resolution`,
/// with the checked `edges` of its check: the groups in reverse topological
/// order, each hashed once its dependencies' witnesses are known.
///
/// The edges of a workspace that does not resolve are those of what
/// resolved; a group whose members are not all sound has no witness once
/// the identities settle it, whatever its record holds.
///
/// # Errors
///
/// [`WitnessError::NoCanonicalForm`] when a module has no canonical form,
/// [`WitnessError::NoNode`] when a declaration's span is no node of its
/// module, and the errors of [`groups`].
pub fn witnesses(
    input: &ResolveInput,
    resolution: &Resolution,
    edges: &[CheckedEdge],
) -> Result<Witnesses, WitnessError> {
    let graph = Graph::build(input, resolution, edges)?;
    let (groups, group_of) = grouped(&graph)?;
    let nodes = cst_nodes(&graph)?;
    let mut records = Vec::with_capacity(groups.len());
    let mut identities: Vec<String> = Vec::with_capacity(groups.len());
    for (at, group) in groups.iter().enumerate() {
        let mut members = Vec::with_capacity(group.members.len());
        let mut dependencies = Vec::new();
        for identity in &group.members {
            let Some(&node) = graph.index.get(identity) else {
                continue;
            };
            let (Some(data), Some(bound), Some(cst)) = (
                graph.nodes.get(node),
                graph.bound.get(node),
                nodes.get(node),
            ) else {
                continue;
            };
            let source = graph.sources.get(data.source);
            let Some(canonical) = source.and_then(|source| source.canonical.as_ref())
            else {
                return Err(WitnessError::NoCanonicalForm {
                    source_id: source
                        .map(|source| source.source_id.clone())
                        .unwrap_or_default(),
                });
            };
            members.push(member(data, bound, cst, canonical));
            for to in bound
                .uses
                .iter()
                .map(|reference| reference.to().as_str())
                .chain(bound.choices.iter().map(|edge| edge.to.as_str()))
            {
                let Some(target) = graph.index.get(to) else {
                    continue;
                };
                let Some(&target_group) = group_of.get(*target) else {
                    continue;
                };
                if target_group == at {
                    continue;
                }
                if let Some(witness) = identities.get(target_group) {
                    dependencies.push(Dependency {
                        declaration: to.to_owned(),
                        witness: witness.clone(),
                    });
                }
            }
        }
        let record = WitnessRecord::new(members, dependencies)?;
        identities.push(record.identity());
        records.push(record);
    }
    let group_of = graph
        .nodes
        .iter()
        .zip(&group_of)
        .map(|(node, group)| (node.identity.clone(), *group))
        .collect();
    Ok(Witnesses {
        groups,
        records,
        identities,
        group_of,
        undecided: Vec::new(),
    })
}

/// The member record of the node `data`, whose node in its module is
/// `cst`: its canonical text, and each use and choice at the ordinal the
/// canonical text gives the first surviving token of its span.
fn member(
    data: &Node,
    bound: &Bound<'_>,
    cst: &CstNode,
    canonical: &CanonicalDocument,
) -> Member {
    let ordinals = canonical.ordinals(cst);
    let ordinal = |span: ByteSpan| {
        let first = ordinals.partition_point(|(token, _)| token.start() < span.start());
        ordinals
            .get(first..)
            .unwrap_or_default()
            .iter()
            .take_while(|(token, _)| token.start() < span.end())
            .filter(|(token, _)| token.end() <= span.end())
            .find_map(|(_, ordinal)| *ordinal)
    };
    Member {
        path: data.path.clone(),
        declaration: data.identity.clone(),
        body: canonical.text(cst),
        uses: bound
            .uses
            .iter()
            .filter_map(|reference| {
                Some(Use {
                    token: ordinal(reference.span())?,
                    declaration: reference.to().as_str().to_owned(),
                })
            })
            .collect(),
        choices: bound
            .choices
            .iter()
            .filter_map(|edge| {
                Some(Choice {
                    site: ordinal(edge.site.span)?,
                    kind: edge.kind,
                    declaration: edge.to.clone(),
                    instantiation: edge.instantiation.clone(),
                })
            })
            .collect(),
    }
}

/// The node of its module that spans each node of `graph` exactly, found by
/// one walk of each module's tree over an explicit stack.
fn cst_nodes<'g>(graph: &'g Graph<'_>) -> Result<Vec<&'g CstNode>, WitnessError> {
    let mut wanted: Vec<BTreeMap<(usize, usize), Option<&'g CstNode>>> =
        graph.sources.iter().map(|_| BTreeMap::new()).collect();
    for node in &graph.nodes {
        if let Some(spans) = wanted.get_mut(node.source) {
            spans.insert((node.span.start(), node.span.end()), None);
        }
    }
    for (source, spans) in graph.sources.iter().zip(&mut wanted) {
        let Some(root) = source.document.root() else {
            continue;
        };
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            let span = node.span();
            if let Some(slot) = spans.get_mut(&(span.start(), span.end()))
                && slot.is_none()
            {
                *slot = Some(node);
            }
            stack.extend(node.children().iter().rev());
        }
    }
    graph
        .nodes
        .iter()
        .map(|node| {
            wanted
                .get(node.source)
                .and_then(|spans| spans.get(&(node.span.start(), node.span.end())))
                .copied()
                .flatten()
                .ok_or_else(|| WitnessError::NoNode {
                    source_id: graph
                        .sources
                        .get(node.source)
                        .map(|source| source.source_id.clone())
                        .unwrap_or_default(),
                    span: node.span,
                })
        })
        .collect()
}
