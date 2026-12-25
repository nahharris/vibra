//! The demo of v0.0.3 M1: two modules, the indirect tail call between them, a
//! stored plan awaited twice, a guard that gives its consequence, an optional
//! grant, and a file action under a scope policy.
//!
//! Its cases are one program in a world that grants the optional leaf and in
//! one that refuses it, and the variant whose loop ends on a typed division
//! error. The last read of the entry has the final bytes of the log in every
//! trace. These tests succeed the fixture and template tests of the first
//! native slice.

use std::convert::Infallible;

use vibra_conformance::differential::{Counted, counters};
use vibra_conformance::process::{self, Limits};
use vibra_host::launch::{DecodedTargetRun, Watched};
use vibra_host::trace::Phase;
use vibra_ir::authority::{Entered, Entry, GrantToken, HostContext};
use vibra_lower::lower_with_leaves;
use vibra_nexus::Context;
use vibra_nexus::entry::Run;
use vibra_nexus_eval::Evaluator;

use super::*;

const GRANTED: &str = "V2-RUNTIME-demo-optional-granted";
const REFUSED: &str = "V2-RUNTIME-demo-optional-refused";
const DIVISION: &str = "V2-RUNTIME-demo-division";

const MAIN: &str = "src/app/main.vib";
const TICKS: &str = "src/app/ticks.vib";

/// The number of rounds, as the committed text writes it.
const ROUNDS: &str = "1000u64";

/// The text of `file` in the tree of `case`.
fn text(case: &Case, file: &str) -> String {
    let tree = case.tree_directory().expect("a tree").expect("a tree");
    std::fs::read_to_string(tree.join(file)).expect("a file of the demo")
}

/// The module `main` of the demo with its one count set to `rounds`.
fn with_rounds(main: &str, rounds: u32) -> String {
    assert_eq!(main.matches(ROUNDS).count(), 1, "the count is one constant");
    main.replace(ROUNDS, &format!("{rounds}u64"))
}

/// The bytes of every file of the tree of `case`, by path.
fn files(case: &Case) -> BTreeMap<String, Vec<u8>> {
    snapshot_tree(&case.tree_directory().expect("a tree").expect("a tree"))
}

/// The two worlds run one program: the world alone decides what differs.
#[test]
fn the_two_worlds_of_the_demo_run_one_program() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let [granted, refused] = [GRANTED, REFUSED].map(|id| corpus_case(&corpus, id));
    let tree = files(granted);
    assert_eq!(tree.len(), 3, "a project and two modules");
    assert_eq!(tree, files(refused));
}

/// The variant is the demo but for the test that ends its loop: a checked
/// remainder whose zero divisor is a value and no trap. It observes the same.
#[test]
fn the_typed_division_variant_differs_only_in_the_test_of_its_loop() {
    const COMPARES: &str = "    if Equatable.equal(remaining 0u64) then
      return \"done\\n\"
    else
      return round.run(round U64.sub(remaining 1u64))
    endif
";
    const DIVIDES: &str = "    match U64.remChecked(1000000u64 remaining)
      case Result.err(error: ArithmeticError.divisionByZero())
        return \"done\\n\"
      case _
        return round.run(round U64.sub(remaining 1u64))
    endmatch
";
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let [demo, variant] = [GRANTED, DIVISION].map(|id| corpus_case(&corpus, id));
    for file in ["project.vibon", MAIN] {
        assert_eq!(text(demo, file), text(variant, file), "{file}");
    }
    let (compares, divides) = (text(demo, TICKS), text(variant, TICKS));
    assert_eq!(compares.matches(COMPARES).count(), 1);
    assert_eq!(
        divides.replace("use @std.core.ArithmeticError enduse\n\n", ""),
        compares.replace(COMPARES, DIVIDES)
    );
    let [demo, variant] = [demo, variant].map(|case| {
        let mut run =
            decode_target_run(None, expected_target_run(case).as_bytes()).unwrap();
        run.audit_trace.revision = String::new();
        format!("{run:?}")
    });
    assert_eq!(demo, variant);
}

