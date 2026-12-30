//! Every tool limit a command reaches is named in `limits.reached`
//! (`docs/spec/05-tooling.md`, "Limits"): the reduction limit of one
//! compile-time evaluation is `compileTimeReductions`, and the derivation
//! limit of the discharge of one obligation is `proofDerivations`; and the
//! reduction limit of one test item is `testReductions`. Each is reported
//! by `@tool.limitExceeded`, the outcome is unknown, and the observation
//! incomplete.

use std::fmt::Write as _;

use serde_json::{Value, json};

use crate::support::{BINARY, ENTRY, LIBRARY, TempDir, codes, envelope_in};

/// A test module that reaches `@app.main`.
const TESTS: &str = "use @std.assert enduse\n\nuse @app.main enduse\n\ntest \"t\" do assert.equal(1i32 1i32) endtest\n";

/// A constant construction of `Big` whose `where` predicate takes 2^30
/// calls to evaluate: past the reduction limit of one compile-time
/// evaluation.
fn reductions() -> String {
    let mut source = String::from(
        "type Big of I32 where fn takes {raw: I32} returns ok: Bool do return f30(raw) endfn endtype\n\
         fn f0 takes {x: I32} returns r: Bool do return Ordered.greater(x 0i32) endfn\n",
    );
    for level in 1..=30 {
        let below = level - 1;
        let _ = writeln!(
            source,
            "fn f{level} takes {{x: I32}} returns r: Bool do return Bool.and(f{below}(x) f{below}(x)) endfn"
        );
    }
    source.push_str(
        "fn big returns r: I32 do let b be Big(1i32) endlet return 0i32 endfn\n",
    );
    source
}

