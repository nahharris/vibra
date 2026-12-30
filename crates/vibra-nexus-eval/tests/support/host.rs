//! One real launch for the host transfer tests and the interpreter comparison.
//! Startup reads the directory path from @args, so the entry starts at two.

use std::cell::RefCell;
use std::convert::Infallible;

use vibra_diagnostics::ByteSpan;
use vibra_exec::{
    Block, BlockId, Callee, ConstId, Constant, EntryParam, FuncId, Function, Inst,
    ObjectKind, OriginId, Program, ReplyShape, ScalarClass, Slot, Terminator,
};
use vibra_host::driver::{
    Acquire, Action, Completion, Driver, DriverIdentity, Gate, Resolved, ResourceId,
};
use vibra_host::launch::{Dispatch, Ending, LaunchInputs, Watched, launch};
use vibra_host::policy;
use vibra_host::recipe::{
    BindingPlan, Leaf, LeafName, Limits, Provider, Resource, recipe_identity,
};
use vibra_host::startup::{EntryLeaf, EntryShape};
use vibra_host::trace::{self, AuditTrace, Event, Phase, StdlibIdentity, TraceHeader};
use vibra_host::world::{WorldDriver, decode_world};
use vibra_ir::arena::kind;
use vibra_ir::authority::{Entered, Entry, GrantToken, HostContext, HostOk, HostReply};
use vibra_ir::external::host::{HostInterface, HostOp};
use vibra_ir::{EntityRef, Row, SourceOrigin, Trap, Value};
use vibra_nexus::{Code, Context, Step};
use vibra_nexus_eval::Evaluator;

pub(super) const LIMIT: u64 = 256 * 1024 * 1024;
const READ: HostOp = HostOp::FsReadText;

fn recipe(
    name: &str,
    interface: HostInterface,
    provider: Provider,
    resource: Resource,
) -> Leaf {
    let policy = resource.source().map(|_| policy::decode(
        br#"{format = @scopePolicy.v1 family = @filesystem expression = {kind = @fileRule root = @notes prefix = [] depth = @tree actions = [@read] names = {kind = @suffix value = ".txt"}}}"#
    ).unwrap());
    let after = resource.source().cloned().into_iter().collect::<Vec<_>>();
    let limits = Limits::default();
    Leaf {
        name: LeafName::new(name),
        interface,
        optional: false,
        provider,
        recipe_identity: recipe_identity(
            provider,
            &resource,
            policy.as_ref(),
            &limits,
            &after,
        ),
        resource,
        policy,
        limits,
        after,
        span: ByteSpan::new(0, 0),
    }
}

fn plan() -> BindingPlan {
    BindingPlan {
        target: "@app".into(),
        leaves: vec![
            recipe(
                "@args",
                HostInterface::EnvReadArgs,
                Provider::EnvArgs,
                Resource::ProcessArguments,
            ),
            recipe(
                "@notes",
                READ.interface(),
                Provider::FsDirectory,
                Resource::ArgumentPath {
                    index: 0,
                    source: LeafName::new("@args"),
                },
            ),
        ],
    }
}

fn entity(interface: HostInterface) -> EntityRef {
    let owner = interface.owner();
    EntityRef::new(
        owner.path().trim_start_matches('@'),
        trace::declaration_identity(
            "std",
            "0.0.2",
            owner.module,
            "",
            "@interface",
            owner.name,
        ),
    )
    .unwrap()
}

/// The world answers startup normally. Only the read can have a corrupt completion.
struct World {
    driver: WorldDriver,
    answer: fn(Completion) -> Completion,
}

impl Driver for World {
    fn identity(&self, provider: Provider) -> Option<DriverIdentity> {
        self.driver.identity(provider)
    }

    fn acquire(&mut self, provider: Provider, resource: &Resolved) -> Acquire {
        self.driver.acquire(provider, resource)
    }

    fn release(&mut self, resource: ResourceId) -> Result<(), String> {
        self.driver.release(resource)
    }

    fn call(
        &mut self,
        resource: ResourceId,
        action: &Action<'_>,
        gate: &mut dyn Gate,
    ) -> Completion {
        let result = self.driver.call(resource, action, gate);
        if action.op == READ {
            (self.answer)(result)
        } else {
            result
        }
    }
}

pub(super) fn wrong_type(mut result: Completion) -> Completion {
    let Completion::Completed { reply, .. } = &mut result else {
        panic!("the read reached the driver")
    };
    assert!(matches!(reply, HostReply::Ok(HostOk::Text(_))));
    *reply = HostReply::Ok(HostOk::Names(vec!["hello".into()]));
    result
}

pub(super) struct Scenario {
    pub name: &'static str,
    pub origin: SourceOrigin,
    pub contents: String,
    pub answer: fn(Completion) -> Completion,
    pub stale: Option<GrantToken>,
}

pub(super) struct Observed {
    pub ending: Entered,
    pub trace: AuditTrace,
    pub dispatch: Dispatch,
    pub token: GrantToken,
}

