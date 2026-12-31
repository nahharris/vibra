//! Launch through the real broker. The startup read consumes the first
//! invocation of the arguments grant. Two further reads fit its limit.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use vibra_diagnostics::ByteSpan;
use vibra_host::driver::{
    Acquire, Action, Completion, Driver, DriverIdentity, Gate, Resolved, ResourceId,
};
use vibra_host::launch::{Dispatch, Ending, LaunchInputs, Launched, Watched, launch};
use vibra_host::recipe::{
    BindingPlan, Leaf, Limits, Provider, Resource, recipe_identity,
};
use vibra_host::startup::{
    AdmissionRefusal, BindingStatus, EntryLeaf, EntryShape, RecordStatus, StartupRecord,
};
use vibra_host::trace::{AuditTrace, Event, FailureCode};
use vibra_host::world::{WorldDriver, decode_world};
use vibra_ir::authority::{
    Entered, Entry, GrantToken, HostContext, HostFault, HostOk, HostReply, HostRequest,
};
use vibra_ir::external::host::{HostInterface, HostOp};
use vibra_ir::{Row, Trap};

use crate::support::{entity, err, name, policy};
use crate::trace::header;

struct Counting {
    world: WorldDriver,
    lose_identity: bool,
    identities: Cell<usize>,
    attempts: usize,
    acquired: Vec<ResourceId>,
    released: Vec<ResourceId>,
    calls: usize,
}

impl Counting {
    fn new(path: &str) -> Self {
        let text = format!(
            r#"{{format = @hostWorld.v2 args = ["{path}"] directories = ["/notes"]}}"#
        );
        Self {
            world: WorldDriver::new(
                &decode_world(None, text.as_bytes()).expect("world"),
            ),
            lose_identity: false,
            identities: Cell::new(0),
            attempts: 0,
            acquired: vec![],
            released: vec![],
            calls: 0,
        }
    }

    fn released_once(&self, count: usize) {
        assert_eq!(self.acquired.len(), count);
        assert_eq!(
            self.released,
            self.acquired.iter().rev().copied().collect::<Vec<_>>()
        );
    }
}

impl Driver for Counting {
    fn identity(&self, provider: Provider) -> Option<DriverIdentity> {
        self.identities.set(self.identities.get() + 1);
        if self.lose_identity && self.acquired.len() == 2 {
            return None;
        }
        self.world.identity(provider)
    }

    fn acquire(&mut self, provider: Provider, resource: &Resolved) -> Acquire {
        self.attempts += 1;
        let outcome = self.world.acquire(provider, resource);
        if let Acquire::Acquired(id) = outcome {
            self.acquired.push(id);
        }
        outcome
    }

    fn release(&mut self, resource: ResourceId) -> Result<(), String> {
        self.released.push(resource);
        self.world.release(resource)
    }

    fn call(
        &mut self,
        resource: ResourceId,
        action: &Action<'_>,
        gate: &mut dyn Gate,
    ) -> Completion {
        self.calls += 1;
        self.world.call(resource, action, gate)
    }
}

fn target() -> (BindingPlan, EntryShape) {
    let limits = Limits {
        invocations: Some(3),
        ..Limits::default()
    };
    let args = Leaf {
        name: name("@args"),
        interface: HostInterface::EnvReadArgs,
        optional: false,
        provider: Provider::EnvArgs,
        resource: Resource::ProcessArguments,
        policy: None,
        recipe_identity: recipe_identity(
            Provider::EnvArgs,
            &Resource::ProcessArguments,
            None,
            &limits,
            &[],
        ),
        limits,
        after: vec![],
        span: ByteSpan::new(1, 2),
    };
    let resource = Resource::ArgumentPath {
        source: name("@args"),
        index: 0,
    };
    let policy = policy(
        "{kind = @fileRule root = @notes prefix = [] depth = @tree actions = [@read] names = {kind = @anyName}}",
    );
    let after = vec![name("@args")];
    let limits = Limits::default();
    let notes = Leaf {
        name: name("@notes"),
        interface: HostInterface::DirReadText,
        optional: false,
        provider: Provider::FsDirectory,
        recipe_identity: recipe_identity(
            Provider::FsDirectory,
            &resource,
            Some(&policy),
            &limits,
            &after,
        ),
        resource,
        policy: Some(policy),
        limits,
        after,
        span: ByteSpan::new(2, 3),
    };
    let plan = BindingPlan {
        target: "@app".into(),
        leaves: vec![notes, args],
    };
    let shape = EntryShape {
        row: Row::new([entity(HostInterface::EnvReadArgs)]).expect("row"),
        leaves: plan
            .leaves
            .iter()
            .map(|leaf| EntryLeaf {
                name: leaf.name.clone(),
                interface: leaf.interface,
                optional: false,
            })
            .collect(),
    };
    (plan, shape)
}

