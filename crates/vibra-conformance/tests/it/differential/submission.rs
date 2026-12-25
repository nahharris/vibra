//! No host operation is submitted twice: the dispatches recorded between each
//! entry and the broker, the state of the broker at every yield, and a read
//! refused for room.
//!
//! [`Watched`] records every dispatch of an entry: in this process for the
//! interpreter and the stepper, and inside the harness executable for generated
//! code, which writes the list on its line of counters. A run's list is held to
//! the host events of the entry in the run's own trace. Two executors are
//! compared on the operation and the ordinal of each dispatch and never on its
//! room, which each measures of its own memory.

use std::cell::{Cell as Flag, RefCell};
use std::convert::Infallible;

use vibra_conformance::differential::{Counted, EntryCounters, counters};
use vibra_conformance::process::{self, Limits};
use vibra_exec::{FuncId, Program, verified};
use vibra_host::launch::Watched;
use vibra_host::trace::Phase;
use vibra_ir::SourceOrigin;
use vibra_ir::authority::{
    Entered, Entry, GrantLimits, GrantToken, HostArgument, HostCompletion, HostContext,
    HostFault, HostRequest, Issued, NarrowRequest, Narrowed, Receipt,
};
use vibra_ir::external::host::{HostOp, TestWorldOp};
use vibra_lower::lower_with_leaves;
use vibra_nexus::entry::Run;
use vibra_nexus::{Code, Context, Step, UNBOUNDED};
use vibra_nexus_eval::Evaluator;

use super::*;

const READS_TWICE: &str = "V2-RUNTIME-slice-reads-twice";
const LIMIT_EXACT: &str = "V2-RUNTIME-slice-limit-exact";
const MAIN: &str = "src/app/main.vib";

/// What a dispatch is across executors: its operation and its ordinal.
type Submission = (HostOp, u64);

/// The two reads of a program that awaits its plan twice. The startup read is
/// invocation 1 and the entry 2. Each awaited plan takes the next ordinal, and
/// its read the one after.
const BOTH_READS: [Submission; 2] = [(HostOp::FsReadText, 4), (HostOp::FsReadText, 6)];

// --- One run and its list --------------------------------------------------

/// What one run left for the rows of this module.
struct Ran {
    /// The case, the executor, and the quota.
    name: String,
    document: String,
    dispatches: Vec<Dispatch>,
    /// What the harness counted, for a process whose entry ran.
    counters: Option<EntryCounters>,
}

impl Ran {
    fn submissions(&self) -> Vec<Submission> {
        self.dispatches
            .iter()
            .map(|dispatch| (dispatch.op, dispatch.invocation))
            .collect()
    }

    fn rooms(&self) -> Vec<u64> {
        self.dispatches
            .iter()
            .map(|dispatch| dispatch.room)
            .collect()
    }
}

/// The host events of the entry in `events`, as submissions.
fn submitted(events: &[Event]) -> Vec<Submission> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Host(host) if host.phase == Phase::Entry => {
                Some((host.op, host.invocation))
            }
            _ => None,
        })
        .collect()
}

/// The host events of the entry in the trace of `document`.
fn submitted_in(document: &str) -> Vec<Submission> {
    let run = decode_target_run(None, document.as_bytes()).expect("a document");
    submitted(&run.audit_trace.events)
}

/// Holds the list of `ran` to one dispatch for each ordinal, and to the host
/// events of the entry in its own trace together with `refused`, the dispatches
/// the broker refused and gave no event.
fn submitted_once(ran: &Ran, refused: &[Submission]) -> Result<(), String> {
    let list = ran.submissions();
    for (_, ordinal) in &list {
        let count = list.iter().filter(|(_, other)| other == ordinal).count();
        if count > 1 {
            return Err(format!(
                "{}: {count} dispatches for invocation {ordinal}",
                ran.name
            ));
        }
    }
    let mut completed = list;
    for refusal in refused {
        let index = completed
            .iter()
            .position(|submission| submission == refusal)
            .ok_or_else(|| format!("{}: no dispatch of {refusal:?}", ran.name))?;
        completed.remove(index);
    }
    let events = submitted_in(&ran.document);
    if completed != events {
        return Err(format!(
            "{}: dispatched {completed:?}, and the trace has {events:?}",
            ran.name
        ));
    }
    Ok(())
}

/// Compares the lists of two executors, whose rooms are no part of it.
fn same_submissions(left: &Ran, right: &Ran) -> Result<(), String> {
    let (one, other) = (left.submissions(), right.submissions());
    if one == other {
        return Ok(());
    }
    Err(format!(
        "{} submits {one:?}, and {} submits {other:?}",
        left.name, right.name
    ))
}

/// `target` in a fresh copy of `world` on the interpreter under `limit`.
fn interpreted(
    name: &str,
    target: &PreparedTarget,
    world: &HostWorld,
    limit: u64,
) -> Ran {
    let mut watched = Watched {
        entry: &mut target.interpreter(MemoryBudget::new(limit)),
        dispatches: Vec::new(),
    };
    let outcome = target.run_with(&mut WorldDriver::new(world), &mut watched, streams);
    Ran {
        name: format!("{name} on the interpreter"),
        document: outcome.document(),
        dispatches: watched.dispatches,
        counters: None,
    }
}

/// `target` in a fresh copy of `world` on the stepper under `limit`.
fn stepped(
    name: &str,
    target: &PreparedTarget,
    world: &HostWorld,
    quota: Quota,
    limit: u64,
) -> Ran {
    let (outcome, dispatches) = run_stepper(
        target,
        &mut WorldDriver::new(world),
        quota,
        MemoryBudget::new(limit),
        streams,
    )
    .expect("the program lowers");
    Ran {
        name: format!("{name} on the stepper at {quota}"),
        document: outcome.document(),
        dispatches,
        counters: None,
    }
}

// --- The harness executable ------------------------------------------------

/// The executable built of `case`, which is built if it was not yet.
pub(super) fn executable(native: &Native, case: &Case) -> PathBuf {
    native.ran(case, Quota::Unbounded);
    let suffix = format!("-{}", case.manifest().id);
    let built: Vec<PathBuf> = std::fs::read_dir(&native.directory)
        .expect("the directory of the executables")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(&suffix))
        })
        .collect();
    let [directory] = built.as_slice() else {
        panic!("one build of the case: {built:?}")
    };
    directory.join("program.exe")
}

