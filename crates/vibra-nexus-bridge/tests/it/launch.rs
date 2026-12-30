//! The launch of a program through each profile, in process: what every
//! ending acquires and releases, what admission keeps from happening, and what
//! the harness writes.
//!
//! The programs are step functions written by hand. The driver is the world
//! driver behind a script, which records every call of the launch sequence and
//! breaks one of them.

use std::alloc::{GlobalAlloc, Layout, System as SystemAllocator};
use std::cell::{Cell as Shared, RefCell};
use std::rc::Rc;

use vibra_diagnostics::DiagnosticCode;
use vibra_host::driver::{
    Acquire, Action, Completion, Driver, DriverIdentity, Gate, Resolved, ResourceId,
};
use vibra_host::exit::RuntimeEnding;
use vibra_host::launch::Ending;
use vibra_host::launch_data::{self, RecordedLeaf};
use vibra_host::recipe::{self, BindingPlan, LeafName, Limits, Provider, Resource};
use vibra_host::startup::AdmissionRefusal;
use vibra_host::world::{WorldDriver, decode_world};
use vibra_ir::Trap;
use vibra_ir::authority::Entered;
use vibra_ir::external::host::HostInterface;
use vibra_nexus_bridge::{
    CLASS_I32, Exit, KIND_WRAPPER, STATUS_DONE, VibraProgram, exit_status,
    launch_system, run_system, trap_number,
};

use crate::admission;
use crate::fixture::{
    self, Fixture, Hold, counted, function, origin, record, required, steps,
};
use crate::sys::{self, Ctx, ok, status};

// -- an allocator that can refuse ----------------------------------------------

thread_local! {
    /// Whether the next allocation of this thread is refused.
    static REFUSE_NEXT: Shared<bool> = const { Shared::new(false) };
}

/// The system's allocator, which refuses one allocation when it is asked to:
/// the only way a broker of a handful of grants has no room to record one.
struct Refusable;

#[global_allocator]
static ALLOCATOR: Refusable = Refusable;

// SAFETY: every call is forwarded to the system's allocator unchanged, or
// answers null, which the contract of `alloc` allows for a refused request.
// The thread-local is a `Cell<bool>` with a constant initializer and no
// destructor, so reading it allocates nothing.
unsafe impl GlobalAlloc for Refusable {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if REFUSE_NEXT.with(|refuse| refuse.replace(false)) {
            return std::ptr::null_mut();
        }
        // SAFETY: forwarded; the caller's contract is that of `alloc`.
        unsafe { SystemAllocator.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: forwarded; every block came from the system's allocator.
        unsafe { SystemAllocator.dealloc(ptr, layout) }
    }
}

// -- the driver ----------------------------------------------------------------

/// What the driver does otherwise than the world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Script {
    /// Nothing.
    #[default]
    Faithful,
    /// It has no driver for a provider.
    Lacks(Provider),
    /// It refuses the resource of a provider.
    Refuses(Provider),
    /// It fails to acquire the resource of a provider, for a reason of two
    /// lines.
    Fails(Provider),
    /// It forgets who it is once it acquired the resource of a provider, which
    /// breaks the protocol.
    Forgets(Provider),
    /// The broker has no room for the grant of the provider it acquired first.
    FillsTheTable,
    /// It fails every release.
    FailsRelease,
    /// Stop at stderr, then report both releases as failed.
    StopAndFailRelease { refused: bool },
}

/// What a launch did with its driver.
#[derive(Debug, Default)]
pub struct Log {
    /// How many drivers the launcher built.
    pub built: u32,
    /// How many calls of any kind it made.
    pub calls: u32,
    /// The resources acquired, in order.
    pub acquired: Vec<ResourceId>,
    pub attempts: Vec<Provider>,
    pub actions: Vec<&'static str>,
    /// The resources released, in order.
    pub released: Vec<ResourceId>,
}

/// The world driver, recorded and behind a [`Script`].
pub struct Recorded {
    world: WorldDriver,
    script: Script,
    last: Shared<Option<Provider>>,
    log: Rc<RefCell<Log>>,
}

/// The world of every launch here: one argument, which names a directory with
/// one file.
const WORLD: &str = r#"{format = @hostWorld.v2 args = ["/notes"] directories = ["/notes"] files = ["/notes/a.txt" = "hello"]}"#;

impl Recorded {
    fn new(script: Script, log: &Rc<RefCell<Log>>) -> Self {
        log.borrow_mut().built += 1;
        Self {
            world: WorldDriver::new(&decode_world(None, WORLD.as_bytes()).unwrap()),
            script,
            last: Shared::new(None),
            log: Rc::clone(log),
        }
    }
}

impl Driver for Recorded {
    fn identity(&self, provider: Provider) -> Option<DriverIdentity> {
        self.log.borrow_mut().calls += 1;
        if self.script == Script::Lacks(provider) {
            return None;
        }
        let held = self.last.get() == Some(provider);
        if held && self.script == Script::Forgets(provider) {
            return None;
        }
        let identity = self.world.identity(provider);
        if held && self.script == Script::FillsTheTable {
            REFUSE_NEXT.with(|refuse| refuse.set(true));
        }
        identity
    }

    fn acquire(&mut self, provider: Provider, resource: &Resolved) -> Acquire {
        self.log.borrow_mut().calls += 1;
        self.log.borrow_mut().attempts.push(provider);
        if self.script == Script::Refuses(provider)
            || (provider == Provider::IoStderr
                && self.script == (Script::StopAndFailRelease { refused: true }))
        {
            return Acquire::Refused;
        }
        if self.script == Script::Fails(provider)
            || (provider == Provider::IoStderr
                && self.script == (Script::StopAndFailRelease { refused: false }))
        {
            return Acquire::Failed("the device\r\nis gone".to_owned());
        }
        let outcome = self.world.acquire(provider, resource);
        if let Acquire::Acquired(resource) = outcome {
            self.log.borrow_mut().acquired.push(resource);
            self.last.set(Some(provider));
        }
        outcome
    }

    fn release(&mut self, resource: ResourceId) -> Result<(), String> {
        let mut log = self.log.borrow_mut();
        log.calls += 1;
        log.released.push(resource);
        if matches!(
            self.script,
            Script::FailsRelease | Script::StopAndFailRelease { .. }
        ) {
            return Err("the handle\nis stuck".to_owned());
        }
        self.world.release(resource)
    }

    fn call(
        &mut self,
        resource: ResourceId,
        action: &Action<'_>,
        gate: &mut dyn Gate,
    ) -> Completion {
        self.log.borrow_mut().calls += 1;
        self.log.borrow_mut().actions.push(action.op.symbol());
        self.world.call(resource, action, gate)
    }
}

// -- the profiles --------------------------------------------------------------

/// A profile, with the quota of the harness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    System,
    #[cfg(feature = "harness")]
    Harness(u64),
}

/// Every profile this build has.
pub fn profiles() -> Vec<Profile> {
    vec![
        Profile::System,
        #[cfg(feature = "harness")]
        Profile::Harness(vibra_nexus::UNBOUNDED),
        #[cfg(feature = "harness")]
        Profile::Harness(1),
    ]
}

