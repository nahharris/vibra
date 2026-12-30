//! The semantic members of a query: `context`, `source`, `signature`,
//! `type`, `visibility`, and `diagnostics`.
//!
//! `docs/spec/05-tooling.md`, "Structural position and semantic envelope";
//! `docs/spec/07-diagnostics-and-conformance.md`, "Recovery";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q32, Q33, and Q48. Each
//! member is a projection of results the dispatcher hands it in
//! [`Resolved`]: the checker's facts ([`vibra_types::Facts`]), its
//! obligations and `@types.v2` document, its diagnostics, and the
//! resolution. Nothing here checks or resolves, and nothing here decides a
//! status: every `{status, value}` field carries the status of the fact it
//! projects, and a fact nobody recorded is `unavailable` with a `null`
//! value.
//!
//! - **A position** ([`envelope`]) projects the facts of the innermost
//!   checked node that holds the node the reader selects there
//!   ([`vibra_syntax::position::at`]). In trivia or inside recovery the
//!   context is the reader's category and every semantic field is
//!   unavailable, whatever the checker found around it.
//! - **An entity** ([`entity_metadata`]) projects the facts of the name its
//!   declaration introduces, the access resolution gave it, its source, and
//!   the diagnostics inside it.
//!
//! Each member has one shape for every kind of subject: `signature` is
//! `{declaration, application, pattern, obligations}` at a position, an
//! entity, and a slot alike, `declaration` the `@types.v2` signature record
//! of the declaration the payload's `identity` names.
//! - **A slot** of Q48 projects its node's source and the diagnostics inside
//!   it; a section's node is its operand after its keyword, so the source of
//!   `.do` is the body alone.

use std::collections::BTreeMap;

use vibra_diagnostics::{ByteSpan, Diagnostic, LineIndex};
use vibra_ir::{Type, encode_open_type};
use vibra_resolve::{Access, Resolution, ResolvedDeclaration};
use vibra_syntax::position::{Category, Status, at};
use vibra_syntax::source::{Declaration, Module};
use vibra_syntax::{
    DataField, DataNode, DataValue, SyntaxKind, parse_data, parse_source,
};
use vibra_types::{
    ApplicationFact, CheckResult, Fact, FactStatus, Facts, Identity as FactIdentity,
    NodeFact, NodeKey, Obligation, PatternFact,
};

use super::subject::Json;
use super::{CheckedInputs, Member, MemberStatus, MemberValue, QueryOptions, Resolved};
use crate::format_plan::WorkspaceCapture;
use crate::identity::claim::{ClaimInputs, claim_of};
use crate::slot::{Slot, SlotKind, Subject, parse_subject, position_document};

/// The member that holds `value`.
pub(super) fn member(value: Json) -> Member {
    Member {
        status: MemberStatus::Exact,
        value: Some(MemberValue::Semantic(value)),
    }
}