impl Observed {
    pub(super) fn reads(&self) -> usize {
        self.trace.events.iter()
            .filter(|event| matches!(event, Event::Host(host) if host.phase == Phase::Entry))
            .count()
    }
}

struct Bound<F> {
    execute: F,
    token: Option<GrantToken>,
    stale: Option<GrantToken>,
}

impl<F: FnMut(GrantToken, u64, &mut dyn HostContext) -> Entered> Entry for Bound<F> {
    type Other = Infallible;

    fn enter(
        &mut self,
        bindings: &[(String, Option<GrantToken>)],
        first: u64,
        host: &mut dyn HostContext,
    ) -> Result<Entered, Infallible> {
        assert_eq!(first, 2);
        let token = bindings
            .iter()
            .find(|(name, _)| name == "@notes")
            .unwrap()
            .1
            .unwrap();
        self.token = Some(token);
        Ok((self.execute)(self.stale.unwrap_or(token), first, host))
    }
}

impl Scenario {
    pub(super) fn new(name: &'static str, origin: SourceOrigin) -> Self {
        Self {
            name,
            origin,
            contents: "hello".into(),
            answer: std::convert::identity,
            stale: None,
        }
    }

    pub(super) fn launch(
        &self,
        execute: impl FnMut(GrantToken, u64, &mut dyn HostContext) -> Entered,
    ) -> Observed {
        let world = format!(
            r#"{{format = @hostWorld.v2 directories = ["/notes"] files = ["/notes/a.txt" = "{}"] args = ["/notes"]}}"#,
            self.contents
        );
        let mut driver = World {
            driver: WorldDriver::new(&decode_world(None, world.as_bytes()).unwrap()),
            answer: self.answer,
        };
        let plan = plan();
        let inputs = LaunchInputs {
            plan: &plan,
            shape: &EntryShape {
                row: Row::new([entity(READ.interface())]).unwrap(),
                leaves: plan
                    .leaves
                    .iter()
                    .map(|leaf| EntryLeaf {
                        name: leaf.name.clone(),
                        interface: leaf.interface,
                        optional: false,
                    })
                    .collect(),
            },
            ceiling: &Row::new([
                entity(HostInterface::EnvReadArgs),
                entity(READ.interface()),
            ])
            .unwrap(),
            header: TraceHeader {
                revision: format!("sha256:{}", "0".repeat(64)),
                target: Some(plan.target.clone()),
                library: StdlibIdentity {
                    package: "std".into(),
                    version: "0.0.2".into(),
                },
            },
        };
        let mut bound = Bound {
            execute,
            token: None,
            stale: self.stale,
        };
        let mut watched = Watched {
            entry: &mut bound,
            dispatches: vec![],
        };
        let ran = launch(&inputs, &mut driver, &mut watched);
        let Ending::Entered(ending) = ran.ending else {
            panic!("launch failed: {:?}", ran.ending)
        };
        assert!(ran.log.is_empty());
        assert_eq!(ran.record.bindings.len(), 2);
        assert!(
            ran.record.bindings.iter().all(|binding| binding.status
                == vibra_host::startup::BindingStatus::Released)
        );
        let [dispatch] = watched.dispatches.as_slice() else {
            panic!("expected exactly one dispatch: {:?}", watched.dispatches)
        };
        assert_eq!((dispatch.op, dispatch.invocation), (READ, 3));
        let trace = trace::decode(None, trace::encode(&ran.trace).as_bytes()).unwrap();
        Observed {
            ending,
            trace,
            dispatch: *dispatch,
            token: bound.token.unwrap(),
        }
    }

    pub(super) fn step(
        &self,
        quota: u64,
        limit: u64,
        trap_next: bool,
    ) -> (Observed, Option<Value>) {
        let program = program(self.name, self.origin.clone(), trap_next);
        let eval = Evaluator::new(&program).unwrap();
        assert_eq!(eval.requirements().host_symbols, ["fs.readText"]);
        let observer = Observe {
            eval: eval.clone(),
            value: RefCell::new(None),
        };
        let params = eval.entry_params();
        let mut run = eval.entry(&params, quota, limit);
        run.code = &observer;
        let observed = self.launch(|token, first, host| {
            let mut ctx = Context::new(limit, 0, host);
            let ending =
                run.enter_in_at(&mut ctx, &[("@notes".into(), Some(token))], first);
            if matches!(ending, Entered::Returned(_)) {
                assert_eq!(ctx.live_size(), 0);
                assert_eq!(ctx.stats().yields, if quota == 1 { 3 } else { 0 });
            }
            ending
        });
        (observed, observer.value.into_inner())
    }
}

fn build(dst: u32, kind: ObjectKind, cell: u32) -> Inst {
    Inst::Build {
        dst: Slot(dst),
        kind,
        variant: 0,
        cells: vec![Slot(cell)],
    }
}

