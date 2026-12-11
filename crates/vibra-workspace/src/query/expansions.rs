//! The `references`, `members`, `calls`, `applications`, and
//! `declarations` expansions, and the index records they are lists of.
//!
//! `docs/spec/05-tooling.md`, "Workspace queries" and "Index records";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q28, Q34, and Q66. Each
//! expansion is a list of records in the index's JSON form, sorted as the
//! index sorts them, and every fact it states is the index's:
//!
//! - **`references`** holds the reference records of the local package whose
//!   `to` is the subject, sorted by `source`, then `start`, then `end`;
//! - **`members`** the declaration records of the declarations directly
//!   inside the subject: for a type or an interface its members and cases,
//!   for a module its top-level declarations (the records whose `module` it
//!   is and that have no `owner`), sorted by the UTF-8 bytes of `id`;
//! - **`calls`** the application facts that apply the subject and whose
//!   kind is `@function`, `@procPlan`, or `@contract`, and
//!   **`applications`** every application fact that applies it, each sorted
//!   by `source`. An application applies a declaration when its `callee` is
//!   that declaration, its `dispatch.member` is, or its `dispatch.selected`
//!   is, so at a member of an `impl` block both hold the applications whose
//!   selection chose it;
//! - **`declarations`** the declaration records of the local package,
//!   modules included, sorted by the UTF-8 bytes of `id`, whatever the
//!   subject.
//!
//! "The subject" is the declaration the payload's `identity` names. Every
//! record is built from the facts of the query's one check and resolution
//! ([`super::Checked`]), the identities of steps 08 and 13
//! ([`crate::identity::identities`]), and the claim records they hash
//! ([`claim_of`]); nothing here checks, resolves, or decides a fact. Each
//! expansion is built by the builders the index uses from the records the
//! index reads (`parsed_package`), whatever errors the snapshot holds
//! elsewhere: no second set of records and no workspace-wide error test
//! decides one. `references`, `members`, and `declarations` are the index's
//! records filtered by the subject; `calls` and `applications` hold the
//! applications of every body of the local package, the bodies of `impl`
//! members included, which the index states in the `facts` of each
//! member's entry (Q66).
//! `references` rests on resolution alone and `members` on the declaration
//! records, so both are `exact`; `calls` and `applications` read the bodies
//! of the local package, and are `recovered` where one of them was not
//! checked to its end ([`vibra_types::Facts::sound`]), since an application
//! of the subject may lie in it. An expansion is unavailable when a module
//! of the snapshot does not parse (Q67), whose declarations are not known,
//! when the check did not run, and when the subject of an expansion that
//! reads one names no declaration; a record that cannot be stated whole
//! makes its expansion unavailable, so no list is ever silently shorter.
//! The output bound of Q28 is the renderer's: an envelope that would pass
//! it is the exhausted envelope, whose expansions are empty lists, never a
//! truncated one.
//!
//! The JSON form writes an absent optional field as `null`.

use std::cell::OnceCell;
use std::collections::BTreeMap;

use vibra_diagnostics::ByteSpan;
use vibra_fmt::fragment::CanonicalDocument;
use vibra_resolve::{
    DeclarationKind, Resolution, ResolvedDeclaration, ResolvedReference,
};
use vibra_syntax::source::{Callable, TypeDecl};
use vibra_syntax::{CstNode, SyntaxKind, parse_source};
use vibra_types::{ApplicationFact, CheckResult, FactStatus, NodeKey};

use super::effects::{row_json, span_record};
use super::semantic::{member, object, record_field, type_json};
use super::subject::{Json, module_identity};
use super::{Expand, Member, MemberStatus, MemberValue, QueryOptions, Resolved};
use crate::entry::EntryFacts;
use crate::format_plan::WorkspaceCapture;
use crate::identity::claim::{ClaimInputs, claim_of};
use crate::identity::{Identities, identities};
use crate::snapshot::SourceSnapshot;

/// Whether one of `expand` is an expansion of this module that reads the
/// checker's facts: `members`, `calls`, `applications`, and
/// `declarations`. `references` reads the resolution alone.
#[must_use]
pub fn reads_facts(expand: &[Expand]) -> bool {
    expand.iter().any(|expand| {
        matches!(
            expand,
            Expand::Members
                | Expand::Calls
                | Expand::Applications
                | Expand::Declarations
        )
    })
}

/// Whether one of `expand` reads the whole local package rather than a
/// subject, so `@workspace` answers it: `declarations`.
#[must_use]
pub fn reads_the_package(expand: &[Expand]) -> bool {
    expand.contains(&Expand::Declarations)
}

// ---------------------------------------------------------------------------
// The records.

