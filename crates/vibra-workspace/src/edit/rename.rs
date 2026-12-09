//! The deriver of `rename`: one renameable identity, the declaration's name
//! token and every token resolution binds to it, each a one-token change.
//!
//! `docs/spec/05-tooling.md`, "Command surface" ("`edit rename` needs a
//! subject atom that names a declaration with an identity") and
//! "Transactional edit plans" ("Rename rejects discards, generated nodes,
//! keywords, and a new name that is a reserved word or a prelude name");
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q1, Q15, Q19, Q42, Q45, Q48,
//! Q49.
//!
//! [`derive()`], the table's deriver of `rename`, resolves the subject with the
//! one resolver of every edit ([`slot::resolve`]) and takes the declaration
//! resolution records at the slot. The tokens it changes come from the
//! resolver's records of the capture, never from a spelling:
//!
//! - the declaration's own name;
//! - for each [`vibra_resolve::ResolvedReference`] to the declaration,
//!   the last name of its path; for each reference to a member of a renamed
//!   type or interface, the name of its path the member's owner path puts
//!   at the renamed declaration;
//! - for each [`vibra_resolve::ResolvedImport`] to the declaration or to
//!   such a member, the word of its locator at the same place;
//! - for each atom of the root's project file whose typed slot names a
//!   declaration, a target's `entry` and each entry of its `effects`, that
//!   resolves to the declaration, the word at the same place.
//!
//! A name a module binds by an import's alias is the alias, not the
//! declaration's name, and is left as written: a reference whose name
//! resolved through an aliased import ([`vibra_resolve::Resolution::import_uses`])
//! keeps it, and the import's locator is renamed; a reference through an
//! import with no alias, or by a path, is renamed. Each token becomes a
//! [`Derived::Token`] that [`super::plan()`] plans with the other operations
//! of the list through [`operations::plan_derived`], so a rename is composed
//! from the tree, staged, checked whole, and reported as every edit is: a
//! collision, a shadowing, or a private access the new name causes is a
//! resulting diagnostic (Q45).
//!
//! **The binding guard.** Before it answers, the deriver plans the rename on
//! its own and resolves the staged tree. Every reference and import of every
//! local module must be bound after the rename to the declaration it was
//! bound to before, the declarations of each module paired in written
//! order, so a renamed identity counts as the same declaration. A binding
//! the rename changes is admitted exactly when a resulting
//! `@name.redeclaration` or `@name.reservedDeclaration` states it: one
//! reported at or related to a name that brings the declaration it was, or
//! is now, bound to into a scope (a declaration's name or an import's).
//! Every other change, one that moved with no such diagnostic or one that
//! became unbound, refuses the rename as `@tool.invalidPlan` (Q42) with the
//! plan computed. The answer reads the bindings and the diagnostics the
//! rename causes, never an error of a module it leaves alone.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_resolve::{DeclarationId, DeclarationKind, Resolution, ResolvedDeclaration};
use vibra_syntax::source::Atom;
use vibra_syntax::{CstNode, Document, SyntaxKind, is_identifier, is_reserved_word};
use vibra_types::PRELUDE;

use super::Planned;
use super::operations::{self, Derived};
use super::plan::{AtomText, Operation};
use super::staged::StagedTree;
use crate::approval::Expectations;
use crate::discovery::Discovery;
use crate::format_plan::WorkspaceCapture;
use crate::semantic::check_snapshot;
use crate::slot::{self, Slot, SlotKind, SlotRefusal, Subject, parse_subject};
use crate::snapshot::SourceSnapshot;

/// The vendored tree, beneath the root (Q63).
const VENDORED: &str = "dep/";
use crate::tree::RealTree;

/// The deriver of `rename`: one change per token the rename writes, computed
/// against `capture`.
///
/// # Errors
///
/// Invalid input for an operation that is no `rename`, a `NEWNAME` that is
/// no identifier or is a reserved word or a prelude name, and a subject that
/// names no renameable declaration of a local unit (a module, a test, an
/// `impl` block, a section, a `@std` or vendored entity, a recovered
/// node); `@tool.invalidPlan` for a subject that selects several candidates
/// and for a rename that changes a binding no resulting diagnostic states.
pub fn derive(
    capture: &WorkspaceCapture,
    operation: &Operation,
) -> Result<Vec<Derived>, Box<Planned>> {
    let Operation::Rename { subject, name } = operation else {
        return Err(invalid(format!(
            "`{}` is no `rename` operation",
            operation.kind_atom()
        )));
    };
    check_name(name)?;
    let renamed = renamed(capture, subject)?;
    let changes = tokens(capture, &renamed, name)?;
    guard(capture, operation, &changes)?;
    Ok(changes)
}

