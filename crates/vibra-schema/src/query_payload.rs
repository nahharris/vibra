//! The `query` payload.
//!
//! `urn:vibra:schema:v2:query`: `subject`, `resolvedKind`, `identity`,
//! `metadata` with the compact `{nodeId, identity, resolvedKind}` and one
//! optional member per include, and `expansions` with one per expansion
//! (`docs/spec/05-tooling.md`, "Command payloads";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q33). Each member's shape is
//! the schema under `schemas/v2/query/` of the step that produces it, so
//! `metadata` and `expansions` are objects of JSON values here.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// What a query subject resolved to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResolvedKind {
    /// The smallest node at a position.
    Position,
    /// A declaration named by its entity path.
    Entity,
    /// A section, a data value, or another slot of the subject grammar.
    Slot,
    /// A registered diagnostic code.
    DiagnosticCode,
    /// `@workspace`.
    Workspace,
}

/// An identity: `{kind, canonical}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryIdentity {
    /// The kind atom, `@` included.
    pub kind: String,
    /// The canonical identity.
    pub canonical: String,
}

/// The `query` payload.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryPayload {
    /// The subject as written.
    pub subject: String,
    /// What the subject resolved to.
    #[serde(rename = "resolvedKind")]
    pub resolved_kind: Option<ResolvedKind>,
    /// The identity of the entity, or of the declaration a position or a
    /// slot lies in; the code's for a code subject.
    pub identity: Option<QueryIdentity>,
    /// The compact metadata and one member per include.
    pub metadata: Map<String, Value>,
    /// One member per expansion.
    pub expansions: Map<String, Value>,
}

impl QueryPayload {
    /// The exhausted form (Q28): the payload that names nothing, with each
    /// expansion asked for kept as the empty list, and the index, when asked
    /// for, kept as `null`. At most one name per expansion, so nothing in it
    /// grows with the input.
    #[must_use]
    pub fn exhausted(&self) -> Self {
        let mut metadata = Self::default().metadata;
        if self.metadata.contains_key("index") {
            metadata.insert("index".to_owned(), Value::Null);
        }
        Self {
            metadata,
            expansions: self
                .expansions
                .keys()
                .map(|name| (name.clone(), Value::Array(Vec::new())))
                .collect(),
            ..Self::default()
        }
    }
}

impl Default for QueryPayload {
    /// The payload that names nothing: the exhausted form, whose compact
    /// metadata is all `null`.
    fn default() -> Self {
        let metadata = ["nodeId", "identity", "resolvedKind"]
            .into_iter()
            .map(|name| (name.to_owned(), Value::Null))
            .collect();
        Self {
            subject: String::new(),
            resolved_kind: None,
            identity: None,
            metadata,
            expansions: Map::new(),
        }
    }
}
