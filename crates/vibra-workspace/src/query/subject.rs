//! The subject of a query, resolved against the capture; the `diagnostic`
//! member of a code subject; and the one rendering of a result as the JSON
//! `query` payload.
//!
//! `docs/spec/05-tooling.md`, "Workspace queries" and "Command payloads";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q33, Q36, Q37, Q42, Q48.
//! A code subject reads the registry and takes no snapshot; every other
//! subject needs the capture, a capture fault answers its diagnostics, and a
//! snapshot past the nesting limit answers the limit alone. A position or an
//! atom is resolved by [`crate::slot::resolve`], the one resolver.

use std::fmt::{self, Write as _};

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_resolve::{
    Anchor, DeclarationKind, Resolution, ResolvedDeclaration, implementation_identity,
};
use vibra_syntax::source::{AtomPart, Declaration};
use vibra_syntax::{is_reserved_word, parse_source};

use super::{
    Identity, Include, Member, MemberStatus, MemberValue, QueryOptions, QueryRefusal,
    QueryResult, Resolved, ResolvedKind,
};
use crate::format_plan::WorkspaceCapture;
use crate::slot::{
    Candidate, Slot, SlotKind, SlotRefusal, Subject, block_name, parse_subject, resolve,
};
use crate::snapshot::SourceSnapshot;

/// The registry entry of a diagnostic code: `{code, level, domain, summary,
/// fixCapability}` (Q37).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistryEntry {
    /// The code atom.
    pub code: &'static str,
    /// The level atom.
    pub level: &'static str,
    /// The domain.
    pub domain: &'static str,
    /// The registry's summary.
    pub summary: &'static str,
    /// The fix capability atom.
    pub fix_capability: &'static str,
}

impl RegistryEntry {
    /// The entry of `code`.
    #[must_use]
    pub const fn of(code: DiagnosticCode) -> Self {
        Self {
            code: code.as_atom(),
            level: code.level().as_atom(),
            domain: code.domain().as_str(),
            summary: code.summary(),
            fix_capability: code.fix_capability().as_atom(),
        }
    }
}

/// The `diagnostic` member: the registry entry of a code subject, exact;
/// unavailable for every other subject, which has no entry.
#[must_use]
pub fn diagnostic(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = (capture, options);
    resolved
        .code()
        .map_or_else(Member::unavailable, |code| Member {
            status: MemberStatus::Exact,
            value: Some(MemberValue::Diagnostic(RegistryEntry::of(code))),
        })
}

/// Resolves the subject `text` against `capture`.
///
/// # Errors
///
/// [`QueryRefusal::InvalidInput`] for a subject that is none of the four
/// forms or selects nothing; [`QueryRefusal::Ambiguous`] for one a part of
/// which selects several candidates with no ordinal after it;
/// [`QueryRefusal::CaptureFault`] when the workspace was not captured;
/// [`QueryRefusal::LimitExceeded`] when the snapshot holds a document past
/// the source nesting limit.
pub fn resolve_subject(
    capture: &WorkspaceCapture,
    text: &str,
) -> Result<Resolved, QueryRefusal> {
    let subject = parse_subject(text)
        .map_err(|invalid| QueryRefusal::InvalidInput(invalid.reason().to_owned()))?;
    if let Subject::DiagnosticCode(code) = subject {
        return Ok(Resolved {
            subject: text.to_owned(),
            kind: ResolvedKind::DiagnosticCode,
            identity: Some(Identity {
                kind: "@diagnosticCode".to_owned(),
                canonical: code.as_atom().to_owned(),
            }),
            node_id: None,
            code: Some(code),
            slot: None,
            revision: None,
            checked: None,
        });
    }
    let Some(snapshot) = capture.snapshot() else {
        return Err(QueryRefusal::CaptureFault(capture.diagnostics().to_vec()));
    };
    if !snapshot.limit_faults().is_empty() {
        return Err(QueryRefusal::LimitExceeded(
            snapshot.limit_faults().to_vec(),
        ));
    }
    let revision = capture.revision().map(str::to_owned);
    if matches!(subject, Subject::Workspace) {
        return Ok(Resolved {
            subject: text.to_owned(),
            kind: ResolvedKind::Workspace,
            identity: None,
            node_id: None,
            code: None,
            slot: None,
            revision,
            checked: None,
        });
    }
    let slot = resolve(capture, &subject).map_err(|refusal| match refusal {
        SlotRefusal::InvalidInput(reason) => QueryRefusal::InvalidInput(reason),
        SlotRefusal::Ambiguous(candidates) => {
            QueryRefusal::Ambiguous(Box::new(ambiguous(text, &candidates)))
        }
    })?;
    let resolution = needs_resolution(slot.kind)
        .then(|| crate::resolve_input(snapshot).ok())
        .flatten()
        .map(|input| vibra_resolve::resolve(&input));
    let identity = identity_of(snapshot, resolution.as_ref(), &slot);
    let kind = match &subject {
        Subject::Position { .. } => ResolvedKind::Position,
        Subject::Atom(parts) if is_entity(parts, &slot) && identity.is_some() => {
            ResolvedKind::Entity
        }
        _ => ResolvedKind::Slot,
    };
    let node_id = node_of(capture, &slot)
        .map(|span| format!("{}#{}-{}", slot.path, span.start(), span.end()));
    Ok(Resolved {
        subject: text.to_owned(),
        kind,
        identity,
        node_id,
        code: None,
        slot: Some(slot),
        revision,
        checked: None,
    })
}