/// The invalid-input answer, and why.
fn invalid(reason: String) -> Box<Planned> {
    Box::new(Planned::InvalidInput(reason))
}

/// Checks `NEWNAME`: one identifier, no reserved word, no prelude name.
fn check_name(name: &str) -> Result<(), Box<Planned>> {
    if !is_identifier(name) {
        return Err(invalid(format!(
            "`{name}` is no identifier: `NEWNAME` is one letter, then letters and digits"
        )));
    }
    if is_reserved_word(name) {
        return Err(invalid(format!(
            "`{name}` is a reserved word: no declaration is named by one"
        )));
    }
    if PRELUDE.contains(&name) {
        return Err(invalid(format!(
            "`{name}` is a prelude name: resolution reserves it"
        )));
    }
    Ok(())
}

/// The declaration a rename renames, as resolution records it, with what
/// its tokens are found from.
struct Renamed {
    /// The declaration's record.
    declaration: ResolvedDeclaration,
    /// The span of its name token in its module.
    name: ByteSpan,
    /// The resolution of the capture.
    resolution: Resolution,
    /// The source identity of every module of a local unit, `@tests`
    /// included.
    local: BTreeSet<String>,
    /// For an interface member, the members of `impl` blocks the checker
    /// paired with it, and for an associated type, the choices resolution
    /// paired with it ([`vibra_types::Facts::implementers`]): each is
    /// renamed with it, its name and every token bound to it.
    implementers: Vec<ResolvedDeclaration>,
    /// For an interface member, each contract call the checker dispatched
    /// to it: its module and the span of the call.
    dispatches: Vec<(String, ByteSpan)>,
}

/// The members and choices of `impl` blocks paired with the interface
/// member or associated type `declaration` in the facts of the check of
/// `snapshot`, as resolution records them, and the contract calls the check
/// dispatched to it; none for a declaration that is no member.
fn implementations(
    snapshot: &SourceSnapshot,
    resolution: &Resolution,
    declaration: &ResolvedDeclaration,
) -> (Vec<ResolvedDeclaration>, Vec<(String, ByteSpan)>) {
    if !matches!(
        declaration.anchor().kind(),
        DeclarationKind::Fn | DeclarationKind::Proc | DeclarationKind::AssociatedType
    ) || declaration.anchor().owner().is_empty()
    {
        return (Vec::new(), Vec::new());
    }
    let checked = check_snapshot(snapshot, None, &Expectations::default());
    let Some(facts) = checked.check().map(vibra_types::CheckResult::facts) else {
        return (Vec::new(), Vec::new());
    };
    let identity = declaration.identity().as_str();
    let paired = facts.implementers(identity);
    let implementers = resolution
        .declarations()
        .iter()
        .filter(|candidate| paired.contains(&candidate.identity().as_str()))
        .cloned()
        .collect();
    let dispatches = facts
        .nodes()
        .filter_map(|(key, fact)| {
            let application = fact.application.value.as_ref()?;
            let dispatch = application.dispatch.value.as_ref()?.as_ref()?;
            (dispatch.member == identity)
                .then(|| (key.source_id.as_ref().to_owned(), key.span))
        })
        .collect();
    (implementers, dispatches)
}

/// The source identity of every module of the local units of `snapshot`
/// (Q17): the targets of the root project, `@tests`, and the library target
/// of each `@path` dependency, which stays beneath the root. A module of the
/// vendored tree, `dep/` at the root, is none: no edit reaches it. The
/// embedded standard library is no unit of the snapshot.
fn local_modules(snapshot: &SourceSnapshot) -> BTreeSet<String> {
    snapshot
        .units()
        .iter()
        .flat_map(|unit| {
            unit.modules()
                .iter()
                .map(|module| module.source_id().to_owned())
        })
        .filter(|source| !source.starts_with(VENDORED))
        .collect()
}