/// What a launch left outside itself.
#[derive(Debug)]
pub struct Seen {
    pub exit: Exit,
    pub stdout: String,
    /// The lines of standard error, without the harness's counters.
    pub lines: Vec<String>,
    /// The harness's counters, when it wrote them.
    pub counters: Option<String>,
    pub log: Log,
    /// The step functions called.
    pub steps: u64,
}

/// Launches `fixture` through `profile` on a driver behind `script`.
pub fn launched(profile: Profile, fixture: &Fixture, script: Script) -> Seen {
    // SAFETY: the fixture owns every table the descriptor addresses, and its
    // step functions call the routines as `sys` documents.
    unsafe { launched_descriptor(profile, &fixture.descriptor(), script) }
}

/// As [`launched`], for a descriptor edited after it was built.
///
/// # Safety
///
/// As [`vibra_nexus_bridge::launch`].
pub unsafe fn launched_descriptor(
    profile: Profile,
    descriptor: *const VibraProgram,
    script: Script,
) -> Seen {
    let log = Rc::new(RefCell::new(Log::default()));
    let driver = |_: &BindingPlan| Recorded::new(script, &log);
    let before = steps();
    let mut stderr = Vec::new();
    #[allow(unused_mut, reason = "only the harness writes a document")]
    let mut stdout = Vec::<u8>::new();
    let exit = match profile {
        // SAFETY: forwarded; the caller's contract is that of `launch`.
        Profile::System => unsafe { run_system(descriptor, driver, &mut stderr) },
        // SAFETY: as above.
        #[cfg(feature = "harness")]
        Profile::Harness(quota) => unsafe {
            vibra_nexus_bridge::harness::run_harness(
                descriptor,
                (quota, vibra_nexus_bridge::SYSTEM_MEMORY_LIMIT),
                driver,
                |driver: &Recorded| driver.world.output(),
                &mut stdout,
                &mut stderr,
            )
        },
    };
    let stderr = String::from_utf8(stderr).unwrap();
    assert!(stderr.is_empty() || stderr.ends_with('\n'), "{stderr:?}");
    let (counters, lines) = stderr
        .lines()
        .map(str::to_owned)
        .partition::<Vec<_>, _>(|line| line.starts_with("counters: "));
    assert!(counters.len() <= 1, "{counters:?}");
    Seen {
        exit,
        stdout: String::from_utf8(stdout).unwrap(),
        lines,
        counters: counters.into_iter().next(),
        log: log.take(),
        steps: steps() - before,
    }
}

// -- the programs --------------------------------------------------------------

/// A required leaf of a launch record.
fn bound(
    name: &str,
    interface: HostInterface,
    provider: Provider,
    resource: &Resource,
) -> RecordedLeaf {
    let recipe =
        recipe::recipe_bytes(provider, resource, None, &Limits::default(), &[]);
    RecordedLeaf {
        name: LeafName::new(name),
        interface,
        optional: false,
        recipe_identity: recipe::identity_of_bytes(recipe.as_bytes()),
        recipe,
    }
}

/// What the entry of a [`bound_entry`] does once it released its two grants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    /// Returns the `ExitCode` of a code.
    Returns(u8),
    /// Stops with the trap of an invalid checked program at origin 1.
    Traps,
    /// Calls a function that calls itself for ever.
    Exhausts,
    /// Answers that the program is done, and returned nothing.
    Claims,
}

thread_local! {
    static THEN: Shared<Then> = const { Shared::new(Then::Returns(0)) };
}

extern "C" fn bound_main(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    status((|| {
        ok(sys::drop_slot(ctx, 1))?;
        ok(sys::drop_slot(ctx, 0))?;
        match THEN.with(Shared::get) {
            Then::Returns(code) => {
                ok(sys::scalar(ctx, 2, CLASS_I32, u64::from(code)))?;
                ok(sys::build(ctx, 3, KIND_WRAPPER, 0, &[2]))?;
                Ok(sys::ret(ctx, 3))
            }
            Then::Traps => {
                Ok(sys::trap(ctx, trap_number(Trap::InvalidCheckedProgram), 1))
            }
            Then::Exhausts => Ok(sys::call(ctx, 1, &[], 2, 0)),
            Then::Claims => Ok(STATUS_DONE),
        }
    })())
}

extern "C" fn descends(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    sys::call(ctx, 1, &[], 0, 0)
}

/// An entry of two required leaves, `@args` on the arguments and `@out` on the
/// standard output. Its origin table has one record.
pub fn bound_entry(then: Then) -> Fixture {
    THEN.with(|cell| cell.set(then));
    let mut fixture = Fixture::new(vec![
        function(bound_main, 4, 2, false),
        // A frame of the most slots, so that the limit is a few hundred calls
        // away.
        function(descends, vibra_nexus_bridge::MAX_FRAME_SLOTS, 0, false),
    ])
    .params(&[required("@args"), required("@out")])
    .origins(&[origin("app/main.vib", 10, 11)]);
    let record = record(vec![
        bound(
            "@args",
            HostInterface::EnvReadArgs,
            Provider::EnvArgs,
            &Resource::ProcessArguments,
        ),
        bound(
            "@out",
            HostInterface::StdoutText,
            Provider::IoStdout,
            &Resource::ProcessStream,
        ),
    ]);
    fixture.launch_record = launch_data::encode(&record).into_bytes();
    fixture
}

/// The line an ending writes: its code, a part of its message, and its
/// location.
pub struct Line {
    pub code: DiagnosticCode,
    pub message: &'static str,
    pub location: Option<&'static str>,
}

/// One position of the status table.
pub struct Position {
    pub name: &'static str,
    /// Built just before its launch: a fixture sets the inputs its step
    /// functions read from the thread.
    pub program: fn() -> Fixture,
    pub script: Script,
    /// The returned code, or the ending of the runtime's own.
    pub ending: Result<u8, RuntimeEnding>,
    /// How many grants the launch acquires.
    pub acquired: usize,
    pub line: Option<Line>,
    /// Whether the entry ran.
    pub entered: bool,
}

