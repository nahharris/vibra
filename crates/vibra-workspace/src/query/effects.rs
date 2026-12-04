//! The `effects` member and the `effectWitnesses` expansion.
//!
//! `docs/spec/05-tooling.md`, "Effect and authority projections";
//! `docs/spec/07-diagnostics-and-conformance.md`, "Contract, effect and
//! authority diagnostics" (the witness chain);
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q35. Both are projections of
//! the facts of the query's one check ([`vibra_types::Facts::effects`],
//! which the checker finalizes after each body's verdict) and of the
//! target's validated recipes ([`crate::entry::EntryFacts`]); nothing here
//! checks, resolves, or computes a row.
//!
//! The `effects` value is `{enclosing, application, target, authority,
//! awaited}`, each `{status, value}`:
//!
//! - **`enclosing`** is the innermost body that holds the subject,
//!   `{identity, kind, ceiling, performed}`, each `{status, value}`; `null`
//!   outside every body. A rejected body's `performed` is unavailable.
//! - **`application`** at an application is `{immediate, latent,
//!   awaitSite}`: the row the `await` nodes inside its operands perform,
//!   the complete row of the plan it builds (empty when it builds none),
//!   and the span record of the `await` whose direct operand it is, else
//!   `null`. At a node that is no application it is `null`.
//! - **`target`** is filled only when the enclosing body is the entry of a
//!   binary target: the entry, the bindings as projections of its recipes
//!   (never grants), the operations they allow, and the operations startup
//!   performs to choose a resource, and `policies`, each policy a binding
//!   names, by its hash, in plain terms.
//! - **`authority`** lists one entry per grant leaf of each grant-typed
//!   local in scope at the subject, none outside every statement and
//!   guard: exact, with its recipe's leaf, policy hash, and limits, for a
//!   parameter of a target's entry; otherwise with
//!   `null` leaf, policy, and limits and the status `unavailable`, the
//!   explicit unknown. It grants nothing: every field is data.
//! - **`awaited`** at the application an `await` directly takes, when it
//!   applies a member bound with `external @host`, is `{operation,
//!   delivery, binding}`: the member's registry row and, as a fact of its
//!   own, the binding of the receiver's recipe leaf in a target's entry;
//!   `null` at any other node.
//!
//! The `effectWitnesses` expansion is the enclosing body's witness of each
//! performed root, `{root, hops}` in identity order, each hop `{span,
//! callee: {kind, identity}}`: the chain `@effect.outsideCeiling` reports,
//! with its tie-breaks, computed by the checker's one search.

use std::collections::BTreeMap;

use vibra_diagnostics::ByteSpan;
use vibra_host::policy;
use vibra_host::recipe::{Leaf, Limits};
use vibra_ir::{EntityRef, Row, Type};
use vibra_resolve::{DeclarationKind, Resolution};
use vibra_syntax::parse_source;
use vibra_syntax::position::at;
use vibra_syntax::source::{Callable, CallableKind};
use vibra_types::{
    ApplicationFact, BodyEffects, BodyKind, Fact, FactStatus, Facts, HostOperation,
    NodeKey,
};

use super::semantic::{exact, fact_node, field, member, object, position, unavailable};
use super::subject::Json;
use super::{CheckedInputs, Member, QueryOptions, Resolved, ResolvedKind};
use crate::entry::EntryFacts;
use crate::format_plan::WorkspaceCapture;
use crate::slot::{SlotKind, position_document};

/// Where a subject lies: its source and its node.
struct Located {
    source_id: String,
    span: ByteSpan,
}

/// Where the subject of `resolved` lies: the node the reader selects at a
/// position, or the node of an entity or a slot.
fn locate(capture: &WorkspaceCapture, resolved: &Resolved) -> Option<Located> {
    if let Some((path, offset)) = position(resolved) {
        let document = position_document(capture, path).ok()?;
        let structural = at(&document, offset).ok()?;
        return Some(Located {
            source_id: path.to_owned(),
            span: structural.span(),
        });
    }
    let slot = resolved.slot().filter(|slot| {
        slot.exists
            && !matches!(slot.kind, SlotKind::Position | SlotKind::ModuleDirectory)
    })?;
    matches!(resolved.kind(), ResolvedKind::Entity | ResolvedKind::Slot).then(|| {
        Located {
            source_id: slot.path.clone(),
            span: slot.span,
        }
    })
}

