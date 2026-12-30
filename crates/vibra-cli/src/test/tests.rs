//! The rendering of a trapped suite: the outcome is built by hand, as the
//! runner's own tests show a trap ends only its own test and makes the suite
//! `SuiteResult::Trap`.

use serde_json::{Value, json};
use vibra_schema::{
    ApprovalState, CommandOutcome, Payload, TestApprovalRecord, TestSelection,
};
use vibra_workspace::{Limit, SuiteResult, TestOutcome, Trap};

use super::{finish, item_limits};
use crate::args::OutputFormat;
use crate::render::{Response, emit};

/// The exit code and standard output of the response to a suite whose first
/// test trapped and whose second passed, in `format`.
fn trapped(format: OutputFormat) -> (i32, String) {
    let items = vec![
        (
            "@tests.math.\"first\"".to_owned(),
            TestOutcome::Trap {
                trap: Trap::InvalidCheckedProgram,
                origin: None,
            },
        ),
        ("@tests.math.\"second\"".to_owned(), TestOutcome::Passed),
    ];
    let mut response =
        Response::new(format, "test", CommandOutcome::Ok, Payload::Empty {});
    finish(
        &mut response,
        SuiteResult::Trap,
        items,
        vec![Vec::new(), Vec::new()],
        &[],
        Vec::new(),
    );
    let mut stdout = Vec::new();
    let code = emit(&response, &mut stdout, &mut std::io::sink(), &|envelope| {
        envelope.to_validated_json()
    });
    (code, String::from_utf8(stdout).expect("UTF-8"))
}