/// What the index records of one checked snapshot read: the snapshot, its
/// resolution, the check, and, computed once when a declaration record first
/// needs them, the claim inputs, the identities, and the canonical form of
/// each module.
#[derive(Debug)]
pub struct Records<'a> {
    snapshot: &'a SourceSnapshot,
    resolution: &'a Resolution,
    check: &'a CheckResult,
    entries: &'a [EntryFacts],
    covered: &'a [String],
    /// The source identity of every module of the local package.
    local: Vec<&'a str>,
    claims: OnceCell<ClaimInputs<'a>>,
    identities: OnceCell<Option<Identities>>,
    canonical: OnceCell<BTreeMap<String, Option<CanonicalDocument>>>,
    /// The application facts of the check, by the identity of the
    /// declaration that encloses them, read in one pass.
    applications: OnceCell<BTreeMap<&'a str, Vec<Application<'a>>>>,
    /// The span of every declaration of each local module that has a body,
    /// by source identity ([`Self::has_body`]).
    bodies: OnceCell<BTreeMap<&'a str, Vec<ByteSpan>>>,
}

impl<'a> Records<'a> {
    /// The records of `snapshot` as `resolution` resolved it and `check`
    /// checked it, with the entry facts and the covered binary targets of
    /// that check ([`crate::WorkspaceCheck`]). A resolution error removes no
    /// declaration from the resolution's list, and each record states what
    /// its declaration's own facts decide, so the lists are whole beside an
    /// error of resolution or of checking.
    #[must_use]
    pub fn new(
        snapshot: &'a SourceSnapshot,
        resolution: &'a Resolution,
        check: &'a CheckResult,
        entries: &'a [EntryFacts],
        covered: &'a [String],
    ) -> Self {
        let local = snapshot
            .units()
            .iter()
            .filter(|unit| unit.package().is_none())
            .flat_map(|unit| unit.modules().iter().map(|module| module.source_id()))
            .collect();
        Self {
            snapshot,
            resolution,
            check,
            entries,
            covered,
            local,
            claims: OnceCell::new(),
            identities: OnceCell::new(),
            canonical: OnceCell::new(),
            applications: OnceCell::new(),
            bodies: OnceCell::new(),
        }
    }

    /// Whether `declaration` has a body: a `do` section or an initializer
    /// that its witness covers as its own text. A `fn` or `proc` with a
    /// `do` section (a member of a type, the default member of an
    /// interface, and a member of an `impl` block included), a test, a
    /// module value, whose initializer is its body, and a type whose `where`
    /// operand is an anonymous `fn`, whose `do` section is written in the
    /// type's own text, have one. An abstract member, an interface, a type
    /// with no such invariant, a case, an associated type, and an external
    /// declaration have none.
    #[must_use]
    pub fn has_body(&self, declaration: &ResolvedDeclaration) -> bool {
        self.bodies()
            .get(declaration.source_id())
            .is_some_and(|spans| spans.contains(&declaration.span()))
    }

    /// Whether the body side of `declaration` is stated: it has a body
    /// ([`Self::has_body`]) and that body was checked to its end
    /// ([`vibra_types::Facts::sound`]).
    fn body_stated(&self, declaration: &ResolvedDeclaration) -> bool {
        self.has_body(declaration)
            && self
                .check
                .facts()
                .sound(declaration.source_id(), declaration.span())
    }

    /// The application records of the body of `declaration`, sorted by
    /// `source`: the list exactly where its body side is stated
    /// ([`Self::body_stated`]), and `Some(None)` otherwise. The one builder
    /// of the `applications` of a `facts` record, which `calls` and
    /// `applications` filter. `None` when one of them cannot be stated.
    fn body_applications(
        &self,
        declaration: &ResolvedDeclaration,
    ) -> Option<Option<Vec<Json>>> {
        if !self.body_stated(declaration) {
            return Some(None);
        }
        let mut applications = self
            .applications()
            .get(declaration.identity().as_str())
            .cloned()
            .unwrap_or_default();
        applications.sort_by(|(left, ..), (right, ..)| source_order(left, right));
        applications
            .into_iter()
            .map(|(key, status, application)| {
                (status != FactStatus::Unavailable)
                    .then(|| application_record(key, application))
                    .flatten()
            })
            .collect::<Option<Vec<_>>>()
            .map(Some)
    }

    /// The declaration records of every declaration of the local package,
    /// its modules included, sorted by the UTF-8 bytes of `id`: the
    /// `declarations` of the index and the `declarations` expansion. `None`
    /// when one of them cannot be stated.
    #[must_use]
    pub fn declaration_records(&self) -> Option<Vec<Json>> {
        let modules = self
            .local
            .iter()
            .map(|source_id| self.module_record(source_id));
        let declarations = self
            .local_declarations()
            .map(|declaration| self.declaration_record(declaration));
        let mut found = modules.chain(declarations).collect::<Option<Vec<_>>>()?;
        let id = |record: &Json| match record {
            Json::Object(fields) => fields.first().map(|(_, id)| id.clone()),
            _ => None,
        };
        found.sort_by_cached_key(|record| match id(record) {
            Some(Json::String(id)) => id,
            _ => String::new(),
        });
        Some(found)
    }