fn run<E: Entry>(driver: &mut Counting, entry: &mut E) -> Launched<E::Other> {
    let (plan, shape) = target();
    launch(
        &LaunchInputs {
            plan: &plan,
            shape: &shape,
            ceiling: &shape.row,
            header: header(),
        },
        driver,
        entry,
    )
}

struct Stub(Option<Result<Entered, &'static str>>);

impl Entry for Stub {
    type Other = &'static str;
    fn enter(
        &mut self,
        bindings: &[(String, Option<GrantToken>)],
        first: u64,
        _: &mut dyn HostContext,
    ) -> Result<Entered, Self::Other> {
        assert_eq!(first, 2);
        assert_eq!(
            bindings
                .iter()
                .map(|(name, grant)| (name.as_str(), grant.is_some()))
                .collect::<Vec<_>>(),
            [("@args", true), ("@notes", true)]
        );
        self.0
            .take()
            .expect("entered exactly once after complete startup")
    }
}

/// The names of `vibra_host::startup` that only the launch sequence uses.
const SEQUENCE_ONLY: [&str; 3] = ["start", "release", "Started"];

/// The words and the punctuation of `text`, one Rust source, outside its
/// line comments. `::` is one token.
fn tokens(text: &str) -> Vec<&str> {
    let word = |character: char| character.is_alphanumeric() || character == '_';
    let mut tokens = Vec::new();
    for line in text.lines() {
        let mut rest = line.split("//").next().unwrap_or_default();
        while let Some(first) = rest.chars().next() {
            let length = if word(first) {
                rest.find(|character| !word(character))
                    .unwrap_or(rest.len())
            } else if rest.starts_with("::") {
                2
            } else {
                first.len_utf8()
            };
            let (token, tail) = rest.split_at(length);
            if !first.is_whitespace() {
                tokens.push(token);
            }
            rest = tail;
        }
    }
    tokens
}

/// Each way `text`, one Rust source, reaches a name of `startup` that only
/// the launch sequence uses: a path through the module, an import of the
/// bare name, a glob import, or an alias of the module, which would hide the
/// paths from this scan.
fn sequence_uses(text: &str) -> Vec<String> {
    let tokens = tokens(text);
    let sequence_only = |name: &str| name == "*" || SEQUENCE_ONLY.contains(&name);
    let mut uses = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if *token != "startup" {
            continue;
        }
        match &tokens[index + 1..] {
            ["as", alias, ..] => uses.push(format!("startup as {alias}")),
            ["::", "{", group @ ..] => {
                let mut depth = 1usize;
                let mut previous = "{";
                for name in group {
                    match *name {
                        "{" => depth += 1,
                        "}" => depth -= 1,
                        "as" if previous == "self" => {
                            uses.push("startup::{self as ..}".to_owned());
                        }
                        name if sequence_only(name) => {
                            uses.push(format!("startup::{{{name}}}"));
                        }
                        _ => {}
                    }
                    if depth == 0 {
                        break;
                    }
                    previous = name;
                }
            }
            ["::", name, ..] if sequence_only(name) => {
                uses.push(format!("startup::{name}"));
            }
            _ => {}
        }
    }
    uses
}

