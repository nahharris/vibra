//! The fixture as linked executables: each program of the slice built by the
//! pipeline against the archive of a profile, and run as a process.
//!
//! The `harness` executable runs in the world of its case, and the `system`
//! executable on a directory the test creates. The status of a process is the
//! one `docs/spec/06-runtime.md`, "Entry outcome", gives its ending. Of the
//! document of the harness only the result is read here.
//!
//! On a host with no native target each test prints the reason and passes, as in
//! `linked`, whose `native_with` decides it for both.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::SystemTime;

use vibra_build::{
    ArchiveProfile, BuildError, Driver, LinkSources, LinkTools, OBJECT_FILE, Profile,
    build_object, build_target, native_target, run_link,
};
use vibra_diagnostics::DiagnosticCode;
use vibra_host::exit::RuntimeEnding;
use vibra_host::launch::{DecodedTargetRun, decode_target_run};

use crate::discovery::Tree;
use crate::image::with_the_next_abi;
use crate::linked::{Ran, alone, decoded, ended, native, native_with, run};
use crate::targets::{SLICE_CASES, directories, project, slice_case, target};

/// The program that reads `a.txt` of its directory twice and returns 0.
const FIXTURE: &str = "V2-RUNTIME-slice-reads-twice";
const FILE_MISSING: &str = "V2-RUNTIME-slice-file-missing";

const QUOTAS: [&str; 2] = ["one", "unbounded"];

/// The executable of `case` linked against the archive of `profile`, built once
/// for the process of the tests. Answers nothing, after printing the reason, on
/// a host with no native target.
fn linked(case: &str, profile: ArchiveProfile) -> Option<&'static Path> {
    linked_with(LinkTools::from_machine, case, profile)
}

/// [`linked`], with the tools `discover` finds.
fn linked_with(
    discover: fn() -> Result<LinkTools, BuildError>,
    case: &str,
    profile: ArchiveProfile,
) -> Option<&'static Path> {
    static EXECUTABLES: [[OnceLock<PathBuf>; 2]; SLICE_CASES.len()] =
        [const { [const { OnceLock::new() }; 2] }; SLICE_CASES.len()];
    let index = SLICE_CASES.iter().position(|name| *name == case);
    let built = &EXECUTABLES[index.expect("a case of the slice")][match profile {
        ArchiveProfile::System => 0,
        ArchiveProfile::Harness => 1,
    }];
    if let Some(executable) = built.get() {
        return Some(executable);
    }
    // A static is never dropped, so the directory is one that the next run of
    // the tests writes over.
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("slice")
        .join(case);
    let (_, options) = native_with(discover, &directory, profile)?;
    let build = || {
        build_target(&slice_case(case), &options)
            .unwrap_or_else(|error| panic!("{case}: {error}"))
            .executable
    };
    Some(built.get_or_init(build))
}

/// The bytes of `file` of the corpus case `case`.
fn case_file(case: &str, file: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/RUNTIME")
        .join(case)
        .join(file);
    std::fs::read(path).unwrap()
}

/// The world of `case`, as the standard input of the harness.
fn world(case: &str) -> Vec<u8> {
    case_file(case, "world.vibon")
}

/// A directory of `tree` that holds the file the fixture reads.
fn holding(tree: &Tree) -> PathBuf {
    let directory = directory(tree, "holding");
    std::fs::write(directory.join("a.txt"), "hello").unwrap();
    directory
}

/// An empty directory of `tree`.
fn directory(tree: &Tree, name: &str) -> PathBuf {
    let directory = tree.path(name);
    std::fs::create_dir(&directory).unwrap();
    directory
}

