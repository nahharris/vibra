//! `vibra edit rename SUBJECT NEWNAME [--write]` (M3 step 30): every
//! envelope validates against the command-result schema; a preview is the
//! plan of the one rename, `--write` commits it through the write path of
//! the edits, and a subject that names no identity or a `NEWNAME` no rename
//! takes is invalid input (`docs/spec/05-tooling.md`, "Command surface" and
//! "Transactional edit plans"; `docs/roadmap/v0.0.2/m3/spec-questions.md`,
//! Q10, Q15, Q19, Q45, Q47).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use vibra_schema::{
    COMMAND_RESULT_SCHEMA_ID, DIAGNOSTIC_SCHEMA_ID, EDIT_PLAN_SCHEMA_ID,
};
use vibra_workspace::edit::coordination::hook::{self, Point};

use crate::support::{TempDir, codes, envelope, run_in, single_document};

const FN: &str = "V2-TOOL-edit-rename-fn";
const COLLISION: &str = "V2-TOOL-edit-rename-collision";
const CASING: &str = "V2-TOOL-edit-rename-casing";
const SEVERAL: &str = "V2-TOOL-edit-rename-several-documents";
const VOIDS: &str = "V2-TOOL-edit-rename-into-tests-voids";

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
    let directory = TempDir::new(&format!("rename-{case}"));
    copy_directory(&cases().join(case).join("tree"), directory.path());
    directory
}

/// The one envelope of `arguments` in `directory`, which must validate, and
/// the exit code.
fn json_line(directory: &TempDir, arguments: &[&str]) -> (i32, Value) {
    let mut line = vec!["--format", "json"];
    line.extend_from_slice(arguments);
    let outcome = run_in(directory.path(), &line);
    let document = single_document(&outcome.stdout);
    vibra_schema::validate_command_result(&document)
        .unwrap_or_else(|violation| panic!("{line:?}: {violation}"));
    (outcome.code, document)
}

/// The paths of the plan's documents and whether each was written.
fn written(document: &Value) -> Vec<(String, bool)> {
    document["payload"]["plan"]["documents"]
        .as_array()
        .expect("documents")
        .iter()
        .map(|entry| {
            (
                entry["path"].as_str().expect("a path").to_owned(),
                entry["written"].as_bool().expect("a bit"),
            )
        })
        .collect()
}

/// The codes of the plan's resulting diagnostics.
fn resulting(document: &Value) -> Vec<String> {
    document["payload"]["plan"]["resultingDiagnostics"]
        .as_array()
        .expect("resulting diagnostics")
        .iter()
        .map(|diagnostic| diagnostic["code"].as_str().expect("a code").to_owned())
        .collect()
}

/// An injected failure.
fn failure() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::PermissionDenied, "injected by the test")
}

/// `help` lists `edit rename` as supported, offering `edit`.
#[test]
fn help_lists_edit_rename_as_supported() {
    let (code, document) = envelope(&["--format", "json", "help"]);
    assert_eq!(code, 0);
    let capability = document["payload"]["capabilities"]
        .as_array()
        .expect("capabilities")
        .iter()
        .find(|capability| capability["command"] == "edit rename")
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

/// `V2-TOOL-edit-rename-fn`: a preview is `@command.ok` with the plan of the
/// one-element list; nothing is written.
#[test]
fn a_rename_is_previewed() {
    let directory = case_tree(FN);
    let before = directory.read("src/app/math.vib");
    let (code, document) =
        json_line(&directory, &["edit", "rename", "@app.math.double", "twice"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["command"], "edit rename");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["payload"]["applied"], false);
    assert_eq!(
        document["payload"]["plan"]["operations"],
        json!([{"kind": "@rename", "subject": "@app.math.double", "name": "twice"}])
    );
    assert_eq!(
        written(&document),
        [
            ("src/app/math.vib".to_owned(), false),
            ("src/app/report.vib".to_owned(), false),
            ("tests/math.vib".to_owned(), false),
        ]
    );
    assert_eq!(directory.read("src/app/math.vib"), before);
}

/// A discard, a reserved word, a prelude name, a section slot, and a name
/// that is a field are invalid input, exit 2.
#[test]
fn a_line_no_rename_takes_is_invalid_input() {
    let directory = case_tree(FN);
    for line in [
        ["edit", "rename", "_", "y"],
        ["edit", "rename", "@app.math.double", "endfn"],
        ["edit", "rename", "@app.math.double", "Option"],
        ["edit", "rename", "@app.math.double", "_"],
        ["edit", "rename", "@app.math.double.do", "twice"],
    ] {
        let (code, document) = json_line(&directory, &line);
        assert_eq!(code, 2, "{line:?}: {document}");
        assert_eq!(document["result"], "@command.invalidInput", "{line:?}");
    }
    let directory = case_tree("V2-TOOL-edit-rename-type-members");
    let (code, document) = json_line(
        &directory,
        &["edit", "rename", "@app.model.User.name", "fullName"],
    );
    assert_eq!(code, 2, "{document}");
    assert_eq!(document["result"], "@command.invalidInput");
}

/// `V2-TOOL-edit-rename-collision`: the preview is `@command.diagnostics`
/// with the redeclaration in the plan and `applied: false`; with `--write`
/// the plan is written, `applied: true` (Q45).
#[test]
fn a_collision_is_a_resulting_diagnostic() {
    let directory = case_tree(COLLISION);
    let line = ["edit", "rename", "@app.math.double", "triple"];
    let (code, document) = json_line(&directory, &line);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["payload"]["applied"], false);
    assert!(resulting(&document).contains(&"@name.redeclaration".to_owned()));
    let (code, document) = json_line(&directory, &[&line[..], &["--write"]].concat());
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["payload"]["applied"], true, "{document}");
    assert!(directory.read("src/app/math.vib").starts_with("fn triple"));
}