#[test]
fn a_trapped_test_is_a_trap_record_and_the_suite_traps() {
    let (code, output) = trapped(OutputFormat::Json);
    let (human_code, human) = trapped(OutputFormat::Human);
    assert_eq!(code, 5, "{output}");
    let document: Value = serde_json::from_str(&output).expect("one JSON value");
    vibra_schema::validate_command_result(&document).expect("the envelope validates");
    assert_eq!(document["result"], "@command.trap");
    assert_eq!(document["status"], "unknown");
    let payload = &document["payload"];
    assert_eq!(
        (&payload["selected"], &payload["passed"], &payload["failed"]),
        (&Value::from(2), &Value::from(1), &Value::from(1))
    );
    let first = &payload["tests"][0];
    assert_eq!(first["name"], "@tests.math.\"first\"");
    assert_eq!(first["result"], "@test.trap");
    assert_eq!(first["status"], "unknown");
    assert_eq!(
        first["trap"],
        serde_json::json!({"trapCode": "@runtime.invalidCheckedProgram", "origin": null})
    );
    assert_eq!(first["failure"], Value::Null);
    assert_eq!(
        first["diagnostics"],
        serde_json::json!(["@runtime.invalidCheckedProgram"])
    );
    assert_eq!(payload["tests"][1]["result"], "@test.passed");
    let codes = document["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .map(|diagnostic| diagnostic["code"].clone())
        .collect::<Vec<_>>();
    assert_eq!(codes, ["@runtime.invalidCheckedProgram"]);
    assert_eq!(
        document["diagnostics"][0]["primarySpan"]["sourceId"],
        Value::Null
    );
    assert_eq!(human_code, 5);
    assert!(
        human.contains("@tests.math.\"first\" @test.trap"),
        "{human}"
    );
    assert!(
        human.contains("trap = @runtime.invalidCheckedProgram"),
        "{human}"
    );
    assert_eq!(
        human.lines().last(),
        Some("passed 1, failed 1, selected 2"),
        "{human}"
    );
}

/// The response to `items` and the approvals `approvals`, in `format`:
/// its exit code and standard output, the limits the items reached
/// recorded as `run` records them.
fn rendered(
    format: OutputFormat,
    result: SuiteResult,
    items: Vec<(String, TestOutcome)>,
    approvals: Vec<TestApprovalRecord>,
) -> (i32, String) {
    let traces = items.iter().map(|_| Vec::new()).collect();
    let exhausted = item_limits(&items);
    let mut response =
        Response::new(format, "test", CommandOutcome::Ok, Payload::Empty {});
    finish(&mut response, result, items, traces, &[], approvals);
    crate::render::reach(&mut response, exhausted);
    let mut stdout = Vec::new();
    let code = emit(&response, &mut stdout, &mut std::io::sink(), &|envelope| {
        envelope.to_validated_json()
    });
    (code, String::from_utf8(stdout).expect("UTF-8"))
}

/// Row "approvals rendered" (Q40, Q61), with a stub list as the runner's
/// approval hook fills it: the payload's `approvals` holds each entry with
/// its `target`, `identity`, `state`, and `selection`, and the human report
/// prints each.
#[test]
fn the_payload_renders_the_approvals_of_the_run() {
    let identity =
        "sha256:1111111111111111111111111111111111111111111111111111111111111111";
    let approvals = vec![
        TestApprovalRecord {
            target: "@gate".to_owned(),
            identity: identity.to_owned(),
            state: ApprovalState::Current,
            selection: TestSelection::Covers,
        },
        TestApprovalRecord {
            target: "@other".to_owned(),
            identity: identity.to_owned(),
            state: ApprovalState::Stale,
            selection: TestSelection::Part,
        },
    ];
    let items = vec![("@tests.math.\"adds\"".to_owned(), TestOutcome::Passed)];
    let (code, output) = rendered(
        OutputFormat::Json,
        SuiteResult::Ok,
        items.clone(),
        approvals.clone(),
    );
    assert_eq!(code, 0, "{output}");
    let document: Value = serde_json::from_str(&output).expect("one JSON value");
    vibra_schema::validate_command_result(&document).expect("the envelope validates");
    assert_eq!(
        document["payload"]["approvals"],
        json!([
            {"target": "@gate", "identity": identity, "state": "@current", "selection": "@covers"},
            {"target": "@other", "identity": identity, "state": "@stale", "selection": "@part"}
        ])
    );
    let (_, human) = rendered(OutputFormat::Human, SuiteResult::Ok, items, approvals);
    assert!(
        human.contains(&format!(
            "approval @gate {identity} @current, selection @covers"
        )),
        "{human}"
    );
    assert!(
        human.contains(&format!(
            "approval @other {identity} @stale, selection @part"
        )),
        "{human}"
    );
}

/// Rows "JSON: exhausted item" and "both limits named" (Q27; 05 "`reached`
/// lists the names of the limits reached, in order"): an item that reached
/// its work limit is `@test.exhausted`, status `unknown`, with
/// `@tool.limitExceeded` attributed; one exhausted by memory has
/// `@runtime.memoryExhausted`; the limits are named once each in the order
/// the items reached them, and the observation is incomplete.
#[test]
fn an_exhausted_item_names_its_limit() {
    let worked = (
        "@tests.math.\"a\"".to_owned(),
        TestOutcome::Exhausted(Limit::Reductions),
    );
    let memory = (
        "@tests.math.\"b\"".to_owned(),
        TestOutcome::Exhausted(Limit::Memory),
    );
    let again = (
        "@tests.math.\"c\"".to_owned(),
        TestOutcome::Exhausted(Limit::Reductions),
    );
    let (code, output) = rendered(
        OutputFormat::Json,
        SuiteResult::OperationalFailure,
        vec![memory.clone(), worked.clone(), again],
        Vec::new(),
    );
    assert_eq!(code, 3, "{output}");
    let document: Value = serde_json::from_str(&output).expect("one JSON value");
    vibra_schema::validate_command_result(&document).expect("the envelope validates");
    assert_eq!(document["status"], "unknown");
    assert_eq!(
        document["limits"]["reached"],
        json!(["memory", "testReductions"])
    );
    assert_eq!(document["limits"]["complete"], false);
    let tests = &document["payload"]["tests"];
    assert_eq!(tests[0]["diagnostics"], json!(["@runtime.memoryExhausted"]));
    assert_eq!(tests[1]["result"], "@test.exhausted");
    assert_eq!(tests[1]["status"], "unknown");
    assert_eq!(tests[1]["diagnostics"], json!(["@tool.limitExceeded"]));
    assert_eq!(tests[2]["diagnostics"], json!(["@tool.limitExceeded"]));
    // A diagnostic appears once in the envelope.
    let codes = document["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .map(|diagnostic| diagnostic["code"].clone())
        .collect::<Vec<_>>();
    assert_eq!(codes, ["@runtime.memoryExhausted", "@tool.limitExceeded"]);
    let limit = &document["diagnostics"][1];
    assert_eq!(limit["primarySpan"]["sourceId"], Value::Null);
    assert_eq!(
        (&limit["primarySpan"]["start"], &limit["primarySpan"]["end"]),
        (&json!(0), &json!(0))
    );
    assert_eq!(
        item_limits(&[worked, memory]),
        ["testReductions", "memory"],
        "the order of reaching"
    );
}
