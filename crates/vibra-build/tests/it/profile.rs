//! The target profiles: the link of a C compiler driver as a value, its
//! discovery, and the refusal of a build whose parts are of two profiles.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use vibra_build::{
    ArchiveProfile, BuildError, CcProfile, CcSources, CcToolchain, Driver, LinkTools,
    PROFILES, Profile, Target, archive, build_object, build_target, cc_command,
    cc_environment, link_object,
};
use vibra_codegen::{Architecture, ObjectFormat, SUPPORTED_TRIPLES};
use vibra_diagnostics::DiagnosticCode;

use crate::discovery::Tree;
use crate::linked::{native, run};
use crate::targets::slice_case;
use crate::unsupported::{options, tools};

const FIXTURE: &str = "V2-RUNTIME-slice-reads-twice";

/// The settings of the C compiler driver of `target`.
fn settings(target: Target) -> &'static CcProfile {
    let profile = Profile::of(target.triple()).expect("a profile");
    match &profile.driver {
        Driver::Cc(settings) => settings,
        Driver::Msvc => panic!("{} links with no C compiler driver", target.triple()),
    }
}

fn linux() -> &'static CcProfile {
    settings(Target::LINUX_X64)
}

fn macos() -> &'static CcProfile {
    settings(Target::MACOS_ARM64)
}

/// A driver of `target` that no discovery found.
fn driver(target: Target) -> CcToolchain {
    match tools(target.triple(), PathBuf::from("<CC>")) {
        LinkTools::Cc(toolchain) => toolchain,
        LinkTools::Msvc(_) => panic!("{} has no C driver", target.triple()),
    }
}

fn arguments(toolchain: &CcToolchain, paths: [&str; 3]) -> Vec<String> {
    let [object, archive, output] = paths.map(Path::new);
    let command = cc_command(toolchain, object, archive, output);
    assert_eq!(command.program, toolchain.driver);
    command
        .args
        .iter()
        .map(|argument| argument.to_string_lossy().replace('\\', "/"))
        .collect()
}

#[test]
fn every_target_the_generator_emits_for_has_one_profile() {
    let triples = PROFILES
        .iter()
        .map(|profile| profile.target.triple())
        .collect::<Vec<_>>();
    assert_eq!(triples, SUPPORTED_TRIPLES);
    for profile in PROFILES {
        assert_eq!(Profile::of(profile.target.triple()), Some(profile));
    }
    assert_eq!(Profile::of("riscv64gc-unknown-linux-gnu"), None);
}

#[test]
fn the_link_command_of_linux_is_a_literal_list() {
    assert_eq!(
        arguments(
            &driver(Target::LINUX_X64),
            ["w ork/a.obj", "-lib.a", "@out"]
        ),
        [
            "-m64",
            "-pie",
            "-o",
            "./@out",
            "./w ork/a.obj",
            "./-lib.a",
            "-lgcc_s",
            "-lutil",
            "-lrt",
            "-lpthread",
            "-lm",
            "-ldl",
            "-lc",
        ]
    );
}

/// The libraries are those `rustc` reports for the archive, in its order. The
/// line is what
///
/// ```text
/// cargo rustc -p vibra-nexus-bridge --features harness -- --print native-static-libs
/// ```
///
/// prints on Linux in the dev profile.
#[test]
fn the_libraries_of_linux_are_those_rustc_reports_for_the_archive() {
    const REPORTED: &str =
        "native-static-libs: -lgcc_s -lutil -lrt -lpthread -lm -ldl -lc";
    let reported = REPORTED.split_whitespace().skip(1).collect::<Vec<_>>();
    assert_eq!(linux().libraries, reported);
}

/// The system root follows its option, before the inputs.
#[test]
fn the_link_command_of_macos_is_a_literal_list() {
    let toolchain = CcToolchain {
        sysroot: Some(PathBuf::from("<SDK>")),
        ..driver(Target::MACOS_ARM64)
    };
    assert_eq!(
        arguments(&toolchain, ["w ork/a.obj", "-lib.a", "@out"]),
        [
            "-arch",
            "arm64",
            "-mmacosx-version-min=11.0",
            "-Wl,-S",
            "-isysroot",
            "<SDK>",
            "-o",
            "./@out",
            "./w ork/a.obj",
            "./-lib.a",
            "-liconv",
            "-lc",
            "-lm",
        ]
    );
}

