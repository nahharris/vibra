//! The `lint` payload.
//!
//! `accepted`, `plan`, `applied`, and `resultingRevision`
//! (`docs/spec/05-tooling.md`, "Command payloads"). This version publishes
//! none of its fields.

use serde::Serialize;

/// The `lint` payload: the closed empty object until its fields are
/// published.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct LintPayload {}
