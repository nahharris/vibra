//! `vibra edit fix SUBJECT [--write]` (M3 step 32): every envelope
//! validates against the command-result schema; a preview is the plan of
//! the one safe fix at the subject, `--write` commits it through the write
//! path of the edits, and a subject without exactly one safe fix is invalid
//! input (`docs/spec/05-tooling.md`, "Command surface" and "Transactional
//! edit plans"; `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q1, Q21).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use vibra_schema::{
    COMMAND_RESULT_SCHEMA_ID, DIAGNOSTIC_SCHEMA_ID, EDIT_PLAN_SCHEMA_ID,
};

use crate::support::{TempDir, codes, envelope, run_in, single_document};

const DUPLICATE: &str = "V2-TOOL-edit-fix-duplicate-root";
const ALIAS: &str = "V2-TOOL-edit-fix-duplicate-root-alias";
const EFFECTS: &str = "V2-TOOL-edit-fix-effects-list";
const IMPORT: &str = "V2-TOOL-edit-fix-missing-import";
const NONE: &str = "V2-TOOL-edit-fix-none-applicable";
const NOT_SAFE: &str = "V2-TOOL-edit-fix-not-safe";
const PINNED: &str = "V2-TOOL-edit-fix-pinned-voids";
const TWO: &str = "V2-TOOL-edit-fix-two-applicable";

/// The cases of the edit commands.
fn cases() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/TOOL")
}

