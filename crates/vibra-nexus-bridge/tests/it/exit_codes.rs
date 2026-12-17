//! The status of the process for each ending, and the line it writes
//! (`docs/spec/06-runtime.md`, "Entry outcome"). The positions and the
//! launches are those of `launch`.

use vibra_diagnostics::DiagnosticCode;
use vibra_host::launch::Ending;
use vibra_nexus_bridge::{Exit, exit_status};

use crate::fixture;
use crate::launch::{Line, Profile, Script, launched, positions, profiles};

/// The positions of the table whose status under `table` is not the one the
/// specification gives them, in `profile`.
fn misplaced(profile: Profile, table: fn(&Exit) -> i32) -> Vec<&'static str> {
    positions()
        .into_iter()
        .filter(|position| {
            let seen = launched(profile, &(position.program)(), position.script);
            table(&seen.exit) != position.status
        })
        .map(|position| position.name)
        .collect()
}

/// The body of [`exit_status`] in `source`, and everything else of it, without
/// comments.
fn split_at_the_table(source: &str) -> (String, String) {
    let code = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let start = code.find("pub fn exit_status(").expect("the table");
    let end = start + code[start..].find("\n}\n").expect("its end");
    let rest = format!("{}{}", &code[..start], &code[end..]);
    (code[start..end].to_owned(), rest)
}

/// The places of `code` that state a status: a number of four digits from 1000
/// to 1004, or a constant or a binding of the type of one.
fn statuses(code: &str) -> Vec<&str> {
    code.lines()
        .filter(|line| {
            let number = line
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .any(|word| {
                    word.parse::<u32>()
                        .is_ok_and(|status| (1000..=1004).contains(&status))
                });
            number || line.contains(": i32")
        })
        .collect()
}

/// 06 Entry outcome: "Memory exhaustion, startup failure, and tool failure
/// keep their own categories and MUST NOT appear as a returned application
/// code." One table serves both profiles, and it is the one place a status is
/// written.
#[test]
fn atk_native_exit_status_table() {
    for profile in profiles() {
        assert_eq!(
            misplaced(profile, exit_status),
            Vec::<&str>::new(),
            "{profile:?}"
        );
        // The table is what decides: one that gives a fault of startup the
        // status of a stopped startup is wrong at both of those faults.
        let altered = |exit: &Exit| match exit {
            Exit::Launched(Ending::StartupFault(_)) => 1003,
            _ => exit_status(exit),
        };
        assert_eq!(
            misplaced(profile, altered),
            ["a driver fault at acquisition", "a full grant table"],
            "{profile:?}"
        );
    }

    let launcher = include_str!("../../src/launcher.rs");
    let (table, rest) = split_at_the_table(launcher);
    for status in ["1001", "1002", "1003", "1004"] {
        assert_eq!(table.matches(status).count(), 1, "{status}");
    }
    assert!(!table.contains("_ =>"), "the table has a wildcard");
    assert_eq!(statuses(&rest), Vec::<&str>::new());
    for source in [
        include_str!("../../src/entry.rs"),
        include_str!("../../src/generated.rs"),
        include_str!("../../src/admission.rs"),
    ] {
        assert_eq!(statuses(source), Vec::<&str>::new());
    }
    // The scan sees a constant beside the table, and a number in an answer.
    for line in ["const REFUSED: i32 = 4;", "    return 1004;", "    1003"] {
        assert_eq!(statuses(line), [line]);
    }
}

/// The value of the harness's own failure is its module's alone.
#[test]
fn no_source_outside_the_harness_has_its_own_status() {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut scanned = 0;
    for entry in std::fs::read_dir(source).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        let named = text.contains("1000") || text.contains("HARNESS_FAILURE");
        assert_eq!(named, path.ends_with("harness.rs"), "{}", path.display());
        scanned += 1;
    }
    assert!(scanned > 5);
}

/// Whether `line` is the one line of `expected`: the code, a space, the
/// message, and, when the location is known, a space and the span.
fn is_the_line(line: &str, expected: &Line) -> bool {
    let Some(rest) = line.strip_prefix(&format!("{} ", expected.code.as_atom())) else {
        return false;
    };
    let message = match expected.location {
        Some(location) => rest.strip_suffix(&format!(" {location}")),
        None => Some(rest).filter(|rest| !rest.contains("..")),
    };
    message.is_some_and(|message| message.contains(expected.message))
}