    /// The span of every declaration of each local module that has a body,
    /// read from the module's syntax tree with a stack of its own.
    fn bodies(&self) -> &BTreeMap<&'a str, Vec<ByteSpan>> {
        self.bodies.get_or_init(|| {
            let snapshot: &'a SourceSnapshot = self.snapshot;
            snapshot
                .modules()
                .filter(|module| self.is_local(module.source_id()))
                .map(|module| {
                    let document =
                        parse_source(Some(module.source_id()), module.bytes());
                    (module.source_id(), bodies_of(&document))
                })
                .collect()
        })
    }

    /// Whether the module `source_id` belongs to the local package: the
    /// index covers it alone.
    #[must_use]
    pub fn is_local(&self, source_id: &str) -> bool {
        self.local.contains(&source_id)
    }

    /// The declarations of the local package that resolution lists, members
    /// of types and interfaces included. A member of an `impl` block is no
    /// declaration (`docs/spec/02-type-system.md`, "Declared types"): the
    /// index lists it in its implementation's record.
    pub fn local_declarations(
        &self,
    ) -> impl Iterator<Item = &'a ResolvedDeclaration> + '_ {
        self.resolution.declarations().iter().filter(|declaration| {
            declaration.implementation().is_none()
                && self.is_local(declaration.source_id())
        })
    }

    /// The source identity and the bytes of every module of the local
    /// package, in snapshot order.
    pub(super) fn local_modules(
        &self,
    ) -> impl Iterator<Item = (&'a str, &'a [u8])> + '_ {
        let snapshot: &'a SourceSnapshot = self.snapshot;
        snapshot
            .modules()
            .filter(|module| self.is_local(module.source_id()))
            .map(|module| (module.source_id(), module.bytes()))
    }

    /// The resolution the records read.
    pub(super) const fn resolution(&self) -> &'a Resolution {
        self.resolution
    }

    /// The check the records read.
    pub(super) const fn check(&self) -> &'a CheckResult {
        self.check
    }

    /// The formatted text of `span` of the module `source_id`: the
    /// canonical text of its tokens.
    pub(super) fn text_at(&self, source_id: &str, span: ByteSpan) -> Option<String> {
        self.canonical()
            .get(source_id)?
            .as_ref()
            .map(|canonical| canonical.text_at(span))
    }

    /// The text of the captured module `source_id`.
    fn module_text(&self, source_id: &str) -> Option<&'a str> {
        let snapshot: &'a SourceSnapshot = self.snapshot;
        snapshot
            .modules()
            .find(|module| module.source_id() == source_id)
            .and_then(|module| std::str::from_utf8(module.bytes()).ok())
    }

    /// The innermost local declaration whose span holds `span` of
    /// `source_id`.
    fn enclosing(
        &self,
        source_id: &str,
        span: ByteSpan,
    ) -> Option<&'a ResolvedDeclaration> {
        self.resolution
            .declarations()
            .iter()
            .filter(|declaration| {
                declaration.source_id() == source_id
                    && declaration.span().contains_span(span)
            })
            .min_by_key(|declaration| declaration.span().len())
    }

    /// The reference record of `reference`: `{from, written, source, to}`,
    /// `from` the identity of the declaration that encloses it, `written`
    /// its text as written, `source` its span record, and `to` the identity
    /// resolution bound it to. Name binding decides what a name refers to,
    /// never typing, so no reference resolution lists depends on checking
    /// and its `to` is always stated. `None` when no declaration encloses it
    /// or its text cannot be read.
    #[must_use]
    pub fn reference_record(&self, reference: &ResolvedReference) -> Option<Json> {
        let source_id = reference.source_id();
        let span = reference.span();
        let from = self.enclosing(source_id, span)?;
        let written = self.module_text(source_id)?.get(span.start()..span.end())?;
        Some(object(vec![
            ("from", Json::string(from.identity().as_str())),
            ("written", Json::string(written)),
            ("source", span_record(source_id, span)),
            ("to", Json::string(reference.to().as_str())),
        ]))
    }

    /// The identity of the owner of `declaration`: the type or interface of
    /// its module whose owner path and name are its owner path; `null` at
    /// top level. `None` when no such declaration is resolved.
    fn owner(&self, declaration: &ResolvedDeclaration) -> Option<Json> {
        let anchor = declaration.anchor();
        if anchor.owner().is_empty() {
            return Some(Json::Null);
        }
        let (path, name) = anchor
            .owner()
            .rsplit_once('.')
            .unwrap_or(("", anchor.owner()));
        self.resolution
            .declarations()
            .iter()
            .find(|owner| {
                let candidate = owner.anchor();
                owner.implementation().is_none()
                    && candidate.module() == anchor.module()
                    && candidate.owner() == path
                    && candidate.name() == name
                    && matches!(
                        candidate.kind(),
                        DeclarationKind::Type | DeclarationKind::Interface
                    )
            })
            .map(|owner| Json::string(owner.identity().as_str()))
    }

    /// The canonical form of every module of the snapshot.
    fn canonical(&self) -> &BTreeMap<String, Option<CanonicalDocument>> {
        self.canonical.get_or_init(|| {
            self.snapshot
                .modules()
                .map(|module| {
                    let document =
                        parse_source(Some(module.source_id()), module.bytes());
                    (
                        module.source_id().to_owned(),
                        CanonicalDocument::of(&document),
                    )
                })
                .collect()
        })
    }

    /// The formatted source of `declaration`: the canonical text of its
    /// tokens, opener to closer.
    fn text(&self, declaration: &ResolvedDeclaration) -> Option<String> {
        self.canonical()
            .get(declaration.source_id())?
            .as_ref()
            .map(|canonical| canonical.text_at(declaration.span()))
    }

    /// The application facts of the check, each with its node and status,
    /// by the identity of the declaration that encloses it.
    fn applications(&self) -> &BTreeMap<&'a str, Vec<Application<'a>>> {
        self.applications.get_or_init(|| {
            let check: &'a CheckResult = self.check;
            let mut grouped: BTreeMap<&'a str, Vec<Application<'a>>> = BTreeMap::new();
            for (key, fact) in check.facts().nodes() {
                let (Some(enclosing), Some(application)) =
                    (fact.enclosing.as_deref(), fact.application.value.as_deref())
                else {
                    continue;
                };
                grouped.entry(enclosing).or_default().push((
                    key,
                    fact.application.status,
                    application,
                ));
            }
            grouped
        })
    }

    fn claims(&self) -> &ClaimInputs<'a> {
        self.claims.get_or_init(|| {
            ClaimInputs::new(
                self.snapshot,
                self.resolution,
                Some(self.check),
                self.entries,
            )
            .covering(self.covered)
        })
    }

    fn identities(&self) -> Option<&Identities> {
        self.identities
            .get_or_init(|| {
                let input = crate::resolve_input(self.snapshot).ok()?;
                identities(
                    self.snapshot,
                    &input,
                    self.resolution,
                    Some(self.check),
                    self.entries,
                    self.covered,
                )
                .ok()
            })
            .as_ref()
    }

    /// The declaration record of `declaration`: `{id, kind, module, owner,
    /// access, source, text, binding, facts}`. A module writes no
    /// visibility and has no claim, so its `access` and its `facts` are
    /// `null` and its `text` is the whole formatted module. `binding` is `null`: an
    /// external declaration is accepted only in the embedded standard
    /// library (`docs/spec/01-source-language.md`, "External definitions"),
    /// whose declarations are no records of the local package. `facts` is
    /// `null` when it is not established: the declaration has neither a
    /// claim nor a witness (steps 08 and 13). `None` when the declaration's
    /// owner, its formatted text, or its established `facts` cannot be
    /// stated.
    #[must_use]
    pub fn declaration_record(
        &self,
        declaration: &ResolvedDeclaration,
    ) -> Option<Json> {
        let anchor = declaration.anchor();
        let module = anchor.kind() == DeclarationKind::Module;
        let access = if module {
            Json::Null
        } else {
            Json::string(declaration.access().as_atom())
        };
        Some(object(vec![
            ("id", Json::string(declaration.identity().as_str())),
            ("kind", Json::string(anchor.kind().as_atom())),
            ("module", Json::string(anchor.module())),
            ("owner", self.owner(declaration)?),
            ("access", access),
            (
                "source",
                span_record(declaration.source_id(), declaration.span()),
            ),
            ("text", Json::String(self.text(declaration)?)),
            ("binding", Json::Null),
            (
                "facts",
                if module {
                    Json::Null
                } else {
                    self.facts(declaration).ok()?.unwrap_or(Json::Null)
                },
            ),
        ]))
    }

    /// The declaration record of the module whose source is `source_id`:
    /// its identity, of kind `@module`, its own path as `module`, no owner,
    /// no `access`, its whole source as `source`, its whole formatted text,
    /// no binding, and no `facts`. `None` when it cannot be read.
    #[must_use]
    pub fn module_record(&self, source_id: &str) -> Option<Json> {
        let module = self
            .snapshot
            .modules()
            .find(|module| module.source_id() == source_id)?;
        let identity = module_identity(self.snapshot, source_id)?;
        let whole = ByteSpan::new(0, module.bytes().len());
        let text = self.canonical().get(source_id)?.as_ref()?.text_at(whole);
        Some(object(vec![
            ("id", Json::String(identity.canonical)),
            ("kind", Json::String(identity.kind)),
            ("module", Json::string(module.path())),
            ("owner", Json::Null),
            ("access", Json::Null),
            ("source", span_record(source_id, whole)),
            ("text", Json::String(text)),
            ("binding", Json::Null),
            ("facts", Json::Null),
        ]))
    }

    /// The `facts` record of `declaration`, not a module, in the chapter's
    /// order: `signature` (`null` for an interface and an associated type),
    /// `ceiling` and `effects` of a `proc` or a test ([`Self::rows`]; `null`
    /// otherwise), `errors`, `applications`, `contracts`, `claimIdentity`,
    /// and `witnessIdentity`. Each identity is stated exactly when it exists
    /// (steps 08 and 13), decided for the declaration itself beside any
    /// error elsewhere ([`identities`]), and is `null` otherwise; the record
    /// is established when either exists: `Ok(None)` when neither does.
    ///
    /// Each member is stated exactly where what it names exists. The header
    /// side, `signature`, `errors`, `contracts`, and the `ceiling`, rests on
    /// what the claim record rests on: `signature` and `contracts` are fields
    /// of that record, `errors` is read from the signature, and the ceiling
    /// is the checker's or the written `performs`. With no claim but a
    /// witness, the header is decided (a sound body lies in a declaration
    /// whose header holds no error) and only the `targets` field is not, so
    /// they are read from the record computed without it. The body side,
    /// `applications` and `effects`, rests on the body checked to its end
    /// ([`vibra_types::Facts::sound`], the condition the witness puts on each
    /// member of its group), and is `null` otherwise: an empty list of
    /// applications says the body was checked whole and applies nothing.
    /// `Err(())` when a part of an established record cannot be stated.
    fn facts(&self, declaration: &ResolvedDeclaration) -> Result<Option<Json>, ()> {
        let identity = declaration.identity().as_str();
        let Some(identities) = self
            .identities()
            .and_then(|identities| identities.declarations.get(identity))
        else {
            return Ok(None);
        };
        let (claim_identity, witness_identity) =
            (identities.claim(), identities.witness());
        if claim_identity.is_none() && witness_identity.is_none() {
            return Ok(None);
        }
        self.established(declaration, claim_identity, witness_identity)
            .map(Some)
            .ok_or(())
    }

    /// The `facts` record of `declaration`, whose claim identity is
    /// `claim_identity` and whose witness identity is `witness_identity`, at
    /// least one of them stated ([`Self::facts`]).
    fn established(
        &self,
        declaration: &ResolvedDeclaration,
        claim_identity: Option<&str>,
        witness_identity: Option<&str>,
    ) -> Option<Json> {
        let identity = declaration.identity().as_str();
        let claim = match claim_of(declaration, self.claims()) {
            Ok(record) => record,
            Err(_) if claim_identity.is_none() => claim_of(
                declaration,
                &ClaimInputs::new(
                    self.snapshot,
                    self.resolution,
                    Some(self.check),
                    self.entries,
                ),
            )
            .ok()?,
            Err(_) => return None,
        }
        .canonical_bytes();
        let kind = declaration.anchor().kind();
        let signature = match kind {
            DeclarationKind::Interface | DeclarationKind::AssociatedType => Json::Null,
            _ => record_field(&claim, "signature").unwrap_or(Json::Null),
        };
        let checked = self.body_stated(declaration);
        let (ceiling, effects) = match kind {
            DeclarationKind::Proc | DeclarationKind::Test => {
                let (ceiling, effects) = self.rows(identity, &signature);
                (ceiling, if checked { effects } else { Json::Null })
            }
            _ => (Json::Null, Json::Null),
        };
        let errors = errors(&signature);
        let applications = match self.body_applications(declaration)? {
            Some(applications) => Json::Array(applications),
            None => Json::Null,
        };
        let contracts = match record_field(&claim, "guards")? {
            Json::Array(guards) => guards
                .into_iter()
                .map(|guard| contract(&guard))
                .collect::<Option<Vec<_>>>()?,
            _ => return None,
        };
        Some(object(vec![
            ("signature", signature),
            ("ceiling", ceiling),
            ("effects", effects),
            ("errors", Json::Array(errors)),
            ("applications", applications),
            ("contracts", Json::Array(contracts)),
            ("claimIdentity", Json::optional(claim_identity)),
            ("witnessIdentity", Json::optional(witness_identity)),
        ]))
    }

    /// The `facts` of the entry of the member of an `impl` block
    /// `declaration`: the body side of a declaration's `facts`, all of it,
    /// `{effects, applications}`, read by the builders a declaration's
    /// record uses, each stated where its body was checked to its end and
    /// `null` otherwise. `null` for an entry with no body, a choice. An
    /// entry states no claim and no witness of its own: they are its
    /// owner's. `None` when an application cannot be stated.
    pub fn entry_facts(&self, declaration: &ResolvedDeclaration) -> Option<Json> {
        if !self.has_body(declaration) {
            return Some(Json::Null);
        }
        let effects = match declaration.anchor().kind() {
            DeclarationKind::Proc if self.body_stated(declaration) => {
                self.rows(declaration.identity().as_str(), &Json::Null).1
            }
            _ => Json::Null,
        };
        let applications = match self.body_applications(declaration)? {
            Some(applications) => Json::Array(applications),
            None => Json::Null,
        };
        Some(object(vec![
            ("effects", effects),
            ("applications", applications),
        ]))
    }

    /// The ceiling and the performed row of the `proc` or test `identity`
    /// whose signature record is `signature`. The ceiling is the one the
    /// effects projection states for it (`enclosing.ceiling`): the written
    /// `performs`, with its owner for an operation, as the checker finalized
    /// it for a checked body, and the row of the signature's callable type
    /// for a `proc` with no body. The performed row needs a checked body:
    /// `null` without one, or when the row is not exact.
    fn rows(&self, identity: &str, signature: &Json) -> (Json, Json) {
        let body = self
            .check
            .facts()
            .effects()
            .iter()
            .find(|body| body.identity.as_deref() == Some(identity));
        let exact = |fact: &vibra_types::Fact<vibra_ir::Row>| {
            (fact.status == FactStatus::Exact)
                .then(|| fact.value.as_ref().map(row_json))
                .flatten()
        };
        let written =
            || get(signature, "typeInfo").and_then(|info| get(&info, "effects"));
        let ceiling = body
            .and_then(|body| exact(&body.ceiling))
            .or_else(written)
            .unwrap_or(Json::Null);
        let effects = body
            .and_then(|body| exact(&body.performed))
            .unwrap_or(Json::Null);
        (ceiling, effects)
    }
}