/// What an event of the entry is: its ordinal, its parent, and its operation.
type Performed = (u64, Option<u64>, &'static str);

fn performed(events: &[Event]) -> Vec<Performed> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Host(host) if host.phase == Phase::Entry => {
                Some((host.invocation, host.parent, host.op.symbol()))
            }
            _ => None,
        })
        .collect()
}

/// `docs/spec/06-runtime.md`, "Cold plans and invocation identity", and
/// `docs/spec/04-programs-and-packages.md`, "Startup order", on every executor
/// at both quotas.
///
/// The three startup reads are invocations 1 to 3 and the entry is 4. The plan
/// the guard refuses is 5 and has no event. The stored plan is 6 and then 9,
/// each the parent of its own read and write. The refused leaf changes its own
/// startup event and policy, and takes the one write made through it away.
#[test]
fn the_demo_matches_in_both_worlds_on_every_executor() {
    let common = [
        (7, Some(6), "fs.readText"),
        (8, Some(6), "fs.writeText"),
        (10, Some(9), "fs.readText"),
        (11, Some(9), "fs.writeText"),
        (12, Some(4), "fs.readText"),
    ];
    let mirrored = (13, Some(4), "fs.writeText");
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let native = native_target()
        .map_err(|reason| {
            not_run("the_demo_matches_in_both_worlds_on_every_executor", reason);
        })
        .is_ok();
    let mut traces = Vec::new();
    for (id, granted) in [(GRANTED, true), (REFUSED, false), (DIVISION, true)] {
        let case = corpus_case(&corpus, id);
        let expected =
            decode_target_run(None, expected_target_run(case).as_bytes()).unwrap();
        let events = expected.audit_trace.events;
        let mut wanted = common.to_vec();
        wanted.extend(granted.then_some(mirrored));
        assert_eq!(performed(&events), wanted, "{id}");
        traces.push(events);
        for &executor in Executor::ALL {
            if executor == Executor::Native && !native {
                continue;
            }
            let answer = judge(case, executor, |case, executor, quota| {
                Shared.observe(case, executor, quota)
            });
            assert_eq!(answer, Judged::Matched, "{id} on {executor}");
        }
    }
    // Startup is four leaves and three reads, and the optional leaf is last.
    const MIRROR: usize = 6;
    let [granted, refused, _] = traces.as_slice() else {
        panic!("three cases")
    };
    assert_eq!(granted.len(), refused.len() + 1);
    let differing: Vec<usize> = granted
        .iter()
        .zip(refused)
        .enumerate()
        .filter(|(_, (left, right))| left != right)
        .map(|(index, _)| index)
        .collect();
    assert_eq!(differing, [MIRROR]);
}

/// The entry of the stepper that keeps the peak of its activations.
struct Peaked<'p> {
    run: Run<'p>,
    peak: Option<(usize, u64)>,
}

impl Entry for Peaked<'_> {
    type Other = Infallible;

    fn enter(
        &mut self,
        bindings: &[(String, Option<GrantToken>)],
        first_invocation: u64,
        host: &mut dyn HostContext,
    ) -> Result<Entered, Self::Other> {
        let globals = usize::try_from(self.run.globals).expect("a count");
        let mut ctx = Context::new(self.run.limit, globals, host);
        let entered = self.run.enter_in_at(&mut ctx, bindings, first_invocation);
        self.peak = Some((ctx.stats().max_depth, ctx.stats().tail_transfers));
        Ok(entered)
    }
}

/// The most activations the stepper holds in a run of `target` that returns 0,
/// and the tail transfers it makes.
fn stepped(target: &PreparedTarget, world: &HostWorld, quota: Quota) -> (usize, u64) {
    let leaves: Vec<&str> = target
        .shape
        .leaves
        .iter()
        .map(|leaf| leaf.name.as_str())
        .collect();
    let program = lower_with_leaves(&target.program, &leaves).expect("it lowers");
    let code = Evaluator::from_verified(vibra_exec::verified(&program).unwrap())
        .expect("the stepper has every kind of it");
    let params = code.entry_params();
    let checkpoints = if quota == Quota::One {
        1
    } else {
        vibra_nexus::UNBOUNDED
    };
    let mut entry = Peaked {
        run: code.entry(&params, checkpoints, MemoryBudget::DEFAULT.bytes),
        peak: None,
    };
    let outcome = target.run_with(&mut WorldDriver::new(world), &mut entry, streams);
    let run = decode_target_run(None, outcome.document().as_bytes()).unwrap();
    assert_eq!(run.application_code, Some(0));
    entry.peak.expect("the entry ran")
}

