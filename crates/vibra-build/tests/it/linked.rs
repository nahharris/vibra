//! Executables: hand-built programs emitted, linked against the runtime archive
//! of each profile, and run as processes, and what a build of the fixture
//! writes. The endings of the fixture itself are in `executable`.
//!
//! On a host with no native target each test prints the reason and passes. On
//! one with a target nothing is skipped: a missing archive or a missing tool
//! fails the test and names the command that provides it.

use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use vibra_build::{
    ArchiveProfile, BuildError, BuildOptions, Driver, LinkTools, OBJECT_FILE, Profile,
    Target, archive, build_object, build_target, link_object, native_target,
};
use vibra_codegen::{Inputs, ObjectFormat, emit};
use vibra_diagnostics::{ByteSpan, DiagnosticCode};
use vibra_exec::{
    Block, FuncId, Function, Inst, ObjectKind, OriginId, Program, ScalarClass, Slot,
    Terminator, verified,
};
use vibra_host::exit::{RuntimeEnding, StatusTarget};
use vibra_host::launch::{DecodedTargetRun, decode_target_run};
use vibra_host::launch_data::{LaunchRecord, encode, encode_origins, origins_digest};
use vibra_host::trace::StdlibIdentity;
use vibra_ir::{Row, SourceOrigin, Trap};

use crate::discovery::Tree;
use crate::on_target::on_each_target;
use crate::process;
use crate::targets::slice_case;

/// Give the running test binary a private installation path under Cargo's
/// target directory. On Linux, copying can leave a writable descriptor in
/// a concurrent child until exec, making the probe fail with ETXTBSY.
/// These probes only read the runner and change files beside it.
pub(crate) fn stage_probe(runner: &Path, probe: &Path) {
    #[cfg(target_os = "linux")]
    std::fs::hard_link(runner, probe).expect("link the test runner");
    #[cfg(not(target_os = "linux"))]
    std::fs::copy(runner, probe).expect("copy the test runner");
}

/// What provides the link tools of this host on a machine that has none.
fn tools_command() -> &'static str {
    match Profile::host().map(|profile| profile.driver) {
        Some(Driver::Cc(settings)) if settings.sysroot.is_some() => {
            "xcode-select --install"
        }
        Some(Driver::Cc(_)) => "sudo apt-get install gcc libc6-dev",
        _ => {
            "winget install Microsoft.VisualStudio.2022.BuildTools --override \"--add Microsoft.VisualStudio.Workload.VCTools --includeRecommended\""
        }
    }
}

/// A world with nothing in it.
const WORLD: &str = "{format = @hostWorld.v2}";

const PROFILES: [ArchiveProfile; 2] = [ArchiveProfile::System, ArchiveProfile::Harness];

/// The program of one function that has no leaf.
fn program(slots: u32, insts: Vec<Inst>, term: Terminator) -> Program {
    let blocks = vec![Block { insts, term }];
    Program::new(
        vec![Function::new("main", 0, false, slots, blocks)],
        FuncId(0),
    )
}

/// Returns the `ExitCode` of `code`.
fn returns(code: u8) -> Program {
    let insts = vec![
        Inst::Scalar {
            dst: Slot(0),
            class: ScalarClass::I32,
            bits: u64::from(code),
        },
        Inst::Build {
            dst: Slot(1),
            kind: ObjectKind::Wrapper,
            variant: 0,
            cells: vec![Slot(0)],
        },
    ];
    program(2, insts, Terminator::Return { value: Slot(1) })
}

/// Stops with the trap of an invalid host value at the second of two origins.
fn traps() -> Program {
    let origins = vec![
        SourceOrigin::new("app/main.vib", ByteSpan::new(3, 9)),
        SourceOrigin::new("app/main.vib", ByteSpan::new(20, 34)),
    ];
    let term = Terminator::Trap {
        trap: Trap::InvalidHostValue,
        origin: OriginId(2),
    };
    program(1, Vec::new(), term).with_origins(origins)
}