/// A JSON object of `fields`, in order.
pub(super) fn object(fields: Vec<(&str, Json)>) -> Json {
    Json::Object(
        fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

/// The status's name in a payload.
const fn status_name(status: FactStatus) -> &'static str {
    match status {
        FactStatus::Exact => "exact",
        FactStatus::Recovered => "recovered",
        FactStatus::Unavailable => "unavailable",
    }
}

/// `{status: "unavailable", value: null}`.
pub(super) fn unavailable() -> Json {
    object(vec![
        ("status", Json::string("unavailable")),
        ("value", Json::Null),
    ])
}

/// `{status, value}` of `status` and `value`; unavailable when there is no
/// value, since a field without one holds no fact.
pub(super) fn field(status: FactStatus, value: Option<Json>) -> Json {
    match (status, value) {
        (FactStatus::Unavailable, _) | (_, None) => unavailable(),
        (status, Some(value)) => object(vec![
            ("status", Json::string(status_name(status))),
            ("value", value),
        ]),
    }
}

/// The field of `fact`, its value rendered by `render`.
fn fact_field<T>(fact: &Fact<T>, render: impl FnOnce(&T) -> Option<Json>) -> Json {
    field(fact.status, fact.value.as_ref().and_then(render))
}

/// An exact field of a value read from a result that states it whole.
pub(super) fn exact(value: Json) -> Json {
    field(FactStatus::Exact, Some(value))
}

// ---------------------------------------------------------------------------
// VIBON documents as JSON.

/// One step of the walk that turns a decoded VIBON value into JSON.
enum Step<'a> {
    /// Visit a value: a scalar is done, a compound visits its children.
    Visit(&'a DataNode),
    /// Combine the JSON of a compound's children, now on the stack.
    Combine(&'a DataNode),
}

/// The JSON projection of the canonical VIBON text `text`: a record is an
/// object with its fields in written order, a dict an object keyed by its
/// keys' text, a list an array, an atom the string of its text with its
/// `@`, a non-negative integer a number, `void` `null`. The walk keeps its
/// own stack. `None` for a text that does not decode or holds a value with
/// no JSON form here (a negative or fractional number, a character).
pub(super) fn vibon_json(text: &str) -> Option<Json> {
    let document = parse_data(None, text.as_bytes());
    let root = document.value()?;
    let mut steps = vec![Step::Visit(root)];
    let mut done: Vec<Json> = Vec::new();
    while let Some(step) = steps.pop() {
        match step {
            Step::Visit(node) => match node.value() {
                DataValue::String(text) | DataValue::Atom(text) => {
                    done.push(Json::string(text));
                }
                DataValue::Bool(value) => done.push(Json::Bool(*value)),
                DataValue::Void => done.push(Json::Null),
                DataValue::Integer(literal) => {
                    done.push(Json::Integer(literal.body().parse().ok()?));
                }
                DataValue::Character(_) | DataValue::Float(_) => return None,
                DataValue::Record(fields) => {
                    steps.push(Step::Combine(node));
                    steps.extend(
                        fields.iter().rev().map(|field| Step::Visit(field.value())),
                    );
                }
                DataValue::List(items) | DataValue::Tuple(items) => {
                    steps.push(Step::Combine(node));
                    steps.extend(items.iter().rev().map(Step::Visit));
                }
                DataValue::Dict(entries) => {
                    steps.push(Step::Combine(node));
                    steps.extend(
                        entries.iter().rev().map(|entry| Step::Visit(entry.value())),
                    );
                }
            },
            Step::Combine(node) => {
                let (names, count) = match node.value() {
                    DataValue::Record(fields) => (
                        Some(
                            fields
                                .iter()
                                .map(|field| field.name().to_owned())
                                .collect(),
                        ),
                        fields.len(),
                    ),
                    DataValue::Dict(entries) => (
                        Some(
                            entries
                                .iter()
                                .map(|entry| key_text(entry.key()))
                                .collect::<Option<Vec<_>>>()?,
                        ),
                        entries.len(),
                    ),
                    DataValue::List(items) | DataValue::Tuple(items) => {
                        (None, items.len())
                    }
                    _ => return None,
                };
                let children = done.split_off(done.len().checked_sub(count)?);
                done.push(match names {
                    Some(names) => {
                        Json::Object(names.into_iter().zip(children).collect())
                    }
                    None => Json::Array(children),
                });
            }
        }
    }
    done.pop()
}

/// The text of a dict key: a string's scalars, an atom's text, an integer's
/// digits.
fn key_text(key: &DataNode) -> Option<String> {
    match key.value() {
        DataValue::String(text) | DataValue::Atom(text) => Some(text.clone()),
        DataValue::Integer(literal) => Some(literal.body().to_owned()),
        _ => None,
    }
}

/// The type document of `ty`: the JSON projection of its open type
/// encoding, whose binder references index the binders of the enclosing
/// declaration's signature record. A declared type is its path and seed,
/// never its body.
pub(super) fn type_json(ty: &Type) -> Option<Json> {
    vibon_json(&encode_open_type(ty).ok()?)
}

/// The type documents of `types`, in order.
fn types_json(types: &[Type]) -> Option<Json> {
    types
        .iter()
        .map(type_json)
        .collect::<Option<Vec<_>>>()
        .map(Json::Array)
}

/// A type document, or `null` for a type the fact does not hold.
fn optional_type(ty: Option<&Type>) -> Option<Json> {
    ty.map_or(Some(Json::Null), type_json)
}

// ---------------------------------------------------------------------------
// Identities, spans, and texts.

/// The kind atom of each declaration resolution knows, by identity: the
/// local package's and the embedded library's.
fn kinds(resolution: Option<&Resolution>) -> BTreeMap<&str, &'static str> {
    resolution
        .into_iter()
        .flat_map(|resolution| {
            resolution
                .declarations()
                .iter()
                .chain(resolution.library_declarations())
        })
        .map(|declaration| {
            (
                declaration.identity().as_str(),
                declaration.anchor().kind().as_atom(),
            )
        })
        .collect()
}

/// The identity record `{kind, canonical}` of `identity`: a local's kind is
/// `@localBinding`, a declaration's the kind of its anchor. `None` for a
/// declaration resolution does not know.
fn identity_json(
    identity: &FactIdentity,
    kinds: &BTreeMap<&str, &'static str>,
) -> Option<Json> {
    let kind = match identity {
        FactIdentity::Local(_) => "@localBinding",
        FactIdentity::Declaration(canonical) => kinds.get(canonical.as_str())?,
    };
    Some(object(vec![
        ("kind", Json::string(kind)),
        ("canonical", Json::string(identity.canonical())),
    ]))
}

/// The text of the source `source_id`: a captured module, a project file of
/// a local package, or an embedded library module.
fn source_text(capture: &WorkspaceCapture, source_id: &str) -> Option<String> {
    let captured = capture.snapshot().and_then(|snapshot| {
        snapshot
            .modules()
            .find(|module| module.source_id() == source_id)
            .and_then(|module| std::str::from_utf8(module.bytes()).ok())
            .map(str::to_owned)
    });
    captured
        .or_else(|| {
            position_document(capture, source_id)
                .ok()
                .and_then(|document| document.text().map(str::to_owned))
        })
        .or_else(|| crate::library_source(source_id).map(str::to_owned))
}

/// The `SpanDocument` of `span` in the source `source_id` of text `text`.
fn span_json(source_id: Option<&str>, span: ByteSpan, text: &str) -> Json {
    let index = LineIndex::new(text);
    let position = |offset: usize| {
        let position = index.position(offset);
        object(vec![
            ("line", Json::count(position.line)),
            ("column", Json::count(position.column)),
        ])
    };
    object(vec![
        ("sourceId", Json::optional(source_id)),
        ("start", Json::count(span.start())),
        ("end", Json::count(span.end())),
        ("startPosition", position(span.start())),
        ("endPosition", position(span.end())),
    ])
}

/// The `DiagnosticDocument` of `diagnostic`: each span rendered against the
/// text of its own source, and a span whose source was never read against
/// the empty document, as the command line renders the envelope's.
fn diagnostic_json(capture: &WorkspaceCapture, diagnostic: &Diagnostic) -> Json {
    let text = |source_id: Option<&str>| {
        source_id
            .and_then(|source_id| source_text(capture, source_id))
            .unwrap_or_default()
    };
    let primary = text(diagnostic.source_id());
    let related = diagnostic
        .related()
        .iter()
        .map(|related| {
            let source_id = related.source_id.as_deref().or(diagnostic.source_id());
            let owned = if source_id == diagnostic.source_id() {
                primary.clone()
            } else {
                text(source_id)
            };
            object(vec![
                (
                    "span",
                    span_json(related.source_id.as_deref(), related.span, &owned),
                ),
                ("message", Json::string(&related.message)),
            ])
        })
        .collect();
    let fixes = diagnostic
        .fixes()
        .iter()
        .map(|fix| {
            object(vec![
                ("description", Json::string(fix.description())),
                ("safe", Json::Bool(fix.is_safe())),
                (
                    "expectedRevision",
                    Json::string(fix.expected_revision().as_str()),
                ),
            ])
        })
        .collect();
    object(vec![
        ("schemaVersion", Json::Integer(2)),
        ("code", Json::string(diagnostic.code().as_atom())),
        ("level", Json::string(diagnostic.level().as_atom())),
        ("message", Json::string(diagnostic.message())),
        (
            "primarySpan",
            span_json(diagnostic.source_id(), diagnostic.primary_span(), &primary),
        ),
        ("related", Json::Array(related)),
        (
            "notes",
            Json::Array(
                diagnostic
                    .notes()
                    .iter()
                    .map(|note| Json::string(note))
                    .collect(),
            ),
        ),
        ("fixes", Json::Array(fixes)),
    ])
}

/// The JSON obligation record of `obligation`, field for field as the
/// `check` payload carries it.
fn obligation_json(capture: &WorkspaceCapture, obligation: &Obligation) -> Json {
    let text = source_text(capture, obligation.source_id()).unwrap_or_default();
    object(vec![
        ("kind", Json::string(obligation.kind().atom())),
        ("declaration", Json::string(obligation.declaration())),
        ("predicateIdentity", Json::string(obligation.predicate())),
        (
            "source",
            span_json(Some(obligation.source_id()), obligation.span(), &text),
        ),
        ("status", Json::string(obligation.status().atom())),
        (
            "ruleIds",
            Json::Array(
                obligation
                    .rules()
                    .iter()
                    .map(|rule| Json::string(rule))
                    .collect(),
            ),
        ),
        (
            "dependencies",
            Json::Array(
                obligation
                    .dependencies()
                    .iter()
                    .map(|dependency| Json::string(dependency))
                    .collect(),
            ),
        ),
        (
            "counterexample",
            Json::optional(obligation.counterexample()),
        ),
    ])
}

// ---------------------------------------------------------------------------
// The facts of a node.

/// The innermost node of `source_id` the check recorded facts for whose span
/// holds `span`: the node itself when it has facts. A node whose facts are
/// not known ([`Facts::known`]), in a declaration a resolution error lies in
/// or that reads a broken signature, carries no fact, so there the selected
/// node is its own fact node.
pub(super) fn fact_node<'f>(
    facts: &'f Facts,
    source_id: &str,
    span: ByteSpan,
) -> Option<(&'f NodeKey, &'f NodeFact)> {
    facts
        .nodes()
        .filter(|(key, _)| {
            key.source_id.as_ref() == source_id
                && key.span.contains_span(span)
                && facts.known(source_id, key.span)
        })
        .min_by_key(|(key, _)| key.span.len())
}

