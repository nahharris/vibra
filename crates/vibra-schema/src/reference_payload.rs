//! The `reference` payload.
//!
//! `kind`, `format`, and `text` (`docs/spec/05-tooling.md`, "Command
//! payloads"). This version publishes none of its fields.

use serde::Serialize;

/// The `reference` payload: the closed empty object until its fields are
/// published.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ReferencePayload {}