/// The launch record of a target `@app` whose entry has no leaf.
fn launch_record() -> LaunchRecord {
    LaunchRecord {
        target: "@app".to_owned(),
        target_origin: SourceOrigin::new("project.vibon", ByteSpan::new(80, 84)),
        revision: format!("sha256:{}", "0".repeat(64)),
        library: StdlibIdentity {
            package: "std".to_owned(),
            version: "0.0.2".to_owned(),
        },
        row: Row::new([]).unwrap(),
        ceiling: Row::new([]).unwrap(),
        leaves: Vec::new(),
    }
}

/// Writes why a test did not run to the process's standard error, past the
/// capture of the test harness: a captured line of a test that passes is seen by
/// nobody.
pub(crate) fn not_run(reason: &str) {
    let _ = writeln!(std::io::stderr(), "{}", not_run_line(reason));
}

/// The line of [`not_run`]. It names the test, whose name is that of its thread.
pub(crate) fn not_run_line(reason: &str) -> String {
    let thread = std::thread::current();
    let test = thread.name().expect("a test runs in a thread of its name");
    format!("{test}: NOT RUN: {reason}")
}

#[test]
fn the_line_of_a_test_that_did_not_run_names_the_test() {
    assert_eq!(
        not_run_line("no native target"),
        "linked::the_line_of_a_test_that_did_not_run_names_the_test: \
         NOT RUN: no native target"
    );
}

/// The host's target, and the options that link for it against the archive of
/// `profile` in `directory`. Answers nothing, after printing the reason, on a
/// host with no native target.
pub(crate) fn native(
    directory: &Path,
    profile: ArchiveProfile,
) -> Option<(Target, BuildOptions)> {
    native_with(LinkTools::from_machine, directory, profile)
}

/// [`native`], with the tools `discover` finds. This is the one place that
/// decides whether a test that links runs: [`native_target`] answers for the
/// platform, and on one with a target an absent tool or archive is a failure.
pub(crate) fn native_with(
    discover: fn() -> Result<LinkTools, BuildError>,
    directory: &Path,
    profile: ArchiveProfile,
) -> Option<(Target, BuildOptions)> {
    let target = match native_target() {
        Ok(target) => target,
        Err(reason) => {
            not_run(reason);
            return None;
        }
    };
    let toolchain = discover().unwrap_or_else(|error| {
        let code = DiagnosticCode::ToolMissingLinkTool.as_atom();
        panic!(
            "{code} {error}\ninstall the tools with\n  {}",
            tools_command()
        )
    });
    let archive = archive(profile).unwrap_or_else(|command| {
        panic!("the {profile:?} archive is absent; build it with\n  {command}")
    });
    let name = format!("{profile:?}");
    let options = BuildOptions {
        triple: target.triple().to_owned(),
        toolchain,
        archive,
        profile,
        work_dir: directory.join(format!("{name}-work")),
        output: directory.join(format!("{name}.exe")),
    };
    Some((target, options))
}

/// Emits `program` and links it against the archive of `profile` in `tree`.
/// Answers no path on a host with no native target.
fn linked(tree: &Tree, profile: ArchiveProfile, program: &Program) -> Option<PathBuf> {
    let (target, options) = native(&tree.path(""), profile)?;
    let origins = encode_origins(&program.origins).into_bytes();
    let inputs = Inputs {
        registry_minor: program.registry_minor(),
        symbols: program.host_symbols().into_iter().collect(),
        launch_record: encode(&launch_record()).into_bytes(),
        origins_digest: origins_digest(&origins),
        origins,
    };
    let object = emit(verified(program).unwrap(), &target, &inputs).unwrap();
    let built = link_object("@app", &object, &options).unwrap();
    assert_eq!(built.executable, options.output);
    Some(built.executable)
}

