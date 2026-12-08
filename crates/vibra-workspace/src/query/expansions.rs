//! The `references`, `members`, `calls`, `applications`, and
//! `declarations` expansions, and the index records they are lists of.
//!
//! `docs/spec/05-tooling.md`, "Workspace queries" and "Index records";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q28 and Q34. Each expansion is
//! a list of the index's records in their JSON form, sorted as the index
//! sorts them, so an expansion and the index never disagree:
//!
//! - **`references`** holds the reference records of the local package whose
//!   `to` is the subject, sorted by `source`, then `start`, then `end`;
//! - **`members`** the declaration records of the subject's members, sorted
//!   by the UTF-8 bytes of `id`;
//! - **`calls`** the application facts whose `callee` is the subject and
//!   whose kind is `@function` or `@procPlan`, and **`applications`** every
//!   application fact whose `callee` is the subject, each sorted by
//!   `source`;
//! - **`declarations`** the declaration records of the local package,
//!   modules included, sorted by the UTF-8 bytes of `id`, whatever the
//!   subject.
//!
//! "The subject" is the declaration the payload's `identity` names. Every
//! record is built from the facts of the query's one check and resolution
//! ([`super::Checked`]), the identities of steps 08 and 13
//! ([`crate::identity::identities`]), and the claim records they hash
//! ([`claim_of`]); nothing here checks, resolves, or decides a fact. An
//! expansion is unavailable when the check did not run, when the snapshot
//! does not resolve (but for `declarations`, which is decided per
//! declaration beside a resolution error), or when the subject of an
//! expansion that reads one names no declaration; a record that cannot be
//! stated whole makes its expansion unavailable, so no list is ever
//! silently shorter. The output bound of Q28 is the renderer's: an envelope
//! that would pass it is the exhausted envelope, whose expansions are empty
//! lists, never a truncated one.
//!
//! The JSON form writes an absent optional field as `null`.

use std::cell::OnceCell;
use std::collections::BTreeMap;

use vibra_diagnostics::ByteSpan;
use vibra_fmt::fragment::CanonicalDocument;
use vibra_resolve::{
    DeclarationKind, Resolution, ResolvedDeclaration, ResolvedReference,
};
use vibra_syntax::parse_source;
use vibra_types::{ApplicationFact, ApplicationKind, CheckResult, FactStatus, NodeKey};

use super::effects::{row_json, span_record};
use super::semantic::{member, object, record_field, type_json};
use super::subject::{Json, module_identity};
use super::{Expand, Member, QueryOptions, Resolved};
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
}

impl<'a> Records<'a> {
    /// The records of `snapshot` as `resolution` resolved it and `check`
    /// checked it, with the entry facts and the covered binary targets of
    /// that check ([`crate::WorkspaceCheck`]). The resolution must hold no error: a
    /// record of a snapshot that does not resolve would state a partial
    /// list as a whole one.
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
        }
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
        let checked = self
            .check
            .facts()
            .sound(declaration.source_id(), declaration.span());
        let (ceiling, effects) = match kind {
            DeclarationKind::Proc | DeclarationKind::Test => {
                let (ceiling, effects) = self.rows(identity, &signature);
                (ceiling, if checked { effects } else { Json::Null })
            }
            _ => (Json::Null, Json::Null),
        };
        let errors = errors(&signature);
        let applications = if checked {
            let mut applications = self
                .applications()
                .get(identity)
                .cloned()
                .unwrap_or_default();
            applications.sort_by(|(left, ..), (right, ..)| source_order(left, right));
            Json::Array(
                applications
                    .into_iter()
                    .map(|(key, status, application)| {
                        (status != FactStatus::Unavailable)
                            .then(|| application_record(key, application))
                            .flatten()
                    })
                    .collect::<Option<Vec<_>>>()?,
            )
        } else {
            Json::Null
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
/// the snapshot does not resolve, the check did not run, or the subject
/// names no declaration.
fn records<'a>(
    capture: &'a WorkspaceCapture,
    resolved: &'a Resolved,
) -> Option<(Records<'a>, &'a str)> {
    let records = package(capture, resolved)?;
    let subject = resolved.identity()?.canonical.as_str();
    Some((records, subject))
}

