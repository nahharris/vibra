//! Launch through the real broker. The startup read consumes the first
//! invocation of the arguments grant. Two further reads fit its limit.

use std::cell::Cell;
use std::path::Path;

use vibra_diagnostics::ByteSpan;
use vibra_host::driver::{
    Acquire, Action, Completion, Driver, DriverIdentity, Gate, Resolved, ResourceId,
};
use vibra_host::launch::{Dispatch, Ending, Launch, Launched, Watched, launch};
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
            r#"{{format: @hostWorld.v2 args: ["{path}"] directories: ["/notes"]}}"#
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
        "{kind: @fileRule root: @notes prefix: [] depth: @tree actions: [@read] names: {kind: @anyName}}",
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
        &Launch {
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

#[test]
fn atk_launch_sequence_single() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .with_file_name("vibra-workspace")
        .join("src");
    let mut pending = vec![workspace];
    while let Some(dir) = pending.pop() {
        for file in std::fs::read_dir(dir).expect("workspace source") {
            let path = file.expect("source file").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let text = std::fs::read_to_string(&path).expect("source");
                let compact = text.split_whitespace().collect::<String>();
                for call in ["startup::start(", "startup::release("] {
                    assert!(!compact.contains(call), "{call} in {}", path.display());
                }
            }
        }
    }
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

#[test]
fn refused_admission_starts_nothing() {
    let (plan, shape) = target();
    let mut driver = Counting::new("/notes");
    let refused = launch(
        &Launch {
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