/// The positions of the table, with the endings
/// `docs/spec/06-runtime.md`, "Entry outcome", gives them.
pub fn positions() -> Vec<Position> {
    let line = |code, message, location| {
        Some(Line {
            code,
            message,
            location,
        })
    };
    let returned = |name, program, ending| Position {
        name,
        program,
        script: Script::Faithful,
        ending,
        acquired: 2,
        line: None,
        entered: true,
    };
    let bound = || bound_entry(Then::Returns(0));
    let stopped = |name, script, ending, acquired, line| Position {
        name,
        program: bound,
        script,
        ending,
        acquired,
        line,
        entered: false,
    };
    vec![
        returned("a returned 0", || bound_entry(Then::Returns(0)), Ok(0)),
        returned("a returned 7", || bound_entry(Then::Returns(7)), Ok(7)),
        returned(
            "a returned 255",
            || bound_entry(Then::Returns(255)),
            Ok(255),
        ),
        Position {
            line: line(
                DiagnosticCode::RuntimeInvalidCheckedProgram,
                "the program stopped",
                Some("app/main.vib:10..11"),
            ),
            ..returned(
                "a defect trap",
                || bound_entry(Then::Traps),
                Err(RuntimeEnding::DefectTrap),
            )
        },
        Position {
            line: line(
                DiagnosticCode::RuntimeInvalidCheckedProgram,
                "no `ExitCode`",
                None,
            ),
            ..returned(
                "a step that claims a return",
                || bound_entry(Then::Claims),
                Err(RuntimeEnding::DefectTrap),
            )
        },
        Position {
            line: line(DiagnosticCode::RuntimeMemoryExhausted, "the entry", None),
            ..returned(
                "exhaustion of the program",
                || bound_entry(Then::Exhausts),
                Err(RuntimeEnding::MemoryExhausted),
            )
        },
        stopped(
            "a driver fault at acquisition",
            Script::Forgets(Provider::IoStdout),
            Err(RuntimeEnding::DefectTrap),
            2,
            line(DiagnosticCode::RuntimeInvalidHostValue, "startup", None),
        ),
        stopped(
            "a full grant table",
            Script::FillsTheTable,
            Err(RuntimeEnding::MemoryExhausted),
            1,
            line(DiagnosticCode::RuntimeMemoryExhausted, "startup", None),
        ),
        stopped(
            "a refused required leaf",
            Script::Refuses(Provider::IoStdout),
            Err(RuntimeEnding::FailedStartup),
            1,
            line(DiagnosticCode::GrantRequiredUnavailable, "`@out`", None),
        ),
        stopped(
            "a failed acquisition",
            Script::Fails(Provider::IoStdout),
            Err(RuntimeEnding::FailedStartup),
            1,
            line(
                DiagnosticCode::GrantAcquisitionFailed,
                "the device is gone",
                None,
            ),
        ),
        Position {
            name: "a refused descriptor",
            program: || {
                let mut fixture = bound_entry(Then::Returns(0));
                fixture.registry_minor = 99;
                fixture
            },
            script: Script::Faithful,
            ending: Err(RuntimeEnding::RefusedAdmission),
            acquired: 0,
            line: line(
                DiagnosticCode::ToolIncompatibleArtifact,
                "registry: the registry minor: found 99, wanted at most 0",
                None,
            ),
            entered: false,
        },
        stopped(
            "a provider with no driver",
            Script::Lacks(Provider::IoStdout),
            Err(RuntimeEnding::RefusedAdmission),
            0,
            line(
                DiagnosticCode::ToolUnavailable,
                "@host.io.stdout",
                Some("project.vibon:80..84"),
            ),
        ),
    ]
}

// -- release -------------------------------------------------------------------

/// 06 Entry outcome: "On every ending of the process (a return, a defect trap,
/// memory exhaustion, or a failed startup) every acquired grant is released,
/// in reverse acquisition order."
#[test]
fn atk_native_release_every_ending() {
    for profile in profiles() {
        for position in positions() {
            let seen = launched(profile, &(position.program)(), position.script);
            let name = format!("{profile:?}, {}", position.name);
            assert_eq!(seen.log.acquired.len(), position.acquired, "{name}");
            let mut reversed = seen.log.acquired.clone();
            reversed.reverse();
            assert_eq!(seen.log.released, reversed, "{name}");
        }
    }
}

/// 06 Entry outcome: "A release that the operating system reports as failed
/// does not fail the run". Its line comes after that of the ending and, by
/// M4's Q6, has no code.
#[test]
fn a_failed_release_is_a_line_after_the_endings_and_changes_no_status() {
    for profile in profiles() {
        for (then, status, ending) in [
            (Then::Returns(7), 7, None),
            (Then::Traps, RuntimeEnding::DefectTrap.status(), Some(())),
        ] {
            let fixture = bound_entry(then);
            let seen = launched(profile, &fixture, Script::FailsRelease);
            assert_eq!(exit_status(&seen.exit), status, "{then:?}");
            assert_eq!(seen.log.released.len(), 2, "{then:?}");
            let mut lines = seen.lines.iter();
            if ending.is_some() {
                let trap = Trap::InvalidCheckedProgram.atom();
                assert!(lines.next().unwrap().starts_with(trap), "{:?}", seen.lines);
            }
            let failures = lines.collect::<Vec<_>>();
            assert_eq!(failures.len(), 2, "{failures:?}");
            for (line, leaf) in failures.iter().zip(["@out", "@args"]) {
                assert!(line.contains(leaf), "{line}");
                assert!(line.ends_with("the handle is stuck"), "{line}");
                assert!(
                    !line.starts_with('@'),
                    "a failed release has no code: {line}"
                );
            }
        }
    }
}

/// A later ready leaf must never be attempted after the stop. The two
/// resources already held must both be released, even if the first fails.
#[test]
fn failed_releases_preserve_the_startup_failure() {
    let mut fixture = Fixture::new(vec![function(bound_main, 4, 4, false)]).params(&[
        required("@args"),
        required("@out"),
        required("@stop"),
        required("@z"),
    ]);
    fixture.launch_record = launch_data::encode(&record(vec![
        bound(
            "@args",
            HostInterface::EnvReadArgs,
            Provider::EnvArgs,
            &Resource::ProcessArguments,
        ),
        bound(
            "@out",
            HostInterface::StdoutText,
            Provider::IoStdout,
            &Resource::ProcessStream,
        ),
        bound(
            "@stop",
            HostInterface::StderrText,
            Provider::IoStderr,
            &Resource::ProcessStream,
        ),
        bound(
            "@z",
            HostInterface::StdinText,
            Provider::IoStdin,
            &Resource::ProcessStream,
        ),
    ]))
    .into_bytes();
    for profile in profiles() {
        for (refused, script, code) in [
            (
                true,
                Script::Refuses(Provider::IoStderr),
                DiagnosticCode::GrantRequiredUnavailable,
            ),
            (
                false,
                Script::Fails(Provider::IoStderr),
                DiagnosticCode::GrantAcquisitionFailed,
            ),
        ] {
            let clean = launched(profile, &fixture, script);
            let failed =
                launched(profile, &fixture, Script::StopAndFailRelease { refused });
            for seen in [&clean, &failed] {
                assert_eq!(seen.exit, Exit::Launched(Ending::StartupFailed));
                assert_eq!(
                    exit_status(&seen.exit),
                    RuntimeEnding::FailedStartup.status()
                );
                assert_eq!(seen.steps, 0);
                assert_eq!(
                    seen.log.attempts,
                    [Provider::EnvArgs, Provider::IoStdout, Provider::IoStderr]
                );
                assert_eq!(seen.log.acquired.len(), 2);
                assert!(seen.log.released.iter().eq(seen.log.acquired.iter().rev()));
            }
            assert_eq!(clean.stdout, failed.stdout);
            assert_eq!(clean.lines.len(), 1);
            assert!(clean.lines[0].starts_with(code.as_atom()));
            assert_eq!(failed.lines.len(), 3);
            assert_eq!(failed.lines[0], clean.lines[0]);
            for (line, leaf) in failed.lines[1..].iter().zip(["@out", "@args"]) {
                assert!(!line.starts_with('@') && line.contains(leaf));
                assert!(line.ends_with("the handle is stuck"));
            }
        }
    }
}

// -- admission -----------------------------------------------------------------