/// The fixture whose descriptor states the next version of the runtime ABI,
/// linked against the archive of `profile` in `tree`.
fn refused(tree: &Tree, profile: ArchiveProfile) -> Option<PathBuf> {
    let (target, options) = native(&tree.path(""), profile)?;
    let object = build_object(&slice_case(FIXTURE), target.triple()).unwrap();
    std::fs::create_dir_all(&options.work_dir).unwrap();
    let path = options.work_dir.join(OBJECT_FILE);
    std::fs::write(&path, with_the_next_abi(object.into_bytes())).unwrap();
    let tools = &options.toolchain;
    let command = tools.command(&path, &options.archive, &options.output);
    run_link(&command, &tools.environment(&options.work_dir)).unwrap();
    Some(options.output)
}

/// Holds an ending to its status, and standard error to the one line of `code`,
/// or to none for a returned code. The harness writes the line of its counters
/// last, beside its document.
#[track_caller]
pub(crate) fn ends(ran: &Ran, status: i32, code: Option<DiagnosticCode>) {
    let diagnostics = match ran.stderr.split_last() {
        Some((counters, lines)) if !ran.stdout.is_empty() => {
            assert!(counters.starts_with("counters: "), "{ran:?}");
            lines
        }
        _ => &ran.stderr,
    };
    match (code, diagnostics) {
        (None, []) => {}
        (Some(code), [line]) => {
            assert!(line.starts_with(&format!("{} ", code.as_atom())), "{line}");
            // On Linux and macOS the status may be that of an application code
            // too: the document says that the entry returned none.
            if !ran.stdout.is_empty() {
                assert_eq!(decoded(&ran.stdout).application_code, None, "{ran:?}");
            }
        }
        _ => panic!("{ran:?}"),
    }
    assert_eq!(ran.status, Some(status), "{ran:?}");
}

/// 06 Entry outcome: "A built executable passes application codes 0 to 255
/// unchanged and exits with one of four fixed values for its own endings,
/// writing the diagnostic to standard error". The linked trap is that of
/// `linked`.
#[test]
fn atk_native_exit_status_linked() {
    let tree = Tree::new("endings");
    let unavailable = DiagnosticCode::GrantRequiredUnavailable;
    let exhausted = DiagnosticCode::RuntimeMemoryExhausted;
    let incompatible = DiagnosticCode::ToolIncompatibleArtifact;
    let (ok, failed, stopped) = (
        "@command.ok",
        "@command.programFailed",
        "@command.operationalFailure",
    );

    let harness = ArchiveProfile::Harness;
    for (case, limit, status, code, result) in [
        (FIXTURE, None, 0, None, ok),
        ("V2-RUNTIME-slice-guard-refuses", None, 7, None, failed),
        (
            "V2-RUNTIME-slice-exit-guard-replaces",
            None,
            9,
            None,
            failed,
        ),
        // No frame fits in one byte.
        (
            FIXTURE,
            Some("1"),
            RuntimeEnding::MemoryExhausted.status(),
            Some(exhausted),
            stopped,
        ),
        (
            "V2-RUNTIME-slice-required-refused",
            None,
            RuntimeEnding::FailedStartup.status(),
            Some(unavailable),
            stopped,
        ),
    ] {
        let Some(executable) = linked(case, harness) else {
            return;
        };
        for quota in QUOTAS {
            let arguments = std::iter::once(quota).chain(limit).collect::<Vec<_>>();
            let ran = run(executable, &arguments, &world(case));
            ends(&ran, status, code);
            assert_eq!(decoded(&ran.stdout).result, result, "{case}, {quota}");
        }
    }
    let executable = refused(&tree, harness).unwrap();
    for quota in QUOTAS {
        let ran = run(&executable, &[quota], &world(FIXTURE));
        ends(
            &ran,
            RuntimeEnding::RefusedAdmission.status(),
            Some(incompatible),
        );
        assert_eq!(
            ran.stdout, "",
            "nothing was launched, so nothing is observed"
        );
    }

    let system = ArchiveProfile::System;
    let built = linked(FIXTURE, system).unwrap();
    let refused = refused(&tree, system).unwrap();
    let holding = holding(&tree);
    let absent = tree.path("absent");
    for (executable, argument, status, code) in [
        (built, &holding, 0, None),
        (
            built,
            &absent,
            RuntimeEnding::FailedStartup.status(),
            Some(unavailable),
        ),
        (
            &refused,
            &holding,
            RuntimeEnding::RefusedAdmission.status(),
            Some(incompatible),
        ),
    ] {
        let ran = run(executable, &[argument], b"");
        assert_eq!(ran.stdout, "");
        ends(&ran, status, code);
    }
}

