//! Producer-validates tests of the command result envelope.

use serde_json::{Value, json};
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, LineIndex};
use vibra_schema::{
    ApprovalCause, ApprovalCauseKind, ApprovalRecord, ApprovalState,
    COMMAND_RESULT_SCHEMA, CommandCapability, CommandOutcome, DiagnosticDocument,
    Envelope, HelpPayload, Limits, Payload, QUERY_SCHEMA_ID, REFERENCED_SCHEMAS,
    Status, validate_against, validate_command_result,
};

fn limits() -> Limits {
    Limits {
        profile: "m1Default".to_owned(),
        reached: Vec::new(),
        complete: true,
    }
}

fn envelope(command: &str, status: Status, result: CommandOutcome) -> Envelope {
    Envelope::new("0.0.1", command, status, result, limits())
}

fn unavailable_diagnostic() -> DiagnosticDocument {
    let diagnostic = Diagnostic::new(
        DiagnosticCode::ToolUnavailable,
        ByteSpan::empty_at(0),
        "unavailable",
    )
    .with_note("the command `check` is not available");
    DiagnosticDocument::render(&diagnostic, &LineIndex::new("")).expect("renders")
}

fn help() -> Envelope {
    let mut help = envelope("help", Status::Passed, CommandOutcome::Ok);
    help.payload = Payload::Help(HelpPayload {
        usage: "usage: vibra".to_owned(),
        capabilities: vec![CommandCapability {
            command: "help".to_owned(),
            operations: vec!["help".to_owned()],
            profiles: vec!["toolingV2".to_owned()],
            supported: true,
            schema_ids: vec!["urn:vibra:schema:v2:commandResult".to_owned()],
        }],
    });
    help
}

fn value(envelope: &Envelope) -> Value {
    serde_json::to_value(envelope).expect("serializes")
}

#[test]
fn the_envelope_has_exactly_the_ten_fields_in_order_and_validates() {
    let json = help().to_validated_json().expect("validates");
    let keys = [
        "schemaVersion",
        "toolVersion",
        "command",
        "workspaceRevision",
        "status",
        "result",
        "diagnostics",
        "limits",
        "approvals",
        "payload",
    ];
    let mut at = 0;
    for key in keys {
        let found = json[at..].find(&format!("\"{key}\":")).expect(key);
        at += found;
    }
    let parsed: Value = serde_json::from_str(&json).expect("one JSON value");
    assert_eq!(parsed.as_object().expect("object").len(), 10);
    assert_eq!(parsed["approvals"], json!([]));
    assert_eq!(parsed["schemaVersion"], 2);
    assert_eq!(parsed["workspaceRevision"], Value::Null);
    assert_eq!(
        parsed["limits"],
        json!({"profile": "m1Default", "reached": [], "complete": true})
    );
}

#[test]
fn every_result_atom_is_accepted_and_has_the_specified_spelling() {
    let atoms = [
        "@command.ok",
        "@command.diagnostics",
        "@command.testFailed",
        "@command.invalidInput",
        "@command.operationalFailure",
        "@command.unavailable",
        "@command.trap",
        "@command.programFailed",
    ];
    for (outcome, atom) in CommandOutcome::ALL.into_iter().zip(atoms) {
        assert_eq!(outcome.as_atom(), atom);
        assert_eq!(
            serde_json::to_value(outcome).expect("serializes"),
            json!(atom)
        );
    }
}

#[test]
fn help_validates_and_its_payload_is_closed() {
    validate_command_result(&value(&help())).expect("help validates");

    let mut extra = value(&help());
    extra["payload"]["commands"] = json!([]);
    assert!(validate_command_result(&extra).is_err());

    let mut empty = value(&help());
    empty["payload"] = json!({});
    assert!(
        validate_command_result(&empty).is_err(),
        "help carries its payload"
    );

    let mut capability = value(&help());
    capability["payload"]["capabilities"][0]["extra"] = json!(1);
    assert!(validate_command_result(&capability).is_err());

    let mut revision = value(&help());
    revision["workspaceRevision"] = json!(format!("sha256:{}", "0".repeat(64)));
    assert!(
        validate_command_result(&revision).is_err(),
        "help takes no snapshot"
    );

    let mut refuted = value(&help());
    refuted["status"] = json!("refuted");
    assert!(validate_command_result(&refuted).is_err());
}

