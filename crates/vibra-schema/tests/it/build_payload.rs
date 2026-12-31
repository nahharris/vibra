//! The `build` payload and its relations to the result.
//!
//! `docs/spec/05-tooling.md`, "Command payloads", "Build results", and
//! "Build publication". The manifest text of these fixtures is a stand-in
//! that has the shape the schema can state, the compact text of one record
//! whose format is `@build.v3`; the record's own fields and vectors belong to
//! `docs/spec/04-programs-and-packages.md`, "Build products".

use serde_json::{Value, json};
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, LineIndex};
use vibra_schema::{
    BUILD_SCHEMA_ID, BuildPayload, CommandOutcome, DiagnosticDocument, Envelope,
    Limits, Payload, Status, validate_against, validate_command_result,
};

const WINDOWS: &str = "x86_64-pc-windows-msvc";
const LINUX: &str = "x86_64-unknown-linux-gnu";
const MACOS: &str = "aarch64-apple-darwin";

/// The six fields of the payload, in order.
const FIELDS: [&str; 6] = [
    "target",
    "triple",
    "executable",
    "manifest",
    "semanticIdentity",
    "artifactIdentity",
];

/// The four output fields.
const OUTPUTS: [&str; 4] = [
    "executable",
    "manifest",
    "semanticIdentity",
    "artifactIdentity",
];

fn digest(digit: &str) -> String {
    format!("sha256:{}", digit.repeat(64))
}

fn slot() -> String {
    "a".repeat(64)
}

fn generation() -> String {
    format!("g{}", "0123456789abcdef".repeat(2))
}

fn executable(triple: &str) -> String {
    let name = if triple == WINDOWS {
        "program.exe"
    } else {
        "program"
    };
    format!(".vibra-build/{}/{}/{name}", slot(), generation())
}

fn manifest(triple: &str) -> String {
    format!("{{format = @build.v3 target = @hello triple = \"{triple}\"}}")
}

/// The payload of a successful build of `@hello` for `triple`.
fn built(triple: &str) -> BuildPayload {
    BuildPayload {
        target: "@hello".to_owned(),
        triple: triple.to_owned(),
        executable: Some(executable(triple)),
        manifest: Some(manifest(triple)),
        semantic_identity: Some(digest("1")),
        artifact_identity: Some(digest("2")),
    }
}

fn not_built() -> BuildPayload {
    BuildPayload::not_built("@hello", WINDOWS)
}

fn diagnostic(code: DiagnosticCode) -> DiagnosticDocument {
    if code != DiagnosticCode::TypeMismatch && code != DiagnosticCode::StyleCasing {
        let fault = Diagnostic::new(code, ByteSpan::empty_at(0), "a fault");
        return DiagnosticDocument::render(&fault, &LineIndex::new("")).expect("fault");
    }
    let diagnostic = Diagnostic::new(code, ByteSpan::new(0, 1), "a fault")
        .with_source_id("src/hello/main.vib");
    DiagnosticDocument::render(&diagnostic, &LineIndex::new("x")).expect("renders")
}

fn limit_exceeded() -> DiagnosticDocument {
    let diagnostic = Diagnostic::new(
        DiagnosticCode::ToolLimitExceeded,
        ByteSpan::empty_at(0),
        "the envelope would exceed `outputBytes`",
    );
    DiagnosticDocument::render(&diagnostic, &LineIndex::new("")).expect("renders")
}

/// A `build` envelope with no revision, no diagnostic, and the empty
/// payload, its status the one the result fixes.
fn bare(result: CommandOutcome) -> Envelope {
    let status = match result {
        CommandOutcome::Ok => Status::Passed,
        CommandOutcome::Diagnostics => Status::Refuted,
        CommandOutcome::Unavailable => Status::Unsupported,
        _ => Status::Unknown,
    };
    Envelope::new(
        "0.0.3",
        "build",
        status,
        result,
        Limits {
            profile: "m1Default".to_owned(),
            reached: Vec::new(),
            complete: true,
        },
    )
}

