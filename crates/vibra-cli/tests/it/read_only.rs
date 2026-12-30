//! A command that does not write leaves the tree as it found it (M3 step
//! 19): `docs/spec/05-tooling.md`, "A mutating command previews unless
//! `--write` is given", and `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q17,
//! Q56. The recursive listing and every byte of a tree are compared before
//! and after each reading command and each preview, with a leftover reserved
//! file present, with and without the packages' coordination files.

use std::collections::BTreeMap;
use std::path::Path;

use crate::support::{TempDir, run_in, single_document};

/// The gate tree: a binary target, a test module, an approval, and a path
/// dependency.
const GATE: &str = "V2-TOOL-edit-replace-test-voids-approval";

/// The lines that read the workspace or preview a write.
const LINES: &[&[&str]] = &[
    &["check"],
    &["query", "@gate.tally.line"],
    &["eval", "@gate.tally.describe"],
    &["test"],
    &["reference", "grammar"],
    &["fmt", "src/gate/tally.vib"],
    &["fmt", "project.vibon"],
    &["edit", "replace", "@gate.tally.title.do", "return name"],
    &[
        "edit",
        "insert",
        "@gate.tally",
        "fn one returns r: I32 do return 1i32 endfn",
    ],
    &["edit", "remove", "@gate.tally.describe"],
    &[
        "edit",
        "plan",
        "[{kind = @replace subject = @gate.tally.title.do text = \"return name\"}]",
    ],
    &["edit", "rename", "@gate.tally.title", "heading"],
    &["edit", "imports", "src/gate/tally.vib"],
    &["edit", "fix", "@gate.tally.line"],
    &["project", "remove", "dependency", "gatePure"],
    &["approve", "@gate"],
];

/// Every entry beneath `directory`, by its path with `/` separators: a
/// directory as `None`, a file as its bytes.
pub(super) fn contents(directory: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
    let mut found = BTreeMap::new();
    let mut pending = vec![directory.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in std::fs::read_dir(&next).expect("listing") {
            let path = entry.expect("entry").path();
            let relative = path
                .strip_prefix(directory)
                .expect("beneath")
                .to_string_lossy()
                .replace('\\', "/");
            if path.is_dir() {
                found.insert(relative, None);
                pending.push(path);
            } else {
                found.insert(relative, Some(std::fs::read(&path).expect("bytes")));
            }
        }
    }
    found
}

/// The gate tree with a reserved file a killed writer left, and, when
/// `coordinated`, the coordination file of each of its packages.
fn tree(coordinated: bool) -> TempDir {
    let tree = TempDir::new(&format!("read-only-{coordinated}"));
    let cases =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/TOOL");
    copy(&cases.join(GATE).join("tree"), tree.path());
    tree.write("src/gate/.tally.vib.vibra-publish", "fn half");
    if coordinated {
        tree.write(".vibra-lock", "");
        tree.write("gate-pure/.vibra-lock", "");
    }
    tree
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("directory");
    for entry in std::fs::read_dir(from).expect("listing") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("kind").is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

/// `ATK-read-only-tree-unchanged` and `ATK-coordination-reader-writes-
/// nothing`: each line answers, and the listing and every byte are as they
/// were; no coordination file is created, and the leftover reserved file is
/// neither removed nor changed.
#[test]
fn atk_read_only_tree_unchanged() {
    for coordinated in [false, true] {
        let tree = tree(coordinated);
        let before = contents(tree.path());
        for line in LINES {
            let mut arguments = vec!["--format", "json"];
            arguments.extend_from_slice(line);
            let outcome = run_in(tree.path(), &arguments);
            let document = single_document(&outcome.stdout);
            vibra_schema::validate_command_result(&document)
                .unwrap_or_else(|violation| panic!("{line:?}: {violation}"));
            assert_ne!(document["result"], "@command.trap", "{line:?}: {document}");
            assert_ne!(outcome.code, 3, "{line:?}: {document}");
            assert_eq!(
                contents(tree.path()),
                before,
                "{line:?} changed the tree (coordinated: {coordinated})"
            );
        }
        assert_eq!(
            before.contains_key(".vibra-lock"),
            coordinated,
            "the coordination file is the tree's own"
        );
    }
}