/// Every Rust source below `directory`.
fn sources(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(directory).expect("a readable directory") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// The scan sees a path through `startup`, an import of a bare name, a glob,
/// and an alias of the module, on one line or over several; a comment,
/// another name of the module, and another `start` are none of them.
#[test]
fn the_sequence_scan_sees_paths_bare_names_globs_and_aliases() {
    for (source, uses) in [
        (
            "let started = startup::start(admission, &mut context);\n",
            vec!["startup::start"],
        ),
        (
            "let released = vibra_host::startup :: release (started);\n",
            vec!["startup::release"],
        ),
        (
            "fn held(started: &startup::Started<'_, '_>) {}\n",
            vec!["startup::Started"],
        ),
        (
            "use vibra_host::startup::{release, start};\n\n\
             let started = start(admission, &mut context);\n",
            vec!["startup::{release}", "startup::{start}"],
        ),
        (
            "use vibra_host::{\n    broker::Context,\n    startup::{\n        \
             self, Started,\n    },\n};\n",
            vec!["startup::{Started}"],
        ),
        ("use vibra_host::startup::start;\n", vec!["startup::start"]),
        ("use vibra_host::startup::*;\n", vec!["startup::*"]),
        (
            "use vibra_host::startup::{admit, *};\n",
            vec!["startup::{*}"],
        ),
        (
            "use vibra_host::startup as sequence;\n",
            vec!["startup as sequence"],
        ),
        (
            "use vibra_host::startup::{self as sequence, admit};\n",
            vec!["startup::{self as ..}"],
        ),
    ] {
        assert_eq!(sequence_uses(source), uses, "{source}");
    }
    for quiet in [
        "// let started = startup::start(admission, &mut context);\n",
        "//! [`vibra_host::startup::release`] releases.\n",
        "use vibra_host::startup::{AdmissionRefusal, EntryLeaf, StartupRecord};\n",
        "use vibra_host::startup::{self, admit};\n",
        "let admission = startup::admit(plan, shape, ceiling, driver);\n",
        "let from = span.start();\nlet startup = record.startup;\n",
        "use vibra_host::launch::{Launched, launch};\n",
    ] {
        assert_eq!(sequence_uses(quiet), Vec::<String>::new(), "{quiet}");
    }
}

#[test]
fn atk_launch_sequence_single() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the directory of the crates");
    let mut scanned = Vec::new();
    let mut outside = Vec::new();
    for entry in std::fs::read_dir(crates).expect("the crates") {
        let package = entry.expect("a crate").path();
        let name = package
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a crate's name")
            .to_owned();
        if name == "vibra-host" || !package.join("src").is_dir() {
            continue;
        }
        let mut files = Vec::new();
        sources(&package.join("src"), &mut files);
        for file in files {
            let text = std::fs::read_to_string(&file).expect("a readable source");
            for found in sequence_uses(&text) {
                outside.push(format!("{found} in {}", file.display()));
            }
        }
        scanned.push(name);
    }
    for reader in ["vibra-workspace", "vibra-cli", "vibra-nexus-bridge"] {
        assert!(
            scanned.iter().any(|name| name == reader),
            "the scan reads `{reader}`: {scanned:?}"
        );
    }
    assert!(
        outside.is_empty(),
        "a startup or a release outside `vibra_host::launch`: {outside:#?}"
    );
    for result in [
        Ok(Entered::Returned(7)),
        Ok(Entered::Trap {
            trap: Trap::InvalidCheckedProgram,
            origin: None,
            message: "defect".into(),
        }),
        Ok(Entered::MemoryExhausted),
        Err("executor stopped"),
    ] {
        let mut driver = Counting::new("/notes");
        let mut entry = Stub(Some(result.clone()));
        let launched = run(&mut driver, &mut entry);
        assert!(entry.0.is_none());
        assert_eq!(
            launched.ending,
            match result {
                Ok(entered) => Ending::Entered(entered),
                Err(other) => Ending::Other(other),
            }
        );
        driver.released_once(2);
        assert_eq!(launched.record.status, RecordStatus::Acquired);
        assert_eq!(
            launched
                .record
                .bindings
                .iter()
                .map(|b| (b.name.as_str(), b.status))
                .collect::<Vec<_>>(),
            [
                ("@args", BindingStatus::Released),
                ("@notes", BindingStatus::Released)
            ]
        );
        assert_eq!(launched.trace.events, launched.record.events);
        assert!(matches!(
            &launched.trace.events[..],
            [Event::Startup(_), Event::Host(read), Event::Startup(_)]
                if read.invocation == 1 && read.op == HostOp::EnvReadArgs
        ));
        assert!(launched.log.is_empty());
    }
}

#[test]
fn stopped_startup_never_enters_and_releases_every_acquisition() {
    let mut refused = Counting::new("/missing");
    let failed = run(&mut refused, &mut Stub(None));
    assert_eq!(failed.ending, Ending::StartupFailed);
    assert_eq!(failed.record.status, RecordStatus::Failed);
    assert_eq!(
        failed.record.failure.expect("failed leaf").code,
        FailureCode::RequiredUnavailable
    );
    assert_eq!(failed.record.bindings[0].status, BindingStatus::Released);
    assert_eq!(failed.record.bindings[1].status, BindingStatus::Refused);
    refused.released_once(1);

    let mut fault = Counting::new("/notes");
    fault.lose_identity = true;
    let stopped = run(&mut fault, &mut Stub(None));
    assert!(matches!(
        stopped.ending,
        Ending::StartupFault(HostFault::InvalidHostValue(_))
    ));
    assert_eq!(stopped.record.status, RecordStatus::Failed);
    assert!(stopped.record.failure.is_none());
    assert_eq!(stopped.record.bindings.len(), 1);
    assert_eq!(stopped.record.bindings[0].status, BindingStatus::Released);
    assert_eq!(stopped.trace.events.len(), 2);
    fault.released_once(2);
}