/// As for Linux: what the same command prints on macOS arm64, without the library
/// Apple's driver adds to every link.
#[test]
fn the_libraries_of_macos_are_those_rustc_reports_for_the_archive() {
    const REPORTED: &str = "native-static-libs: -liconv -lSystem -lc -lm";
    let reported = REPORTED
        .split_whitespace()
        .skip(1)
        .filter(|library| *library != "-lSystem")
        .collect::<Vec<_>>();
    assert_eq!(macos().libraries, reported);
}

/// Nothing of the caller's environment reaches the driver.
#[test]
fn the_environment_of_the_driver_is_fixed() {
    let environment = cc_environment(linux(), Path::new("work dir"));
    let expected = [
        ("PATH", "/usr/bin:/bin"),
        ("LC_ALL", "C"),
        ("TMPDIR", "work dir"),
    ]
    .map(|(name, value)| (OsString::from(name), OsString::from(value)));
    assert_eq!(environment, expected);
    let environment = cc_environment(macos(), Path::new("work dir"));
    let expected = [(OsString::from("TMPDIR"), OsString::from("work dir"))];
    assert_eq!(environment, expected);
}

#[test]
fn the_machine_of_a_driver_is_that_of_the_target_or_refused() {
    let machine = linux().machine;
    for name in [
        "x86_64-linux-gnu",
        "x86_64-pc-linux-gnu",
        "x86_64-redhat-linux",
        "x86_64-unknown-linux-gnu\n",
    ] {
        assert!(machine.is(name), "{name}");
    }
    for name in [
        "",
        "x86_64",
        "aarch64-linux-gnu",
        "i686-linux-gnu",
        "x86_64-linux-musl",
        "x86_64-alpine-linux-musl",
        "x86_64-linux-gnux32",
        "x86_64-linux-android",
        "x86_64-w64-mingw32",
        "x86_64-apple-darwin23.0.0",
    ] {
        assert!(!machine.is(name), "{name}");
    }
    let machine = macos().machine;
    assert!(machine.is("arm64-apple-darwin25.0.0"));
    for name in ["x86_64-apple-darwin25.0.0", "arm64-apple-ios", "arm64"] {
        assert!(!machine.is(name), "{name}");
    }
}

/// The failure of [`CcToolchain::discover`] on Linux with the places `drivers`,
/// held to its code.
fn undiscovered(drivers: Vec<PathBuf>) -> BuildError {
    let sources = CcSources {
        drivers,
        sysroot: None,
    };
    undiscovered_for(Target::LINUX_X64, &sources)
}

/// The failure of [`CcToolchain::discover`] for `target`, held to its code.
fn undiscovered_for(target: Target, sources: &CcSources) -> BuildError {
    let error = CcToolchain::discover(target, settings(target), sources)
        .expect_err("no usable driver");
    let diagnostic = error.diagnostic("@app", target.triple());
    let code = match &error {
        BuildError::MissingLinkFiles { .. } => DiagnosticCode::ToolMissingSdk,
        _ => DiagnosticCode::ToolMissingLinkTool,
    };
    assert_eq!(diagnostic.code(), code, "{error}");
    error
}

/// What was looked for when no driver in `drivers` can be used.
fn searched(drivers: Vec<PathBuf>) -> Vec<String> {
    let error = undiscovered(drivers);
    let BuildError::MissingLinkTool { tool, searched } = &error else {
        panic!("{error}")
    };
    assert_eq!(*tool, "C compiler driver");
    searched.clone()
}