/// An application fact of the check: its node, its status, and the fact.
type Application<'a> = (&'a NodeKey, FactStatus, &'a ApplicationFact);

/// The span of every declaration of `document` that has a body
/// ([`Records::has_body`]), walked with a stack of its own.
fn bodies_of(document: &vibra_syntax::Document) -> Vec<ByteSpan> {
    let (Some(root), Some(text)) = (document.root(), document.text()) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut stack: Vec<&CstNode> = vec![root];
    while let Some(node) = stack.pop() {
        let body = match node.kind() {
            SyntaxKind::FnDecl | SyntaxKind::ProcDecl => Callable::new(node, text)
                .is_some_and(|callable| callable.body().is_some()),
            SyntaxKind::Test | SyntaxKind::ModuleLet => true,
            SyntaxKind::TypeDecl => TypeDecl::new(node, text)
                .and_then(|view| view.invariant())
                .and_then(|invariant| invariant.predicate())
                .is_some_and(|predicate| predicate.node().kind() == SyntaxKind::AnonFn),
            _ => false,
        };
        if body {
            found.push(node.span());
        }
        stack.extend(node.children());
    }
    found
}

/// The ordinary result error types of a declaration whose signature record
/// is `signature`: the error type `E` of a result written `Result(T E)`;
/// none for any other result and for a declaration with no callable type.
fn errors(signature: &Json) -> Vec<Json> {
    let field = get;
    let result = field(signature, "typeInfo").and_then(|info| field(&info, "result"));
    let Some(result) = result else {
        return Vec::new();
    };
    let is_result = field(&result, "kind") == Some(Json::string("@declared"))
        && field(&result, "path") == Some(Json::string("@std.result.Result"));
    match field(&result, "arguments") {
        Some(Json::Array(arguments)) if is_result => {
            arguments.get(1).cloned().into_iter().collect()
        }
        _ => Vec::new(),
    }
}