/// The same of a process of `executable`, from the line of its counters.
fn linked(executable: &Path, world: &[u8], quota: Quota) -> (usize, u64) {
    let seen = run_native(executable, world, quota, DEFAULT_DEADLINE).unwrap();
    let run = decode_target_run(None, seen.document.unwrap().as_bytes()).unwrap();
    assert_eq!(run.application_code, Some(0));
    let stderr = seen.process.unwrap().stderr;
    let counter = |name: &str| -> u64 {
        let (_, rest) = stderr.split_once(name).expect("a counter");
        let digits = rest.trim_start().split(',').next().unwrap();
        digits.parse().expect("a number")
    };
    let peak = usize::try_from(counter("peak frames")).unwrap();
    (peak, counter("tail transfers"))
}

/// The committed demo is its template at 1,000 rounds, and the peak of its
/// activations is the one of a tenth and of ten times as many: each round is
/// one indirect tail call into `main` and one tail call back.
#[test]
fn the_demo_is_its_template_at_a_thousand_rounds_of_flat_frames() {
    let cases = corpus_of("demo-rounds", GRANTED, "matched");
    let path = cases.join("RUNTIME").join(GRANTED).join("tree").join(MAIN);
    let committed = std::fs::read_to_string(&path).expect("the module reads");
    assert_eq!(with_rounds(&committed, 1_000), committed);
    let toolchain = match native_target() {
        Ok(target) => Some((
            target.triple().to_owned(),
            LinkTools::from_machine().expect("the tools"),
        )),
        Err(reason) => {
            not_run(
                "the_demo_is_its_template_at_a_thousand_rounds_of_flat_frames",
                reason,
            );
            None
        }
    };
    let native = Native::new("demo-rounds-native");
    let mut peaks: BTreeMap<&str, Vec<(usize, u64)>> = BTreeMap::new();
    for rounds in [100, 1_000, 10_000] {
        std::fs::write(&path, with_rounds(&committed, rounds)).expect("it writes");
        let corpus = Corpus::discover(&cases).expect("the copy loads");
        let case = corpus_case(&corpus, GRANTED);
        let target = prepared(case);
        let executable = toolchain.as_ref().map(|(triple, toolchain)| {
            let directory = native.directory.join(rounds.to_string());
            let options = vibra_build::BuildOptions {
                triple: triple.clone(),
                toolchain: toolchain.clone(),
                archive: archive(ArchiveProfile::Harness).expect("the archive"),
                profile: ArchiveProfile::Harness,
                work_dir: directory.join("work"),
                output: directory.join("program.exe"),
            };
            vibra_build::build_target(&target, &options)
                .expect("the demo links")
                .executable
        });
        let world_bytes = case.read_bytes("world.vibon").expect("the world reads");
        for &quota in Quota::ALL {
            let run = stepped(&target, &world(case), quota);
            peaks.entry("stepper").or_default().push(run);
            if let Some(executable) = &executable {
                let run = linked(executable, &world_bytes, quota);
                peaks.entry("native").or_default().push(run);
            }
        }
    }
    for (executor, runs) in &peaks {
        uncaptured(&format!("demo rounds: {executor}: {runs:?}"));
        let [few, few_one, demo, demo_one, many, many_one] = runs.as_slice() else {
            panic!("three counts at two quotas")
        };
        assert_eq!(
            [few, demo, many],
            [few_one, demo_one, many_one],
            "{executor}"
        );
        assert_eq!([few.0, many.0], [demo.0; 2], "{executor}: the peak");
        let per_round = (demo.1 - few.1) / 900;
        assert!(per_round >= 2, "{executor}: {runs:?}");
        assert_eq!(many.1 - demo.1, per_round * 9_000, "{executor}");
    }
}

// --- The trap variant ------------------------------------------------------

