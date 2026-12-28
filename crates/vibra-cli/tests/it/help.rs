//! `help`: the usage text, the support inventory, and its spellings.

use serde_json::json;

use crate::support::{envelope, run};

#[test]
fn help_json() {
    let (code, document) = envelope(&["--format", "json", "help"]);
    assert_eq!(code, 0);
    assert_eq!(document["schemaVersion"], 2);
    assert_eq!(document["command"], "help");
    assert_eq!(document["status"], "passed");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["workspaceRevision"], json!(null));
    assert_eq!(document["diagnostics"], json!([]));
    assert_eq!(
        document["limits"],
        json!({"profile": "m1Default", "reached": [], "complete": true})
    );
    let capabilities = document["payload"]["capabilities"]
        .as_array()
        .expect("capabilities");
    assert_eq!(capabilities.len(), 24);
    let supported = capabilities
        .iter()
        .filter(|capability| capability["supported"] == true)
        .map(|capability| capability["command"].as_str().expect("command"))
        .collect::<Vec<_>>();
    assert_eq!(
        supported,
        [
            "fmt",
            "check",
            "lint",
            "test",
            "run",
            "approve",
            "eval",
            "build",
            "query",
            "reference",
            "edit replace",
            "edit insert",
            "edit remove",
            "edit plan",
            "edit rename",
            "edit imports",
            "edit fix",
            "help"
        ]
    );
    assert!(
        document["payload"]["usage"]
            .as_str()
            .expect("usage")
            .contains("vibra [GLOBAL...] fmt PATH [--write]")
    );
}

#[test]
fn help_names_what_it_supports_and_nothing_else() {
    let (_, document) = envelope(&["--format", "json", "help"]);
    for capability in document["payload"]["capabilities"]
        .as_array()
        .expect("array")
    {
        if capability["supported"] == true {
            let (operations, profiles, schemas) = match capability["command"].as_str() {
                Some("help") => (
                    json!(["help"]),
                    json!(["toolingV2"]),
                    json!(["urn:vibra:schema:v2:commandResult"]),
                ),
                Some("fmt") => (
                    json!(["format"]),
                    json!(["toolingV2"]),
                    json!([
                        "urn:vibra:schema:v2:commandResult",
                        "urn:vibra:schema:v2:diagnostic"
                    ]),
                ),
                Some("check") => (
                    json!(["workspaceCheck"]),
                    json!(["staticV2"]),
                    json!([
                        "urn:vibra:schema:v2:commandResult",
                        "urn:vibra:schema:v2:diagnostic"
                    ]),
                ),
                Some("lint") => (
                    json!(["workspaceCheck", "edit"]),
                    json!(["staticV2", "toolingV2"]),
                    json!([
                        vibra_schema::COMMAND_RESULT_SCHEMA_ID,
                        vibra_schema::DIAGNOSTIC_SCHEMA_ID,
                        vibra_schema::EDIT_PLAN_SCHEMA_ID
                    ]),
                ),
                Some("test") => (
                    json!(["workspaceTest"]),
                    json!(["interpreterV2"]),
                    json!([
                        "urn:vibra:schema:v2:commandResult",
                        "urn:vibra:schema:v2:diagnostic"
                    ]),
                ),
                Some("run") => (
                    json!(["workspaceRun"]),
                    json!(["interpreterV2"]),
                    json!([
                        "urn:vibra:schema:v2:commandResult",
                        "urn:vibra:schema:v2:diagnostic"
                    ]),
                ),
                Some("build") => (
                    json!(["workspaceBuild"]),
                    json!(["nativeV1"]),
                    json!([
                        vibra_schema::COMMAND_RESULT_SCHEMA_ID,
                        vibra_schema::DIAGNOSTIC_SCHEMA_ID
                    ]),
                ),
                Some("eval") => (
                    json!(["eval"]),
                    json!(["interpreterV2"]),
                    json!([
                        "urn:vibra:schema:v2:commandResult",
                        "urn:vibra:schema:v2:diagnostic"
                    ]),
                ),
                Some("query") => (
                    json!(["query"]),
                    json!(["toolingV2"]),
                    json!([
                        "urn:vibra:schema:v2:commandResult",
                        "urn:vibra:schema:v2:diagnostic"
                    ]),
                ),
                Some("approve") => (
                    json!([]),
                    json!([]),
                    json!([
                        vibra_schema::COMMAND_RESULT_SCHEMA_ID,
                        vibra_schema::DIAGNOSTIC_SCHEMA_ID
                    ]),
                ),
                Some("reference") => (
                    json!(["reference"]),
                    json!(["toolingV2"]),
                    json!(["urn:vibra:schema:v2:commandResult"]),
                ),
                Some(
                    "edit replace" | "edit insert" | "edit remove" | "edit plan"
                    | "edit rename" | "edit imports" | "edit fix",
                ) => (
                    json!(["edit"]),
                    json!(["toolingV2"]),
                    json!([
                        vibra_schema::COMMAND_RESULT_SCHEMA_ID,
                        vibra_schema::DIAGNOSTIC_SCHEMA_ID,
                        vibra_schema::EDIT_PLAN_SCHEMA_ID
                    ]),
                ),
                other => panic!("{other:?} is not supported"),
            };
            assert_eq!(capability["operations"], operations);
            assert_eq!(capability["profiles"], profiles);
            assert_eq!(capability["schemaIds"], schemas);
        } else {
            assert_eq!(capability["operations"], json!([]));
            assert_eq!(capability["profiles"], json!([]));
            assert_eq!(capability["schemaIds"], json!([]));
        }
    }
}