/// The facts of the query's check at `located`, when the check recorded
/// them and the standard library loaded. Where a module fails to resolve,
/// the facts of what resolved are kept; at a subject in a declaration none
/// of whose facts is known ([`Facts::known`]) there are none, so every field
/// is unavailable.
fn facts<'i>(
    inputs: &'i CheckedInputs,
    located: &Located,
) -> Option<(&'i Facts, &'i Resolution)> {
    let resolution = inputs.resolution.as_ref()?;
    let check = inputs.check.check()?;
    let facts = check.facts();
    facts
        .known(&located.source_id, located.span)
        .then_some((facts, resolution))
}

// ---------------------------------------------------------------------------
// Records.

/// The entity reference record `{path, seed}` of `entity`.
fn entity_json(entity: &EntityRef) -> Json {
    object(vec![
        ("path", Json::string(&format!("@{}", entity.path()))),
        ("seed", Json::string(entity.seed())),
    ])
}

/// The row record `{roots}` of `row`, its roots sorted by path.
pub(super) fn row_json(row: &Row) -> Json {
    object(vec![(
        "roots",
        Json::Array(row.roots().iter().map(entity_json).collect()),
    )])
}

/// The span record `{sourceId, start, end}` of `span` in `source_id`.
pub(super) fn span_record(source_id: &str, span: ByteSpan) -> Json {
    object(vec![
        ("sourceId", Json::string(source_id)),
        ("start", Json::count(span.start())),
        ("end", Json::count(span.end())),
    ])
}

/// The field of the row `fact`.
fn row_field(fact: &Fact<Row>) -> Json {
    field(fact.status, fact.value.as_ref().map(row_json))
}

/// The limits record of `limits`: the bounds that are set, `null` when none
/// is, as a grant projection writes them.
fn limits_json(limits: &Limits) -> Json {
    if limits.is_unbounded() {
        return Json::Null;
    }
    let bounds = [
        ("invocations", limits.invocations),
        ("inputBytes", limits.input_bytes),
        ("outputBytes", limits.output_bytes),
    ];
    Json::Object(
        bounds
            .into_iter()
            .filter_map(|(name, bound)| {
                let bound = usize::try_from(bound?).ok()?;
                Some((name.to_owned(), Json::count(bound)))
            })
            .collect(),
    )
}

// ---------------------------------------------------------------------------
// The enclosing body.

/// What holds the subject: the innermost body the checker recorded, an
/// anonymous `fn` of a checked body among them, or no body; unavailable
/// when an anonymous `fn` the checker did not record, one written in a body
/// it did not check, lies between them.
enum Enclosing<'f> {
    /// No body holds it.
    None,
    /// The innermost body.
    Body(&'f BodyEffects),
    /// An anonymous `fn` the checker did not record, inside the innermost
    /// body, holds it.
    Unknown,
}

/// The body of `facts` that holds `located`.
fn enclosing<'f>(
    capture: &WorkspaceCapture,
    facts: &'f Facts,
    located: &Located,
) -> Enclosing<'f> {
    let body = facts
        .effects()
        .iter()
        .filter(|body| {
            body.source_id.as_ref() == located.source_id
                && body.span.contains_span(located.span)
        })
        .min_by_key(|body| body.span.len());
    let within = body.map(|body| body.span);
    if anonymous_fn(capture, &located.source_id, within, located.span) {
        return Enclosing::Unknown;
    }
    body.map_or(Enclosing::None, Enclosing::Body)
}

