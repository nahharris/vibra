//! The engine's filesystem writes, enumerated (M3 step 19).
//!
//! `docs/spec/05-tooling.md`, "Transactional edit plans", and
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q15, Q17, Q54, Q56: inside
//! `vibra-workspace` every call that creates, writes, renames, locks, or
//! removes a file or a directory is in the coordination of `edit/
//! coordination.rs` or the commit of `edit/apply.rs`. The commit creates
//! nothing but the directories a plan needs and the reserved files, the
//! coordination creates nothing but a coordination file, and the only
//! removal is a reserved file or a destination the plan removes, the only
//! rename a reserved file over or into its destination. A file the crate
//! declares under `#[cfg(test)]` builds the fixtures of its unit tests and is
//! no part of the engine.

use std::path::Path;

use crate::ambient_reads::scan::{outside_test_modules, references};
use crate::support::{rust_sources, workspace_root};

/// The calls that create, write, rename, lock, or remove a file or a
/// directory, in the spelling of `std::fs` and of `vibra-fs-scope`.
const WRITE_PATTERNS: &[&str] = &[
    "fs::write",
    "fs::rename",
    "fs::remove_file",
    "fs::remove_dir",
    "fs::create_dir",
    "fs::copy",
    "fs::hard_link",
    "fs::soft_link",
    "fs::symlink(",
    "symlink_file(",
    "symlink_dir(",
    "File::create",
    "OpenOptions",
    "set_permissions",
    ".set_len(",
    ".create_new(",
    ".create_for_publish(",
    ".create_directory(",
    ".rename_into(",
    ".remove_file(",
    ".write_all(",
    ".lock(",
    "LockMode::",
];

/// The coordination of the packages a command holds.
const COORDINATION: &str = "edit/coordination.rs";

/// The commit of a plan.
const APPLY: &str = "edit/apply.rs";

/// The calls each file of the write path may make, each with the spelling
/// of its argument: what it creates, renames, or removes (03 rule 4).
const ADMITTED: &[(&str, &str)] = &[
    (COORDINATION, ".create_new(COORDINATION)"),
    (COORDINATION, "LockMode::"),
    (COORDINATION, ".lock("),
    (APPLY, ".create_directory(name)"),
    (APPLY, ".create_for_publish(&reserved)"),
    (APPLY, ".write_all(bytes)"),
    (APPLY, ".rename_into(parent, leaf, RenameMode::Replace)"),
    (APPLY, ".rename_into(parent, leaf, RenameMode::NoReplace)"),
    (APPLY, ".remove_file(leaf)"),
    (APPLY, ".remove_file(&reserved)"),
    (APPLY, ".remove_file(&reserved_name(destination.leaf()))"),
];

/// The modules `lib` declares under `#[cfg(test)]`, as file paths below
/// `src`.
fn test_only_files(lib: &str) -> Vec<String> {
    let kept = outside_test_modules(lib)
        .into_iter()
        .map(|(number, _)| number)
        .collect::<Vec<_>>();
    lib.lines()
        .enumerate()
        .filter(|(index, _)| !kept.contains(&(index + 1)))
        .filter_map(|(_, line)| {
            let line = line.trim();
            let name = line
                .strip_prefix("pub(crate) mod ")
                .or_else(|| line.strip_prefix("pub mod "))
                .or_else(|| line.strip_prefix("mod "))?;
            Some(format!("{}.rs", name.strip_suffix(';')?))
        })
        .collect()
}

/// What `files`, each a path below `vibra-workspace/src` with `/`
/// separators and its source, write outside the write path, and what the
/// write path creates, renames, or removes beyond what it admits: each a
/// `path:line` and the call it names.
fn writes_outside_the_write_path(files: &[(String, String)]) -> Vec<String> {
    let lib = files
        .iter()
        .find(|(path, _)| path == "lib.rs")
        .map_or("", |(_, source)| source.as_str());
    let tests = test_only_files(lib);
    let mut found = Vec::new();
    for (path, source) in files {
        if tests.contains(path) {
            continue;
        }
        let write_path = path == COORDINATION || path == APPLY;
        for (line, pattern) in references(source, WRITE_PATTERNS.iter()) {
            if !write_path {
                found.push(format!("src/{path}:{line} writes with `{pattern}`"));
                continue;
            }
            let text = source.lines().nth(line - 1).unwrap_or_default();
            let admitted = ADMITTED
                .iter()
                .any(|(file, call)| file == path && text.contains(call));
            if !admitted {
                found.push(format!(
                    "src/{path}:{line} calls `{pattern}` beyond what the write path admits"
                ));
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

/// `ATK-edit-apply-no-create-no-remove`: the engine writes through the
/// coordination and the commit alone, and they create, rename, and remove
/// only what the write path admits.
#[test]
fn the_engine_writes_through_the_coordination_and_the_commit_alone() {
    let sources = engine_sources(&workspace_root());
    for expected in [COORDINATION, APPLY, "lib.rs", "query/index.rs", "slot.rs"] {
        assert!(
            sources.iter().any(|(path, _)| path == expected),
            "the scan reaches src/{expected}"
        );
    }
    for file in [COORDINATION, APPLY] {
        let source = sources
            .iter()
            .find(|(path, _)| path == file)
            .map(|(_, source)| source.as_str())
            .expect("the write path is scanned");
        assert!(
            !references(source, WRITE_PATTERNS.iter()).is_empty(),
            "the scan sees the writes of src/{file}"
        );
    }
    let found = writes_outside_the_write_path(&sources);
    assert!(
        found.is_empty(),
        "vibra-workspace writes outside its write path:\n{}",
        found.join("\n")
    );
}

/// `ATK-edit-writers-enumerated`: a query module that writes a file and a
/// resolver that creates one are each reported; so is a removal or a
/// creation the write path does not admit.
#[test]
fn a_writer_outside_the_write_path_is_reported() {
    let files = [
        (
            "lib.rs".to_owned(),
            "pub mod query;\n#[cfg(test)]\nmod test_tree;\n".to_owned(),
        ),
        (
            "query/index.rs".to_owned(),
            "fn save() {\n    std::fs::write(path, bytes);\n}\n".to_owned(),
        ),
        (
            "slot.rs".to_owned(),
            "fn touch() { let _ = std::fs::File::create(path); }\n".to_owned(),
        ),
        (
            "test_tree.rs".to_owned(),
            "fn fixture() { std::fs::write(path, text); }\n".to_owned(),
        ),
        (
            APPLY.to_owned(),
            "fn publish() {\n    parent.remove_file(leaf);\n    parent.remove_file(\"other\");\n    parent.create_new(\"x\");\n}\n"
                .to_owned(),
        ),
        (
            COORDINATION.to_owned(),
            "fn lock() {\n    parent.create_new(COORDINATION);\n    std::fs::remove_file(path);\n}\n"
                .to_owned(),
        ),
        (
            "semantic.rs".to_owned(),
            "// std::fs::write in a comment writes nothing\n".to_owned(),
        ),
    ];
    assert_eq!(
        writes_outside_the_write_path(&files),
        [
            "src/query/index.rs:2 writes with `fs::write`",
            "src/slot.rs:1 writes with `File::create`",
            "src/edit/apply.rs:3 calls `.remove_file(` beyond what the write path admits",
            "src/edit/apply.rs:4 calls `.create_new(` beyond what the write path admits",
            "src/edit/coordination.rs:3 calls `fs::remove_file` beyond what the write path admits",
        ]
    );
}
