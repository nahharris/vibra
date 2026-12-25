//! The target profiles: the link of a C compiler driver as a value, its
//! discovery, and the refusal of a build whose parts are of two profiles.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use vibra_build::{
    ArchiveProfile, BuildError, CcProfile, CcSources, CcToolchain, Driver, LinkTools,
    PROFILES, Profile, Sysroot, Target, archive, build_object, build_target,
    cc_command, cc_environment, link_object,
};
use vibra_codegen::SUPPORTED_TRIPLES;
use vibra_diagnostics::DiagnosticCode;

use crate::discovery::Tree;
use crate::linked::{native, run};
use crate::targets::slice_case;
use crate::unsupported::{options, tools};

const FIXTURE: &str = "V2-RUNTIME-slice-reads-twice";

/// The settings of the driver of Linux.
fn linux() -> &'static CcProfile {
    let profile = Profile::of(Target::LINUX_X64.triple()).expect("a profile");
    match &profile.driver {
        Driver::Cc(settings) => settings,
        Driver::Msvc => panic!("Linux links with a C compiler driver"),
    }
}

/// A driver of Linux that no discovery found.
fn driver() -> CcToolchain {
    match tools(Target::LINUX_X64.triple(), PathBuf::from("<CC>")) {
        LinkTools::Cc(toolchain) => toolchain,
        LinkTools::Msvc(_) => panic!("Linux links with a C compiler driver"),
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

/// The target the generator emits for and nothing links yet. M2 step 03 adds its
/// profile and removes this exception.
const WITHOUT_A_PROFILE: Target = Target::MACOS_ARM64;

#[test]
fn every_target_the_generator_emits_for_has_one_profile() {
    assert_eq!(Profile::of(WITHOUT_A_PROFILE.triple()), None);
    let triples = PROFILES
        .iter()
        .map(|profile| profile.target.triple())
        .chain([WITHOUT_A_PROFILE.triple()])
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
        arguments(&driver(), ["w ork/a.obj", "-lib.a", "@out"]),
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
}

/// A profile with a system root gives it to the driver before the inputs.
#[test]
fn a_system_root_follows_its_option() {
    static ROOTED: CcProfile = CcProfile {
        drivers: &[],
        machine: vibra_build::Machine {
            architectures: &["arm64"],
            system: "darwin",
            refused: &[],
        },
        sysroot: Some(Sysroot {
            option: "-isysroot",
            query: &["/no/such/query"],
        }),
        options: &["-arch", "arm64"],
        inputs: &[],
        libraries: &["-lSystem"],
        linker_version: "-Wl,-v",
        temporary: "TMPDIR",
        environment: &[],
    };
    let toolchain = CcToolchain {
        settings: &ROOTED,
        sysroot: Some(PathBuf::from("<SDK>")),
        ..driver()
    };
    assert_eq!(
        arguments(&toolchain, ["a.o", "b.a", "c"]),
        [
            "-arch",
            "arm64",
            "-isysroot",
            "<SDK>",
            "-o",
            "./c",
            "./a.o",
            "./b.a",
            "-lSystem"
        ]
    );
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
}

/// The failure of [`CcToolchain::discover`] with the places `drivers`, held to
/// its code.
fn undiscovered(drivers: Vec<PathBuf>) -> BuildError {
    let sources = CcSources {
        drivers,
        sysroot: None,
    };
    let error = CcToolchain::discover(Target::LINUX_X64, linux(), &sources)
        .expect_err("no usable driver");
    let diagnostic = error.diagnostic("@app", Target::LINUX_X64.triple());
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

/// An object, tools, or an archive of another target than the build names is
/// refused before a linker starts, on every host and in each direction. The
/// file of an earlier build is gone, as after every failure.
#[test]
fn a_part_of_another_profile_is_refused_before_the_link() {
    let prepared = slice_case(FIXTURE);
    let targets = [Target::WINDOWS_X64, Target::LINUX_X64];
    // The start of an object of each, padded to the size that identifies one.
    let elf = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0\x01\0\x3e\0";
    let coff = b"\x64\x86\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
    for (target, other, foreign, holds) in [
        (targets[0], targets[1], elf, "ELF objects for x86-64"),
        (targets[1], targets[0], coff, "COFF objects for x86-64"),
    ] {
        let tree = Tree::new("mismatch");
        let (triple, foreign_triple) = (target.triple(), other.triple());
        let mut options = vibra_build::BuildOptions {
            archive: tree.path("bridge"),
            work_dir: tree.path("work"),
            output: tree.path("app"),
            ..options(triple)
        };
        let member = format!("{:<48}{:<10}`\n", "a.o/", foreign.len());
        let archive = [b"!<arch>\n", member.as_bytes(), foreign].concat();
        std::fs::write(&options.archive, archive).unwrap();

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
    assert!(
        matches!(error, BuildError::LinkFailed { status: None, .. }),
        "{error}"
    );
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
            let Result.ok(value: at) be RelativePath([\"a.txt\"]) endlet
            let outcome be await DirReadText.read(notes at) endlet
            let Result.ok(value: _) be outcome else
              let Result.err(error: FsError.denied()) be outcome else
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