/// The span of the node a slot names (RQ-10 of the step 27 review): a
/// section's operand, the node `edit replace` takes and `source` reads, and
/// every other slot's own span. An absent section has a place and no node,
/// and so has a module to create and a directory of modules.
fn node_of(capture: &WorkspaceCapture, slot: &Slot) -> Option<ByteSpan> {
    if !slot.exists || slot.kind == SlotKind::ModuleDirectory {
        return None;
    }
    match slot.kind {
        SlotKind::Section(_) if slot.span.is_empty() => None,
        SlotKind::Section(_) => {
            super::semantic::slot_source(capture, slot).map(|(span, _)| span)
        }
        _ => Some(slot.span),
    }
}

/// The `@tool.invalidPlan` of an ambiguous subject: no primary location,
/// one related span per candidate, in source order (Q42).
fn ambiguous(subject: &str, candidates: &[Candidate]) -> Diagnostic {
    candidates.iter().enumerate().fold(
        Diagnostic::new(
            DiagnosticCode::ToolInvalidPlan,
            ByteSpan::empty_at(0),
            format!(
                "a part of `{subject}` selects {} candidates; an ordinal part after it selects one",
                candidates.len()
            ),
        ),
        |diagnostic, (index, candidate)| {
            diagnostic.with_related_source(
                candidate.path.clone(),
                candidate.span,
                format!("candidate ({index})"),
            )
        },
    )
}

/// Whether an atom subject names an entity: every part a word, the last
/// not reserved, at a declaration that has an entity path.
fn is_entity(parts: &[AtomPart<'_>], slot: &Slot) -> bool {
    parts.iter().all(|part| matches!(part, AtomPart::Word(_)))
        && parts.last().is_some_and(
            |last| matches!(last, AtomPart::Word(word) if !is_reserved_word(word)),
        )
        && matches!(
            slot.kind,
            SlotKind::Type
                | SlotKind::Interface
                | SlotKind::Fn
                | SlotKind::Proc
                | SlotKind::Let
                | SlotKind::Case
                | SlotKind::AssociatedType
        )
}

/// Whether the identity of a slot of `kind` is a declaration's that
/// resolution records: not a module, which is no declaration it lists, and
/// not a directory, an import, or a data value, which have none.
const fn needs_resolution(kind: SlotKind) -> bool {
    !matches!(
        kind,
        SlotKind::ModuleDirectory
            | SlotKind::Module
            | SlotKind::Use
            | SlotKind::DataDocument
            | SlotKind::DataValue
    )
}

/// The identity of `slot`: a module's own; none for a directory, a module
/// to create, an import, or a data slot; otherwise that of the innermost
/// declaration whose span contains the slot's, an `impl` block included,
/// which is a declaration with an identity of its own (Q4, Q46).
fn identity_of(
    snapshot: &SourceSnapshot,
    resolution: Option<&Resolution>,
    slot: &Slot,
) -> Option<Identity> {
    if !slot.exists {
        return None;
    }
    if slot.kind == SlotKind::Module {
        return module_identity(snapshot, &slot.path);
    }
    if !needs_resolution(slot.kind) {
        return None;
    }
    let declaration = resolution?
        .declarations()
        .iter()
        .filter(|declaration| {
            declaration.source_id() == slot.path
                && declaration.span().contains_span(slot.span)
        })
        .min_by_key(|declaration| declaration.span().len())?;
    if let Some(identity) = block_identity(snapshot, declaration, slot) {
        return Some(identity);
    }
    Some(Identity {
        kind: declaration.anchor().kind().as_atom().to_owned(),
        canonical: declaration.identity().as_str().to_owned(),
    })
}

/// The identity of the `impl` block of `owner`, a type or an interface,
/// that holds `slot` outside every member: the anchor of the owner's
/// package, version, and module, whose owner is `owner`'s name, whose kind
/// is `@impl`, and whose name is the block's ([`block_name`]), the identity
/// each of its members' identities starts with.
fn block_identity(
    snapshot: &SourceSnapshot,
    owner: &ResolvedDeclaration,
    slot: &Slot,
) -> Option<Identity> {
    let anchor = owner.anchor();
    if !matches!(
        anchor.kind(),
        DeclarationKind::Type | DeclarationKind::Interface
    ) {
        return None;
    }
    let module = snapshot
        .modules()
        .find(|module| module.source_id() == slot.path)?;
    let document = parse_source(Some(&slot.path), module.bytes());
    let text = document.text()?;
    let blocks = vibra_syntax::module(&document)?
        .declarations()
        .into_iter()
        .flat_map(|declaration| match declaration {
            Declaration::Type(view) => view.impls(),
            Declaration::Interface(view) => view.impls(),
            _ => Vec::new(),
        })
        .collect::<Vec<_>>();
    let block = blocks.into_iter().find(|block| {
        let span = block.node().span();
        span.contains_span(slot.span) && owner.span().contains_span(span)
    })?;
    let name = block_name(text, block)?;
    let identity = implementation_identity(
        anchor.package(),
        anchor.version(),
        anchor.module(),
        anchor.name(),
        &name,
    );
    Some(Identity {
        kind: "@impl".to_owned(),
        canonical: identity.as_str().to_owned(),
    })
}

/// The identity of the module whose source is `source_id`: the anchor of its
/// package, its path, and its last word, of kind `@module`.
pub(super) fn module_identity(
    snapshot: &SourceSnapshot,
    source_id: &str,
) -> Option<Identity> {
    let (unit, module) = snapshot.units().iter().find_map(|unit| {
        unit.modules()
            .iter()
            .find(|module| module.source_id() == source_id)
            .map(|module| (unit, module))
    })?;
    let package = unit
        .package()
        .unwrap_or_else(|| snapshot.project().project().package());
    let name = module.path().rsplit('.').next().unwrap_or_default();
    let identity = Anchor::new(
        package.name(),
        package.version(),
        module.path(),
        "",
        DeclarationKind::Module,
        name,
    )
    .identity();
    Some(Identity {
        kind: DeclarationKind::Module.as_atom().to_owned(),
        canonical: identity.as_str().to_owned(),
    })
}

/// A JSON value of a payload, its object fields in written order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Json {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A non-negative integer.
    Integer(u64),
    /// A string.
    String(String),
    /// An array.
    Array(Vec<Self>),
    /// An object.
    Object(Vec<(String, Self)>),
}

