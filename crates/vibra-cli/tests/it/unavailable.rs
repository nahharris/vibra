//! The unavailable outcome of a known command no step has landed.

use serde_json::json;
use vibra_cli::inventory::LINES;

use crate::support::{envelope, run};

#[test]
fn unavailable_command() {
    let (code, document) = envelope(&["--format", "json", "build"]);
    assert_eq!(code, 4);
    assert_eq!(document["command"], "build");
    assert_eq!(document["status"], "unsupported");
    assert_eq!(document["result"], "@command.unavailable");
    assert_eq!(document["workspaceRevision"], json!(null));
    assert_eq!(document["payload"], json!({}));
    let diagnostics = document["diagnostics"].as_array().expect("diagnostics");
    assert_eq!(diagnostics.len(), 1);
    let diagnostic = &diagnostics[0];
    assert_eq!(diagnostic["code"], "@tool.unavailable");
    assert_eq!(diagnostic["level"], "@error");
    // No span: a failure with no location.
    assert_eq!(
        diagnostic["primarySpan"],
        json!({
            "sourceId": null, "start": 0, "end": 0,
            "startPosition": {"line": 1, "column": 1},
            "endPosition": {"line": 1, "column": 1}
        })
    );
    assert_eq!(diagnostic["related"], json!([]));
    assert_eq!(diagnostic["fixes"], json!([]));
    let notes = diagnostic["notes"].as_array().expect("notes");
    assert!(
        notes
            .iter()
            .any(|note| note.as_str().is_some_and(|text| text.contains("`build`"))),
        "a note names the command: {notes:?}"
    );
}

/// A well-formed command line for `line`: its words, a spelling of the first
/// operand when the line fixes them, and a placeholder for every other
/// required operand.
fn sample(line: &vibra_cli::inventory::Line) -> Vec<String> {
    let mut arguments = vec!["--format".to_owned(), "json".to_owned()];
    arguments.extend(line.words.iter().map(|word| (*word).to_owned()));
    for position in 0..line.required {
        arguments.push(match (position, line.first_operand.first()) {
            (0, Some(kind)) => (*kind).to_owned(),
            _ => "x".to_owned(),
        });
    }
    arguments
}

#[test]
fn unavailable_each() {
    let mut checked = 0;
    for line in LINES.iter().filter(|line| !line.supported) {
        let arguments = sample(line);
        let arguments = arguments.iter().map(String::as_str).collect::<Vec<_>>();
        let (code, document) = envelope(&arguments);
        assert_eq!(code, 4, "{arguments:?}");
        assert_eq!(document["command"], line.name().as_str(), "{arguments:?}");
        assert_eq!(document["status"], "unsupported");
        assert_eq!(document["result"], "@command.unavailable");
        assert_eq!(document["diagnostics"][0]["code"], "@tool.unavailable");
        assert_eq!(document["payload"], json!({}));
        checked += 1;
    }
    assert_eq!(
        checked, 7,
        "every line of the inventory but `help`, `fmt`, `check`, `lint`, `test`, `run`, `approve`, \
         `eval`, `query`, `reference`, the written edits, `edit rename`, `edit imports`, and `edit fix`"
    );
}

#[test]
fn well_formed_lines_with_operands_and_options_are_unavailable() {
    let lines: [&[&str]; 13] = [
        &["project", "init"],
        &["project", "init", "dest"],
        &["project", "inspect"],
        &["project", "add", "target", "(record name: @app)", "--write"],
        &["project", "remove", "dependency", "@lib", "--write"],
        &["project", "sync"],
        &["build", "@app"],
        &["build"],
        &["build", "@app", "--target", "x86_64-pc-windows-msvc"],
        &["project", "remove", "target", "@app"],
        &["mcp"],
        &["mcp", "--read-only", "x"],
        &["check", "--write-nothing"],
    ];
    for line in &lines[..12] {
        let mut arguments = vec!["--format", "json"];
        arguments.extend_from_slice(line);
        let (code, document) = envelope(&arguments);
        assert_eq!(code, 4, "{arguments:?}");
        assert_eq!(document["result"], "@command.unavailable");
    }
    // The last row is not well formed: it names an option no line has.
    let mut arguments = vec!["--format", "json"];
    arguments.extend_from_slice(lines[12]);
    assert_eq!(run(&arguments).code, 2);
}

#[test]
fn unavailable_in_human_format_is_one_line_on_standard_error() {
    let outcome = run(&["build", "@app"]);
    assert_eq!(outcome.code, 4);
    assert!(outcome.stdout.is_empty());
    assert_eq!(outcome.stderr.lines().count(), 1, "{:?}", outcome.stderr);
    assert!(outcome.stderr.starts_with("@error @tool.unavailable:"));
    assert!(outcome.stderr.contains("`build`"));
}

