//! M3 step 34: the `lint` payload (`urn:vibra:schema:v2:lint`;
//! `docs/spec/05-tooling.md`, "Command payloads" and "Versioned envelope and
//! results"; `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q22, Q28, Q47,
//! Q50): `{accepted, plan, applied, resultingRevision}`, `accepted` exactly
//! when the result is `@command.ok`, the commit fields as for an `edit`, and
//! the exhausted form `{accepted, plan: null, applied, resultingRevision}`.

use serde_json::{Value, json};
use vibra_schema::{
    ChangeDocument, CommandOutcome, EditPlanDocument, Envelope, LINT_SCHEMA_ID, Limits,
    LintPayload, Payload, PlanDocumentRecord, Status, validate_against,
    validate_command_result,
};

/// A well-formed digest of 64 hexadecimal digits, all `digit`.
fn digest(digit: char) -> String {
    format!("sha256:{}", digit.to_string().repeat(64))
}

/// A plan of one changed document per path, each with its commit bits.
fn plan(documents: &[(&str, bool, bool)]) -> EditPlanDocument {
    EditPlanDocument {
        schema_version: 2,
        tool_version: "0.0.1".to_owned(),
        workspace_revision: Some(digest('a')),
        operations: Vec::new(),
        documents: documents
            .iter()
            .map(|(path, written, durable)| PlanDocumentRecord {
                path: (*path).to_owned(),
                change: ChangeDocument::Changed,
                revision: Some(digest('b')),
                written: *written,
                durable: *durable,
            })
            .collect(),
        edits: Vec::new(),
        resulting_diagnostics: Vec::new(),
        postconditions: Vec::new(),
        voids: Vec::new(),
        complete: true,
    }
}

/// The `lint` envelope of `payload` under `result`.
fn envelope(result: CommandOutcome, payload: LintPayload) -> Value {
    let status = match result {
        CommandOutcome::Ok => Status::Passed,
        CommandOutcome::Diagnostics => Status::Refuted,
        _ => Status::Unknown,
    };
    let mut envelope = Envelope::new(
        "0.0.1",
        "lint",
        status,
        result,
        Limits {
            profile: "m1-default".to_owned(),
            reached: Vec::new(),
            complete: true,
        },
    );
    envelope.workspace_revision = Some(digest('a'));
    envelope.payload = Payload::Lint(Box::new(payload));
    serde_json::to_value(&envelope).expect("an envelope serializes")
}

/// The payload serializes as its four fields, in the order of the chapter.
#[test]
fn the_payload_is_its_four_fields() {
    let payload = LintPayload {
        accepted: true,
        plan: None,
        applied: true,
        resulting_revision: Some(digest('a')),
    };
    let value = serde_json::to_value(&payload).expect("serializes");
    assert_eq!(
        value,
        json!({
            "accepted": true,
            "plan": null,
            "applied": true,
            "resultingRevision": digest('a'),
        })
    );
    let text = serde_json::to_string(&payload).expect("serializes");
    let order = ["accepted", "plan", "applied", "resultingRevision"]
        .map(|field| text.find(&format!("\"{field}\"")).expect("the field"));
    assert!(order.is_sorted(), "{text}");
    validate_against(LINT_SCHEMA_ID, &value).expect("valid");
}

/// Every ending the payload states validates: a clean tree with no plan, a
/// preview, a written plan, a write that stopped after a move, a refusal.
#[test]
fn every_ending_validates() {
    let endings = [
        (
            CommandOutcome::Ok,
            LintPayload {
                accepted: true,
                plan: None,
                applied: true,
                resulting_revision: Some(digest('a')),
            },
        ),
        (
            CommandOutcome::Ok,
            LintPayload {
                accepted: true,
                plan: Some(plan(&[("src/app/main.vib", false, false)])),
                applied: false,
                resulting_revision: None,
            },
        ),
        (
            CommandOutcome::Ok,
            LintPayload {
                accepted: true,
                plan: Some(plan(&[
                    ("src/app/main.vib", true, true),
                    ("tests/smoke.vib", true, true),
                ])),
                applied: true,
                resulting_revision: Some(digest('c')),
            },
        ),
        (
            CommandOutcome::OperationalFailure,
            LintPayload {
                accepted: false,
                plan: Some(plan(&[
                    ("src/app/main.vib", true, true),
                    ("tests/smoke.vib", false, false),
                ])),
                applied: false,
                resulting_revision: Some(digest('c')),
            },
        ),
        (
            CommandOutcome::Diagnostics,
            LintPayload {
                accepted: false,
                plan: Some(plan(&[("tests/smoke.vib", false, false)])),
                applied: false,
                resulting_revision: None,
            },
        ),
        (CommandOutcome::Diagnostics, LintPayload::default()),
    ];
    for (result, payload) in endings {
        let value = envelope(result, payload);
        validate_command_result(&value)
            .unwrap_or_else(|violation| panic!("{violation}: {value}"));
    }
}

/// `accepted` is the verdict: `true` exactly with `@command.ok`.
#[test]
fn accepted_is_true_exactly_when_the_result_is_ok() {
    let clean = LintPayload {
        accepted: true,
        plan: None,
        applied: true,
        resulting_revision: Some(digest('a')),
    };
    assert!(
        validate_command_result(&envelope(CommandOutcome::Diagnostics, clean.clone()))
            .is_err()
    );
    let refused = LintPayload {
        accepted: false,
        ..clean
    };
    assert!(validate_command_result(&envelope(CommandOutcome::Ok, refused)).is_err());
}

/// The commit fields relate as an edit's do: `applied` with a document not
/// written, or not applied with every document written, is refused; a
/// field missing or added is refused.
#[test]
fn the_commit_fields_relate_as_an_edits() {
    let applied_unwritten = json!({
        "accepted": false,
        "plan": serde_json::to_value(plan(&[("tests/smoke.vib", false, false)])).expect("plan"),
        "applied": true,
        "resultingRevision": digest('c'),
    });
    assert!(validate_against(LINT_SCHEMA_ID, &applied_unwritten).is_err());
    let unapplied_written = json!({
        "accepted": false,
        "plan": serde_json::to_value(plan(&[("tests/smoke.vib", true, true)])).expect("plan"),
        "applied": false,
        "resultingRevision": digest('c'),
    });
    assert!(validate_against(LINT_SCHEMA_ID, &unapplied_written).is_err());
    assert!(
        validate_against(
            LINT_SCHEMA_ID,
            &json!({"accepted": true, "plan": null, "applied": true})
        )
        .is_err()
    );
    assert!(
        validate_against(
            LINT_SCHEMA_ID,
            &json!({"accepted": true, "plan": null, "applied": true, "resultingRevision": null, "obligations": []})
        )
        .is_err()
    );
}

/// The exhausted form: no plan, not accepted, the commit fields kept; its
/// envelope validates under `@command.diagnostics`.
#[test]
fn the_exhausted_form_keeps_the_commit_fields() {
    let payload = LintPayload {
        accepted: true,
        plan: Some(plan(&[("src/app/main.vib", false, false)])),
        applied: false,
        resulting_revision: None,
    };
    let exhausted = Payload::Lint(Box::new(payload)).exhausted();
    assert_eq!(
        exhausted,
        Payload::Lint(Box::new(LintPayload {
            accepted: false,
            plan: None,
            applied: false,
            resulting_revision: None,
        }))
    );
    let Payload::Lint(exhausted) = exhausted else {
        panic!("a lint payload");
    };
    let value = envelope(CommandOutcome::Diagnostics, *exhausted);
    validate_command_result(&value).unwrap_or_else(|violation| panic!("{violation}"));
}