/// 06 Native execution: "Before startup or any program action, the runtime
/// MUST check the runtime ABI; the registry major, minor, and required
/// symbols; the function and block counts; the entry's shape; the identity of
/// the source-origin mapping; the target and CPU profile; and the driver and
/// binding policy requirements."
#[test]
fn atk_native_admission_before_startup() {
    for profile in profiles() {
        for (name, fact) in admission::FACTS {
            for (how, change) in admission::breaks(fact) {
                let mut fixture = admission::whole();
                change(&mut fixture);
                let seen = launched(profile, &fixture, Script::Faithful);
                let Exit::Refused(refusal) = &seen.exit else {
                    panic!("{name}, {how}: {:?}", seen.exit);
                };
                assert_eq!(refusal.fact(), fact, "{name}, {how}");
                assert_eq!(
                    exit_status(&seen.exit),
                    RuntimeEnding::RefusedAdmission.status(),
                    "{name}, {how}"
                );
                let code = DiagnosticCode::ToolIncompatibleArtifact.as_atom();
                assert_eq!(seen.lines.len(), 1, "{name}, {how}");
                assert!(
                    seen.lines[0].starts_with(&format!("{code} {name}: ")),
                    "{how}: {:?}",
                    seen.lines
                );
                assert_eq!((seen.log.built, seen.log.calls), (0, 0), "{name}, {how}");
                assert_eq!(seen.steps, 0, "{name}, {how}");
                assert_eq!((seen.stdout.as_str(), seen.counters), ("", None));
            }
        }
        // The whole descriptor is admitted: its driver is built and called,
        // and its entry runs.
        let seen = launched(profile, &admission::whole(), Script::Faithful);
        assert!(matches!(seen.exit, Exit::Launched(_)), "{:?}", seen.exit);
        assert_eq!(seen.log.built, 1);
        assert_eq!(seen.log.acquired.len(), 2);
        assert!(seen.steps > 0);
    }
}

/// 07 Diagnostics: the primary span of `@tool.unavailable` is "for a driver,
/// the target's `name` value". The launch sequence asks the driver, so the
/// refusal is an ending of it, and nothing was acquired.
#[test]
fn a_provider_the_driver_lacks_is_refused_at_the_targets_name() {
    for profile in profiles() {
        let script = Script::Lacks(Provider::IoStdout);
        let seen = launched(profile, &bound_entry(Then::Returns(0)), script);
        assert_eq!(
            seen.exit,
            Exit::Launched(Ending::Refused(AdmissionRefusal::Unavailable(vec![
                Provider::IoStdout
            ])))
        );
        assert_eq!(
            exit_status(&seen.exit),
            RuntimeEnding::RefusedAdmission.status()
        );
        assert_eq!(seen.lines.len(), 1, "{:?}", seen.lines);
        let code = DiagnosticCode::ToolUnavailable.as_atom();
        assert!(seen.lines[0].starts_with(&format!("{code} ")));
        assert!(seen.lines[0].contains("@host.io.stdout"));
        // The origin of the target in `fixture::record`.
        assert!(seen.lines[0].ends_with(" project.vibon:80..84"));
        assert!(seen.log.acquired.is_empty() && seen.log.released.is_empty());
        assert_eq!(seen.steps, 0);
        #[cfg(feature = "harness")]
        if profile != Profile::System {
            let document = harness::decoded(&seen.stdout);
            assert_eq!(document.result, "@command.unavailable");
            assert!(document.startup.is_empty());
            assert!(document.audit_trace.events.is_empty());
        }
    }
}

/// The launcher refuses a plan with no startup order where every executor
/// does: startup admission reports an `after` that names no leaf, and one that
/// closes a cycle, by its own code. Nothing was acquired and no step ran.
#[test]
fn a_plan_with_no_startup_order_is_refused_by_startup_admission() {
    let after = |name: &str, interface, provider, resource: &Resource, before: &str| {
        let after = [LeafName::new(before)];
        let recipe =
            recipe::recipe_bytes(provider, resource, None, &Limits::default(), &after);
        RecordedLeaf {
            name: LeafName::new(name),
            interface,
            optional: false,
            recipe_identity: recipe::identity_of_bytes(recipe.as_bytes()),
            recipe,
        }
    };
    for (before, code) in [
        ("@missing", DiagnosticCode::GrantInvalidBinding),
        ("@out", DiagnosticCode::GrantBindingCycle),
    ] {
        for profile in profiles() {
            let mut fixture = bound_entry(Then::Returns(0));
            let saved = record(vec![
                after(
                    "@args",
                    HostInterface::EnvReadArgs,
                    Provider::EnvArgs,
                    &Resource::ProcessArguments,
                    before,
                ),
                after(
                    "@out",
                    HostInterface::StdoutText,
                    Provider::IoStdout,
                    &Resource::ProcessStream,
                    "@args",
                ),
            ]);
            fixture.launch_record = launch_data::encode(&saved).into_bytes();
            let seen = launched(profile, &fixture, Script::Faithful);
            assert!(
                matches!(
                    seen.exit,
                    Exit::Launched(Ending::Refused(AdmissionRefusal::InvalidPlan(_)))
                ),
                "{before}: {:?}",
                seen.exit
            );
            assert_eq!(
                exit_status(&seen.exit),
                RuntimeEnding::RefusedAdmission.status(),
                "{before}"
            );
            assert_eq!(seen.lines.len(), 1, "{before}: {:?}", seen.lines);
            let start = format!("{} ", code.as_atom());
            assert!(seen.lines[0].starts_with(&start), "{:?}", seen.lines);
            assert!(seen.log.acquired.is_empty() && seen.log.released.is_empty());
            assert_eq!(seen.steps, 0, "{before}");
        }
    }
}

// -- the end of an entry -------------------------------------------------------

/// 06 Entry outcome: the launcher returns the `U8` of the `ExitCode`, and the
/// run holds nothing of it.
#[test]
fn a_returned_code_leaves_nothing_live() {
    for code in [0, 7, 255] {
        let ran = fixture::run_bridge(
            &fixture::entry_code(code),
            fixture::LIMIT,
            vibra_nexus::UNBOUNDED,
        );
        assert_eq!(ran.live, 0, "the code {code}");
        for profile in profiles() {
            let fixture = fixture::entry_code(code);
            let seen = launched(profile, &fixture, Script::Faithful);
            let returned = Ending::Entered(Entered::Returned(code));
            assert_eq!(seen.exit, Exit::Launched(returned));
            if let Some(counters) = seen.counters {
                assert!(counters.contains(", live 0;"), "{counters}");
            }
        }
    }
}

/// A step that answers that the program is done while the entry's frame is
/// still held returned no `ExitCode`: the defect of the toolchain, with no
/// origin.
#[test]
fn a_step_that_claims_a_return_is_the_defect_trap() {
    for profile in profiles() {
        let seen = launched(profile, &bound_entry(Then::Claims), Script::Faithful);
        let Exit::Launched(Ending::Entered(Entered::Trap { trap, origin, .. })) =
            &seen.exit
        else {
            panic!("{:?}", seen.exit);
        };
        assert_eq!((*trap, origin), (Trap::InvalidCheckedProgram, &None));
        assert_eq!(exit_status(&seen.exit), RuntimeEnding::DefectTrap.status());
        assert_eq!(seen.steps, 1);
    }
}

// -- the system profile on the system ------------------------------------------

