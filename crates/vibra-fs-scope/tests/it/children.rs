//! Every child process of this test binary starts through
//! [`crate::start_child`], so a test that holds [`crate::NoChildStarting`]
//! knows that no child is being started meanwhile. The scan reads the
//! sources of this directory and reports any other start of a `Command`.

use std::fs;
use std::path::Path;

/// The file and the function that hold the one start.
const START_FILE: &str = "windows.rs";
const START_FUNCTION: &str = "pub(crate) fn start_child(";

/// The calls that start a `Command`, written without their dot or path so
/// that this file names none of them. The first is the one `start_child`
/// makes.
const STARTS: [&str; 3] = ["spawn", "output", "status"];

/// The call `start_child` makes, as a source writes it.
fn the_start() -> String {
    format!(".{}()", STARTS[0])
}

/// Every Rust source of this directory, by its name relative to it, with
/// its lines; a comment line is blank, so the numbers stay those of the
/// file.
fn test_sources() -> Vec<(String, Vec<String>)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("it");
    let mut pending = vec![root.clone()];
    let mut sources = Vec::new();
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let relative = path
                    .strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                let lines = fs::read_to_string(&path)
                    .unwrap()
                    .lines()
                    .map(|line| {
                        if line.trim_start().starts_with("//") {
                            String::new()
                        } else {
                            line.to_owned()
                        }
                    })
                    .collect();
                sources.push((relative, lines));
            }
        }
    }
    sources.sort();
    sources
}

/// Every start of a `Command` in `sources` but the one in `start_child`,
/// and a line when `start_child` does not start exactly one child.
fn stray_starts(sources: &[(String, Vec<String>)]) -> Vec<String> {
    let calls = STARTS
        .iter()
        .flat_map(|name| [format!(".{name}()"), format!("Command::{name}")])
        .collect::<Vec<_>>();
    let mut found = Vec::new();
    let mut inside = 0;
    for (path, lines) in sources {
        let mut in_start = false;
        for (number, line) in lines.iter().enumerate() {
            if path == START_FILE && line.starts_with(START_FUNCTION) {
                in_start = true;
            }
            for call in calls.iter().filter(|call| line.contains(call.as_str())) {
                if in_start && *call == the_start() {
                    inside += 1;
                } else {
                    found.push(format!(
                        "{path}:{}: `{call}` starts a child process outside \
                         `start_child`: {}",
                        number + 1,
                        line.trim()
                    ));
                }
            }
            if in_start && line == "}" {
                in_start = false;
            }
        }
    }
    if inside != 1 {
        found.push(format!(
            "`start_child` in {START_FILE} starts {inside} children, not one"
        ));
    }
    found
}

#[test]
fn every_child_starts_through_start_child() {
    let sources = test_sources();
    assert!(sources.iter().any(|(path, _)| path == START_FILE));
    assert!(sources.iter().any(|(path, _)| path == "publish.rs"));
    let found = stray_starts(&sources);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The scan reports a child started by hand, by each of the calls, and a
/// `start_child` that starts none.
#[test]
fn a_stray_start_is_reported() {
    let mut sources = test_sources();
    sources.push((
        "stray.rs".to_owned(),
        STARTS
            .iter()
            .map(|name| format!("    let child = Command::new(\"true\").{name}();"))
            .collect(),
    ));
    let found = stray_starts(&sources);
    assert_eq!(found.len(), 3, "{found:#?}");
    for (number, name) in STARTS.iter().enumerate() {
        assert!(
            found[number].starts_with(&format!("stray.rs:{}: `.{name}()`", number + 1)),
            "{found:#?}"
        );
    }

    let mut sources = test_sources();
    for (path, lines) in &mut sources {
        if path == START_FILE {
            for line in lines.iter_mut() {
                *line = line.replace(&the_start(), ".id()");
            }
        }
    }
    let found = stray_starts(&sources);
    assert_eq!(
        found,
        [format!(
            "`start_child` in {START_FILE} starts 0 children, not one"
        )]
    );
}