/// The `expectedType` field: `{status, value, written}`, the type the
/// context expected and whether it was written, with the fact's status.
fn expected_json(fact: &Fact<(Type, bool)>) -> Json {
    let value = fact
        .value
        .as_ref()
        .filter(|_| fact.status != FactStatus::Unavailable)
        .and_then(|(ty, written)| Some((type_json(ty)?, *written)));
    value.map_or_else(unavailable, |(ty, written)| {
        object(vec![
            ("status", Json::string(status_name(fact.status))),
            ("value", ty),
            ("written", Json::Bool(written)),
        ])
    })
}

/// The identity record of the declaration `identity`, or `null` for none.
fn declaration_json(
    identity: Option<&str>,
    kinds: &BTreeMap<&str, &'static str>,
) -> Option<Json> {
    identity.map_or(Some(Json::Null), |identity| {
        identity_json(&FactIdentity::Declaration(identity.to_owned()), kinds)
    })
}

/// The application fact's value: its callee an identity record.
fn application_json(
    application: &ApplicationFact,
    kinds: &BTreeMap<&str, &'static str>,
) -> Option<Json> {
    let labels = application
        .labels
        .iter()
        .map(|(label, ty)| Some((label.clone(), type_json(ty)?)))
        .collect::<Option<Vec<_>>>()?;
    let dispatch = fact_field(&application.dispatch, |dispatch| {
        dispatch.as_ref().map_or(Some(Json::Null), |dispatch| {
            Some(object(vec![
                ("contract", Json::string(&dispatch.contract)),
                ("member", Json::string(&dispatch.member)),
                ("receiver", type_json(&dispatch.receiver)?),
                ("selection", Json::string(dispatch.selection.as_str())),
                ("destination", Json::Bool(dispatch.destination)),
                ("selected", Json::optional(dispatch.selected.as_deref())),
            ]))
        })
    });
    Some(object(vec![
        ("kind", Json::string(application.kind.as_atom())),
        (
            "callee",
            declaration_json(application.callee.as_deref(), kinds)?,
        ),
        (
            "calleeType",
            optional_type(application.callee_type.as_ref())?,
        ),
        ("positional", types_json(&application.positional)?),
        ("labels", Json::Object(labels)),
        (
            "resultType",
            optional_type(application.result_type.as_ref())?,
        ),
        ("dispatch", dispatch),
    ]))
}

