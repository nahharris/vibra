//! Builds the executable of a project directory, as `vibra build` will:
//! `cargo run -p vibra-build --example build_project -- <project dir> <out.exe>`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic, missing_docs)]

use std::path::PathBuf;

use vibra_build::{
    ArchiveProfile, BuildOptions, LinkTools, archive, build_target, native_target,
};
use vibra_workspace::run::prepare_target;
use vibra_workspace::{Discovery, Expectations, WorkspaceCapture};

fn main() {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(args.next().expect("a project directory"))
        .canonicalize()
        .unwrap();
    let output = PathBuf::from(args.next().expect("an output path"));
    let capture = WorkspaceCapture::capture(&root, Discovery::Exact);
    let snapshot = capture
        .snapshot()
        .unwrap_or_else(|| panic!("{:?}", capture.diagnostics()));
    let prepared = prepare_target(snapshot, None, &Expectations::default())
        .unwrap_or_else(|outcome| panic!("{outcome:?}"));
    let options = BuildOptions {
        triple: native_target().unwrap().triple().to_owned(),
        toolchain: LinkTools::from_machine().unwrap(),
        archive: archive(ArchiveProfile::System)
            .unwrap_or_else(|c| panic!("build the archive: {c}")),
        profile: ArchiveProfile::System,
        work_dir: std::env::temp_dir().join("vibra-build-work"),
        output,
    };
    let built = build_target(&prepared, &options).unwrap_or_else(|e| panic!("{e:?}"));
    println!("built {}", built.executable.display());
}