/// Whether an anonymous `fn` written in `source_id`, strictly inside
/// `within` when it is given, holds `span`: one the checker recorded would
/// itself be the innermost body.
fn anonymous_fn(
    capture: &WorkspaceCapture,
    source_id: &str,
    within: Option<ByteSpan>,
    span: ByteSpan,
) -> bool {
    let Ok(document) = position_document(capture, source_id) else {
        return false;
    };
    let Some(text) = document.text() else {
        return false;
    };
    let parsed = parse_source(Some(source_id), text.as_bytes());
    let Some(root) = parsed.root() else {
        return false;
    };
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        let inside = within.is_none_or(|within| {
            within.contains_span(node.span()) && within != node.span()
        });
        if inside
            && Callable::new(node, text).is_some_and(|callable| {
                callable.is_anonymous() && callable.kind() == CallableKind::Fn
            })
        {
            return true;
        }
        pending.extend(
            node.children()
                .iter()
                .filter(|child| child.span().contains_span(span)),
        );
    }
    false
}

/// The kind atom of the identity of a body of `kind`.
const fn identity_kind(kind: BodyKind) -> &'static str {
    match kind {
        BodyKind::Function => "@fn",
        BodyKind::Test => "@test",
        BodyKind::Proc | BodyKind::Operation | BodyKind::AnonymousFunction => "@proc",
    }
}

/// The `enclosing` field.
fn enclosing_json(enclosing: &Enclosing<'_>) -> Json {
    match enclosing {
        Enclosing::None => exact(Json::Null),
        Enclosing::Unknown => unavailable(),
        Enclosing::Body(body) => {
            let identity = body.identity.as_deref().map_or(Json::Null, |identity| {
                object(vec![
                    ("kind", Json::string(identity_kind(body.kind))),
                    ("canonical", Json::string(identity)),
                ])
            });
            exact(object(vec![
                ("identity", exact(identity)),
                ("kind", exact(Json::string(body.kind.as_str()))),
                ("ceiling", row_field(&body.ceiling)),
                ("performed", row_field(&body.performed)),
            ]))
        }
    }
}

// ---------------------------------------------------------------------------
// The application.

/// The `application` field: the effects of the application at the node,
/// read from its application fact and the `await` nodes of the innermost
/// body; unavailable throughout a rejected body, which shows no row.
fn application_json(
    facts: &Facts,
    located: &Located,
    enclosing: &Enclosing<'_>,
) -> Json {
    let awaits = match enclosing {
        Enclosing::Body(body) => match body.awaits.value.as_deref() {
            Some(awaits) => awaits,
            None => return unavailable(),
        },
        Enclosing::Unknown => return unavailable(),
        Enclosing::None => &[],
    };
    // A node the checker recorded nothing for is no application: `null`,
    // as the spec's `null` or record.
    let Some((key, fact)) = fact_node(facts, &located.source_id, located.span) else {
        return exact(Json::Null);
    };
    let status = fact.application.status;
    let Some(application) = fact.application.value.as_deref() else {
        // The checker records the application of every application it
        // checked, so a node whose type or reference it knows and that has
        // none is no application.
        let checked = fact.observed.status == FactStatus::Exact
            || fact.identity.status == FactStatus::Exact;
        return if checked {
            exact(Json::Null)
        } else {
            unavailable()
        };
    };
    application_value(application, key, awaits)
        .map_or_else(unavailable, |value| field(status, Some(value)))
}

/// `{immediate, latent, awaitSite}` of `application`, written at `key`, in
/// a body whose `await` nodes are `awaits`.
fn application_value(
    application: &ApplicationFact,
    key: &NodeKey,
    awaits: &[vibra_types::AwaitFact],
) -> Option<Json> {
    let latent = match application.result_type.as_ref()? {
        Type::Intent(plan) => plan.effects.clone(),
        _ => Row::empty(),
    };
    let immediate = Row::new(
        awaits
            .iter()
            .filter(|awaited| key.span.contains_span(awaited.span))
            .flat_map(|awaited| awaited.row.roots().iter().cloned()),
    )
    .ok()?;
    let site = awaits
        .iter()
        .find(|awaited| awaited.operand == key.span)
        .map_or(Json::Null, |awaited| {
            span_record(&key.source_id, awaited.span)
        });
    Some(object(vec![
        ("immediate", row_json(&immediate)),
        ("latent", row_json(&latent)),
        ("awaitSite", site),
    ]))
}

