//! The `query` payload.
//!
//! `urn:vibra:schema:v2:query`: `subject`, `resolvedKind`, `identity`,
//! `metadata` with one optional member per include, and `expansions` with one
//! per expansion (`docs/spec/05-tooling.md`, "Command payloads";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q33). This version publishes
//! none of its fields: step 09 fills them.

use serde::Serialize;

/// The `query` payload: the closed empty object until its fields are
/// published.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct QueryPayload {}