/// `V2-TOOL-edit-rename-casing`: the casing convention is a warning; the
/// result is `@command.ok`.
#[test]
fn the_casing_convention_is_no_refusal() {
    let directory = case_tree(CASING);
    let (code, document) = json_line(
        &directory,
        &["edit", "rename", "@app.math.double", "Double"],
    );
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(resulting(&document), ["@style.casing"]);
}

/// `ATK-edit-rename-apply-one-module`: the one document replaced through the
/// publisher, `applied: true`, `written: true`.
#[test]
fn atk_edit_rename_apply_one_module() {
    let directory = case_tree(FN);
    std::fs::remove_file(directory.join("src/app/report.vib")).expect("remove");
    std::fs::remove_file(directory.join("tests/math.vib")).expect("remove");
    let (code, document) = json_line(
        &directory,
        &["edit", "rename", "@app.math.double", "twice", "--write"],
    );
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["payload"]["applied"], true);
    assert_eq!(written(&document), [("src/app/math.vib".to_owned(), true)]);
    assert!(
        directory
            .read("src/app/math.vib")
            .contains("return (twice (twice n))")
    );
}

/// `ATK-edit-rename-apply-several`: the three documents written; under a
/// hook failing the third move, the first two are written, the third is
/// not, `applied: false`, `@command.operationalFailure` related to the
/// third, and `resultingRevision` names the tree as it is.
#[test]
fn atk_edit_rename_apply_several() {
    let line = ["edit", "rename", "@app.math.double", "twice", "--write"];
    let directory = case_tree(SEVERAL);
    let (code, document) = json_line(&directory, &line);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["payload"]["applied"], true);
    assert!(written(&document).iter().all(|(_, bit)| *bit), "{document}");
    let directory = case_tree(SEVERAL);
    let _hook = hook::install(directory.path(), |point| match point {
        Point::Move("src/app/stats.vib") => Err(failure()),
        _ => Ok(()),
    });
    let (code, document) = json_line(&directory, &line);
    assert_eq!(code, 3, "{document}");
    assert_eq!(document["result"], "@command.operationalFailure");
    assert_eq!(
        document["diagnostics"][0]["primarySpan"]["sourceId"], "src/app/stats.vib",
        "{document}"
    );
    assert_eq!(document["payload"]["applied"], false);
    assert_eq!(
        written(&document),
        [
            ("src/app/math.vib".to_owned(), true),
            ("src/app/report.vib".to_owned(), true),
            ("src/app/stats.vib".to_owned(), false),
        ]
    );
    drop(_hook);
    let (_, check) = json_line(&directory, &["check"]);
    assert_eq!(
        document["payload"]["resultingRevision"], check["workspaceRevision"],
        "{document}"
    );
    assert!(directory.read("src/app/stats.vib").contains("math.double"));
}

/// `ATK-edit-rename-pinned-denied`: the rename into a pinned test module,
/// under a pin on the approval in force, is `@tool.actionDenied` with
/// nothing written; the same line without the pin writes it and reports the
/// void.
#[test]
fn atk_edit_rename_pinned_denied() {
    let line = [
        "edit",
        "rename",
        "@tests.helpers.label",
        "caption",
        "--write",
    ];
    let directory = case_tree(VOIDS);
    let (_, check) = json_line(&directory, &["check"]);
    let pin = check["approvals"][0]["identity"]
        .as_str()
        .expect("an approval in force")
        .to_owned();
    let before = directory.read("tests/helpers.vib");
    let (code, document) = json_line(
        &directory,
        &[&line[..], &["--expect-approval", &pin]].concat(),
    );
    assert_eq!(code, 1, "{document}");
    assert_eq!(codes(&document), ["@tool.actionDenied"]);
    assert_eq!(document["payload"]["applied"], false);
    assert_eq!(
        directory.read("tests/helpers.vib"),
        before,
        "nothing written"
    );
    let (code, document) = json_line(&directory, &line);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["payload"]["applied"], true);
    assert_eq!(document["payload"]["plan"]["voids"][0]["identity"], pin);
    assert_ne!(directory.read("tests/helpers.vib"), before);
}