/// The status 06 gives the ending `expected` records: the code of a return, and
/// that of a failed startup when a leaf stopped it. No case of the slice ends otherwise.
fn status_of(case: &str, expected: &DecodedTargetRun) -> i32 {
    if let Some(code) = expected.application_code {
        return i32::from(code);
    }
    let stopped = expected.startup.iter().any(|leaf| leaf.failure.is_some());
    assert!(stopped, "{case} ends in neither way");
    RuntimeEnding::FailedStartup.status()
}

#[test]
fn the_cases_exit_as_their_expectations_say() {
    for case in SLICE_CASES {
        let Some(executable) = linked(case, ArchiveProfile::Harness) else {
            return;
        };
        let expected = case_file(case, "target-run.vibon");
        let expected = decode_target_run(Some(case), &expected).unwrap();
        for quota in QUOTAS {
            let ran = run(executable, &[quota], &world(case));
            let status = Some(status_of(case, &expected));
            assert_eq!(ran.status, status, "{case}, {quota}: {ran:?}");
            let result = decoded(&ran.stdout).result;
            assert_eq!(result, expected.result, "{case}, {quota}");
        }
    }
}

/// 06 Native execution: "The shipped launcher uses the system profile and the
/// approved binding recipes. The executable carries the canonical bytes of each
/// approved recipe and reads no recipe, world, quota, or limit from its
/// environment."
#[test]
fn atk_native_system_ignores_environment() {
    let tree = Tree::new("environment");
    let Some(system) = linked(FIXTURE, ArchiveProfile::System) else {
        return;
    };
    let holding = holding(&tree);
    let empty = directory(&tree, "empty");
    let world = world(FILE_MISSING);
    // Each control decides how the harness ends: the world has no file, and no
    // frame fits in the limit.
    let harness = linked(FIXTURE, ArchiveProfile::Harness).unwrap();
    assert_eq!(run(harness, &["one"], &world).status, Some(3));
    assert_eq!(
        run(harness, &["one", "1"], &world).status,
        Some(RuntimeEnding::MemoryExhausted.status())
    );
    const FAULT: &str = "driver=wrongReply:fs.readText:1";
    assert_eq!(
        run(harness, &["one", FAULT], &world).status,
        Some(RuntimeEnding::DefectTrap.status())
    );
    // The text of a refused `driver` control, which the shipped archive lacks.
    let has_control = |executable: &Path| {
        let bytes = std::fs::read(executable).unwrap();
        String::from_utf8_lossy(&bytes).contains("names no fault at a call")
    };
    assert_eq!([harness, system].map(has_control), [true, false]);

    let alone_ran = run(system, &[&holding], b"");
    let expected = Ran {
        status: Some(0),
        stdout: String::new(),
        stderr: Vec::new(),
    };
    assert_eq!(alone_ran, expected);
    let mut command = alone(system);
    // The harness fails for a stack of no bytes.
    command
        .arg(&holding)
        .args(["one", "1", "stack=0", FAULT])
        .current_dir(&empty);
    for prefix in ["", "VIBRA_", "NEXUS_"] {
        for (name, value) in [
            ("PROFILE", "harness"),
            ("QUOTA", "one"),
            ("LIMIT", "1"),
            ("MEMORY_LIMIT", "1"),
            ("WORLD", std::str::from_utf8(&world).unwrap()),
            ("ARGS", empty.to_str().unwrap()),
            ("DRIVER", "wrongReply:fs.readText:1"),
        ] {
            command.env(format!("{prefix}{name}"), value);
        }
    }
    assert_eq!(ended(&mut command, &world), alone_ran);

    // The recipe names the argument at index 0, and no other is read.
    for (arguments, status) in [([&holding, &empty], 0), ([&empty, &holding], 3)] {
        let ran = run(system, &arguments, b"");
        assert_eq!(ran.status, Some(status), "{arguments:?}: {ran:?}");
    }
}