/// The envelope of a build that selected its target: the revision of its
/// snapshot, the diagnostic its result needs, and `payload`.
fn selected(result: CommandOutcome, payload: Payload) -> Envelope {
    let mut envelope = bare(result);
    envelope.workspace_revision = Some(digest("0"));
    let code = match result {
        CommandOutcome::Diagnostics => Some(DiagnosticCode::TypeMismatch),
        CommandOutcome::OperationalFailure => Some(DiagnosticCode::ToolLinkFailed),
        CommandOutcome::Trap => Some(DiagnosticCode::RuntimeInvalidCheckedProgram),
        CommandOutcome::Unavailable => Some(DiagnosticCode::ToolUnavailable),
        _ => None,
    };
    envelope.diagnostics.extend(code.map(diagnostic));
    envelope.payload = payload;
    envelope
}

fn value(envelope: &Envelope) -> Value {
    serde_json::to_value(envelope).expect("serializes")
}

fn build(result: CommandOutcome, payload: BuildPayload) -> Value {
    value(&selected(result, Payload::Build(Box::new(payload))))
}

/// The successful Windows build, the fixture every mutation starts from.
fn success() -> Value {
    build(CommandOutcome::Ok, built(WINDOWS))
}

fn accepted(document: &Value, why: &str) {
    validate_command_result(document)
        .unwrap_or_else(|violation| panic!("{why}: {violation}"));
}

fn rejected(document: &Value, why: &str) {
    assert!(validate_command_result(document).is_err(), "{why}");
}

/// The successful build with one payload field replaced.
fn with_field(field: &str, replacement: Value) -> Value {
    let mut document = success();
    document["payload"][field] = replacement;
    document
}

/// The three failures of a selected build.
const FAILURES: [CommandOutcome; 3] = [
    CommandOutcome::Diagnostics,
    CommandOutcome::OperationalFailure,
    CommandOutcome::Trap,
];

#[test]
fn the_build_payload_has_exactly_the_six_fields_in_order() {
    let json = serde_json::to_string(&built(WINDOWS)).expect("serializes");
    let mut at = 0;
    for key in FIELDS {
        let found = json[at..].find(&format!("\"{key}\":")).expect(key);
        at += found;
    }
    let document = serde_json::to_value(built(WINDOWS)).expect("serializes");
    assert_eq!(
        document,
        json!({
            "target": "@hello",
            "triple": WINDOWS,
            "executable": executable(WINDOWS),
            "manifest": manifest(WINDOWS),
            "semanticIdentity": digest("1"),
            "artifactIdentity": digest("2")
        })
    );
    assert_eq!(document.as_object().expect("object").len(), FIELDS.len());
    validate_against(BUILD_SCHEMA_ID, &document).expect("the built payload");
    let failed = serde_json::to_value(not_built()).expect("serializes");
    assert_eq!(
        failed,
        json!({
            "target": "@hello",
            "triple": WINDOWS,
            "executable": null,
            "manifest": null,
            "semanticIdentity": null,
            "artifactIdentity": null
        })
    );
    validate_against(BUILD_SCHEMA_ID, &failed).expect("the failed payload");
    let exhausted = serde_json::to_value(BuildPayload::default()).expect("serializes");
    validate_against(BUILD_SCHEMA_ID, &exhausted).expect("the exhausted payload");
    assert!(
        validate_against(BUILD_SCHEMA_ID, &json!({})).is_err(),
        "the empty payload is no build payload"
    );
}

#[test]
fn a_successful_build_of_each_supported_triple_validates() {
    for triple in [WINDOWS, LINUX, MACOS] {
        let document = build(CommandOutcome::Ok, built(triple));
        accepted(&document, triple);
        assert_eq!(document["status"], "passed");
        assert_eq!(document["workspaceRevision"], json!(digest("0")));
    }
    let mut warned =
        selected(CommandOutcome::Ok, Payload::Build(Box::new(built(WINDOWS))));
    warned
        .diagnostics
        .push(diagnostic(DiagnosticCode::StyleCasing));
    accepted(&value(&warned), "the diagnostics of the check are kept");
    for triple in [
        "bogus",
        "x86_64-unknown-linux-musl",
        "x86_64-pc-windows-gnu",
    ] {
        let mut unsupported = built(LINUX);
        unsupported.triple = triple.to_owned();
        rejected(
            &build(CommandOutcome::Ok, unsupported),
            "a successful build names a supported triple",
        );
    }
}