/// The pattern fact's value: its constructor an identity record.
fn pattern_json(
    pattern: &PatternFact,
    kinds: &BTreeMap<&str, &'static str>,
) -> Option<Json> {
    let bindings = pattern
        .bindings
        .iter()
        .map(|(identity, ty)| {
            Some(object(vec![
                ("identity", identity_json(identity, kinds)?),
                ("type", type_json(ty)?),
            ]))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(object(vec![
        ("kind", Json::string(pattern.kind.as_atom())),
        ("scrutineeType", type_json(&pattern.scrutinee_type)?),
        ("bindings", Json::Array(bindings)),
        (
            "constructor",
            declaration_json(pattern.constructor.as_deref(), kinds)?,
        ),
    ]))
}

/// The facts the envelope projects at one node.
#[derive(Clone, Debug)]
pub struct Envelope {
    /// `<sourceId>#<start>-<end>` of the node whose facts these are.
    pub node_id: String,
    /// The role.
    pub role: Json,
    /// The context.
    pub context: Json,
    /// What the node binds or refers to.
    pub identity: Json,
    /// The type the context expected, and whether it was written.
    pub expected_type: Json,
    /// The type the node has.
    pub observed_type: Json,
    /// The locals a name there may bind to, `{name, identity}` in lexical
    /// order.
    pub visible_locals: Json,
    /// What the module's imports bind, `{name, identity}` in written order.
    pub visible_imports: Json,
    /// The declarations a name there may bind to, in identity order.
    pub declaration_candidates: Json,
    /// The application fact.
    pub application: Json,
    /// The pattern fact.
    pub pattern: Json,
    /// The obligations whose span holds the node.
    pub obligations: Json,
}

impl Envelope {
    /// The envelope of a node with no semantic fact: in trivia or inside
    /// recovery, the reader's category is its context, with the reader's
    /// status, and every other field is unavailable.
    fn syntactic(node_id: String, context: Option<(&str, Status)>) -> Self {
        let context = context.map_or_else(unavailable, |(name, status)| {
            field(
                match status {
                    Status::Exact => FactStatus::Exact,
                    Status::Recovered => FactStatus::Recovered,
                },
                Some(Json::string(name)),
            )
        });
        Self {
            node_id,
            role: unavailable(),
            context,
            identity: unavailable(),
            expected_type: unavailable(),
            observed_type: unavailable(),
            visible_locals: unavailable(),
            visible_imports: unavailable(),
            declaration_candidates: unavailable(),
            application: unavailable(),
            pattern: unavailable(),
            obligations: unavailable(),
        }
    }

    /// The `context` member: `{nodeId, role, context, identity,
    /// visibleLocals, visibleImports, declarationCandidates}`.
    fn context_json(&self) -> Json {
        object(vec![
            ("nodeId", Json::string(&self.node_id)),
            ("role", self.role.clone()),
            ("context", self.context.clone()),
            ("identity", self.identity.clone()),
            ("visibleLocals", self.visible_locals.clone()),
            ("visibleImports", self.visible_imports.clone()),
            ("declarationCandidates", self.declaration_candidates.clone()),
        ])
    }

    /// The `type` member: `{expectedType, observedType}`.
    fn type_json(&self) -> Json {
        object(vec![
            ("expectedType", self.expected_type.clone()),
            ("observedType", self.observed_type.clone()),
        ])
    }
}

/// The node at the position subject of `resolved`: its document, offset,
/// selected span, category, and structural status.
pub(super) fn position(resolved: &Resolved) -> Option<(&str, usize)> {
    match parse_subject(resolved.subject()).ok()? {
        Subject::Position { path, offset } => Some((path, offset)),
        _ => None,
    }
}

/// The envelope of the node at `span` of `source_id`, whose reader category
/// is `category` with `status`, from the results `inputs` holds.
fn envelope_at(
    capture: &WorkspaceCapture,
    inputs: &CheckedInputs,
    source_id: &str,
    span: ByteSpan,
    category: Option<(Category, Status)>,
) -> Envelope {
    let own_id = format!("{source_id}#{}-{}", span.start(), span.end());
    match category {
        Some((Category::Trivia, status)) => {
            return Envelope::syntactic(own_id, Some(("trivia", status)));
        }
        Some((Category::Recovery, status)) => {
            return Envelope::syntactic(own_id, Some(("recovery", status)));
        }
        _ => {}
    }
    let check = inputs.check.check();
    // What resolution found is read where the check's facts are known: in
    // a workspace that resolves, and beside what does not.
    let resolution = inputs.resolution.as_ref().filter(|resolution| {
        !resolution.has_errors()
            || check.is_some_and(|check| check.facts().known(source_id, span))
    });
    let kinds = kinds(resolution);
    let found = check.and_then(|check| fact_node(check.facts(), source_id, span));
    let Some((key, fact)) = found else {
        let mut envelope = Envelope::syntactic(own_id, None);
        if let Some(identity) = data_reference(capture, resolution, source_id, span) {
            envelope.role = exact(Json::string("@entityReference"));
            envelope.identity = identity;
        }
        envelope.visible_locals = visible_locals(resolution, source_id, span);
        envelope.visible_imports = visible_imports(resolution, source_id, &kinds);
        envelope.declaration_candidates = candidates(resolution, source_id);
        return envelope;
    };
    let node = key.span;
    let obligations = obligations_in(capture, check, source_id, node, |span| {
        span.contains_span(node)
    });
    Envelope {
        node_id: format!("{source_id}#{}-{}", node.start(), node.end()),
        role: fact_field(&fact.role, |role| Some(Json::string(role.as_atom()))),
        context: fact_field(&fact.context, |context| {
            Some(Json::string(context.as_str()))
        }),
        identity: fact_field(&fact.identity, |identity| {
            identity_json(identity, &kinds)
        }),
        expected_type: expected_json(&fact.expected),
        observed_type: fact_field(&fact.observed, type_json),
        visible_locals: visible_locals(resolution, source_id, node),
        visible_imports: visible_imports(resolution, source_id, &kinds),
        declaration_candidates: candidates(resolution, source_id),
        application: fact_field(&fact.application, |application| {
            application_json(application, &kinds)
        }),
        pattern: fact_field(&fact.pattern, |pattern| pattern_json(pattern, &kinds)),
        obligations,
    }
}

/// The identity field of the node at `span` of the project file `source_id`
/// when its typed data slot is an entity reference (04, "Targets"): a
/// target's `entry`, each entry of its `effects`, and a grant's `provider`,
/// which names a driver. The identity is the declaration whose path the
/// atom is, and `unavailable` where no declaration has it, as for a driver.
/// `None` for a node no such slot holds, or a source that is no project
/// file.
fn data_reference(
    capture: &WorkspaceCapture,
    resolution: Option<&Resolution>,
    source_id: &str,
    span: ByteSpan,
) -> Option<Json> {
    let document = position_document(capture, source_id).ok()?;
    let DataValue::Record(fields) = document.value()?.value() else {
        return None;
    };
    let mut references: Vec<&DataNode> = Vec::new();
    if let Some(DataValue::List(targets)) =
        data_field(fields, "targets").map(DataNode::value)
    {
        for target in targets {
            let DataValue::Record(target) = target.value() else {
                continue;
            };
            references.extend(data_field(target, "entry"));
            if let Some(DataValue::List(effects)) =
                data_field(target, "effects").map(DataNode::value)
            {
                references.extend(effects);
            }
            if let Some(DataValue::Dict(grants)) =
                data_field(target, "grants").map(DataNode::value)
            {
                for grant in grants {
                    if let DataValue::Record(binding) = grant.value().value() {
                        references.extend(data_field(binding, "provider"));
                    }
                }
            }
        }
    }
    let DataValue::Atom(path) = references
        .into_iter()
        .find(|reference| reference.span() == span)?
        .value()
    else {
        return None;
    };
    let declaration = path.rsplit_once('.').and_then(|(module, name)| {
        resolution?
            .declarations()
            .iter()
            .chain(resolution?.library_declarations())
            .find(|declaration| {
                let anchor = declaration.anchor();
                anchor.module() == module
                    && anchor.owner().is_empty()
                    && anchor.name() == name
            })
    });
    Some(declaration.map_or_else(unavailable, |declaration| {
        exact(object(vec![
            ("kind", Json::string(declaration.anchor().kind().as_atom())),
            ("canonical", Json::string(declaration.identity().as_str())),
        ]))
    }))
}

/// The value of the field `name` of the record of `fields`.
fn data_field<'d>(fields: &'d [DataField], name: &str) -> Option<&'d DataNode> {
    fields
        .iter()
        .find(|field| field.name() == name)
        .map(DataField::value)
}

