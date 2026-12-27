//! The `vibra-workspace` integration tests, one test target.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    missing_docs
)]

mod support;

mod approval;
mod approve_write;
mod build_evidence;
mod build_identity;
mod claim;
mod coordination;
mod discovery;
mod edit_apply;
mod edit_comments;
mod edit_fix;
mod edit_imports;
mod edit_operations;
mod edit_plan;
mod edit_rename;
mod edit_staged;
mod eval;
mod format;
mod graph;
mod identities;
mod index;
mod limits;
mod lint;
mod present;
mod probes;
mod project;
mod query_effects;
mod query_expansions;
mod query_semantic;
mod query_structural;
mod query_subject;
mod recursion;
mod resolve;
mod revision;
mod sequences;
mod slice_fields;
mod slot;
mod snapshot;
mod stack;
mod test_runner;
mod witness;

// The tests of M2 steps 25 (`entry`), 26 (`binding`), 27 (`dependencies`),
// 29 (`run`), and 33 (`dual_run`, `attacks_run`). Each step fills its files.
mod attacks_run;
mod binding;
mod dependencies;
mod dual_run;
mod entry;
mod run;

/// Q52, `V2-PROJECT-empty-directory-no-collision`: the layout is read from
/// the captured module files, so a directory that holds no module beside
/// `text.vib` is no part of it: the capture is accepted and its revision is
/// the tree's without the directory. With a module beneath the directory,
/// `text.vib` collides with it. A git checkout keeps no empty directory, so
/// the corpus case holds a file that is not a module there instead.
mod layout {
    use vibra_diagnostics::DiagnosticCode;
    use vibra_workspace::{Discovery, WorkspaceCapture};

    use crate::support::{LIBRARY, TempDir};

    const TEXT: &str = "fn main returns r: I32 do return 1i32 endfn\n";

    fn captured(label: &str, files: &[(&str, &str)]) -> WorkspaceCapture {
        let tree = TempDir::project(label, LIBRARY, files);
        WorkspaceCapture::capture(tree.path(), Discovery::Exact)
    }

    #[test]
    fn an_empty_directory_beside_a_module_collides_with_nothing() {
        let plain = captured("layout-plain", &[("src/app/text.vib", TEXT)]);
        let empty = captured(
            "layout-empty",
            &[
                ("src/app/text.vib", TEXT),
                ("src/app/text/", ""),
                ("src/app/Text/", ""),
            ],
        );
        assert!(plain.diagnostics().is_empty(), "{:?}", plain.diagnostics());
        assert!(empty.diagnostics().is_empty(), "{:?}", empty.diagnostics());
        assert!(plain.revision().is_some());
        assert_eq!(empty.revision(), plain.revision());
        let nested = captured(
            "layout-nested",
            &[("src/app/text.vib", TEXT), ("src/app/text/child.vib", TEXT)],
        );
        let collisions = nested
            .diagnostics()
            .iter()
            .filter(|diagnostic| {
                diagnostic.code() == DiagnosticCode::ModuleFileDirectoryCollision
            })
            .map(|diagnostic| diagnostic.source_id())
            .collect::<Vec<_>>();
        assert_eq!(collisions, [Some("src/app/text.vib")]);
    }
}
