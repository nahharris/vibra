//! The payload of `project add`, `project remove`, and every `edit`.
//!
//! `plan`, an `EditPlan` of `urn:vibra:schema:v2:edit-plan`, `applied`, and
//! `resultingRevision` (`docs/spec/05-tooling.md`, "Command payloads"). This
//! version publishes none of its fields: step 11 fills them.

use serde::Serialize;

/// The payload of `project add`, `project remove`, and every `edit`: the
/// closed empty object until its fields are published.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct EditPayload {}