/// One process of `executable`, whose standard input is the file `world`, and
/// the status it ended with. Without `limit` it runs under its own.
fn process(
    name: &str,
    executable: &Path,
    world: &Path,
    quota: Quota,
    limit: Option<u64>,
) -> (Ran, i32) {
    let name = format!("{name} on the executable at {quota}");
    let world = std::fs::read(world).expect("the world reads");
    let ran = process::run(
        Command::new(executable)
            .arg(quota.as_str())
            .args(limit.map(|limit| limit.to_string())),
        &world,
        Limits::default(),
    )
    .unwrap_or_else(|error| panic!("{name}: {error}"));
    assert!(ran.stdout.is_whole() && ran.stderr.is_whole(), "{name}");
    let stderr =
        String::from_utf8(ran.stderr.bytes).expect("the standard error is text");
    let stdout = String::from_utf8(ran.stdout.bytes).expect("the document is text");
    let document = stdout
        .strip_suffix('\n')
        .filter(|document| !document.contains('\n') && !document.is_empty())
        .unwrap_or_else(|| panic!("{name}: no document of one line:\n{stdout}{stderr}"))
        .to_owned();
    let Counted { entry, dispatches } =
        counters(&stderr).unwrap_or_else(|reason| panic!("{name}: {reason}\n{stderr}"));
    // The quota the process was given is the one it ran at: a host transfer is a
    // checkpoint, so an entry that dispatched at a quota of one has yielded.
    let yields = entry.as_ref().map(|entry| entry.yields);
    match quota {
        Quota::Unbounded => assert_eq!(yields.unwrap_or(0), 0, "{name}"),
        Quota::One => assert!(
            dispatches.is_empty() || yields.is_some_and(|yields| yields > 0),
            "{name}: {yields:?} yields"
        ),
    }
    (
        Ran {
            name,
            document,
            dispatches,
            counters: entry,
        },
        ran.status.code().expect("a status"),
    )
}

/// A line of counters that is absent, doubled, or cut is no empty list.
#[test]
fn a_malformed_line_of_counters_is_no_list() {
    let line = "counters: yields 3, charged 5, peak frames 2, tail transfers 1, \
                peak live 9, live 8; routines: [nexus_call 4, nexus_ret 7]; \
                dispatches: [fs.readText 4 100, fs.readText 6 90]";
    let read = |invocation, room| Dispatch {
        op: HostOp::FsReadText,
        invocation,
        room,
    };
    assert_eq!(
        counters(&format!("a diagnostic\n{line}\n")),
        Ok(Counted {
            entry: Some(EntryCounters {
                yields: 3,
                charged: 5,
                peak_frames: 2,
                tail_transfers: 1,
                peak_live: 9,
                live: 8,
                routines: [("nexus_call".to_owned(), 4), ("nexus_ret".to_owned(), 7)]
                    .into(),
            }),
            dispatches: vec![read(4, 100), read(6, 90)],
        })
    );
    let none = Counted {
        entry: None,
        dispatches: Vec::new(),
    };
    for end in ["\n", "\r\n"] {
        let line = "counters: the entry did not run; routines: []; dispatches: []";
        assert_eq!(counters(&format!("{line}{end}")), Ok(none.clone()));
    }
    // A line the process did not end is an incomplete frame, however whole its
    // text looks.
    let cut = counters(&format!("a diagnostic\n{line}"));
    assert!(cut.is_err_and(|reason| reason.contains("is cut")));
    for malformed in [
        String::new(),
        line.to_owned(),
        format!("{line}\n{line}\n"),
        format!("{}\n", line.replace(']', "")),
        format!("{}\n", line.replace(" 90", "")),
        format!("{}\n", line.replace("fs.readText 6", "fs.readNothing 6")),
        format!("{}\n", line.replace("yields 3", "yields")),
        format!("{}\n", line.replace(" charged 5,", "")),
        format!("{}\n", line.replace("live 8", "live 8, live 8")),
        format!(
            "{}\n",
            line.replace(" routines: [nexus_call 4, nexus_ret 7];", "")
        ),
        format!("{}\n", line.replace("nexus_call 4", "nexus_call 0")),
        format!("{}\n", line.replace("nexus_call", "nexus_ret")),
        format!("{}\n", line.replace("nexus_call", "call")),
    ] {
        assert!(counters(&malformed).is_err(), "{malformed}");
    }
}

/// 07 Differential execution: "Every stepper and native case runs with an
/// unbounded scheduler quota and with a quota of one." A process that ran at
/// another quota than the one it was asked for leaves the same document, and is
/// a failure that names the quota: the executable of a case behind a script
/// that always gives it one quota. So is a process whose line of counters
/// is absent or malformed, since nothing then says at which quota it ran.
#[test]
fn a_native_run_is_held_to_its_quota() {
    if let Err(reason) = native_target() {
        return not_run("a_native_run_is_held_to_its_quota", reason);
    }
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let case = corpus_case(&corpus, READS_TWICE);
    let world = case.read_bytes("world.vibon").expect("the world");
    let judged = |program: &Path| {
        judge(case, Executor::Native, |_, _, quota| {
            run_native(program, &world, quota, DEFAULT_DEADLINE)
                .map(|observation| Observed::Observation(Box::new(observation)))
        })
    };
    let failed = |program: &Path, quota: Quota, reason: &str| {
        let Judged::Failed(failure) = judged(program) else {
            panic!("no failure for `{reason}`")
        };
        assert_eq!(failure.quota, quota, "{failure}");
        assert!(failure.reason.contains(reason), "{reason}: {failure}");
    };

    let native = Native::new("held-to-quota");
    let executable = executable(&native, case);
    let directory = scratch_directory("held-to-quota-stand-in");
    let given = |argument: Option<&str>| {
        let [command, shell] = match argument {
            Some(quota) => [quota, quota],
            None => ["%1", "\"$1\""],
        };
        let executable = executable.to_str().expect("a UTF-8 path");
        let command =
            format!("@\"{executable}\" {command}\r\n@exit /b %errorlevel%\r\n");
        let shell = format!("exec {} {shell}\n", quoted(executable));
        script(&directory, "given", &command, &shell)
    };
    assert_eq!(judged(&given(None)), Judged::Matched);
    let never = "it did not run at the quota `one`";
    let yields = "it did not run at the quota `unbounded`";
    failed(&given(Some("unbounded")), Quota::One, never);
    failed(&given(Some("one")), Quota::Unbounded, yields);

    let document = observed_on_stepper(case, Quota::Unbounded).document;
    let output = format!("{}\n", document.expect("a document"));
    let stand_in = |errors| stand_in(&directory, &output, errors, 0);
    let [unbounded, one] = COUNTED;
    let twice = format!("{unbounded}{unbounded}");
    let cut = unbounded.replace(']', "");
    assert_eq!(judged(&stand_in([unbounded, one])), Judged::Matched);
    for (errors, quota, reason) in [
        (["", one], Quota::Unbounded, "0 lines of counters"),
        ([unbounded, ""], Quota::One, "0 lines of counters"),
        ([&twice, one], Quota::Unbounded, "2 lines of counters"),
        ([&cut, one], Quota::Unbounded, "counters is malformed"),
        ([unbounded, unbounded], Quota::One, never),
        ([one, one], Quota::Unbounded, yields),
    ] {
        failed(&stand_in(errors), quota, reason);
    }
    // An entry that dispatched nothing may have reached no checkpoint.
    let idle = "counters: yields 0, charged 0, peak frames 1, tail transfers 0, \
                peak live 9, live 0; routines: [nexus_ret 1]; dispatches: []\n";
    let unentered = "counters: the entry did not run; routines: []; dispatches: []\n";
    for errors in [[idle, idle], [unentered, unentered]] {
        assert_eq!(judged(&stand_in(errors)), Judged::Matched, "{errors:?}");
    }
    // One that held a second frame or made a tail transfer has passed one.
    let second_frame = idle.replace("peak frames 1", "peak frames 2");
    let transferred = idle.replace("tail transfers 0", "tail transfers 1");
    for passed in [&second_frame, &transferred] {
        failed(&stand_in([idle, passed]), Quota::One, never);
    }
    std::fs::remove_dir_all(&directory).expect("the stand-ins are removed");
}