// ---------------------------------------------------------------------------
// The target.

/// The entry facts of the binary target whose entry is `body`.
fn entry_of<'i>(
    inputs: &'i CheckedInputs,
    body: &BodyEffects,
) -> Option<&'i EntryFacts> {
    if body.kind != BodyKind::Proc || body.identity.is_none() {
        return None;
    }
    inputs.check.entries().iter().find(|entry| {
        let signature = entry.signature();
        signature.source_id() == body.source_id.as_ref()
            && body.span.contains_span(signature.declaration())
    })
}

/// The interface of the entry leaf `leaf` of `entry`.
fn leaf_interface(entry: &EntryFacts, leaf: &str) -> Option<EntityRef> {
    entry
        .leaves()
        .into_iter()
        .find(|candidate| candidate.name() == leaf)
        .map(|candidate| candidate.leaf().interface().clone())
}

/// The binding record of the recipe leaf `leaf` of `entry`: `{leaf,
/// operationInterface, provider, policy, limits}`.
fn binding_json(entry: &EntryFacts, leaf: &Leaf) -> Json {
    object(vec![
        ("leaf", Json::string(leaf.name.as_str())),
        (
            "operationInterface",
            leaf_interface(entry, leaf.name.as_str())
                .map_or(Json::Null, |interface| entity_json(&interface)),
        ),
        ("provider", Json::string(leaf.provider.atom())),
        (
            "policy",
            Json::string(&leaf.policy.as_ref().map(policy::hash).unwrap_or_default()),
        ),
        ("limits", limits_json(&leaf.limits)),
    ])
}

/// The `target` field: `null` unless the enclosing body is a target's entry.
fn target_json(inputs: &CheckedInputs, enclosing: &Enclosing<'_>) -> Json {
    let body = match enclosing {
        Enclosing::Unknown => return unavailable(),
        Enclosing::None => return exact(Json::Null),
        Enclosing::Body(body) => body,
    };
    let Some(entry) = entry_of(inputs, body) else {
        return exact(Json::Null);
    };
    let mut leaves = entry.plan().leaves.iter().collect::<Vec<_>>();
    leaves.sort_by(|left, right| left.name.cmp(&right.name));
    let bindings = leaves
        .iter()
        .map(|leaf| binding_json(entry, leaf))
        .collect();
    let operations = leaves
        .iter()
        .map(|leaf| {
            let row = leaf.interface.operation().row();
            object(vec![
                ("leaf", Json::string(leaf.name.as_str())),
                ("operation", Json::string(row.symbol)),
                ("delivery", Json::string(row.delivery.atom())),
            ])
        })
        .collect();
    let startup = leaves
        .iter()
        .filter_map(|leaf| {
            let source = leaf.resource.source()?;
            Some(object(vec![
                ("leaf", Json::string(leaf.name.as_str())),
                (
                    "operationInterface",
                    entity_json(&leaf_interface(entry, source.as_str())?),
                ),
            ]))
        })
        .collect();
    let identity = body.identity.as_deref().unwrap_or_default();
    exact(object(vec![
        (
            "entry",
            object(vec![
                ("kind", Json::string("@proc")),
                ("canonical", Json::string(identity)),
            ]),
        ),
        ("bindings", Json::Array(bindings)),
        ("possibleOperations", Json::Array(operations)),
        ("startupOperations", Json::Array(startup)),
        ("policies", policies_json(&leaves)),
    ]))
}

