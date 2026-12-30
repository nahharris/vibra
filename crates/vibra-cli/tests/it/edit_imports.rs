//! `vibra edit imports PATH [--write]` (M3 step 31): every envelope
//! validates against the command-result schema; a preview is the plan that
//! organizes the module's imports, `--write` commits it through the write
//! path of the edits, and a path that names no module of the local units is
//! invalid input (`docs/spec/05-tooling.md`, "Command surface" and
//! "Transactional edit plans"; `docs/roadmap/v0.0.2/m3/spec-questions.md`,
//! Q20).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use vibra_schema::{
    COMMAND_RESULT_SCHEMA_ID, DIAGNOSTIC_SCHEMA_ID, EDIT_PLAN_SCHEMA_ID,
};

use crate::support::{TempDir, codes, envelope, run_in, single_document};

const SORTED: &str = "V2-TOOL-edit-imports-sorted";
const ALREADY: &str = "V2-TOOL-edit-imports-already-sorted";
const REMOVES: &str = "V2-TOOL-edit-imports-removes-unused";
const ASSERT: &str = "V2-TOOL-edit-imports-keeps-assert";
const NOT_A_MODULE: &str = "V2-TOOL-edit-imports-not-a-module";
const DEPENDENCY: &str = "V2-TOOL-edit-imports-dependency";
const PINNED: &str = "V2-TOOL-edit-imports-pinned-voids";

const MAIN: &str = "src/app/main.vib";
const TEST: &str = "tests/main.vib";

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
    let directory = TempDir::new(&format!("imports-{case}"));
    copy_directory(&cases().join(case).join("tree"), directory.path());
    directory
}

/// The one path of the operations of `case`.
fn path(case: &str) -> String {
    let text = std::fs::read_to_string(cases().join(case).join("operations.vibon"))
        .expect("operations");
    text.trim()
        .strip_prefix("[{kind = @imports path = \"")
        .and_then(|rest| rest.strip_suffix("\"}]"))
        .expect("one imports operation")
        .to_owned()
}

/// The one envelope of `arguments` in `directory`, which must validate.
fn json_line(directory: &TempDir, arguments: &[&str]) -> (i32, Value) {
    let mut line = vec!["--format", "json"];
    line.extend_from_slice(arguments);
    let outcome = run_in(directory.path(), &line);
    let document = single_document(&outcome.stdout);
    vibra_schema::validate_command_result(&document)
        .unwrap_or_else(|violation| panic!("{line:?}: {violation}"));
    (outcome.code, document)
}