/// The profile of the shipped archive: it asks for the process's arguments
/// only for a program with a leaf that grants them, and answers the status.
#[test]
fn the_system_profile_reads_the_arguments_for_a_leaf_that_grants_them() {
    let asked = Shared::new(0);
    let arguments = || {
        asked.set(asked.get() + 1);
        vec!["one".into()]
    };
    for (program, code, reads) in [
        (fixture::entry_code(9), 9, 0),
        // Its one leaf is bound to the process's arguments.
        (fixture::holds(Hold::Released), 4, 1),
    ] {
        asked.set(0);
        let descriptor = program.descriptor();
        let mut stderr = Vec::new();
        // SAFETY: as in `launched`.
        let status = unsafe { launch_system(&descriptor, arguments, &mut stderr) };
        assert_eq!(status, code);
        assert_eq!(asked.get(), reads, "the program that returns {code}");
        assert!(stderr.is_empty());
    }
}

// -- origins -------------------------------------------------------------------

/// Whether `text`, a line or a document, numbers an origin: an `origin:` or an
/// `at` followed by a bare number, or a last word that is one.
fn numbers_an_origin(text: &str) -> bool {
    let bare = |word: &str| {
        let word = word.trim_end_matches([')', '}', ']', ';']);
        !word.is_empty() && word.chars().all(|digit| digit.is_ascii_digit())
    };
    let after = |label: &str| {
        text.split(label)
            .skip(1)
            .any(|rest| rest.split_whitespace().next().is_some_and(bare))
    };
    after("origin:")
        || after(" at ")
        || text.split_whitespace().last().is_some_and(bare)
}

/// 06 Traps: "The observation holds the exact trap code and the source origin
/// record, or no origin when none is known, and every executor MUST agree on
/// them." Nothing the process writes numbers an origin.
#[test]
fn atk_native_origin_record() {
    assert!(numbers_an_origin("{origin = 1 live = 2}"));
    assert!(numbers_an_origin("@code stopped 1"));
    assert!(numbers_an_origin("@code stopped at 2 again"));
    assert!(!numbers_an_origin("@code stopped app/main.vib:3..9"));
    for trap in Trap::ALL {
        for profile in profiles() {
            for (build, location) in [
                (
                    fixture::entry_trap as fn(Trap) -> Fixture,
                    Some("app/main.vib:3..9"),
                ),
                (fixture::entry_trap_without_origin, None),
            ] {
                let seen = launched(profile, &build(trap), Script::Faithful);
                assert_eq!(exit_status(&seen.exit), RuntimeEnding::DefectTrap.status());
                let [line] = seen.lines.as_slice() else {
                    panic!("{:?}", seen.lines);
                };
                assert!(line.starts_with(&format!("{} ", trap.atom())), "{line}");
                match location {
                    Some(location) => assert!(line.ends_with(&format!(" {location}"))),
                    None => assert!(!line.contains(".vib"), "{line}"),
                }
                assert!(!numbers_an_origin(line), "{line}");
                assert!(!numbers_an_origin(&seen.stdout), "{}", seen.stdout);
                #[cfg(feature = "harness")]
                if profile != Profile::System {
                    let recorded = harness::decoded(&seen.stdout).trap.unwrap();
                    assert_eq!(recorded.trap_code, trap.atom());
                    let shown = recorded.origin.map(|origin| {
                        let (start, end) = (origin.start, origin.end);
                        format!("{}:{start}..{end}", origin.source_id)
                    });
                    assert_eq!(shown.as_deref(), location);
                }
            }
        }
    }
}

// -- the harness ---------------------------------------------------------------

/// What only the harness writes, through its process entry: the arguments, the
/// world, the document, and the counters.
#[cfg(feature = "harness")]
mod harness {
    use std::ffi::OsString;

    use std::convert::Infallible;
    use vibra_host::exit::StatusTarget;
    use vibra_host::launch::{DecodedTargetRun, decode_target_run};
    use vibra_host::policy;
    use vibra_host::trace::{Event, Phase};
    use vibra_ir::Row;
    use vibra_ir::external::host::HostOp;

    use vibra_ir::authority::{Entry, GrantToken, HostContext};
    use vibra_nexus::entry::Run;
    use vibra_nexus::{Code, Context, Step, UNBOUNDED};
    use vibra_nexus_bridge::harness::{
        HARNESS_FAILURE, MAX_WORLD, launch_harness, on_stack,
    };
    use vibra_nexus_bridge::{Mismatch, Refusal, SYSTEM_MEMORY_LIMIT, launch};

    use super::*;

    /// The one document of a standard output.
    pub(super) fn decoded(stdout: &str) -> DecodedTargetRun {
        assert_eq!(stdout.lines().count(), 1, "{stdout}");
        assert!(stdout.starts_with("{format = @targetRun.v2 "), "{stdout}");
        decode_target_run(None, stdout.trim_end().as_bytes()).unwrap()
    }

    /// The status, the standard output, and the lines of standard error of the
    /// harness given `arguments` and `world`.
    fn process(
        fixture: &Fixture,
        arguments: &[&str],
        mut world: &[u8],
    ) -> (i32, String, Vec<String>) {
        let descriptor = fixture.descriptor();
        let arguments = arguments.iter().map(OsString::from).collect::<Vec<_>>();
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        // SAFETY: as in `launched`.
        let status = unsafe {
            launch_harness(
                &descriptor,
                &arguments,
                &mut world,
                &mut stdout,
                &mut stderr,
            )
        };
        let stderr = String::from_utf8(stderr).unwrap();
        (
            status,
            String::from_utf8(stdout).unwrap(),
            stderr.lines().map(str::to_owned).collect(),
        )
    }

    const QUOTAS: [&str; 2] = ["one", "unbounded"];

    /// Q7 of the milestone: the harness writes "exactly one `@targetRun.v2`
    /// document to standard output", with the startup record and the trace,
    /// the same at both quotas, and the counters "to standard error as one
    /// line".
    #[test]
    fn the_harness_writes_the_one_document_of_a_run_at_both_quotas() {
        let mut documents = Vec::new();
        for quota in QUOTAS {
            let fixture = fixture::holds(Hold::Released);
            let (status, stdout, stderr) =
                process(&fixture, &[quota], WORLD.as_bytes());
            assert_eq!(status, 4);
            let document = decoded(&stdout);
            assert_eq!(document.result, "@command.programFailed");
            assert_eq!(document.application_code, Some(4));
            assert_eq!(document.trap, None);
            let [leaf] = document.startup.as_slice() else {
                panic!("{:?}", document.startup);
            };
            assert_eq!(
                (leaf.binding.as_str(), leaf.status.as_str()),
                ("@dir", "@released")
            );
            assert_eq!(leaf.failure, None);
            let [Event::Startup(event)] = document.audit_trace.events.as_slice() else {
                panic!("{:?}", document.audit_trace.events);
            };
            assert_eq!(event.binding.as_str(), "@dir");
            assert!(!stdout.contains("counters"));
            assert_eq!(stderr.len(), 1, "{stderr:?}");
            assert!(stderr[0].starts_with("counters: yields "), "{stderr:?}");
            documents.push(stdout);
        }
        assert_eq!(documents[0], documents[1]);
    }

