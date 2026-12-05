//! The `eval` payload.
//!
//! `urn:vibra:schema:v2:eval`: `subject`, `value`, and `observationError`
//! (`docs/spec/05-tooling.md`, "Command payloads";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q25). A completed evaluation
//! names its subject and holds exactly one of the canonical `@value.v2`
//! text of its result and the observation error of a result that cannot be
//! shown. The subject is the identity record `query` reports, and the
//! observation error the record a test item's failure holds.

use serde::Serialize;

use crate::query_payload::QueryIdentity;
use crate::test_payload::ObservationError;

/// The `eval` payload.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvalPayload {
    /// The identity of the function evaluated, or `null`.
    pub subject: Option<QueryIdentity>,
    /// The canonical `@value.v2` text of the result, or `null`.
    pub value: Option<String>,
    /// Why the result cannot be shown, or `null`.
    pub observation_error: Option<ObservationError>,
}

impl EvalPayload {
    /// The exhausted form (Q28): every field `null`, since each is a string
    /// or a record of strings.
    #[must_use]
    pub fn exhausted(&self) -> Self {
        Self::default()
    }
}