#[test]
fn every_selected_failure_states_no_output() {
    for result in FAILURES {
        accepted(&build(result, not_built()), result.as_atom());
        for triple in ["bogus", "plataforma-ñ", "x86_64-unknown-linux-musl"] {
            accepted(
                &build(result, BuildPayload::not_built("@hello", triple)),
                "a failed build keeps the triple as it was requested",
            );
        }
        rejected(
            &build(result, built(WINDOWS)),
            "a failed build states no generation",
        );
        for field in OUTPUTS {
            let mut partial = build(result, not_built());
            partial["payload"][field] = success()["payload"][field].clone();
            rejected(&partial, field);
        }
    }
    rejected(
        &build(CommandOutcome::Ok, not_built()),
        "a successful build states its generation",
    );
    for field in OUTPUTS {
        rejected(&with_field(field, Value::Null), field);
    }
    accepted(&success(), "the unmodified fixture");
}

#[test]
fn a_selected_failure_carries_its_diagnostics() {
    for result in [
        CommandOutcome::Diagnostics,
        CommandOutcome::OperationalFailure,
    ] {
        let mut silent = build(result, not_built());
        silent["diagnostics"] = json!([]);
        rejected(&silent, result.as_atom());
    }
    let mut unknown = build(CommandOutcome::Diagnostics, not_built());
    unknown["status"] = json!("unknown");
    accepted(&unknown, "a limit or an unproved obligation leaves it open");
}

#[test]
fn a_native_size_limit_keeps_the_selection_until_output_exhaustion() {
    let mut failed = bare(CommandOutcome::Diagnostics);
    failed.workspace_revision = Some(digest("0"));
    failed.payload = Payload::Build(Box::new(not_built()));
    failed.status = Status::Unknown;
    failed.limits.complete = false;
    failed.limits.reached.push("nativeBuildSize".to_owned());
    let warning = diagnostic(DiagnosticCode::StyleCasing);
    let limit = diagnostic(DiagnosticCode::ToolLimitExceeded);
    failed.diagnostics = vec![warning, limit];
    let good = failed.to_validated_value().expect("native size limit");
    assert_eq!(good["payload"]["target"], "@hello");
    assert_eq!(good["payload"]["triple"], WINDOWS);
    let mut wrong = good.clone();
    wrong["limits"]["complete"] = json!(true);
    rejected(&wrong, "a complete observation");
    wrong = good.clone();
    wrong["status"] = json!("refuted");
    rejected(&wrong, "a refutation");
    wrong = good.clone();
    wrong["diagnostics"][1]["primarySpan"]["sourceId"] = json!("src/main.vib");
    rejected(&wrong, "a source location");
    wrong = good.clone();
    wrong["diagnostics"] = json!([good["diagnostics"][0]]);
    rejected(&wrong, "a warning alone");
    accepted(&good, "the restored size limit");

    let over = failed.exhausted("outputBytes", limit_exceeded());
    let both = over.to_validated_value().expect("both limits");
    let reached = json!(["nativeBuildSize", "outputBytes"]);
    assert_eq!(both["limits"]["reached"], reached);
    assert_eq!(both["payload"]["target"], "");
    assert_eq!(both["payload"]["triple"], "");
    let mut missing = both.clone();
    missing["diagnostics"] = json!([both["diagnostics"][0]]);
    rejected(&missing, "two limits need two diagnostics");
    accepted(&both, "the restored exhausted response");
}

#[test]
fn driver_refusals_are_single_errors_without_a_location() {
    let outcome = CommandOutcome::OperationalFailure;
    for code in [
        DiagnosticCode::ToolUnsupportedTarget,
        DiagnosticCode::ToolMissingLinkTool,
        DiagnosticCode::ToolMissingSdk,
        DiagnosticCode::ToolIncompatibleToolchain,
        DiagnosticCode::ToolLinkFailed,
        DiagnosticCode::ToolBuildFileFailed,
        DiagnosticCode::ToolIncompatibleArtifact,
    ] {
        let mut good = build(outcome, not_built());
        let warning = diagnostic(DiagnosticCode::StyleCasing);
        let refusal = diagnostic(code);
        good["diagnostics"] = json!([warning, refusal]);
        accepted(&good, "a warning followed by the first driver error");
        for (field, wrong) in [
            ("sourceId", json!("src/hello/main.vib")),
            ("start", json!(1)),
            ("end", json!(1)),
            ("startPosition", json!({"line": 1, "column": 2})),
            ("endPosition", json!({"line": 2, "column": 1})),
        ] {
            let mut changed = good.clone();
            changed["diagnostics"][1]["primarySpan"][field] = wrong;
            rejected(&changed, field);
        }
        let mut doubled = good.clone();
        doubled["diagnostics"] = json!([refusal, refusal]);
        rejected(&doubled, "a second driver refusal");
        let mut wrong = success();
        wrong["diagnostics"] = json!([refusal]);
        rejected(&wrong, "success after a driver error");
        accepted(&good, "the restored diagnostic");
    }
}

