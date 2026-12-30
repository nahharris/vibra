//! Startup and the broker in linked processes: `docs/spec/06-runtime.md`,
//! "Entry outcome" and "Host calls", and `docs/spec/04-programs-and-packages.md`,
//! "Startup order".
//!
//! The `system` executable shows what a process and its parent see: the status,
//! the streams, and a real clock and random source. The `harness` executable
//! shows what the driver was asked, and, by its control `driver`, what a driver
//! that misbehaves at one call does to a run.
//!
//! On a host with no native target each test prints the reason and passes, as
//! in `linked`, whose `native_with` decides it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use vibra_build::{ArchiveProfile, Driver, Profile, build_target};
use vibra_diagnostics::DiagnosticCode;
use vibra_host::exit::RuntimeEnding;
use vibra_host::launch::DecodedTargetRun;
use vibra_host::recipe::{PROVIDERS, Provider, ProviderRow};
use vibra_host::trace::{Event, Phase};
use vibra_ir::Trap;

use crate::discovery::Tree;
use crate::executable::ends;
use crate::linked::{Ran, alone, decoded, ended, native, not_run, run};
use crate::targets::{project, target};

const QUOTAS: [&str; 2] = ["one", "unbounded"];

/// The executable of the entry `main`, built in `tree`. `leaves` are the
/// recipes after the leaf `@args`, which reads the arguments.
pub(crate) fn built(
    tree: &Tree,
    profile: ArchiveProfile,
    effects: &str,
    leaves: &str,
    main: &str,
) -> Option<PathBuf> {
    let (_, options) = native(&tree.path(""), profile)?;
    let program = target(&project(effects, &format!("[{leaves}]")), main);
    Some(build_target(&program, &options).unwrap().executable)
}

/// The recipe of the arguments, with `limits`, which is empty or a field.
pub(crate) fn arguments(limits: &str) -> String {
    format!(
        "@args = {{provider = @host.env.args resource = {{kind = @processArguments}} \
         {limits} after = []}}\n"
    )
}

/// The recipe of `leaf` over the directory the argument at `index` names.
pub(crate) fn directory(leaf: &str, index: usize) -> String {
    format!(
        "@{leaf} = {{provider = @host.fs.directory
        resource = {{kind = @argumentPath index = {index}u64 source = @args}}
        policy = {{format = @scopePolicy.v1 family = @filesystem expression =
        {{kind = @fileRule root = @{leaf} prefix = [] depth = @tree actions = [@read]
        names = {{kind = @anyName}}}}}} after = [@args]}}\n"
    )
}

/// The recipe of `leaf` over the resource of `provider`.
pub(crate) fn recipe(leaf: &str, provider: Provider) -> String {
    let resource = match provider {
        Provider::FsDirectory => return directory(leaf, 2),
        Provider::IoStdin | Provider::IoStdout | Provider::IoStderr => {
            "kind = @processStream"
        }
        Provider::EnvVars => "kind = @variableSet names = [\"HOME\"]",
        Provider::EnvArgs => "kind = @processArguments",
        Provider::TimeWall | Provider::TimeMonotonic => "kind = @systemClock",
        Provider::Random => "kind = @systemRandom",
    };
    let provider = provider.atom();
    format!("@{leaf}: {{provider: {provider} resource: {{{resource}}} after: []}}\n")
}