#[test]
fn a_missing_driver_names_every_place_that_was_searched() {
    let tree = Tree::new("no-driver");
    let places = vec![tree.path("cc"), tree.path("gcc")];
    let expected = places
        .iter()
        .map(|place| format!("a C compiler driver: {}", place.display()))
        .collect::<Vec<_>>();
    assert_eq!(searched(places), expected);
    assert_eq!(
        searched(Vec::new()),
        ["a C compiler driver: no place is known"]
    );
}

/// Drivers that are shell scripts, each of which answers what a real one is
/// asked.
#[cfg(unix)]
mod scripts {
    use std::process::Command;

    use super::*;

    /// A program at `name` of `tree` with the text `body`. Another process
    /// writes it, so no thread of this one holds it open when it starts.
    fn script(tree: &Tree, name: &str, body: &str) -> PathBuf {
        let (source, program) = (tree.path(&format!("{name}.sh")), tree.path(name));
        std::fs::write(&source, format!("#!/bin/sh\n{body}\n")).unwrap();
        let installed = Command::new("/usr/bin/install")
            .args(["-m", "755"])
            .args([&source, &program])
            .status()
            .unwrap();
        assert!(installed.success());
        program
    }

    /// A driver for `machine` that finds a link input at `inputs`.
    fn answering(machine: &str, inputs: &str) -> String {
        format!(
            "case \"$1\" in
              -dumpmachine) echo {machine};;
              -print-file-name=*) echo {inputs};;
              *) echo \"$1 of $PATH $CC\";;
            esac"
        )
    }

    /// The first driver that is there decides, and what it states is kept.
    #[test]
    fn the_first_driver_is_used_and_asked_in_the_fixed_environment() {
        let tree = Tree::new("driver");
        let input = tree.path("input");
        std::fs::write(&input, "").unwrap();
        let machine = "x86_64-linux-gnu";
        let body = answering(machine, input.to_str().unwrap());
        let first = script(&tree, "first", &body);
        let sources = CcSources {
            drivers: vec![tree.path("absent"), first.clone(), tree.path("later")],
            sysroot: None,
        };
        let found =
            CcToolchain::discover(Target::LINUX_X64, linux(), &sources).unwrap();
        assert_eq!(found.driver, first);
        assert_eq!(found.machine, machine);
        assert_eq!(found.version, "--version of /usr/bin:/bin");
        assert_eq!(found.linker, "-Wl,--version of /usr/bin:/bin");
        assert_eq!(found.inputs, vec![input; linux().inputs.len()]);
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn changing_the_first_linux_driver_cannot_replace_the_pinned_compiler() {
        let tree = Tree::new("pinned-driver");
        let mut sources = vibra_build::LinkSources::from_machine().unwrap();
        let triple = sources.profile.target.triple();
        let pins = sources.profile.pins();
        let select = |sources: &vibra_build::LinkSources| {
            LinkTools::select(triple, sources, Some(&pins))
        };
        let native = select(&sources).unwrap();
        let LinkTools::Cc(cc) = &native else {
            panic!("Linux must select a C driver");
        };
        assert_eq!(cc.driver, Path::new("/usr/bin/cc"));
        // Keep the actual machine, input paths and linker. Vary only the
        // first driver's compiler banner. Never forward a link command.
        let substitute = script(
            &tree,
            "another-cc",
            r#"
        case "$1" in
            --version) echo "unlisted Linux compiler";;
            -dumpmachine|-print-file-name=*|-Wl,--version) exec /usr/bin/cc "$@";;
            *) exit 91;;
        esac"#,
        );
        sources.cc.drivers = vec![tree.path("absent"), cc.driver.clone(), substitute];
        assert_eq!(select(&sources).unwrap(), native);
        sources.cc.drivers.swap(1, 2);
        let error = select(&sources).unwrap_err();
        assert_eq!(
            error.diagnostic("@other", triple).code(),
            DiagnosticCode::ToolIncompatibleToolchain
        );
        let BuildError::Version {
            component,
            expected,
            found,
        } = error
        else {
            panic!("substituted compiler did not reach the version check");
        };
        assert_eq!(component, "compiler");
        assert_eq!(expected, pins.compiler);
        assert_eq!(found, "unlisted Linux compiler");
        sources.cc.drivers.swap(1, 2);
        assert_eq!(select(&sources).unwrap(), native);
        println!("Linux discovery order: {found} refused, {expected} restored");
    }

    /// A driver of another machine is refused, and a later one is not chosen in
    /// silence.
    #[test]
    fn a_driver_for_another_machine_is_refused() {
        let tree = Tree::new("other-driver");
        let other = script(&tree, "other", &answering("aarch64-linux-gnu", "/"));
        let good = script(&tree, "good", &answering("x86_64-linux-gnu", "/"));
        let expected = format!(
            "a C compiler driver for x86_64-unknown-linux-gnu: {} is one for \
             aarch64-linux-gnu",
            other.display()
        );
        assert_eq!(searched(vec![other, good]), [expected]);
    }

    /// A driver without the files of the C library cannot link: each is named.
    /// A driver prints the bare name of a file it does not find.
    #[test]
    fn a_link_input_that_is_absent_is_named() {
        let tree = Tree::new("no-inputs");
        let bare = "\"${1#-print-file-name=}\"";
        let driver = script(&tree, "cc", &answering("x86_64-linux-gnu", bare));
        let expected = linux()
            .inputs
            .iter()
            .map(|name| {
                format!("{name}: in the library directories of {}", driver.display())
            })
            .collect::<Vec<_>>();
        // The driver is not what is missing.
        let error = undiscovered(vec![driver.clone()]);
        let BuildError::MissingLinkFiles {
            driver: asked,
            searched,
        } = &error
        else {
            panic!("{error}")
        };
        assert_eq!((asked, searched), (&driver, &expected));
        let named = format!("{} lacks files", driver.display());
        assert!(error.to_string().starts_with(&named), "{error}");
    }

    #[test]
    fn a_driver_that_fails_or_answers_nothing_is_named_with_its_output() {
        let tree = Tree::new("failing-driver");
        let failing = script(&tree, "failing", "echo broken; exit 3");
        let silent = script(&tree, "silent", "exit 0");
        let line = |driver: &Path| format!("{} -dumpmachine", driver.display());
        let (failed, answered) = (line(&failing), line(&silent));
        assert_eq!(
            searched(vec![failing]),
            [format!("the answer of {failed}: broken")]
        );
        assert_eq!(
            searched(vec![silent]),
            [format!("the answer of {answered}: nothing")]
        );
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn a_different_macos_sdk_is_refused_with_the_original_driver_and_pins() {
        let mut sources = vibra_build::LinkSources::from_machine().unwrap();
        let triple = sources.profile.target.triple();
        let pins = sources.profile.pins();
        let select = |sources: &vibra_build::LinkSources| {
            LinkTools::select(triple, sources, Some(&pins))
        };
        let native = select(&sources).unwrap();
        let original = sources.cc.sysroot.clone().expect("selected macOS SDK");
        let mut roots = vec![PathBuf::from("/Library/Developer/CommandLineTools/SDKs")];
        for entry in std::fs::read_dir("/Applications").unwrap() {
            let app = entry.unwrap();
            if app.file_name().to_string_lossy().starts_with("Xcode") {
                roots.push(
                    app.path()
                        .join("Contents/Developer/Platforms/MacOSX.platform")
                        .join("Developer/SDKs"),
                );
            }
        }
        // The unversioned MacOSX.sdk can be an alias for just one version.
        let mut candidates = std::collections::BTreeSet::new();
        for root in roots.iter().filter(|root| root.is_dir()) {
            for entry in std::fs::read_dir(root).unwrap() {
                let sdk = entry.unwrap().path();
                if sdk.join("usr/lib/libSystem.tbd").is_file() {
                    candidates.insert(sdk.canonicalize().unwrap());
                }
            }
        }
        let alternative = candidates.iter().find_map(|sdk| {
            let result = Command::new("/usr/bin/plutil")
                .args(["-extract", "Version", "raw"])
                .arg(sdk.join("SDKSettings.plist"))
                .output()
                .unwrap();
            let version = String::from_utf8(result.stdout).unwrap().trim().to_owned();
            (result.status.success() && !version.is_empty() && version != pins.sdk)
                .then_some((sdk, version))
        });
        let Some((sdk, version)) = alternative else {
            assert!(
                std::env::var_os("GITHUB_ACTIONS").is_none(),
                "no different macOS SDK for the required control: {candidates:?}"
            );
            eprintln!("NOT RUN: only one macOS SDK version installed");
            return;
        };
        println!(
            "macOS SDK control: {} -> {}",
            original.display(),
            sdk.display()
        );
        sources.cc.sysroot = Some(sdk.clone());
        let error = select(&sources).unwrap_err();
        assert_eq!(
            error.diagnostic("@other", triple).code(),
            DiagnosticCode::ToolIncompatibleToolchain,
            "installed SDK {version} at {}: {error}",
            sdk.display()
        );
        let BuildError::Version {
            component,
            expected,
            found,
        } = error
        else {
            panic!("the alternate SDK did not reach the version check");
        };
        assert_eq!(component, "SDK");
        assert_eq!(expected, pins.sdk);
        assert_eq!(found, version);
        sources.cc.sysroot = Some(original);
        assert_eq!(select(&sources).unwrap(), native);
        println!("macOS SDK substitution: {found} refused, {expected} restored");
    }

    /// A driver of macOS in `tree`, whose linker answers on standard error.
    fn apple(tree: &Tree) -> PathBuf {
        let version = "echo \"@(#)PROGRAM:ld PROJECT:ld-1\nBUILD $1 $PATH\" >&2";
        let linker = script(tree, "ld", version);
        let body = format!(
            "case \"$1\" in
              -dumpmachine) echo arm64-apple-darwin25.0.0;;
              -print-prog-name=ld) echo {};;
              --version) echo Apple clang; echo InstalledDir;;
              *) exit 9;;
            esac",
            linker.display()
        );
        script(tree, "clang", &body)
    }

    /// The linker of macOS is asked itself, and the SDK is a directory with the
    /// library of the system.
    #[test]
    fn a_driver_of_macos_is_found_with_its_linker_and_its_sdk() {
        let tree = Tree::new("apple");
        let driver = apple(&tree);
        let sdk = tree.path("sdk");
        std::fs::create_dir_all(sdk.join("usr/lib")).unwrap();
        std::fs::write(sdk.join("usr/lib/libSystem.tbd"), "").unwrap();
        let sources = CcSources {
            drivers: vec![driver.clone()],
            sysroot: Some(sdk.clone()),
        };
        let found =
            CcToolchain::discover(Target::MACOS_ARM64, macos(), &sources).unwrap();
        assert_eq!((found.driver, found.sysroot), (driver, Some(sdk)));
        assert_eq!(found.version, "Apple clang");
        assert_eq!(found.linker, "@(#)PROGRAM:ld PROJECT:ld-1");
    }

    /// The driver is there and the SDK is not: the query named none, it named a
    /// directory that is absent, or one that is no SDK. Each is a missing SDK.
    #[test]
    fn an_absent_sdk_is_no_absent_driver() {
        let tree = Tree::new("no-sdk");
        let drivers = vec![apple(&tree)];
        let (absent, empty) = (tree.path("absent"), tree.path("empty"));
        std::fs::create_dir(&empty).unwrap();
        let library = empty.join("usr/lib/libSystem.tbd");
        for (sysroot, expected) in [
            (
                None,
                "the system root: `/usr/bin/xcrun --sdk macosx --show-sdk-path` named \
                 none"
                    .to_owned(),
            ),
            (
                Some(absent.clone()),
                format!("the system root: {}", absent.display()),
            ),
            (
                Some(empty.clone()),
                format!("a file of the system root: {}", library.display()),
            ),
        ] {
            let sources = CcSources {
                drivers: drivers.clone(),
                sysroot,
            };
            let error = undiscovered_for(Target::MACOS_ARM64, &sources);
            let BuildError::MissingLinkFiles { searched, .. } = &error else {
                panic!("{error}")
            };
            assert_eq!(*searched, [expected]);
        }
    }

    /// `/usr/bin/clang` itself fails where the developer tools have no SDK, with
    /// the answer below. The driver is there, so the SDK is what is missing.
    #[test]
    fn a_driver_that_fails_for_want_of_an_sdk_is_no_absent_driver() {
        let tree = Tree::new("no-sdk-driver");
        let answer = "clang: error: unable to locate a suitable SDK for the system";
        let stub = script(&tree, "clang", &format!("echo \"{answer}\" >&2; exit 1"));
        let sources = CcSources {
            drivers: vec![stub.clone()],
            sysroot: None,
        };
        let error = undiscovered_for(Target::MACOS_ARM64, &sources);
        let BuildError::MissingLinkFiles { driver, searched } = &error else {
            panic!("{error}")
        };
        assert_eq!(*driver, stub);
        assert_eq!(
            *searched,
            [
                "the system root: `/usr/bin/xcrun --sdk macosx --show-sdk-path` named none"
            ]
        );
        // The same answer means nothing to a profile without a system root.
        let sources = CcSources {
            drivers: vec![stub.clone()],
            sysroot: None,
        };
        let error = undiscovered_for(Target::LINUX_X64, &sources);
        assert!(
            matches!(error, BuildError::MissingLinkTool { .. }),
            "{error}"
        );
    }

    /// On a Mac without developer tools `/usr/bin/clang` is a program that says
    /// so and fails. That is an absent driver, though the SDK is absent too. So
    /// is a driver whose linker is absent.
    #[test]
    fn a_driver_of_macos_without_its_tools_is_an_absent_driver() {
        let tree = Tree::new("stub");
        let note = "xcode-select: note: No developer tools were found";
        let stub = script(&tree, "stub", &format!("echo \"{note}\" >&2; exit 1"));
        let linkless = script(
            &tree,
            "linkless",
            "case \"$1\" in
              -dumpmachine) echo arm64-apple-darwin25.0.0;;
              *) echo \"${1#-print-prog-name=}\";;
            esac",
        );
        for (driver, expected) in [
            (
                &stub,
                format!("the answer of {} -dumpmachine: {note}", stub.display()),
            ),
            (
                &linkless,
                format!(
                    "the linker ld: in the program directories of {}",
                    linkless.display()
                ),
            ),
        ] {
            let sources = CcSources {
                drivers: vec![driver.clone()],
                sysroot: None,
            };
            let error = undiscovered_for(Target::MACOS_ARM64, &sources);
            let BuildError::MissingLinkTool { searched, .. } = &error else {
                panic!("{error}")
            };
            assert_eq!(*searched, [expected]);
        }
    }
}