// --- The stepper with the broker in reach ----------------------------------

/// How a copy of the stepper's context departs from it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Departure {
    /// It does not.
    Faithful,
    /// It dispatches the request of this invocation again in the step that
    /// resumes after it, and drops the answer.
    DispatchesAgain(u64),
    /// It commits a receipt in the step after the one that advanced.
    CommitsLate,
}

/// A request, owned.
struct Asked {
    op: HostOp,
    grant: GrantToken,
    path: Vec<String>,
    invocation: u64,
    parent: Option<u64>,
    origin: Option<SourceOrigin>,
    room: u64,
}

/// The host context of a run, which the run reaches inside a step and the test
/// between two steps.
struct Shared<'h> {
    host: RefCell<&'h mut dyn HostContext>,
    copy: Departure,
    asked: RefCell<Option<Asked>>,
    answer: RefCell<Option<HostCompletion>>,
    receipt: RefCell<Option<Receipt>>,
}

impl Shared<'_> {
    /// Whether the broker holds an event whose receipt is not committed. It
    /// refuses to narrow any grant while it does, and a narrowing is neither a
    /// dispatch nor an event.
    fn pending(&self, grant: GrantToken) -> bool {
        let narrowed = self.host.borrow_mut().narrow(NarrowRequest::Limit {
            grant,
            limits: GrantLimits::default(),
        });
        match narrowed {
            Ok(Narrowed::Grant(_)) => false,
            Err(HostFault::InvalidHostValue(reason))
                if reason == "the event of the previous call is not committed" =>
            {
                true
            }
            other => panic!("the broker answers neither: {other:?}"),
        }
    }

    /// What the copy does when a step is resumed.
    fn resume(&self) {
        if let Some(asked) = self.asked.take() {
            let answer = self.host.borrow_mut().host(HostRequest {
                op: asked.op,
                grant: asked.grant,
                arguments: &[HostArgument::Path(&asked.path)],
                invocation: asked.invocation,
                parent: asked.parent,
                origin: asked.origin.as_ref(),
                room: asked.room,
            });
            let answer = answer.expect("the broker answers the second call");
            assert!(self.answer.replace(Some(answer)).is_none());
        }
        if let Some(receipt) = self.receipt.take() {
            let committed = self.host.borrow_mut().commit(receipt);
            committed.expect("the receipt is the pending one");
        }
    }
}

impl HostContext for &Shared<'_> {
    fn host(&mut self, request: HostRequest<'_>) -> Result<HostCompletion, HostFault> {
        if self.copy == Departure::DispatchesAgain(request.invocation) {
            let [HostArgument::Path(path)] = request.arguments else {
                panic!("the reads of the slice take a path")
            };
            self.asked.replace(Some(Asked {
                op: request.op,
                grant: request.grant,
                path: path.to_vec(),
                invocation: request.invocation,
                parent: request.parent,
                origin: request.origin.cloned(),
                room: request.room,
            }));
        }
        self.host.borrow_mut().host(request)
    }

    fn commit(&mut self, receipt: Receipt) -> Result<(), HostFault> {
        if self.copy == Departure::CommitsLate {
            self.receipt.replace(Some(receipt));
            return Ok(());
        }
        self.host.borrow_mut().commit(receipt)
    }

    fn narrow(&mut self, request: NarrowRequest<'_>) -> Result<Narrowed, HostFault> {
        self.host.borrow_mut().narrow(request)
    }

    fn test_world(
        &mut self,
        op: TestWorldOp,
        world: GrantToken,
        arguments: &[vibra_ir::Value],
        invocation: u64,
    ) -> Result<Issued, HostFault> {
        self.host
            .borrow_mut()
            .test_world(op, world, arguments, invocation)
    }
}

/// The checkpoint transfer that ended a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Transfer {
    Call,
    TailCall,
    Return,
    Host,
    Global,
    Await,
    TailAwait,
}

/// The parts of a context a transfer moves.
#[derive(Clone, Copy)]
struct Frames {
    depth: usize,
    tails: u64,
    ordinal: u64,
}

impl Frames {
    fn of(ctx: &Context<'_>) -> Self {
        Self {
            depth: ctx.depth(),
            tails: ctx.stats().tail_transfers,
            ordinal: ctx.last_invocation(),
        }
    }
}

/// The transfer of the step that took `before` to the state of `ctx`. An await
/// takes an ordinal, a tail transfer is counted, a call adds a frame, a return
/// removes one, and a host transfer does none of it. A module value is
/// initialized by a frame of one of `globals`.
fn transfer(before: Frames, ctx: &mut Context<'_>, globals: &[FuncId]) -> Transfer {
    let after = Frames::of(ctx);
    match (after.ordinal > before.ordinal, after.tails > before.tails) {
        (true, true) => Transfer::TailAwait,
        (true, false) => Transfer::Await,
        (false, true) => Transfer::TailCall,
        (false, false) if after.depth < before.depth => Transfer::Return,
        (false, false) if after.depth == before.depth => Transfer::Host,
        (false, false) => {
            let callee = FuncId(ctx.function().expect("a frame"));
            if globals.contains(&callee) {
                Transfer::Global
            } else {
                Transfer::Call
            }
        }
    }
}

/// One yield of a run, as the test finds the broker before it resumes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Yield {
    /// The steps executed before it.
    steps: usize,
    after: Transfer,
    pending: bool,
}

/// The stepper, stopped by the test at each yield before it is resumed.
struct Resumed<'r, 'h> {
    code: &'r dyn Code,
    globals: &'r [FuncId],
    shared: &'r Shared<'h>,
    grant: GrantToken,
    stop: Option<usize>,
    last: Flag<Option<Transfer>>,
    steps: Flag<usize>,
    yields: RefCell<Vec<Yield>>,
    /// The units charged when each step ended.
    charged: RefCell<Vec<u64>>,
}

