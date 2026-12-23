//! The grant, the request, and the commit on a real broker and world.
#![allow(clippy::panic)]

#[path = "../support/host.rs"]
mod support;

use support::{LIMIT, Scenario, wrong_type};
use vibra_exec::HOST_ROWS;
use vibra_host::driver::Completion;
use vibra_host::trace::Event;
use vibra_ir::arena::{class, kind};
use vibra_ir::authority::{
    Entered, GrantToken, HostArgument, HostCompletion, HostContext, HostErrorCase,
    HostFault, HostFsKind, HostOk, HostReply, HostRequest, Issued, NarrowRequest,
    Narrowed, Receipt,
};
use vibra_ir::external::host::{
    HostErrorType, HostOp, HostType, SHARED_ERROR_CASES, TestWorldOp,
};
use vibra_ir::{Trap, Value};
use vibra_nexus::reply::ReplyShape;
use vibra_nexus::{Cell, Context, Halt, UNBOUNDED};

use super::origin;

const TOKEN: GrantToken = GrantToken::new(3, 8, 1);

/// Check the borrowed request independently of the selected reply.
struct Responder {
    op: HostOp,
    commits: u32,
    swap_clock: bool,
    failure: Option<HostErrorCase>,
    calls: u32,
}

impl HostContext for Responder {
    fn host(&mut self, request: HostRequest<'_>) -> Result<HostCompletion, HostFault> {
        self.calls += 1;
        assert_eq!(request.grant, TOKEN);
        assert_eq!(request.op, self.op);
        let row = self.op.row();
        assert_eq!(request.arguments.len(), row.parameters.len());
        for (arg, param) in request.arguments.iter().zip(row.parameters) {
            match param.ty {
                HostType::U64 => assert_eq!(*arg, HostArgument::Count(4)),
                HostType::Bytes => assert_eq!(*arg, HostArgument::Bytes(&[0, 255])),
                HostType::Str => assert_eq!(*arg, HostArgument::Text("λ")),
                HostType::RelativePath => {
                    assert_eq!(*arg, HostArgument::Path(&["λ".into()]))
                }
                other => panic!("uncovered parameter {other:?}"),
            }
        }
        if let Some(case) = self.failure {
            return Ok(HostCompletion {
                receipt: (case.case() == "outcomeUnknown")
                    .then_some(Receipt::new(3, 1)),
                reply: HostReply::Err(case),
            });
        }
        let ok = match row.ok {
            HostType::Str => HostOk::Text("hé".into()),
            HostType::Bytes => HostOk::Bytes(vec![1, 0, 255, 3]),
            HostType::Void => HostOk::Void,
            HostType::List(&HostType::Str) => {
                HostOk::Names(vec!["a".into(), "β".into()])
            }
            HostType::FsMetadata => HostOk::Metadata {
                kind: HostFsKind::File,
                size: 4,
            },
            HostType::I64 if self.swap_clock => HostOk::U64(0),
            HostType::U64 if self.swap_clock => HostOk::I64(0),
            HostType::I64 => HostOk::I64(-1),
            HostType::U64 => HostOk::U64(5),
            other => panic!("uncovered result {other:?}"),
        };
        Ok(HostCompletion {
            reply: HostReply::Ok(ok),
            receipt: Some(Receipt::new(3, 1)),
        })
    }

    fn commit(&mut self, receipt: Receipt) -> Result<(), HostFault> {
        assert_eq!(receipt, Receipt::new(3, 1));
        self.commits += 1;
        Ok(())
    }

    fn narrow(&mut self, _: NarrowRequest<'_>) -> Result<Narrowed, HostFault> {
        panic!("unexpected narrowing")
    }

    fn test_world(
        &mut self,
        _: TestWorldOp,
        _: GrantToken,
        _: &[Value],
        _: u64,
    ) -> Result<Issued, HostFault> {
        panic!("unexpected test world")
    }
}

