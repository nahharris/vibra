//! The status of the process for each ending, and the line it writes
//! (`docs/spec/06-runtime.md`, "Entry outcome"). The positions and the
//! launches are those of `launch`.

use vibra_diagnostics::DiagnosticCode;
use vibra_host::exit::{RuntimeEnding, StatusTarget};
use vibra_host::launch::Ending;
use vibra_ir::authority::Entered;
use vibra_nexus_bridge::{Exit, exit_status, exit_status_on};

use crate::fixture;
use crate::launch::{Line, Profile, Script, launched, positions, profiles};

/// The table of 06 Entry outcome, "Exit status": each ending of the runtime's
/// own, on Linux and macOS and on Windows. Written here from the
/// specification, and nowhere else in the tests.
const SPECIFIED: [(RuntimeEnding, i32, i32); 4] = [
    (RuntimeEnding::DefectTrap, 101, 1001),
    (RuntimeEnding::MemoryExhausted, 102, 1002),
    (RuntimeEnding::FailedStartup, 103, 1003),
    (RuntimeEnding::RefusedAdmission, 104, 1004),
];

/// The status the specification gives `ending` on `target`.
fn specified(target: StatusTarget, ending: Result<u8, RuntimeEnding>) -> i32 {
    match ending {
        Ok(code) => i32::from(code),
        Err(own) => {
            let row = SPECIFIED.iter().find(|row| row.0 == own).unwrap();
            match target {
                StatusTarget::Unix => row.1,
                StatusTarget::Windows => row.2,
            }
        }
    }
}

/// The positions of the table whose status under `table` is not the one the
/// specification gives them on `target`, in `profile`.
fn misplaced(
    profile: Profile,
    target: StatusTarget,
    table: fn(StatusTarget, &Exit) -> i32,
) -> Vec<&'static str> {
    positions()
        .into_iter()
        .filter(|position| {
            let seen = launched(profile, &(position.program)(), position.script);
            table(target, &seen.exit) != specified(target, position.ending)
        })
        .map(|position| position.name)
        .collect()
}

/// `source` without its comments.
fn code_of(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The lines of `code` that state a status: a number of the statuses of either
/// target or of the harness's failure, or a constant or a binding of the type
/// of one.
fn statuses(code: &str) -> Vec<&str> {
    code.lines()
        .filter(|line| {
            let number = line
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .any(|word| {
                    word.parse::<u32>().is_ok_and(|status| {
                        (100..=104).contains(&status) || (1000..=1004).contains(&status)
                    })
                });
            number || line.contains(": i32")
        })
        .collect()
}

/// 06 Entry outcome: "Memory exhaustion, startup failure, and tool failure
/// keep their own categories". One table serves both profiles, on each target,
/// and `vibra_host::exit` is the one place a status is written.
#[test]
fn atk_native_exit_status_table() {
    for target in StatusTarget::ALL {
        for profile in profiles() {
            assert_eq!(
                misplaced(profile, target, exit_status_on),
                Vec::<&str>::new(),
                "{profile:?} on {target:?}"
            );
            // The table is what decides: one that gives a fault of startup the
            // status of a stopped startup is wrong at both of those faults.
            let altered = |target: StatusTarget, exit: &Exit| match exit {
                Exit::Launched(Ending::StartupFault(_)) => {
                    target.status(RuntimeEnding::FailedStartup)
                }
                _ => exit_status_on(target, exit),
            };
            assert_eq!(
                misplaced(profile, target, altered),
                ["a driver fault at acquisition", "a full grant table"],
                "{profile:?} on {target:?}"
            );
        }
    }

    let table = code_of(include_str!("../../../vibra-host/src/exit.rs"));
    for (_, unix, windows) in SPECIFIED {
        for status in [unix, windows] {
            let row = format!("=> {status},");
            assert_eq!(table.matches(&row).count(), 1, "{status}");
        }
    }
    assert!(!table.contains("_ =>"), "the table has a wildcard");
    for source in [
        include_str!("../../src/launcher.rs"),
        include_str!("../../src/entry.rs"),
        include_str!("../../src/generated.rs"),
        include_str!("../../src/admission.rs"),
    ] {
        assert_eq!(statuses(&code_of(source)), Vec::<&str>::new());
    }
    // The scan sees a constant beside the table, and a number in an answer.
    for line in ["const REFUSED: i32 = 4;", "    return 1004;", "    103"] {
        assert_eq!(statuses(line), [line]);
    }
}

/// 06 Entry outcome: an application code is the status unchanged on every
/// platform. On Linux and macOS the four statuses of the runtime are codes a
/// program may return too, so there the status does not say which it was; on
/// Windows no code is one of them.
#[test]
fn every_application_code_is_its_own_status_on_both_targets() {
    for target in StatusTarget::ALL {
        let mut shared = Vec::new();
        for code in 0..=u8::MAX {
            let exit = Exit::Launched(Ending::Entered(Entered::Returned(code)));
            let status = exit_status_on(target, &exit);
            assert_eq!(status, i32::from(code), "{target:?}");
            shared.extend(
                RuntimeEnding::ALL
                    .into_iter()
                    .filter(|own| target.status(*own) == status),
            );
        }
        let collisions: &[RuntimeEnding] = match target {
            StatusTarget::Unix => &RuntimeEnding::ALL,
            StatusTarget::Windows => &[],
        };
        assert_eq!(shared, collisions, "{target:?}");
    }
}

/// The launcher answers for the platform it is built for.
#[test]
fn the_launcher_uses_the_table_of_its_platform() {
    let expected = if cfg!(windows) {
        [1001, 1002, 1003, 1004]
    } else {
        [101, 102, 103, 104]
    };
    assert_eq!(RuntimeEnding::ALL.map(RuntimeEnding::status), expected);
    let stopped = Exit::Launched(Ending::StartupFailed);
    assert_eq!(exit_status(&stopped), expected[2]);
}
/// Only the harness ends with a failure of its own.
#[test]
fn no_source_outside_the_harness_has_its_own_status() {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut scanned = 0;
    for entry in std::fs::read_dir(source).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        let named =
            text.contains("harness_failure") || text.contains("HARNESS_FAILURE");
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
            let trap = RuntimeEnding::DefectTrap.status();
            assert_eq!(exit_status(&seen.exit), trap, "variant {variant}");
            let [line] = seen.lines.as_slice() else {
                panic!("{:?}", seen.lines);
            };
            assert!(is_the_line(line, &expected), "{line}");
        }
    }
}