/// Holds the refusal of a link one of whose parts is of another profile to its
/// code and its message.
#[track_caller]
fn mismatched(error: &BuildError, message: &str) {
    assert!(matches!(error, BuildError::Mismatch(_)), "{error}");
    let diagnostic = error.diagnostic("@app", Target::LINUX_X64.triple());
    assert_eq!(diagnostic.code(), DiagnosticCode::ToolIncompatibleArtifact);
    assert!(diagnostic.message().contains(message), "{error}");
}

/// An archive whose symbol table names the profile `System`, and whose one object
/// is the start of one of `format` for `architecture`, and no more. It is known
/// for what it is, and no linker links it.
fn archive_of(format: ObjectFormat, architecture: Architecture) -> Vec<u8> {
    let arm = architecture == Architecture::Aarch64;
    let mut object = match format {
        ObjectFormat::Coff => vec![0x64, if arm { 0xaa } else { 0x86 }],
        ObjectFormat::Elf => {
            let mut start = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0\x01\0".to_vec();
            start.push(if arm { 183 } else { 62 });
            start
        }
        ObjectFormat::MachO => {
            vec![0xcf, 0xfa, 0xed, 0xfe, if arm { 12 } else { 7 }, 0, 0, 1]
        }
    };
    object.resize(20, 0);
    let table = b"\0\0\0\0\0\0\0vibra_archive_system\0";
    let mut bytes = b"!<arch>\n".to_vec();
    for (name, data) in [("/", &table[..]), ("a.o/", &object)] {
        bytes.extend(format!("{name:<48}{:<10}`\n", data.len()).bytes());
        bytes.extend_from_slice(data);
    }
    bytes
}