/// The field `name` of the object `value`.
fn get(value: &Json, name: &str) -> Option<Json> {
    match value {
        Json::Object(fields) => fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value.clone()),
        _ => None,
    }
}

/// The contract record `{kind, predicate, consequence}` of a guard of a
/// claim: `consequence` is `null` for a bare guard.
fn contract(guard: &Json) -> Option<Json> {
    let Json::Object(fields) = guard else {
        return None;
    };
    let get = |name: &str| {
        fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value.clone())
    };
    Some(object(vec![
        ("kind", get("kind")?),
        ("predicate", get("predicate")?),
        ("consequence", get("consequence").unwrap_or(Json::Null)),
    ]))
}

/// The order of the index's `source`: by source, then start, then end.
fn source_order(left: &NodeKey, right: &NodeKey) -> std::cmp::Ordering {
    (&left.source_id, left.span.start(), left.span.end()).cmp(&(
        &right.source_id,
        right.span.start(),
        right.span.end(),
    ))
}

/// The application record of the fact `application` of the node `key`:
/// `{source, kind, callee, calleeType, positional, labels, resultType,
/// dispatch}`, `callee` the identity string or `null`, `dispatch` the
/// dispatch fact or `null` for an application that is no contract call.
/// `calleeType` is the type of the value applied, `null` where what is
/// applied is not a value (a constructor, a contract); `resultType` is
/// required. `None` when a dispatch was not decided, the fact holds no
/// result type, or a type has no JSON form.
#[must_use]
pub fn application_record(
    key: &NodeKey,
    application: &ApplicationFact,
) -> Option<Json> {
    let dispatch = match (&application.dispatch.status, &application.dispatch.value) {
        (FactStatus::Unavailable, _) | (_, None) => return None,
        (_, Some(None)) => Json::Null,
        (_, Some(Some(dispatch))) => object(vec![
            ("contract", Json::string(&dispatch.contract)),
            ("member", Json::string(&dispatch.member)),
            ("receiver", type_json(&dispatch.receiver)?),
            (
                "selection",
                Json::string(&format!("@{}", dispatch.selection.as_str())),
            ),
            ("destination", Json::Bool(dispatch.destination)),
            ("selected", Json::optional(dispatch.selected.as_deref())),
        ]),
    };
    let labels = application
        .labels
        .iter()
        .map(|(label, ty)| Some((label.clone(), type_json(ty)?)))
        .collect::<Option<Vec<_>>>()?;
    Some(object(vec![
        ("source", span_record(&key.source_id, key.span)),
        ("kind", Json::string(application.kind.as_atom())),
        ("callee", Json::optional(application.callee.as_deref())),
        (
            "calleeType",
            nullable_type(application.callee_type.as_ref())?,
        ),
        (
            "positional",
            Json::Array(
                application
                    .positional
                    .iter()
                    .map(type_json)
                    .collect::<Option<Vec<_>>>()?,
            ),
        ),
        ("labels", Json::Object(labels)),
        ("resultType", type_json(application.result_type.as_ref()?)?),
        ("dispatch", dispatch),
    ]))
}