impl Code for Resumed<'_, '_> {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        let mut yields = self.yields.borrow_mut();
        if ctx.stats().yields > yields.len() as u64 {
            yields.push(Yield {
                steps: self.steps.get(),
                after: self.last.get().expect("a yield follows a step"),
                pending: self.shared.pending(self.grant),
            });
            if self.stop == Some(yields.len()) {
                // An ending that runs nothing more. What the run left is read
                // where it is stopped, and the ending is not.
                return Step::Exhausted;
            }
            self.shared.resume();
        }
        let before = Frames::of(ctx);
        let step = self.code.step(ctx);
        self.steps.set(self.steps.get() + 1);
        self.charged.borrow_mut().push(ctx.stats().charged);
        if step == Step::Continue {
            self.last.set(Some(transfer(before, ctx, self.globals)));
        }
        step
    }
}

/// What the entry of [`Stepwise`] left.
#[derive(Default)]
struct Left {
    steps: usize,
    yields: Vec<Yield>,
    charged: Vec<u64>,
    answer: Option<HostCompletion>,
}

/// The entry of a run on the stepper, one step at a time.
struct Stepwise<'p> {
    run: Run<'p>,
    globals: &'p [FuncId],
    copy: Departure,
    stop: Option<usize>,
    left: Option<Left>,
}

impl Entry for Stepwise<'_> {
    type Other = Infallible;

    fn enter(
        &mut self,
        bindings: &[(String, Option<GrantToken>)],
        first_invocation: u64,
        host: &mut dyn HostContext,
    ) -> Result<Entered, Self::Other> {
        let shared = Shared {
            host: RefCell::new(host),
            copy: self.copy,
            asked: RefCell::new(None),
            answer: RefCell::new(None),
            receipt: RefCell::new(None),
        };
        let code = Resumed {
            code: self.run.code,
            globals: self.globals,
            shared: &shared,
            grant: bindings
                .iter()
                .find_map(|(_, token)| *token)
                .expect("a bound leaf"),
            stop: self.stop,
            last: Flag::new(None),
            steps: Flag::new(0),
            yields: RefCell::new(Vec::new()),
            charged: RefCell::new(Vec::new()),
        };
        let mut run = Run {
            code: &code,
            ..self.run
        };
        let ended = run.enter(bindings, first_invocation, &mut &shared);
        self.left = Some(Left {
            steps: code.steps.get(),
            yields: code.yields.take(),
            charged: code.charged.take(),
            answer: shared.answer.take(),
        });
        ended
    }
}

/// What a run one step at a time left.
struct Steps {
    ran: Ran,
    /// The host events of the entry the broker had recorded when the run ended
    /// or was stopped.
    events: Vec<Submission>,
    /// The steps executed, and zero for an entry that was not entered.
    steps: usize,
    yields: Vec<Yield>,
    /// The units charged when each step ended.
    charged: Vec<u64>,
    /// The answer to the second call of [`Departure::DispatchesAgain`].
    answer: Option<HostCompletion>,
}

/// The lowered program of `target`.
fn lowered(target: &PreparedTarget) -> Program {
    let leaves: Vec<&str> = target
        .shape
        .leaves
        .iter()
        .map(|leaf| leaf.name.as_str())
        .collect();
    lower_with_leaves(&target.program, &leaves).expect("the program lowers")
}

/// Runs `target` in a fresh copy of `world` on `copy` of the stepper, `quota`
/// checkpoints at a time, to its end or to its yield number `stop`.
fn stepwise(
    target: &PreparedTarget,
    world: &HostWorld,
    quota: u64,
    copy: Departure,
    stop: Option<usize>,
) -> Steps {
    let program = lowered(target);
    let code = Evaluator::from_verified(verified(&program).expect("it verifies"))
        .expect("the stepper has every kind of it");
    let params = code.entry_params();
    let mut entry = Stepwise {
        run: code.entry(&params, quota, MemoryBudget::DEFAULT.bytes),
        globals: &program.globals,
        copy,
        stop,
        left: None,
    };
    let mut watched = Watched {
        entry: &mut entry,
        dispatches: Vec::new(),
    };
    let outcome = target.run_with(&mut WorldDriver::new(world), &mut watched, streams);
    let dispatches = watched.dispatches;
    let Left {
        steps,
        yields,
        charged,
        answer,
    } = entry.left.unwrap_or_default();
    Steps {
        ran: Ran {
            name: "the stepper one step at a time".to_owned(),
            document: outcome.document(),
            dispatches,
            counters: None,
        },
        events: submitted(&outcome.trace.events),
        steps,
        yields,
        charged,
        answer,
    }
}

// --- The rows --------------------------------------------------------------

/// `ATK-native-submit-once-quota-one`: each case of the slice on the
/// interpreter, on the stepper at each quota, and in the harness executable at
/// each quota. No ordinal has two dispatches, each list is the entry's host
/// events of its own trace, and the lists of a case are equal. Two copies of the
/// stepper's context that dispatch again when a step is resumed leave the
/// document of the expectation, and fail on their list.
#[test]
fn atk_native_submit_once_quota_one() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let native = native_target()
        .map_err(|reason| not_run("atk_native_submit_once_quota_one", reason))
        .is_ok()
        .then(|| Native::new("submit-once"));
    let limit = MemoryBudget::DEFAULT.bytes;
    let mut total = 0;
    let mut cases = slice_cases(&corpus);
    // Count actual broker dispatches for the callee and each interleaved
    // operand independently of the four writes in the expected trace.
    cases.push(corpus_case(&corpus, "V2-SRC-CALLS-indirect-order"));
    cases.push(corpus_case(&corpus, "V2-RUNTIME-clock-random"));
    for case in cases {
        let id = &case.manifest().id;
        let (target, world) = (prepared(case), world(case));
        let mut runs = vec![interpreted(id, &target, &world, limit)];
        for &quota in Quota::ALL {
            runs.push(stepped(id, &target, &world, quota, limit));
        }
        if let Some(native) = &native {
            let executable = executable(native, case);
            let path = case.manifest().inputs.host_world.as_deref();
            let world = case.directory().join(path.expect("a world"));
            for &quota in Quota::ALL {
                runs.push(process(id, &executable, &world, quota, None).0);
            }
        }

        let expected = expected_target_run(case);
        let events = submitted_in(&expected);
        for ran in &runs {
            uncaptured(&format!("submissions: {}: {:?}", ran.name, ran.dispatches));
            // The broker refuses no dispatch of these cases.
            assert_eq!(submitted_once(ran, &[]), Ok(()));
            assert_eq!(same_submissions(&runs[0], ran), Ok(()));
            assert_eq!(compare(&expected, &ran.document), Ok(None), "{}", ran.name);
            assert_eq!(ran.submissions(), events, "{}", ran.name);
        }
        assert_eq!(runs.len(), if native.is_some() { 5 } else { 3 });
        // The interpreter and the stepper measure different memory. That is no
        // difference of their lists.
        for (one, other) in runs[0].rooms().iter().zip(runs[1].rooms()) {
            assert_ne!(*one, other, "{id}: equal rooms show nothing");
        }
        total += events.len();
    }
    assert!(total > 0, "no case reads");

    // The exact limit of the one case is used up, so the broker refuses the
    // second call. In the other it completes, and its event is never committed.
    for (id, refused) in [(LIMIT_EXACT, true), (READS_TWICE, false)] {
        let case = corpus_case(&corpus, id);
        let (target, world) = (prepared(case), world(case));
        let [_, last] = BOTH_READS;
        let copy =
            stepwise(&target, &world, 1, Departure::DispatchesAgain(last.1), None);
        let expected = expected_target_run(case);
        assert_eq!(compare(&expected, &copy.ran.document), Ok(None), "{id}");
        let answer = copy.answer.expect("a second call");
        assert_eq!(answer.receipt.is_none(), refused, "{id}");
        match answer.reply {
            HostReply::Err(error) if refused => {
                assert_eq!(error.case(), "limitExceeded", "{id}");
            }
            reply => assert_eq!(reply, HostReply::Ok(HostOk::Text("hello".to_owned()))),
        }
        assert_eq!(
            copy.ran.submissions(),
            [BOTH_READS[0], last, last],
            "{id}: the list holds both calls"
        );
        let twice = submitted_once(&copy.ran, &[]).expect_err("two dispatches");
        assert!(twice.ends_with("2 dispatches for invocation 6"), "{twice}");
        // Naming the second call as a refusal does not excuse it.
        assert!(submitted_once(&copy.ran, &[last]).is_err());
        let faithful = stepped(id, &target, &world, Quota::One, limit);
        assert!(same_submissions(&faithful, &copy.ran).is_err());
    }
}