/// The `policies` of `target`: each policy hash a binding names, to its
/// normalized `@scopePolicy.v1` document, as the `run` payload's
/// `policies` writes it (`docs/spec/06-runtime.md`, the trace's
/// `policies`): the policy's canonical bytes, keyed by [`policy::hash`].
fn policies_json(leaves: &[&Leaf]) -> Json {
    let documents = leaves
        .iter()
        .filter_map(|leaf| leaf.policy.as_ref())
        .map(|policy| (policy::hash(policy), Json::String(policy.canonical_bytes())))
        .collect::<BTreeMap<_, _>>();
    Json::Object(documents.into_iter().collect())
}

// ---------------------------------------------------------------------------
// The authority.

/// Whether the interface `interface` is an operation interface: a
/// declaration resolution knows with at least one `proc` member.
fn operation_interface(resolution: &Resolution, interface: &EntityRef) -> bool {
    let all = || {
        resolution
            .declarations()
            .iter()
            .chain(resolution.library_declarations())
    };
    let Some(declared) = all().find(|declaration| {
        declaration.identity().as_str() == interface.seed()
            && declaration.anchor().kind() == DeclarationKind::Interface
    }) else {
        return false;
    };
    let anchor = declared.anchor();
    all().any(|member| {
        member.anchor().module() == anchor.module()
            && member.anchor().owner() == anchor.name()
            && member.anchor().kind() == DeclarationKind::Proc
    })
}

/// The grant leaves of a value of type `ty`, each the field path after the
/// local's name and its interface, in canonical field order: one for an
/// operation interface value type or an `Option` of one, one for the
/// receiver slot `Self` where it denotes the operation interface
/// `receiver`, one for each leaf of each field of a structural record of
/// grant shapes; empty for any other type. The walk keeps its own stack.
fn grant_leaves(
    resolution: &Resolution,
    ty: &Type,
    receiver: Option<&EntityRef>,
) -> Vec<(String, EntityRef)> {
    let grant = |ty: &Type| match ty {
        Type::Interface(id, ..) if operation_interface(resolution, id.entity()) => {
            Some(id.entity().clone())
        }
        Type::SelfType => receiver.cloned(),
        _ => None,
    };
    let mut leaves = Vec::new();
    let mut pending = vec![(String::new(), ty)];
    while let Some((path, ty)) = pending.pop() {
        match ty {
            Type::Interface(..) | Type::SelfType => {
                if let Some(interface) = grant(ty) {
                    leaves.push((path, interface));
                }
            }
            Type::Declared(id, arguments) if id.path() == "std.option.Option" => {
                if let [inner] = arguments.as_slice()
                    && let Some(interface) = grant(inner)
                {
                    leaves.push((path, interface));
                }
            }
            Type::Record(fields) => pending.extend(
                fields
                    .entries()
                    .iter()
                    .rev()
                    .map(|(name, field)| (format!("{path}.{name}"), field)),
            ),
            _ => {}
        }
    }
    leaves
}