fn check_payload(ctx: &mut Context<'_>, ty: HostType) {
    let result = ctx.slot(3).unwrap().as_ref().unwrap();
    let store = ctx.store();
    assert_eq!(store.kind(result), Ok(kind::VARIANT));
    assert_eq!(store.variant(result), Ok(1));
    let payload = store.cell(result, 0).unwrap();
    match ty {
        HostType::I64 => assert_eq!(payload, Cell::i64(u64::MAX)),
        HostType::U64 => assert_eq!(payload, Cell::i64(5)),
        HostType::Void => assert_eq!(payload, Cell::EMPTY),
        HostType::Str => {
            assert_eq!(store.text(payload.as_ref().unwrap()).unwrap(), "hé")
        }
        HostType::Bytes => assert_eq!(
            store.byte_values(payload.as_ref().unwrap()).unwrap(),
            [1, 0, 255, 3]
        ),
        HostType::List(&HostType::Str) => {
            let list = payload.as_ref().unwrap();
            assert_eq!(store.kind(list), Ok(kind::LIST));
            assert_eq!(store.len(list), Ok(2));
            for (index, expected) in [(0, "a"), (1, "β")] {
                let text = store.cell(list, index).unwrap().as_ref().unwrap();
                assert_eq!(store.kind(text), Ok(kind::STR));
                assert_eq!(store.text(text).unwrap(), expected);
            }
        }
        HostType::FsMetadata => {
            let record = payload.as_ref().unwrap();
            assert_eq!(store.kind(record), Ok(kind::RECORD));
            let tag = store.cell(record, 0).unwrap().as_ref().unwrap();
            assert_eq!(store.variant(tag), Ok(0));
            assert_eq!(store.cell(record, 1), Ok(Cell::i64(4)));
        }
        other => panic!("unexpected success for {other:?}"),
    }
}

fn install_request(ctx: &mut Context<'_>, op: HostOp) -> Vec<u32> {
    let row = op.row();
    let grant = ctx.install_grant(TOKEN).unwrap();
    ctx.set_slot(0, grant).unwrap();
    let mut args = Vec::new();
    for (slot, param) in (1..).zip(row.parameters) {
        match param.ty {
            HostType::U64 => ctx.scalar(slot, class::I64, 4).unwrap(),
            HostType::Bytes => ctx.constant_bytes(slot, &[0, 255]).unwrap(),
            HostType::Str => ctx.constant_text(slot, kind::STR, "λ").unwrap(),
            HostType::RelativePath => {
                ctx.constant_text(slot, kind::STR, "λ").unwrap();
                ctx.build(slot, kind::LIST, 0, &[slot]).unwrap();
                ctx.build(slot, kind::WRAPPER, 0, &[slot]).unwrap();
            }
            other => panic!("unexpected operand {other:?}"),
        }
        args.push(slot);
    }
    args
}

#[test]
fn swapped_clock_tags_never_commit_or_resume() {
    for op in [HostOp::TimeNowWall, HostOp::TimeNowMonotonic] {
        let mut driver = Responder {
            op,
            commits: 0,
            failure: None,
            calls: 0,
            swap_clock: true,
        };
        let mut ctx = Context::new(LIMIT, 0, &mut driver);
        ctx.enter(0, 2).unwrap();
        let grant = ctx.install_grant(TOKEN).unwrap();
        ctx.set_slot(0, grant).unwrap();
        let cases = op
            .row()
            .error
            .cases()
            .into_iter()
            .zip(0..)
            .collect::<Vec<_>>();
        let shape = ReplyShape {
            ok: 1,
            err: 0,
            cases: &cases,
        };
        let live = ctx.live_size();
        assert_eq!(ctx.host(op, 0, &[], shape, 1, 5), Err(Halt::Trap));
        assert_eq!(ctx.trap_record().unwrap().trap, Trap::InvalidHostValue);
        assert_eq!(ctx.resume(), Ok(0));
        assert_eq!(ctx.slot(1), Ok(Cell::EMPTY));
        assert_eq!(ctx.live_size(), live);
        assert_eq!(driver.commits, 0);
    }
}