/// `help` lists `edit imports` as supported, offering `edit`.
#[test]
fn help_lists_edit_imports_as_supported() {
    let (code, document) = envelope(&["--format", "json", "help"]);
    assert_eq!(code, 0);
    let capability = document["payload"]["capabilities"]
        .as_array()
        .expect("capabilities")
        .iter()
        .find(|capability| capability["command"] == "edit imports")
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

/// `V2-TOOL-edit-imports-sorted`: a preview is `@command.ok` with the one
/// edit that sorts the block, no resulting diagnostic, and no postcondition;
/// nothing is written.
#[test]
fn the_imports_are_previewed() {
    let directory = case_tree(SORTED);
    let before = directory.read(MAIN);
    let (code, document) = json_line(&directory, &["edit", "imports", MAIN]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["command"], "edit imports");
    assert_eq!(document["result"], "@command.ok");
    let payload = &document["payload"];
    assert_eq!(payload["applied"], false);
    let plan = &payload["plan"];
    assert_eq!(
        plan["operations"],
        json!([{"kind": "@imports", "path": MAIN}])
    );
    assert_eq!(plan["documents"][0]["path"], MAIN);
    assert_eq!(plan["documents"][0]["change"], "@changed");
    assert_eq!(plan["edits"].as_array().map(Vec::len), Some(1), "{plan}");
    assert_eq!(plan["resultingDiagnostics"], json!([]));
    assert_eq!(plan["postconditions"], json!([]));
    assert_eq!(plan["voids"], json!([]));
    assert_eq!(directory.read(MAIN), before, "nothing written");
}

/// `V2-TOOL-edit-imports-already-sorted`: the empty plan, `@command.ok`.
#[test]
fn a_sorted_block_is_the_empty_plan() {
    let directory = case_tree(ALREADY);
    let (code, document) = json_line(&directory, &["edit", "imports", MAIN]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    let plan = &document["payload"]["plan"];
    assert_eq!(plan["documents"], json!([]));
    assert_eq!(plan["edits"], json!([]));
    assert_eq!(plan["resultingDiagnostics"], json!([]));
}

/// `V2-TOOL-edit-imports-not-a-module` and `V2-TOOL-edit-imports-dependency`:
/// invalid input, exit 2.
#[test]
fn a_path_that_is_no_local_module_is_invalid_input() {
    for case in [NOT_A_MODULE, DEPENDENCY] {
        let directory = case_tree(case);
        let (code, document) = json_line(&directory, &["edit", "imports", &path(case)]);
        assert_eq!(code, 2, "{case}: {document}");
        assert_eq!(document["result"], "@command.invalidInput", "{case}");
    }
}

/// `ATK-edit-imports-apply`: `--write` is `@command.ok` with the module
/// written; a following `check` is accepted, and the module's imports are
/// then organized: a second preview is the empty plan.
#[test]
fn atk_edit_imports_apply() {
    for (case, module) in [(SORTED, MAIN), (REMOVES, MAIN), (ASSERT, TEST)] {
        let directory = case_tree(case);
        let before = directory.read(module);
        let (exit, document) =
            json_line(&directory, &["edit", "imports", module, "--write"]);
        assert_eq!(exit, 0, "{case}: {document}");
        assert_eq!(document["result"], "@command.ok", "{case}");
        assert_eq!(document["payload"]["applied"], true, "{case}");
        assert_ne!(directory.read(module), before, "{case}: written");
        let (code, after) = json_line(&directory, &["check"]);
        assert_eq!(code, 0, "{case}: {after}");
        assert_eq!(after["result"], "@command.ok", "{case}");
        let (_, again) = json_line(&directory, &["edit", "imports", module]);
        assert_eq!(again["payload"]["plan"]["edits"], json!([]), "{case}");
    }
}

/// `V2-TOOL-edit-imports-pinned-voids` and `ATK-edit-imports-pinned-denied`:
/// the preview names the approval in force under `voids`; under a pin on it
/// the write is `@tool.actionDenied` with nothing written.
#[test]
fn atk_edit_imports_pinned_denied() {
    let directory = case_tree(PINNED);
    let (_, check) = json_line(&directory, &["check"]);
    let approval = &check["approvals"][0];
    assert_eq!(approval["state"], "@current", "{check}");
    let pin = approval["identity"]
        .as_str()
        .expect("an identity")
        .to_owned();
    let before = directory.read(TEST);
    let (code, preview) = json_line(&directory, &["edit", "imports", TEST]);
    assert_eq!(code, 0, "{preview}");
    assert_eq!(preview["result"], "@command.ok");
    let voids = &preview["payload"]["plan"]["voids"];
    assert_eq!(voids[0]["identity"], pin, "{preview}");
    assert_eq!(voids.as_array().map(Vec::len), Some(1), "{preview}");
    let (code, document) = json_line(
        &directory,
        &[
            "edit",
            "imports",
            TEST,
            "--write",
            "--expect-approval",
            &pin,
        ],
    );
    assert_eq!(code, 1, "{document}");
    assert_eq!(codes(&document), ["@tool.actionDenied"]);
    assert_eq!(document["payload"]["applied"], false);
    assert_eq!(directory.read(TEST), before, "nothing written");
}

/// In the human format a preview exits 0 and writes nothing.
#[test]
fn a_human_preview_writes_nothing() {
    let directory = case_tree(SORTED);
    let before = directory.read(MAIN);
    let outcome = run_in(directory.path(), &["edit", "imports", MAIN]);
    assert_eq!(outcome.code, 0, "{}", outcome.stderr);
    assert!(!outcome.stdout.is_empty());
    assert_eq!(directory.read(MAIN), before);
}