/// The `authority` field at a position: one entry per grant leaf of each
/// grant-typed local name binding scopes there, in the order of their
/// binders. It is computed from the visible locals, so it is never more
/// certain than they are (RQ-04 of the step 27 review): unavailable at an
/// entity or a slot and outside every statement, where the visible locals
/// are, or when a local's type is not known; an exact empty list only where
/// the visible locals are one.
fn authority_json(
    inputs: &CheckedInputs,
    facts: &Facts,
    resolution: &Resolution,
    located: &Located,
    enclosing: &Enclosing<'_>,
) -> Json {
    // Outside every statement and guard the visible locals are unknown, and
    // so is every grant they would bind.
    let Some(visible) = resolution
        .visible_locals()
        .into_iter()
        .filter(|visible| {
            visible.source_id() == located.source_id
                && visible.span().contains_span(located.span)
        })
        .min_by_key(|visible| visible.span().len())
    else {
        return unavailable();
    };
    let (entry, receiver) = match enclosing {
        Enclosing::Body(body) => (entry_of(inputs, body), body.receiver.as_ref()),
        Enclosing::None | Enclosing::Unknown => (None, None),
    };
    let mut binders = visible
        .names()
        .iter()
        .zip(visible.binders())
        .collect::<Vec<_>>();
    binders.sort_by_key(|(_, binder)| (binder.start(), binder.end()));
    let mut entries = Vec::new();
    for (name, binder) in binders {
        let key = NodeKey::new(&located.source_id.as_str().into(), *binder);
        let Some(ty) = facts
            .node(&key)
            .filter(|fact| fact.observed.status == FactStatus::Exact)
            .and_then(|fact| fact.observed.value.as_ref())
        else {
            return unavailable();
        };
        let parameter = entry.filter(|entry| {
            entry.signature().source_id() == located.source_id
                && entry.signature().parameter_span(name) == Some(*binder)
        });
        for (path, interface) in grant_leaves(resolution, ty, receiver) {
            let leaf = format!("@{name}{path}");
            let recipe = parameter.and_then(|entry| {
                entry
                    .plan()
                    .leaves
                    .iter()
                    .find(|recipe| recipe.name.as_str() == leaf)
            });
            entries.push(match recipe {
                Some(recipe) => object(vec![
                    ("name", Json::string(name)),
                    ("operationInterface", entity_json(&interface)),
                    ("leaf", Json::string(&leaf)),
                    (
                        "policy",
                        Json::string(
                            &recipe
                                .policy
                                .as_ref()
                                .map(policy::hash)
                                .unwrap_or_default(),
                        ),
                    ),
                    ("limits", limits_json(&recipe.limits)),
                    ("status", Json::string("exact")),
                ]),
                None => object(vec![
                    ("name", Json::string(name)),
                    ("operationInterface", entity_json(&interface)),
                    ("leaf", Json::Null),
                    ("policy", Json::Null),
                    ("limits", Json::Null),
                    ("status", Json::string("unavailable")),
                ]),
            });
        }
    }
    exact(Json::Array(entries))
}

// ---------------------------------------------------------------------------
// The awaited operation.

/// The `awaited` field: at the application an `await` directly takes, when
/// it applies a member bound with `external @host`, `{operation, delivery,
/// binding}`; `null` at any other node. The operation and its delivery
/// class come from the member's registry row; `binding` is a fact of its
/// own.
fn awaited_json(
    capture: &WorkspaceCapture,
    inputs: &CheckedInputs,
    facts: &Facts,
    resolution: &Resolution,
    located: &Located,
    enclosing: &Enclosing<'_>,
) -> Json {
    let body = match enclosing {
        Enclosing::None => return exact(Json::Null),
        Enclosing::Unknown => return unavailable(),
        Enclosing::Body(body) => body,
    };
    let Some(awaits) = body.awaits.value.as_deref() else {
        return unavailable();
    };
    let Some((key, _)) = fact_node(facts, &located.source_id, located.span) else {
        return exact(Json::Null);
    };
    let Some(operation) = awaits
        .iter()
        .find(|awaited| awaited.operand == key.span)
        .and_then(|awaited| awaited.operation)
    else {
        return exact(Json::Null);
    };
    let binding = entry_of(inputs, body)
        .and_then(|entry| {
            let leaf = receiver_leaf(capture, resolution, entry, located, operation)?;
            let recipe = entry
                .plan()
                .leaves
                .iter()
                .find(|recipe| recipe.name.as_str() == leaf)?;
            Some(exact(binding_json(entry, recipe)))
        })
        .unwrap_or_else(unavailable);
    exact(object(vec![
        ("operation", Json::string(operation.symbol)),
        ("delivery", Json::string(operation.delivery.atom())),
        ("binding", binding),
    ]))
}

