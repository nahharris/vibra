//! Another host or target is a typed error, not a crash and not a guess.

use std::path::PathBuf;

use vibra_build::{
    ArchiveProfile, BuildError, BuildOptions, CcToolchain, Driver, LinkTools, Profile,
    Target, Toolchain, build_object, build_target, native_target,
};

use crate::targets::slice_case;

/// The triple a test that links nothing builds for: this host's, or that of
/// Windows on a host with none.
pub(crate) fn host_triple() -> &'static str {
    native_target().unwrap_or(Target::WINDOWS_X64).triple()
}

/// The targets the generator emits for and this host does not link for.
pub(crate) fn unlinked() -> impl Iterator<Item = Target> {
    [Target::LINUX_X64, Target::WINDOWS_X64, Target::MACOS_ARM64]
        .into_iter()
        .filter(|target| native_target() != Ok(*target))
}

/// One of [`unlinked`].
pub(crate) fn foreign() -> Target {
    unlinked().next().expect("a host links for one target")
}

/// The tools of the profile of `triple`, or of Windows for a triple with none,
/// whose program is `program`. They were found on no machine.
pub(crate) fn tools(triple: &str, program: PathBuf) -> LinkTools {
    let profile = Profile::of(triple).or(Profile::of(Target::WINDOWS_X64.triple()));
    let profile = profile.expect("a profile");
    match &profile.driver {
        Driver::Msvc => LinkTools::Msvc(Toolchain {
            link: program,
            library_dirs: Vec::new(),
            msvc_version: String::new(),
            sdk_version: String::new(),
        }),
        Driver::Cc(settings) => LinkTools::Cc(CcToolchain {
            target: profile.target,
            settings,
            driver: program,
            version: String::new(),
            machine: String::new(),
            linker: String::new(),
            sysroot: None,
            inputs: Vec::new(),
        }),
    }
}

/// The options of a build for `triple`, whose linker and archive are names of
/// no file.
pub(crate) fn options(triple: &str) -> BuildOptions {
    BuildOptions {
        triple: triple.to_owned(),
        toolchain: tools(triple, PathBuf::from("no-such-linker")),
        archive: PathBuf::from("no-such.lib"),
        profile: ArchiveProfile::System,
        work_dir: PathBuf::from("no-such-work"),
        output: PathBuf::from("no-such-output.exe"),
    }
}

/// The generator emits for a target of another host, and this host does not
/// link for it. For a triple with no profile it emits nothing.
#[test]
fn a_triple_this_host_does_not_link_is_unsupported_and_nothing_is_written() {
    let prepared = slice_case("V2-RUNTIME-slice-reads-twice");
    let emitted = unlinked().map(|target| (target.triple(), true));
    for (triple, emitted) in emitted.chain([("riscv64gc-unknown-linux-gnu", false)]) {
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

/// A host with no native target discovers nothing and links nothing, and the
/// profile of one that has a target is that target's. The generator may know the
/// triple of a host with none: what is missing is the profile of the link.
#[test]
fn a_host_links_for_its_own_profile_alone() {
    if let Ok(target) = native_target() {
        assert_eq!(Profile::host().map(|profile| profile.target), Some(target));
        return;
    }
    assert_eq!(Profile::host(), None);
    let error = LinkTools::from_machine().expect_err("unsupported");
    assert!(matches!(error, BuildError::Unsupported { .. }), "{error}");
    let prepared = slice_case("V2-RUNTIME-slice-reads-twice");
    let own = Target::host().map(|target| target.triple());
    for triple in [Target::WINDOWS_X64.triple()].into_iter().chain(own) {
        assert!(build_object(&prepared, triple).is_ok(), "{triple}");
        let options = options(triple);
        let error = build_target(&prepared, &options).expect_err("unsupported");
        assert!(matches!(error, BuildError::Unsupported { .. }), "{error}");
        assert!(!options.work_dir.exists());
    }
}
