//! `edit::staged::StagedTree`: the capture of the staged tree is the capture
//! of the written tree, and it records what the base answered alone (Q45,
//! Q51).

use std::ffi::OsString;

use vibra_workspace::edit::staged::StagedTree;
use vibra_workspace::tree::Observation;
use vibra_workspace::{Discovery, FileTree, RealTree, WorkspaceCapture};

use crate::support::{LIBRARY, TempDir};

const MATH: &str =
    "fn double takes {n: I32} returns twice: I32 do return (I32.add n n) endfn\n";
const MAIN: &str = "fn main returns r: I32 do return 1i32 endfn\n";
const UTIL: &str =
    "fn triple takes {n: I32} returns t: I32 do return (I32.mul n 3i32) endfn\n";

/// The module paths, diagnostics, and revision of a capture.
fn summary(capture: &WorkspaceCapture) -> (Vec<String>, Vec<String>, Option<String>) {
    let modules = capture
        .snapshot()
        .map(|snapshot| {
            snapshot
                .modules()
                .map(|module| format!("{} {}", module.path(), module.source_id()))
                .collect()
        })
        .unwrap_or_default();
    let diagnostics = capture
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            format!("{:?} {:?}", diagnostic.code(), diagnostic.source_id())
        })
        .collect();
    (modules, diagnostics, capture.revision().map(str::to_owned))
}

/// `ATK-edit-staged-same-capture`: a plan that creates `src/app/util.vib`
/// in an existing directory. The capture of the staged tree equals the
/// capture of a copy with the file written; the staged tree's observations
/// hold one entry per base-answered read, listing, kind, and absence, the
/// base listing of `src/app/` without `util.vib` among them, and none for
/// the created document.
#[test]
fn atk_the_staged_capture_is_the_written_capture() {
    let files = [("src/app/math.vib", MATH), ("src/app/main.vib", MAIN)];
    let base = TempDir::project("staged-base", LIBRARY, &files);
    let written = TempDir::project(
        "staged-written",
        LIBRARY,
        &[files[0], files[1], ("src/app/util.vib", UTIL)],
    );
    let real = RealTree::new();
    let mut staged = StagedTree::new(&real);
    let util = base.join("src/app/util.vib");
    staged.write(&util, UTIL.as_bytes().to_vec());
    let proposed = WorkspaceCapture::capture_in(&staged, base.path(), Discovery::Exact);
    let expected = WorkspaceCapture::capture(written.path(), Discovery::Exact);
    assert!(
        expected.diagnostics().is_empty(),
        "{:?}",
        expected.diagnostics()
    );
    assert_eq!(summary(&proposed), summary(&expected));
    assert!(
        summary(&proposed)
            .0
            .iter()
            .any(|module| module.starts_with("@app.util ")),
        "{:?}",
        summary(&proposed)
    );

    let observations = staged.observations();
    let directory = base.join("src/app");
    let listings = observations
        .iter()
        .filter_map(|observation| match observation {
            Observation::Listing { path, entries } if *path == directory => {
                Some(entries.clone())
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(!listings.is_empty(), "{observations:?}");
    for entries in &listings {
        assert_eq!(
            entries,
            &[OsString::from("main.vib"), OsString::from("math.vib")],
            "the base listing, before the overlay"
        );
    }
    let mentions_util = |observation: &Observation| match observation {
        Observation::Read { path, .. }
        | Observation::Listing { path, .. }
        | Observation::Kind { path, .. }
        | Observation::Absent { path } => *path == util,
    };
    assert!(
        !observations.iter().any(mentions_util),
        "the overlay answered the created document: {observations:?}"
    );
    // Every observation is the base's: the base tree, asked the same, answers
    // the same.
    let probe = RealTree::new();
    for observation in &observations {
        match observation {
            Observation::Read { path, .. } => {
                assert!(probe.read(path).is_ok(), "{path:?}");
            }
            Observation::Listing { path, entries } => {
                assert_eq!(&probe.list(path).unwrap(), entries);
            }
            Observation::Kind { path, kind } => {
                assert_eq!(probe.kind(path).unwrap().as_ref(), Some(kind));
            }
            Observation::Absent { path } => {
                assert_eq!(probe.kind(path).unwrap(), None, "{path:?}");
            }
        }
    }
    let reads = observations
        .iter()
        .filter(|observation| matches!(observation, Observation::Read { .. }))
        .count();
    assert_eq!(reads, 3, "the marker and the two modules: {observations:?}");
}

/// A created module in a directory the base lacks: the directory is
/// virtual, the module is laid out, and nothing about the directory is
/// recorded.
#[test]
fn a_virtual_directory_holds_the_created_module() {
    let base =
        TempDir::project("staged-virtual", LIBRARY, &[("src/app/main.vib", MAIN)]);
    let real = RealTree::new();
    let mut staged = StagedTree::new(&real);
    staged.write(base.join("src/app/deep/util.vib"), UTIL.as_bytes().to_vec());
    let proposed = WorkspaceCapture::capture_in(&staged, base.path(), Discovery::Exact);
    assert!(
        proposed.diagnostics().is_empty(),
        "{:?}",
        proposed.diagnostics()
    );
    assert!(
        summary(&proposed)
            .0
            .iter()
            .any(|module| module.starts_with("@app.deep.util ")),
        "{:?}",
        summary(&proposed)
    );
    let deep = base.join("src/app/deep");
    assert!(
        !staged
            .observations()
            .iter()
            .any(|observation| match observation {
                Observation::Listing { path, .. } | Observation::Absent { path } =>
                    path.starts_with(&deep),
                _ => false,
            }),
        "{:?}",
        staged.observations()
    );
    assert!(!deep.exists(), "the preview creates nothing");
}

/// A removed module is absent from the staged capture and its directory's
/// listing, which is recorded as the base listing.
#[test]
fn a_removed_module_leaves_the_capture() {
    let base = TempDir::project(
        "staged-removed",
        LIBRARY,
        &[("src/app/main.vib", MAIN), ("src/app/math.vib", MATH)],
    );
    let real = RealTree::new();
    let mut staged = StagedTree::new(&real);
    staged.remove(base.join("src/app/math.vib"));
    let proposed = WorkspaceCapture::capture_in(&staged, base.path(), Discovery::Exact);
    let modules = summary(&proposed).0;
    assert!(
        modules
            .iter()
            .all(|module| !module.starts_with("@app.math ")),
        "{modules:?}"
    );
    assert!(staged.observations().iter().any(|observation| matches!(
        observation,
        Observation::Listing { entries, .. } if entries.contains(&OsString::from("math.vib"))
    )));
}
