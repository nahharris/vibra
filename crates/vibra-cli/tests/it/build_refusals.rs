//! M3 step 02. Exercise build selection and refusal precedence before a
//! linker or archive is needed. Each tree starts with no publication.

use serde_json::{Value, json};

use crate::support::{BINARY, LIBRARY, TempDir, codes, envelope_in, run_in};

const MAIN: &str = "src/app/main.vib";
const ENTRY: &str = "use @std.process.ExitCode enduse\n\n\
    proc main returns code: ExitCode performs {} do return ExitCode(0u8) endproc\n";
const OTHER: &str = "{name = @other kind = @bin root = \"src/other\" \
    entry = @other.main.main effects = [] grants = [=]}";
const LIB: &str = "{name = @other kind = @lib root = \"src/other\"}";
const FUNCTION: &str =
    "fn value returns n: U8 visibility @public do return 0u8 endfn\n";
const UNSUPPORTED: &str = "unlisted-vibra-platform";

fn build(tree: &TempDir, arguments: &[&str]) -> (i32, Value) {
    let mut line = vec!["--format", "json", "build"];
    line.extend_from_slice(arguments);
    let (exit, response) = envelope_in(tree.path(), &line);
    assert_eq!(response["command"], "build");
    assert!(!tree.join(".vibra-build").exists(), "{line:?}");
    (exit, response)
}

fn invalid(tree: &TempDir, arguments: &[&str]) {
    let (exit, response) = build(tree, arguments);
    assert_eq!(exit, 2, "{response}");
    assert_eq!(response["result"], "@command.invalidInput");
    assert_eq!(response["status"], "unknown");
    assert_eq!(response["payload"], json!({}));
    assert_eq!(response["workspaceRevision"], Value::Null);
    assert_eq!(response["diagnostics"], json!([]));
    let mut human = vec!["build"];
    human.extend_from_slice(arguments);
    let outcome = run_in(tree.path(), &human);
    assert_eq!(outcome.code, 2);
    assert!(outcome.stdout.is_empty());
    assert!(!tree.join(".vibra-build").exists());
}

fn failed_payload(triple: &str) -> Value {
    json!({
        "target": "@app",
        "triple": triple,
        "executable": null,
        "manifest": null,
        "semanticIdentity": null,
        "artifactIdentity": null
    })
}

fn additional(target: &str) -> String {
    BINARY.replace("] dependencies:", &format!(" {target}] dependencies:"))
}

#[test]
fn only_one_binary_can_be_inferred_and_a_named_library_is_refused() {
    let library = TempDir::project("lib-only", LIBRARY, &[(MAIN, FUNCTION)]);
    invalid(&library, &[]);
    invalid(&library, &["@app"]);
    let two = TempDir::project(
        "two-bins",
        &additional(OTHER),
        &[(MAIN, ENTRY), ("src/other/main.vib", ENTRY)],
    );
    invalid(&two, &[]);
    invalid(&two, &["@absent"]);
    let mixed = TempDir::project(
        "bin-and-lib",
        &additional(LIB),
        &[(MAIN, ENTRY), ("src/other/value.vib", FUNCTION)],
    );
    invalid(&mixed, &["@other"]);
    // Selecting the binary by omission reaches the driver.
    let (exit, response) = build(&mixed, &["--target", UNSUPPORTED]);
    assert_eq!(exit, 3, "{response}");
    assert_eq!(response["payload"], failed_payload(UNSUPPORTED));
    assert_eq!(codes(&response), ["@tool.unsupportedTarget"]);
}

#[test]
fn arguments_then_capture_then_selection_then_check_then_driver() {
    let tree = TempDir::new("build-order");
    invalid(&tree, &["app"]);
    tree.write("project.vibon", "{");
    invalid(&tree, &["app"]);
    let (exit, capture) = build(&tree, &["@absent"]);
    assert_eq!(exit, 1, "{capture}");
    assert_eq!(capture["result"], "@command.diagnostics");
    assert_eq!(capture["payload"], json!({}));
    assert_eq!(capture["workspaceRevision"], Value::Null);
    assert!(!codes(&capture).is_empty());

    tree.write("project.vibon", &format!("{BINARY}\n"));
    tree.write(MAIN, &ENTRY.replace("ExitCode(0u8)", "missing"));
    invalid(&tree, &["@absent", "--target", UNSUPPORTED]);

    let line = ["@app", "--target", UNSUPPORTED];
    let (exit, checked) = build(&tree, &line);
    assert_eq!(exit, 1, "{checked}");
    assert_eq!(checked["result"], "@command.diagnostics");
    assert_eq!(checked["status"], "refuted");
    assert_eq!(checked["payload"], failed_payload(UNSUPPORTED));
    assert_eq!(codes(&checked), ["@name.unknownSymbol"]);
    let span = &checked["diagnostics"][0]["primarySpan"];
    assert_eq!(span["sourceId"], MAIN);
    assert_eq!(span["start"], 89);
    assert_eq!(span["end"], 96);

    let (_, reference) = envelope_in(tree.path(), &["--format", "json", "check"]);
    assert!(checked["workspaceRevision"].is_string());
    assert_eq!(checked["workspaceRevision"], reference["workspaceRevision"]);
    assert_eq!(checked["diagnostics"], reference["diagnostics"]);

    tree.write(MAIN, ENTRY);
    let (exit, refused) = build(&tree, &line);
    assert_eq!(exit, 3, "{refused}");
    assert_eq!(refused["result"], "@command.operationalFailure");
    assert_eq!(refused["status"], "unknown");
    assert_eq!(refused["payload"], failed_payload(UNSUPPORTED));
    assert_eq!(codes(&refused), ["@tool.unsupportedTarget"]);
    let span = &refused["diagnostics"][0]["primarySpan"];
    assert_eq!(span["sourceId"], Value::Null);
    assert_eq!(span["start"], 0);
    assert_eq!(span["end"], 0);
    let revision =
        "sha256:f7cad10c9fad51cf7417c9fbafaaa15579a1271ca5fdb42a11794918af5b885c";
    assert_eq!(refused["workspaceRevision"], revision);
    let human = run_in(tree.path(), &["build", "--target", UNSUPPORTED]);
    assert_eq!(human.code, 3);
    assert!(human.stdout.is_empty());
    assert!(human.stderr.contains("@tool.unsupportedTarget"));
    assert!(!tree.join(".vibra-build").exists());
}