/// The recipe leaf the receiver of `operation` names: `@` and the written
/// path, when the receiver is a parameter of the target's entry `entry` or
/// a field path into one, written as a name and field reads. `None` for
/// any other receiver, among them a local that shadows the parameter: the
/// leaf is never guessed from a type.
fn receiver_leaf(
    capture: &WorkspaceCapture,
    resolution: &Resolution,
    entry: &EntryFacts,
    located: &Located,
    operation: HostOperation,
) -> Option<String> {
    let receiver = operation.receiver?;
    let document = position_document(capture, &located.source_id).ok()?;
    let written = document.text()?.get(receiver.start()..receiver.end())?;
    let segments = written.split('.').collect::<Vec<_>>();
    let well_formed = segments.iter().all(|segment| {
        let mut characters = segment.chars();
        characters
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
            && characters.all(|rest| rest.is_ascii_alphanumeric() || rest == '_')
    });
    let name = *segments.first()?;
    if !well_formed {
        return None;
    }
    let visible = resolution
        .visible_locals()
        .into_iter()
        .filter(|visible| {
            visible.source_id() == located.source_id
                && visible.span().contains_span(receiver)
        })
        .min_by_key(|visible| visible.span().len())?;
    let binder = visible
        .names()
        .iter()
        .zip(visible.binders())
        .filter(|(visible, _)| visible.as_str() == name)
        .map(|(_, binder)| *binder)
        .max_by_key(|binder| (binder.start(), binder.end()))?;
    let signature = entry.signature();
    (signature.source_id() == located.source_id
        && signature.parameter_span(name) == Some(binder))
    .then(|| format!("@{written}"))
}

// ---------------------------------------------------------------------------
// The member and the expansion.

/// The `effects` member: `{enclosing, application, target, authority,
/// awaited}` at a
/// position, an entity, or a slot.
#[must_use]
pub fn effects(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = options;
    let Some(inputs) = resolved.checked.as_ref().map(super::Checked::inputs) else {
        return Member::unavailable();
    };
    let Some(located) = locate(capture, resolved) else {
        return Member::unavailable();
    };
    let found = facts(inputs, &located)
        .filter(|_| !super::semantic::holds_no_fact(capture, resolved));
    let Some((facts, resolution)) = found else {
        return member(object(vec![
            ("enclosing", unavailable()),
            ("application", unavailable()),
            ("target", unavailable()),
            ("authority", unavailable()),
            ("awaited", unavailable()),
        ]));
    };
    let enclosing = enclosing(capture, facts, &located);
    member(object(vec![
        ("enclosing", enclosing_json(&enclosing)),
        ("application", application_json(facts, &located, &enclosing)),
        ("target", target_json(inputs, &enclosing)),
        (
            "authority",
            authority_json(inputs, facts, resolution, &located, &enclosing),
        ),
        (
            "awaited",
            awaited_json(capture, inputs, facts, resolution, &located, &enclosing),
        ),
    ]))
}

/// The `effectWitnesses` expansion: the enclosing body's witness of each
/// root it performs, `{root, hops}` in identity order; empty outside every
/// body, and unavailable for a rejected body.
#[must_use]
pub fn witnesses(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Member {
    let _ = options;
    let Some(inputs) = resolved.checked.as_ref().map(super::Checked::inputs) else {
        return Member::unavailable();
    };
    let Some(located) = locate(capture, resolved) else {
        return Member::unavailable();
    };
    let Some((facts, _)) = facts(inputs, &located) else {
        return Member::unavailable();
    };
    let body = match enclosing(capture, facts, &located) {
        Enclosing::None => return member(Json::Array(Vec::new())),
        Enclosing::Unknown => return Member::unavailable(),
        Enclosing::Body(body) => body,
    };
    let Some(witnesses) = body.witnesses.value.as_ref() else {
        return Member::unavailable();
    };
    member(Json::Array(
        witnesses
            .iter()
            .map(|witness| {
                object(vec![
                    ("root", entity_json(&witness.root)),
                    (
                        "hops",
                        Json::Array(
                            witness
                                .hops
                                .iter()
                                .map(|hop| {
                                    object(vec![
                                        ("span", span_record(&hop.source_id, hop.span)),
                                        (
                                            "callee",
                                            object(vec![
                                                (
                                                    "kind",
                                                    Json::string(hop.callee.as_str()),
                                                ),
                                                (
                                                    "identity",
                                                    Json::optional(
                                                        hop.identity.as_deref(),
                                                    ),
                                                ),
                                            ]),
                                        ),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                ])
            })
            .collect(),
    ))
}