/// The `obligations` field of the subject at `subject` of `source_id`: the
/// obligations of `source_id` whose span `keeps` keeps. They are complete
/// when the check recovered from no error
/// ([`vibra_types::CheckResult::types_known`]), and otherwise when the
/// declaration that holds the subject is sound
/// ([`vibra_types::Facts::sound`]): its own status decides, not the check's.
/// Unavailable otherwise.
fn obligations_in(
    capture: &WorkspaceCapture,
    check: Option<&CheckResult>,
    source_id: &str,
    subject: ByteSpan,
    keeps: impl Fn(ByteSpan) -> bool,
) -> Json {
    let Some(check) = check else {
        return unavailable();
    };
    let obligations = if check.types_known() {
        check.obligations()
    } else if check.facts().sound(source_id, subject) {
        check.facts().obligations()
    } else {
        return unavailable();
    };
    exact(Json::Array(
        obligations
            .iter()
            .filter(|obligation| {
                obligation.source_id() == source_id && keeps(obligation.span())
            })
            .map(|obligation| obligation_json(capture, obligation))
            .collect(),
    ))
}

/// The `declaration` field of `signature`: the signature record of the
/// declaration the payload's `identity` names, the one its `@claim.v2`
/// record holds ([`claim_of`]; `docs/spec/06-runtime.md`, "Open
/// signatures"), `null` when it names none or one with no signature record;
/// unavailable when the checker's types of that declaration are not known.
/// A subject names a declaration of the snapshot only, so the claim's
/// inputs hold it. Where not every type of the check is known, the record
/// of a sound declaration ([`vibra_types::Facts::sound`]) of any kind is the
/// one the check's facts keep ([`vibra_types::Facts::signature`]).
fn declaration_signature(
    capture: &WorkspaceCapture,
    inputs: &CheckedInputs,
    resolved: &Resolved,
) -> Json {
    let Some(check) = inputs.check.check() else {
        return unavailable();
    };
    if !check.types_known() {
        let Some(identity) = resolved.identity() else {
            return exact(Json::Null);
        };
        let Some(declaration) = inputs.resolution.as_ref().and_then(|resolution| {
            resolution.declarations().iter().find(|declaration| {
                declaration.identity().as_str() == identity.canonical
            })
        }) else {
            return exact(Json::Null);
        };
        if !check
            .facts()
            .sound(declaration.source_id(), declaration.span())
        {
            return unavailable();
        }
        // 06, "Open signatures": an associated type has no signature record.
        if declaration.anchor().kind() == vibra_resolve::DeclarationKind::AssociatedType
        {
            return exact(Json::Null);
        }
        return check
            .facts()
            .signature(&identity.canonical)
            .and_then(vibon_json)
            .map_or_else(unavailable, exact);
    }
    let record = resolved.identity().and_then(|identity| {
        let resolution = inputs.resolution.as_ref()?;
        let declaration = resolution.declarations().iter().find(|declaration| {
            declaration.identity().as_str() == identity.canonical
        })?;
        let claims = ClaimInputs::new(
            capture.snapshot()?,
            resolution,
            inputs.check.check(),
            inputs.check.entries(),
        )
        .covering(inputs.check.covered());
        let claim = claim_of(declaration, &claims).ok()?;
        record_field(&claim.canonical_bytes(), "signature")
    });
    exact(record.unwrap_or(Json::Null))
}