#[test]
fn host_rows_are_exactly_the_operations_the_argument_reader_and_reply_writer_cover() {
    let mut covered = Vec::new();
    for op in HostOp::ALL {
        let row = op.row();
        let mut driver = Responder {
            op,
            commits: 0,
            failure: None,
            calls: 0,
            swap_clock: false,
        };
        let mut ctx = Context::new(LIMIT, 0, &mut driver);
        ctx.enter(0, 4).unwrap();
        let args = install_request(&mut ctx, op);
        let cases = row.error.cases().into_iter().zip(0..).collect::<Vec<_>>();
        let shape = ReplyShape {
            ok: 1,
            err: 0,
            cases: &cases,
        };
        match ctx.host(op, 0, &args, shape, 3, 5) {
            Ok(()) => {
                assert_eq!(ctx.resume(), Ok(5));
                check_payload(&mut ctx, row.ok);
                ctx.drop_slot(3).unwrap();
                ctx.scalar(3, class::I32, 0).unwrap();
                assert_eq!(ctx.ret(3), Ok(true));
                assert_eq!(ctx.live_size(), 0);
                assert_eq!(driver.commits, 1);
                covered.push(op);
            }
            Err(Halt::Trap) => {
                assert_eq!(ctx.resume(), Ok(0));
                assert_eq!(ctx.trap_record().unwrap().trap, Trap::InvalidHostValue);
                assert_eq!(driver.commits, 0);
            }
            Err(Halt::Exhausted) => panic!("unexpected exhaustion for {op:?}"),
            Err(Halt::Reductions | Halt::Failed) => {
                panic!("a host transfer is no assertion: {op:?}")
            }
        }
    }
    assert_eq!(covered.len(), HOST_ROWS.len());
    for op in covered {
        assert!(HOST_ROWS.contains(&op), "{op:?}");
    }
}

#[test]
fn the_reply_shape_decides_the_indices() {
    for (name, code, events) in
        [("a.txt", 0, 1), ("missing.txt", 10, 1), ("a.bin", 3, 0)]
    {
        let case = Scenario::new(name, origin(42));
        for quota in [1, UNBOUNDED] {
            let (observed, reply) = case.step(quota, LIMIT, false);
            assert!(reply.is_some());
            assert_eq!(observed.ending, Entered::Returned(code), "{name}");
            assert_eq!(observed.reads(), events);
        }
    }
}

#[test]
fn atk_native_commit_after_advance_keeps_the_event_of_a_trapped_run() {
    let case = Scenario::new("a.txt", origin(42));
    for quota in [1, UNBOUNDED] {
        let (observed, reply) = case.step(quota, LIMIT, true);
        assert!(reply.is_some());
        assert!(matches!(observed.ending, Entered::Trap {
            trap: Trap::InvalidCheckedProgram, origin: Some(ref at), ..
        } if at == &case.origin));
        assert_eq!(observed.reads(), 1);
        let Some(Event::Host(read)) = observed.trace.events.last() else {
            panic!("the completed read stays in the audit trace")
        };
        assert_eq!((read.invocation, read.parent), (3, Some(2)));
        assert_eq!(read.origin.as_ref(), Some(&case.origin));
        assert_eq!(read.op, observed.dispatch.op);
    }
}

#[test]
fn atk_native_reply_too_large_no_event() {
    let mut case = Scenario::new("a.txt", origin(42));
    case.contents = "x".repeat(1024 * 1024);
    let limit = 64 * 1024;
    for quota in [1, UNBOUNDED] {
        let (observed, reply) = case.step(quota, limit, false);
        assert_eq!(observed.ending, Entered::MemoryExhausted);
        assert_eq!(observed.reads(), 0);
        assert_eq!(reply, None);
        assert!(observed.dispatch.room < case.contents.len() as u64);
        assert!((1..limit).contains(&observed.dispatch.room));
    }
}

#[test]
fn a_driver_fault_or_malformed_reply_traps_at_the_await() {
    let mut case = Scenario::new("a.txt", origin(42));
    for answer in [wrong_type as fn(Completion) -> Completion, |_| {
        Completion::Refused
    }] {
        case.answer = answer;
        let (observed, reply) = case.step(1, LIMIT, false);
        assert!(matches!(observed.ending, Entered::Trap {
            trap: Trap::InvalidHostValue, origin: Some(ref at), ..
        } if at == &case.origin));
        assert_eq!(observed.reads(), 0);
        assert_eq!(reply, None);
    }
}