/// 06 "Host calls": a call the policy refuses reaches no driver and has no
/// event. Its dispatch is in the list like any other.
#[test]
fn a_refused_dispatch_is_in_the_list() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let case = corpus_case(&corpus, READS_TWICE);
    let world = world(case);
    // The policy of the leaf admits names that end in `.txt`.
    let source = case.read_file(&format!("tree/{MAIN}")).expect("the source");
    let edited = source.replace("[\"a.txt\"]", "[\"a.bin\"]");
    assert_ne!(edited, source);
    let edited = snapshot(case).with_module_bytes(MAIN, edited.as_bytes());
    let target = target_of(&edited.expect("the module"));
    let limit = MemoryBudget::DEFAULT.bytes;
    let mut runs = vec![interpreted("a.bin", &target, &world, limit)];
    for &quota in Quota::ALL {
        runs.push(stepped("a.bin", &target, &world, quota, limit));
    }
    let [first, _] = BOTH_READS;
    for ran in &runs {
        let run = decode_target_run(None, ran.document.as_bytes()).expect("a document");
        assert_eq!(run.application_code, Some(3), "{}", ran.name);
        assert_eq!(submitted_in(&ran.document), [], "{}", ran.name);
        assert_eq!(ran.submissions(), [first], "{}", ran.name);
        assert_eq!(submitted_once(ran, &[first]), Ok(()));
        assert!(submitted_once(ran, &[]).is_err(), "{}", ran.name);
        assert_eq!(same_submissions(&runs[0], ran), Ok(()));
    }
}

/// Holds every yield of a run to a broker with no receipt pending, and to as
/// many dispatches as events the broker had recorded there.
///
/// The launch sequence owns the broker, and the list can be read when the entry
/// has ended. So the run is also stopped at each of its yields in turn: the run
/// stopped at one yield is the same run resumed after the one before it.
fn nothing_is_pending_at_a_yield(
    target: &PreparedTarget,
    world: &HostWorld,
    copy: Departure,
) -> Result<Steps, String> {
    let whole = stepwise(target, world, 1, copy, None);
    if let Some(index) = whole.yields.iter().position(|reached| reached.pending) {
        let after = whole.yields[index].after;
        return Err(format!(
            "a receipt is pending at yield {}, after {after:?}",
            index + 1
        ));
    }
    for stop in 1..=whole.yields.len() {
        let there = stepwise(target, world, 1, copy, Some(stop));
        assert_eq!(there.yields, whole.yields[..stop], "the run is repeatable");
        let (dispatches, events) = (there.ran.submissions(), there.events);
        if dispatches != events {
            return Err(format!(
                "at yield {stop} dispatched {dispatches:?}, and recorded {events:?}"
            ));
        }
        assert!(whole.events.starts_with(&events), "a prefix of the run");
    }
    Ok(whole)
}

/// `ATK-native-yield-every-checkpoint`: the stepper one step at a time. At every
/// yield no receipt is pending, and there were as many dispatches as committed
/// host events of the entry. The yields come after every kind of transfer. A
/// copy of the context that commits a receipt only when the next step is
/// resumed leaves the document of the expectation, and fails.
#[test]
fn atk_native_yield_every_checkpoint() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let mut reached = std::collections::BTreeSet::new();
    for case in slice_cases(&corpus) {
        let id = &case.manifest().id;
        let (target, world) = (prepared(case), world(case));
        let whole = nothing_is_pending_at_a_yield(&target, &world, Departure::Faithful)
            .unwrap_or_else(|reason| panic!("{id}: {reason}"));
        let expected = expected_target_run(case);
        assert_eq!(
            compare(&expected, &whole.ran.document),
            Ok(None),
            "{id}: the run resumed at every yield"
        );
        // One step for each yield and the one that ends the run.
        assert_eq!(
            whole.steps,
            whole.yields.len() + usize::from(whole.steps > 0)
        );
        let after: Vec<Transfer> =
            whole.yields.iter().map(|reached| reached.after).collect();
        uncaptured(&format!("yields: {id}: {} {after:?}", after.len()));
        if id == READS_TWICE {
            let hosts = after.iter().filter(|after| **after == Transfer::Host);
            assert_eq!(hosts.count(), BOTH_READS.len(), "{id}: {after:?}");
        }
        reached.extend(after);
    }
    for transfer in [
        Transfer::Call,
        Transfer::TailCall,
        Transfer::Return,
        Transfer::Host,
        Transfer::Await,
        Transfer::TailAwait,
    ] {
        assert!(reached.contains(&transfer), "{transfer:?}: {reached:?}");
    }

    let case = corpus_case(&corpus, READS_TWICE);
    let (target, world) = (prepared(case), world(case));
    let late = stepwise(&target, &world, 1, Departure::CommitsLate, None);
    let expected = expected_target_run(case);
    assert_eq!(compare(&expected, &late.ran.document), Ok(None));
    for reached in &late.yields {
        assert_eq!(reached.pending, reached.after == Transfer::Host);
    }
    let Err(reason) =
        nothing_is_pending_at_a_yield(&target, &world, Departure::CommitsLate)
    else {
        panic!("the pending receipt is not seen")
    };
    assert!(reason.ends_with("after Host"), "{reason}");
    // The count sees it too, at that yield and at no other.
    for stop in 1..=late.yields.len() {
        let there = stepwise(&target, &world, 1, Departure::CommitsLate, Some(stop));
        assert_eq!(
            there.ran.dispatches.len() - there.events.len(),
            usize::from(late.yields[stop - 1].pending)
        );
    }
}