#[test]
fn help_spellings() {
    for format in [&[][..], &["--format", "json"][..]] {
        let outputs = ["help", "--help", "-h"]
            .into_iter()
            .map(|spelling| {
                let mut arguments = format.to_vec();
                arguments.push(spelling);
                let outcome = run(&arguments);
                (outcome.code, outcome.stdout, outcome.stderr)
            })
            .collect::<Vec<_>>();
        assert_eq!(outputs[0].0, 0);
        assert_eq!(outputs[0], outputs[1]);
        assert_eq!(outputs[1], outputs[2]);
        assert!(!outputs[0].1.is_empty());
    }
}

#[test]
fn help_takes_no_arguments() {
    for arguments in [
        &["--format", "json", "help", "fmt"][..],
        &["--format", "json", "--help", "fmt"][..],
        &["--format", "json", "-h", "--write"][..],
    ] {
        let (code, document) = envelope(arguments);
        assert_eq!(code, 2, "{arguments:?}");
        assert_eq!(document["result"], "@command.invalidInput");
        assert_eq!(document["command"], "help");
        assert_eq!(document["payload"], json!({}));
        assert_eq!(document["diagnostics"], json!([]));
        assert_eq!(document["workspaceRevision"], json!(null));
    }
}

#[test]
fn help_marks_unavailable() {
    let outcome = run(&["help"]);
    assert_eq!(outcome.code, 0);
    let commands = outcome
        .stdout
        .lines()
        .filter_map(|line| line.strip_prefix("  vibra [GLOBAL...] "))
        .collect::<Vec<_>>();
    assert_eq!(commands.len(), 24);
    for line in &commands {
        if [
            "help",
            "fmt PATH [--write]",
            "check [TARGET] [--feedback]",
            "lint [TARGET] [--write]",
            "test [TEST]",
            "run [TARGET] [-- ARG...]",
            "approve TARGET [--write]",
            "eval SUBJECT [--arg VIBON]...",
            "build [TARGET] [--target TRIPLE]",
            "query SUBJECT [--include METADATA] [--expand RELATIONS]",
            "reference KIND",
            "edit replace SUBJECT TEXT [--write]",
            "edit insert SUBJECT TEXT [--write]",
            "edit remove SUBJECT [--write]",
            "edit plan OPERATIONS [--write]",
            "edit rename SUBJECT NEWNAME [--write]",
            "edit imports PATH [--write]",
            "edit fix SUBJECT [--write]",
        ]
        .contains(line)
        {
            assert!(!line.contains("unavailable"), "{line}");
        } else {
            assert!(line.ends_with(" (unavailable)"), "{line}");
        }
    }
    assert_eq!(
        commands
            .iter()
            .filter(|line| !line.contains("unavailable"))
            .count(),
        18,
        "exactly help, fmt, check, lint, test, run, approve, eval, build, query, reference, \
         the written edits, `edit rename`, `edit imports`, and `edit fix` are shown as working"
    );
    assert!(outcome.stderr.is_empty());
}