    /// A program that traps and one that returns: the document has a span
    /// record for an origin, and the status is the table's.
    #[test]
    fn the_harness_observes_a_trap_and_a_return_as_every_executor_does() {
        for quota in QUOTAS {
            let fixture = fixture::demo(5, true);
            let (status, stdout, stderr) =
                process(&fixture, &[quota], WORLD.as_bytes());
            assert_eq!(status, RuntimeEnding::DefectTrap.status());
            let trap = decoded(&stdout).trap.unwrap();
            assert_eq!(trap.trap_code, Trap::InvalidHostValue.atom());
            let at = trap.origin.unwrap();
            assert_eq!(
                (at.source_id.as_str(), at.start, at.end),
                ("app/main.vib", 20, 21)
            );
            assert_eq!(stderr.len(), 2, "{stderr:?}");
            // `main` yields once for each of its two checkpoints before the
            // trap and for each of the five tail transfers between.
            let yields = if quota == "one" { 7 } else { 0 };
            assert!(
                stderr[1].starts_with(&format!("counters: yields {yields}, ")),
                "{stderr:?}"
            );
            assert!(stderr[1].contains(", tail transfers 5, "), "{stderr:?}");
            // `main` makes a value and an operand, calls, and drops the value
            // and traps. Each of the six activations of the loop compares and
            // branches, five make the next operand and value, and the last
            // returns. A yield calls no routine.
            let routines = "; routines: [nexus_call_value 1, \
                            nexus_tail_call_value 5, nexus_ret 1, nexus_trap 1, \
                            nexus_scalar 12, nexus_drop 1, nexus_op 11, \
                            nexus_function 6, nexus_branch 6]; dispatches: []";
            assert!(stderr[1].ends_with(routines), "{stderr:?}");

            let (status, stdout, stderr) =
                process(&fixture::entry_code(0), &[quota], WORLD.as_bytes());
            assert_eq!(status, 0);
            let document = decoded(&stdout);
            assert_eq!(document.result, "@command.ok");
            assert_eq!((document.application_code, document.trap), (Some(0), None));
            assert_eq!(stderr.len(), 1, "{stderr:?}");
        }
    }

    /// The second argument is the limit of the context.
    #[test]
    fn the_limit_is_the_second_argument() {
        let deep = || fixture::deep(100_000);
        let (status, stdout, _) =
            process(&deep(), &["unbounded", "65536"], WORLD.as_bytes());
        assert_eq!(status, RuntimeEnding::MemoryExhausted.status());
        assert_eq!(decoded(&stdout).result, "@command.operationalFailure");
        // Without it the program ends: its result is no `ExitCode`.
        let (status, stdout, _) = process(&deep(), &["unbounded"], WORLD.as_bytes());
        assert_eq!(status, RuntimeEnding::DefectTrap.status());
        assert_eq!(decoded(&stdout).result, "@command.trap");
    }

    /// An input that is no world and an argument the harness does not know are
    /// its own failure: no program is admitted, so there is no document, and
    /// the status is none of a program or of its endings.
    #[test]
    fn the_harnesss_own_failure_is_no_ending_of_a_program() {
        for target in StatusTarget::ALL {
            let failure = target.harness_failure();
            assert!(
                RuntimeEnding::ALL
                    .iter()
                    .all(|own| target.status(*own) != failure)
            );
        }
        let long = vec![b' '; usize::try_from(MAX_WORLD).unwrap() + 1];
        let world = WORLD.as_bytes();
        for (arguments, input, reason) in [
            (&["one"][..], &b""[..], "no host world"),
            (&["one"], b"{format = @hostWorld.v1}", "no host world"),
            (&["one"], b"\xff\xfe", "no host world"),
            (&["one"], &long, "more than"),
            (&[], world, "expected a quota"),
            (&["two"], world, "neither `one` nor `unbounded`"),
            (&["one", "much"], world, "no number of bytes"),
            (&["one", "-1"], world, "no number of bytes"),
            (&["one", "1", "2"], world, "expected a quota"),
            (&["stack=65536"], world, "neither `one` nor `unbounded`"),
            (&["one", "=1"], world, "unknown control ``"),
            (&["one", "Stack=65536"], world, "unknown control `Stack`"),
            (&["one", "1", "heap=1"], world, "unknown control `heap`"),
            (&["one", "stack=0"], world, "no number of bytes"),
            (&["one", "stack=-1"], world, "no number of bytes"),
            (&["one", "stack=64 KiB"], world, "no number of bytes"),
            (
                &["one", "stack=65536", "stack=65536"],
                world,
                "`stack` is given twice",
            ),
            (&["one", "stack=65536", "1"], world, "expected a quota"),
            (&["one", "driver="], world, "names no fault"),
            (&["one", "driver=none"], world, "names no fault"),
            (
                &["one", "driver=observed:fs.readText:1"],
                world,
                "names no fault",
            ),
            (&["one", "driver=wrongReply"], world, "names no fault"),
            (
                &["one", "driver=wrongReply:fs.readText"],
                world,
                "names no fault",
            ),
            (
                &["one", "driver=wrongReply:fs.readText:0"],
                world,
                "names no fault",
            ),
            (
                &["one", "driver=wrongReply:fs.readText:+1"],
                world,
                "names no fault",
            ),
            (
                &["one", "driver=wrongReply:fs.readText:1:1"],
                world,
                "names no fault",
            ),
            (
                &["one", "driver=wrongReply:fs.read:1"],
                world,
                "names no fault",
            ),
            (
                &["one", "driver=WrongReply:fs.readText:1"],
                world,
                "names no fault",
            ),
            (
                &["one", "driver=late:fs.readText:1"],
                world,
                "names no fault",
            ),
            (
                &["one", "driver=observed", "driver=observed"],
                world,
                "`driver` is given twice",
            ),
        ] {
            let before = steps();
            let (status, stdout, stderr) =
                process(&fixture::entry_code(0), arguments, input);
            assert_eq!(status, HARNESS_FAILURE, "{arguments:?}");
            assert_eq!(stdout, "", "{arguments:?}");
            assert_eq!(stderr.len(), 1, "{stderr:?}");
            assert!(stderr[0].contains(reason), "{stderr:?}");
            assert_eq!(steps(), before, "{arguments:?}");
        }
    }

    /// The launch runs on a thread of its own exactly when the arguments ask
    /// for a stack, and does not run when the system has none of that size.
    /// Arguments the harness refuses reach the launch, which reports them.
    #[test]
    fn a_stack_control_gives_the_launch_its_own_thread() {
        let caller = std::thread::current().id();
        let run = |arguments: &[&str]| {
            let arguments = arguments.iter().map(OsString::from).collect::<Vec<_>>();
            let (mut stderr, mut ran_on) = (Vec::new(), None);
            let status = on_stack(&arguments, &mut stderr, || {
                ran_on = Some(std::thread::current().id());
                7
            });
            (status, ran_on, String::from_utf8(stderr).unwrap())
        };
        for arguments in [
            &["one"][..],
            &["one", "65536"],
            &["one", "stack=0"],
            &["one", "stack=65536", "heap=1"],
        ] {
            assert_eq!(run(arguments), (7, Some(caller), String::new()));
        }
        for arguments in [
            &["one", "stack=262144"][..],
            &["unbounded", "65536", "stack=262144"],
        ] {
            let (status, ran_on, stderr) = run(arguments);
            assert_eq!((status, stderr.as_str()), (7, ""));
            assert!(ran_on.is_some_and(|thread| thread != caller));
        }
        // An exbibyte.
        let (status, ran_on, stderr) = run(&["one", "stack=1152921504606846976"]);
        assert_eq!((status, ran_on), (HARNESS_FAILURE, None));
        assert!(stderr.contains("no thread with a stack of"), "{stderr}");
    }