/// A call whose `requires` follows from a closure of 80 ordered facts:
/// past the derivation limit of the discharge of one obligation.
fn derivations() -> String {
    let parameters = (0..80)
        .map(|k| format!("a{k}: I32"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut body = String::new();
    for k in 0..79 {
        let _ = write!(body, "if Ordered.lessOrEqual(a{k} a{}) then ", k + 1);
    }
    body.push_str("return leReq(a0 a79)");
    body.push_str(&" endif".repeat(79));
    format!(
        "fn leReq takes {{a: I32 b: I32}} returns r: I32\n  requires Ordered.lessOrEqual(a b)\n  do return a\nendfn\n\
         fn f takes {{{parameters}}} returns r: I32\n  do\n    {body}\n    return 0i32\nendfn\n"
    )
}

/// Asserts that `value` reports `limit` alone, reached, by
/// `@tool.limitExceeded`, with the status `unknown`.
fn assert_reached(value: &Value, limit: &str) {
    assert!(
        codes(value).contains(&"@tool.limitExceeded".to_owned()),
        "{value}"
    );
    assert_eq!(value["status"], "unknown", "{value}");
    assert_eq!(value["limits"]["reached"], json!([limit]), "{value}");
    assert_eq!(value["limits"]["complete"], false, "{value}");
}

fn check(label: &str, module: &str) -> Value {
    let directory = TempDir::project(label, LIBRARY, &[("src/app/main.vib", module)]);
    envelope_in(directory.path(), &["--format", "json", "check"]).1
}

fn test(label: &str, module: &str) -> Value {
    let directory = TempDir::project(
        label,
        LIBRARY,
        &[("src/app/main.vib", module), ("tests/main.vib", TESTS)],
    );
    envelope_in(directory.path(), &["--format", "json", "test"]).1
}

fn run(label: &str, module: &str) -> Value {
    let directory = TempDir::project(
        label,
        BINARY,
        &[("src/app/main.vib", &format!("{ENTRY}{module}"))],
    );
    envelope_in(directory.path(), &["--format", "json", "run"]).1
}

#[test]
fn check_names_the_compile_time_reduction_limit() {
    assert_reached(
        &check("limit-check-reductions", &reductions()),
        "compileTimeReductions",
    );
}

#[test]
fn check_names_the_proof_derivation_limit() {
    assert_reached(
        &check("limit-check-derivations", &derivations()),
        "proofDerivations",
    );
}

#[test]
fn test_names_the_compile_time_reduction_limit() {
    assert_reached(
        &test("limit-test-reductions", &reductions()),
        "compileTimeReductions",
    );
}

#[test]
fn run_names_the_compile_time_reduction_limit() {
    assert_reached(
        &run("limit-run-reductions", &reductions()),
        "compileTimeReductions",
    );
}

/// A procedure that awaits itself in tail position without end, and a test
/// that awaits it: past the 100,000,000 reductions of one test item.
const SPINS: &str = "proc spin takes {n: U64} returns done: Void do\n  \
                     return await spin(U64.add(n 1u64))\nendproc\n\n\
                     test \"spins\" do\n  await spin(0u64)\nendtest\n";

/// The envelope of `vibra --format json test` over the test module
/// `tests/run.vib` holding the assert import and `body`.
fn test_items(label: &str, body: &str) -> Value {
    let module = format!("use @std.assert enduse\n\n{body}");
    let directory = TempDir::project(
        label,
        LIBRARY,
        &[
            (
                "src/app/main.vib",
                "fn answer returns r: I32 do return 42i32 endfn\n",
            ),
            ("tests/run.vib", &module),
        ],
    );
    envelope_in(directory.path(), &["--format", "json", "test"]).1
}

/// The probe of RQ-03 (step 27 review): a test whose item awaits about
/// 97,000 test-world operations, each one an event of its audit trace, so the
/// item reaches its work limit and its envelope passes the output bound.
const WALL: &str = "use @std.test.TestWorld enduse\n\nuse @std.time.WallClock enduse\n\n\
                    test \"wall\" takes {world: TestWorld} performs {TestWorld WallClock} do\n  \
                    let {wall = w} be await TestWorld.clocks(world) endlet\n  \
                    await wallOuter(w 450u64)\nendtest\n\n\
                    proc wallInner takes {g: WallClock k: U64} returns done: Void performs {WallClock} do\n  \
                    if Equatable.equal(k 0u64) then return void endif\n  \
                    let _ be await WallClock.read(g) endlet\n  \
                    return await wallInner(g U64.sub(k 1u64))\nendproc\n\n\
                    proc wallOuter takes {g: WallClock j: U64} returns done: Void performs {WallClock} do\n  \
                    if Equatable.equal(j 0u64) then return void endif\n  \
                    await wallInner(g 450u64)\n  \
                    return await wallOuter(g U64.sub(j 1u64))\nendproc\n";

/// RQ-03: the envelope that replaces one past the output bound keeps every
/// limit the run reached, `testReductions` before `outputBytes` in the order
/// of reaching, with one diagnostic for each, and the result the suite's
/// precedence gives: `@command.operationalFailure`, exit 3, as the human
/// format of the same run answers. The counts are kept.
#[test]
fn an_exhausted_envelope_keeps_every_limit_and_the_suite_result() {
    let module = format!("use @std.assert enduse\n\n{WALL}");
    let directory = TempDir::project(
        "limit-test-exhausted-envelope",
        LIBRARY,
        &[
            (
                "src/app/main.vib",
                "fn one returns r: I32 do return 1i32 endfn\n",
            ),
            ("tests/main.vib", &module),
        ],
    );
    let (code, value) = envelope_in(directory.path(), &["--format", "json", "test"]);
    assert_eq!(code, 3, "{value}");
    assert_eq!(value["result"], "@command.operationalFailure", "{value}");
    assert_eq!(value["status"], "unknown", "{value}");
    assert_eq!(
        value["limits"]["reached"],
        json!(["testReductions", "outputBytes"]),
        "{value}"
    );
    assert_eq!(value["limits"]["complete"], false, "{value}");
    assert_eq!(
        codes(&value),
        ["@tool.limitExceeded", "@tool.limitExceeded"],
        "{value}"
    );
    for diagnostic in value["diagnostics"].as_array().expect("diagnostics") {
        assert_eq!(diagnostic["primarySpan"]["sourceId"], Value::Null);
    }
    assert_eq!(
        (
            &value["payload"]["selected"],
            &value["payload"]["passed"],
            &value["payload"]["failed"]
        ),
        (&json!(1), &json!(0), &json!(1)),
        "{value}"
    );
    assert_eq!(value["payload"]["tests"], json!([]), "{value}");
    let human = crate::support::run_in(directory.path(), &["test"]);
    assert_eq!(human.code, code, "{}", human.stderr);
}

/// RQ-03, the rule beyond `test`: a `run` whose program returned a non-zero
/// code and whose captured output passes the bound keeps its result,
/// `@command.programFailed`, exit 6, in the exhausted envelope, which names
/// `outputBytes` alone and validates; the same run with a zero code is
/// `@command.diagnostics`, exit 1, Q28's form.
#[test]
fn an_exhausted_run_keeps_a_greater_result() {
    use vibra_cli::args::OutputFormat;
    use vibra_cli::render::{Response, emit};
    use vibra_schema::{
        CommandOutcome, Payload, RunPayload, StartupRecordDocument, StartupStatus,
    };
    for (result, code, exit) in [
        (CommandOutcome::ProgramFailed, 3, 6),
        (CommandOutcome::Ok, 0, 1),
    ] {
        let payload = RunPayload {
            target: "@app".to_owned(),
            program_result: Some(format!("{code}u8")),
            application_code: Some(code),
            stdout: "x".repeat(17 * 1024 * 1024),
            stderr: String::new(),
            audit_trace: Vec::new(),
            drivers: Vec::new(),
            policies: std::collections::BTreeMap::new(),
            startup: StartupRecordDocument {
                status: StartupStatus::Acquired,
                bindings: Vec::new(),
                audit_trace: Vec::new(),
                failure: None,
            },
            trap: None,
        };
        let mut response = Response::new(
            OutputFormat::Json,
            "run",
            result,
            Payload::Run(Box::new(payload)),
        );
        response.workspace_revision = Some(format!("sha256:{}", "f".repeat(64)));
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        let written = emit(&response, &mut stdout, &mut stderr, &|envelope| {
            envelope.to_validated_json()
        });
        let value =
            crate::support::single_document(&String::from_utf8(stdout).expect("UTF-8"));
        assert_eq!(written, exit, "{value}");
        let expected = if exit == 6 {
            "@command.programFailed"
        } else {
            "@command.diagnostics"
        };
        assert_eq!(value["result"], expected, "{value}");
        assert_eq!(value["status"], "unknown", "{value}");
        assert_eq!(
            value["limits"]["reached"],
            json!(["outputBytes"]),
            "{value}"
        );
        assert_eq!(codes(&value), ["@tool.limitExceeded"], "{value}");
        assert_eq!(value["payload"]["stdout"], "", "{value}");
    }
}

/// Rows `V2-PROJECT-test-reductions-limit` and "JSON: exhausted item": a
/// test whose body awaits a tail-recursive `proc` without end is
/// `@test.exhausted`, status `unknown`, with `@tool.limitExceeded`, which
/// has no location, attributed to it; the suite is an operational failure
/// that names `testReductions`.
#[test]
fn test_names_the_test_reduction_limit() {
    let value = test_items("limit-test-work", SPINS);
    assert_reached(&value, "testReductions");
    assert_eq!(value["result"], "@command.operationalFailure", "{value}");
    assert_eq!(codes(&value), ["@tool.limitExceeded"]);
    let span = &value["diagnostics"][0]["primarySpan"];
    assert_eq!(
        (&span["sourceId"], &span["start"], &span["end"]),
        (&Value::Null, &json!(0), &json!(0))
    );
    let item = &value["payload"]["tests"][0];
    assert_eq!(item["result"], "@test.exhausted");
    assert_eq!(item["diagnostics"], json!(["@tool.limitExceeded"]));
    assert_eq!(item["status"], "unknown");
    assert_eq!(
        (&item["failure"], &item["trap"]),
        (&Value::Null, &Value::Null)
    );
}