fn block(insts: Vec<Inst>, term: Terminator) -> Block {
    Block { insts, term }
}

fn returned(slot: u32) -> Terminator {
    Terminator::Return { value: Slot(slot) }
}

/// The declaration puts err first and reverses the FsError indices. A
/// successful pattern returns zero. An error returns its case index.
fn program(name: &str, origin: SourceOrigin, trap_next: bool) -> Program {
    let entry = Function::new(
        "main",
        1,
        false,
        5,
        vec![
            block(
                vec![
                    Inst::Constant {
                        dst: Slot(1),
                        constant: ConstId(0),
                    },
                    build(1, ObjectKind::List, 1),
                    build(1, ObjectKind::Wrapper, 1),
                    Inst::Plan {
                        dst: Slot(2),
                        function: FuncId(1),
                        captures: vec![Slot(0), Slot(1)],
                    },
                ],
                Terminator::Call {
                    callee: Callee::Plan {
                        plan: Slot(2),
                        origin: OriginId(1),
                    },
                    args: vec![],
                    dst: Slot(3),
                    resume: BlockId(1),
                },
            ),
            block(
                vec![Inst::Variant {
                    dst: Slot(4),
                    object: Slot(3),
                }],
                Terminator::Branch {
                    cond: Slot(4),
                    then_block: BlockId(2),
                    else_block: BlockId(3),
                },
            ),
            block(
                vec![
                    Inst::Scalar {
                        dst: Slot(0),
                        class: ScalarClass::I32,
                        bits: 0,
                    },
                    build(0, ObjectKind::Wrapper, 0),
                ],
                returned(0),
            ),
            block(
                vec![
                    Inst::Cell {
                        dst: Slot(0),
                        object: Slot(3),
                        index: 0,
                    },
                    Inst::Variant {
                        dst: Slot(1),
                        object: Slot(0),
                    },
                    build(1, ObjectKind::Wrapper, 1),
                ],
                returned(1),
            ),
        ],
    );
    let read = Terminator::Host {
        op: READ,
        grant: Slot(0),
        args: vec![Slot(1)],
        shape: ReplyShape {
            ok: 1,
            err: 0,
            cases: READ
                .row()
                .error
                .cases()
                .into_iter()
                .rev()
                .zip(0..)
                .collect(),
        },
        dst: Slot(2),
        resume: BlockId(1),
    };
    let next = if trap_next {
        Terminator::Trap {
            trap: Trap::InvalidCheckedProgram,
            origin: OriginId(1),
        }
    } else {
        returned(2)
    };
    let member = Function::new(
        "read",
        2,
        false,
        3,
        vec![block(vec![], read), block(vec![], next)],
    );
    Program::new(vec![entry, member], FuncId(0))
        .with_constants(vec![Constant::Str(name.into())])
        .with_origins(vec![origin])
        .with_entry_params(vec![EntryParam {
            leaf: "@notes".into(),
            optional: None,
        }])
}

/// Observe the complete Result before the next step, independently of the
/// code the entry's pattern returns. The probe takes no reference away.
struct Observe<'a> {
    eval: Evaluator<'a>,
    value: RefCell<Option<Value>>,
}

impl Code for Observe<'_> {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        let read = ctx.function() == Ok(1) && ctx.resume() == Ok(0);
        let step = self.eval.step(ctx);
        if read && matches!(step, Step::Continue) {
            assert_eq!(ctx.resume(), Ok(1));
            let result = ctx.slot(2).unwrap().as_ref().unwrap();
            let store = ctx.store();
            assert_eq!(store.kind(result), Ok(kind::VARIANT));
            assert_eq!(store.len(result), Ok(1));
            let payload = store.cell(result, 0).unwrap().as_ref().unwrap();
            let (case, field, value) = match store.variant(result).unwrap() {
                1 => {
                    assert_eq!(store.kind(payload), Ok(kind::STR));
                    ("ok", "value", Value::Str(store.text(payload).unwrap()))
                }
                0 => {
                    assert_eq!(store.kind(payload), Ok(kind::VARIANT));
                    assert_eq!(store.len(payload), Ok(0));
                    let index = store.variant(payload).unwrap() as usize;
                    let case = READ
                        .row()
                        .error
                        .cases()
                        .into_iter()
                        .rev()
                        .nth(index)
                        .unwrap();
                    (
                        "err",
                        "error",
                        Value::Variant {
                            case: case.into(),
                            fields: vec![],
                        },
                    )
                }
                other => panic!("invalid Result index {other}"),
            };
            assert!(
                self.value
                    .replace(Some(Value::Variant {
                        case: case.into(),
                        fields: vec![(field.into(), value)]
                    }))
                    .is_none()
            );
        } else if read {
            assert!(matches!(step, Step::Trap | Step::Exhausted));
            assert_eq!(ctx.resume(), Ok(0));
            assert_eq!(ctx.slot(2), Ok(vibra_nexus::Cell::EMPTY));
        }
        step
    }
}