/// The locals a name written at `span` may bind to: those name binding
/// scopes at the innermost statement of `source_id` that holds it (the
/// parameters of the enclosing callables, the names enclosing patterns bind,
/// and the earlier `let`s of the same sequence), each `{name, identity}`, in
/// the order of their binders' spans; unavailable outside every statement,
/// or when resolution failed.
fn visible_locals(
    resolution: Option<&Resolution>,
    source_id: &str,
    span: ByteSpan,
) -> Json {
    resolution
        .and_then(|resolution| {
            resolution
                .visible_locals()
                .into_iter()
                .filter(|visible| {
                    visible.source_id() == source_id
                        && visible.span().contains_span(span)
                })
                .min_by_key(|visible| visible.span().len())
        })
        .map_or_else(unavailable, |visible| {
            let mut binders = visible
                .names()
                .iter()
                .zip(visible.binders())
                .collect::<Vec<_>>();
            binders.sort_by_key(|(_, binder)| (binder.start(), binder.end()));
            exact(Json::Array(
                binders
                    .into_iter()
                    .map(|(name, binder)| {
                        object(vec![
                            ("name", Json::string(name)),
                            (
                                "identity",
                                object(vec![
                                    ("kind", Json::string("@localBinding")),
                                    (
                                        "canonical",
                                        Json::string(
                                            FactIdentity::binder(source_id, *binder)
                                                .canonical(),
                                        ),
                                    ),
                                ]),
                            ),
                        ])
                    })
                    .collect(),
            ))
        })
}

/// What the imports of the module `source_id` bind, in written order: each
/// `{name, identity}`, the identity record of the module or declaration it
/// names, `null` when it names nothing resolution identified; unavailable
/// when resolution failed.
fn visible_imports(
    resolution: Option<&Resolution>,
    source_id: &str,
    kinds: &BTreeMap<&str, &'static str>,
) -> Json {
    resolution.map_or_else(unavailable, |resolution| {
        exact(Json::Array(
            resolution
                .imports()
                .iter()
                .filter(|import| import.source_id() == source_id)
                .map(|import| {
                    // An import names a module or a declaration; every
                    // declaration resolution identifies is in `kinds`, so an
                    // identity that is not is the module's.
                    let identity = import.to().map_or(Json::Null, |to| {
                        let canonical = to.as_str();
                        object(vec![
                            (
                                "kind",
                                Json::string(
                                    kinds.get(canonical).copied().unwrap_or("@module"),
                                ),
                            ),
                            ("canonical", Json::string(canonical)),
                        ])
                    });
                    object(vec![
                        ("name", Json::string(import.name())),
                        ("identity", identity),
                    ])
                })
                .collect(),
        ))
    })
}

/// The top-level declarations a name in the module `source_id` may bind
/// to, as identity records in identity order: its own, every public one of
/// a module it imports, and each declaration an import names. A private
/// declaration of another module is no candidate. Unavailable when
/// resolution failed.
fn candidates(resolution: Option<&Resolution>, source_id: &str) -> Json {
    let Some(resolution) = resolution else {
        return unavailable();
    };
    let all = || {
        resolution
            .declarations()
            .iter()
            .chain(resolution.library_declarations())
            .filter(|declaration| {
                declaration.anchor().owner().is_empty()
                    && declaration.implementation().is_none()
            })
    };
    let imports = resolution
        .imports()
        .iter()
        .filter(|import| import.source_id() == source_id)
        .collect::<Vec<_>>();
    let mut found = all()
        .filter(|declaration| {
            declaration.source_id() == source_id
                || imports.iter().any(|import| {
                    import.to() == Some(declaration.identity())
                        || (declaration.anchor().module() == import.path()
                            && declaration.access() == Access::Public)
                })
        })
        .collect::<Vec<&ResolvedDeclaration>>();
    found
        .sort_by(|left, right| left.identity().as_str().cmp(right.identity().as_str()));
    found.dedup_by(|left, right| left.identity() == right.identity());
    exact(Json::Array(
        found
            .into_iter()
            .map(|declaration| {
                object(vec![
                    ("kind", Json::string(declaration.anchor().kind().as_atom())),
                    ("canonical", Json::string(declaration.identity().as_str())),
                ])
            })
            .collect(),
    ))
}

/// Whether `resolved` is a position in trivia (a comment or whitespace) or
/// inside recovery, a part of no node of the checked tree (RQ-07 of the step
/// 27 review; Q32): there `context` is the reader's category and every other
/// semantic field of every member is unavailable, whatever the check
/// recorded elsewhere.
pub(super) fn holds_no_fact(capture: &WorkspaceCapture, resolved: &Resolved) -> bool {
    position(resolved).is_some_and(|(path, offset)| {
        position_document(capture, path)
            .ok()
            .is_some_and(|document| {
                at(&document, offset).is_ok_and(|structural| {
                    matches!(
                        structural.category(),
                        Category::Trivia | Category::Recovery
                    )
                })
            })
    })
}