/// Resolves the subject to the one declaration it renames.
fn renamed(
    capture: &WorkspaceCapture,
    subject: &AtomText,
) -> Result<Renamed, Box<Planned>> {
    let parsed = parse_subject(subject.as_str())
        .map_err(|error| invalid(error.reason().to_owned()))?;
    if !matches!(parsed, Subject::Atom(_)) {
        return Err(invalid(format!(
            "the subject {} is no atom: an edit's subject names a slot",
            subject.as_str()
        )));
    }
    let slot = match slot::resolve(capture, &parsed) {
        Ok(slot) => slot,
        Err(SlotRefusal::InvalidInput(reason)) => return Err(invalid(reason)),
        Err(SlotRefusal::Ambiguous(candidates)) => {
            return Err(Box::new(Planned::Ambiguous(operations::ambiguous(
                subject.as_str(),
                &candidates,
            ))));
        }
    };
    renameable_kind(&slot, subject)?;
    let snapshot = capture.snapshot().ok_or_else(|| {
        invalid("the workspace has no snapshot to rename in".to_owned())
    })?;
    let local = local_modules(snapshot);
    if !local.contains(&slot.path) {
        return Err(invalid(format!(
            "the subject {} is no declaration of a local unit: a `@std` or vendored entity is renamed in its own package",
            subject.as_str()
        )));
    }
    let input = crate::resolve::resolve_input(snapshot)
        .map_err(|error| invalid(format!("the workspace does not resolve: {error}")))?;
    let resolution = vibra_resolve::resolve(&input);
    let declaration = resolution
        .declarations()
        .iter()
        .find(|declaration| {
            declaration.source_id() == slot.path && declaration.span() == slot.span
        })
        .cloned()
        .ok_or_else(|| {
            invalid(format!(
                "the subject {} names no declaration resolution records: a recovered node is renamed by replacing it",
                subject.as_str()
            ))
        })?;
    let document = slot::position_document(capture, &slot.path)
        .map_err(|_| invalid(format!("`{}` is no captured module", slot.path)))?;
    let name = name_token(&document, &declaration).ok_or_else(|| {
        invalid(format!(
            "the subject {} is a recovered node: its name is no identifier the reader read",
            subject.as_str()
        ))
    })?;
    let (implementers, dispatches) =
        implementations(snapshot, &resolution, &declaration);
    Ok(Renamed {
        declaration,
        name,
        resolution,
        local,
        implementers,
        dispatches,
    })
}

/// Refuses a slot of a kind that is no renameable declaration (Q19).
fn renameable_kind(slot: &Slot, subject: &AtomText) -> Result<(), Box<Planned>> {
    let refusal = match slot.kind {
        SlotKind::Type
        | SlotKind::Interface
        | SlotKind::Fn
        | SlotKind::Proc
        | SlotKind::Let
        | SlotKind::Case
        | SlotKind::AssociatedType
        | SlotKind::AssociatedChoice => return Ok(()),
        SlotKind::Module | SlotKind::ModuleDirectory => {
            "a module is a file: a move is a `remove` and an `insert`"
        }
        SlotKind::Use => "an import is no declaration: it names one",
        SlotKind::Test => "a test is named by a string, not by an identifier",
        SlotKind::Impl => "an `impl` block is named by what it implements",
        SlotKind::Section(_)
        | SlotKind::DataDocument
        | SlotKind::DataValue
        | SlotKind::Position => "it is no declaration",
    };
    Err(invalid(format!(
        "the subject {} names nothing `edit rename` renames: {refusal}",
        subject.as_str()
    )))
}

/// The node of `document` whose span is `span`, the outermost, with whether
/// it or a node that holds it is an `@error` node.
fn declaration_node(document: &Document, span: ByteSpan) -> Option<(&CstNode, bool)> {
    let mut node = document.root()?;
    let mut recovered = node.kind() == SyntaxKind::Error;
    loop {
        if node.span() == span && !node.kind().is_leaf() {
            return Some((node, recovered));
        }
        node = node.children().iter().find(|child| {
            !child.kind().is_leaf() && child.span().contains_span(span)
        })?;
        recovered |= node.kind() == SyntaxKind::Error;
    }
}

/// The span of the name token of `declaration` in `document`: the first
/// token after its opener, an identifier that spells the anchor's name.
/// `None` for a recovered declaration: one inside an `@error` node, or
/// whose name is missing or a reserved word read as a name.
fn name_token(
    document: &Document,
    declaration: &ResolvedDeclaration,
) -> Option<ByteSpan> {
    let text = document.text()?;
    let (node, recovered) = declaration_node(document, declaration.span())?;
    if recovered {
        return None;
    }
    let mut leaves = node.leaves().into_iter().filter(|leaf| {
        !matches!(leaf.kind(), SyntaxKind::Whitespace | SyntaxKind::Comment)
    });
    let opener = leaves.next()?;
    if opener.kind() != SyntaxKind::ReservedWord {
        return None;
    }
    let name = leaves.next()?;
    (name.kind() == SyntaxKind::Identifier
        && name.text(text) == declaration.anchor().name())
    .then(|| name.span())
}