/// A program whose leaves are acquired in the order `@args`, `@dir` (argument
/// 0), `@first`, a grant of `row`, `@last` (argument 1), and `@out`. Its entry
/// returns 5 when `@first` is absent, and otherwise writes `entered` and
/// returns 0.
fn of_provider(tree: &Tree, row: &ProviderRow, optional: bool) -> Option<PathBuf> {
    let interface = row.grant_types[0];
    let mut paths = BTreeSet::from([
        "@std.env.EnvReadArgs".to_owned(),
        "@std.fs.DirReadText".to_owned(),
        "@std.io.StdoutText".to_owned(),
        "@std.process.ExitCode".to_owned(),
    ]);
    let path = interface.owner().path();
    paths.insert(format!("@{}", path.trim_start_matches('@')));
    let imports: String = paths
        .iter()
        .map(|path| format!("use {path} enduse\n"))
        .collect();
    let name = interface.name();
    let (first, check) = if optional {
        (
            format!("Option({name})"),
            "let Option.some(value: _) be first else return ExitCode(5u8) endlet",
        )
    } else {
        (name.to_owned(), "")
    };
    let leaves = [
        arguments(""),
        directory("dir", 0),
        recipe("first", row.provider),
        directory("last", 1),
        recipe("out", Provider::IoStdout),
    ];
    built(
        tree,
        ArchiveProfile::System,
        "@std.env.EnvReadArgs @std.io.StdoutText",
        &leaves.concat(),
        &format!(
            "{imports}
            proc main
              takes {{args: EnvReadArgs dir: DirReadText first: {first}
                last: DirReadText out: Option(StdoutText)}}
              returns code: ExitCode performs {{StdoutText}}
              do
                {check}
                let Option.some(value = stream) be out else return ExitCode(6u8) endlet
                let Result.ok(value = _) be await StdoutText.write(stream \"entered\")
                  else return ExitCode(7u8) endlet
                return ExitCode(0u8)
              endproc"
        ),
    )
}

/// Holds `ran` to a startup that the leaf `leaf` stopped with `code`: the
/// status, one line for a person, and nothing the program wrote.
#[track_caller]
fn stopped(ran: &Ran, leaf: &str, code: DiagnosticCode) {
    ends(ran, RuntimeEnding::FailedStartup.status(), Some(code));
    assert_eq!(ran.stdout, "", "{ran:?}");
    assert!(ran.stderr[0].contains(&format!("`@{leaf}`")), "{ran:?}");
}

/// `executable` started with the standard stream of `provider` closed, which
/// `std` has no way to ask for and a POSIX shell has.
fn without(provider: Provider, executable: &Path) -> Command {
    let closed = match provider {
        Provider::IoStdin => "<&-",
        Provider::IoStdout => ">&-",
        Provider::IoStderr => "2>&-",
        other => panic!("{other:?} is no stream"),
    };
    let mut command = alone(Path::new("/bin/sh"));
    command
        .args(["-c", &format!("exec \"$@\" {closed}"), "sh"])
        .arg(executable);
    command
}

/// The leaf of `row`, required and optional, on the shipped archive.
fn each_outcome_of(row: &ProviderRow) {
    let provider = row.provider;
    let tree = Tree::new(&format!("startup-{provider:?}"));
    let [held, absent] = ["held", "absent"].map(|name| tree.path(name));
    let unavailable = DiagnosticCode::GrantRequiredUnavailable;
    for optional in [false, true] {
        let build = Tree::new(&format!("startup-{provider:?}-{optional}"));
        let Some(executable) = of_provider(&build, row, optional) else {
            return;
        };
        std::fs::create_dir_all(&held).unwrap();

        // Every leaf acquired: the entry runs, and an optional leaf is there.
        let ran = run(&executable, &[&held, &held, &held], b"");
        assert_eq!(ran.stdout, "entered", "{provider:?}: {ran:?}");
        assert_eq!((ran.status, ran.stderr.len()), (Some(0), 0), "{ran:?}");

        // A later leaf refused, with the grant of the row held.
        stopped(
            &run(&executable, &[&held, &absent, &held], b""),
            "last",
            unavailable,
        );

        // The leaf of the row refused. A process without a stream has a test of
        // its own. 04 "Startup order": the other issuers never refuse, and no
        // input of a process makes the system unable to provide them.
        if provider == Provider::FsDirectory {
            refused_first(
                provider,
                optional,
                &run(&executable, &[&held, &held, &absent], b""),
            );
        }
    }
}

/// Holds `ran` to a run in which the leaf of `provider` was refused: a required
/// one stopped startup, and an optional one is absent in the entry.
#[track_caller]
fn refused_first(provider: Provider, optional: bool, ran: &Ran) {
    if optional {
        assert_eq!(ran.status, Some(5), "{provider:?}: {ran:?}");
        assert_eq!((ran.stdout.as_str(), ran.stderr.len()), ("", 0), "{ran:?}");
    } else if provider == Provider::IoStderr {
        // The line has no stream to go to.
        let status = RuntimeEnding::FailedStartup.status();
        assert_eq!(ran.status, Some(status), "{ran:?}");
        assert_eq!((ran.stdout.as_str(), ran.stderr.len()), ("", 0), "{ran:?}");
    } else {
        stopped(ran, "first", DiagnosticCode::GrantRequiredUnavailable);
    }
}

/// 04 "Startup order": a stream is refused when "the process has no such
/// stream". The leaf `@dir` is acquired before it, so the directory it holds
/// must not take the place of the closed stream.
#[test]
fn a_stream_the_process_lacks_is_refused_after_a_directory_is_held() {
    if let Some(Driver::Msvc) = Profile::host().map(|profile| profile.driver) {
        not_run("no way here to start a process without a standard stream");
        return;
    }
    let tree = Tree::new("startup-closed");
    for provider in [Provider::IoStdin, Provider::IoStdout, Provider::IoStderr] {
        for optional in [false, true] {
            let build = Tree::new(&format!("startup-closed-{provider:?}-{optional}"));
            let Some(executable) = of_provider(&build, provider.row(), optional) else {
                return;
            };
            let held = tree.path("held");
            std::fs::create_dir_all(&held).unwrap();
            let mut command = without(provider, &executable);
            let ran = ended(command.args([&held, &held]), b"");
            refused_first(provider, optional, &ran);
        }
    }
}
/// 06 Entry outcome: "A required grant that is refused fails startup before the
/// entry runs", and "An optional grant that is refused is bound to
/// `Option.none()`". One test for each part of the provider table, so that
/// they run at once.
fn rows(part: usize) {
    for row in PROVIDERS.iter().skip(part).step_by(3) {
        each_outcome_of(row);
    }
}

#[test]
fn a_refused_required_grant_enters_nothing_directory_stderr_wall() {
    rows(0);
}

#[test]
fn a_refused_required_grant_enters_nothing_stdin_variables_monotonic() {
    rows(1);
}

#[test]
fn a_refused_required_grant_enters_nothing_stdout_arguments_random() {
    rows(2);
}

/// 06 Clocks and randomness, on the system's own sources and by their
/// properties alone: a monotonic clock never decreases, and a draw has the
/// length asked for and is not the draw before it.
#[test]
fn the_real_clocks_and_random_keep_their_properties() {
    let tree = Tree::new("startup-clocks");
    let leaves = [
        recipe("mono", Provider::TimeMonotonic),
        recipe("random", Provider::Random),
        recipe("wall", Provider::TimeWall),
    ];
    let Some(executable) = built(
        &tree,
        ArchiveProfile::System,
        "@std.time.MonotonicClock @std.random.RandomBytes @std.time.WallClock",
        &leaves.concat(),
        "use @std.process.ExitCode enduse
        use @std.random.RandomBytes enduse
        use @std.time.MonotonicClock enduse
        use @std.time.WallClock enduse
        fn before takes {left: U64 right: U64} returns less: Bool do
          return match Ordered.compare(left right)
            case Ordering.less() Bool.true()
            case _ Bool.false() endmatch endfn
        proc ticks takes {mono: MonotonicClock left: I32 last: U64}
          returns code: ExitCode performs {MonotonicClock}
          do
            let Result.ok(value = now) be await MonotonicClock.read(mono)
              else return ExitCode(2u8) endlet
            if before(now last) then return ExitCode(3u8) endif
            if Equatable.equal(left 0i32) then return ExitCode(0u8) endif
            return await ticks(mono I32.sub(left 1i32) now)
          endproc
        proc main
          takes {mono: MonotonicClock random: RandomBytes wall: WallClock}
          returns code: ExitCode performs {MonotonicClock RandomBytes WallClock}
          do
            let Result.ok(value = _) be await WallClock.read(wall)
              else return ExitCode(4u8) endlet
            let Result.ok(value = none) be await RandomBytes.generate(random 0u64)
              else return ExitCode(5u8) endlet
            if Bool.not(Equatable.equal(Bytes.length(none) 0u64))
            then return ExitCode(6u8) endif
            let Result.ok(value = one) be await RandomBytes.generate(random 32u64)
              else return ExitCode(7u8) endlet
            let Result.ok(value = two) be await RandomBytes.generate(random 32u64)
              else return ExitCode(8u8) endlet
            if Bool.not(Equatable.equal(Bytes.length(one) 32u64))
            then return ExitCode(9u8) endif
            if Bool.not(Equatable.equal(Bytes.length(two) 32u64))
            then return ExitCode(10u8) endif
            if Equatable.equal(one two) then return ExitCode(11u8) endif
            return await ticks(mono 1000i32 0u64)
          endproc",
    ) else {
        return;
    };
    ends(&run(&executable, &[] as &[&str], b""), 0, None);
}

/// A run of the harness under the control `driver`.
struct Controlled {
    status: Option<i32>,
    document: DecodedTargetRun,
    /// The diagnostic, when the ending has one.
    diagnostic: Option<String>,
    /// The line of the counters.
    counters: String,
    /// What reached the driver, in order.
    driver: Vec<String>,
}

impl Controlled {
    /// The calls that reached the driver.
    fn calls(&self) -> Vec<&str> {
        let calls = self.driver.iter().map(String::as_str);
        calls.filter(|line| line.starts_with("call ")).collect()
    }

    /// The leaves of the document, each with its status and its failure.
    fn startup(&self) -> Vec<(&str, &str, Option<&str>)> {
        let leaves = self.document.startup.iter();
        leaves
            .map(|leaf| {
                let failure = leaf.failure.as_deref();
                (leaf.binding.as_str(), leaf.status.as_str(), failure)
            })
            .collect()
    }

    /// The completed calls of the audit trace in `phase`.
    fn events(&self, phase: Phase) -> usize {
        let events = self.document.audit_trace.events.iter();
        events
            .filter(|event| matches!(event, Event::Host(host) if host.phase == phase))
            .count()
    }
}

/// `executable` under `driver` in `world`, at both quotas, whose documents and
/// whose calls of the driver are the same.
fn controlled(executable: &Path, driver: &str, world: &str) -> Controlled {
    let [one, unbounded] = QUOTAS.map(|quota| {
        let control = format!("driver={driver}");
        let mut ran = run(executable, &[quota, &control], world.as_bytes());
        let line = ran.stderr.pop().expect("the line of the driver");
        let line = line
            .strip_prefix("driver = [")
            .and_then(|line| line.strip_suffix(']'))
            .unwrap_or_else(|| panic!("{line}: {ran:?}"));
        let counters = ran.stderr.pop().expect("the line of the counters");
        assert!(counters.starts_with("counters: "), "{counters}");
        assert!(ran.stderr.len() <= 1, "{ran:?}");
        let controlled = Controlled {
            status: ran.status,
            document: decoded(&ran.stdout),
            diagnostic: ran.stderr.pop(),
            counters,
            driver: line.split(", ").map(str::to_owned).collect(),
        };
        (ran.stdout, controlled)
    });
    assert_eq!(one.0, unbounded.0, "{driver}");
    assert_eq!(one.1.status, unbounded.1.status, "{driver}");
    assert_eq!(one.1.diagnostic, unbounded.1.diagnostic, "{driver}");
    assert_eq!(one.1.driver, unbounded.1.driver, "{driver}");
    one.1
}

/// A program that writes `first`, `second` and `third`, each with an await of
/// its own. It returns 5 when the outcome of the second is unknown.
const WRITES: &str = "use @std.io.IoError enduse
use @std.io.StdoutText enduse
use @std.process.ExitCode enduse
proc main takes {out: StdoutText} returns code: ExitCode performs {StdoutText}
  do
    let Result.ok(value = _) be await StdoutText.write(out \"first\")
      else return ExitCode(2u8) endlet
    let outcome be await StdoutText.write(out \"second\") endlet
    let Result.ok(value = _) be outcome else
      let Result.err(error = IoError.outcomeUnknown()) be outcome else
        return ExitCode(3u8)
      endlet
      return ExitCode(5u8)
    endlet
    let Result.ok(value = _) be await StdoutText.write(out \"third\")
      else return ExitCode(4u8) endlet
    return ExitCode(0u8)
  endproc";

const EMPTY_WORLD: &str = "{format = @hostWorld.v2}";

fn writes(tree: &Tree) -> Option<PathBuf> {
    let harness = ArchiveProfile::Harness;
    let leaf = recipe("out", Provider::IoStdout);
    built(tree, harness, "@std.io.StdoutText", &leaf, WRITES)
}

/// 06 Host calls: "Suspending and resuming around a submitted host instruction
/// MUST NOT submit it again", and an outcome that is unknown is a completed
/// call. The action ran, so a second submission would write twice, and would
/// be a call of the driver of its own.
#[test]
fn an_unknown_outcome_is_submitted_once_at_both_quotas() {
    let tree = Tree::new("broker-unknown");
    let Some(executable) = writes(&tree) else {
        return;
    };
    let call = "call io.stdoutText 1";
    let observed = controlled(&executable, "observed", EMPTY_WORLD);
    assert_eq!(observed.status, Some(0));
    assert_eq!(observed.document.stdout, b"firstsecondthird");
    assert_eq!(
        observed.driver,
        ["acquire @host.io.stdout 1", call, call, call, "release 1"]
    );
    assert!(
        !observed.counters.contains("yields 0,"),
        "{}",
        observed.counters
    );

    let unknown =
        controlled(&executable, "outcomeUnknown:io.stdoutText:2", EMPTY_WORLD);
    assert_eq!(unknown.status, Some(5));
    assert_eq!(unknown.diagnostic, None);
    assert_eq!(unknown.document.stdout, b"firstsecond");
    assert_eq!(unknown.calls(), [call, &format!("{call} outcomeUnknown")]);
    assert_eq!(unknown.events(Phase::Entry), 2);
}

/// 06 Host calls, "Driver faults", and Traps: "A trap keeps the source origin
/// of the failing operation". The call has no event, and the one before it
/// keeps its own.
#[test]
fn a_reply_of_the_wrong_kind_is_the_defect_trap_at_its_await() {
    let tree = Tree::new("broker-wrong");
    let Some(executable) = writes(&tree) else {
        return;
    };
    let wrong = controlled(&executable, "wrongReply:io.stdoutText:2", EMPTY_WORLD);
    assert_eq!(wrong.status, Some(RuntimeEnding::DefectTrap.status()));
    let trap = wrong.document.trap.as_ref().expect("a trap");
    assert_eq!(trap.trap_code, Trap::InvalidHostValue.atom());
    let origin = trap.origin.as_ref().expect("an origin");
    assert_eq!(origin.source_id, "src/app/main.vib");
    let [start, end] =
        [origin.start, origin.end].map(|offset| usize::try_from(offset).unwrap());
    assert!(
        WRITES[start..end].contains("StdoutText.write(out \"second\")"),
        "{}",
        &WRITES[start..end]
    );
    assert!(!WRITES[start..end].contains("first"));
    let line = wrong.diagnostic.as_ref().expect("a diagnostic");
    assert!(line.starts_with("@runtime.invalidHostValue "), "{line}");
    assert_eq!(wrong.document.application_code, None);
    assert_eq!(wrong.events(Phase::Entry), 1);
    let call = "call io.stdoutText 1";
    assert_eq!(wrong.calls(), [call, &format!("{call} wrongReply")]);
    assert_eq!(wrong.startup(), [("@out", "@released", None)]);
    assert_eq!(wrong.driver.last().unwrap(), "release 1");
}

/// A program with the leaves `@args`, `@first`, `@io` and `@last`, acquired in
/// that order, whose entry writes `entered`. `limits` are those of `@args`.
fn reads_paths(
    tree: &Tree,
    profile: ArchiveProfile,
    limits: &str,
    last: &str,
) -> Option<PathBuf> {
    let io = "@io = {provider = @host.io.stdout resource = {kind = @processStream} \
              after = [@first]}\n";
    let last_leaf =
        directory("last", 1).replace("after = [@args]", "after = [@args @io]");
    let leaves = [
        arguments(limits),
        directory("first", 0),
        io.to_owned(),
        last_leaf,
    ];
    built(
        tree,
        profile,
        "@std.env.EnvReadArgs @std.io.StdoutText",
        &leaves.concat(),
        &format!(
            "use @std.env.EnvReadArgs enduse
            use @std.fs.DirReadText enduse
            use @std.io.StdoutText enduse
            use @std.process.ExitCode enduse
            proc main
              takes {{args: EnvReadArgs first: DirReadText io: StdoutText last: {last}}}
              returns code: ExitCode performs {{StdoutText}}
              do
                let Result.ok(value = _) be await StdoutText.write(io \"entered\")
                  else return ExitCode(7u8) endlet
                return ExitCode(0u8)
              endproc"
        ),
    )
}

const PATHS_WORLD: &str = "{format = @hostWorld.v2 directories = [\"/held\"]
    args = [\"/held\" \"/absent\"]}";

/// 06 Entry outcome: "On every ending of the process (…, or a failed startup)
/// every acquired grant is released, in reverse acquisition order", and a
/// failure "never become[s] an absence". `@args` admits one read, so the read
/// of the second path is refused by its limit, which is no refusal of a
/// directory: startup fails although the leaf is optional.
#[test]
fn an_acquisition_that_fails_releases_the_others_in_reverse() {
    let args = "acquire @host.env.args 1";
    let first = "acquire @host.fs.directory 2";
    let read = "call env.readArgs 1";
    let io = "acquire @host.io.stdout 3";
    let released = ["release 3", "release 2", "release 1"];
    for (name, limits, last, code, status, reached) in [
        (
            "failed",
            "limits = {invocations = 1u64}",
            "Option(DirReadText)",
            DiagnosticCode::GrantAcquisitionFailed,
            "@failed",
            &[][..],
        ),
        (
            "refused",
            "",
            "DirReadText",
            DiagnosticCode::GrantRequiredUnavailable,
            "@refused",
            &[read, "acquire @host.fs.directory refused"][..],
        ),
    ] {
        let tree = Tree::new(&format!("startup-{name}"));
        let harness = ArchiveProfile::Harness;
        let Some(executable) = reads_paths(&tree, harness, limits, last) else {
            return;
        };
        let ran = controlled(&executable, "observed", PATHS_WORLD);
        assert_eq!(ran.status, Some(RuntimeEnding::FailedStartup.status()));
        let atom = code.as_atom();
        assert_eq!(
            ran.startup(),
            [
                ("@args", "@released", None),
                ("@first", "@released", None),
                ("@io", "@released", None),
                ("@last", status, Some(atom)),
            ]
        );
        assert_eq!(
            ran.driver,
            [&[args, read, first, io], reached, &released].concat()
        );
        assert_eq!(ran.document.stdout, b"");
        assert_eq!(ran.events(Phase::Entry), 0);
        assert!(ran.counters.contains("the entry did not run"));

        let system = reads_paths(&tree, ArchiveProfile::System, limits, last).unwrap();
        let held = tree.path("held");
        std::fs::create_dir(&held).unwrap();
        let ran = run(&system, &[held, tree.path("absent")], b"");
        stopped(&ran, "last", code);
    }
}

/// 06 Entry outcome: a driver that breaks the protocol at a startup read "is a
/// defect trap: the run ends as a trap, with the trap record and no origin",
/// and the leaf "has no `@startup` event and no binding record". An unknown
/// outcome there is a failure of the leaf, and the read is not tried again.
#[test]
fn a_fault_at_a_startup_read_enters_nothing() {
    let tree = Tree::new("startup-fault");
    let harness = ArchiveProfile::Harness;
    let Some(executable) = reads_paths(&tree, harness, "", "DirReadText") else {
        return;
    };
    let read = "call env.readArgs 1";
    let wrong = controlled(&executable, "wrongReply:env.readArgs:1", PATHS_WORLD);
    assert_eq!(wrong.status, Some(RuntimeEnding::DefectTrap.status()));
    let trap = wrong.document.trap.as_ref().expect("a trap");
    assert_eq!(trap.trap_code, Trap::InvalidHostValue.atom());
    assert_eq!(trap.origin, None);
    assert_eq!(wrong.startup(), [("@args", "@released", None)]);
    assert_eq!(wrong.events(Phase::Startup), 0);
    assert_eq!(wrong.calls(), [format!("{read} wrongReply")]);

    let unknown = controlled(&executable, "outcomeUnknown:env.readArgs:1", PATHS_WORLD);
    assert_eq!(unknown.status, Some(RuntimeEnding::FailedStartup.status()));
    let failed = DiagnosticCode::GrantAcquisitionFailed.as_atom();
    assert_eq!(
        unknown.startup(),
        [
            ("@args", "@released", None),
            ("@first", "@failed", Some(failed)),
        ]
    );
    assert_eq!(unknown.events(Phase::Startup), 1);
    assert_eq!(unknown.calls(), [format!("{read} outcomeUnknown")]);

    for ran in [wrong, unknown] {
        assert_eq!(ran.document.stdout, b"");
        assert!(ran.counters.contains("the entry did not run"));
        assert_eq!(ran.driver.last().unwrap(), "release 1");
    }
}

/// A retained file-backed random source must leave absent streams absent.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn a_random_source_never_supplies_a_missing_stream() {
    let tracer = Path::new("/usr/bin/strace");
    let fallback = std::env::var_os("VIBRA_TEST_FALLBACK_ARCHIVE");
    for (provider, close) in [
        (Provider::IoStdin, "<&-"),
        (Provider::IoStdout, ">&-"),
        (Provider::IoStderr, "2>&-"),
    ] {
        for optional in [false, true] {
            let tree = Tree::new("startup-random");
            let interface = provider.row().grant_types[0].name();
            let (first, check) = if optional {
                (
                    format!("Option({interface})"),
                    "let Option.some(value: _) be first else return ExitCode(5u8) endlet",
                )
            } else {
                (interface.to_owned(), "")
            };
            let leaves = [
                recipe("entropy", Provider::Random),
                recipe("first", provider),
            ];
            let source = format!(
                    "use @std.io.{interface} enduse
                    use @std.process.ExitCode enduse
                    use @std.random.RandomBytes enduse
                    proc main takes {{entropy: RandomBytes first: {first}}}
                      returns code: ExitCode performs {{RandomBytes}}
                      do
                        let Result.ok(value = bytes) be await RandomBytes.generate(entropy 1u64)
                          else return ExitCode(7u8) endlet
                        if Bool.not(Equatable.equal(Bytes.length(bytes) 1u64))
                          then return ExitCode(8u8) endif
                        {check}
                        return ExitCode(0u8)
                    endproc"
                );
            let program = target(
                &project("@std.random.RandomBytes", &format!("[{}]", leaves.concat())),
                &source,
            );
            let (_, options) = native(&tree.path(""), ArchiveProfile::System).unwrap();
            let executable = build_target(&program, &options).unwrap().executable;
            // The ordinary suite always exercises the actual system archive.
            // The Linux audit also runs the pinned crate's file-only control.
            let controlled_tree = Tree::new("file-random");
            let controlled = fallback.as_ref().map(|archive| {
                let (_, mut configured) =
                    native(&controlled_tree.path(""), ArchiveProfile::System).unwrap();
                configured.archive = PathBuf::from(archive);
                assert_ne!(configured.archive, options.archive);
                build_target(&program, &configured).unwrap().executable
            });
            for closed in [false, true] {
                let mut normal = if closed {
                    without(provider, &executable)
                } else {
                    alone(&executable)
                };
                let expected = |ran: &Ran| {
                    if closed {
                        refused_first(provider, optional, ran);
                    } else {
                        ends(ran, 0, None);
                        assert!(ran.stdout.is_empty());
                    }
                };
                expected(&ended(&mut normal, b""));
                let Some(controlled) = &controlled else {
                    continue;
                };
                for error in ["normal", "ENOSYS", "EPERM"] {
                    let trace = tree.path("calls.log");
                    let mut command = alone(tracer);
                    let redirection = if closed { close } else { "" };
                    command
                        .args(["-qq", "-o"])
                        .arg(&trace)
                        .args(["-e", "trace=execve,getrandom,open,openat,close"]);
                    if error != "normal" {
                        command
                            .args(["-e", &format!("inject=getrandom:error={error}")]);
                    }
                    command
                        .args([
                            "/bin/sh",
                            "-c",
                            &format!("exec \"$1\" {redirection}"),
                            "sh",
                        ])
                        .arg(controlled);
                    let ran = ended(&mut command, b"");
                    // Exclude the shell's own startup from every trace.
                    let log = std::fs::read_to_string(&trace).unwrap();
                    let (_, program) = log.rsplit_once("execve(").unwrap();
                    assert!(program.lines().next().unwrap().ends_with("= 0"));
                    // libc may answer the zero-length probe without a
                    // syscall. Prove file use from the ordered opens below.
                    if error != "normal" {
                        assert!(
                            program.lines().any(|line| line.starts_with("getrandom(")
                                && line.contains(error)
                                && line.contains("INJECTED")),
                            "{log}"
                        );
                    }
                    let mut calls = program.lines();
                    let opened = |line: &str, file: &str| {
                        if !(line.starts_with("open(") || line.starts_with("openat("))
                            || !line.contains(file)
                        {
                            return None;
                        }
                        line.rsplit_once(" = ")?.1.parse::<u32>().ok()
                    };
                    // Admission runs before the provider. An earlier open
                    // (for example to seed a hash table) must not occupy a
                    // missing stream either.
                    for source in program
                        .lines()
                        .filter_map(|line| opened(line, "\"/dev/urandom\""))
                    {
                        assert!(
                            source > 2,
                            "random source occupied fd {source}\n{log}"
                        );
                    }
                    // The readiness check closes /dev/random. The source
                    // keeps /dev/urandom open for the rest of this process.
                    let ready = calls
                        .find_map(|line| opened(line, "\"/dev/random\""))
                        .unwrap_or_else(|| panic!("no readiness check: {log}"));
                    let closed_ready = format!("close({ready})");
                    assert!(
                        calls.any(|line| line.starts_with(&closed_ready)
                            && line.ends_with("= 0")),
                        "{log}"
                    );
                    let fd = calls
                        .find_map(|line| opened(line, "\"/dev/urandom\""))
                        .unwrap_or_else(|| panic!("no fallback open: {log}"));
                    let closed_source = format!("close({fd})");
                    assert!(
                        !calls.any(|line| line.starts_with(&closed_source)),
                        "{log}"
                    );
                    println!(
                        "fallback {error} {provider:?} closed={closed} optional={optional} fd={fd} status={:?}",
                        ran.status
                    );
                    assert!(fd > 2, "fallback took a standard stream: {fd}\n{log}");
                    expected(&ran);
                }
            }
        }
    }
}
