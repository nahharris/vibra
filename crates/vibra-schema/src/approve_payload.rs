//! The `approve` payload and its records.
//!
//! `docs/spec/05-tooling.md`, "Command payloads": the `approve` payload is
//! `target`, `entry`, `claim`, `bindings` (`PresentedBinding[]`),
//! `designLimits`, `codeUnderRepair`, `previous`, `approval`, `written`,
//! `durable`, and `path`. A presented binding is data about a recipe, as a
//! grant projection is data about a grant: it grants nothing.

use serde::Serialize;

use crate::query_payload::QueryIdentity;

/// An entity reference record: `{path, seed}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EntityReference {
    /// The canonical atom path, `@` included.
    pub path: String,
    /// The declaration identity.
    pub seed: String,
}

/// The limits of a recipe, `{invocations, inputBytes, outputBytes}`, each
/// `null` when unset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeLimits {
    /// The most invocations.
    pub invocations: Option<u64>,
    /// The most input bytes.
    pub input_bytes: Option<u64>,
    /// The most output bytes.
    pub output_bytes: Option<u64>,
}

/// `PresentedBinding`: one leaf of the target, as its recipe would grant it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentedBindingDocument {
    /// The leaf's atom.
    pub leaf: String,
    /// The operation interface the leaf's grant permits.
    pub operation_interface: EntityReference,
    /// The recipe's provider atom.
    pub provider: String,
    /// The canonical VIBON text of the recipe's resource record.
    pub resource: String,
    /// The leaf whose grant performs the startup read that chooses the
    /// resource, `null` for a resource not read from the process.
    pub source: Option<String>,
    /// The hash of the normalized policy, or the empty string for none.
    pub policy: String,
    /// The policy in plain terms: the canonical text of the normalized
    /// `@scopePolicy.v1` document, `null` for none.
    pub terms: Option<String>,
    /// The recipe's limits, `null` when none is set.
    pub limits: Option<RecipeLimits>,
    /// The leaves this one is acquired after, as written.
    pub after: Vec<String>,
}

/// One limit of the design, `{atom, sentence}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DesignLimitDocument {
    /// The limit's atom.
    pub atom: String,
    /// The sentence that states it.
    pub sentence: String,
}

/// The state of the approval the snapshot holds for the target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum PreviousState {
    /// No voiding cause is known.
    #[serde(rename = "@current")]
    Current,
    /// At least one voiding cause is known.
    #[serde(rename = "@stale")]
    Stale,
}

/// `previous`: the approval the snapshot holds for the target, its own state
/// and its own identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PreviousApproval {
    /// The found document's state.
    pub state: PreviousState,
    /// A digest: the found document's identity.
    pub identity: String,
}

/// The state of the document `approve` computes, in the workspace the
/// command leaves. It is computed from the snapshot, so it is never stale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum CandidateState {
    /// The document is not the one installed.
    #[serde(rename = "@none")]
    None,
    /// The document is the one installed.
    #[serde(rename = "@current")]
    Current,
}

/// `approval`: the document the command computes, its state and its
/// identity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CandidateApproval {
    /// The computed document's state.
    pub state: CandidateState,
    /// A digest: the computed document's identity.
    pub identity: String,
}

/// The `approve` payload.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovePayload {
    /// The target, an atom.
    pub target: String,
    /// The entry's declaration identity.
    pub entry: QueryIdentity,
    /// The entry's claim identity.
    pub claim: String,
    /// One record per leaf, in startup order.
    pub bindings: Vec<PresentedBindingDocument>,
    /// The two limits of the design.
    pub design_limits: Vec<DesignLimitDocument>,
    /// The units whose modules an approval does not pin.
    pub code_under_repair: Vec<String>,
    /// The approval the snapshot holds for the target, `null` for none: what
    /// is there, in a preview and a write alike.
    pub previous: Option<PreviousApproval>,
    /// The document the command computes: what a write gives.
    pub approval: CandidateApproval,
    /// Whether the document's move returned.
    pub written: bool,
    /// Whether its directory's flush after the move returned.
    pub durable: bool,
    /// The confined path of the document written, `null` for none.
    pub path: Option<String>,
}

impl ApprovePayload {
    /// The exhausted form: the two lists that grow with the project empty,
    /// and every other field, each of a fixed size, kept, so what was
    /// written stays stated.
    #[must_use]
    pub fn exhausted(&self) -> Self {
        Self {
            bindings: Vec::new(),
            code_under_repair: Vec::new(),
            ..self.clone()
        }
    }
}