impl Json {
    /// A string value.
    #[must_use]
    pub fn string(text: &str) -> Self {
        Self::String(text.to_owned())
    }

    /// A string value, or `null`.
    #[must_use]
    pub fn optional(text: Option<&str>) -> Self {
        text.map_or(Self::Null, Self::string)
    }

    /// An integer value of a count or an offset.
    #[must_use]
    pub fn count(value: usize) -> Self {
        Self::Integer(u64::try_from(value).unwrap_or(u64::MAX))
    }

    /// An array of strings, or `null`.
    #[must_use]
    pub fn strings(items: Option<&[&str]>) -> Self {
        items.map_or(Self::Null, |items| {
            Self::Array(items.iter().map(|item| Self::string(item)).collect())
        })
    }
}

impl fmt::Display for Json {
    /// The JSON text, with no layout. A payload's depth is fixed by its
    /// shape, so the recursion is bounded by it.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Null => formatter.write_str("null"),
            Self::Bool(value) => write!(formatter, "{value}"),
            Self::Integer(value) => write!(formatter, "{value}"),
            Self::String(text) => write_string(formatter, text),
            Self::Array(items) => {
                formatter.write_char('[')?;
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        formatter.write_char(',')?;
                    }
                    item.fmt(formatter)?;
                }
                formatter.write_char(']')
            }
            Self::Object(fields) => {
                formatter.write_char('{')?;
                for (index, (name, value)) in fields.iter().enumerate() {
                    if index > 0 {
                        formatter.write_char(',')?;
                    }
                    write_string(formatter, name)?;
                    formatter.write_char(':')?;
                    value.fmt(formatter)?;
                }
                formatter.write_char('}')
            }
        }
    }
}

fn write_string(formatter: &mut fmt::Formatter<'_>, text: &str) -> fmt::Result {
    formatter.write_char('"')?;
    for character in text.chars() {
        match character {
            '"' => formatter.write_str("\\\"")?,
            '\\' => formatter.write_str("\\\\")?,
            '\n' => formatter.write_str("\\n")?,
            '\r' => formatter.write_str("\\r")?,
            '\t' => formatter.write_str("\\t")?,
            control if u32::from(control) < 0x20 => {
                write!(formatter, "\\u{:04x}", u32::from(control))?;
            }
            other => formatter.write_char(other)?,
        }
    }
    formatter.write_char('"')
}