#[test]
fn a_successful_build_passes_and_names_its_snapshot() {
    for status in ["refuted", "unknown", "unsupported"] {
        let mut document = success();
        document["status"] = json!(status);
        rejected(&document, status);
    }
    let mut no_revision = success();
    no_revision["workspaceRevision"] = Value::Null;
    rejected(&no_revision, "a successful build names its snapshot");
    rejected(
        &value(&bare(CommandOutcome::Ok)),
        "no build succeeds with nothing selected",
    );
    rejected(
        &value(&selected(CommandOutcome::Ok, Payload::Empty {})),
        "a successful build carries its payload",
    );
}

#[test]
fn build_never_answers_a_program_or_a_test_failure() {
    for result in [CommandOutcome::ProgramFailed, CommandOutcome::TestFailed] {
        rejected(&build(result, built(WINDOWS)), result.as_atom());
        rejected(&build(result, not_built()), result.as_atom());
        rejected(
            &value(&selected(result, Payload::Empty {})),
            result.as_atom(),
        );
        rejected(&value(&bare(result)), result.as_atom());
    }
}

/// The envelope the tool answers today, `@command.unavailable` with the
/// empty payload, stays valid, with a revision or without one; and so does
/// every ending that selected no binary.
#[test]
fn a_build_that_selected_nothing_keeps_the_empty_payload() {
    let mut unavailable = bare(CommandOutcome::Unavailable);
    unavailable
        .diagnostics
        .push(diagnostic(DiagnosticCode::ToolUnavailable));
    accepted(&value(&unavailable), "the unsupported command");
    accepted(
        &value(&selected(CommandOutcome::Unavailable, Payload::Empty {})),
        "the unsupported command after a snapshot",
    );
    rejected(
        &build(CommandOutcome::Unavailable, not_built()),
        "an unavailable build states no build payload",
    );
    rejected(
        &build(CommandOutcome::Unavailable, built(WINDOWS)),
        "an unavailable build states no generation",
    );

    let invalid = bare(CommandOutcome::InvalidInput);
    accepted(&value(&invalid), "invalid input");
    let mut named = invalid;
    named.payload = Payload::Build(Box::new(not_built()));
    rejected(&value(&named), "invalid input selected no binary");

    let mut uncaptured = bare(CommandOutcome::Diagnostics);
    uncaptured
        .diagnostics
        .push(diagnostic(DiagnosticCode::ProjectNotFound));
    accepted(&value(&uncaptured), "a project not captured");
    let mut exhausted = uncaptured.exhausted("outputBytes", limit_exceeded());
    accepted(&value(&exhausted), "an empty payload stays empty");
    exhausted.payload = Payload::Build(Box::default());
    rejected(&value(&exhausted), "nothing was selected");
    uncaptured.payload = Payload::Build(Box::new(not_built()));
    rejected(
        &value(&uncaptured),
        "a build with no revision selected none",
    );

    let mut busy = bare(CommandOutcome::OperationalFailure);
    busy.diagnostics
        .push(diagnostic(DiagnosticCode::ProjectBusy));
    accepted(&value(&busy), "a refused hold");
    busy.payload = Payload::Build(Box::new(not_built()));
    rejected(&value(&busy), "a refused hold read nothing");

    let mut approved = value(&unavailable);
    approved["approvals"] = json!([{
        "target": "@hello",
        "identity": digest("3"),
        "state": "@current",
        "causes": []
    }]);
    rejected(&approved, "a build with no revision lists no approval");
    let mut kept = success();
    kept["approvals"] = approved["approvals"].clone();
    accepted(&kept, "a selected build keeps the approval facts");
}

#[test]
fn a_selected_build_carries_its_payload_and_only_the_tools_own_trap_may_not() {
    for result in [
        CommandOutcome::Diagnostics,
        CommandOutcome::OperationalFailure,
    ] {
        rejected(
            &value(&selected(result, Payload::Empty {})),
            result.as_atom(),
        );
    }
    let mut fallback = selected(CommandOutcome::Trap, Payload::Empty {});
    fallback.diagnostics.clear();
    accepted(&value(&fallback), "the tool's own trap");
    let mut missing = selected(CommandOutcome::Trap, Payload::Empty {});
    rejected(&value(&missing), "a checked-program trap has a payload");
    missing.payload = Payload::Build(Box::new(not_built()));
    accepted(&value(&missing), "the restored failure payload");
    let mut other = success();
    other["payload"] = json!({"accepted": true});
    rejected(&other, "another command's payload");
}

