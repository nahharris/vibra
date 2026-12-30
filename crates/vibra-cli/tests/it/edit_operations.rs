//! `vibra edit replace`, `insert`, `remove`, and `plan` (M3 step 17): every
//! envelope validates against the command-result schema with the `edit`
//! payload, and each outcome has its result, exit code, and payload
//! (`docs/spec/05-tooling.md`, "Transactional edit plans", "Command
//! payloads"; `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q1, Q18, Q45, Q50).

use serde_json::{Value, json};
use vibra_schema::{
    COMMAND_RESULT_SCHEMA_ID, DIAGNOSTIC_SCHEMA_ID, EDIT_PLAN_SCHEMA_ID,
};

use crate::support::{LIBRARY, TempDir, codes, envelope, envelope_in, run_in};

/// The canonical text of `src/app/math.vib`.
const MATH: &str = "fn double\n  takes {n: I32}\n  returns twice: I32\n  do\n    return (I32.add n n)\nendfn\n\nfn quad\n  takes {n: I32}\n  returns q: I32\n  do\n    return (double (double n))\nendfn\n";

/// The canonical text of `src/app/model.vib`.
const MODEL: &str = "type Single\n  case only\nendtype\n";

fn tree(label: &str) -> TempDir {
    TempDir::project(
        label,
        LIBRARY,
        &[("src/app/math.vib", MATH), ("src/app/model.vib", MODEL)],
    )
}

fn edit(directory: &TempDir, arguments: &[&str]) -> (i32, Value) {
    let mut line = vec!["--format", "json", "edit"];
    line.extend_from_slice(arguments);
    envelope_in(directory.path(), &line)
}

/// `help` lists the four written edits as supported, offering `edit`.
#[test]
fn help_lists_the_written_edits() {
    let (code, document) = envelope(&["--format", "json", "help"]);
    assert_eq!(code, 0);
    for command in ["edit replace", "edit insert", "edit remove", "edit plan"] {
        let capability = document["payload"]["capabilities"]
            .as_array()
            .expect("capabilities")
            .iter()
            .find(|capability| capability["command"] == command)
            .expect("the row")
            .clone();
        assert_eq!(capability["supported"], true, "{command}");
        assert_eq!(capability["operations"], json!(["edit"]), "{command}");
        assert_eq!(
            capability["schemaIds"],
            json!([
                COMMAND_RESULT_SCHEMA_ID,
                DIAGNOSTIC_SCHEMA_ID,
                EDIT_PLAN_SCHEMA_ID
            ])
        );
    }
}

/// `V2-TOOL-edit-replace-body`: a preview is `@command.ok` with the plan,
/// `applied: false`, `resultingRevision: null`; nothing is written.
#[test]
fn a_body_replaced_is_previewed() {
    let directory = tree("edit-cli-body");
    let (code, document) = edit(
        &directory,
        &[
            "replace",
            "@app.math.double.do",
            "\"return I32.mul(n 2i32)\"",
        ],
    );
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["status"], "passed");
    let payload = &document["payload"];
    assert_eq!(payload["applied"], false);
    assert_eq!(payload["resultingRevision"], Value::Null);
    let plan = &payload["plan"];
    assert_eq!(plan["schemaVersion"], 2);
    assert_eq!(plan["workspaceRevision"], document["workspaceRevision"]);
    assert!(document["workspaceRevision"].is_string());
    assert_eq!(
        plan["operations"],
        json!([{"kind": "@replace", "subject": "@app.math.double.do", "text": "return I32.mul(n 2i32)"}])
    );
    assert_eq!(plan["edits"].as_array().map(Vec::len), Some(1), "{plan}");
    assert_eq!(plan["edits"][0]["path"], "src/app/math.vib");
    assert_eq!(plan["documents"][0]["change"], "@changed");
    assert_eq!(plan["documents"][0]["written"], false);
    assert_eq!(plan["resultingDiagnostics"], json!([]));
    assert_eq!(plan["complete"], true);
    assert_eq!(
        directory.read("src/app/math.vib"),
        MATH,
        "a preview writes nothing"
    );
}

/// `V2-TOOL-edit-replace-equal-text`: a slot replaced by an equal text is
/// an empty report and `@command.ok`; the plan has no document, so every
/// document of it is written: it is applied, and its resulting revision is
/// the snapshot's.
#[test]
fn an_equal_text_is_an_empty_preview() {
    let directory = tree("edit-cli-equal");
    let (code, document) = edit(
        &directory,
        &["replace", "@app.math.double.do", "\"return I32.add(n n)\""],
    );
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    let payload = &document["payload"];
    assert_eq!(payload["applied"], true);
    assert_eq!(payload["resultingRevision"], document["workspaceRevision"]);
    assert!(payload["resultingRevision"].is_string(), "{document}");
    assert_eq!(payload["plan"]["documents"], json!([]));
    assert_eq!(payload["plan"]["edits"], json!([]));
}