/// The case whose leaf allows exactly as many invocations as the program
/// awaits, on the linked executable at both quotas: both reads succeed. The
/// broker of the process would have refused a duplicate.
#[test]
fn the_exact_limit_on_the_executable() {
    if let Err(reason) = native_target() {
        return not_run("the_exact_limit_on_the_executable", reason);
    }
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let case = corpus_case(&corpus, LIMIT_EXACT);
    let expected = expected_target_run(case);
    assert!(expected.contains("limits: {invocations: 2u64}"));
    let native = Native::new("exact-limit");
    let executable = executable(&native, case);
    let world = case.directory().join("world.vibon");
    for &quota in Quota::ALL {
        let (ran, status) = process(LIMIT_EXACT, &executable, &world, quota, None);
        assert_eq!(status, 0, "{}", ran.name);
        assert_eq!(compare(&expected, &ran.document), Ok(None), "{}", ran.name);
        assert_eq!(ran.submissions(), BOTH_READS, "{}", ran.name);
        assert_eq!(submitted_in(&ran.document), BOTH_READS, "{}", ran.name);
    }
}

/// The limit of the three executors in the row of memory exhaustion: startup
/// and both reads of the small file fit in it.
const LIMIT: u64 = 64 * 1024;

/// The bytes of the large file.
const LARGE: u64 = 16 * LIMIT;

/// What a run of the fixture observes when the read is refused for room. No
/// executor wrote it.
const EXHAUSTED: &str = include_str!("exhausted.vibon");

/// Holds `ran` to a read refused for room: the expectation of that ending, and
/// one dispatch whose room is below the size of the file.
fn refused_for_room(ran: &Ran) -> Result<(), String> {
    if let Some(difference) = compare(EXHAUSTED, &ran.document)? {
        return Err(format!("{}: {difference}", ran.name));
    }
    let [dispatch] = ran.dispatches.as_slice() else {
        return Err(format!("{}: {} dispatches", ran.name, ran.dispatches.len()));
    };
    if (dispatch.op, dispatch.invocation) != BOTH_READS[0] || dispatch.room >= LARGE {
        return Err(format!("{}: {dispatch:?}", ran.name));
    }
    Ok(())
}

/// `ATK-native-exhaustion-kind`: 06 "Activations and memory": "A comparison MUST
/// state the limits and compare like profiles." The limit is [`LIMIT`] on the
/// three executors. The fixture with its small file ends `ok` under it. With a
/// file of [`LARGE`] bytes the first read is refused for room, and the run ends
/// as memory exhaustion. Under a limit the entry's frame exhausts, the document
/// is the same and the row fails, since nothing was dispatched.
#[test]
fn atk_native_exhaustion_kind() {
    /// Below the size of any frame.
    const TINY: u64 = 8;
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let case = corpus_case(&corpus, READS_TWICE);
    let target = prepared(case);
    let expected = expected_target_run(case);
    let small = case.read_file("world.vibon").expect("the world");
    let contents = "a".repeat(usize::try_from(LARGE).expect("a length"));
    let large = small.replace("\"hello\"", &format!("\"{contents}\""));
    assert_eq!(large.len(), small.len() - "hello".len() + contents.len());

    let native = native_target()
        .map_err(|reason| not_run("atk_native_exhaustion_kind", reason))
        .is_ok()
        .then(|| Native::new("exhaustion"));
    let executable = native.as_ref().map(|native| executable(native, case));
    let directory = scratch_directory("exhaustion-worlds");
    // Every executor at its quotas, each ending with the status of its process.
    let runs = |what: &str, text: &str, limit: u64| {
        write(&directory, what, text);
        let world = decode_world(None, text.as_bytes()).expect("the world decodes");
        let name = format!("{what} under {limit}");
        let mut runs = vec![(interpreted(&name, &target, &world, limit), None)];
        for &quota in Quota::ALL {
            runs.push((stepped(&name, &target, &world, quota, limit), None));
        }
        if let Some(executable) = &executable {
            let world = directory.join(what);
            for &quota in Quota::ALL {
                let (ran, status) =
                    process(&name, executable, &world, quota, Some(limit));
                runs.push((ran, Some(status)));
            }
        }
        for (ran, status) in &runs {
            uncaptured(&format!(
                "exhaustion: {}: status {status:?}, {:?}",
                ran.name, ran.dispatches
            ));
        }
        assert_eq!(runs.len(), if executable.is_some() { 5 } else { 3 });
        runs
    };

    for (ran, status) in runs("small.vibon", &small, LIMIT) {
        assert_eq!(compare(&expected, &ran.document), Ok(None), "{}", ran.name);
        assert_eq!(ran.submissions(), BOTH_READS, "{}", ran.name);
        assert!(status.is_none_or(|status| status == 0), "{status:?}");
        assert!(refused_for_room(&ran).is_err(), "{}", ran.name);
    }
    for (ran, status) in runs("large.vibon", &large, LIMIT) {
        assert_eq!(refused_for_room(&ran), Ok(()));
        assert!(ran.rooms()[0] < LIMIT, "{}", ran.name);
        assert!(
            status
                .is_none_or(|status| status == RuntimeEnding::MemoryExhausted.status()),
            "{status:?}"
        );
    }
    for (ran, status) in runs("large.vibon", &large, TINY) {
        assert_eq!(compare(EXHAUSTED, &ran.document), Ok(None), "{}", ran.name);
        assert!(
            status
                .is_none_or(|status| status == RuntimeEnding::MemoryExhausted.status()),
            "{status:?}"
        );
        let reason = refused_for_room(&ran).expect_err("nothing was dispatched");
        assert!(reason.ends_with(": 0 dispatches"), "{reason}");
    }
    std::fs::remove_dir_all(&directory).expect("the worlds are removed");
}

