//! The `eval` payload.
//!
//! `subject`, `value`, and `observationError` (`docs/spec/05-tooling.md`,
//! "Command payloads"). This version publishes none of its fields: step 15
//! fills them.

use serde::Serialize;

/// The `eval` payload: the closed empty object until its fields are
/// published.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct EvalPayload {}