/// The owner path a member of `declaration` has: its own owner path with its
/// name, `User` for the type `User`.
fn own_path(declaration: &ResolvedDeclaration) -> Vec<String> {
    let anchor = declaration.anchor();
    anchor
        .owner()
        .split('.')
        .filter(|segment| !segment.is_empty())
        .map(str::to_owned)
        .chain([anchor.name().to_owned()])
        .collect()
}

/// How far from the end of a path, written to name `target`, the renamed
/// declaration's name stands: 0 for the declaration itself and for a member
/// of an `impl` that implements it; for a member of it, the number of names after its own on the member's owner path and
/// name. `None` for a declaration that is neither.
fn depth_of(renamed: &Renamed, target: &ResolvedDeclaration) -> Option<usize> {
    if target.identity() == renamed.declaration.identity()
        || renamed
            .implementers
            .iter()
            .any(|member| member.identity() == target.identity())
    {
        return Some(0);
    }
    let renamed = &renamed.declaration;
    if !matches!(
        renamed.anchor().kind(),
        DeclarationKind::Type | DeclarationKind::Interface
    ) {
        return None;
    }
    let (owner, anchor) = (renamed.anchor(), target.anchor());
    if anchor.package() != owner.package()
        || anchor.version() != owner.version()
        || anchor.module() != owner.module()
    {
        return None;
    }
    let own = own_path(renamed);
    let path = anchor
        .owner()
        .split('.')
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>();
    let prefix = path.get(..own.len())?;
    (prefix.iter().zip(&own).all(|(left, right)| left == right))
        .then(|| path.len() + 1 - own.len())
}

/// The smallest node of `document` whose span holds `span`.
fn holding(document: &Document, span: ByteSpan) -> Option<&CstNode> {
    let mut node = document.root()?;
    while let Some(child) = node
        .children()
        .iter()
        .find(|child| !child.kind().is_leaf() && child.span().contains_span(span))
    {
        node = child;
    }
    Some(node)
}

/// The name tokens of `span` of `document`, in order: the identifiers of a
/// path.
fn names_in(document: &Document, span: ByteSpan) -> Vec<ByteSpan> {
    holding(document, span)
        .map(|node| {
            node.leaves()
                .into_iter()
                .filter(|leaf| {
                    leaf.kind() == SyntaxKind::Identifier
                        && span.contains_span(leaf.span())
                })
                .map(CstNode::span)
                .collect()
        })
        .unwrap_or_default()
}

/// The locator token of the `use` of `document` at `span`, with whether the
/// `use` names its binding by an alias (its section `as`).
fn locator_of(document: &Document, span: ByteSpan) -> Option<(&CstNode, bool)> {
    let text = document.text()?;
    let (node, _) = declaration_node(document, span)?;
    let locator = node
        .children()
        .iter()
        .find(|child| child.kind() == SyntaxKind::Atom)?;
    let alias = node
        .leaves()
        .iter()
        .any(|leaf| leaf.kind() == SyntaxKind::ReservedWord && leaf.text(text) == "as");
    Some((locator, alias))
}

/// The parsed module at `path` of the capture, read once.
fn module<'m>(
    capture: &WorkspaceCapture,
    documents: &'m mut BTreeMap<String, Document>,
    path: &str,
) -> Result<&'m Document, Box<Planned>> {
    if !documents.contains_key(path) {
        let document = slot::position_document(capture, path)
            .map_err(|_| invalid(format!("`{path}` is no captured module")))?;
        documents.insert(path.to_owned(), document);
    }
    documents
        .get(path)
        .ok_or_else(|| invalid(format!("`{path}` is no captured module")))
}