/// The counters of step 10 are the harness's alone: the archive an executable
/// is linked against holds neither the function that counts the units charged
/// nor the one that counts the calls of a routine. The harness archive holds
/// both, so their names are the ones to look for.
#[test]
fn the_system_archive_has_no_counter() {
    for profile in PROFILES {
        let tree = Tree::new("counters");
        let Some((_, options)) = native(&tree.path(""), profile) else {
            return;
        };
        let archive = std::fs::read(&options.archive).expect("the archive reads");
        for counter in ["count_charged", "count_routine"] {
            let held = archive
                .windows(counter.len())
                .any(|bytes| bytes == counter.as_bytes());
            let counts = matches!(profile, ArchiveProfile::Harness);
            assert_eq!(held, counts, "{profile:?}: {counter}");
        }
    }
}

/// How a process ended, and what it wrote.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Ran {
    pub(crate) status: Option<i32>,
    pub(crate) stdout: String,
    pub(crate) stderr: Vec<String>,
}

/// Runs `executable` with `arguments` and `input`, as [`alone`] does.
pub(crate) fn run(
    executable: &Path,
    arguments: &[impl AsRef<OsStr>],
    input: &[u8],
) -> Ran {
    ended(alone(executable).args(arguments), input)
}

/// `executable` in an environment that holds the system's directory alone.
pub(crate) fn alone(executable: &Path) -> Command {
    let mut command = Command::new(executable);
    command.env_clear();
    if let Some(root) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", root);
    }
    command
}

/// Runs `command` with `input` and waits for its end, within the deadline of a
/// bounded run: a process that does not end in time is killed and reaped, and
/// fails the test with what it wrote.
pub(crate) fn ended(command: &mut Command, input: &[u8]) -> Ran {
    let ended = process::run(command, input, process::Limits::default())
        .unwrap_or_else(|error| panic!("{command:?}: {error}"));
    assert!(
        ended.stdout.is_whole() && ended.stderr.is_whole(),
        "{command:?} wrote more than a run keeps"
    );
    Ran {
        status: ended.status.code(),
        stdout: String::from_utf8(ended.stdout.bytes).unwrap(),
        stderr: String::from_utf8(ended.stderr.bytes)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect(),
    }
}

/// The one document of a standard output.
pub(crate) fn decoded(stdout: &str) -> DecodedTargetRun {
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    decode_target_run(None, stdout.trim_end().as_bytes()).unwrap()
}

on_each_target! {
    /// The fixture through the whole pipeline. The build writes the object and the
    /// linker's files in the work directory, and the executable, and no more.
    #[test]
    fn the_build_links() {
        let tree = Tree::new("fixture");
        let Some((target, options)) = native(&tree.path(""), ArchiveProfile::Harness)
        else {
            return;
        };
        let prepared = slice_case("V2-RUNTIME-slice-reads-twice");
        let built = build_target(&prepared, &options).unwrap();
        assert_eq!(built.executable, options.output);
        let executable = std::fs::read(&built.executable).unwrap();
        let magic: &[u8] = match target.format() {
            ObjectFormat::Coff => b"MZ",
            ObjectFormat::Elf => b"\x7fELF",
            ObjectFormat::MachO => b"\xcf\xfa\xed\xfe",
        };
        assert!(executable.starts_with(magic));
        // The linker of macOS warns of what it assumes of an object, on a link that
        // succeeds.
        if target.format() == ObjectFormat::MachO {
            assert_eq!(built.link_output, "", "{}", built.command);
        }
        assert_eq!(built.object, options.work_dir.join(OBJECT_FILE));
        let object = std::fs::read(&built.object).unwrap();
        let emitted = build_object(&prepared, target.triple()).unwrap();
        assert!(object == emitted.as_bytes(), "the object is the pipeline's");
        let mut written = std::fs::read_dir(tree.path(""))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect::<Vec<_>>();
        written.sort();
        let mut expected = [options.work_dir, options.output];
        expected.sort();
        assert_eq!(written, expected);
        println!(
            "object: {} bytes, executable: {} bytes",
            object.len(),
            executable.len()
        );
    }
}