#[test]
fn the_empty_payload_is_for_every_response_but_a_successful_help() {
    let mut build = envelope("build", Status::Unsupported, CommandOutcome::Unavailable);
    build.diagnostics.push(unavailable_diagnostic());
    validate_command_result(&value(&build)).expect("unavailable validates");

    let mut payload = value(&build);
    payload["payload"] = json!({"accepted": true});
    assert!(validate_command_result(&payload).is_err());

    let invalid = envelope("help", Status::Unknown, CommandOutcome::InvalidInput);
    validate_command_result(&value(&invalid)).expect("a refused help has no payload");
}

#[test]
fn an_unavailable_result_is_unsupported_and_carries_its_diagnostic() {
    let mut build = envelope("build", Status::Unsupported, CommandOutcome::Unavailable);
    build.diagnostics.push(unavailable_diagnostic());
    validate_command_result(&value(&build)).expect("validates");

    let mut wrong_status = value(&build);
    wrong_status["status"] = json!("passed");
    assert!(validate_command_result(&wrong_status).is_err());

    let mut none = build.clone();
    none.diagnostics.clear();
    assert!(validate_command_result(&value(&none)).is_err());

    let mut wrong_code = value(&build);
    wrong_code["diagnostics"][0]["code"] = json!("@tool.stalePlan");
    assert!(validate_command_result(&wrong_code).is_err());
}

#[test]
fn invalid_input_has_no_snapshot_and_no_diagnostic() {
    let invalid = envelope("fmt", Status::Unknown, CommandOutcome::InvalidInput);
    validate_command_result(&value(&invalid)).expect("validates");

    let mut with_diagnostic = invalid.clone();
    with_diagnostic.diagnostics.push(unavailable_diagnostic());
    assert!(validate_command_result(&value(&with_diagnostic)).is_err());

    let mut with_revision = value(&invalid);
    with_revision["workspaceRevision"] = json!(format!("sha256:{}", "a".repeat(64)));
    assert!(validate_command_result(&with_revision).is_err());
}

#[test]
fn the_envelope_is_closed_and_rejects_unknown_fields_values_and_versions() {
    let good = value(&help());
    validate_command_result(&good).expect("validates");

    let mut extra = good.clone();
    extra["extra"] = json!(1);
    assert!(validate_command_result(&extra).is_err());

    let mut version = good.clone();
    version["schemaVersion"] = json!(1);
    assert!(validate_command_result(&version).is_err());

    let mut kebab = good.clone();
    kebab["result"] = json!("@command.invalid-input");
    assert!(validate_command_result(&kebab).is_err());

    let mut command = good.clone();
    command["command"] = json!("init");
    assert!(
        validate_command_result(&command).is_err(),
        "no alias is a command"
    );

    let mut status = good.clone();
    status["status"] = json!("ok");
    assert!(validate_command_result(&status).is_err());

    let mut revision = good.clone();
    revision["workspaceRevision"] = json!("sha256:abc");
    assert!(validate_command_result(&revision).is_err());

    let mut limits = good.clone();
    limits["limits"]["extra"] = json!(1);
    assert!(validate_command_result(&limits).is_err());

    let mut missing = good;
    missing.as_object_mut().expect("object").remove("limits");
    assert!(validate_command_result(&missing).is_err());
}

#[test]
fn a_diagnostic_inside_the_envelope_is_validated_against_the_diagnostic_schema() {
    let mut build = envelope("build", Status::Unsupported, CommandOutcome::Unavailable);
    build.diagnostics.push(unavailable_diagnostic());
    validate_command_result(&value(&build)).expect("the envelope validates");
    let mut bad = value(&build);
    bad["diagnostics"][0]["code"] = json!("@tool.unavailable-x");
    assert!(validate_command_result(&bad).is_err());
    let mut span = value(&build);
    span["diagnostics"][0]["primarySpan"]["start"] = json!(5);
    assert!(validate_command_result(&span).is_err(), "start after end");
}