/// The tokens a rename of `renamed` to `name` writes, one change each.
fn tokens(
    capture: &WorkspaceCapture,
    renamed: &Renamed,
    name: &str,
) -> Result<Vec<Derived>, Box<Planned>> {
    let mut found: BTreeMap<(String, ByteSpan), String> = BTreeMap::new();
    found.insert(
        (renamed.declaration.source_id().to_owned(), renamed.name),
        name.to_owned(),
    );
    let by_identity = renamed
        .resolution
        .declarations()
        .iter()
        .map(|declaration| (declaration.identity(), declaration))
        .collect::<BTreeMap<_, _>>();
    let mut documents: BTreeMap<String, Document> = BTreeMap::new();
    for member in &renamed.implementers {
        if !renamed.local.contains(member.source_id()) {
            continue;
        }
        let document = module(capture, &mut documents, member.source_id())?;
        if let Some(span) = name_token(document, member) {
            found.insert((member.source_id().to_owned(), span), name.to_owned());
        }
    }
    // The imports that name what they bind by an alias, by module and span:
    // a name bound through one is the alias, and stays as written.
    let mut aliased = BTreeSet::new();
    for import in renamed.resolution.imports() {
        if !renamed.local.contains(import.source_id()) {
            continue;
        }
        let Some(depth) = import
            .to()
            .and_then(|to| by_identity.get(to))
            .and_then(|target| depth_of(renamed, target))
        else {
            continue;
        };
        let document = module(capture, &mut documents, import.source_id())?;
        let Some(text) = document.text() else {
            continue;
        };
        let Some((locator, alias)) = locator_of(document, import.span()) else {
            continue;
        };
        let Some(mut words) = Atom::of(locator, text).and_then(|atom| atom.words())
        else {
            continue;
        };
        if alias {
            aliased.insert((import.source_id().to_owned(), import.span()));
        }
        let Some(at) = words.len().checked_sub(depth + 1) else {
            continue;
        };
        if let Some(word) = words.get_mut(at) {
            *word = name;
        }
        found.insert(
            (import.source_id().to_owned(), locator.span()),
            format!("@{}", words.join(".")),
        );
    }
    // The names bound through an aliased import: each is an alias.
    let alias_names = renamed
        .resolution
        .import_uses()
        .iter()
        .filter(|used| aliased.contains(&(used.source_id().to_owned(), used.import())))
        .map(|used| (used.source_id().to_owned(), used.span().start()))
        .collect::<BTreeSet<_>>();
    for reference in renamed.resolution.references() {
        if !renamed.local.contains(reference.source_id()) {
            continue;
        }
        let Some(depth) = by_identity
            .get(reference.to())
            .and_then(|target| depth_of(renamed, target))
        else {
            continue;
        };
        let document = module(capture, &mut documents, reference.source_id())?;
        let names = names_in(document, reference.span());
        let Some(at) = names.len().checked_sub(depth + 1) else {
            continue;
        };
        let Some(span) = names.get(at) else {
            continue;
        };
        if alias_names.contains(&(reference.source_id().to_owned(), span.start())) {
            continue;
        }
        found.insert((reference.source_id().to_owned(), *span), name.to_owned());
    }
    for (path, call) in &renamed.dispatches {
        if !renamed.local.contains(path) {
            continue;
        }
        let document = module(capture, &mut documents, path)?;
        if let Some(span) = callee_name(document, *call) {
            found.insert((path.clone(), span), name.to_owned());
        }
    }
    for (path, span, text) in project_atoms(capture, renamed, &by_identity, name)? {
        found.insert((path, span), text);
    }
    Ok(found
        .into_iter()
        .map(|((path, span), text)| Derived::Token { path, span, text })
        .collect())
}

/// The atoms of the root's project file that a rename of `renamed` to `name`
/// rewrites, each with its place and its new text: a target's `entry` and
/// each entry of its `effects`, the slots of a project file whose typed data
/// names a declaration (05, "Structural position and semantic envelope").
/// An atom is bound to the declaration its subject resolves to, as the
/// subject of an edit is ([`slot::resolve`]); one that resolves to the
/// renamed declaration, or to a declaration beneath it, has the renamed
/// word replaced, as a `use` locator has. An atom that resolves to nothing
/// is left alone, as an atom value is.
fn project_atoms(
    capture: &WorkspaceCapture,
    renamed: &Renamed,
    by_identity: &BTreeMap<&DeclarationId, &ResolvedDeclaration>,
    name: &str,
) -> Result<Vec<(String, ByteSpan, String)>, Box<Planned>> {
    let Some(snapshot) = capture.snapshot() else {
        return Ok(Vec::new());
    };
    let project = snapshot.project().project();
    let mut written = Vec::new();
    let mut documents: BTreeMap<String, Document> = BTreeMap::new();
    for target in project.targets() {
        let atoms = target
            .entry()
            .map(|(atom, span)| (atom.to_owned(), span))
            .into_iter()
            .chain(target.effects().iter().cloned());
        for (atom, span) in atoms {
            let Ok(parsed) = parse_subject(&atom) else {
                continue;
            };
            if !matches!(parsed, Subject::Atom(_)) {
                continue;
            }
            let Ok(slot) = slot::resolve(capture, &parsed) else {
                continue;
            };
            let Some(depth) = renamed
                .resolution
                .declarations()
                .iter()
                .find(|declaration| {
                    declaration.source_id() == slot.path
                        && declaration.span() == slot.span
                })
                .and_then(|declaration| by_identity.get(declaration.identity()))
                .and_then(|target| depth_of(renamed, target))
            else {
                continue;
            };
            let path = project.source_id();
            let document = module(capture, &mut documents, path)?;
            let Some(text) = document.text() else {
                continue;
            };
            let Some(node) = holding(document, span)
                .into_iter()
                .flat_map(|node| std::iter::once(node).chain(node.children()))
                .find(|node| node.kind() == SyntaxKind::Atom && node.span() == span)
            else {
                continue;
            };
            let Some(mut words) = Atom::of(node, text).and_then(|atom| atom.words())
            else {
                continue;
            };
            let Some(at) = words.len().checked_sub(depth + 1) else {
                continue;
            };
            if let Some(word) = words.get_mut(at) {
                *word = name;
            }
            written.push((path.to_owned(), span, format!("@{}", words.join("."))));
        }
    }
    Ok(written)
}