fn identity_json(identity: Option<&Identity>) -> Json {
    identity.map_or(Json::Null, |identity| {
        Json::Object(vec![
            ("kind".to_owned(), Json::string(&identity.kind)),
            ("canonical".to_owned(), Json::string(&identity.canonical)),
        ])
    })
}

/// The shape of the include `include` where it holds no fact: the member's
/// own fields, each `{status: "unavailable", value: null}`, and each of its
/// fields that carries no status `null` (RQ-11 of the step 27 review). The
/// structural record states its version and the status `unavailable`.
/// `index`, whose shape its own step defines, is the unavailable field.
fn unavailable_include(include: Include) -> Json {
    let fields = |names: &[&str], value: fn() -> Json| {
        Json::Object(
            names
                .iter()
                .map(|name| ((*name).to_owned(), value()))
                .collect(),
        )
    };
    match include {
        Include::Syntax => Json::Object(
            [
                ("schemaVersion", Json::Integer(2)),
                ("offset", Json::Null),
                ("sourceId", Json::Null),
                ("span", Json::Null),
                ("mode", Json::Null),
                ("syntaxKind", Json::Null),
                ("category", Json::Null),
                ("status", Json::string("unavailable")),
                ("permittedForms", Json::Null),
                ("permittedLabels", Json::Null),
            ]
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
        ),
        Include::Context => {
            let mut context = vec![("nodeId".to_owned(), Json::Null)];
            if let Json::Object(rest) = fields(
                &[
                    "role",
                    "context",
                    "identity",
                    "visibleLocals",
                    "visibleImports",
                    "declarationCandidates",
                ],
                super::semantic::unavailable,
            ) {
                context.extend(rest);
            }
            Json::Object(context)
        }
        Include::Source => fields(&["span", "text"], || Json::Null),
        Include::Signature => fields(
            &["declaration", "application", "pattern", "obligations"],
            super::semantic::unavailable,
        ),
        Include::Type => fields(
            &["expectedType", "observedType"],
            super::semantic::unavailable,
        ),
        Include::Effects => fields(
            &["enclosing", "application", "target", "authority", "awaited"],
            super::semantic::unavailable,
        ),
        Include::Visibility => fields(&["access", "representation"], || Json::Null),
        Include::Diagnostic => fields(
            &["code", "level", "domain", "summary", "fixCapability"],
            || Json::Null,
        ),
        Include::Diagnostics | Include::Index => super::semantic::unavailable(),
    }
}

/// The JSON form of a member: the value of one that was produced, and
/// `unavailable` for one that holds no fact.
fn member_json(member: &Member, unavailable: impl FnOnce() -> Json) -> Json {
    match &member.value {
        Some(MemberValue::Diagnostic(entry)) => Json::Object(vec![
            ("code".to_owned(), Json::string(entry.code)),
            ("level".to_owned(), Json::string(entry.level)),
            ("domain".to_owned(), Json::string(entry.domain)),
            ("summary".to_owned(), Json::string(entry.summary)),
            (
                "fixCapability".to_owned(),
                Json::string(entry.fix_capability),
            ),
        ]),
        Some(MemberValue::Syntax(record)) => record.json(),
        Some(MemberValue::Semantic(value)) => value.clone(),
        None => unavailable(),
    }
}

impl QueryResult {
    /// The `query` payload: `{subject, resolvedKind, identity, metadata,
    /// expansions}`, `metadata` holding the compact `{nodeId, identity,
    /// resolvedKind}` and one member per include, `expansions` one per
    /// expansion. This is the one rendering of a result: the command line
    /// and the conformance handler read it.
    #[must_use]
    pub fn payload(&self) -> Json {
        let kind = Json::string(self.resolved_kind.as_str());
        let identity = identity_json(self.identity.as_ref());
        let mut metadata = vec![
            ("nodeId".to_owned(), Json::optional(self.node_id.as_deref())),
            ("identity".to_owned(), identity.clone()),
            ("resolvedKind".to_owned(), kind.clone()),
        ];
        metadata.extend(self.metadata.iter().map(|(include, member)| {
            (
                include.as_str().to_owned(),
                member_json(member, || unavailable_include(*include)),
            )
        }));
        let expansions = self
            .expansions
            .iter()
            .map(|(expand, member)| {
                (
                    expand.as_str().to_owned(),
                    member_json(member, super::semantic::unavailable),
                )
            })
            .collect();
        Json::Object(vec![
            ("subject".to_owned(), Json::string(&self.subject)),
            ("resolvedKind".to_owned(), kind),
            ("identity".to_owned(), identity),
            ("metadata".to_owned(), Json::Object(metadata)),
            ("expansions".to_owned(), Json::Object(expansions)),
        ])
    }
}
