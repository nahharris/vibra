//! The `approve` payload (`docs/spec/05-tooling.md`, "Command payloads";
//! Q8): its fields and those of `PresentedBinding` as the chapter states
//! them, its closed schema, its routing in the envelope, and its exhausted
//! form.

use serde_json::{Value, json};
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, LineIndex};
use vibra_schema::{
    APPROVE_SCHEMA_ID, ApprovePayload, CandidateApproval, CandidateState,
    CommandOutcome, DesignLimitDocument, DiagnosticDocument, EntityReference, Envelope,
    Limits, Payload, PresentedBindingDocument, PreviousApproval, PreviousState,
    QueryIdentity, REFERENCED_SCHEMAS, RecipeLimits, Status, validate_command_result,
};

/// The chapter the payloads are defined in.
const TOOLING: &str = include_str!("../../../../docs/spec/05-tooling.md");

/// A digest made of one repeated hexadecimal digit.
fn digest(digit: char) -> String {
    format!("sha256:{}", digit.to_string().repeat(64))
}

/// A leaf with a policy and one with none.
fn bindings() -> Vec<PresentedBindingDocument> {
    vec![
        PresentedBindingDocument {
            leaf: "@args".to_owned(),
            operation_interface: EntityReference {
                path: "@std.env.EnvReadArgs".to_owned(),
                seed: digest('1'),
            },
            provider: "@host.env.args".to_owned(),
            resource: "{kind = @processArguments}".to_owned(),
            source: None,
            policy: String::new(),
            terms: None,
            limits: None,
            after: Vec::new(),
        },
        PresentedBindingDocument {
            leaf: "@notes".to_owned(),
            operation_interface: EntityReference {
                path: "@std.fs.DirReadText".to_owned(),
                seed: digest('2'),
            },
            provider: "@host.fs.directory".to_owned(),
            resource: "{kind = @argumentPath index = 0u64 source = @args}".to_owned(),
            source: Some("@args".to_owned()),
            policy: digest('3'),
            terms: Some(
                "{format = @scopePolicy.v1 family = @filesystem expression = {kind = @none}}"
                    .to_owned(),
            ),
            limits: Some(RecipeLimits {
                invocations: Some(4),
                input_bytes: None,
                output_bytes: None,
            }),
            after: vec!["@args".to_owned()],
        },
    ]
}

/// A preview of `@app`.
fn preview() -> ApprovePayload {
    ApprovePayload {
        target: "@app".to_owned(),
        entry: QueryIdentity {
            kind: "@proc".to_owned(),
            canonical: digest('4'),
        },
        claim: digest('5'),
        bindings: bindings(),
        design_limits: ["@authorityFollowsOpenedDirectory", "@hardLinkReplaceDenied"]
            .map(|atom| DesignLimitDocument {
                atom: atom.to_owned(),
                sentence: "A sentence.".to_owned(),
            })
            .to_vec(),
        code_under_repair: vec!["@app".to_owned()],
        previous: None,
        approval: CandidateApproval {
            state: CandidateState::None,
            identity: digest('6'),
        },
        written: false,
        durable: false,
        path: None,
    }
}

fn limits() -> Limits {
    Limits {
        profile: "m1Default".to_owned(),
        reached: Vec::new(),
        complete: true,
    }
}

/// The envelope of `approve` with `result` and `payload`.
fn answered(result: CommandOutcome, payload: Payload) -> Value {
    let status = match result {
        CommandOutcome::Ok => Status::Passed,
        CommandOutcome::Unavailable => Status::Unsupported,
        _ => Status::Refuted,
    };
    let mut envelope = Envelope::new("0.0.1", "approve", status, result, limits());
    envelope.workspace_revision = Some(digest('7'));
    envelope.payload = payload;
    if result != CommandOutcome::Ok {
        let code = if result == CommandOutcome::Unavailable {
            DiagnosticCode::ToolUnavailable
        } else {
            DiagnosticCode::TypeMismatch
        };
        let diagnostic = Diagnostic::new(code, ByteSpan::empty_at(0), "m");
        envelope.diagnostics.push(
            DiagnosticDocument::render(&diagnostic, &LineIndex::new(""))
                .expect("renders"),
        );
    }
    serde_json::to_value(&envelope).expect("serializes")
}

/// The published `approve` schema.
fn schema() -> Value {
    let text = REFERENCED_SCHEMAS
        .iter()
        .find(|(id, _)| *id == APPROVE_SCHEMA_ID)
        .map(|(_, text)| *text)
        .expect("the approve schema is published");
    serde_json::from_str(text).expect("valid JSON")
}

