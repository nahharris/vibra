//! The output bound of every JSON envelope (`docs/spec/05-tooling.md`,
//! "Versioned envelope and results"; Q28, Q58): an envelope that would
//! exceed `outputBytes` is replaced by its exhausted envelope, which is
//! schema-valid and small, and no truncated JSON is ever written.

use serde_json::{Value, json};
use vibra_cli::args::OutputFormat;
use vibra_cli::render::{OUTPUT_LIMIT, Response, emit, fits};
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_schema::{
    ApprovePayload, CandidateApproval, CandidateState, CheckPayload, CommandOutcome,
    Envelope, FmtPayload, HelpPayload, Limits, LintPayload, Payload, QueryIdentity,
    ReferenceFormat, ReferencePayload, RunPayload, StartupRecordDocument,
    StartupStatus, Status, TestPayload, validate_command_result,
};

/// 17 MiB: more than the bound.
const OVER: usize = 17 * 1024 * 1024;

/// The exhausted forms are at most this long.
const SMALL: usize = 4 * 1024;

/// The longest fixed revision: a full digest.
fn revision() -> String {
    format!("sha256:{}", "f".repeat(64))
}

/// An `approve` preview with no binding.
fn approve_payload() -> ApprovePayload {
    ApprovePayload {
        target: "@app".to_owned(),
        entry: QueryIdentity {
            kind: "@proc".to_owned(),
            canonical: revision(),
        },
        claim: revision(),
        bindings: Vec::new(),
        design_limits: ["@authorityFollowsOpenedDirectory", "@hardLinkReplaceDenied"]
            .map(|atom| vibra_schema::DesignLimitDocument {
                atom: atom.to_owned(),
                sentence: "s".to_owned(),
            })
            .to_vec(),
        code_under_repair: vec!["@app".to_owned()],
        previous: None,
        approval: CandidateApproval {
            state: CandidateState::None,
            identity: revision(),
        },
        written: false,
        durable: false,
        path: None,
    }
}

/// What `emit` wrote for `response` in JSON format: its exit code, the
/// document's length, and the document, checked to be one line that
/// validates.
fn emitted(response: &Response) -> (i32, usize, Value) {
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let code = emit(response, &mut stdout, &mut stderr, &|envelope| {
        envelope.to_validated_json()
    });
    let text = String::from_utf8(stdout).expect("UTF-8");
    let body = text.strip_suffix('\n').expect("one final newline");
    assert!(!body.contains('\n'), "one line");
    let value: Value = serde_json::from_str(body).expect("one JSON value");
    validate_command_result(&value).expect("the document validates");
    (code, text.len(), value)
}

/// The envelope fields every exhausted envelope shares.
fn assert_exhausted(document: &Value) {
    assert_eq!(document["status"], "unknown");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(
        document["diagnostics"].as_array().map(Vec::len),
        Some(1),
        "one diagnostic"
    );
    assert_eq!(document["diagnostics"][0]["code"], "@tool.limitExceeded");
    assert_eq!(
        document["diagnostics"][0]["primarySpan"]["sourceId"],
        Value::Null
    );
    assert_eq!(document["limits"]["reached"], json!(["outputBytes"]));
    assert_eq!(document["limits"]["complete"], false);
    assert_eq!(document["approvals"], json!([]));
}

fn fmt_payload(text: String) -> Payload {
    Payload::Fmt(FmtPayload {
        path: "src/app/main.vib".to_owned(),
        changed: true,
        written: false,
        durable: false,
        text: Some(text),
        voids: Vec::new(),
        complete: true,
    })
}

/// `ATK-output-bound-oversized-scalar`: a `fmt` preview whose text is
/// 17 MiB is the exhausted envelope, `text: null` and `written: false`,
/// and the document written is under the bound. Without the bound the
/// whole text is written.
#[test]
fn atk_output_bound_oversized_scalar() {
    let mut response = Response::new(
        OutputFormat::Json,
        "fmt",
        CommandOutcome::Ok,
        fmt_payload("x".repeat(OVER)),
    );
    response.workspace_revision = Some(revision());
    let (code, length, document) = emitted(&response);
    assert_eq!(code, 1);
    assert!(length < SMALL, "{length} bytes");
    assert_exhausted(&document);
    assert_eq!(document["workspaceRevision"], json!(revision()));
    assert_eq!(document["payload"]["text"], Value::Null);
    assert_eq!(document["payload"]["written"], false);
    assert_eq!(document["payload"]["path"], "src/app/main.vib");
}

/// `ATK-output-bound-oversized-item`: one diagnostic of `check` whose
/// message is 17 MiB: the diagnostics are the one `@tool.limitExceeded`,
/// and the obligations are empty.
#[test]
fn atk_output_bound_oversized_item() {
    let mut response = Response::new(
        OutputFormat::Json,
        "check",
        CommandOutcome::Diagnostics,
        Payload::Check(CheckPayload {
            accepted: false,
            obligations: Vec::new(),
        }),
    );
    response.workspace_revision = Some(revision());
    response.diagnostics.push(Diagnostic::new(
        DiagnosticCode::TypeMismatch,
        ByteSpan::empty_at(0),
        "m".repeat(OVER),
    ));
    let (code, length, document) = emitted(&response);
    assert_eq!(code, 1);
    assert!(length < SMALL, "{length} bytes");
    assert_exhausted(&document);
    assert_eq!(
        document["payload"],
        json!({"accepted": false, "obligations": []})
    );
}

