//! The audit of the crate's `unsafe` in
//! `docs/roadmap/v0.0.3/m2/filesystem-audit.md` has one row for each site, in
//! the order of the sources, and each row names what is there: the function
//! that holds the site and tests that exist.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const AUDIT: &str =
    include_str!("../../../../docs/roadmap/v0.0.3/m2/filesystem-audit.md");

/// Every Rust source below `dir`, in the order of the paths.
fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut waiting = vec![dir.to_path_buf()];
    while let Some(dir) = waiting.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                waiting.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The words of `line` without its comment, as identifiers are cut.
fn words(line: &str) -> impl Iterator<Item = &str> {
    line.split("//")
        .next()
        .unwrap_or_default()
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|word| !word.is_empty())
}

/// The name of the function `line` begins, when it begins one.
fn function(line: &str) -> Option<&str> {
    words(line).skip_while(|word| *word != "fn").nth(1)
}

/// The `unsafe` words of the code of `source`, each with the function it is
/// in. A site is numbered in its file, so that a moved line changes no row.
fn unsafe_sites(file: &str, source: &str) -> Vec<(String, String)> {
    let mut within = String::new();
    let mut sites = Vec::new();
    for line in source.lines() {
        if let Some(name) = function(line) {
            within = name.to_owned();
        }
        for _ in words(line).filter(|word| *word == "unsafe") {
            sites.push((format!("{file}#{}", sites.len() + 1), within.clone()));
        }
    }
    sites
}

/// A row of the audit: its site, its function, and the names of its tests.
struct Row<'a> {
    site: &'a str,
    function: &'a str,
    tests: Vec<&'a str>,
}

/// The texts of `cell` between backticks.
fn quoted(cell: &str) -> Vec<&str> {
    cell.split('`').skip(1).step_by(2).collect()
}

fn rows() -> Vec<Row<'static>> {
    AUDIT
        .lines()
        .filter_map(|line| {
            let cells: Vec<_> = line
                .strip_prefix("| ")?
                .trim_end_matches('|')
                .split(" | ")
                .map(str::trim)
                .collect();
            let site = *quoted(cells[0]).first()?;
            site.contains(".rs#").then(|| {
                assert_eq!(cells.len(), 5, "{site}: five cells");
                assert!(cells.iter().all(|cell| !cell.is_empty()), "{site}");
                Row {
                    site,
                    function: quoted(cells[1])[0],
                    tests: quoted(cells[4]),
                }
            })
        })
        .collect()
}

#[test]
fn every_unsafe_site_has_an_audit_row() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut sites = Vec::new();
    for path in sources(&root) {
        let file = path.strip_prefix(&root).unwrap().to_str().unwrap();
        let source = fs::read_to_string(&path).unwrap();
        sites.extend(unsafe_sites(&file.replace('\\', "/"), &source));
    }
    let rows: Vec<_> = rows()
        .iter()
        .map(|row| (row.site.to_owned(), row.function.to_owned()))
        .collect();
    assert!(!sites.is_empty());
    assert_eq!(sites, rows);
}

#[test]
fn every_audit_row_names_tests_that_exist() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut functions = BTreeSet::new();
    // The host driver is the one caller of `is_regular_file`.
    for name in ["vibra-fs-scope", "vibra-host"] {
        for path in sources(&crates.join(name)) {
            let source = fs::read_to_string(path).unwrap();
            let mut test = false;
            for line in source.lines() {
                test |= line.trim() == "#[test]";
                if let Some(function) = function(line)
                    && std::mem::take(&mut test)
                {
                    functions.insert(function.to_owned());
                }
            }
        }
    }
    for row in rows() {
        assert!(!row.tests.is_empty(), "{}: a test", row.site);
        for test in row.tests {
            assert!(functions.contains(test), "{}: no test `{test}`", row.site);
        }
    }
}

/// The control of the reading: comments hold no site, and a second one on a
/// line counts.
#[test]
fn a_site_is_read_with_its_function() {
    let source = "// unsafe\nfn first() {\n    unsafe {} unsafe {} // unsafe\n}\nunsafe fn second() {}\n";
    let expected = [
        ("a.rs#1", "first"),
        ("a.rs#2", "first"),
        ("a.rs#3", "second"),
    ]
    .map(|(site, function)| (site.to_owned(), function.to_owned()));
    assert_eq!(unsafe_sites("a.rs", source), expected);
}