/// An object, tools, or an archive of another target than the build names is
/// refused before a linker starts, on every host and in each direction. The
/// file of an earlier build is gone, as after every failure.
#[test]
fn a_part_of_another_profile_is_refused_before_the_link() {
    let prepared = slice_case(FIXTURE);
    let (windows, linux, macos) =
        (Target::WINDOWS_X64, Target::LINUX_X64, Target::MACOS_ARM64);
    for (target, other, holds) in [
        (windows, linux, "ELF objects for x86-64"),
        (linux, macos, "Mach-O objects for aarch64"),
        (macos, windows, "COFF objects for x86-64"),
    ] {
        let tree = Tree::new("mismatch");
        let (triple, foreign_triple) = (target.triple(), other.triple());
        let mut options = vibra_build::BuildOptions {
            archive: tree.path("bridge"),
            work_dir: tree.path("work"),
            output: tree.path("app"),
            ..options(triple)
        };
        let foreign = archive_of(other.format(), other.architecture());
        std::fs::write(&options.archive, foreign).unwrap();

        let object = build_object(&prepared, foreign_triple).unwrap();
        std::fs::write(&options.output, "an earlier build").unwrap();
        let error = link_object("@app", &object, &options).expect_err("the object");
        mismatched(
            &error,
            &format!(
                "the object of a build for `{triple}` must be for it, and is for \
                 `{foreign_triple}`"
            ),
        );
        assert!(!options.work_dir.exists() && !options.output.exists());

        let object = build_object(&prepared, triple).unwrap();
        let absent = tree.path("no-such-linker");
        options.toolchain = tools(foreign_triple, absent.clone());
        let error = link_object("@app", &object, &options).expect_err("the tools");
        mismatched(
            &error,
            &format!(
                "the link tools of a build for `{triple}` must be for it, and is for \
                 `{foreign_triple}`"
            ),
        );
        assert!(!options.work_dir.exists() && !options.output.exists());

        options.toolchain = tools(triple, absent);
        let error = link_object("@app", &object, &options).expect_err("the archive");
        mismatched(
            &error,
            &format!("is not one for `{triple}`: it holds {holds}"),
        );
        assert!(!options.output.exists());
    }
}