#[test]
fn atk_native_grant_stale() {
    let mut case = Scenario::new("a.txt", origin(42));
    let (previous, _) = case.step(1, LIMIT, false);
    assert_eq!(previous.ending, Entered::Returned(0));
    // The launch has released its resources. Only the retired token is
    // installed into the new context's sealed object.
    case.stale = Some(previous.token);
    let (observed, reply) = case.step(1, LIMIT, false);
    assert_ne!(observed.token.context(), previous.token.context());
    assert!(matches!(observed.ending, Entered::Trap {
        trap: Trap::InvalidHostValue, origin: Some(ref at), ..
    } if at == &case.origin));
    assert_eq!(observed.reads(), 0);
    assert_eq!(reply, None);
}

#[test]
fn shared_failures_resume_once_and_foreign_errors_never_publish() {
    assert_eq!(HOST_ROWS.len(), 17);
    for &op in HOST_ROWS {
        let error = op.row().error;
        let cases = error.cases().into_iter().rev().zip(0..).collect::<Vec<_>>();
        let shape = ReplyShape {
            ok: 1,
            err: 0,
            cases: &cases,
        };
        let foreign = if error == HostErrorType::Io {
            HostErrorType::Fs
        } else {
            HostErrorType::Io
        };
        for (ty, name) in SHARED_ERROR_CASES
            .map(|name| (error, name))
            .into_iter()
            .chain([(foreign, "outcomeUnknown")])
        {
            let mut driver = Responder {
                op,
                calls: 0,
                commits: 0,
                swap_clock: false,
                failure: Some(HostErrorCase::new(ty, name).unwrap()),
            };
            let mut ctx = Context::new(LIMIT, 0, &mut driver);
            ctx.enter(0, 4).unwrap();
            let args = install_request(&mut ctx, op);
            let live = ctx.live_size();
            let transfer = Context::host(&mut ctx, op, 0, &args, shape, 3, 5);
            if ty == foreign {
                assert_eq!(transfer, Err(Halt::Trap));
                assert_eq!(ctx.trap_record().unwrap().trap, Trap::InvalidHostValue);
                assert_eq!(ctx.resume(), Ok(0));
                assert_eq!(ctx.slot(3), Ok(Cell::EMPTY));
            } else {
                assert_eq!(transfer, Ok(()), "{op:?} {name}");
                assert_eq!(ctx.resume(), Ok(5));
                let result = ctx.slot(3).unwrap().as_ref().unwrap();
                let store = ctx.store();
                assert_eq!(store.variant(result), Ok(shape.err));
                let tag = store.cell(result, 0).unwrap().as_ref().unwrap();
                assert_eq!(store.len(tag), Ok(0));
                let index = store.variant(tag).unwrap() as usize;
                assert_eq!(cases[index].0, name);
                ctx.drop_slot(3).unwrap();
            }
            assert_eq!(ctx.live_size(), live);
            ctx.scalar(3, class::I32, 0).unwrap();
            assert_eq!(ctx.ret(3), Ok(true));
            assert_eq!(ctx.live_size(), 0);
            assert_eq!(driver.calls, 1);
            assert_eq!(
                driver.commits,
                u32::from(ty == error && name == "outcomeUnknown")
            );
        }
    }
}

#[test]
fn unknown_completion_survives_a_yield_without_retry() {
    let mut case = Scenario::new("a.txt", origin(42));
    case.answer = |mut completion| {
        let Completion::Completed { reply, .. } = &mut completion else {
            panic!("expected the submitted read")
        };
        *reply = HostReply::Err(
            HostErrorCase::new(HostErrorType::Fs, "outcomeUnknown").unwrap(),
        );
        completion
    };
    for quota in [1, UNBOUNDED] {
        // Scenario also checks exactly one dispatch, resume and storage balance.
        let (observed, reply) = case.step(quota, LIMIT, false);
        assert_eq!(observed.ending, Entered::Returned(0));
        assert_eq!(observed.reads(), 1);
        assert_eq!(
            reply,
            Some(Value::Variant {
                case: "err".into(),
                fields: vec![(
                    "error".into(),
                    Value::Variant {
                        case: "outcomeUnknown".into(),
                        fields: vec![]
                    }
                )]
            })
        );
    }
}