#[test]
fn the_validated_value_is_an_error_not_a_panic_for_an_invalid_envelope() {
    let mut invalid = envelope("build", Status::Passed, CommandOutcome::Unavailable);
    invalid.diagnostics.clear();
    let violation = invalid
        .to_validated_json()
        .expect_err("violates the schema");
    assert_eq!(violation.document(), "command-result");
    assert!(!violation.messages().is_empty());
}

/// Q40: every approval document the checked snapshot holds is one record
/// `{target, identity, state, causes}`; a current or unchecked approval has
/// no cause and a stale one at least one; the record is closed.
#[test]
fn the_approvals_are_closed_records_whose_causes_follow_the_state() {
    let record = |state, causes: Vec<ApprovalCause>| ApprovalRecord {
        target: "@app".to_owned(),
        identity: format!("sha256:{}", "1".repeat(64)),
        state,
        causes,
    };
    let file = ApprovalCause {
        kind: ApprovalCauseKind::File,
        subject: "src/app/main.vib".to_owned(),
    };
    let mut good = help();
    good.approvals = vec![
        record(ApprovalState::Current, Vec::new()),
        record(ApprovalState::Unchecked, Vec::new()),
        record(ApprovalState::Stale, vec![file.clone()]),
    ];
    validate_command_result(&value(&good)).expect("validates");
    let record_at = |state, causes| {
        let mut envelope = help();
        envelope.approvals = vec![record(state, causes)];
        value(&envelope)
    };
    assert!(
        validate_command_result(&record_at(ApprovalState::Current, vec![file.clone()]))
            .is_err()
    );
    assert!(
        validate_command_result(&record_at(ApprovalState::Unchecked, vec![file]))
            .is_err()
    );
    assert!(
        validate_command_result(&record_at(ApprovalState::Stale, Vec::new())).is_err()
    );
    let mut extra = value(&good);
    extra["approvals"][0]["extra"] = json!(1);
    assert!(validate_command_result(&extra).is_err());
    let mut kind = value(&good);
    kind["approvals"][2]["causes"][0]["kind"] = json!("@source");
    assert!(validate_command_result(&kind).is_err());
    let mut missing = value(&good);
    missing.as_object_mut().expect("object").remove("approvals");
    assert!(validate_command_result(&missing).is_err());
}

/// Every M3 command has its payload's fields: the `edit` payload, tested in
/// `edit_plan.rs`, and the `reference`, `approve`, `eval`, and `lint`
/// payloads, tested in `reference_payload.rs`, `approve_payload.rs`,
/// `eval_payload.rs`, and `lint_payload.rs`. A `lint` whose check reaches
/// only unavailable inputs is `@command.unavailable` and carries the lint
/// payload, not the empty object.
#[test]
fn an_unavailable_lint_carries_its_payload() {
    let mut unavailable =
        envelope("lint", Status::Unsupported, CommandOutcome::Unavailable);
    unavailable.diagnostics.push(unavailable_diagnostic());
    unavailable.payload = Payload::Lint(Box::default());
    let document = value(&unavailable);
    assert_eq!(
        document["payload"],
        json!({"accepted": false, "plan": null, "applied": false, "resultingRevision": null})
    );
    validate_command_result(&document).expect("lint");
    let mut empty = document;
    empty["payload"] = json!({});
    assert!(validate_command_result(&empty).is_err());
}