/// The names of a schema's `required` list, in order.
fn required(schema: &Value) -> Vec<String> {
    schema["required"]
        .as_array()
        .expect("a required list")
        .iter()
        .map(|name| name.as_str().expect("a name").to_owned())
        .collect()
}

/// The keys of a serialized record, in the order they are written.
fn written_keys(text: &str, names: &[String]) -> Vec<String> {
    let mut found = names
        .iter()
        .map(|name| {
            let at = text
                .find(&format!("\"{name}\":"))
                .unwrap_or_else(|| panic!("`{name}` is not written in {text}"));
            (at, name.clone())
        })
        .collect::<Vec<_>>();
    found.sort();
    found.into_iter().map(|(_, name)| name).collect()
}

/// The field names of the `approve` row of the chapter's payload table, in
/// order.
fn chapter_payload_fields() -> Vec<String> {
    let row = TOOLING
        .lines()
        .find(|line| line.starts_with("| `approve` |"))
        .expect("the chapter has the approve row");
    let cell = row
        .trim_start_matches("| `approve` |")
        .trim_end_matches('|');
    cell.split("; ")
        .filter_map(|part| {
            part.trim()
                .strip_prefix('`')
                .and_then(|rest| rest.split_once("`:"))
                .map(|(name, _)| name.to_owned())
        })
        .collect()
}

/// The field names of the chapter's `PresentedBinding` table, in order.
fn chapter_binding_fields() -> Vec<String> {
    let section = TOOLING
        .split("`PresentedBinding`, one leaf of an `approve` payload")
        .nth(1)
        .expect("the chapter defines PresentedBinding");
    section
        .lines()
        .skip_while(|line| !line.starts_with("| `"))
        .take_while(|line| line.starts_with('|'))
        .map(|line| {
            line.trim_start_matches("| `")
                .split('`')
                .next()
                .expect("a name")
                .to_owned()
        })
        .collect()
}

/// 05 "Command payloads": the chapter's `approve` row and `PresentedBinding`
/// table name the fields of the schema, in order, and the documents write
/// them in that order.
#[test]
fn the_chapter_states_each_record() {
    let schema = schema();
    let payload = chapter_payload_fields();
    assert_eq!(payload.len(), 11, "{payload:?}");
    assert_eq!(payload, required(&schema));
    // With no binding, no field of a nested record is written before the
    // payload's own.
    let flat = ApprovePayload {
        bindings: Vec::new(),
        ..preview()
    };
    let text = serde_json::to_string(&flat).expect("serializes");
    assert_eq!(written_keys(&text, &payload), payload);
    let binding = chapter_binding_fields();
    assert_eq!(binding.len(), 9, "{binding:?}");
    assert_eq!(binding, required(&schema["$defs"]["presentedBinding"]));
    let text = serde_json::to_string(&bindings()[1]).expect("serializes");
    assert_eq!(written_keys(&text, &binding), binding);
}

/// A preview validates in the envelope of `@command.ok`, and the preview a
/// write the tool does not support returns in that of
/// `@command.unavailable`. `previous` is the approval found, current or
/// stale, in a preview as in a write; `approval` is the computed document,
/// `@current` when it is the one installed.
#[test]
fn a_preview_validates() {
    let document = answered(CommandOutcome::Ok, Payload::Approve(Box::new(preview())));
    validate_command_result(&document).expect("validates");
    assert_eq!(document["payload"]["approval"]["state"], "@none");
    assert_eq!(document["payload"]["previous"], Value::Null);
    let installed = ApprovePayload {
        previous: Some(PreviousApproval {
            state: PreviousState::Current,
            identity: digest('6'),
        }),
        approval: CandidateApproval {
            state: CandidateState::Current,
            identity: digest('6'),
        },
        ..preview()
    };
    let document = answered(CommandOutcome::Ok, Payload::Approve(Box::new(installed)));
    validate_command_result(&document).expect("an installed approval validates");
    assert_eq!(
        document["payload"]["previous"],
        json!({"state": "@current", "identity": digest('6')})
    );
    assert_eq!(document["payload"]["approval"]["state"], "@current");
    let stale = ApprovePayload {
        previous: Some(PreviousApproval {
            state: PreviousState::Stale,
            identity: digest('8'),
        }),
        ..preview()
    };
    let document = answered(CommandOutcome::Ok, Payload::Approve(Box::new(stale)));
    validate_command_result(&document).expect("a stale approval found validates");
    assert_eq!(document["payload"]["previous"]["state"], "@stale");
    assert_eq!(document["payload"]["bindings"][0]["policy"], "");
    assert_eq!(document["payload"]["bindings"][0]["limits"], Value::Null);
    assert_eq!(
        document["payload"]["bindings"][1]["limits"],
        json!({"invocations": 4, "inputBytes": null, "outputBytes": null})
    );
    let unavailable = answered(
        CommandOutcome::Unavailable,
        Payload::Approve(Box::new(preview())),
    );
    validate_command_result(&unavailable).expect("validates");
    let empty = answered(CommandOutcome::Diagnostics, Payload::Empty {});
    validate_command_result(&empty).expect("validates");
    let without = answered(CommandOutcome::Ok, Payload::Empty {});
    assert!(
        validate_command_result(&without).is_err(),
        "ok carries the payload"
    );
}