/// The type document of `ty`, or `null` for none; `None` when it has no
/// JSON form.
fn nullable_type(ty: Option<&vibra_ir::Type>) -> Option<Json> {
    ty.map_or(Some(Json::Null), type_json)
}

// ---------------------------------------------------------------------------
// The expansions.

/// The records of the query's check and the subject's identity; `None` when
/// the check did not run or the subject names no declaration.
fn records<'a>(
    capture: &'a WorkspaceCapture,
    resolved: &'a Resolved,
) -> Option<(Records<'a>, &'a str)> {
    let records = parsed_package(capture, resolved)?;
    let subject = resolved.identity()?.canonical.as_str();
    Some((records, subject))
}

/// The records of the query's check, whatever errors its resolution or its
/// check holds; `None` when nothing was resolved, the check did not run, or
/// a module of the snapshot does not parse (Q67): the declarations of such a
/// module are not known, so no list over the package is known whole, and
/// no declaration has a claim or a witness. A resolution error removes no
/// declaration from the resolution's list, and each record states what its
/// own declaration's facts decide, so a list read from these records is
/// never silently shorter.
pub(super) fn parsed_package<'a>(
    capture: &'a WorkspaceCapture,
    resolved: &'a Resolved,
) -> Option<Records<'a>> {
    let inputs = resolved.checked.as_ref()?.inputs();
    let resolution = inputs.resolution.as_ref()?;
    let check = inputs.check.check()?;
    let records = Records::new(
        capture.snapshot()?,
        resolution,
        check,
        inputs.check.entries(),
        inputs.check.covered(),
    );
    records
        .canonical()
        .values()
        .all(Option::is_some)
        .then_some(records)
}