#[test]
fn the_executable_is_the_generation_path_its_triple_names() {
    let slot = slot();
    let generation = generation();
    for (triple, name) in [(WINDOWS, "program"), (LINUX, "program.exe")] {
        let mut wrong = built(triple);
        wrong.executable = Some(format!(".vibra-build/{slot}/{generation}/{name}"));
        rejected(&build(CommandOutcome::Ok, wrong), triple);
    }
    let paths = [
        format!("/.vibra-build/{slot}/{generation}/program.exe"),
        format!("./.vibra-build/{slot}/{generation}/program.exe"),
        format!("C:/project/.vibra-build/{slot}/{generation}/program.exe"),
        format!(".vibra-build\\{slot}\\{generation}\\program.exe"),
        format!(".vibra/{slot}/{generation}/program.exe"),
        format!(".vibra-build/{}/{generation}/program.exe", "A".repeat(64)),
        format!(".vibra-build/{}/{generation}/program.exe", "a".repeat(63)),
        format!(".vibra-build/{}/{generation}/program.exe", "a".repeat(65)),
        format!(".vibra-build/{slot}/{}/program.exe", "0".repeat(32)),
        format!(".vibra-build/{slot}/g{}/program.exe", "0".repeat(31)),
        format!(".vibra-build/{slot}/g{}/program.exe", "0".repeat(33)),
        format!(".vibra-build/{slot}/g{}/program.exe", "F".repeat(32)),
        format!(".vibra-build/{slot}/program.exe"),
        format!(".vibra-build/{slot}/{generation}/bin/program.exe"),
        format!(".vibra-build/{slot}/{generation}/../{generation}/program.exe"),
        format!(".vibra-build/{slot}/{generation}/hello.exe"),
        format!(".vibra-build/{slot}/{generation}/program.build.vibon"),
        format!(".vibra-build/{slot}/{generation}/program.exe/"),
        format!(".vibra-build/{slot}/{generation}/program.exe\n"),
        format!(".vibra-build/{slot}/{generation}/"),
        String::new(),
    ];
    for path in paths {
        rejected(&with_field("executable", json!(path)), &path);
    }
    accepted(&success(), "the unmodified fixture");
}

#[test]
fn the_manifest_is_the_compact_text_of_a_build_v3_record() {
    let good = manifest(WINDOWS);
    let texts = [
        good.replace("@build.v3", "@build.v2"),
        good.replace("@build.v3", "@build.v4"),
        good.replace("@build.v3", "@buildIdentity.v2"),
        format!("{good}\n"),
        format!("{good}\r\n"),
        format!(" {good}"),
        good.replace(" target =", "\n  target ="),
        "{\n  format = @build.v3\n  target = @hello\n}\n".to_owned(),
        good.replace("{format =", "{ format ="),
        good.replace("{format = @build.v3", "{target = @hello format = @build.v3"),
        good.trim_end_matches('}').to_owned(),
        "{format = @build.v3}".to_owned(),
        "@build.v3".to_owned(),
        String::new(),
    ];
    for text in texts {
        rejected(&with_field("manifest", json!(text)), &text);
    }
    rejected(&with_field("manifest", json!({})), "a record is no text");
    rejected(&with_field("manifest", json!(3)), "a number is no text");
    accepted(&success(), "the unmodified fixture");
}

#[test]
fn the_identities_are_lower_case_sha256_digests() {
    let digests = [
        format!("sha256:{}", "A".repeat(64)),
        format!("sha256:{}", "1".repeat(63)),
        format!("sha256:{}", "1".repeat(65)),
        format!("sha512:{}", "1".repeat(64)),
        "1".repeat(64),
        format!("sha256:{}", "g".repeat(64)),
        String::new(),
    ];
    for field in ["semanticIdentity", "artifactIdentity"] {
        for text in &digests {
            rejected(&with_field(field, json!(text)), text);
        }
    }
    accepted(&success(), "the unmodified fixture");
}