/// After each refusal the same directory takes a clean build, whose executable
/// runs.
#[test]
fn a_refused_link_is_followed_by_a_clean_one() {
    let tree = Tree::new("retry");
    let Some((target, options)) = native(&tree.path(""), ArchiveProfile::System) else {
        return;
    };
    let prepared = slice_case(FIXTURE);
    let foreign = crate::unsupported::foreign().triple();
    let object = build_object(&prepared, foreign).unwrap();
    let error = link_object("@app", &object, &options).expect_err("the object");
    mismatched(&error, target.triple());

    let mut wrong = options.clone();
    wrong.archive = tree.path("absent");
    let error = build_target(&prepared, &wrong).expect_err("no archive");
    assert!(matches!(error, BuildError::Io { .. }), "{error}");
    // The archive of the other launcher, which would link.
    wrong = options.clone();
    wrong.archive = archive(ArchiveProfile::Harness).unwrap();
    let error = build_target(&prepared, &wrong).expect_err("the other archive");
    mismatched(
        &error,
        "is that of the profile Harness, and the build is of System",
    );
    wrong = options.clone();
    wrong.profile = ArchiveProfile::Harness;
    let error = build_target(&prepared, &wrong).expect_err("the other profile");
    mismatched(
        &error,
        "is that of the profile System, and the build is of Harness",
    );
    wrong = options.clone();
    wrong.toolchain = tools(target.triple(), tree.path("no-such-linker"));
    let error = build_target(&prepared, &wrong).expect_err("no linker");
    assert!(
        matches!(error, BuildError::LinkFailed { status: None, .. }),
        "{error}"
    );
    assert!(!options.output.exists());

    // An archive of the format of the host for the other architecture, which
    // starts no linker, and one of its own that the linker runs on and refuses.
    let (own, other) = match target.architecture() {
        Architecture::X86_64 => (Architecture::X86_64, Architecture::Aarch64),
        Architecture::Aarch64 => (Architecture::Aarch64, Architecture::X86_64),
    };
    wrong = options.clone();
    wrong.archive = tree.path("other.a");
    std::fs::write(&wrong.archive, archive_of(target.format(), other)).unwrap();
    std::fs::write(&options.output, "an earlier build").unwrap();
    let error = build_target(&prepared, &wrong).expect_err("the other architecture");
    let holds = format!("objects for {}", other.baseline());
    mismatched(&error, &holds);
    assert!(!options.output.exists());
    std::fs::write(&wrong.archive, archive_of(target.format(), own)).unwrap();
    std::fs::write(&options.output, "an earlier build").unwrap();
    let error = build_target(&prepared, &wrong).expect_err("a broken archive");
    assert!(
        matches!(
            error,
            BuildError::LinkFailed {
                status: Some(1..),
                ..
            }
        ),
        "{error}"
    );
    assert!(!options.output.exists());

    let built = build_target(&prepared, &options).unwrap();
    let directory = tree.path("directory");
    std::fs::create_dir(&directory).unwrap();
    std::fs::write(directory.join("a.txt"), "hello").unwrap();
    let ran = run(&built.executable, &[&directory], b"");
    assert_eq!((ran.status, ran.stderr.len()), (Some(0), 0), "{ran:?}");
}

