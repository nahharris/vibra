//! The `approve` payload.
//!
//! its presentation and its write (`docs/spec/05-tooling.md`, "Command
//! payloads"). This version publishes none of its fields: step 18 fills them.

use serde::Serialize;

/// The `approve` payload: the closed empty object until its fields are
/// published.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ApprovePayload {}