/// The code, the location, and the message of every shared ending are the
/// seam's. A refusal is at the target's name in
/// the project file; a leaf that stopped startup is at its recipe there; a
/// trap is at its origin, when it has one; exhaustion and a fault of startup
/// have the span `0..0` and no source; a return has no diagnostic.
#[test]
fn each_shared_ending_has_its_diagnostic() {
    use std::convert::Infallible;

    use vibra_diagnostics::{Diagnostic, DiagnosticCode};
    use vibra_host::launch::diagnostic;
    use vibra_host::startup::RecordFailure;
    use vibra_host::trace::{StartupEvent, StartupFailure, StartupStatus};
    use vibra_ir::SourceOrigin;

    let target = SourceOrigin::new("project.vibon", ByteSpan::new(40, 44));
    let at_target = |code, message: String| {
        Diagnostic::new(code, ByteSpan::new(40, 44), message)
            .with_source_id("project.vibon")
    };
    let at_start =
        |code, message: &str| Diagnostic::new(code, ByteSpan::empty_at(0), message);
    let unstarted = StartupRecord::not_started();

    // The leaf `@notes` of the plan, required, refused by the world: the
    // record of a real startup, whose recipe is at `2..3`.
    let refused_leaf = run(&mut Counting::new("/missing"), &mut Stub(None));
    assert_eq!(refused_leaf.ending, Ending::StartupFailed);
    // A leaf whose acquisition failed, at `7..9`.
    let failed_leaf = StartupRecord {
        status: RecordStatus::Failed,
        bindings: vec![],
        events: vec![Event::Startup(StartupEvent {
            binding: name("@notes"),
            provider: Provider::FsDirectory,
            status: StartupStatus::Failed,
            grant: None,
            failure: Some(StartupFailure {
                code: FailureCode::AcquisitionFailed,
                message: "the volume is gone".into(),
            }),
        })],
        failure: Some(RecordFailure {
            binding: name("@notes"),
            code: FailureCode::AcquisitionFailed,
            span: ByteSpan::new(7, 9),
        }),
    };

    let outside = AdmissionRefusal::OutsideCeiling(vec![]);
    let nonconforming = AdmissionRefusal::Nonconforming(vec![]);
    let fault = HostFault::InvalidHostValue("the driver lost a provider".into());
    let origin = SourceOrigin::new("src/app/main.vib", ByteSpan::new(2, 5));
    let rows: Vec<(Ending<Infallible>, &StartupRecord, Option<Diagnostic>)> = vec![
        (
            Ending::Refused(AdmissionRefusal::Unavailable(vec![
                Provider::IoStdout,
                Provider::FsDirectory,
            ])),
            &unstarted,
            Some(at_target(
                DiagnosticCode::ToolUnavailable,
                "no driver is available for @host.io.stdout, @host.fs.directory".into(),
            )),
        ),
        (
            Ending::Refused(outside.clone()),
            &unstarted,
            Some(at_target(
                DiagnosticCode::EffectOutsideCeiling,
                format!("admission refused the checked target: {outside:?}"),
            )),
        ),
        (
            Ending::Refused(nonconforming.clone()),
            &unstarted,
            Some(at_target(
                DiagnosticCode::GrantInvalidBinding,
                format!("admission refused the checked target: {nonconforming:?}"),
            )),
        ),
        (
            Ending::StartupFault(HostFault::MemoryExhausted),
            &unstarted,
            Some(at_start(
                DiagnosticCode::RuntimeMemoryExhausted,
                "startup exhausted the memory of the broker",
            )),
        ),
        (
            Ending::StartupFault(fault.clone()),
            &unstarted,
            Some(at_start(
                DiagnosticCode::RuntimeInvalidHostValue,
                &format!("a fault ended startup: {fault:?}"),
            )),
        ),
        (
            Ending::StartupFailed,
            &refused_leaf.record,
            Some(
                Diagnostic::new(
                    DiagnosticCode::GrantRequiredUnavailable,
                    ByteSpan::new(2, 3),
                    "the leaf `@notes` stopped startup: the issuer refused the resource",
                )
                .with_source_id("project.vibon"),
            ),
        ),
        (
            Ending::StartupFailed,
            &failed_leaf,
            Some(
                Diagnostic::new(
                    DiagnosticCode::GrantAcquisitionFailed,
                    ByteSpan::new(7, 9),
                    "the leaf `@notes` stopped startup: the volume is gone",
                )
                .with_source_id("project.vibon"),
            ),
        ),
        (Ending::StartupFailed, &unstarted, None),
        (Ending::Entered(Entered::Returned(0)), &unstarted, None),
        (Ending::Entered(Entered::Returned(7)), &unstarted, None),
        (
            Ending::Entered(Entered::Trap {
                trap: Trap::InvalidHostValue,
                origin: Some(origin),
                message: "bad reply".into(),
            }),
            &unstarted,
            Some(
                Diagnostic::new(
                    DiagnosticCode::RuntimeInvalidHostValue,
                    ByteSpan::new(2, 5),
                    "bad reply",
                )
                .with_source_id("src/app/main.vib"),
            ),
        ),
        (
            Ending::Entered(Entered::Trap {
                trap: Trap::InvalidCheckedProgram,
                origin: None,
                message: "defect".into(),
            }),
            &unstarted,
            Some(at_start(
                DiagnosticCode::RuntimeInvalidCheckedProgram,
                "defect",
            )),
        ),
        (
            Ending::Entered(Entered::MemoryExhausted),
            &unstarted,
            Some(at_start(
                DiagnosticCode::RuntimeMemoryExhausted,
                "the entry exhausted its memory",
            )),
        ),
    ];
    for (ending, record, expected) in rows {
        assert_eq!(diagnostic(&ending, record, &target), expected, "{ending:?}");
    }
}