#[test]
fn the_program_arguments_of_run_are_every_token_after_the_separator() {
    let invocation = vibra_cli::args::parse(
        &["run", "@app", "--", "-x", "--", "--write"].map(Into::into),
        std::path::Path::new("."),
    )
    .expect("a well-formed line");
    assert_eq!(invocation.operands, ["@app"]);
    assert_eq!(invocation.program_arguments, ["-x", "--", "--write"]);
    assert!(invocation.options.is_empty());
    let bare = vibra_cli::args::parse(
        &["run", "--"].map(Into::into),
        std::path::Path::new("."),
    )
    .expect("a well-formed line");
    assert!(bare.program_arguments.is_empty());
}

/// 05 "Command surface": a well-formed line of an unsupported command is
/// unavailable whatever its operands hold, the options of the line's
/// grammar included; a repeated single option, or an option the line does
/// not take, is invalid input.
#[test]
fn the_expectations_are_grammar_and_unavailable_lines_stay_unavailable() {
    let unavailable: [&[&str]; 2] = [
        &[
            "project",
            "remove",
            "dependency",
            "@lib",
            "--expect-revision",
            "sha256:00",
        ],
        &[
            "project",
            "remove",
            "target",
            "@app",
            "--expect-approval",
            "sha256:00",
            "--write",
        ],
    ];
    for line in unavailable {
        let mut arguments = vec!["--format", "json"];
        arguments.extend_from_slice(line);
        let (code, document) = envelope(&arguments);
        assert_eq!(code, 4, "{arguments:?}: {document}");
        assert_eq!(document["result"], "@command.unavailable", "{arguments:?}");
        assert_eq!(document["diagnostics"][0]["code"], "@tool.unavailable");
    }
    // The repeated option is a digest each time, so that the repetition is
    // what is invalid (RI-14).
    let digest = format!("sha256:{}", "0".repeat(64));
    let invalid: [&[&str]; 3] = [
        &[
            "edit",
            "imports",
            "src/app/main.vib",
            "--expect-revision",
            &digest,
            "--expect-revision",
            &digest,
        ],
        &["query", "@workspace", "--expect-approval", "sha256:00"],
        &["reference", "card", "--expect-revision", "sha256:00"],
    ];
    for line in invalid {
        let mut arguments = vec!["--format", "json"];
        arguments.extend_from_slice(line);
        let (code, document) = envelope(&arguments);
        assert_eq!(code, 2, "{arguments:?}: {document}");
        assert_eq!(document["result"], "@command.invalidInput", "{arguments:?}");
        assert_eq!(document["diagnostics"], json!([]), "{arguments:?}");
    }
}

/// Q40: with no approval to compare, `--expect-approval` refuses `check`
/// with the one `@project.staleApproval` and nothing else, from the same
/// revision as the check without it.
#[test]
fn check_under_a_pin_with_no_approval_is_refused() {
    let tree = crate::support::TempDir::project(
        "pinned-check",
        crate::support::LIBRARY,
        &[(
            "src/app/main.vib",
            "fn f returns r: I32 do return 1i32 endfn\n",
        )],
    );
    let (plain_code, plain) =
        crate::support::envelope_in(tree.path(), &["--format", "json", "check"]);
    // A digest, so that the operand is not invalid input (RI-14), naming
    // no approval.
    let nobody = format!("sha256:{}", "0".repeat(64));
    let (code, pinned) = crate::support::envelope_in(
        tree.path(),
        &["--format", "json", "check", "--expect-approval", &nobody],
    );
    assert_eq!((plain_code, code), (0, 1));
    assert_eq!(pinned["result"], "@command.diagnostics");
    assert_eq!(crate::support::codes(&pinned), ["@project.staleApproval"]);
    assert_eq!(pinned["workspaceRevision"], plain["workspaceRevision"]);
}

/// The seams of step 02: each `edit` subcommand that plans one operation
/// names a kind of the operation table of `vibra_workspace::edit`, so its
/// planner is reached through the table: written for `replace`, `insert`,
/// and `remove`, derived for the others. The table has an arm for every
/// kind, so a kind without a planner does not compile.
#[test]
fn every_edit_subcommand_plans_through_the_table() {
    use vibra_cli::edit::{fix, imports, insert, remove, rename, replace};
    use vibra_workspace::edit::{Planner, planner};
    for (kind, written) in [
        (replace::KIND, true),
        (insert::KIND, true),
        (remove::KIND, true),
        (rename::KIND, false),
        (imports::KIND, false),
        (fix::KIND, false),
    ] {
        assert_eq!(
            matches!(planner(kind), Planner::Written),
            written,
            "{kind:?}"
        );
    }
}