/// Exhausted forms fit (Q28): every payload variant, under its command and
/// the full revision, made to exceed the bound by one oversized diagnostic,
/// is emitted as its exhausted envelope, under 4 KiB, and it validates.
#[test]
fn every_exhausted_form_fits_and_validates() {
    let run = RunPayload {
        target: "@app".to_owned(),
        program_result: Some("0i32".to_owned()),
        application_code: Some(0),
        stdout: "out".to_owned(),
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
    let payloads = [
        ("project inspect", Payload::Empty {}),
        (
            "help",
            Payload::Help(HelpPayload {
                usage: "usage: vibra".to_owned(),
                capabilities: Vec::new(),
            }),
        ),
        ("fmt", fmt_payload("text".to_owned())),
        (
            "check",
            Payload::Check(CheckPayload {
                accepted: true,
                obligations: Vec::new(),
            }),
        ),
        (
            "test",
            Payload::Test(TestPayload {
                selected: 0,
                passed: 0,
                failed: 0,
                tests: Vec::new(),
                approvals: Vec::new(),
            }),
        ),
        ("run", Payload::Run(Box::new(run))),
        ("build", Payload::Build(Box::default())),
        ("query", Payload::Query(Box::default())),
        ("eval", Payload::Eval(Box::default())),
        ("edit imports", Payload::Edit(Box::default())),
        ("approve", Payload::Approve(Box::new(approve_payload()))),
        (
            "lint",
            Payload::Lint(Box::new(LintPayload {
                accepted: true,
                ..LintPayload::default()
            })),
        ),
        (
            "reference",
            Payload::Reference(Box::new(ReferencePayload {
                kind: "schemas".to_owned(),
                format: ReferenceFormat::Json,
                text: "{}\n".repeat(1024),
            })),
        ),
    ];
    for (command, payload) in payloads {
        let mut response =
            Response::new(OutputFormat::Json, command, CommandOutcome::Ok, payload);
        // `reference` takes no snapshot, so its envelope never has a revision.
        response.workspace_revision = (command != "reference").then(revision);
        response.diagnostics.push(Diagnostic::new(
            DiagnosticCode::TypeMismatch,
            ByteSpan::empty_at(0),
            "m".repeat(OVER),
        ));
        let (code, length, document) = emitted(&response);
        assert_eq!(code, 1, "{command}");
        assert!(length < SMALL, "{command}: {length} bytes");
        assert_exhausted(&document);
        assert_eq!(document["command"], command);
    }
}

/// Q58: `fits` says whether an envelope renders under the bound without
/// writing it anywhere: 15 MiB fits and 17 MiB does not.
#[test]
fn fits_measures_without_writing() {
    let envelope = |bytes: usize| {
        let mut envelope = Envelope::new(
            "0.0.2",
            "fmt",
            Status::Passed,
            CommandOutcome::Ok,
            Limits {
                profile: "m1Default".to_owned(),
                reached: Vec::new(),
                complete: true,
            },
        );
        envelope.payload = fmt_payload("x".repeat(bytes));
        envelope
    };
    assert!(fits(&envelope(15 * 1024 * 1024)));
    assert!(!fits(&envelope(OVER)));
    let limit = usize::try_from(OUTPUT_LIMIT).expect("16 MiB");
    let probe = serde_json::to_string(&envelope(0))
        .expect("serializes")
        .len();
    // The document and its newline exactly at the bound fit; one byte more
    // does not.
    assert!(fits(&envelope(limit - probe - 1)));
    assert!(!fits(&envelope(limit - probe)));
}

/// A real `fmt` preview whose formatted text exceeds the bound: 3,000
/// nested blocks lay out to more than 16 MiB of JSON, and the command
/// answers the exhausted envelope, exit 1, with the path it was given.
#[test]
fn a_formatted_module_past_the_bound_is_exhausted() {
    let module = format!(
        "let x: I32 = {}1i32{}\n",
        "block ".repeat(100_000),
        " endblock".repeat(100_000)
    );
    let tree = crate::support::TempDir::project(
        "output-bound-fmt",
        crate::support::LIBRARY,
        &[("src/app/main.vib", &module)],
    );
    let (code, document) = crate::support::envelope_in(
        tree.path(),
        &["--format", "json", "fmt", "src/app/main.vib"],
    );
    assert_eq!(code, 1);
    assert_exhausted(&document);
    assert_eq!(document["payload"]["path"], "src/app/main.vib");
    assert_eq!(document["payload"]["text"], Value::Null);
    assert_eq!(document["payload"]["written"], false);
    assert!(serde_json::to_string(&document).expect("serializes").len() < SMALL);
}