/// The envelope of a position subject: the facts of the innermost checked
/// node that holds the node the reader selects at the offset. `None` for a
/// subject that is no position, or when no check was made.
#[must_use]
pub fn envelope(capture: &WorkspaceCapture, resolved: &Resolved) -> Option<Envelope> {
    let inputs = resolved.checked.as_ref()?.inputs();
    let (path, offset) = position(resolved)?;
    let document = position_document(capture, path).ok()?;
    let structural = at(&document, offset).ok()?;
    Some(envelope_at(
        capture,
        inputs,
        path,
        structural.span(),
        Some((structural.category(), structural.status())),
    ))
}

// ---------------------------------------------------------------------------
// Entities and slots.

/// The metadata of an entity: the envelope of the name its declaration
/// introduces, and the access and representation.
#[derive(Clone, Debug)]
pub struct EntityMetadata {
    /// The envelope at the declaration's name.
    pub envelope: Envelope,
    /// `{access, representation}`, when resolution knows the declaration.
    pub visibility: Option<Json>,
}

/// The metadata of an entity subject; `None` for any other subject, or when
/// no check was made.
#[must_use]
pub fn entity_metadata(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
) -> Option<EntityMetadata> {
    if resolved.kind() != super::ResolvedKind::Entity {
        return None;
    }
    let inputs = resolved.checked.as_ref()?.inputs();
    let slot = resolved.slot()?;
    let canonical = resolved.identity()?.canonical.as_str();
    let check = inputs.check.check();
    let name = check
        .and_then(|check| {
            check
                .facts()
                .nodes()
                .filter(|(key, fact)| {
                    key.source_id.as_ref() == slot.path
                        && slot.span.contains_span(key.span)
                        && matches!(
                            &fact.identity.value,
                            Some(FactIdentity::Declaration(identity)) if identity == canonical
                        )
                        && fact.role.value == Some(vibra_types::NodeRole::Declaration)
                })
                .map(|(key, _)| key.span)
                .min_by_key(|span| span.start())
        })
        .unwrap_or(slot.span);
    // An answer has one node: at an entity the declaration, whose facts are
    // those of the name it introduces.
    let mut envelope = envelope_at(capture, inputs, &slot.path, name, None);
    if let Some(node_id) = resolved.node_id() {
        node_id.clone_into(&mut envelope.node_id);
    }
    let declaration = inputs.resolution.as_ref().and_then(|resolution| {
        resolution
            .declarations()
            .iter()
            .find(|declaration| declaration.identity().as_str() == canonical)
    });
    let visibility = declaration.map(|declaration| {
        let access = declaration.access().as_atom();
        let representation = (declaration.anchor().kind()
            == vibra_resolve::DeclarationKind::Type)
            .then(|| representation(capture, slot).unwrap_or(access));
        object(vec![
            ("access", Json::string(access)),
            ("representation", Json::optional(representation)),
        ])
    });
    Some(EntityMetadata {
        envelope,
        visibility,
    })
}

/// The field `name` of the VIBON record `document`, as JSON.
pub(super) fn record_field(document: &str, name: &str) -> Option<Json> {
    let parsed = parse_data(None, document.as_bytes());
    let DataValue::Record(fields) = parsed.value()?.value() else {
        return None;
    };
    let span = fields
        .iter()
        .find(|field| field.name() == name)?
        .value()
        .span();
    vibon_json(document.get(span.start()..span.end())?)
}

/// The written `representation` of the type declared at `slot`, when it
/// writes one.
fn representation(capture: &WorkspaceCapture, slot: &Slot) -> Option<&'static str> {
    let text = source_text(capture, &slot.path)?;
    let document = parse_source(Some(&slot.path), text.as_bytes());
    let module: Module<'_> = vibra_syntax::module(&document)?;
    let tag =
        module.declarations().into_iter().find_map(
            |declaration| match declaration {
                Declaration::Type(view) if view.node().span() == slot.span => {
                    view.representation().and_then(|section| section.tag())
                }
                _ => None,
            },
        )?;
    match tag.text() {
        "@public" => Some("@public"),
        "@private" => Some("@private"),
        _ => None,
    }
}

/// The span and text a slot's `source` reads: a section's operand after its
/// keyword, every other node whole.
pub(super) fn slot_source(
    capture: &WorkspaceCapture,
    slot: &Slot,
) -> Option<(ByteSpan, String)> {
    let text = source_text(capture, &slot.path)?;
    let span = match slot.kind {
        SlotKind::Section(keyword)
            if keyword != "signature" && !slot.span.is_empty() =>
        {
            operand_span(&text, &slot.path, slot.span).unwrap_or(slot.span)
        }
        _ => slot.span,
    };
    Some((span, text))
}