/// The member of `items` with `status`: the list, or unavailable when an
/// item could not be stated.
fn list(items: Option<Vec<Json>>, status: MemberStatus) -> Member {
    items.map_or_else(Member::unavailable, |items| Member {
        status,
        value: Some(MemberValue::Semantic(Json::Array(items))),
    })
}

/// The `references` expansion: the reference records of the local package
/// whose `to` is the subject, sorted by `source`, then `start`, then `end`.
/// A name is bound by resolution alone, so the list is `exact` beside any
/// error of checking.
#[must_use]
pub fn references(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = options;
    let Some((records, subject)) = records(capture, resolved) else {
        return Member::unavailable();
    };
    let mut found = records
        .resolution
        .references()
        .iter()
        .filter(|reference| {
            reference.to().as_str() == subject
                && records.is_local(reference.source_id())
        })
        .collect::<Vec<_>>();
    found.sort_by(|left, right| {
        (left.source_id(), left.span().start(), left.span().end()).cmp(&(
            right.source_id(),
            right.span().start(),
            right.span().end(),
        ))
    });
    list(
        found
            .into_iter()
            .map(|reference| records.reference_record(reference))
            .collect(),
        MemberStatus::Exact,
    )
}

/// The `members` expansion: the declaration records of the declarations
/// directly inside the subject, sorted by the UTF-8 bytes of `id`. For a
/// type or an interface those are the declarations of its module whose
/// owner path is the subject's own path, its members and cases; for a
/// module its top-level declarations, those of the module with no owner.
/// A declaration with nothing inside it has an exact empty list.
#[must_use]
pub fn members(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = options;
    let Some((records, subject)) = records(capture, resolved) else {
        return Member::unavailable();
    };
    let inside = if let Some(module) = records.local.iter().find_map(|source_id| {
        let identity = module_identity(records.snapshot, source_id)?;
        (identity.canonical == subject)
            .then(|| {
                records
                    .snapshot
                    .modules()
                    .find(|module| module.source_id() == *source_id)
            })
            .flatten()
    }) {
        let path = module.path().to_owned();
        records
            .local_declarations()
            .filter(|declaration| {
                let anchor = declaration.anchor();
                anchor.kind() != DeclarationKind::Module
                    && anchor.module() == path
                    && anchor.owner().is_empty()
            })
            .collect::<Vec<_>>()
    } else {
        let Some(owner) = records
            .local_declarations()
            .find(|declaration| declaration.identity().as_str() == subject)
        else {
            return Member::unavailable();
        };
        let anchor = owner.anchor();
        let path = if anchor.owner().is_empty() {
            anchor.name().to_owned()
        } else {
            format!("{}.{}", anchor.owner(), anchor.name())
        };
        records
            .local_declarations()
            .filter(|declaration| {
                declaration.anchor().module() == anchor.module()
                    && declaration.anchor().owner() == path
            })
            .collect::<Vec<_>>()
    };
    let mut found = inside;
    found.sort_by(|left, right| {
        left.identity()
            .as_str()
            .as_bytes()
            .cmp(right.identity().as_str().as_bytes())
    });
    list(
        found
            .into_iter()
            .map(|declaration| records.declaration_record(declaration))
            .collect(),
        MemberStatus::Exact,
    )
}

