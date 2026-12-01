//! Validation of a document against its embedded schema.
//!
//! A producer MUST validate every document it emits, "including rules that
//! relate fields" (`docs/spec/05-tooling.md`, "Versioned envelope and
//! results"). The schemas state the relations a schema can state; the ones
//! it cannot are checked here:
//!
//! - a span's start is not after its end;
//! - a `test` payload's `selected` is its number of items, `passed` the
//!   number of `@test.passed` items, and `failed` their difference
//!   ("Tests and selection");
//! - every code attributed to a test item is the code of a diagnostic of the
//!   envelope, where it appears once;
//! - every non-empty policy hash of a grant projection in a `run` payload is
//!   a key of its `policies` ("Command payloads").

use std::fmt;
use std::sync::OnceLock;

use jsonschema::{Resource, Validator};
use serde_json::Value;

use crate::{
    COMMAND_RESULT_SCHEMA, COMMAND_RESULT_SCHEMA_ID, DIAGNOSTIC_SCHEMA,
    REFERENCED_SCHEMAS,
};

/// A document that does not validate against its schema.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemaViolation {
    document: &'static str,
    messages: Vec<String>,
}

impl SchemaViolation {
    /// A violation of the schema of `document`, with its reasons.
    #[must_use]
    pub fn new(document: &'static str, messages: Vec<String>) -> Self {
        Self { document, messages }
    }

    /// The kind of document that failed.
    #[must_use]
    pub const fn document(&self) -> &'static str {
        self.document
    }

    /// Every reason the document failed.
    #[must_use]
    pub fn messages(&self) -> &[String] {
        &self.messages
    }
}

impl fmt::Display for SchemaViolation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the {} document violates its schema: {}",
            self.document,
            self.messages.join("; ")
        )
    }
}

impl std::error::Error for SchemaViolation {}

fn schema_value(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|error| error.to_string())
}

fn diagnostic_validator() -> Result<Validator, String> {
    let schema = schema_value(DIAGNOSTIC_SCHEMA)?;
    jsonschema::validator_for(&schema).map_err(|error| error.to_string())
}

/// The validator of the schema `id`, with every published schema it may
/// reference, the command result schema among them, registered by its
/// identifier.
fn validator_of(id: &str) -> Result<Validator, String> {
    let mut every = vec![(COMMAND_RESULT_SCHEMA_ID, COMMAND_RESULT_SCHEMA)];
    every.extend_from_slice(REFERENCED_SCHEMAS);
    let mut options = jsonschema::options();
    let mut root = None;
    for (name, text) in every {
        let value = schema_value(text)?;
        if name == id {
            root = Some(value);
        } else {
            options = options.with_resource(name, Resource::from_contents(value));
        }
    }
    let root = root.ok_or_else(|| format!("no published schema is `{id}`"))?;
    options.build(&root).map_err(|error| error.to_string())
}

fn command_result_validator() -> Result<Validator, String> {
    validator_of(COMMAND_RESULT_SCHEMA_ID)
}

/// Every span in `value` whose start is after its end.
fn misordered_spans(value: &Value, path: &str, found: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if let (Some(start), Some(end)) = (
                map.get("start").and_then(Value::as_u64),
                map.get("end").and_then(Value::as_u64),
            ) && map.contains_key("startPosition")
                && start > end
            {
                found.push(format!(
                    "{path}: the span starts at {start}, after its end {end}"
                ));
            }
            for (key, child) in map {
                misordered_spans(child, &format!("{path}/{key}"), found);
            }
        }
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                misordered_spans(child, &format!("{path}/{index}"), found);
            }
        }
        _ => {}
    }
}