/// A long primitive charges after it completes: the validation of a path of
/// 10,000 names is one step at a quota of one, as that of one name is, and the
/// result is the one of an unbounded quota and of the interpreter. At a quota
/// below its charge the run yields once, at the checkpoint after the validation.
#[test]
fn a_long_primitive_charges_after_it_completes() {
    const NAMES: usize = 10_000;
    // `fs.validNames` charges a unit for each name and each character: at least
    // 20,000 for the long list. The rest of the program is far below it.
    const BELOW_THE_CHARGE: u64 = 15_000;
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    // The answer depends on the last name, so every name is read. A valid path
    // names no file and the program returns 3, and an invalid one returns 2.
    for (id, replaced, last, code, dispatches) in [
        (READS_TWICE, "[\"a.txt\"]", "\"b.txt\"", 3, 1),
        ("V2-RUNTIME-slice-invalid-path", "[\"..\"]", "\"..\"", 2, 0),
    ] {
        let case = corpus_case(&corpus, id);
        let world = world(case);
        let snapshot = snapshot(case);
        let source = case.read_file(&format!("tree/{MAIN}")).expect("the source");
        let target = |names: usize| {
            let mut list = vec!["\"n\""; names - 1];
            list.push(last);
            assert_eq!(source.matches(replaced).count(), 1);
            let edited = source.replace(replaced, &format!("[{}]", list.join(" ")));
            let edited = snapshot.with_module_bytes(MAIN, edited.as_bytes());
            target_of(&edited.expect("the module"))
        };
        let (long, short) = (target(NAMES), target(1));
        let whole = |target: &PreparedTarget, quota| {
            stepwise(target, &world, quota, Departure::Faithful, None)
        };
        let limit = MemoryBudget::DEFAULT.bytes;
        let reference = interpreted("long", &long, &world, limit).document;
        let run = decode_target_run(None, reference.as_bytes()).expect("a document");
        assert_eq!(run.application_code, Some(code), "{id}");
        for quota in [1, BELOW_THE_CHARGE, UNBOUNDED] {
            let ran = whole(&long, quota).ran;
            let difference = compare(&reference, &ran.document);
            assert_eq!(difference, Ok(None), "{id} at {quota}");
            assert_eq!(submitted_once(&ran, &[]), Ok(()));
            assert_eq!(ran.dispatches.len(), dispatches, "{id} at {quota}");
        }

        let (one, other) = (whole(&long, 1), whole(&short, 1));
        assert_eq!(one.steps, other.steps, "the validation is in one step");
        assert_eq!(one.yields, other.yields);
        assert!(other.steps < 100);
        assert_eq!(whole(&short, BELOW_THE_CHARGE).yields, []);
        // The first step calls the constructor of the path, and the second
        // validates the names and returns.
        let charged = whole(&long, BELOW_THE_CHARGE);
        assert_eq!(
            charged.yields,
            [Yield {
                steps: 2,
                after: Transfer::Return,
                pending: false,
            }],
            "{id}"
        );
        assert_eq!(charged.steps, one.steps, "the charge adds no step");
        uncaptured(&format!("long primitive: {id}: {} steps", one.steps));
    }
}

/// The module of [`READS_TWICE`] whose `main` joins two lists of 32 times the
/// elements of `seed`, and answers 0 when the result has `length` elements.
fn joining(source: &str, seed: &str, length: usize) -> String {
    let start = source.find("proc main").expect("a main");
    format!(
        "{}fn doubled
  takes {{items: List(U8)}}
  returns twice: List(U8)
  do
    return List.concat(items items)
endfn

proc main
  takes {{args: EnvReadArgs notes: DirReadText}}
  returns code: ExitCode
  performs {{DirReadText}}
  do
    let seed: List(U8) be [{seed}] endlet
    let left be doubled(doubled(doubled(doubled(doubled(seed))))) endlet
    let right be doubled(doubled(doubled(doubled(doubled(seed))))) endlet
    let joined be List.concat(left right) endlet
    if Equatable.equal(List.length(joined) {length}u64) then
      return ExitCode(0u8)
    else
      return ExitCode(1u8)
    endif
endproc
",
        &source[..start]
    )
}

/// 06 Scheduling: a long primitive runs to its end, and "its proportional work
/// is charged at the next checkpoint". Two lists of 100,000 elements are
/// concatenated in source. The program charges at least 100,000 units more than
/// the same program with empty lists, on the stepper and in the linked process,
/// which charge the same at both quotas. On the stepper the concatenation is one
/// step, and at a quota that lasts until it, the run yields once, at the
/// checkpoint that ends that step.
#[test]
fn a_long_primitive_charges_its_work() {
    const ELEMENTS: usize = 100_000;
    const SEED: usize = ELEMENTS / 32;
    /// The copies of the ten doublings before the concatenation: each of the
    /// two lists copies twice, four, eight, 16 and 32 times the seed.
    const BEFORE: u64 = 2 * 62 * SEED as u64;
    const COPIED: u64 = 2 * ELEMENTS as u64;
    let id = READS_TWICE;
    let cases = corpus_of("long-primitive", id, "matched");
    let path = cases.join("RUNTIME").join(id).join("tree").join(MAIN);
    let original = std::fs::read_to_string(&path).expect("the module reads");
    let native = native_target()
        .map_err(|reason| not_run("a_long_primitive_charges_its_work", reason))
        .is_ok();
    // The run of the program with lists of 32 times `seed` elements: one step
    // at a time at each of `quotas`, and what each process of it charged.
    let runs = |seed: usize, quotas: &[u64]| {
        let source = joining(&original, &vec!["1u8"; seed].join(" "), 64 * seed);
        std::fs::write(&path, source).expect("the module is written");
        let corpus = Corpus::discover(&cases).expect("the copy loads");
        let case = corpus_case(&corpus, id);
        let (target, world) = (prepared(case), world(case));
        let reference = interpreted(id, &target, &world, MemoryBudget::DEFAULT.bytes);
        let run =
            decode_target_run(None, reference.document.as_bytes()).expect("a run");
        assert_eq!(run.application_code, Some(0), "{seed} elements");
        let same = |ran: &Ran| {
            let difference = compare(&reference.document, &ran.document);
            assert_eq!(difference, Ok(None), "{}", ran.name);
        };
        let steps: Vec<Steps> = quotas
            .iter()
            .map(|&quota| {
                let run = stepwise(&target, &world, quota, Departure::Faithful, None);
                same(&run.ran);
                run
            })
            .collect();
        let mut processes = Vec::new();
        if native {
            // Each module is built afresh: an executable is kept by the case.
            let native = Native::new(&format!("long-primitive-{seed}"));
            let executable = executable(&native, case);
            let world = case.directory().join("world.vibon");
            for &quota in Quota::ALL {
                let (ran, status) = process(id, &executable, &world, quota, None);
                assert_eq!(status, 0, "{}", ran.name);
                same(&ran);
                processes.push(ran.counters.expect("the entry ran"));
            }
        }
        (steps, processes)
    };

    // It lasts past the doublings, and not past the concatenation. The rest of
    // the program is far below the margin on either side.
    let lasting = BEFORE + COPIED / 2;
    let quotas = [1, lasting, UNBOUNDED];
    let (long, long_processes) = runs(SEED, &quotas);
    let (empty, empty_processes) = runs(0, &quotas);
    let charged = |run: &Steps| *run.charged.last().expect("a step");
    for (long, empty) in long.iter().zip(&empty) {
        let more = charged(long) - charged(empty);
        assert!(more >= ELEMENTS as u64, "{more} units");
        assert_eq!(more, BEFORE + COPIED, "a unit for each copied element");
        assert_eq!(long.steps, empty.steps, "a long primitive adds no step");
    }
    for (stepped, processes) in [(&long, &long_processes), (&empty, &empty_processes)] {
        for run in stepped {
            assert_eq!(charged(run), charged(&stepped[0]), "at every quota");
        }
        for process in processes {
            assert_eq!(process.charged, charged(&stepped[0]), "{process:?}");
        }
    }

    // The step of the concatenation is the one that charges the most.
    let one = &long[0].charged;
    let before = |step: usize| step.checked_sub(1).map_or(0, |last| one[last]);
    let step = (0..one.len())
        .max_by_key(|&step| one[step] - before(step))
        .expect("a step");
    assert!(one[step] - before(step) >= COPIED);
    let yields: Vec<usize> = long[1].yields.iter().map(|at| at.steps).collect();
    assert_eq!(yields, [step + 1], "at the next checkpoint and no later");
    assert_eq!(empty[1].yields, [], "the program itself is far below it");
    uncaptured(&format!(
        "long primitive: {} units, {} with empty lists, {} processes",
        charged(&long[0]),
        charged(&empty[0]),
        long_processes.len() + empty_processes.len()
    ));
}
// --- Invocation guards ------------------------------------------------------