/// 06 Entry outcome: "The diagnostic is one line: its code, its message, and
/// its location when one is known." The runtime writes nothing to standard
/// output; the harness writes its document there.
#[test]
fn every_ending_of_an_executable_writes_its_one_line() {
    for profile in profiles() {
        for position in positions() {
            let seen = launched(profile, &(position.program)(), position.script);
            let name = format!("{profile:?}, {}", position.name);
            match (&position.line, seen.lines.as_slice()) {
                (None, []) => {}
                (Some(expected), [line]) => {
                    assert!(is_the_line(line, expected), "{name}: {line}");
                }
                (_, lines) => panic!("{name}: {lines:?}"),
            }
            assert_eq!(seen.steps > 0, position.entered, "{name}");
            let document = !matches!(seen.exit, Exit::Refused(_));
            if profile == Profile::System {
                assert_eq!((seen.stdout.as_str(), seen.counters), ("", None));
            } else {
                assert_eq!(!seen.stdout.is_empty(), document, "{name}");
                assert_eq!(seen.counters.is_some(), document, "{name}");
            }
        }
    }
}

/// The form of the line: no colon after the code, the span last, and no span
/// of a diagnostic whose place the launch record does not carry.
#[test]
fn the_form_of_the_line_is_checked() {
    let expected = |location| Line {
        code: DiagnosticCode::ToolUnavailable,
        message: "no driver",
        location,
    };
    let code = DiagnosticCode::ToolUnavailable.as_atom();
    let located = expected(Some("project.vibon:80..84"));
    let line = format!("{code} no driver here project.vibon:80..84");
    assert!(is_the_line(&line, &located));
    assert!(!is_the_line(&line, &expected(None)));
    assert!(is_the_line(
        &format!("{code} no driver here"),
        &expected(None)
    ));
    assert!(!is_the_line(
        &format!("{code}: no driver here"),
        &expected(None)
    ));
    assert!(!is_the_line(&format!("{code} no driver 80..84"), &located));
}

/// No source of the launcher, and no expectation of this file, has the retired
/// spelling or a retired status.
#[test]
fn no_retired_spelling_or_status_is_left() {
    // Assembled here, so that this file holds none of them.
    let retired = [
        ["@command.program", "failed"].join("-"),
        ["EXIT", "COMPLETED"].join("_"),
        ["EXIT", "HOST", "EVENT"].join("_"),
        ["EXIT", "TRAP"].join("_"),
        ["EXIT", "PROGRAM", "FAILED"].join("_"),
        ["EXIT", "ADMISSION", "REFUSED"].join("_"),
        ["launch", "without", "host"].join("_"),
    ];
    for (name, source) in [
        ("launcher.rs", include_str!("../../src/launcher.rs")),
        ("entry.rs", include_str!("../../src/entry.rs")),
        ("lib.rs", include_str!("../../src/lib.rs")),
        ("exit_codes.rs", include_str!("exit_codes.rs")),
    ] {
        for spelling in &retired {
            assert!(!source.contains(spelling), "{name} has `{spelling}`");
        }
    }
}

/// 06 Entry outcome: the entry's "result is `ExitCode`". A value of a variant,
/// as a `Bool` and the `err` of a `Result` are, is none: whatever its variant,
/// the launch ends in the defect of an invalid checked program with no origin,
/// and is neither a completion nor a program failure.
#[test]
fn no_variant_of_a_result_decides_how_an_entry_ended() {
    let expected = Line {
        code: DiagnosticCode::RuntimeInvalidCheckedProgram,
        message: "no `ExitCode`",
        location: None,
    };
    for profile in profiles() {
        for variant in [0, 1, 2] {
            let fixture = fixture::entry_enum(variant);
            let seen = launched(profile, &fixture, Script::Faithful);
            assert_eq!(exit_status(&seen.exit), 1001, "variant {variant}");
            let [line] = seen.lines.as_slice() else {
                panic!("{:?}", seen.lines);
            };
            assert!(is_the_line(line, &expected), "{line}");
        }
    }
}