/// The count and attribution relations of a `test` payload. `failed` is
/// always `selected` minus `passed`. The counts are the counts of the items
/// in a complete payload: one whose `tests` is not empty, or whose envelope
/// states a complete observation. The exhausted payload empties `tests` and
/// keeps the counts (`docs/spec/05-tooling.md`, "Versioned envelope and
/// results").
fn test_relations(envelope: &Value, found: &mut Vec<String>) {
    if envelope.get("command").and_then(Value::as_str) != Some("test") {
        return;
    }
    let payload = envelope.get("payload");
    let Some(tests) = payload
        .and_then(|payload| payload.get("tests"))
        .and_then(Value::as_array)
    else {
        return;
    };
    let count = |field: &str| {
        payload
            .and_then(|payload| payload.get(field))
            .and_then(Value::as_u64)
    };
    let selected = u64::try_from(tests.len()).ok();
    let passed = u64::try_from(
        tests
            .iter()
            .filter(|item| {
                item.get("result").and_then(Value::as_str) == Some("@test.passed")
            })
            .count(),
    )
    .ok();
    let failed = selected.zip(passed).map(|(all, good)| all - good);
    let difference = count("selected")
        .zip(count("passed"))
        .and_then(|(all, good)| all.checked_sub(good));
    if count("failed") != difference {
        found.push(format!(
            "/payload/failed: {:?} is not selected minus passed, {difference:?}",
            count("failed")
        ));
    }
    let complete = envelope
        .get("limits")
        .and_then(|limits| limits.get("complete"))
        .and_then(Value::as_bool)
        == Some(true);
    if !tests.is_empty() || complete {
        for (field, expected) in [
            ("selected", selected),
            ("passed", passed),
            ("failed", failed),
        ] {
            if count(field) != expected {
                found.push(format!(
                    "/payload/{field}: {:?} is not the count of the items, {expected:?}",
                    count(field)
                ));
            }
        }
    }
    let codes = envelope
        .get("diagnostics")
        .and_then(Value::as_array)
        .map(|diagnostics| {
            diagnostics
                .iter()
                .filter_map(|diagnostic| diagnostic.get("code").and_then(Value::as_str))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    for (index, item) in tests.iter().enumerate() {
        let attributed = item
            .get("diagnostics")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        for code in attributed.iter().filter_map(Value::as_str) {
            if !codes.contains(&code) {
                found.push(format!(
                    "/payload/tests/{index}/diagnostics: `{code}` is not a diagnostic of the envelope"
                ));
            }
        }
    }
}

/// Every grant projection of a `run` payload names a policy of `policies`:
/// the projections of the entry's events, of the startup events, and of the
/// bindings. The empty hash is a provider without a policy.
fn run_relations(envelope: &Value, found: &mut Vec<String>) {
    if envelope.get("command").and_then(Value::as_str) != Some("run") {
        return;
    }
    let Some(payload) = envelope.get("payload") else {
        return;
    };
    let Some(policies) = payload.get("policies").and_then(Value::as_object) else {
        return;
    };
    let list = |value: Option<&Value>| {
        value
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default()
            .to_vec()
    };
    let startup = payload.get("startup");
    let mut projections = Vec::new();
    for (path, events) in [
        ("/payload/auditTrace", list(payload.get("auditTrace"))),
        (
            "/payload/startup/auditTrace",
            list(startup.and_then(|startup| startup.get("auditTrace"))),
        ),
    ] {
        for (index, event) in events.iter().enumerate() {
            if let Some(grant) = event.get("grant") {
                projections.push((format!("{path}/{index}/grant"), grant.clone()));
            }
        }
    }
    let bindings = list(startup.and_then(|startup| startup.get("bindings")));
    for (index, binding) in bindings.iter().enumerate() {
        if let Some(grant) = binding.get("grantProjection") {
            projections.push((
                format!("/payload/startup/bindings/{index}/grantProjection"),
                grant.clone(),
            ));
        }
    }
    for (path, grant) in projections {
        if let Some(hash) = grant.get("policy").and_then(Value::as_str)
            && !hash.is_empty()
            && !policies.contains_key(hash)
        {
            found.push(format!(
                "{path}/policy: `{hash}` is not a key of /payload/policies"
            ));
        }
    }
}

fn check(
    document: &'static str,
    validator: &Result<Validator, String>,
    value: &Value,
) -> Result<(), SchemaViolation> {
    let validator = validator
        .as_ref()
        .map_err(|message| SchemaViolation::new(document, vec![message.clone()]))?;
    let mut messages = validator
        .iter_errors(value)
        .map(|error| format!("{}: {error}", error.instance_path))
        .collect::<Vec<_>>();
    misordered_spans(value, "", &mut messages);
    test_relations(value, &mut messages);
    run_relations(value, &mut messages);
    if messages.is_empty() {
        Ok(())
    } else {
        Err(SchemaViolation::new(document, messages))
    }
}

/// Validates `value` against `urn:vibra:schema:v2:commandResult`, and the
/// diagnostics it carries against `urn:vibra:schema:v2:diagnostic`.
///
/// # Errors
///
/// Fails with every reason the document does not validate.
pub fn validate_command_result(value: &Value) -> Result<(), SchemaViolation> {
    static VALIDATOR: OnceLock<Result<Validator, String>> = OnceLock::new();
    check(
        "command-result",
        VALIDATOR.get_or_init(command_result_validator),
        value,
    )
}

/// Validates `value` against the published schema `id` alone: a payload or
/// a query member schema, which the command result schema references.
///
/// # Errors
///
/// Fails with every reason the document does not validate, or when no
/// published schema is `id`.
pub fn validate_against(id: &str, value: &Value) -> Result<(), SchemaViolation> {
    let validator = validator_of(id);
    check("schema", &validator, value)
}

/// Validates `value` against `urn:vibra:schema:v2:diagnostic`.
///
/// # Errors
///
/// Fails with every reason the document does not validate.
pub fn validate_diagnostic(value: &Value) -> Result<(), SchemaViolation> {
    static VALIDATOR: OnceLock<Result<Validator, String>> = OnceLock::new();
    check(
        "diagnostic",
        VALIDATOR.get_or_init(diagnostic_validator),
        value,
    )
}