/// Whether the application record `record` applies `subject`: its `callee`
/// is the subject, or its `dispatch.member` is, or its `dispatch.selected`
/// is. At an interface member taken by `default`, `selected` is `member`,
/// so the record is listed once.
fn applies(record: &Json, subject: &str) -> bool {
    let named = |value: Option<Json>| value == Some(Json::string(subject));
    named(get(record, "callee"))
        || get(record, "dispatch").is_some_and(|dispatch| {
            named(get(&dispatch, "member")) || named(get(&dispatch, "selected"))
        })
}

/// The application records of the local package's bodies that apply the
/// subject and whose kind `keeps` keeps, sorted by `source`: the
/// `applications` of the index's `facts` records filtered, read through the
/// one builder ([`Records::body_applications`]), each body of a member of
/// an `impl` block included. `recovered` when a body of the local package
/// was not checked to its end, so that an application of the subject may be
/// missing. One rule for every subject: at a member of an `impl` block the
/// list holds the applications whose `dispatch.selected` it is, and an
/// application whose selection is `closed` or `dynamic` applies the
/// interface member alone; at an `impl` block and at a choice, which no
/// application applies, it is an exact empty list.
fn applied(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    keeps: fn(&str) -> bool,
) -> Member {
    let Some((records, subject)) = records(capture, resolved) else {
        return Member::unavailable();
    };
    let local = || {
        records
            .resolution
            .declarations()
            .iter()
            .filter(|declaration| records.is_local(declaration.source_id()))
    };
    let mut status = MemberStatus::Exact;
    let mut found = Vec::new();
    for declaration in local() {
        match records.body_applications(declaration) {
            None => return Member::unavailable(),
            Some(None) => {
                if records.has_body(declaration) {
                    status = MemberStatus::Recovered;
                }
            }
            Some(Some(applications)) => found.extend(applications.into_iter().filter(|record| {
                applies(record, subject)
                    && matches!(get(record, "kind"), Some(Json::String(kind)) if keeps(&kind))
            })),
        }
    }
    found.sort_by_cached_key(|record| {
        let source = get(record, "source");
        let part = |name: &str| source.as_ref().and_then(|source| get(source, name));
        let number = |name: &str| match part(name) {
            Some(Json::Integer(number)) => number,
            _ => 0,
        };
        let source_id = match part("sourceId") {
            Some(Json::String(source_id)) => source_id,
            _ => String::new(),
        };
        (source_id, number("start"), number("end"))
    });
    list(Some(found), status)
}

/// The `calls` expansion: the application facts that execute the subject,
/// of kind `@function`, `@procPlan`, or `@contract`.
#[must_use]
pub fn calls(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = options;
    applied(capture, resolved, |kind| {
        matches!(kind, "@function" | "@procPlan" | "@contract")
    })
}

/// The `applications` expansion: every application fact that applies the
/// subject, constructions and the building of plans included. A record
/// projection and a collection lookup apply no declaration, so neither is
/// in any list.
#[must_use]
pub fn applications(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = options;
    applied(capture, resolved, |_| true)
}

/// The `declarations` expansion: the declaration records of every
/// declaration of the local package, its modules included, sorted by the
/// UTF-8 bytes of `id`, whatever the subject ([`Records::declaration_records`]).
/// It is decided per declaration: an error of resolution or of checking
/// elsewhere leaves the records of the sound declarations stated.
#[must_use]
pub fn declarations(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = options;
    let Some(records) = parsed_package(capture, resolved) else {
        return Member::unavailable();
    };
    records
        .declaration_records()
        .map_or_else(Member::unavailable, |found| member(Json::Array(found)))
}
