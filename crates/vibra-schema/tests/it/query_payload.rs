//! The `query` payload, its compact metadata and `diagnostic` member, and
//! the envelope that carries it (`docs/spec/05-tooling.md`, "Command
//! payloads" and "Versioned envelope and results";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q28, Q33, Q37).

use serde_json::{Value, json};
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, LineIndex};
use vibra_schema::{
    DiagnosticDocument, QUERY_SCHEMA_ID, QueryPayload, ResolvedKind, validate_against,
    validate_command_result,
};

/// A named change to a payload that makes it invalid.
type Mutation = (&'static str, fn(&mut Value));

const REVISION: &str =
    "sha256:af745734f564c68b33ea1d37b019a45cd97bf13cb9f7c690a214feada2428114";

const CANONICAL: &str =
    "sha256:dc90ffe971c2646004b0cb7e02bbc1c5b94ad54875ff2e2a5859b44af3ebcde5";

fn entity() -> Value {
    json!({
        "subject": "@app.math.double",
        "resolvedKind": "entity",
        "identity": {"kind": "@fn", "canonical": CANONICAL},
        "metadata": {
            "nodeId": "src/app/math.vib#32-95",
            "identity": {"kind": "@fn", "canonical": CANONICAL},
            "resolvedKind": "entity",
            "type": {
                "expectedType": {"status": "unavailable", "value": null},
                "observedType": {"status": "unavailable", "value": null}
            }
        },
        "expansions": {}
    })
}

fn code() -> Value {
    json!({
        "subject": "@type.mismatch",
        "resolvedKind": "diagnosticCode",
        "identity": {"kind": "@diagnosticCode", "canonical": "@type.mismatch"},
        "metadata": {
            "nodeId": null,
            "identity": {"kind": "@diagnosticCode", "canonical": "@type.mismatch"},
            "resolvedKind": "diagnosticCode",
            "diagnostic": {
                "code": "@type.mismatch",
                "level": "@error",
                "domain": "type",
                "summary": "a type or expression differs from the one its position requires",
                "fixCapability": "@none"
            }
        },
        "expansions": {}
    })
}

fn envelope(
    result: &str,
    revision: Option<&str>,
    diagnostics: Value,
    payload: Value,
) -> Value {
    let status = match result {
        "@command.ok" => "passed",
        "@command.diagnostics" => "refuted",
        _ => "unknown",
    };
    json!({
        "schemaVersion": 2,
        "toolVersion": "0.0.1",
        "command": "query",
        "workspaceRevision": revision,
        "status": status,
        "result": result,
        "diagnostics": diagnostics,
        "limits": {"profile": "m1Default", "reached": [], "complete": true},
        "approvals": [],
        "payload": payload
    })
}

fn invalid_plan() -> Value {
    let diagnostic = Diagnostic::new(
        DiagnosticCode::ToolInvalidPlan,
        ByteSpan::empty_at(0),
        "a part of `@app.math.str` selects 2 candidates",
    )
    .with_related_source("src/app/math.vib", ByteSpan::new(0, 30), "candidate (0)")
    .with_related_source(
        "src/app/math.vib",
        ByteSpan::new(32, 95),
        "candidate (1)",
    );
    let math =
        "use @money.cents as str enduse\n\nfn str {} r: I32 do return 1i32 endfn\n";
    let indexes = std::collections::BTreeMap::from([(
        "src/app/math.vib".to_owned(),
        LineIndex::new(math),
    )]);
    let document = DiagnosticDocument::render_with_source_indexes(
        &diagnostic,
        &LineIndex::new(""),
        &indexes,
    )
    .expect("renders");
    json!([serde_json::to_value(document).expect("encodes")])
}
/// Each payload decodes into [`QueryPayload`], encodes back to itself, and
/// validates; a field outside the payload is refused by both.
#[test]
fn the_payload_round_trips_and_validates() {
    for value in [entity(), code()] {
        validate_against(QUERY_SCHEMA_ID, &value).expect("validates");
        let payload: QueryPayload =
            serde_json::from_value(value.clone()).expect("decodes");
        assert_eq!(serde_json::to_value(&payload).expect("encodes"), value);
    }
    let payload: QueryPayload = serde_json::from_value(entity()).expect("decodes");
    assert_eq!(payload.resolved_kind, Some(ResolvedKind::Entity));
    let mut extra = entity();
    extra["extra"] = json!(1);
    assert!(validate_against(QUERY_SCHEMA_ID, &extra).is_err());
    assert!(serde_json::from_value::<QueryPayload>(extra).is_err());
    for kind in ["position", "entity", "slot", "diagnosticCode", "workspace"] {
        let mut value = entity();
        value["resolvedKind"] = json!(kind);
        value["metadata"]["resolvedKind"] = json!(kind);
        validate_against(QUERY_SCHEMA_ID, &value).expect(kind);
    }
}

/// The compact metadata: `nodeId` is `null` or `<sourceId>#<start>-<end>`,
/// the identity is closed, every compact field is required, and no member
/// outside the option table is admitted.
#[test]
fn the_compact_metadata_is_closed() {
    let mutations: [Mutation; 8] = [
        ("a node id without a span", |value| {
            value["metadata"]["nodeId"] = json!("src/app/math.vib");
        }),
        ("a node id with a negative bound", |value| {
            value["metadata"]["nodeId"] = json!("src/app/math.vib#-1-3");
        }),
        ("no node id", |value| {
            value["metadata"]
                .as_object_mut()
                .expect("an object")
                .remove("nodeId");
        }),
        ("an identity with an extra field", |value| {
            value["identity"]["extra"] = json!(1);
        }),
        ("an unknown kind", |value| {
            value["resolvedKind"] = json!("module");
        }),
        ("an unknown include", |value| {
            value["metadata"]["types"] =
                json!({"status": "unavailable", "value": null});
        }),
        ("an unknown expansion", |value| {
            value["expansions"]["callers"] =
                json!({"status": "unavailable", "value": null});
        }),
        ("no subject", |value| {
            value.as_object_mut().expect("an object").remove("subject");
        }),
    ];
    for (name, mutate) in mutations {
        let mut value = entity();
        mutate(&mut value);
        assert!(validate_against(QUERY_SCHEMA_ID, &value).is_err(), "{name}");
    }
    let mut module = entity();
    module["metadata"]["nodeId"] = json!(null);
    validate_against(QUERY_SCHEMA_ID, &module).expect("a module directory has no node");
}

/// Q37: `diagnostic` is the registry entry of a code subject, or the entry
/// with every field `null`; the entry is closed and its level is an error or
/// a warning.
#[test]
fn the_diagnostic_member_is_an_entry_or_unavailable() {
    let mut unavailable = code();
    unavailable["metadata"]["diagnostic"] = json!({
        "code": null, "level": null, "domain": null, "summary": null,
        "fixCapability": null
    });
    validate_against(QUERY_SCHEMA_ID, &unavailable).expect("unavailable");
    let mutations: [Mutation; 5] = [
        ("a note level", |value| {
            value["metadata"]["diagnostic"]["level"] = json!("@note");
        }),
        ("an extra field", |value| {
            value["metadata"]["diagnostic"]["extra"] = json!(1);
        }),
        ("an empty domain", |value| {
            value["metadata"]["diagnostic"]["domain"] = json!("");
        }),
        ("a code without its @", |value| {
            value["metadata"]["diagnostic"]["code"] = json!("type.mismatch");
        }),
        ("an unavailable value", |value| {
            value["metadata"]["diagnostic"] =
                json!({"status": "unavailable", "value": 1});
        }),
    ];
    for (name, mutate) in mutations {
        let mut value = code();
        mutate(&mut value);
        assert!(validate_against(QUERY_SCHEMA_ID, &value).is_err(), "{name}");
    }
}

/// `{status: "unavailable", value: null}`: one field that holds no fact.
fn field() -> Value {
    json!({"status": "unavailable", "value": null})
}

/// RQ-11 (step 27 review): each member where it does not apply, in its own
/// shape, every field unavailable and every field with no status `null`.
pub(crate) fn unavailable_members() -> [(&'static str, Value); 9] {
    [
        (
            "syntax",
            json!({
                "schemaVersion": 2, "offset": null, "sourceId": null,
                "span": null, "mode": null, "syntaxKind": null,
                "category": null, "status": "unavailable",
                "permittedForms": null, "permittedLabels": null
            }),
        ),
        (
            "context",
            json!({
                "nodeId": null, "role": field(), "context": field(),
                "identity": field(), "visibleLocals": field(),
                "visibleImports": field(), "declarationCandidates": field()
            }),
        ),
        ("source", json!({"span": null, "text": null})),
        (
            "signature",
            json!({
                "declaration": field(), "application": field(),
                "pattern": field(), "obligations": field()
            }),
        ),
        (
            "type",
            json!({"expectedType": field(), "observedType": field()}),
        ),
        (
            "effects",
            json!({
                "enclosing": field(), "application": field(),
                "target": field(), "authority": field(), "awaited": field()
            }),
        ),
        (
            "visibility",
            json!({"access": null, "representation": null}),
        ),
        ("diagnostics", field()),
        (
            "diagnostic",
            json!({
                "code": null, "level": null, "domain": null, "summary": null,
                "fixCapability": null
            }),
        ),
    ]
}

/// RQ-11 (step 27 review), 05: "A member has one shape for every kind of
/// subject." Each member validates in its unavailable shape, and the one
/// collapsed `{status, value}` is refused for every member but
/// `diagnostics`, whose shape it is.
#[test]
fn a_member_has_one_shape() {
    for (name, shape) in unavailable_members() {
        let mut value = entity();
        value["metadata"][name] = shape;
        validate_against(QUERY_SCHEMA_ID, &value).expect(name);
        let mut collapsed = entity();
        collapsed["metadata"][name] = field();
        assert_eq!(
            validate_against(QUERY_SCHEMA_ID, &collapsed).is_err(),
            name != "diagnostics",
            "{name}"
        );
    }
    let mut listed = entity();
    listed["metadata"]["diagnostics"] = json!([]);
    assert!(
        validate_against(QUERY_SCHEMA_ID, &listed).is_err(),
        "a bare list"
    );
    let mut exact = entity();
    exact["metadata"]["diagnostics"] = json!({"status": "exact", "value": []});
    validate_against(QUERY_SCHEMA_ID, &exact).expect("an exact empty list");
}

/// The envelope: an answer carries the query payload; an ambiguous subject,
/// a capture fault, and a reached limit carry the empty one, and an answer
/// past the output bound the exhausted query payload; invalid input carries
/// the empty payload alone.
#[test]
fn the_envelope_carries_the_query_payload_by_result() {
    validate_command_result(&envelope(
        "@command.ok",
        Some(REVISION),
        json!([]),
        entity(),
    ))
    .expect("an answer");
    validate_command_result(&envelope("@command.ok", None, json!([]), code()))
        .expect("a code answer has no revision");
    assert!(
        validate_command_result(&envelope(
            "@command.ok",
            Some(REVISION),
            json!([]),
            json!({})
        ))
        .is_err(),
        "an answer carries its payload"
    );
    validate_command_result(&envelope(
        "@command.diagnostics",
        Some(REVISION),
        invalid_plan(),
        json!({}),
    ))
    .expect("an ambiguous subject");
    let exhausted = serde_json::to_value(QueryPayload::default()).expect("encodes");
    validate_against(QUERY_SCHEMA_ID, &exhausted).expect("the exhausted payload");
    validate_command_result(&envelope(
        "@command.diagnostics",
        Some(REVISION),
        invalid_plan(),
        exhausted,
    ))
    .expect("the exhausted payload under diagnostics");
    validate_command_result(&envelope(
        "@command.invalidInput",
        None,
        json!([]),
        json!({}),
    ))
    .expect("invalid input");
    assert!(
        validate_command_result(&envelope(
            "@command.invalidInput",
            None,
            json!([]),
            entity()
        ))
        .is_err(),
        "invalid input carries the empty payload"
    );
}
