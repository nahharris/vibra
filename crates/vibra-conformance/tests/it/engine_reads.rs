//! The engine's filesystem reads, enumerated (M3 step 09).
//!
//! `docs/spec/05-tooling.md`, "One workspace engine": semantic phases consume
//! immutable inputs they are given. Inside `vibra-workspace` every read of
//! the filesystem goes through the one view a capture reads through, the
//! `FileTree` of `src/tree.rs` (`docs/roadmap/v0.0.2/m3/spec-questions.md`,
//! Q51), approval documents included; the subject resolver `src/slot.rs` and
//! the `src/query/` modules name no ambient API at all, since they answer
//! from the capture they are handed.

use std::path::Path;

use crate::ambient_reads::scan::{AMBIENT_PATTERNS, references};
use crate::support::{rust_sources, workspace_root};

/// The calls that read the filesystem: a file's bytes, a directory's
/// listing, an entry's kind, metadata, or canonical path, in the spelling
/// of `std::fs` and of `Path`.
const READ_PATTERNS: &[&str] = &[
    "fs::read",
    "fs::metadata",
    "fs::symlink_metadata",
    "fs::canonicalize",
    "File::open",
    "OpenOptions",
    ".exists()",
    ".try_exists(",
    ".is_file()",
    ".is_dir()",
    ".is_symlink()",
    ".canonicalize()",
    ".read_dir()",
    ".read_link()",
    ".metadata()",
    ".symlink_metadata()",
];

/// The one file of `vibra-workspace/src` that reads the filesystem.
const TREE: &str = "tree.rs";

/// The files of `vibra-workspace/src` that read nothing ambient: the subject
/// resolver and the query modules.
fn answers_from_the_capture(path: &str) -> bool {
    path == "slot.rs" || path.starts_with("query/")
}

/// What `files`, each a path below `vibra-workspace/src` with `/`
/// separators and its source, read outside the one tree: each a
/// `path:line` and the call it names.
fn reads_outside_the_tree(files: &[(String, String)]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, source) in files {
        if path == TREE {
            continue;
        }
        for (line, pattern) in references(source, READ_PATTERNS.iter()) {
            found.push(format!("src/{path}:{line} reads with `{pattern}`"));
        }
        if answers_from_the_capture(path) {
            for (line, pattern) in references(source, AMBIENT_PATTERNS.iter()) {
                found.push(format!("src/{path}:{line} names `{pattern}`"));
            }
        }
    }
    found
}

/// The sources of `vibra-workspace/src`, by their paths below it.
fn engine_sources(root: &Path) -> Vec<(String, String)> {
    let source_root = root.join("crates").join("vibra-workspace").join("src");
    let mut sources = Vec::new();
    rust_sources(&source_root, &mut sources);
    assert!(!sources.is_empty(), "vibra-workspace has no sources");
    sources
        .into_iter()
        .map(|path| {
            let relative = path
                .strip_prefix(&source_root)
                .expect("a source below src")
                .components()
                .map(|component| component.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            let source = std::fs::read_to_string(&path).expect("readable source");
            (relative, source)
        })
        .collect()
}

#[test]
fn the_engine_reads_the_filesystem_through_the_one_tree() {
    let sources = engine_sources(&workspace_root());
    for expected in [TREE, "slot.rs", "query/mod.rs", "query/subject.rs"] {
        assert!(
            sources.iter().any(|(path, _)| path == expected),
            "the scan reaches src/{expected}"
        );
    }
    let tree = sources
        .iter()
        .find(|(path, _)| path == TREE)
        .map(|(_, source)| source.as_str())
        .expect("the tree is scanned");
    assert!(
        !references(tree, READ_PATTERNS.iter()).is_empty(),
        "the scan sees the reads of the one tree"
    );
    let found = reads_outside_the_tree(&sources);
    assert!(
        found.is_empty(),
        "vibra-workspace reads the filesystem outside src/{TREE}:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_resolver_that_reads_a_file_is_reported() {
    let files = [
        (
            TREE.to_owned(),
            "fn read() { let _ = std::fs::read(path); }\n".to_owned(),
        ),
        (
            "slot.rs".to_owned(),
            "pub fn resolve() {\n    let bytes = std::fs::read(path);\n}\n".to_owned(),
        ),
        (
            "query/subject.rs".to_owned(),
            "fn clock() { let _ = std::time::Instant::now(); }\n".to_owned(),
        ),
        (
            "discovery.rs".to_owned(),
            "fn find() { if path.is_file() {} }\n".to_owned(),
        ),
        (
            "semantic.rs".to_owned(),
            "// std::fs::read in a comment reads nothing\n".to_owned(),
        ),
    ];
    assert_eq!(
        reads_outside_the_tree(&files),
        [
            "src/slot.rs:2 reads with `fs::read`",
            "src/slot.rs:2 names `std::fs`",
            "src/slot.rs:2 names `fs::`",
            "src/query/subject.rs:1 names `Instant::now`",
            "src/query/subject.rs:1 names `std::time::Instant`",
            "src/discovery.rs:1 reads with `.is_file()`",
        ]
    );
}