    /// 06 Entry outcome: "passes application codes 0 to 255 unchanged". Each
    /// code comes out of the launch as itself, also those that are the status
    /// of a runtime ending, and the document has the code.
    #[test]
    fn every_application_code_is_the_status_and_is_recorded() {
        for code in 0..=u8::MAX {
            let (status, stdout, _) =
                process(&fixture::entry_code(code), &["one"], WORLD.as_bytes());
            assert_eq!(status, i32::from(code));
            let document = decoded(&stdout);
            assert_eq!(document.application_code, Some(code));
            let result = if code == 0 {
                "@command.ok"
            } else {
                "@command.programFailed"
            };
            assert_eq!(document.result, result, "{code}");
        }
    }

    /// Every refusal of a program is the same whatever the standard input
    /// holds, and leaves it unread: admission is before the world.
    #[test]
    fn a_refused_program_reads_no_input() {
        let inputs = [&b""[..], WORLD.as_bytes(), b"{", b"\xff\xfe"];
        for (name, fact) in admission::FACTS {
            for (how, change) in admission::breaks(fact) {
                let mut fixture = admission::whole();
                change(&mut fixture);
                let descriptor = fixture.descriptor();
                let mut diagnostics = std::collections::BTreeSet::new();
                for quota in QUOTAS {
                    for input in inputs {
                        let before = steps();
                        let mut rest = input;
                        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
                        // SAFETY: as in `launched`.
                        let status = unsafe {
                            launch_harness(
                                &descriptor,
                                &[OsString::from(quota)],
                                &mut rest,
                                &mut stdout,
                                &mut stderr,
                            )
                        };
                        let stderr = String::from_utf8(stderr).unwrap();
                        assert_eq!(
                            status,
                            RuntimeEnding::RefusedAdmission.status(),
                            "{name}, {how}: {stderr}"
                        );
                        assert_eq!(steps(), before, "{name}, {how}");
                        assert!(stdout.is_empty(), "{name}, {how}");
                        assert_eq!(rest, input, "{name}, {how}");
                        assert_eq!(stderr.lines().count(), 1, "{stderr}");
                        let start = format!("@tool.incompatibleArtifact {name}: ");
                        assert!(stderr.starts_with(&start), "{how}: {stderr}");
                        diagnostics.insert(stderr);
                    }
                }
                assert_eq!(diagnostics.len(), 1, "{how}: {diagnostics:?}");
            }
        }
    }
    // -- a program that makes two requests ---------------------------------------

    /// The entry: awaits the read of the arguments through `@args`, then the
    /// read of `a.txt` through `@notes`, and returns the `ExitCode` 5.
    extern "C" fn asks(ctx: Ctx, resume: u32) -> u32 {
        counted();
        status((|| match resume {
            0 => {
                ok(sys::plan(ctx, 2, 1, &[0]))?;
                Ok(sys::await_plan(ctx, 2, 1, 3, 1))
            }
            1 => {
                ok(sys::drop_slot(ctx, 2))?;
                ok(sys::drop_slot(ctx, 3))?;
                ok(sys::constant(ctx, 4, 0))?;
                ok(sys::build(ctx, 5, vibra_nexus_bridge::KIND_LIST, 0, &[4]))?;
                ok(sys::build(ctx, 4, KIND_WRAPPER, 0, &[5]))?;
                ok(sys::plan(ctx, 2, 2, &[1, 4]))?;
                Ok(sys::await_plan(ctx, 2, 1, 3, 2))
            }
            _ => {
                ok(sys::drop_slot(ctx, 2))?;
                // The reply is the `ok` of the file's text, whose index is 1.
                ok(sys::variant(ctx, 5, 3))?;
                if sys::block(sys::switch(ctx, 5, &[4, 3], 4))? != 3 {
                    let defect = trap_number(Trap::InvalidCheckedProgram);
                    return Ok(sys::trap(ctx, defect, 1));
                }
                ok(sys::drop_slot(ctx, 3))?;
                ok(sys::scalar(ctx, 4, CLASS_I32, 5))?;
                ok(sys::build(ctx, 3, KIND_WRAPPER, 0, &[4]))?;
                Ok(sys::ret(ctx, 3))
            }
        })())
    }

    /// Requests `op` on the grant of slot 0 with `args`, and returns the reply
    /// from the slot after them. The request is the first thing its step does.
    fn requests(ctx: Ctx, resume: u32, op: HostOp, args: &[u32]) -> u32 {
        counted();
        let reply = u32::try_from(args.len()).unwrap() + 1;
        if resume == 1 {
            return sys::ret(ctx, reply);
        }
        // The cases have the order of the registry, `Result.ok` is 1, and
        // `Result.err` is 0.
        let cases = u32::try_from(op.row().error.cases().len()).unwrap();
        let mut shape = vec![cases, 1, 0];
        shape.extend(0..cases);
        shape.resize(fixture::FILE_SHAPE.len(), 0);
        let number = fixture::operation(op.symbol());
        sys::host(ctx, number, 0, args, &shape, reply, 1)
    }

    extern "C" fn reads_arguments(ctx: Ctx, resume: u32) -> u32 {
        requests(ctx, resume, HostOp::EnvReadArgs, &[])
    }

    extern "C" fn reads_text(ctx: Ctx, resume: u32) -> u32 {
        requests(ctx, resume, HostOp::FsReadText, &[1])
    }

    /// [`asks`], whose leaf `@notes` is the directory the first argument
    /// names, which startup reads through `@args`.
    fn two_requests() -> Fixture {
        let policy = policy::decode(
            b"{format = @scopePolicy.v1 family = @filesystem expression = {kind = @fileRule root = @notes prefix = [] depth = @tree actions = [@read] names = {kind = @suffix value = \".txt\"}}}",
        )
        .unwrap();
        let source = LeafName::new("@args");
        let recipe = recipe::recipe_bytes(
            Provider::FsDirectory,
            &Resource::ArgumentPath {
                source: source.clone(),
                index: 0,
            },
            Some(&policy),
            &Limits::default(),
            &[source],
        );
        let notes = RecordedLeaf {
            name: LeafName::new("@notes"),
            interface: HostInterface::DirReadText,
            optional: false,
            recipe_identity: recipe::identity_of_bytes(recipe.as_bytes()),
            recipe,
        };
        let arguments = bound(
            "@args",
            HostInterface::EnvReadArgs,
            Provider::EnvArgs,
            &Resource::ProcessArguments,
        );
        let mut record = record(vec![arguments, notes]);
        record.row = Row::new([
            fixture::root(HostInterface::EnvReadArgs),
            fixture::root(HostInterface::DirReadText),
        ])
        .unwrap();
        record.ceiling = record.row.clone();
        let mut fixture = Fixture::new(vec![
            function(asks, 6, 2, false),
            function(reads_arguments, 2, 1, false),
            function(reads_text, 3, 2, false),
        ])
        .params(&[required("@args"), required("@notes")])
        .symbols(&["env.readArgs", "fs.readText"])
        .origins(&[origin("app/main.vib", 10, 11)]);
        fixture.constants =
            vec![fixture::text(vibra_nexus_bridge::CONSTANT_STR, "a.txt")];
        fixture.launch_record = launch_data::encode(&record).into_bytes();
        fixture
    }

