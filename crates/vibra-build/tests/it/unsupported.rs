//! Another host or target is a typed error, not a crash and not a guess.

use std::path::PathBuf;

use vibra_build::{
    BuildError, BuildOptions, Target, Toolchain, build_object, build_target,
    native_target,
};

use crate::targets::slice_case;

/// The options of a build for `triple`, whose linker and archive are names of
/// no file.
pub(crate) fn options(triple: &str) -> BuildOptions {
    BuildOptions {
        triple: triple.to_owned(),
        toolchain: Toolchain {
            link: PathBuf::from("link.exe"),
            library_dirs: Vec::new(),
            msvc_version: String::new(),
            sdk_version: String::new(),
        },
        archive: PathBuf::from("no-such.lib"),
        work_dir: PathBuf::from("no-such-work"),
        output: PathBuf::from("no-such-output.exe"),
    }
}

/// The generator emits for the Linux triple, and no host links for it. For the
/// other it emits nothing.
#[test]
fn a_triple_no_host_links_is_unsupported_and_nothing_is_written() {
    let prepared = slice_case("V2-RUNTIME-slice-reads-twice");
    let linux = Target::LINUX_X64.triple();
    for (triple, emitted) in [(linux, true), ("aarch64-apple-darwin", false)] {
        assert_eq!(build_object(&prepared, triple).is_ok(), emitted, "{triple}");
        let options = options(triple);
        let error = build_target(&prepared, &options).expect_err("unsupported");
        let BuildError::Unsupported { target, .. } = &error else {
            panic!("{error}")
        };
        assert_eq!(target, triple);
        assert!(!options.work_dir.exists());
        assert!(!options.output.exists());
    }
}

/// A host with no native target discovers nothing and links nothing.
#[cfg(not(windows))]
#[test]
fn another_host_cannot_discover_or_build() {
    assert!(native_target().is_err());
    let error = Toolchain::from_machine().expect_err("unsupported");
    assert!(matches!(error, BuildError::Unsupported { .. }), "{error}");
    let prepared = slice_case("V2-RUNTIME-slice-reads-twice");
    let options = options(Target::WINDOWS_X64.triple());
    let error = build_target(&prepared, &options).expect_err("unsupported");
    assert!(matches!(error, BuildError::Unsupported { .. }), "{error}");
    assert!(!options.work_dir.exists());
}

#[cfg(windows)]
#[test]
fn this_host_links_for_windows() {
    assert_eq!(native_target().ok(), Some(Target::WINDOWS_X64));
}