on_each_target! {
    /// 06 Native execution: "Generated objects link with a static runtime archive
    /// that contains the Nexus kernel, the shared host and native implementations,
    /// and the launcher."
    #[test]
    fn the_first_executable_exits_with_the_programs_code() {
        // On Linux and macOS 102 is the status of memory exhaustion too.
        for code in [0, 7, 102, 255] {
            let tree = Tree::new("returns");
            for profile in PROFILES {
                let Some(executable) = linked(&tree, profile, &returns(code)) else {
                    return;
                };
                if profile == ArchiveProfile::System {
                    // Arguments and input are nothing to a program with no leaf.
                    let ran = run(&executable, &["one", "two"], b"input");
                    assert_eq!(ran.status, Some(i32::from(code)));
                    assert_eq!((ran.stdout.as_str(), ran.stderr.len()), ("", 0));
                    continue;
                }
                let documents = ["one", "unbounded"].map(|quota| {
                    let ran = run(&executable, &[quota], WORLD.as_bytes());
                    assert_eq!(ran.status, Some(i32::from(code)), "{:?}", ran.stderr);
                    let document = decoded(&ran.stdout);
                    assert_eq!(document.application_code, Some(code));
                    assert_eq!(document.trap, None);
                    let [counters] = ran.stderr.as_slice() else {
                        panic!("{:?}", ran.stderr);
                    };
                    assert!(counters.starts_with("counters: "), "{counters}");
                    ran.stdout
                });
                assert_eq!(documents[0], documents[1]);
            }
        }
    }
}

on_each_target! {
    /// 06 Traps: "The observation holds the exact trap code and the source origin
    /// record, or no origin when none is known, and every executor MUST agree on
    /// them." The origin of the program is the second of its table, so an ordinal
    /// would be seen.
    #[test]
    fn a_linked_executable_ends_in_the_trap_and_the_span_of_its_origin() {
        let tree = Tree::new("traps");
        let atom = Trap::InvalidHostValue.atom();
        for profile in PROFILES {
            let Some(executable) = linked(&tree, profile, &traps()) else {
                return;
            };
            let ran = run(&executable, &["one"], WORLD.as_bytes());
            assert_eq!(
                ran.status,
                Some(RuntimeEnding::DefectTrap.status()),
                "{:?}",
                ran.stderr
            );
            let line = &ran.stderr[0];
            assert!(line.starts_with(&format!("{atom} ")), "{line}");
            assert!(line.ends_with(" app/main.vib:20..34"), "{line}");
            if profile == ArchiveProfile::System {
                assert_eq!((ran.stdout.as_str(), ran.stderr.len()), ("", 1));
                continue;
            }
            assert_eq!(ran.stderr.len(), 2, "{:?}", ran.stderr);
            assert!(ran.stderr[1].starts_with("counters: "), "{:?}", ran.stderr);
            let trap = decoded(&ran.stdout).trap.expect("a trap");
            assert_eq!(trap.trap_code, atom);
            let origin = trap.origin.expect("an origin");
            assert_eq!(origin.source_id, "app/main.vib");
            assert_eq!((origin.start, origin.end), (20, 34));
            let record = "origin = {sourceId = \"app/main.vib\" start = 20u64 end = 34u64}";
            assert!(ran.stdout.contains(record), "{}", ran.stdout);
        }
    }
}

/// An input that is no world and an argument the harness does not know end the
/// harness with the status of its own failure, and no program is launched.
#[test]
fn the_harness_executable_fails_for_its_own_input() {
    let tree = Tree::new("harness");
    let harness = ArchiveProfile::Harness;
    let Some(executable) = linked(&tree, harness, &returns(0)) else {
        return;
    };
    for (arguments, input) in [
        (["one"], &b"\xff not a world"[..]),
        (["one"], b""),
        (["many"], WORLD.as_bytes()),
    ] {
        let ran = run(&executable, &arguments, input);
        assert_eq!(
            ran.status,
            Some(StatusTarget::HOST.harness_failure()),
            "{:?}",
            ran.stderr
        );
        assert_eq!(ran.stdout, "");
        assert_eq!(ran.stderr.len(), 1, "{:?}", ran.stderr);
    }
}