/// One change to a document.
type Change = Box<dyn Fn(&mut Value)>;

/// The payload is closed, and its records are: an unknown field, a third
/// design limit, a policy hash with no terms, or terms with no hash, a
/// written document with no path, a durable one not written, a computed
/// document that is stale or unchecked, and an approval found with the
/// state `@none` are rejected.
#[test]
fn the_payload_is_closed() {
    let good = answered(CommandOutcome::Ok, Payload::Approve(Box::new(preview())));
    let mut changes: Vec<(&str, Change)> = vec![
        (
            "extra",
            Box::new(|document| document["payload"]["extra"] = json!(1)),
        ),
        (
            "extra binding field",
            Box::new(|document| document["payload"]["bindings"][0]["extra"] = json!(1)),
        ),
        (
            "three limits",
            Box::new(|document| {
                let first = document["payload"]["designLimits"][0].clone();
                document["payload"]["designLimits"]
                    .as_array_mut()
                    .expect("a list")
                    .push(first);
            }),
        ),
        (
            "hash with no terms",
            Box::new(|document| {
                document["payload"]["bindings"][1]["terms"] = Value::Null
            }),
        ),
        (
            "terms with no hash",
            Box::new(|document| {
                document["payload"]["bindings"][1]["policy"] = json!("")
            }),
        ),
        (
            "written with no path",
            Box::new(|document| document["payload"]["written"] = json!(true)),
        ),
        (
            "durable not written",
            Box::new(|document| document["payload"]["durable"] = json!(true)),
        ),
        (
            "unchecked",
            Box::new(|document| {
                document["payload"]["approval"]["state"] = json!("@unchecked");
            }),
        ),
        (
            "a stale candidate",
            Box::new(|document| {
                document["payload"]["approval"]["state"] = json!("@stale");
            }),
        ),
        (
            "an approval found with no state",
            Box::new(|document| {
                document["payload"]["previous"] =
                    json!({"state": "@none", "identity": digest('8')});
            }),
        ),
        (
            "an approval found with no identity",
            Box::new(|document| {
                document["payload"]["previous"] = json!({"state": "@current"});
            }),
        ),
    ];
    for (name, change) in changes.drain(..) {
        let mut document = good.clone();
        change(&mut document);
        assert!(validate_command_result(&document).is_err(), "{name}");
    }
    let mut written = good;
    written["payload"]["written"] = json!(true);
    written["payload"]["durable"] = json!(true);
    written["payload"]["path"] = json!("approvals/app.vibon");
    validate_command_result(&written).expect("a written document validates");
}

/// Q28: the exhausted form empties the two lists that grow with the
/// project and keeps every field of a fixed size, so `written`, `durable`,
/// and `path` stay stated.
#[test]
fn the_exhausted_payload_keeps_what_was_written() {
    let mut payload = preview();
    payload.written = true;
    payload.durable = true;
    payload.path = Some("approvals/app.vibon".to_owned());
    let exhausted = Payload::Approve(Box::new(payload.clone())).exhausted();
    let Payload::Approve(exhausted) = exhausted else {
        panic!("the exhausted form of approve is approve");
    };
    assert!(exhausted.bindings.is_empty());
    assert!(exhausted.code_under_repair.is_empty());
    assert!(exhausted.written && exhausted.durable);
    assert_eq!(exhausted.path, payload.path);
    assert_eq!(exhausted.design_limits, payload.design_limits);
    assert_eq!(exhausted.approval, payload.approval);
    let document = answered(CommandOutcome::Diagnostics, Payload::Approve(exhausted));
    validate_command_result(&document).expect("validates");
}