/// The human format prints each edit as a unified diff of its document.
#[test]
fn the_human_report_is_a_unified_diff() {
    let directory = tree("edit-cli-human");
    let outcome = run_in(
        directory.path(),
        &[
            "edit",
            "replace",
            "@app.math.double.do",
            "\"return I32.mul(n 2i32)\"",
        ],
    );
    assert_eq!(outcome.code, 0, "{}", outcome.stderr);
    assert!(
        outcome
            .stdout
            .contains("--- a/src/app/math.vib\n+++ b/src/app/math.vib\n@@ "),
        "{}",
        outcome.stdout
    );
    assert!(
        outcome.stdout.contains("\n-    return I32.add(n n)\n"),
        "{}",
        outcome.stdout
    );
    assert!(
        outcome.stdout.contains("\n+    return I32.mul(n 2i32)\n"),
        "{}",
        outcome.stdout
    );
}

/// `V2-TOOL-edit-replace-text-closes-early-syntax`: `@command.diagnostics`
/// with `@syntax.invalidForm` at `endfn` in `<text>` and `plan: null`.
#[test]
fn a_syntax_rejection_names_the_text() {
    let directory = tree("edit-cli-syntax");
    let text = "return 1i32 endfn fn evil returns n: I32 do return 2i32";
    let (code, document) = edit(
        &directory,
        &["replace", "@app.math.double.do", &format!("\"{text}\"")],
    );
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["payload"]["plan"], Value::Null);
    assert_eq!(document["payload"]["applied"], false);
    assert_eq!(codes(&document), ["@syntax.invalidForm"]);
    let span = &document["diagnostics"][0]["primarySpan"];
    assert_eq!(span["sourceId"], "<text>");
    assert_eq!(span["start"], text.find("endfn").unwrap());
}

/// `V2-TOOL-edit-replace-parse-error`: every source the diagnostics name,
/// related spans included, is `<text>`, and the envelope renders.
#[test]
fn a_parse_error_renders_in_the_text() {
    let directory = tree("edit-cli-parse-error");
    let (code, document) = edit(
        &directory,
        &["replace", "@app.math.double.do", "\"return (1i32\""],
    );
    assert_eq!(code, 1, "{document}");
    assert!(codes(&document).contains(&"@syntax.unmatchedDelimiter".to_owned()));
    for diagnostic in document["diagnostics"].as_array().expect("diagnostics") {
        assert_eq!(
            diagnostic["primarySpan"]["sourceId"], "<text>",
            "{diagnostic}"
        );
        for related in diagnostic["related"].as_array().expect("related") {
            assert_eq!(related["span"]["sourceId"], "<text>", "{related}");
        }
    }
}

/// `V2-TOOL-edit-remove-only-case-syntax`: the reader's rejection of the
/// composed document, rendered against the composed text.
#[test]
fn a_composed_rejection_is_rendered() {
    let directory = tree("edit-cli-only-case");
    let (code, document) = edit(&directory, &["remove", "@app.model.Single.only"]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["payload"]["plan"], Value::Null);
    assert!(
        codes(&document).contains(&"@syntax.invalidForm".to_owned()),
        "{document}"
    );
    assert_eq!(
        document["diagnostics"][0]["primarySpan"]["sourceId"],
        "src/app/model.vib"
    );
}

/// `V2-TOOL-edit-replace-resulting-error` and `V2-TOOL-edit-replace-returns`:
/// a plan with a resulting error is `@command.diagnostics` with the plan.
#[test]
fn a_resulting_error_returns_the_plan() {
    let directory = tree("edit-cli-resulting");
    let (code, document) = edit(
        &directory,
        &["replace", "@app.math.double.returns", "\"twice: I64\""],
    );
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["status"], "refuted");
    let plan = &document["payload"]["plan"];
    assert!(
        plan["resultingDiagnostics"]
            .as_array()
            .is_some_and(|diagnostics| !diagnostics.is_empty()),
        "{plan}"
    );
    assert_eq!(document["payload"]["applied"], false);
}