/// The reader reads what the writer wrote. Each part of the document of a
/// stopped startup, of a return with output, and of a trap with its origin
/// comes back as the value that was written, and the trace as the trace of
/// the launch. A document outside the schema, a released leaf that carries a
/// failure, and an origin that ends before it starts are refused.
#[test]
fn the_reader_reads_what_the_writer_wrote() {
    use vibra_host::launch::{
        CommandResult, DecodedOrigin, DecodedStartupEntry, DecodedTrap, Observation,
        TrapRecord, decode_target_run, document,
    };
    use vibra_ir::SourceOrigin;

    let leaf =
        |binding: &str, status: &str, failure: Option<&str>| DecodedStartupEntry {
            binding: binding.to_owned(),
            status: status.to_owned(),
            failure: failure.map(str::to_owned),
        };

    let stopped = run(&mut Counting::new("/missing"), &mut Stub(None));
    assert_eq!(stopped.ending, Ending::StartupFailed);
    let text = document(&Observation {
        result: CommandResult::OperationalFailure,
        application_code: None,
        stdout: b"",
        stderr: b"",
        startup: &stopped.record,
        trap: None,
        trace: &stopped.trace,
    });
    let read = decode_target_run(Some("stopped"), text.as_bytes()).expect("written");
    assert_eq!(read.result, "@command.operationalFailure");
    assert_eq!(read.application_code, None);
    assert_eq!((read.stdout, read.stderr), (vec![], vec![]));
    assert_eq!(
        read.startup,
        [
            leaf("@args", "@released", None),
            leaf("@notes", "@refused", Some("@grant.requiredUnavailable")),
        ]
    );
    assert_eq!(read.trap, None);
    assert_eq!(read.audit_trace, stopped.trace);

    let returned = run(
        &mut Counting::new("/notes"),
        &mut Stub(Some(Ok(Entered::Returned(7)))),
    );
    let released = [
        leaf("@args", "@released", None),
        leaf("@notes", "@released", None),
    ];
    let text = document(&Observation {
        result: CommandResult::ProgramFailed,
        application_code: Some(7),
        stdout: b"out\n",
        stderr: &[0xff, 0x00],
        startup: &returned.record,
        trap: None,
        trace: &returned.trace,
    });
    let read = decode_target_run(None, text.as_bytes()).expect("written");
    assert_eq!(read.result, "@command.programFailed");
    assert_eq!(read.application_code, Some(7));
    assert_eq!(
        (read.stdout, read.stderr),
        (b"out\n".to_vec(), vec![0xff, 0x00])
    );
    assert_eq!(read.startup, released);
    assert_eq!(read.trap, None);
    assert_eq!(read.audit_trace, returned.trace);

    let trap = TrapRecord {
        trap: Trap::InvalidHostValue,
        origin: Some(SourceOrigin::new("src/app/main.vib", ByteSpan::new(2, 5))),
    };
    let text = document(&Observation {
        result: CommandResult::Trap,
        application_code: None,
        stdout: b"",
        stderr: b"",
        startup: &returned.record,
        trap: Some(&trap),
        trace: &returned.trace,
    });
    let read = decode_target_run(None, text.as_bytes()).expect("written");
    assert_eq!(read.result, "@command.trap");
    assert_eq!(read.startup, released);
    assert_eq!(
        read.trap,
        Some(DecodedTrap {
            trap_code: "@runtime.invalidHostValue".to_owned(),
            origin: Some(DecodedOrigin {
                source_id: "src/app/main.vib".to_owned(),
                start: 2,
                end: 5,
            }),
        })
    );
    assert_eq!(read.audit_trace, returned.trace);

    for (what, from, to) in [
        (
            "a result outside the schema",
            "result = @command.trap",
            "result = @command.other",
        ),
        (
            "a field outside the schema",
            " startup = [",
            " exitStatus = 1u8 startup = [",
        ),
        (
            "a released leaf that carries a failure",
            "{binding = @args status = @released}",
            "{binding = @args status = @released failure = @grant.acquisitionFailed}",
        ),
        (
            "an origin that ends before it starts",
            "start = 2u64 end = 5u64",
            "start = 5u64 end = 2u64",
        ),
        (
            "a trace outside its schema",
            " auditTrace = {format = @auditTrace.v2 ",
            " auditTrace = {format = @auditTrace.v1 ",
        ),
    ] {
        let broken = text.replacen(from, to, 1);
        assert_ne!(broken, text, "{what}");
        assert!(
            decode_target_run(None, broken.as_bytes()).is_err(),
            "{what}: {broken}"
        );
    }
}

