//! The `build` payload.
//!
//! `docs/spec/05-tooling.md`, "Command payloads", "Build results", and
//! "Build publication": the `build` payload is
//! `target`, `triple`, `executable`, `manifest`, `semanticIdentity`, and
//! `artifactIdentity`. The last four are the output fields. They state one
//! published generation, so they are known together: every one for a
//! successful build, and none for any other, which keeps a failed attempt
//! from stating an earlier generation as its own.

use serde::Serialize;

/// The `build` payload.
///
/// Its default is the exhausted form: no target, no triple, and no output
/// field.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildPayload {
    /// The binary target's atom; empty in the exhausted form.
    pub target: String,
    /// The requested or default platform triple, a supported one for a
    /// successful build; empty in the exhausted form.
    pub triple: String,
    /// The path of the executable inside its generation, relative to the
    /// project and written with `/`: `.vibra-build/`, the slot's 64
    /// hexadecimal digits, `/g` and the generation's 32, and `/program.exe`
    /// on Windows or `/program` elsewhere; `null` unless the build
    /// succeeded.
    pub executable: Option<String>,
    /// The canonical text of the generation's `@build.v3` record, with no
    /// layout and no final LF; `null` unless the build succeeded.
    pub manifest: Option<String>,
    /// `sha256:` and the SHA-256 of the build's semantic identity preimage;
    /// `null` unless the build succeeded.
    pub semantic_identity: Option<String>,
    /// `sha256:` and the SHA-256 of the executable's exact bytes; `null`
    /// unless the build succeeded.
    pub artifact_identity: Option<String>,
}

impl BuildPayload {
    /// The payload of a selected build that did not succeed: its target and
    /// its triple, and no output field.
    #[must_use]
    pub fn not_built(target: impl Into<String>, triple: impl Into<String>) -> Self {
        Self {
            target: target.into(),
            triple: triple.into(),
            ..Self::default()
        }
    }

    /// The exhausted form: no target, no triple, and no output field,
    /// whatever this payload states.
    #[must_use]
    pub fn exhausted(&self) -> Self {
        Self::default()
    }
}
