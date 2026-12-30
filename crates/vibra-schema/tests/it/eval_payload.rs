//! The `eval` payload and the envelope that carries it
//! (`docs/spec/05-tooling.md`, "Command payloads" and "Versioned envelope
//! and results"; `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q25, Q26,
//! Q28).

use serde_json::{Value, json};
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, LineIndex};
use vibra_schema::{
    CommandOutcome, DiagnosticDocument, EVAL_SCHEMA_ID, Envelope, EvalPayload, Limits,
    ObservationError, ObservationErrorCode, Payload, QueryIdentity, Status,
    validate_against, validate_command_result,
};

const REVISION: &str =
    "sha256:af745734f564c68b33ea1d37b019a45cd97bf13cb9f7c690a214feada2428114";

const CANONICAL: &str =
    "sha256:dc90ffe971c2646004b0cb7e02bbc1c5b94ad54875ff2e2a5859b44af3ebcde5";

fn subject() -> Value {
    json!({"kind": "@fn", "canonical": CANONICAL})
}

/// The payload of a result that is shown.
fn shown() -> Value {
    json!({
        "subject": subject(),
        "value": "{format = @value.v2 typeInfo = @i32 value = 42i32}",
        "observationError": null
    })
}

/// The payload of a result that cannot be shown.
fn unobservable() -> Value {
    json!({
        "subject": subject(),
        "value": null,
        "observationError": {"code": "@tool.unsupportedValue", "type": "@any", "origin": null}
    })
}

/// The exhausted payload.
fn exhausted() -> Value {
    json!({"subject": null, "value": null, "observationError": null})
}

fn envelope(result: &str, status: &str, diagnostics: Value, payload: Value) -> Value {
    json!({
        "schemaVersion": 2,
        "toolVersion": "0.0.1",
        "command": "eval",
        "workspaceRevision": REVISION,
        "status": status,
        "result": result,
        "diagnostics": diagnostics,
        "limits": {"profile": "m1Default", "reached": [], "complete": true},
        "approvals": [],
        "payload": payload
    })
}

/// One `@tool.limitExceeded` with no location.
fn limit() -> Value {
    let diagnostic = Diagnostic::new(
        DiagnosticCode::ToolLimitExceeded,
        ByteSpan::empty_at(0),
        "the limit of 10000000 reductions is reached",
    );
    let document =
        DiagnosticDocument::render(&diagnostic, &LineIndex::new("")).expect("renders");
    json!([serde_json::to_value(document).expect("encodes")])
}

/// The three forms validate; one that sets both a value and an observation
/// error, a field outside the payload, and a value that is no `@value.v2`
/// document are refused.
#[test]
fn the_payload_validates_and_is_closed() {
    for value in [shown(), unobservable(), exhausted()] {
        validate_against(EVAL_SCHEMA_ID, &value).expect("validates");
    }
    let mut both = shown();
    both["observationError"] = unobservable()["observationError"].clone();
    assert!(validate_against(EVAL_SCHEMA_ID, &both).is_err());
    let mut extra = shown();
    extra["result"] = json!("42i32");
    assert!(validate_against(EVAL_SCHEMA_ID, &extra).is_err());
    let mut bare = shown();
    bare["value"] = json!("42i32");
    assert!(validate_against(EVAL_SCHEMA_ID, &bare).is_err());
}

/// The payload serializes to the published field names.
#[test]
fn the_payload_serializes_to_its_fields() {
    let payload = EvalPayload {
        subject: Some(QueryIdentity {
            kind: "@fn".to_owned(),
            canonical: CANONICAL.to_owned(),
        }),
        value: None,
        observation_error: Some(ObservationError {
            code: ObservationErrorCode::UnsupportedValue,
            value_type: Some("@any".to_owned()),
            origin: None,
        }),
    };
    assert_eq!(
        serde_json::to_value(&payload).expect("encodes"),
        unobservable()
    );
    assert_eq!(
        serde_json::to_value(payload.exhausted()).expect("encodes"),
        exhausted()
    );
}

/// An evaluation that completed is `@command.ok` with its subject and one
/// of its value and its observation error; the exhausted payload, or one
/// with no subject, is not.
#[test]
fn an_ok_envelope_carries_a_completed_evaluation() {
    for payload in [shown(), unobservable()] {
        validate_command_result(&envelope("@command.ok", "passed", json!([]), payload))
            .expect("validates");
    }
    for payload in [exhausted(), json!({})] {
        assert!(
            validate_command_result(&envelope(
                "@command.ok",
                "passed",
                json!([]),
                payload
            ))
            .is_err()
        );
    }
}

/// A refused or limited evaluation keeps the empty payload, and an answer
/// past the output bound carries the exhausted one: the envelope's
/// exhausted form is that payload's.
#[test]
fn a_limited_envelope_carries_the_empty_or_the_exhausted_payload() {
    for payload in [json!({}), exhausted()] {
        let mut document =
            envelope("@command.diagnostics", "unknown", limit(), payload);
        document["limits"] = json!({"profile": "m1Default", "reached": ["evalReductions"], "complete": false});
        validate_command_result(&document).expect("validates");
    }
    let mut answered = Envelope::new(
        "0.0.1",
        "eval",
        Status::Passed,
        CommandOutcome::Ok,
        Limits {
            profile: "m1Default".to_owned(),
            reached: Vec::new(),
            complete: true,
        },
    );
    answered.workspace_revision = Some(REVISION.to_owned());
    answered.payload = Payload::Eval(Box::new(EvalPayload {
        subject: Some(QueryIdentity {
            kind: "@fn".to_owned(),
            canonical: CANONICAL.to_owned(),
        }),
        value: Some("{format = @value.v2 typeInfo = @i32 value = 42i32}".to_owned()),
        observation_error: None,
    }));
    validate_command_result(&serde_json::to_value(&answered).expect("encodes"))
        .expect("validates");
    let diagnostic = Diagnostic::new(
        DiagnosticCode::ToolLimitExceeded,
        ByteSpan::empty_at(0),
        "the output bound is reached",
    );
    let document =
        DiagnosticDocument::render(&diagnostic, &LineIndex::new("")).expect("renders");
    let bounded = answered.exhausted("outputBytes", document);
    let value = serde_json::to_value(&bounded).expect("encodes");
    assert_eq!(value["payload"], exhausted());
    validate_command_result(&value).expect("validates");
}