/// The last name of the callee of the call written at `span` of `document`:
/// the member a contract call names.
fn callee_name(document: &Document, span: ByteSpan) -> Option<ByteSpan> {
    let (call, _) = declaration_node(document, span)?;
    let callee = call.children().iter().find(|child| {
        !matches!(child.kind(), SyntaxKind::Whitespace | SyntaxKind::Comment)
    })?;
    callee
        .leaves()
        .into_iter()
        .filter(|leaf| leaf.kind() == SyntaxKind::Identifier)
        .map(CstNode::span)
        .next_back()
}

// ---------------------------------------------------------------------------
// The binding guard.

/// What each local module binds: its declarations in written order, and the
/// identity each of its references and imports names, in written order.
#[derive(Debug, Default)]
struct Bindings {
    declarations: Vec<String>,
    names: Vec<(ByteSpan, Option<String>)>,
}

/// The binding map of `resolution` over the modules `local`.
fn bindings(
    resolution: &Resolution,
    local: &BTreeSet<String>,
) -> BTreeMap<String, Bindings> {
    let mut map: BTreeMap<String, Bindings> = local
        .iter()
        .map(|module| (module.clone(), Bindings::default()))
        .collect();
    let mut declarations = resolution.declarations().iter().collect::<Vec<_>>();
    declarations.sort_by_key(|declaration| {
        (declaration.span().start(), declaration.span().end())
    });
    for declaration in declarations {
        if let Some(module) = map.get_mut(declaration.source_id()) {
            module
                .declarations
                .push(declaration.identity().as_str().to_owned());
        }
    }
    for reference in resolution.references() {
        if let Some(module) = map.get_mut(reference.source_id()) {
            module
                .names
                .push((reference.span(), Some(reference.to().as_str().to_owned())));
        }
    }
    for import in resolution.imports() {
        if let Some(module) = map.get_mut(import.source_id()) {
            module
                .names
                .push((import.span(), import.to().map(|to| to.as_str().to_owned())));
        }
    }
    for module in map.values_mut() {
        module
            .names
            .sort_by_key(|(span, _)| (span.start(), span.end()));
    }
    map
}

/// The names that bring each identity into a scope after a rename: every
/// declaration's name token and every import's name (its alias, or the last
/// word of its locator), in the local modules, by source and span. These
/// are the spans a name diagnostic is reported at and related to.
fn declaring_names(
    staged: &WorkspaceCapture,
    resolution: &Resolution,
    local: &BTreeSet<String>,
) -> BTreeMap<(String, ByteSpan), String> {
    let mut documents: BTreeMap<String, Document> = BTreeMap::new();
    let mut names = BTreeMap::new();
    for declaration in resolution.declarations() {
        if !local.contains(declaration.source_id()) {
            continue;
        }
        let Ok(document) = module(staged, &mut documents, declaration.source_id())
        else {
            continue;
        };
        if let Some(span) = name_token(document, declaration) {
            names.insert(
                (declaration.source_id().to_owned(), span),
                declaration.identity().as_str().to_owned(),
            );
        }
    }
    for import in resolution.imports() {
        let Some(to) = import.to() else {
            continue;
        };
        if !local.contains(import.source_id()) {
            continue;
        }
        let Ok(document) = module(staged, &mut documents, import.source_id()) else {
            continue;
        };
        if let Some(span) = import_name(document, import.span()) {
            names.insert(
                (import.source_id().to_owned(), span),
                to.as_str().to_owned(),
            );
        }
    }
    names
}

