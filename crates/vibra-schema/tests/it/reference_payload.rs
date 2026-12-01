//! The `reference` payload (`docs/spec/05-tooling.md`, "Command payloads";
//! Q38): `{kind, format, text}`, the format the kind fixes, its routing in
//! the envelope, and its exhausted form.

use serde_json::{Value, json};
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, LineIndex};
use vibra_schema::{
    CommandOutcome, DiagnosticDocument, Envelope, Limits, Payload, ReferenceFormat,
    ReferencePayload, Status, validate_against, validate_command_result,
};

const REFERENCE: &str = "urn:vibra:schema:v2:reference";

fn payload(kind: &str, format: ReferenceFormat) -> ReferencePayload {
    ReferencePayload {
        kind: kind.to_owned(),
        format,
        text: "[]\n".to_owned(),
    }
}

fn answered(payload: ReferencePayload) -> Envelope {
    let mut envelope = Envelope::new(
        "0.0.1",
        "reference",
        Status::Passed,
        CommandOutcome::Ok,
        Limits {
            profile: "m1Default".to_owned(),
            reached: Vec::new(),
            complete: true,
        },
    );
    envelope.payload = Payload::Reference(Box::new(payload));
    envelope
}

fn value(envelope: &Envelope) -> Value {
    serde_json::to_value(envelope).expect("serializes")
}

/// The payload is the closed record `{kind, format, text}`, the format an
/// atom, and the envelope of an answer validates through its routing.
#[test]
fn the_reference_payload_has_its_three_fields() {
    let document = value(&answered(payload("grammar", ReferenceFormat::Vibon)));
    assert_eq!(
        document["payload"],
        json!({"kind": "grammar", "format": "@vibon", "text": "[]\n"})
    );
    validate_command_result(&document).expect("validates");
    assert_eq!(ReferenceFormat::Json.as_atom(), "@json");
    assert_eq!(ReferenceFormat::Markdown.as_atom(), "@markdown");
}

/// Each kind has the one format Q38 fixes: `@json` for `schemas`,
/// `@markdown` for `card`, and `@vibon` for the others.
#[test]
fn the_format_follows_the_kind() {
    let formats = [
        ("grammar", "@vibon"),
        ("diagnostics", "@vibon"),
        ("commands", "@vibon"),
        ("schemas", "@json"),
        ("card", "@markdown"),
        ("examples", "@vibon"),
    ];
    for (kind, format) in formats {
        for other in ["@vibon", "@json", "@markdown"] {
            let candidate = json!({"kind": kind, "format": other, "text": ""});
            assert_eq!(
                validate_against(REFERENCE, &candidate).is_ok(),
                other == format,
                "{kind} as {other}"
            );
        }
    }
}

/// A kind outside the six, an unknown format, a missing or extra field, and
/// a `null` text are refused.
#[test]
fn the_reference_payload_is_closed() {
    let good = json!({"kind": "grammar", "format": "@vibon", "text": ""});
    validate_against(REFERENCE, &good).expect("validates");
    let mut wrong = Vec::new();
    for (field, bad) in [
        ("kind", json!("tables")),
        ("format", json!("vibon")),
        ("format", json!("@text")),
        ("text", Value::Null),
    ] {
        let mut candidate = good.clone();
        candidate[field] = bad;
        wrong.push(candidate);
    }
    let mut extra = good.clone();
    extra["extra"] = json!(1);
    wrong.push(extra);
    for field in ["kind", "format", "text"] {
        let mut missing = good.clone();
        missing.as_object_mut().expect("object").remove(field);
        wrong.push(missing);
    }
    wrong.push(json!({}));
    for candidate in wrong {
        assert!(
            validate_against(REFERENCE, &candidate).is_err(),
            "{candidate}"
        );
    }
}

/// An answered `reference` carries the payload and no snapshot: the empty
/// payload or a revision is refused.
#[test]
fn the_envelope_routes_the_reference_payload() {
    let good = value(&answered(payload("schemas", ReferenceFormat::Json)));
    validate_command_result(&good).expect("validates");
    let mut empty = good.clone();
    empty["payload"] = json!({});
    assert!(validate_command_result(&empty).is_err());
    let mut revised = good.clone();
    revised["workspaceRevision"] = json!(format!("sha256:{}", "0".repeat(64)));
    assert!(validate_command_result(&revised).is_err());
    let mut unavailable = good;
    unavailable["result"] = json!("@command.unavailable");
    unavailable["status"] = json!("unsupported");
    let diagnostic = Diagnostic::new(
        DiagnosticCode::ToolUnavailable,
        ByteSpan::empty_at(0),
        "unavailable",
    );
    unavailable["diagnostics"] = json!([DiagnosticDocument::render(
        &diagnostic,
        &LineIndex::new("")
    )
    .expect("renders")]);
    assert!(
        validate_command_result(&unavailable).is_err(),
        "an unavailable kind carries the empty payload"
    );
    unavailable["payload"] = json!({});
    validate_command_result(&unavailable).expect("the empty payload validates");
}

/// The exhausted form (Q28) keeps the kind and the format and empties the
/// text, whatever its length, and the exhausted envelope validates.
#[test]
fn the_exhausted_reference_payload_keeps_kind_and_format() {
    let mut long = payload("diagnostics", ReferenceFormat::Vibon);
    long.text = "x".repeat(1 << 20);
    let envelope = answered(long);
    let diagnostic = Diagnostic::new(
        DiagnosticCode::ToolLimitExceeded,
        ByteSpan::empty_at(0),
        "the envelope would exceed `outputBytes`",
    );
    let exhausted = envelope.exhausted(
        "outputBytes",
        DiagnosticDocument::render(&diagnostic, &LineIndex::new("")).expect("renders"),
    );
    let document = value(&exhausted);
    assert_eq!(
        document["payload"],
        json!({"kind": "diagnostics", "format": "@vibon", "text": ""})
    );
    assert_eq!(document["result"], "@command.diagnostics");
    validate_command_result(&document).expect("validates");
}