/// The module of [`READS_TWICE`] with its `main` replaced by `statements` and
/// its `readOnce` given an `ensures` that every candidate of its body fails,
/// whose consequence is 9. A refused invocation gives 7: if the `ensures` ran on
/// it, it would be 9.
fn guarded_main(source: &str, statements: &str) -> String {
    let exit = "  requires wanted else ExitCode(7u8)\n";
    assert!(source.contains(exit));
    let source = source.replace(
        exit,
        &format!("{exit}  ensures isCode(code 1u8) else ExitCode(9u8)\n"),
    );
    let start = source.find("proc main").expect("a main");
    let body = source[start..]
        .find("    let Result.ok(value: at)")
        .expect("a body");
    format!(
        "{}{}
fn verdict
  takes {{first: ExitCode second: ExitCode third: ExitCode want: U8}}
  returns code: ExitCode
  do
    if isCode(first 7u8) then
      if isCode(second want) then
        if isCode(third 9u8) then return ExitCode(0u8) else return ExitCode(3u8) endif
      else
        return ExitCode(2u8)
      endif
    else
      return ExitCode(1u8)
    endif
endfn
",
        &source[..start + body],
        statements
    )
}

/// `docs/spec/06-runtime.md`, "Callable contract execution" and "Cold plans and
/// invocation identity", step 57 of v0.0.3 M1: each await of one saved plan is
/// an invocation that answers the plan's guards itself, on the interpreter, the
/// stepper and the harness executable, at both quotas.
///
/// - Refused twice: two awaits of a plan whose `requires … else` fails take
///   invocations 3 and 4 and give 7 each, with no dispatch and no event; the
///   `ensures` never replaces the consequence. A passing await afterwards is
///   invocation 5, and its read, the one dispatch, 6 under 5: the refused
///   invocations are taken and not missing, though the trace shows neither.
/// - Passing twice: two awaits of a passing plan each dispatch their read once,
///   4 under 3 and 6 under 5, and each candidate is replaced by 9 once.
///
/// Every event names the origin of the `await` in `readOnce`.
#[test]
fn each_await_of_a_guarded_plan_answers_its_guards() {
    const READ: &str = "await DirReadText.read(notes at)";
    let id = READS_TWICE;
    let cases = corpus_of("invocation-guards", id, "matched");
    let path = cases.join("RUNTIME").join(id).join("tree").join(MAIN);
    let original = std::fs::read_to_string(&path).expect("the module reads");
    let native = native_target()
        .map_err(|reason| {
            not_run("each_await_of_a_guarded_plan_answers_its_guards", reason);
        })
        .is_ok();
    for (label, statements, submissions, parents) in [
        (
            "refused-twice",
            "    let Result.ok(value: at) be RelativePath([\"a.txt\"]) endlet
    let refused be readOnce(notes at false) endlet
    let copy be refused endlet
    let first be await refused endlet
    let second be await copy endlet
    let third be await readOnce(notes at true) endlet
    return verdict(first second third 7u8)
endproc
",
            vec![(HostOp::FsReadText, 6)],
            vec![Some(5)],
        ),
        (
            "passing-twice",
            "    let Result.ok(value: at) be RelativePath([\"a.txt\"]) endlet
    let plan be readOnce(notes at true) endlet
    let first be await readOnce(notes at false) endlet
    let second be await plan endlet
    let third be await plan endlet
    return verdict(first second third 9u8)
endproc
",
            vec![(HostOp::FsReadText, 5), (HostOp::FsReadText, 7)],
            vec![Some(4), Some(6)],
        ),
    ] {
        let source = guarded_main(&original, statements);
        std::fs::write(&path, &source).expect("the module is written");
        let corpus = Corpus::discover(&cases).expect("the copy loads");
        let case = corpus_case(&corpus, id);
        let (target, world) = (prepared(case), world(case));
        let limit = MemoryBudget::DEFAULT.bytes;
        let reference = interpreted(id, &target, &world, limit);
        let mut runs = vec![];
        for &quota in Quota::ALL {
            runs.push(stepped(id, &target, &world, quota, limit));
        }
        if native {
            // Each module is built afresh: an executable is kept by the case.
            let native = Native::new(&format!("invocation-guards-{label}"));
            let executable = executable(&native, case);
            let world = case.directory().join("world.vibon");
            for &quota in Quota::ALL {
                let (ran, status) = process(id, &executable, &world, quota, None);
                assert_eq!(status, 0, "{}", ran.name);
                runs.push(ran);
            }
        }
        let run =
            decode_target_run(None, reference.document.as_bytes()).expect("a run");
        assert_eq!(run.application_code, Some(0), "{statements}");
        let reads: Vec<_> = run
            .audit_trace
            .events
            .iter()
            .filter_map(|event| match event {
                Event::Host(host) if host.phase == Phase::Entry => Some(host),
                _ => None,
            })
            .collect();
        assert_eq!(
            reads.iter().map(|host| host.parent).collect::<Vec<_>>(),
            parents
        );
        for host in &reads {
            let origin = host.origin.as_ref().expect("an origin");
            assert_eq!(origin.source_id(), MAIN);
            assert_eq!(origin.span().text(&source), Some(READ));
        }
        assert_eq!(reference.submissions(), submissions);
        assert_eq!(submitted_once(&reference, &[]), Ok(()));
        for ran in &runs {
            uncaptured(&format!("guards: {}: {:?}", ran.name, ran.dispatches));
            let difference = compare(&reference.document, &ran.document);
            assert_eq!(difference, Ok(None), "{}", ran.name);
            assert_eq!(submitted_once(ran, &[]), Ok(()));
            assert_eq!(same_submissions(&reference, ran), Ok(()));
        }
        assert_eq!(runs.len(), if native { 4 } else { 2 });
    }
}