/// 06 Filesystem: a link that leaves the granted directory is not followed. The
/// program returns 3 for a read that is denied and 4 for one that fails in
/// another way, so an escape is told from an absent file.
#[cfg(unix)]
#[test]
fn a_link_out_of_the_granted_directory_is_denied() {
    use crate::targets::{directories, project, target};

    let tree = Tree::new("escape");
    let Some((_, options)) = native(&tree.path(""), ArchiveProfile::System) else {
        return;
    };
    let program = target(
        &project(
            "@std.env.EnvReadArgs @std.fs.DirReadText",
            &directories(&["notes"], ""),
        ),
        "use @std.env.EnvReadArgs enduse
        use @std.fs.DirReadText enduse
        use @std.fs.FsError enduse
        use @std.fs.RelativePath enduse
        use @std.process.ExitCode enduse
        proc main takes {args: EnvReadArgs notes: DirReadText}
          returns code: ExitCode performs {DirReadText}
          do
            let Result.ok(value = at) be RelativePath([\"a.txt\"]) endlet
            let outcome be await DirReadText.read(notes at) endlet
            let Result.ok(value = _) be outcome else
              let Result.err(error = FsError.denied()) be outcome else
                return ExitCode(4u8)
              endlet
              return ExitCode(3u8)
            endlet
            return ExitCode(0u8)
          endproc",
    );
    let built = build_target(&program, &options).unwrap();
    let directory = tree.path("granted");
    std::fs::create_dir(&directory).unwrap();
    let (secret, file) = (tree.path("secret.txt"), directory.join("a.txt"));
    let ends = |status: i32| {
        let ran = run(&built.executable, &[&directory], b"");
        assert_eq!((ran.status, ran.stderr.len()), (Some(status), 0), "{ran:?}");
    };
    ends(4);
    std::fs::write(&secret, "outside").unwrap();
    std::os::unix::fs::symlink(&secret, &file).unwrap();
    ends(3);
    assert_eq!(std::fs::read(&secret).unwrap(), b"outside");
    // The retry, with a file of the directory itself.
    std::fs::remove_file(&file).unwrap();
    std::fs::write(&file, "inside").unwrap();
    ends(0);
}