    /// The entry deliberately reads arguments a second time. Count actual
    /// driver calls, including startup, independently of the audit trace.
    #[test]
    fn startup_read_is_never_replayed() {
        let fixture = two_requests();
        for profile in profiles() {
            let clean = launched(profile, &fixture, Script::Faithful);
            let failed = launched(profile, &fixture, Script::FailsRelease);
            for seen in [&clean, &failed] {
                assert_eq!(exit_status(&seen.exit), 5);
                assert_eq!(
                    seen.log.actions,
                    ["env.readArgs", "env.readArgs", "fs.readText"]
                );
                assert!(seen.log.released.iter().eq(seen.log.acquired.iter().rev()));
            }
            assert_eq!(clean.stdout, failed.stdout);
            assert!(clean.lines.is_empty());
            assert_eq!(failed.lines.len(), 2);
            let stopped =
                launched(profile, &fixture, Script::Refuses(Provider::FsDirectory));
            assert_eq!(
                exit_status(&stopped.exit),
                RuntimeEnding::FailedStartup.status()
            );
            assert_eq!(stopped.steps, 0);
            assert_eq!(stopped.log.actions, ["env.readArgs"]);
            assert_eq!(stopped.log.acquired.len(), 1);
            assert_eq!(stopped.log.released, stopped.log.acquired);
        }
    }

    /// 06 Native execution: "Before startup or any program action, the runtime
    /// MUST check [...] required symbols". The operation startup performs is
    /// one of them: a list that lacks it is refused, whatever else it holds,
    /// and no driver is built.
    #[test]
    fn a_list_that_lacks_the_startup_operation_is_refused() {
        for list in [&[][..], &["fs.readText"]] {
            for profile in profiles() {
                let program = two_requests().symbols(list);
                let seen = launched(profile, &program, Script::Faithful);
                assert_eq!(
                    seen.exit,
                    Exit::Refused(Refusal::Policy(Mismatch::new(
                        "the required host symbols",
                        "a list without `env.readArgs`",
                        "every operation startup performs",
                    ))),
                    "{list:?}"
                );
                assert_eq!(
                    exit_status(&seen.exit),
                    RuntimeEnding::RefusedAdmission.status(),
                    "{list:?}"
                );
                assert_eq!((seen.log.built, seen.log.calls), (0, 0), "{list:?}");
                assert_eq!(seen.steps, 0, "{list:?}");
            }
        }
    }

    /// An operation of a body that the list lacks is refused where the body
    /// asks for it: the defect of the toolchain, with no request of the driver.
    /// What the list holds was performed before it.
    #[test]
    fn an_operation_the_list_lacks_is_a_defect_that_reaches_no_driver() {
        let program = two_requests().symbols(&["env.readArgs"]);
        for quota in QUOTAS {
            let (status, stdout, stderr) =
                process(&program, &[quota], WORLD.as_bytes());
            assert_eq!(status, RuntimeEnding::DefectTrap.status(), "{stderr:?}");
            let defect = Trap::InvalidCheckedProgram.atom();
            assert!(stderr[0].starts_with(&format!("{defect} ")), "{stderr:?}");
            let run = decoded(&stdout);
            let trap = run.trap.expect("a trap");
            assert_eq!(trap.trap_code, defect);
            let reads = run
                .audit_trace
                .events
                .iter()
                .filter_map(|event| match event {
                    Event::Host(host) => Some(host.invocation),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(reads, [1, 3], "startup's read, then the entry's first");
        }
    }

    /// The entry of [`two_requests`], which notes the room of its context
    /// before each step that makes a request.
    struct Rooms<'p> {
        run: Run<'p>,
        seen: Vec<u64>,
    }

    /// The code of [`Rooms`].
    struct Noting<'p> {
        run: Run<'p>,
        seen: RefCell<Vec<u64>>,
    }

    impl Code for Noting<'_> {
        fn step(&self, ctx: &mut Context<'_>) -> Step {
            let requests = matches!(ctx.function(), Ok(1 | 2));
            if requests && ctx.resume() == Ok(0) {
                let room = self.run.limit - ctx.live_size();
                self.seen.borrow_mut().push(room);
            }
            self.run.code.step(ctx)
        }
    }

    impl Entry for Rooms<'_> {
        type Other = Infallible;

        fn enter(
            &mut self,
            bindings: &[(String, Option<GrantToken>)],
            first_invocation: u64,
            host: &mut dyn HostContext,
        ) -> Result<Entered, Self::Other> {
            let noting = Noting {
                run: self.run,
                seen: RefCell::default(),
            };
            let run = Run {
                code: &noting,
                ..self.run
            };
            let globals = usize::try_from(run.globals).unwrap();
            let mut ctx = Context::new(run.limit, globals, host);
            let entered = run.enter_in_at(&mut ctx, bindings, first_invocation);
            self.seen = noting.seen.into_inner();
            Ok(entered)
        }
    }

    /// The room of the context at each request of [`two_requests`], from a
    /// launch of its own.
    fn rooms(quota: u64) -> Vec<u64> {
        let fixture = two_requests();
        let log = Rc::default();
        let (mut admitted, mut stderr) = (None, Vec::new());
        // SAFETY: as in `launched`.
        let ran = unsafe {
            launch(
                &fixture.descriptor(),
                &mut admitted,
                |_| Recorded::new(Script::Faithful, &log),
                |program| Rooms {
                    run: program.entry(quota, SYSTEM_MEMORY_LIMIT),
                    seen: Vec::new(),
                },
                &mut stderr,
            )
        };
        assert_eq!(exit_status(&ran.exit), 5, "{stderr:?}");
        ran.left.unwrap().entry.seen
    }

    /// Q12 of the milestone: the recorded list "holds the dispatches of the
    /// entry, from the entry's ordinal on: a startup read is dispatched by the
    /// launch sequence and passes through no entry". The startup read is
    /// ordinal 1 and the entry 2.
    #[test]
    fn the_harness_reports_the_dispatches_of_the_entry() {
        for (quota, bound) in QUOTAS.into_iter().zip([1, UNBOUNDED]) {
            let (status, stdout, stderr) =
                process(&two_requests(), &[quota], WORLD.as_bytes());
            assert_eq!(status, 5, "{stderr:?}");
            let rooms = rooms(bound);
            let [first, second] = rooms.as_slice() else {
                panic!("{rooms:?}");
            };
            let [line] = stderr.as_slice() else {
                panic!("{stderr:?}");
            };
            assert!(
                line.ends_with(&format!(
                    "; dispatches: [env.readArgs 3 {first}, fs.readText 4 {second}]"
                )),
                "{line}"
            );
            assert!(line.contains(", live 0;"), "{line}");

            // The trace has the three reads, the first of them startup's.
            let reads = decoded(&stdout)
                .audit_trace
                .events
                .iter()
                .filter_map(|event| match event {
                    Event::Host(host) => {
                        Some((host.invocation, host.phase == Phase::Entry))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(reads, [(1, false), (3, true), (4, true)]);
        }
        let launcher = include_str!("../../src/launcher.rs");
        assert!(!launcher.contains("Watched"));
        assert!(include_str!("../../src/harness.rs").contains("Watched"));
    }
}