/// `V2-TOOL-edit-plan-nested-slots-invalid`: `@tool.invalidPlan`, the plan
/// returned.
#[test]
fn nesting_slots_return_the_plan() {
    let directory = tree("edit-cli-nesting");
    let operations = "[{kind: @replace subject: @app.math.double text: \"fn double takes {n: I32} returns twice: I32 do return n endfn\"} {kind: @replace subject: @app.math.double.do text: \"return n\"}]";
    let (code, document) = edit(&directory, &["plan", operations]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(codes(&document), ["@tool.invalidPlan"]);
    assert_eq!(
        document["payload"]["plan"]["operations"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
}

/// `V2-TOOL-edit-plan-two-inserts-ordered` through the command line.
#[test]
fn a_plan_of_two_inserts_is_one_preview() {
    let directory = tree("edit-cli-plan");
    let operations = "[{kind: @insert subject: @app.math text: \"fn b returns r: I32 do return 2i32 endfn\"} {kind: @insert subject: @app.math text: \"fn a returns r: I32 do return 1i32 endfn\"}]";
    let (code, document) = edit(&directory, &["plan", operations]);
    assert_eq!(code, 0, "{document}");
    let replacement = document["payload"]["plan"]["edits"][0]["replacement"]
        .as_str()
        .expect("an edit")
        .to_owned();
    assert!(replacement.find("fn b").unwrap() < replacement.find("fn a").unwrap());
}

/// Ill-formed operands and subjects are invalid input:
/// `V2-TOOL-edit-text-not-string-invalid`,
/// `V2-TOOL-edit-subject-position-invalid`, a string that is not canonical,
/// operations that are not canonical or not a list, a required section
/// removed (`V2-TOOL-edit-remove-returns-invalid`), and the empty plan.
#[test]
fn ill_formed_operands_are_invalid_input() {
    let directory = tree("edit-cli-invalid");
    for line in [
        &["replace", "@app.math.double.do", "{body = \"x\"}"][..],
        &["replace", "@app.math.double.do", "\"return n\" "],
        &["replace", "@app.math.double.do", "\"\\u{72}eturn n\""],
        &["replace", "src/app/math.vib:2", "\"return n\""],
        &["remove", "@app.math.double.returns"],
        &[
            "insert",
            "@nope.util",
            "\"fn f returns r: I32 do return 1i32 endfn\"",
        ],
        &["plan", "[ {kind = @remove subject = @app.math.quad}]"],
        &["plan", "{kind = @remove subject = @app.math.quad}"],
        &[
            "plan",
            "[{kind = @remove subject = @app.math.quad extra = 1}]",
        ],
        &["plan", "[]"],
    ] {
        let (code, document) = edit(&directory, line);
        assert_eq!(code, 2, "{line:?}: {document}");
        assert_eq!(document["result"], "@command.invalidInput", "{line:?}");
        assert_eq!(document["workspaceRevision"], Value::Null, "{line:?}");
    }
}

/// `--write` writes the plan its preview shows (step 19): the file holds the
/// edit's bytes and the written plan is the preview's but for its bits.
#[test]
fn write_applies_the_plan_the_preview_shows() {
    let directory = tree("edit-cli-write");
    let line = ["replace", "@app.math.double.do", "\"return n\""];
    let (_, preview) = edit(&directory, &line);
    let (code, document) = edit(
        &directory,
        &["replace", "@app.math.double.do", "\"return n\"", "--write"],
    );
    assert_eq!(code, 0, "{document}");
    assert_eq!(codes(&document), Vec::<String>::new());
    assert_eq!(document["payload"]["applied"], true);
    let edits = preview["payload"]["plan"]["edits"]
        .as_array()
        .expect("edits");
    assert_eq!(edits.len(), 1, "{preview}");
    let start = usize::try_from(edits[0]["span"]["start"].as_u64().expect("start"))
        .expect("an offset");
    let end = usize::try_from(edits[0]["span"]["end"].as_u64().expect("end"))
        .expect("an offset");
    let replacement = edits[0]["replacement"].as_str().expect("replacement");
    let expected = format!("{}{replacement}{}", &MATH[..start], &MATH[end..]);
    assert_eq!(directory.read("src/app/math.vib"), expected);
    let mut written = document["payload"]["plan"].clone();
    for entry in written["documents"].as_array_mut().expect("documents") {
        assert_eq!(entry["written"], true);
        assert_eq!(entry["durable"], true);
        entry["written"] = json!(false);
        entry["durable"] = json!(false);
    }
    assert_eq!(written, preview["payload"]["plan"]);
}

/// A plan holding a rename is planned through the rename's deriver: it is
/// no longer unavailable.
#[test]
fn a_plan_with_a_rename_is_planned() {
    let directory = tree("edit-cli-rename");
    let (code, document) = edit(
        &directory,
        &[
            "plan",
            "[{kind = @rename subject = @app.math.quad name = \"four\"}]",
        ],
    );
    assert_ne!(code, 4, "{document}");
    assert!(
        !codes(&document)
            .iter()
            .any(|code| code == "@tool.unavailable")
    );
}