/// 05 "Versioned envelope and results": every part of a published schema
/// identifier is a camelCase word with no hyphen, and every `$ref` names
/// such an identifier.
#[test]
fn every_published_identifier_is_camel_case() {
    let part = |text: &str| {
        text.chars()
            .next()
            .is_some_and(|first| first.is_ascii_lowercase())
            && text
                .chars()
                .all(|character| character.is_ascii_alphanumeric())
    };
    let identifiers = std::iter::once(COMMAND_RESULT_SCHEMA)
        .chain(REFERENCED_SCHEMAS.iter().map(|(_, text)| *text))
        .flat_map(|text| {
            ["\"$id\" = \"", "\"$ref\" = \""]
                .into_iter()
                .flat_map(move |key| {
                    text.match_indices(key).filter_map(move |(start, _)| {
                        let value = text[start + key.len()..].split('"').next()?;
                        let identifier = value.split('#').next()?;
                        identifier.starts_with("urn:").then_some(identifier)
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    assert!(identifiers.len() > REFERENCED_SCHEMAS.len());
    for identifier in identifiers {
        let rest = identifier
            .strip_prefix("urn:vibra:schema:v2:")
            .unwrap_or_else(|| panic!("{identifier}"));
        assert!(rest.split(':').all(part), "{identifier}");
    }
    let hyphenated = ["urn:vibra:schema:v2:command", "result"].join("-");
    let mut kebab = value(&help());
    kebab["payload"]["capabilities"][0]["schemaIds"] = json!([hyphenated]);
    assert!(validate_command_result(&kebab).is_err());
    let mut nested = value(&help());
    nested["payload"]["capabilities"][0]["schemaIds"] =
        json!(["urn:vibra:schema:v2:query:effectWitnesses"]);
    validate_command_result(&nested).expect("a camelCase member identifier");
}

/// Every payload and every query member is one schema file of its own,
/// registered under its `$id`, and the command result schema reaches each
/// payload by `$ref`, never by an inline definition.
#[test]
fn each_payload_and_member_is_its_own_schema() {
    for (id, text) in REFERENCED_SCHEMAS {
        let schema: Value = serde_json::from_str(text).expect(id);
        assert_eq!(schema["$id"], json!(id), "{id}");
    }
    let root: Value = serde_json::from_str(COMMAND_RESULT_SCHEMA).expect("the root");
    for inline in [
        "helpPayload",
        "fmtPayload",
        "checkPayload",
        "testPayload",
        "runPayload",
        "buildPayload",
    ] {
        assert!(root["$defs"].get(inline).is_none(), "{inline} moved out");
    }
    for command in ["help", "fmt", "check", "test", "run", "build"] {
        let reference = format!("\"$ref\" = \"urn:vibra:schema:v2:{command}\"");
        assert!(COMMAND_RESULT_SCHEMA.contains(&reference), "{command}");
    }
    assert!(validate_against("urn:vibra:schema:v2:nothing", &json!({})).is_err());
}

/// Q33, Q37: a query payload with every member present, each in its
/// unavailable form, validates against `payloads/query.json` through the
/// members' `$ref`s; a member whose reference cannot resolve would fail to
/// build.
#[test]
fn a_query_payload_with_every_member_validates_through_the_references() {
    let includes = [
        "syntax",
        "context",
        "source",
        "signature",
        "type",
        "effects",
        "visibility",
        "diagnostics",
        "diagnostic",
        "index",
    ];
    let expansions = [
        "references",
        "members",
        "calls",
        "applications",
        "effectWitnesses",
        "declarations",
    ];
    let members = |names: &[&str]| {
        names
            .iter()
            .map(|name| {
                (
                    (*name).to_owned(),
                    json!({"status": "unavailable", "value": null}),
                )
            })
            .collect::<serde_json::Map<_, _>>()
    };
    let mut metadata = members(&["index"]);
    metadata.extend(
        crate::query_payload::unavailable_members()
            .into_iter()
            .map(|(name, shape)| (name.to_owned(), shape)),
    );
    metadata.insert("nodeId".to_owned(), json!("src/app/main.vib#0-4"));
    metadata.insert("identity".to_owned(), json!(null));
    metadata.insert("resolvedKind".to_owned(), json!("slot"));
    let payload = json!({
        "subject": "@app.main",
        "resolvedKind": "slot",
        "identity": null,
        "metadata": metadata,
        "expansions": members(&expansions),
    });
    validate_against(QUERY_SCHEMA_ID, &payload).expect("every member validates");
    let query: Value = serde_json::from_str(
        REFERENCED_SCHEMAS
            .iter()
            .find(|(id, _)| *id == QUERY_SCHEMA_ID)
            .map(|(_, text)| *text)
            .expect("the query schema"),
    )
    .expect("parses");
    for name in includes {
        assert!(
            query["properties"]["metadata"]["properties"][name]["$ref"].is_string(),
            "{name}"
        );
    }
    for name in expansions {
        assert!(
            query["properties"]["expansions"]["properties"][name]["$ref"].is_string(),
            "{name}"
        );
    }
    assert!(validate_against(QUERY_SCHEMA_ID, &json!({"metadata": 1})).is_err());
}

/// The envelope of a command refused its hold: `@command.operationalFailure`,
/// status `unknown`, no revision, the one diagnostic `@project.busy`, the
/// empty payload.
fn refused(command: &str) -> Value {
    let diagnostic = Diagnostic::new(
        DiagnosticCode::ProjectBusy,
        ByteSpan::empty_at(0),
        "another vibra command holds the package",
    );
    let mut refused =
        envelope(command, Status::Unknown, CommandOutcome::OperationalFailure);
    refused.diagnostics.push(
        DiagnosticDocument::render(&diagnostic, &LineIndex::new("")).expect("renders"),
    );
    value(&refused)
}

/// One rule states the answer of a refused hold for every command that takes
/// one: the empty payload and nothing of the tree. A command's own payload,
/// a payload that is neither, a revision, an approval, or a second
/// diagnostic is rejected; and an operational failure of `test` that is no
/// refused hold still needs its exhausted item.
#[test]
fn a_refused_hold_carries_the_empty_payload_whatever_the_command() {
    for command in [
        "fmt",
        "check",
        "lint",
        "test",
        "run",
        "approve",
        "eval",
        "query",
        "edit replace",
        "edit plan",
        "edit fix",
    ] {
        validate_command_result(&refused(command))
            .unwrap_or_else(|violation| panic!("{command}: {violation}"));
    }

    let mut counted = refused("test");
    counted["payload"] =
        json!({"selected": 0, "passed": 0, "failed": 0, "tests": [], "approvals": []});
    assert!(
        validate_command_result(&counted).is_err(),
        "a refused hold states no test payload"
    );
    let mut malformed = refused("test");
    malformed["payload"] = json!({"selected": "none"});
    assert!(validate_command_result(&malformed).is_err());
    let mut started = refused("run");
    started["payload"] = json!({"target": "@app"});
    assert!(validate_command_result(&started).is_err());
    let mut checked = refused("check");
    checked["payload"] = json!({"accepted": false, "obligations": []});
    assert!(
        validate_command_result(&checked).is_err(),
        "a refused hold states no check payload"
    );

    let mut revision = refused("query");
    revision["workspaceRevision"] = json!(format!("sha256:{}", "0".repeat(64)));
    assert!(
        validate_command_result(&revision).is_err(),
        "nothing was read"
    );
    let mut approval = refused("check");
    approval["approvals"] = json!([{
        "target": "@app",
        "identity": format!("sha256:{}", "0".repeat(64)),
        "state": "@current",
        "causes": []
    }]);
    assert!(
        validate_command_result(&approval).is_err(),
        "nothing was read"
    );
    let mut twice = refused("test");
    let busy = twice["diagnostics"][0].clone();
    twice["diagnostics"]
        .as_array_mut()
        .expect("diagnostics")
        .push(busy);
    assert!(validate_command_result(&twice).is_err(), "one diagnostic");

    let mut exhausted = value(&envelope(
        "test",
        Status::Unknown,
        CommandOutcome::OperationalFailure,
    ));
    exhausted["payload"] =
        json!({"selected": 0, "passed": 0, "failed": 0, "tests": [], "approvals": []});
    assert!(
        validate_command_result(&exhausted).is_err(),
        "an operational failure that is no refused hold names its exhausted item"
    );
    exhausted["payload"] = json!({});
    assert!(validate_command_result(&exhausted).is_err());
}