/// The calls of the entry in the world that grants the mirror, in order: the
/// ordinal, the operation, and the resource its grant holds. The resources are
/// numbered in the startup order: the arguments, the log's reader, its writer,
/// and the mirror.
const CALLS: [(u64, &str, u64); 6] = [
    (7, "fs.readText", 2),
    (8, "fs.writeText", 3),
    (10, "fs.readText", 2),
    (11, "fs.writeText", 3),
    (12, "fs.readText", 2),
    (13, "fs.writeText", 4),
];

/// The events of startup: four leaves, and the read of the arguments before
/// each of the three directories.
const STARTUP_EVENTS: usize = 7;

/// The status of a process that ended in a defect trap, as the table of
/// `docs/spec/06-runtime.md`, "Entry outcome", has it.
const DEFECT_STATUS: i32 = if cfg!(windows) { 1001 } else { 101 };

/// A reply of the wrong kind to one call of the entry.
struct Defect {
    /// The call, as an index into [`CALLS`].
    call: usize,
    /// Which call of its operation that is, from one.
    number: u64,
    /// The `await` that submits it, in the module `main`, the one module of
    /// the demo that awaits: its text and the bytes it is at.
    site: (&'static str, u64, u64),
}

/// The defects, written from the source of the demo. The first is the read of
/// the second invocation of the stored plan. Each other moves the fault to
/// another `await`: of the same procedure, and then of the entry itself.
const DEFECTS: [Defect; 4] = [
    Defect {
        call: 2,
        number: 2,
        site: ("await DirReadText.read(reader at)", 946, 979),
    },
    Defect {
        call: 3,
        number: 2,
        site: ("await DirWriteText.write(writer at joined)", 1093, 1135),
    },
    Defect {
        call: 4,
        number: 3,
        site: ("await DirReadText.read(reader at)", 1898, 1931),
    },
    Defect {
        call: 5,
        number: 3,
        site: ("await DirWriteText.write(directory copy final)", 2155, 2201),
    },
];

/// The driver of a world with the control `driver` of the harness: it writes
/// down what reaches it, and answers one call, named by its operation and its
/// number from one, with a value of another type once the action has run.
struct Faulty {
    world: WorldDriver,
    fault: Option<(&'static str, u64)>,
    calls: u64,
    log: Vec<String>,
}

impl Driver for Faulty {
    fn identity(&self, provider: Provider) -> Option<DriverIdentity> {
        self.world.identity(provider)
    }

    fn acquire(&mut self, provider: Provider, resource: &Resolved) -> Acquire {
        let acquired = self.world.acquire(provider, resource);
        let Acquire::Acquired(ResourceId(held)) = &acquired else {
            panic!("the world grants every leaf")
        };
        self.log.push(format!("acquire {} {held}", provider.atom()));
        acquired
    }

    fn release(&mut self, resource: ResourceId) -> Result<(), String> {
        self.log.push(format!("release {}", resource.0));
        self.world.release(resource)
    }