/// The name the `use` of `document` at `span` binds: its alias, or the last
/// word of its locator.
fn import_name(document: &Document, span: ByteSpan) -> Option<ByteSpan> {
    let text = document.text()?;
    let (locator, alias) = locator_of(document, span)?;
    if alias {
        let (node, _) = declaration_node(document, span)?;
        let leaves = node.leaves();
        let at = leaves.iter().position(|leaf| {
            leaf.kind() == SyntaxKind::ReservedWord && leaf.text(text) == "as"
        })?;
        return leaves
            .get(at + 1..)?
            .iter()
            .find(|leaf| leaf.kind() == SyntaxKind::Identifier)
            .map(|leaf| leaf.span());
    }
    let words = Atom::of(locator, text)?.words()?;
    let last = words.last()?;
    let end = locator.span().end();
    let start = end.checked_sub(last.len())?;
    Some(ByteSpan::new(start, end))
}

/// Whether a resulting diagnostic states a change of a binding to or from
/// the declaration `identity`: an error `@name.redeclaration` or
/// `@name.reservedDeclaration` whose primary or related span is a name that
/// brings `identity` into a scope.
fn stated(
    identity: &str,
    diagnostics: &[&Diagnostic],
    declaring: &BTreeMap<(String, ByteSpan), String>,
) -> bool {
    diagnostics.iter().any(|diagnostic| {
        let Some(source) = diagnostic.source_id() else {
            return false;
        };
        std::iter::once((source, diagnostic.primary_span()))
            .chain(diagnostic.related().iter().map(|related| {
                (related.source_id.as_deref().unwrap_or(source), related.span)
            }))
            .any(|(source, span)| {
                declaring
                    .get(&(source.to_owned(), span))
                    .is_some_and(|named| named == identity)
            })
    })
}

/// The first change of a binding of `after` that no resulting diagnostic
/// states: a reference or an import bound to a declaration no reference or
/// import of its module in `before` was bound to as often, or one of
/// `before` bound to a declaration none of `after` is bound to as often (it
/// moved to a binder resolution records no reference to, or it became
/// unbound); its module and its span after, or the module whose
/// declarations no longer pair. A declaration of a local module counts as
/// the one at its place in written order, so the renamed declaration is the
/// same declaration after. A module's names are compared as the bindings
/// they hold, not by place: staging lays a changed document out canonically,
/// which may move a section and the names in it. `stated` says whether a
/// resulting diagnostic states a change to or from a declaration.
fn rebound(
    before: &BTreeMap<String, Bindings>,
    after: &BTreeMap<String, Bindings>,
    stated: &dyn Fn(&str) -> bool,
) -> Option<(String, ByteSpan)> {
    // An identity two declarations share after (one name declared twice)
    // names neither: a name bound to it is bound to no one declaration.
    let mut seen = BTreeSet::new();
    let shared = after
        .values()
        .flat_map(|module| &module.declarations)
        .filter(|identity| !seen.insert(identity.as_str()))
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let mut same = BTreeMap::new();
    for (module, old) in before {
        let new = after.get(module)?;
        if old.declarations.len() != new.declarations.len() {
            return Some((module.clone(), ByteSpan::empty_at(0)));
        }
        for (was, now) in old.declarations.iter().zip(&new.declarations) {
            same.insert(was.as_str(), now.as_str());
        }
    }
    for (module, old) in before {
        let new = after.get(module)?;
        let mut expected: BTreeMap<Option<&str>, usize> = BTreeMap::new();
        for (_, was) in &old.names {
            let was = was
                .as_deref()
                .map(|was| same.get(was).copied().unwrap_or(was));
            *expected.entry(was).or_default() += 1;
        }
        for (span, now) in &new.names {
            let now = now.as_deref();
            let held = expected.get_mut(&now).filter(|count| **count > 0);
            match (held, now) {
                (Some(count), Some(now)) if !shared.contains(now) => *count -= 1,
                (Some(count), None) => *count -= 1,
                (_, Some(now)) if stated(now) => {}
                _ => return Some((module.clone(), *span)),
            }
        }
        for (was, count) in expected {
            if count > 0 && !was.is_some_and(stated) {
                return Some((module.clone(), ByteSpan::empty_at(0)));
            }
        }
    }
    None
}

/// The workspace path `path` under `root`, one component per part.
fn under(root: &Path, path: &str) -> PathBuf {
    path.split('/')
        .fold(root.to_path_buf(), |joined, part| joined.join(part))
}