/// The records of the query's check; `None` when the snapshot does not
/// resolve or the check did not run.
fn package<'a>(
    capture: &'a WorkspaceCapture,
    resolved: &'a Resolved,
) -> Option<Records<'a>> {
    parsed_package(capture, resolved).filter(|records| !records.resolution.has_errors())
}

/// The records of the query's check, whatever errors its resolution holds;
/// `None` when nothing was resolved or the check did not run. A resolution
/// error removes no declaration from the resolution's list, and a module
/// that does not parse has no canonical text, so no record of it can be
/// stated: a list read from these records is never silently shorter.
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
    Some(records)
}

/// The member of `items`: the list, or unavailable when an item could not
/// be stated.
fn list(items: Option<Vec<Json>>) -> Member {
    items.map_or_else(Member::unavailable, |items| member(Json::Array(items)))
}

/// The `references` expansion: the reference records of the local package
/// whose `to` is the subject, sorted by `source`, then `start`, then `end`.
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
    )
}

/// The `members` expansion: the declaration records of the subject's
/// members, the declarations of its module whose owner path is the
/// subject's own path, sorted by the UTF-8 bytes of `id`; empty for a
/// declaration that has none.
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
    let mut found = records
        .local_declarations()
        .filter(|declaration| {
            declaration.anchor().module() == anchor.module()
                && declaration.anchor().owner() == path
        })
        .collect::<Vec<_>>();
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
    )
}

/// The application records whose callee is the subject and whose kind
/// `keeps` keeps, sorted by `source`.
fn applied(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    keeps: fn(ApplicationKind) -> bool,
) -> Member {
    let Some((records, subject)) = records(capture, resolved) else {
        return Member::unavailable();
    };
    let mut found = records
        .check
        .facts()
        .nodes()
        .filter(|(key, _)| records.is_local(&key.source_id))
        .filter_map(|(key, fact)| {
            let application = fact.application.value.as_deref()?;
            (fact.application.status != FactStatus::Unavailable
                && application.callee.as_deref() == Some(subject)
                && keeps(application.kind))
            .then_some((key, application))
        })
        .collect::<Vec<_>>();
    found.sort_by(|(left, _), (right, _)| source_order(left, right));
    list(
        found
            .into_iter()
            .map(|(key, application)| application_record(key, application))
            .collect(),
    )
}

/// The `calls` expansion: the application facts that execute the subject,
/// of kind `@function` or `@procPlan`.
#[must_use]
pub fn calls(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = options;
    applied(capture, resolved, |kind| {
        matches!(kind, ApplicationKind::Function | ApplicationKind::ProcPlan)
    })
}

/// The `applications` expansion: every application fact whose callee is
/// the subject, constructions and the building of plans included. A record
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
/// UTF-8 bytes of `id`, whatever the subject. It is decided per
/// declaration: an error elsewhere, a name error included, leaves the
/// records of the sound declarations stated.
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
    let modules = records
        .local
        .iter()
        .map(|source_id| records.module_record(source_id));
    let declarations = records
        .local_declarations()
        .map(|declaration| records.declaration_record(declaration));
    let Some(mut found) = modules.chain(declarations).collect::<Option<Vec<_>>>()
    else {
        return Member::unavailable();
    };
    let id = |record: &Json| match record {
        Json::Object(fields) => fields.first().map(|(_, id)| id.clone()),
        _ => None,
    };
    found.sort_by_cached_key(|record| match id(record) {
        Some(Json::String(id)) => id,
        _ => String::new(),
    });
    member(Json::Array(found))
}