/// Questions, Q12: the directory's grant admits two invocations and the program
/// awaits two reads, so a read that was submitted twice would be refused, and
/// the program would return 3.
#[test]
fn both_reads_succeed_within_a_limit_of_two_on_the_system() {
    let tree = Tree::new("limit");
    let case = "V2-RUNTIME-slice-limit-exact";
    let Some(executable) = linked(case, ArchiveProfile::System) else {
        return;
    };
    ends(&run(executable, &[holding(&tree)], b""), 0, None);
}

/// The demo of v0.0.3 M1 on the shipped profile and real directories: the log
/// ends with the two appends of its one stored plan, and the copy exists only
/// where the optional directory does.
#[test]
fn the_demo_leaves_its_final_bytes_on_the_system() {
    const LOG: &str = "start\ndone\ndone\n";
    for case in [
        "V2-RUNTIME-demo-optional-granted",
        "V2-RUNTIME-demo-division",
    ] {
        let tree = Tree::new("demo");
        let Some((_, options)) = native(&tree.path(""), ArchiveProfile::System) else {
            return;
        };
        let built = build_target(&slice_case(case), &options).unwrap();
        for granted in [true, false] {
            let log = directory(&tree, &format!("log-{granted}"));
            std::fs::write(log.join("log.txt"), "start\n").unwrap();
            let mirror = tree.path(&format!("mirror-{granted}"));
            if granted {
                std::fs::create_dir(&mirror).unwrap();
            }
            let ran = run(&built.executable, &[&log, &mirror], b"");
            ends(&ran, 0, None);
            let read = |path: PathBuf| std::fs::read_to_string(path).unwrap();
            assert_eq!(read(log.join("log.txt")), LOG);
            assert_eq!(std::fs::read_dir(&log).unwrap().count(), 1);
            assert_eq!(mirror.exists(), granted);
            if granted {
                assert_eq!(read(mirror.join("copy.txt")), LOG);
            }
        }
    }
}
/// The transfers the program of [`spinning`] makes after each read. A read of
/// the system takes hundreds of microseconds and a transfer does not, so the
/// tests count transfers and make a tenth as many reads.
const HOPS: u32 = 10;