/// Copies the directory `from` and everything below it to `to`.
fn copy_directory(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("directory");
    for entry in std::fs::read_dir(from).expect("listing") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("kind").is_dir() {
            copy_directory(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

/// A temporary copy of the tree of `case`.
fn case_tree(case: &str) -> TempDir {
    let directory = TempDir::new(&format!("fix-{case}"));
    copy_directory(&cases().join(case).join("tree"), directory.path());
    directory
}

/// The one subject of the operations of `case`.
fn subject(case: &str) -> String {
    let text = std::fs::read_to_string(cases().join(case).join("operations.vibon"))
        .expect("operations");
    text.trim()
        .strip_prefix("[{kind = @fix subject = ")
        .and_then(|rest| rest.strip_suffix("}]"))
        .expect("one fix")
        .to_owned()
}

/// The one envelope of rguments in directory, which must validate,
/// whatever approvals it states: the trees of PINNED and EFFECTS hold an
/// approval in force.
fn json_line(directory: &TempDir, arguments: &[&str]) -> (i32, Value) {
    let mut line = vec!["--format", "json"];
    line.extend_from_slice(arguments);
    let outcome = run_in(directory.path(), &line);
    let document = single_document(&outcome.stdout);
    vibra_schema::validate_command_result(&document)
        .unwrap_or_else(|violation| panic!("{line:?}: {violation}"));
    (outcome.code, document)
}

/// `help` lists `edit fix` as supported, offering `edit`.
#[test]
fn help_lists_edit_fix_as_supported() {
    let (code, document) = envelope(&["--format", "json", "help"]);
    assert_eq!(code, 0);
    let capability = document["payload"]["capabilities"]
        .as_array()
        .expect("capabilities")
        .iter()
        .find(|capability| capability["command"] == "edit fix")
        .expect("the row")
        .clone();
    assert_eq!(capability["supported"], true);
    assert_eq!(capability["operations"], json!(["edit"]));
    assert_eq!(
        capability["schemaIds"],
        json!([
            COMMAND_RESULT_SCHEMA_ID,
            DIAGNOSTIC_SCHEMA_ID,
            EDIT_PLAN_SCHEMA_ID
        ])
    );
}

/// `V2-TOOL-fix-capability-*`: the check's envelope carries each fix with
/// `safe` and `expectedRevision`, and `fixes: []` for a `@none` code.
#[test]
fn a_check_envelope_carries_the_fixes() {
    let directory = case_tree(DUPLICATE);
    let (code, document) = json_line(&directory, &["check"]);
    assert_eq!(code, 1, "{document}");
    let fixes = &document["diagnostics"][0]["fixes"];
    assert_eq!(fixes.as_array().map(Vec::len), Some(1), "{document}");
    assert_eq!(fixes[0]["safe"], true);
    assert!(
        fixes[0]["expectedRevision"]
            .as_str()
            .is_some_and(|revision| revision.starts_with("sha256:")),
        "{fixes}"
    );
    let directory = case_tree(NOT_SAFE);
    let (_, document) = json_line(&directory, &["check"]);
    assert_eq!(document["diagnostics"][0]["code"], "@type.mismatch");
    assert_eq!(document["diagnostics"][0]["fixes"], json!([]));
}

/// `V2-TOOL-edit-fix-duplicate-root`: a preview is `@command.ok` with the
/// plan of the fix; nothing is written.
#[test]
fn a_fix_is_previewed() {
    let directory = case_tree(DUPLICATE);
    let before = directory.read("src/app/main.vib");
    let (code, document) = json_line(&directory, &["edit", "fix", "@app.main.read"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["command"], "edit fix");
    assert_eq!(document["result"], "@command.ok");
    let payload = &document["payload"];
    assert_eq!(payload["applied"], false);
    let plan = &payload["plan"];
    assert_eq!(
        plan["operations"],
        json!([{"kind": "@fix", "subject": "@app.main.read"}])
    );
    assert_eq!(plan["documents"][0]["path"], "src/app/main.vib");
    assert_eq!(plan["documents"][0]["change"], "@changed");
    assert_eq!(plan["edits"].as_array().map(Vec::len), Some(1), "{plan}");
    assert_eq!(plan["edits"][0]["replacement"], "{DirReadText}");
    assert_eq!(plan["resultingDiagnostics"], json!([]));
    assert_eq!(
        directory.read("src/app/main.vib"),
        before,
        "nothing written"
    );
}

/// `V2-TOOL-edit-fix-none-applicable`, `-not-safe`, `-two-applicable`, and
/// a position, which is no edit subject (Q1): invalid input, exit 2.
#[test]
fn a_subject_without_exactly_one_safe_fix_is_invalid_input() {
    for (case, operand) in [
        (NONE, subject(NONE)),
        (NOT_SAFE, subject(NOT_SAFE)),
        (TWO, subject(TWO)),
        (DUPLICATE, "src/app/main.vib:193".to_owned()),
    ] {
        let directory = case_tree(case);
        let (code, document) = json_line(&directory, &["edit", "fix", &operand]);
        assert_eq!(code, 2, "{case}: {document}");
        assert_eq!(document["result"], "@command.invalidInput", "{case}");
    }
}

/// `ATK-edit-fix-apply`: `--write` of each fix, the project file's
/// included, is `@command.ok` with every document written; a following
/// `check` has no diagnostic of the code.
#[test]
fn atk_edit_fix_apply() {
    for (case, code) in [
        (DUPLICATE, "@effect.duplicateRoot"),
        (ALIAS, "@effect.duplicateRoot"),
        (EFFECTS, "@effect.duplicateRoot"),
        (IMPORT, "@module.missingRequiredImport"),
    ] {
        let directory = case_tree(case);
        let (_, before) = json_line(&directory, &["check"]);
        assert!(codes(&before).iter().any(|found| found == code), "{case}");
        let (exit, document) =
            json_line(&directory, &["edit", "fix", &subject(case), "--write"]);
        assert_eq!(exit, 0, "{case}: {document}");
        assert_eq!(document["result"], "@command.ok", "{case}");
        assert_eq!(document["payload"]["applied"], true, "{case}");
        let (_, after) = json_line(&directory, &["check"]);
        assert!(
            codes(&after).iter().all(|found| found != code),
            "{case}: {after}"
        );
    }
}

/// `ATK-edit-fix-pinned-denied`: under a pin on the approval in force, the
/// fix in a pinned test module and the fix of the project file's `effects`
/// list each void it, so each is `@tool.actionDenied` with nothing written.
#[test]
fn atk_edit_fix_pinned_denied() {
    for (case, path) in [(PINNED, "tests/helpers.vib"), (EFFECTS, "project.vibon")] {
        let directory = case_tree(case);
        let (_, check) = json_line(&directory, &["check"]);
        let approval = &check["approvals"][0];
        assert_eq!(approval["state"], "@current", "{case}: {check}");
        let pin = approval["identity"]
            .as_str()
            .expect("an identity")
            .to_owned();
        let before = directory.read(path);
        let (_, preview) = json_line(&directory, &["edit", "fix", &subject(case)]);
        assert_eq!(
            preview["payload"]["plan"]["voids"][0]["identity"], pin,
            "{case}: {preview}"
        );
        let (code, document) = json_line(
            &directory,
            &[
                "edit",
                "fix",
                &subject(case),
                "--write",
                "--expect-approval",
                &pin,
            ],
        );
        assert_eq!(code, 1, "{case}: {document}");
        assert_eq!(codes(&document), ["@tool.actionDenied"], "{case}");
        assert_eq!(document["payload"]["applied"], false, "{case}");
        assert_eq!(directory.read(path), before, "{case}: nothing written");
    }
}

/// 05: a plan's order decides nothing: `edit plan` with a body replaced and/// the fix of the same declaration's row, in either order, previews the
/// same documents, edits, postconditions, and resulting diagnostics.
#[test]
fn a_plan_with_a_fix_is_the_same_in_either_order() {
    let replace = r#"{kind: @replace subject: @app.main.read.do text: "let Result.ok(value: at) be RelativePath([\"b.txt\"]) endlet\nreturn await DirReadText.read(reader at)"}"#;
    let fix = "{kind = @fix subject = @app.main.read}";
    let mut plans = Vec::new();
    for list in [format!("[{replace} {fix}]"), format!("[{fix} {replace}]")] {
        let directory = case_tree(DUPLICATE);
        let (code, document) = json_line(&directory, &["edit", "plan", &list]);
        assert_eq!(code, 0, "{list}: {document}");
        assert_eq!(document["result"], "@command.ok", "{list}");
        plans.push(document["payload"]["plan"].clone());
    }
    for field in [
        "documents",
        "edits",
        "postconditions",
        "resultingDiagnostics",
    ] {
        assert_eq!(plans[0][field], plans[1][field], "{field}");
    }
    assert_eq!(plans[0]["resultingDiagnostics"], json!([]));
}