/// The binding guard: plans the rename alone and compares what every
/// reference and import of every local module is bound to before and after.
/// A binding the rename changes is admitted exactly when a resulting
/// `@name.redeclaration` or `@name.reservedDeclaration` is reported at or
/// related to a name that brings the declaration it was or is now bound to
/// into a scope; every other change refuses the rename as
/// `@tool.invalidPlan` (Q42). No diagnostic of a module the rename leaves
/// alone decides the answer.
fn guard(
    capture: &WorkspaceCapture,
    operation: &Operation,
    changes: &[Derived],
) -> Result<(), Box<Planned>> {
    let (Some(root), Some(snapshot)) = (capture.root(), capture.snapshot()) else {
        return Ok(());
    };
    let trial = operations::plan_derived(
        capture,
        std::slice::from_ref(operation),
        &BTreeMap::from([(0, changes.to_vec())]),
    );
    let Planned::Plan(proposal) = trial else {
        // Every other answer is the one the plan of the list gives.
        return Ok(());
    };
    let real = RealTree::new();
    let mut tree = StagedTree::new(&real);
    for (path, bytes) in &proposal.overlay {
        match bytes {
            Some(bytes) => tree.write(under(root, path), bytes.clone()),
            None => tree.remove(under(root, path)),
        }
    }
    let staged = WorkspaceCapture::capture_in(&tree, root, Discovery::Exact);
    let resolution_of = |snapshot: &SourceSnapshot| {
        crate::resolve::resolve_input(snapshot)
            .ok()
            .map(|input| vibra_resolve::resolve(&input))
    };
    let (Some(before), Some(after)) = (
        resolution_of(snapshot),
        staged.snapshot().and_then(resolution_of),
    ) else {
        return Ok(());
    };
    let local = local_modules(snapshot);
    // The seam of the tests forces a change no diagnostic states.
    let stating = if hook::bypassed(root) {
        Vec::new()
    } else {
        proposal
            .plan
            .resulting_diagnostics
            .iter()
            .filter(|diagnostic| {
                diagnostic.is_error()
                    && matches!(
                        diagnostic.code(),
                        DiagnosticCode::NameRedeclaration
                            | DiagnosticCode::NameReservedDeclaration
                    )
            })
            .collect::<Vec<_>>()
    };
    let declaring = declaring_names(&staged, &after, &local);
    let Some((module, span)) = rebound(
        &bindings(&before, &local),
        &bindings(&after, &local),
        &|identity| stated(identity, &stating, &declaring),
    ) else {
        return Ok(());
    };
    let refusal = Diagnostic::new(
        DiagnosticCode::ToolInvalidPlan,
        ByteSpan::empty_at(0),
        format!(
            "the rename rebinds a name of `{module}`: a name bound to a declaration before is bound to another after, and no resulting diagnostic states it"
        ),
    )
    .with_related_source(module, span, "the name bound to another declaration");
    Err(Box::new(Planned::Invalid(proposal, refusal)))
}
pub mod hook {
    //! The test seam of the binding guard.
    //!
    //! A test registers a directory with [`bypass_collisions`]; a rename
    //! planned on the same thread in a workspace at or beneath it is guarded
    //! as if the collision check had reported nothing, so no resulting
    //! diagnostic admits a change of a binding and every change refuses the
    //! rename. A rename reaches the seam only when a test registered one.

    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    use crate::tree::{FileTree, RealTree};

    thread_local! {
        static BYPASSED: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    }

    /// A registered bypass; dropping it removes it.
    #[must_use = "the bypass is removed when this is dropped"]
    #[derive(Debug)]
    pub struct Bypass {
        directory: PathBuf,
    }

    impl Drop for Bypass {
        fn drop(&mut self) {
            BYPASSED.with_borrow_mut(|bypassed| {
                bypassed.retain(|directory| *directory != self.directory);
            });
        }
    }

    /// Disregards the collision check of every rename planned on this thread
    /// in a workspace at or beneath `directory`, compared by its canonical
    /// path as the capture names its root, until the answer is dropped.
    pub fn bypass_collisions(directory: &Path) -> Bypass {
        let directory = RealTree::new()
            .kind(directory)
            .ok()
            .flatten()
            .and_then(|kind| kind.canonical().map(Path::to_path_buf))
            .unwrap_or_else(|| directory.to_path_buf());
        BYPASSED.with_borrow_mut(|bypassed| bypassed.push(directory.clone()));
        Bypass { directory }
    }

    /// Whether a test bypassed the collision check for `root`.
    pub(super) fn bypassed(root: &Path) -> bool {
        BYPASSED.with_borrow(|bypassed| {
            bypassed.iter().any(|directory| root.starts_with(directory))
        })
    }
}
