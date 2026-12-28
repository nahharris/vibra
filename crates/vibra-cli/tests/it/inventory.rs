//! The inventory is the one table: one row per line of the command surface,
//! read by the parser, `help`, and the unavailable outcome.

use std::path::Path;

use serde_json::{Value, json};
use vibra_cli::args::parse;
use vibra_cli::inventory::{LINES, OPERATION_PROFILES, capabilities, profile_of};

use crate::support::{TempDir, envelope, envelope_in};

/// The specification chapter the command surface is written in.
const TOOLING: &str = include_str!("../../../../docs/spec/05-tooling.md");

/// The command lines of the specification's "Command surface" block, after
/// `vibra [GLOBAL...] `.
fn specified_lines() -> Vec<String> {
    let section = TOOLING
        .split("## Command surface")
        .nth(1)
        .expect("the chapter has a command surface");
    let block = section
        .split("```text")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("the command surface has a code block");
    block
        .lines()
        .filter_map(|line| line.strip_prefix("vibra [GLOBAL...] "))
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_manual_covers_each_command_in_inventory_order() {
    let table = include_str!("../../../../docs/manual/tooling.md")
        .split_once("## Command inventory")
        .expect("manual inventory")
        .1
        .split_once("| --- | --- | --- | --- |")
        .expect("inventory header")
        .1
        .trim_start()
        .lines()
        .take_while(|line| line.starts_with('|'))
        .collect::<Vec<_>>();
    let fields = |values: &[String]| {
        if values.is_empty() {
            "—".to_owned()
        } else {
            format!("`{}`", values.join("`, `"))
        }
    };
    let rows = capabilities()
        .into_iter()
        .map(|row| {
            let supported = if row.supported { "Yes" } else { "No" };
            format!(
                "| `{}` | {supported} | {} | {} |",
                row.command,
                fields(&row.operations),
                fields(&row.profiles)
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(table, rows);
}

#[test]
fn the_inventory_has_one_row_per_line_of_the_command_surface() {
    let specified = specified_lines();
    assert_eq!(specified.len(), 24);
    let rows = LINES
        .iter()
        .map(|line| line.synopsis.to_owned())
        .collect::<Vec<_>>();
    assert_eq!(rows, specified);
}

#[test]
fn every_parsed_command_has_an_inventory_row() {
    for (position, line) in LINES.iter().enumerate() {
        let mut arguments = line
            .words
            .iter()
            .map(|word| (*word).into())
            .collect::<Vec<_>>();
        for index in 0..line.required {
            arguments.push(match (index, line.first_operand.first()) {
                (0, Some(kind)) => (*kind).into(),
                _ => "x".into(),
            });
        }
        let invocation = parse(&arguments, Path::new(".")).expect("a well-formed line");
        assert!(
            std::ptr::eq(invocation.line, &LINES[position]),
            "{:?} selects its own row",
            line.words
        );
    }
    for spelling in ["--help", "-h"] {
        let invocation = parse(&[spelling.into()], Path::new(".")).expect("help");
        assert_eq!(invocation.line.name(), "help");
    }
}

/// `docs/spec/05-tooling.md`, "Command surface": a known command the tool does
/// not yet support is unavailable whatever its operands hold. The lines the
/// specification batch of M3 adds are such commands until their steps land.
/// `reference` is supported, every kind of it; `approve` is supported, and
/// its `--write` is tested in `approve_write.rs`; the written edits are supported
/// with their `--write` (step 19), so a line with `--write` is answered as
/// its preview is when it writes nothing, and never as unavailable.
#[test]
fn the_written_edit_lines_are_answered_as_their_previews() {
    let lines: [&[&str]; 4] = [
        &["edit", "insert", "@a", "not VIBON"],
        &["edit", "remove", "@a.b"],
        &["edit", "plan", "[]"],
        &["edit", "replace", "src/a.vib:4", "x"],
    ];
    let outside = TempDir::new("inventory-written-edits");
    for line in lines {
        let mut preview = vec!["--format", "json"];
        preview.extend_from_slice(line);
        let mut written = preview.clone();
        written.push("--write");
        let (code, document) = envelope_in(outside.path(), &written);
        let (preview_code, preview_document) = envelope_in(outside.path(), &preview);
        assert_ne!(document["result"], "@command.unavailable", "{written:?}");
        assert_eq!(code, preview_code, "{written:?}: {document}");
        assert_eq!(document, preview_document, "{written:?}");
    }
}

#[test]
fn the_capabilities_are_the_rows() {
    let capabilities = capabilities();
    assert_eq!(capabilities.len(), LINES.len());
    for (capability, line) in capabilities.iter().zip(&LINES) {
        assert_eq!(capability.command, line.name());
        assert_eq!(capability.supported, line.supported);
    }
}

/// The profile table of the diagnostics chapter: each row's profile and the
/// case operations it lists as its own.
fn specified_profiles() -> Vec<(String, String)> {
    let chapter =
        include_str!("../../../../docs/spec/07-diagnostics-and-conformance.md");
    let section = chapter
        .split("## Conformance profiles")
        .nth(1)
        .expect("the chapter has the profile table");
    let mut rows = Vec::new();
    for line in section.lines().skip_while(|line| !line.starts_with("| `")) {
        let Some(cells) = line.strip_prefix('|') else {
            break;
        };
        let cells = cells.split('|').map(str::trim).collect::<Vec<_>>();
        let profile = cells[0].trim_matches('`');
        for operation in cells[2].split(", ") {
            if let Some(operation) = operation
                .strip_prefix('`')
                .and_then(|rest| rest.strip_suffix('`'))
            {
                rows.push((operation.to_owned(), profile.to_owned()));
            }
        }
    }
    rows
}

#[test]
fn the_operation_table_is_the_profile_table_of_the_chapter_and_help() {
    let mut expected = specified_profiles();
    assert_eq!(expected.len(), 13, "{expected:?}");
    assert_eq!(profile_of("workspaceBuild"), Some("nativeV1"));
    expected.push(("help".to_owned(), "toolingV2".to_owned()));
    expected.push(("reference".to_owned(), "toolingV2".to_owned()));
    let mut table = OPERATION_PROFILES
        .iter()
        .map(|(operation, profile)| ((*operation).to_owned(), (*profile).to_owned()))
        .collect::<Vec<_>>();
    expected.sort();
    table.sort();
    assert_eq!(table, expected);
}

/// The profiles of a supported command are those of its operations; the
/// three lists of an unsupported one are empty (05 "Command payloads",
/// `CommandCapability`), whatever its row will offer.
#[test]
fn inventory_derived_from_the_profiles() {
    let capabilities = capabilities();
    for (capability, line) in capabilities.iter().zip(&LINES) {
        let derived = line
            .operations
            .iter()
            .map(|operation| profile_of(operation).expect("a known operation"))
            .collect::<Vec<_>>();
        if line.supported {
            assert_eq!(capability.profiles, derived, "{}", capability.command);
        } else {
            assert!(capability.operations.is_empty(), "{}", capability.command);
            assert!(capability.profiles.is_empty(), "{}", capability.command);
            assert!(capability.schema_ids.is_empty(), "{}", capability.command);
        }
    }
}

/// The seams of step 02: `eval`, every `edit` subcommand, and `reference`
/// offer their case operations once supported, each of a known profile;
/// `query` offers its operation; `help` lists the supported commands, and
/// the three lists of every unsupported command stay empty.
#[test]
fn the_new_rows_name_their_operations_and_help_is_unchanged() {
    for line in &LINES {
        let expected: &[&str] = match line.words {
            ["eval"] => &["eval"],
            ["edit", _] => &["edit"],
            ["reference"] => &["reference"],
            ["fmt"] => &["format"],
            ["check"] => &["workspaceCheck"],
            ["lint"] => &["workspaceCheck", "edit"],
            ["test"] => &["workspaceTest"],
            ["run"] => &["workspaceRun"],
            ["build"] => &["workspaceBuild"],
            ["query"] => &["query"],
            ["help"] => &["help"],
            _ => &[],
        };
        assert_eq!(line.operations, expected, "{:?}", line.words);
        for operation in line.operations {
            assert!(profile_of(operation).is_some(), "{operation}");
        }
    }
    let (code, document) = envelope(&["--format", "json", "help"]);
    assert_eq!(code, 0);
    let listed = document["payload"]["capabilities"]
        .as_array()
        .expect("capabilities")
        .iter()
        .map(|capability| {
            (
                capability["command"].as_str().expect("a name").to_owned(),
                capability["supported"].as_bool().expect("a flag"),
                capability["operations"].clone(),
                capability["profiles"].clone(),
            )
        })
        .collect::<Vec<_>>();
    let supported = [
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
        "help",
    ];
    assert_eq!(listed.len(), 24);
    for (command, flag, operations, profiles) in listed {
        assert_eq!(flag, supported.contains(&command.as_str()), "{command}");
        if !flag {
            assert_eq!(operations, json!([]), "{command}");
            assert_eq!(profiles, json!([]), "{command}");
        }
    }
}

/// 05 "Command surface": every mutating command, a line with `--write`,
/// takes `--expect-revision DIGEST`; `check`, `test`, `run`, and every
/// mutating command take `--expect-approval DIGEST`; each at most once, and
/// no other line takes either.
#[test]
fn the_expectations_belong_to_their_lines() {
    for line in &LINES {
        let named = |name: &str| line.options.iter().any(|option| option.name == name);
        let mutating = named("--write");
        let pinned = mutating || matches!(line.words, ["check" | "test" | "run"]);
        assert_eq!(named("--expect-revision"), mutating, "{:?}", line.words);
        assert_eq!(named("--expect-approval"), pinned, "{:?}", line.words);
        for option in line.options {
            if option.name.starts_with("--expect-") {
                assert!(option.takes_value && !option.repeatable, "{}", option.name);
            }
        }
    }
    let digest = format!("sha256:{}", "ab".repeat(32));
    let pin = format!("sha256:{}", "cd".repeat(32));
    let invocation = parse(
        &[
            "edit".into(),
            "imports".into(),
            "src/app/main.vib".into(),
            "--expect-revision".into(),
            digest.clone().into(),
            "--expect-approval".into(),
            pin.clone().into(),
        ],
        Path::new("."),
    )
    .expect("a well-formed line");
    let expectations = invocation.expectations();
    assert_eq!(expectations.revision.as_deref(), Some(digest.as_str()));
    assert_eq!(expectations.approval.as_deref(), Some(pin.as_str()));
    let plain = parse(&["check".into()], Path::new(".")).expect("a well-formed line");
    assert_eq!(
        plain.expectations(),
        vibra_workspace::Expectations::default()
    );
}

/// No row of the inventory names a profile by hand: the `Line` record has no
/// field for one, and the source of the inventory spells a profile only in
/// the operation table.
#[test]
fn no_command_names_a_profile_by_hand() {
    let source = include_str!("../../src/inventory.rs");
    let table = source
        .split("pub static OPERATION_PROFILES")
        .nth(1)
        .and_then(|rest| rest.split("];").next())
        .expect("the operation table");
    let outside = source.replacen(table, "", 1);
    for profile in [
        "readerV2",
        "staticV2",
        "interpreterV2",
        "toolingV2",
        "nativeV1",
        "fullV2",
    ] {
        assert!(
            !outside.contains(&format!("\"{profile}\"")),
            "`{profile}` is named outside the operation table"
        );
    }
}

#[test]
fn the_envelope_schema_names_exactly_the_commands_of_the_inventory() {
    let schema: Value =
        serde_json::from_str(vibra_schema::COMMAND_RESULT_SCHEMA).expect("valid JSON");
    let mut named = schema["properties"]["command"]["enum"]
        .as_array()
        .expect("the command enum")
        .iter()
        .map(|name| name.as_str().expect("a string").to_owned())
        .collect::<Vec<_>>();
    assert_eq!(named.first().map(String::as_str), Some(""));
    named.remove(0);
    let mut inventory = LINES.iter().map(|line| line.name()).collect::<Vec<_>>();
    named.sort();
    inventory.sort();
    assert_eq!(named, inventory);
}