/// The executable of a program that reads its file, then comes back to the read
/// through [`HOPS`] awaits, each in tail position, for ever: only the refusal of
/// a read ends it. Its directory admits a read for each `HOPS` of `transfers`,
/// and it returns 5 when the next is refused for that and 6 when one fails
/// otherwise.
fn spinning(tree: &Tree, profile: ArchiveProfile, transfers: u32) -> Option<PathBuf> {
    let (_, options) = native(&tree.path(""), profile)?;
    let limit = transfers / HOPS;
    let hops: String = (1..HOPS)
        .map(|hop| {
            let next = (hop + 1) % HOPS;
            format!(
                "proc hop{hop} takes {{notes: DirReadText at: RelativePath}}
                  returns code: ExitCode performs {{DirReadText}}
                  do return await hop{next}(notes at) endproc\n"
            )
        })
        .collect();
    let program = target(
        &project(
            "@std.env.EnvReadArgs @std.fs.DirReadText",
            &directories(&["notes"], &format!("limits: {{invocations: {limit}u64}}")),
        ),
        &format!(
            "use @std.env.EnvReadArgs enduse
            use @std.fs.DirReadText enduse
            use @std.fs.FsError enduse
            use @std.fs.RelativePath enduse
            use @std.process.ExitCode enduse
            proc hop0 takes {{notes: DirReadText at: RelativePath}}
              returns code: ExitCode performs {{DirReadText}}
              do
                let outcome be await DirReadText.read(notes at) endlet
                let Result.ok(value: _) be outcome else
                  let Result.err(error: FsError.limitExceeded()) be outcome else
                    return ExitCode(6u8)
                  endlet
                  return ExitCode(5u8)
                endlet
                return await hop1(notes at)
              endproc
            {hops}
            proc main takes {{args: EnvReadArgs notes: DirReadText}}
              returns code: ExitCode performs {{DirReadText}}
              do
                let Result.ok(value: at) be RelativePath([\"a.txt\"]) endlet
                return await hop0(notes at)
              endproc"
        ),
    );
    Some(build_target(&program, &options).unwrap().executable)
}
/// The number after `name` in the line of the harness's counters.
fn counter(ran: &Ran, name: &str) -> u64 {
    let line = ran.stderr.last().expect("the line of the counters");
    let (counters, _) = line.split_once("; ").expect("the dispatches");
    counters
        .trim_start_matches("counters: ")
        .split(", ")
        .find_map(|counter| counter.strip_prefix(name)?.trim().parse().ok())
        .unwrap_or_else(|| panic!("no `{name}`: {counters}"))
}

/// 07 "Required coverage", item 13: "Tail calls through […] `return await` reuse
/// their activation for at least 100,000 transfers." In the harness ten times
/// the transfers leave the peak of frames and of live storage as it was, and the
/// shipped profile, which counts nothing, makes a hundred thousand and ends by
/// the refusal of the read after them.
#[test]
fn native_tail_awaits_reuse_their_activation() {
    let world = b"{format: @hostWorld.v2 directories: [\"/notes\"]
        files: [\"/notes/a.txt\": \"hello\"] args: [\"/notes\"]}";
    let mut peaks = Vec::new();
    for transfers in [1_000, 10_000] {
        let tree = Tree::new("spinning");
        let Some(executable) = spinning(&tree, ArchiveProfile::Harness, transfers)
        else {
            return;
        };
        let ran = run(&executable, &["unbounded"], world);
        ends(&ran, 5, None);
        // The entry makes one more, to the first read.
        assert_eq!(counter(&ran, "tail transfers"), u64::from(transfers) + 1);
        assert_eq!(counter(&ran, "live"), 0);
        peaks.push((counter(&ran, "peak frames"), counter(&ran, "peak live")));
    }
    assert_eq!(
        peaks[0], peaks[1],
        "the peak of frames, and of live storage"
    );

    let tree = Tree::new("spinning-system");
    let executable = spinning(&tree, ArchiveProfile::System, 100_000).unwrap();
    ends(&run(&executable, &[holding(&tree)], b""), 5, None);
}

/// The names, contents, and times of change of the files of `directory`.
fn state(directory: &Path) -> Vec<(PathBuf, Vec<u8>, SystemTime)> {
    let mut files = std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let modified = path.metadata().unwrap().modified().unwrap();
            (path.clone(), std::fs::read(path).unwrap(), modified)
        })
        .collect::<Vec<_>>();
    files.sort();
    files
}

/// 06 Native execution: "Before startup or any program action, the runtime MUST
/// check the runtime ABI". An argument that names no directory shows the order:
/// a startup that reached it would end as a failed startup, as that of the same
/// program with the right version does. The directory is unchanged; that no driver is called
/// is the bridge's `atk_native_admission_before_startup`, since a file opened for
/// reading leaves no mark to see from outside.
#[test]
fn a_refused_descriptor_starts_nothing() {
    let tree = Tree::new("refused");
    let Some(refused) = refused(&tree, ArchiveProfile::System) else {
        return;
    };
    let admitted = linked(FIXTURE, ArchiveProfile::System).unwrap();
    let watched = holding(&tree);
    let absent = tree.path("absent");
    let before = state(&watched);
    for (argument, unrefused) in [
        (&watched, 0),
        (&absent, RuntimeEnding::FailedStartup.status()),
    ] {
        let run_in = |executable| {
            ended(
                alone(executable).arg(argument).current_dir(&watched),
                b"input",
            )
        };
        assert_eq!(run_in(admitted).status, Some(unrefused));
        let ran = run_in(&refused);
        ends(
            &ran,
            RuntimeEnding::RefusedAdmission.status(),
            Some(DiagnosticCode::ToolIncompatibleArtifact),
        );
        assert!(ran.stderr[0].contains("runtime ABI"), "{ran:?}");
        assert_eq!(ran.stdout, "");
    }
    assert_eq!(state(&watched), before);
    assert!(!absent.exists());
}

/// 06 Native execution: "Generated objects link with a static runtime archive".
/// The object and the directory of the build are gone when the executable runs.
/// It is moved and not copied: a process that writes an executable itself may
/// find it busy when it starts it, while another thread starts a child.
#[test]
fn the_executable_runs_alone_in_an_empty_directory() {
    let build = Tree::new("build");
    let Some((_, options)) = native(&build.path(""), ArchiveProfile::System) else {
        return;
    };
    let built = build_target(&slice_case(FIXTURE), &options).unwrap();
    let tree = Tree::new("moved");
    let home = directory(&tree, "home");
    let moved = home.join("app.exe");
    std::fs::rename(&built.executable, &moved).unwrap();
    drop(build);
    assert!(!built.object.exists() && !built.executable.exists());

    let mut command = alone(&moved);
    command.arg(holding(&tree)).current_dir(&home);
    ends(&ended(&mut command, b""), 0, None);
    assert_eq!(std::fs::read_dir(&home).unwrap().count(), 1);
}

/// The marker that makes the test below run as its own child.
const CHILD: &str = "VIBRA_BUILD_HIDDEN_TOOLS_CHILD";

/// 06 Native execution: "An executable MUST be qualified on the platform it
/// targets: Windows x64, Linux x86-64, and macOS arm64." The child is a test
/// that links, on a machine where discovery has nothing to start from: it fails
/// and names the tool where there is a native target, and elsewhere it says why
/// it did not run. Its output is captured as that of any test is.
#[test]
fn atk_native_not_run_reason() {
    let (case, profile) = (FIXTURE, ArchiveProfile::Harness);
    if std::env::var_os(CHILD).is_some() {
        let hidden = || LinkTools::discover(&LinkSources::none()?);
        assert!(linked_with(hidden, case, profile).is_none());
        return;
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "executable::atk_native_not_run_reason"])
        .env(CHILD, "1")
        .output()
        .unwrap();
    let written = [output.stdout, output.stderr].concat();
    let written = String::from_utf8_lossy(&written);
    assert!(written.contains("running 1 test"), "{written}");
    let not_run = "executable::atk_native_not_run_reason: NOT RUN: no native target \
                   on this platform";
    let found = linked(case, profile);
    if native_target().is_ok() {
        assert!(!output.status.success(), "a silent pass:\n{written}");
        let tools: &[&str] = match Profile::host().expect("a profile").driver {
            Driver::Msvc => &[
                "no usable MSVC linker was found",
                "vswhere.exe",
                "Windows SDK",
            ],
            Driver::Cc(_) => &[
                "no usable C compiler driver was found",
                "a C compiler driver: no place is known",
            ],
        };
        let code = [DiagnosticCode::ToolMissingLinkTool.as_atom()];
        for named in code.iter().chain(tools) {
            assert!(written.contains(named), "{named}:\n{written}");
        }
        assert!(!written.contains("NOT RUN"), "{written}");
        assert!(found.expect("the tools of this machine").is_file());
    } else {
        assert!(output.status.success(), "{written}");
        assert!(written.contains(not_run), "a silent pass:\n{written}");
        assert_eq!(found, None);
    }
}
