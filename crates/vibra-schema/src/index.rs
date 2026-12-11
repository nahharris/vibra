//! The index, `@index.v2`, and its JSON form `urn:vibra:schema:v2:index`
//! (`docs/spec/05-tooling.md`, "Index records").
//!
//! `query @workspace --include index` states the index under
//! `metadata.index` in its JSON form: the fields of the VIBON document in
//! the same order, atoms keeping their `@`, and every absent optional field
//! `null`. Its declaration, reference, and application records are the
//! records of the expansions (`urn:vibra:schema:v2:query:expansions`), so an
//! expansion and the index never disagree. In the exhausted envelope of the
//! output bound the member is `null`.

/// The format atom of the index document.
pub const INDEX_FORMAT: &str = "@index.v2";

/// The identifier of the index schema.
pub const INDEX_SCHEMA_ID: &str = "urn:vibra:schema:v2:index";

/// The published JSON Schema of the index's JSON form.
pub const INDEX_SCHEMA: &str = include_str!("../schemas/v2/index.json");