    fn call(
        &mut self,
        resource: ResourceId,
        action: &Action<'_>,
        gate: &mut dyn Gate,
    ) -> Completion {
        let mut completion = self.world.call(resource, action, gate);
        let symbol = action.op.symbol();
        let mut line = format!("call {symbol} {}", resource.0);
        if let Some((op, number)) = self.fault
            && op == symbol
        {
            self.calls += 1;
            if self.calls == number {
                let Completion::Completed {
                    reply: HostReply::Ok(value),
                    ..
                } = &mut completion
                else {
                    panic!("the world completes every call of the demo")
                };
                *value = match value {
                    HostOk::Void => HostOk::U64(0),
                    _ => HostOk::Void,
                };
                line.push_str(" wrongReply");
            }
        }
        self.log.push(line);
        completion
    }
}

/// What one run of the demo under a controlled driver left.
struct Driven {
    name: String,
    run: DecodedTargetRun,
    /// The ordinal and the operation of each dispatch of the entry.
    dispatches: Vec<(u64, &'static str)>,
    /// What reached the driver, in order.
    log: Vec<String>,
    /// The status of a process.
    status: Option<i32>,
}

fn dispatched(dispatches: &[Dispatch]) -> Vec<(u64, &'static str)> {
    dispatches
        .iter()
        .map(|dispatch| (dispatch.invocation, dispatch.op.symbol()))
        .collect()
}

/// `target` in this process under `fault`: on the interpreter, and on the
/// stepper at each quota.
fn driven_here(
    target: &PreparedTarget,
    world: &HostWorld,
    fault: Option<(&'static str, u64)>,
) -> Vec<Driven> {
    let output = |driver: &Faulty| streams(&driver.world);
    let faulty = || Faulty {
        world: WorldDriver::new(world),
        fault,
        calls: 0,
        log: Vec::new(),
    };
    let driven = |name: String,
                  outcome: &RunOutcome,
                  dispatches: &[Dispatch],
                  driver: Faulty| {
        let document = outcome.document();
        Driven {
            name,
            run: decode_target_run(None, document.as_bytes()).expect("a document"),
            dispatches: dispatched(dispatches),
            log: driver.log,
            status: None,
        }
    };
    let mut driver = faulty();
    let mut watched = Watched {
        entry: &mut target.interpreter(MemoryBudget::DEFAULT),
        dispatches: Vec::new(),
    };
    let outcome = target.run_with(&mut driver, &mut watched, output);
    let name = "the interpreter".to_owned();
    let mut runs = vec![driven(name, &outcome, &watched.dispatches, driver)];
    for &quota in Quota::ALL {
        let mut driver = faulty();
        let (outcome, dispatches) =
            run_stepper(target, &mut driver, quota, MemoryBudget::DEFAULT, output)
                .expect("the demo lowers");
        let name = format!("the stepper at {quota}");
        runs.push(driven(name, &outcome, &dispatches, driver));
    }
    runs
}

/// A process of `executable` at `quota` under the same `fault`, by the control
/// `driver` of the harness.
fn driven_process(
    executable: &Path,
    world: &[u8],
    quota: Quota,
    fault: Option<(&'static str, u64)>,
) -> Driven {
    let name = format!("the process at {quota}");
    let control = fault.map_or_else(
        || "driver=observed".to_owned(),
        |(op, number)| format!("driver=wrongReply:{op}:{number}"),
    );
    let ran = process::run(
        Command::new(executable).args([quota.as_str(), &control]),
        world,
        Limits::default(),
    )
    .unwrap_or_else(|error| panic!("{name}: {error}"));
    assert!(ran.stdout.is_whole() && ran.stderr.is_whole(), "{name}");
    let stderr = String::from_utf8(ran.stderr.bytes.clone()).expect("text");
    let Counted { entry, dispatches } =
        counters(&stderr).unwrap_or_else(|reason| panic!("{name}: {reason}\n{stderr}"));
    // The process ran at the quota it was given.
    let yields = entry.expect("the entry ran").yields;
    assert_eq!(yields > 0, quota == Quota::One, "{name}: {yields} yields");
    let mut lines = stderr.lines();
    let log = lines
        .next_back()
        .and_then(|line| line.strip_prefix("driver: [")?.strip_suffix(']'))
        .unwrap_or_else(|| panic!("{name}: no line of the driver\n{stderr}"));
    // The diagnostic of an ending that is no return, before the two lines of
    // the harness.
    let diagnostics = lines.filter(|line| !line.starts_with("counters: "));
    let codes: Vec<&str> = diagnostics
        .map(|line| line.split(' ').next().unwrap_or_default())
        .collect();
    let code = fault.map(|_| "@runtime.invalidHostValue");
    assert_eq!(codes, Vec::from_iter(code), "{name}\n{stderr}");
    Driven {
        name,
        run: decode_target_run(None, &ran.stdout.bytes).expect("a document"),
        dispatches: dispatched(&dispatches),
        log: log.split(", ").map(str::to_owned).collect(),
        status: Some(ran.exit_status().expect("the process exits")),
    }
}

/// What reaches the driver when the entry makes the first `calls` of
/// [`CALLS`], the last of them answered wrongly if `faulty`: each leaf acquired
/// in the startup order, and every grant released in the reverse of it.
fn driver_log(calls: usize, faulty: bool) -> Vec<String> {
    let directory = "acquire @host.fs.directory";
    let read = "call env.readArgs 1";
    let mut log = vec!["acquire @host.env.args 1".to_owned()];
    for resource in 2..=4 {
        log.extend([read.to_owned(), format!("{directory} {resource}")]);
    }
    let entry = CALLS[..calls].iter();
    log.extend(entry.map(|(_, op, resource)| format!("call {op} {resource}")));
    if faulty {
        log.last_mut().expect("a call").push_str(" wrongReply");
    }
    log.extend((1..=4).rev().map(|resource| format!("release {resource}")));
    log
}

/// Holds each of `runs` to `expected`, to one dispatch of each of the first
/// `calls` of [`CALLS`], to the log of the driver, and to `status`.
#[track_caller]
fn hold(
    runs: &[Driven],
    expected: &DecodedTargetRun,
    calls: usize,
    faulty: bool,
    status: i32,
) {
    let dispatches: Vec<_> =
        CALLS[..calls].iter().map(|call| (call.0, call.1)).collect();
    for ran in runs {
        let name = &ran.name;
        assert_eq!(&ran.run, expected, "{name}");
        assert_eq!(ran.dispatches, dispatches, "{name}");
        assert_eq!(ran.log, driver_log(calls, faulty), "{name}");
        assert!(ran.status.is_none_or(|ended| ended == status), "{name}");
    }
}

/// `docs/spec/06-runtime.md`, "Driver faults" and "Traps": a reply of the wrong
/// kind at one `await` of the demo is the defect trap `@runtime.invalidHostValue`
/// at that `await`, on the interpreter, on the stepper and in the linked process
/// of the host's target, at both quotas. It is an injected defect that no source
/// can cause, so it is no case of the corpus.
///
/// The faulty call has no event, and the events before it are those of the demo.
/// There is no application code. The call is dispatched once, and the four
/// grants are released in reverse. Under the same driver without the fault the
/// demo is its expectation.
#[test]
fn a_wrong_reply_in_the_demo_is_the_same_trap_on_every_executor() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let case = corpus_case(&corpus, GRANTED);
    let source = text(case, MAIN);
    assert_eq!(text(case, TICKS).matches("await").count(), 0);
    let demo = decode_target_run(None, expected_target_run(case).as_bytes()).unwrap();
    let native = native_target()
        .map_err(|reason| {
            not_run(
                "a_wrong_reply_in_the_demo_is_the_same_trap_on_every_executor",
                reason,
            );
        })
        .is_ok()
        .then(|| Native::new("demo-trap"));
    let executable = native
        .as_ref()
        .map(|native| submission::executable(native, case));
    let (target, bytes) = (prepared(case), case.read_bytes("world.vibon").unwrap());
    let world = world(case);
    let runs = |fault| {
        let mut runs = driven_here(&target, &world, fault);
        if let Some(executable) = &executable {
            for &quota in Quota::ALL {
                runs.push(driven_process(executable, &bytes, quota, fault));
            }
        }
        assert_eq!(runs.len(), if executable.is_some() { 5 } else { 3 });
        runs
    };

    hold(&runs(None), &demo, CALLS.len(), false, 0);

    for Defect { call, number, site } in DEFECTS {
        let (site, start, end) = site;
        let span = usize::try_from(start).unwrap()..usize::try_from(end).unwrap();
        assert_eq!(&source[span], site, "the span is the one of the await");
        let op = CALLS[call].1;
        let same = CALLS[..=call].iter().filter(|other| other.1 == op).count();
        assert_eq!(same as u64, number, "{op}");

        let mut expected = demo.clone();
        expected.result = "@command.trap".to_owned();
        expected.application_code = None;
        expected.trap = Some(DecodedTrap {
            trap_code: "@runtime.invalidHostValue".to_owned(),
            origin: Some(DecodedOrigin {
                source_id: MAIN.to_owned(),
                start,
                end,
            }),
        });
        expected.audit_trace.events.truncate(STARTUP_EVENTS + call);
        assert_eq!(performed(&expected.audit_trace.events).len(), call);

        let runs = runs(Some((op, number)));
        hold(&runs, &expected, call + 1, true, DEFECT_STATUS);
        for ran in &runs {
            uncaptured(&format!(
                "demo trap: {op} {number}: {}: {start}..{end}, status {:?}",
                ran.name, ran.status
            ));
        }
    }
}