/// The span of the operand of the section that spans `span`: from the first
/// significant leaf after its keyword, the leaf it starts with, to its end.
/// `None` for a section with no operand.
fn operand_span(text: &str, path: &str, span: ByteSpan) -> Option<ByteSpan> {
    let document = parse_source(Some(path), text.as_bytes());
    let mut pending = vec![document.root()?];
    let mut leaves = Vec::new();
    while let Some(node) = pending.pop() {
        if node.children().is_empty() {
            if span.contains_span(node.span())
                && !node.span().is_empty()
                && !matches!(node.kind(), SyntaxKind::Whitespace | SyntaxKind::Comment)
            {
                leaves.push(node.span());
            }
            continue;
        }
        pending.extend(node.children().iter().rev().filter(|child| {
            child.span().start() < span.end() && span.start() < child.span().end()
        }));
    }
    leaves.sort_by_key(|leaf| leaf.start());
    let operand = leaves.get(1)?;
    Some(ByteSpan::new(operand.start(), span.end()))
}
/// The diagnostics of the check whose primary span lies in `span` of
/// `source_id`, rendered.
fn diagnostics_in(
    capture: &WorkspaceCapture,
    inputs: &CheckedInputs,
    source_id: &str,
    holds: impl Fn(ByteSpan) -> bool,
) -> Json {
    Json::Array(
        inputs
            .check
            .diagnostics()
            .iter()
            .filter(|diagnostic| {
                diagnostic.source_id() == Some(source_id)
                    && holds(diagnostic.primary_span())
            })
            .map(|diagnostic| diagnostic_json(capture, diagnostic))
            .collect(),
    )
}

// ---------------------------------------------------------------------------
// The members.

/// The `context` member: the node, its role, context, and identity, and what
/// is visible there. Its `nodeId` is the payload's at every subject that
/// names a node: a position's fact node, an entity's declaration, and a
/// slot's node, whose other fields hold no fact.
#[must_use]
pub fn context(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = options;
    envelope(capture, resolved)
        .or_else(|| entity_metadata(capture, resolved).map(|entity| entity.envelope))
        .or_else(|| {
            let checked = resolved.checked.is_some();
            let slot = resolved.kind() == super::ResolvedKind::Slot;
            resolved
                .node_id()
                .filter(|_| checked && slot)
                .map(|node_id| Envelope::syntactic(node_id.to_owned(), None))
        })
        .map_or_else(Member::unavailable, |envelope| {
            member(envelope.context_json())
        })
}

/// The `source` member: `{span, text}` of the entity or the slot; a
/// section's is its operand alone.
#[must_use]
pub fn source(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = options;
    let Some(slot) = resolved.slot().filter(|slot| {
        slot.exists
            && !matches!(slot.kind, SlotKind::Position | SlotKind::ModuleDirectory)
    }) else {
        return Member::unavailable();
    };
    slot_source(capture, slot).map_or_else(Member::unavailable, |(span, text)| {
        member(object(vec![
            ("span", span_json(Some(&slot.path), span, &text)),
            (
                "text",
                Json::string(text.get(span.start()..span.end()).unwrap_or_default()),
            ),
        ]))
    })
}

/// The `signature` member, one shape for every subject: `{declaration,
/// application, pattern, obligations}`. `declaration` is the signature
/// record of the declaration the payload's `identity` names. At a position,
/// `application` and `pattern` are the node's facts and `obligations` those
/// whose span holds the node; at an entity or a slot, `application` and
/// `pattern` are unavailable, as at a node that is neither, and
/// `obligations` are those whose span lies in the subject's.
#[must_use]
pub fn signature(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = options;
    let Some(inputs) = resolved.checked.as_ref().map(super::Checked::inputs) else {
        return Member::unavailable();
    };
    let check = inputs.check.check();
    let (application, pattern, obligations) =
        if let Some(envelope) = envelope(capture, resolved) {
            (envelope.application, envelope.pattern, envelope.obligations)
        } else if let Some(slot) = resolved.slot().filter(|slot| {
            slot.exists
                && !matches!(slot.kind, SlotKind::Position | SlotKind::ModuleDirectory)
        }) {
            let obligations =
                obligations_in(capture, check, &slot.path, slot.span, |span| {
                    slot.span.contains_span(span)
                });
            (unavailable(), unavailable(), obligations)
        } else {
            return Member::unavailable();
        };
    let declaration = if holds_no_fact(capture, resolved) {
        unavailable()
    } else {
        declaration_signature(capture, inputs, resolved)
    };
    member(object(vec![
        ("declaration", declaration),
        ("application", application),
        ("pattern", pattern),
        ("obligations", obligations),
    ]))
}

/// The `type` member: `{expectedType, observedType}` at a position, or at
/// the name an entity's declaration introduces.
#[must_use]
pub fn type_member(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = options;
    envelope(capture, resolved)
        .or_else(|| entity_metadata(capture, resolved).map(|entity| entity.envelope))
        .map_or_else(Member::unavailable, |envelope| member(envelope.type_json()))
}

/// The `visibility` member of an entity: `{access, representation}`, the
/// representation `null` for a declaration that is no type.
#[must_use]
pub fn visibility(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = options;
    entity_metadata(capture, resolved)
        .and_then(|entity| entity.visibility)
        .map_or_else(Member::unavailable, member)
}

/// The `diagnostics` member: at a position, those whose primary span holds
/// it; for an entity or a slot, those whose primary span lies in its node.
/// It is `{status, value}` like every other field, so it has one shape where
/// it applies and where it does not.
#[must_use]
pub fn diagnostics(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = options;
    let Some(inputs) = resolved.checked.as_ref().map(super::Checked::inputs) else {
        return Member::unavailable();
    };
    if let Some((path, offset)) = position(resolved) {
        return member(exact(diagnostics_in(capture, inputs, path, |span| {
            span.contains(offset) || (span.is_empty() && span.start() == offset)
        })));
    }
    let Some(slot) = resolved.slot().filter(|slot| {
        slot.exists
            && !matches!(slot.kind, SlotKind::Position | SlotKind::ModuleDirectory)
    }) else {
        return Member::unavailable();
    };
    let Some((span, _)) = slot_source(capture, slot) else {
        return Member::unavailable();
    };
    member(exact(diagnostics_in(
        capture,
        inputs,
        &slot.path,
        |primary| span.contains_span(primary),
    )))
}