/// 04 "Project documents": a target's name is a one-part atom whose part is
/// a word, an ASCII letter and then ASCII letters and digits (01
/// "Identifiers", "Atoms").
#[test]
fn the_target_is_a_one_part_word_atom() {
    for target in ["@h", "@helloWorld2", "@Hello"] {
        accepted(&with_field("target", json!(target)), target);
    }
    for target in [
        "hello",
        "@",
        "@hello.world",
        "@my-app",
        "@my_app",
        "@1app",
        "@\"hello\"",
        "@(1)",
        "@héllo",
        "@hello ",
        "@@hello",
    ] {
        rejected(&with_field("target", json!(target)), target);
        let mut failed = build(CommandOutcome::Diagnostics, not_built());
        failed["payload"]["target"] = json!(target);
        rejected(&failed, target);
    }
}

#[test]
fn the_payload_is_closed_and_every_field_is_required() {
    for base in [success(), build(CommandOutcome::Diagnostics, not_built())] {
        accepted(&base, "the fixture");
        let mut extra = base.clone();
        extra["payload"]["generation"] = json!(generation());
        rejected(&extra, "an unknown field");
        for field in FIELDS {
            let mut missing = base.clone();
            missing["payload"]
                .as_object_mut()
                .expect("object")
                .remove(field);
            rejected(&missing, field);
            let mut number = base.clone();
            number["payload"][field] = json!(1);
            rejected(&number, field);
        }
        for field in ["target", "triple"] {
            let mut null = base.clone();
            null["payload"][field] = Value::Null;
            rejected(&null, field);
        }
        accepted(&base, "the unmodified fixture");
    }
}

#[test]
fn a_build_of_another_major_is_rejected() {
    for version in [1, 3] {
        let mut document = success();
        document["schemaVersion"] = json!(version);
        rejected(&document, "the envelope's major is 2");
    }
}

/// 05 "Build results": the exhausted build payload has empty strings for
/// `target` and `triple` and four nulls, under the greater of the build's
/// result and `@command.diagnostics`, with the revision kept.
#[test]
fn the_exhausted_build_names_nothing_and_states_no_output() {
    let nothing = json!({
        "target": "",
        "triple": "",
        "executable": null,
        "manifest": null,
        "semanticIdentity": null,
        "artifactIdentity": null
    });
    let fitting =
        selected(CommandOutcome::Ok, Payload::Build(Box::new(built(WINDOWS))));
    let exhausted = fitting.exhausted("outputBytes", limit_exceeded());
    let document = exhausted.to_validated_value().expect("validates");
    assert_eq!(document["payload"], nothing);
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["status"], "unknown");
    assert_eq!(document["workspaceRevision"], json!(digest("0")));
    assert_eq!(document["limits"]["reached"], json!(["outputBytes"]));
    assert_eq!(document["limits"]["complete"], false);

    for result in [CommandOutcome::OperationalFailure, CommandOutcome::Trap] {
        let failed = selected(result, Payload::Build(Box::new(not_built())));
        let document = failed
            .exhausted("outputBytes", limit_exceeded())
            .to_validated_value()
            .expect("validates");
        assert_eq!(document["payload"], nothing);
        assert_eq!(
            document["result"],
            result.as_atom(),
            "a greater result stays"
        );
    }

    let mut named = document.clone();
    named["payload"]["target"] = json!("@hello");
    named["payload"]["triple"] = json!(WINDOWS);
    rejected(&named, "the exhausted payload names no target");
    for field in OUTPUTS {
        let mut stated = document.clone();
        stated["payload"][field] = success()["payload"][field].clone();
        rejected(&stated, field);
    }
    let mut success_past_the_bound = success();
    success_past_the_bound["limits"]["reached"] = json!(["outputBytes"]);
    success_past_the_bound["limits"]["complete"] = json!(false);
    rejected(
        &success_past_the_bound,
        "one byte over the bound is no successful build",
    );

    for (target, triple) in [("", WINDOWS), ("@hello", ""), ("", "")] {
        let mut unnamed = build(CommandOutcome::Diagnostics, not_built());
        unnamed["payload"]["target"] = json!(target);
        unnamed["payload"]["triple"] = json!(triple);
        rejected(&unnamed, "a build within its bound names both");
        let mut half = success();
        half["payload"]["target"] = json!(target);
        half["payload"]["triple"] = json!(triple);
        rejected(&half, "a successful build names both");
    }
}