#[test]
fn refused_admission_starts_nothing() {
    let (plan, shape) = target();
    let mut driver = Counting::new("/notes");
    let refused = launch(
        &LaunchInputs {
            plan: &plan,
            shape: &shape,
            ceiling: &Row::default(),
            header: header(),
        },
        &mut driver,
        &mut Stub(None),
    );
    assert!(matches!(
        refused.ending,
        Ending::Refused(AdmissionRefusal::OutsideCeiling(_))
    ));
    assert_eq!(refused.record, StartupRecord::not_started());
    assert_eq!(refused.trace, AuditTrace::new(header()));
    assert!(refused.log.is_empty());
    assert_eq!(
        (driver.identities.get(), driver.attempts, driver.calls),
        (0, 0, 0)
    );
    driver.released_once(0);
}

struct Reads;

impl Entry for Reads {
    type Other = std::convert::Infallible;

    fn enter(
        &mut self,
        bindings: &[(String, Option<GrantToken>)],
        first: u64,
        host: &mut dyn HostContext,
    ) -> Result<Entered, Self::Other> {
        let grant = bindings[0].1.expect("arguments grant");
        for offset in 1..=3 {
            let op = HostOp::EnvReadArgs;
            let reply = host
                .host(HostRequest {
                    op,
                    grant,
                    arguments: &[],
                    invocation: first + offset,
                    parent: Some(first),
                    origin: None,
                    room: 100 + offset,
                })
                .expect("dispatch");
            if offset == 3 {
                assert_eq!(reply.reply, err(op, "limitExceeded"));
                assert!(reply.receipt.is_none());
            } else {
                assert_eq!(
                    reply.reply,
                    HostReply::Ok(HostOk::Names(vec!["/notes".into()]))
                );
                host.commit(reply.receipt.expect("completed read"))
                    .expect("commit");
            }
        }
        Ok(Entered::Returned(0))
    }
}

#[test]
fn watched_and_plain_runs_agree_including_a_refused_dispatch() {
    let plain = run(&mut Counting::new("/notes"), &mut Reads);
    let mut watched = Watched {
        entry: &mut Reads,
        dispatches: vec![],
    };
    let mut driver = Counting::new("/notes");
    let recorded = run(&mut driver, &mut watched);
    assert_eq!(recorded, plain);
    assert_eq!(driver.calls, 3, "startup plus two accepted requests");
    assert_eq!(recorded.trace.events.len(), 5);
    assert_eq!(
        watched.dispatches,
        [3, 4, 5].map(|invocation| Dispatch {
            op: HostOp::EnvReadArgs,
            invocation,
            room: 98 + invocation
        })
    );
}
