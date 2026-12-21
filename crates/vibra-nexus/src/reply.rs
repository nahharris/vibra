//! The values at the host boundary. Arguments borrow the contents read
//! from the frame. A reply becomes one owned arena value, including the
//! result variant and all its children.

use vibra_ir::arena::{STRIDE_CELLS, class, kind};
use vibra_ir::authority::{HostArgument, HostOk, HostReply};
use vibra_ir::external::host::{HostRow, HostType};

use crate::intrinsic::names_of;
use crate::{Cell, Ref, Store, StoreError};

/// The checked variant indices of the result and its error type, borrowed
/// for the duration of a single [`crate::Context::host`] transfer.
#[derive(Clone, Copy, Debug)]
pub struct ReplyShape<'a> {
    /// The index of `Result.ok`.
    pub ok: u32,
    /// The index of `Result.err`.
    pub err: u32,
    /// Each registered error name and its index in the checked declaration.
    pub cases: &'a [(&'a str, u32)],
}

type Done<T> = Result<T, StoreError>;

/// Storage for the arguments of one request. No cell changes ownership.
pub(crate) enum Operand {
    Text(String),
    Bytes(Vec<u8>),
    Path(Vec<String>),
    Count(u64),
}

impl Operand {
    pub(crate) fn read(store: &Store, ty: HostType, cell: Cell) -> Done<Self> {
        if ty == HostType::U64 && cell.class == class::I64 {
            return Ok(Self::Count(cell.bits));
        }
        let value = cell.as_ref().ok_or(StoreError::Fault)?;
        match (ty, store.kind(value)?) {
            (HostType::Str, kind::STR) => Ok(Self::Text(store.text(value)?)),
            (HostType::Bytes, kind::BYTES) => {
                Ok(Self::Bytes(store.byte_values(value)?))
            }
            (HostType::RelativePath, kind::WRAPPER) if store.len(value)? == 1 => {
                Ok(Self::Path(names_of(store, store.cell(value, 0)?)?))
            }
            _ => Err(StoreError::Fault),
        }
    }

    pub(crate) fn borrow(&self) -> HostArgument<'_> {
        match self {
            Self::Text(text) => HostArgument::Text(text),
            Self::Bytes(bytes) => HostArgument::Bytes(bytes),
            Self::Path(names) => HostArgument::Path(names),
            Self::Count(count) => HostArgument::Count(*count),
        }
    }
}

/// Fixture values are bounded-depth lists, dictionaries (lists of pairs)
/// and strings. A directory key is the checked RelativePath wrapper.
pub(crate) fn fixtures(
    store: &Store,
    op: vibra_ir::external::host::TestWorldOp,
    cells: &[Cell],
) -> Done<Vec<vibra_ir::Value>> {
    use vibra_ir::{Value, external::host::TestWorldOp};
    let object = |cell: Cell, kind| {
        let value = cell.as_ref().ok_or(StoreError::Fault)?;
        if store.kind(value)? != kind {
            return Err(StoreError::Fault);
        }
        Ok(value)
    };
    let text = |cell| store.text(object(cell, kind::STR)?).map(Value::Str);
    let list = |cell| {
        let list = object(cell, kind::LIST)?;
        (0..store.len(list)?)
            .map(|i| store.cell(list, i))
            .collect::<Done<Vec<_>>>()
    };
    let dict = |cell, path| {
        list(cell)?
            .into_iter()
            .map(|pair| {
                let pair = object(pair, kind::TUPLE)?;
                if store.len(pair)? != 2 {
                    return Err(StoreError::Fault);
                }
                let key = store.cell(pair, 0)?;
                let key = if path {
                    let Operand::Path(names) =
                        Operand::read(store, HostType::RelativePath, key)?
                    else {
                        return Err(StoreError::Fault);
                    };
                    Value::Wrapper(Box::new(Value::List(
                        names.into_iter().map(Value::Str).collect(),
                    )))
                } else {
                    text(key)?
                };
                Ok((key, text(store.cell(pair, 1)?)?))
            })
            .collect::<Done<Vec<_>>>()
            .map(Value::Dict)
    };
    match (op, cells) {
        (TestWorldOp::Directory, [files]) => Ok(vec![dict(*files, true)?]),
        (TestWorldOp::Streams, [input]) => Ok(vec![text(*input)?]),
        (TestWorldOp::Environment, [args, vars]) => Ok(vec![
            Value::List(list(*args)?.into_iter().map(text).collect::<Done<_>>()?),
            dict(*vars, false)?,
        ]),
        (TestWorldOp::Clocks | TestWorldOp::Random | TestWorldOp::Output, []) => {
            Ok(vec![])
        }
        _ => Err(StoreError::Fault),
    }
}

/// A partially filled list owns every string already installed in it.
fn strings(store: &mut Store, names: &[String]) -> Done<Ref> {
    let len = u32::try_from(names.len()).map_err(|_| StoreError::Exhausted)?;
    let list = store.alloc(kind::LIST, STRIDE_CELLS, len, 0)?;
    for (index, name) in (0..len).zip(names) {
        let text = match store.new_text(kind::STR, name) {
            Ok(text) => text,
            Err(error) => {
                store.release(list)?;
                return Err(error);
            }
        };
        store.set_cell(list, index, Cell::reference(text))?;
    }
    Ok(list)
}

fn success(store: &mut Store, ty: HostType, ok: HostOk) -> Done<Cell> {
    let value = match (ty, ok) {
        (HostType::I64, HostOk::I64(time)) => {
            return Ok(Cell::i64(time.cast_unsigned()));
        }
        (HostType::U64, HostOk::U64(time)) => return Ok(Cell::i64(time)),
        (HostType::Void, HostOk::Void) => return Ok(Cell::EMPTY),
        (HostType::Str, HostOk::Text(text)) => store.new_text(kind::STR, &text)?,
        (HostType::Bytes, HostOk::Bytes(bytes)) => {
            store.new_bytes(kind::BYTES, &bytes)?
        }
        (HostType::List(&HostType::Str), HostOk::Names(names)) => {
            strings(store, &names)?
        }
        _ => return Err(StoreError::Fault),
    };
    Ok(Cell::reference(value))
}

/// Accept the whole reply before publishing it to the frame. A payload
/// that fits on its own may still leave too little room for the result.
pub(crate) fn accept(
    store: &mut Store,
    row: &HostRow,
    shape: ReplyShape<'_>,
    reply: HostReply,
) -> Done<Cell> {
    let (variant, payload) = match reply {
        HostReply::Ok(ok) => (shape.ok, success(store, row.ok, ok)?),
        HostReply::Err(case) if case.error() == row.error => {
            let &(_, index) = shape
                .cases
                .iter()
                .find(|(name, _)| *name == case.case())
                .ok_or(StoreError::Fault)?;
            let error = store.alloc(kind::VARIANT, STRIDE_CELLS, 0, index)?;
            (shape.err, Cell::reference(error))
        }
        HostReply::Err(_) => return Err(StoreError::Fault),
    };
    let result = match store.alloc(kind::VARIANT, STRIDE_CELLS, 1, variant) {
        Ok(result) => result,
        Err(error) => {
            store.drop_cell(payload)?;
            return Err(error);
        }
    };
    store.set_cell(result, 0, payload)?;
    Ok(Cell::reference(result))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]

    use std::cell::Cell as Observed;
    use vibra_ir::authority::{
        GrantToken, HostCompletion, HostContext, HostErrorCase, HostFault, HostRequest,
        Issued, NarrowRequest, Narrowed, Receipt,
    };
    use vibra_ir::external::host::{HostErrorType, HostOp, TestWorldOp};
    use vibra_ir::{Trap, Value};

    use super::*;
    use crate::{Context, Halt};

    const TOKEN: GrantToken = GrantToken::new(4, 2, 1);
    const READ: HostOp = HostOp::FsReadText;

    #[test]
    fn clock_replies_preserve_bits_and_reject_swapped_tags() {
        let shape = ReplyShape {
            ok: 0,
            err: 1,
            cases: &[],
        };
        for (op, good, wrong, bits) in [
            (
                HostOp::TimeNowWall,
                HostOk::I64(i64::MIN),
                HostOk::U64(0),
                1 << 63,
            ),
            (
                HostOp::TimeNowMonotonic,
                HostOk::U64(u64::MAX),
                HostOk::I64(0),
                u64::MAX,
            ),
        ] {
            let mut store = Store::new(1024);
            assert_eq!(
                accept(&mut store, &op.row(), shape, HostReply::Ok(wrong)),
                Err(StoreError::Fault)
            );
            assert_eq!(store.live_size(), 0);
            let result =
                accept(&mut store, &op.row(), shape, HostReply::Ok(good)).unwrap();
            assert_eq!(store.cell(result.as_ref().unwrap(), 0), Ok(Cell::i64(bits)));
            store.drop_cell(result).unwrap();
            assert_eq!(store.live_size(), 0);
        }
    }

    struct Watch<'a> {
        resume: &'a Observed<u32>,
        calls: Vec<(&'static str, u32)>,
        op: HostOp,
        reply: HostReply,
    }

    impl HostContext for Watch<'_> {
        fn host(
            &mut self,
            request: HostRequest<'_>,
        ) -> Result<HostCompletion, HostFault> {
            self.calls.push(("host", self.resume.get()));
            assert_eq!(request.grant, TOKEN);
            assert_eq!(request.op, self.op);
            match self.op {
                READ => assert_eq!(
                    request.arguments,
                    &[HostArgument::Path(&["a.txt".into()])]
                ),
                HostOp::IoStdinBytes => {
                    assert_eq!(request.arguments, &[HostArgument::Count(3)])
                }
                HostOp::IoStderrBytes => assert_eq!(
                    request.arguments,
                    &[HostArgument::Bytes(&[0, 128, 255])]
                ),
                _ => panic!("unexpected operation"),
            }
            Ok(HostCompletion {
                reply: self.reply.clone(),
                receipt: Some(Receipt::new(4, 9)),
            })
        }

        fn commit(&mut self, receipt: Receipt) -> Result<(), HostFault> {
            assert_eq!(receipt, Receipt::new(4, 9));
            self.calls.push(("commit", self.resume.get()));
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

    #[test]
    fn stream_receipt_requires_the_whole_result_and_resume() {
        let bytes = [0, 128, 255];
        let mut measure = Store::new(1024);
        measure.new_bytes(kind::BYTES, &bytes).unwrap();
        let payload_size = measure.live_size();
        let shape = ReplyShape {
            ok: 0,
            err: 1,
            cases: &[],
        };
        let resume = Observed::new(0);
        let mut watch = Watch {
            op: HostOp::IoStdinBytes,
            resume: &resume,
            calls: vec![],
            reply: HostReply::Ok(HostOk::Bytes(bytes.to_vec())),
        };
        // Measure the frame and sealed receiver without assuming a layout.
        let prepare = |ctx: &mut Context<'_>| {
            ctx.enter(0, 3).unwrap();
            let grant = ctx.install_grant(TOKEN).unwrap();
            ctx.set_slot(0, grant).unwrap();
            ctx.set_slot(1, Cell::i64(3)).unwrap();
            ctx.live_size()
        };
        let base = prepare(&mut Context::new(1024, 0, &mut watch));
        let mut ctx = Context::new(base + payload_size, 0, &mut watch);
        prepare(&mut ctx);
        ctx.resume_probe = Some(&resume);
        assert_eq!(
            Context::host(&mut ctx, HostOp::IoStdinBytes, 0, &[1], shape, 2, 7),
            Err(Halt::Exhausted)
        );
        assert_eq!(ctx.peak_size(), base + payload_size);
        assert_eq!(ctx.live_size(), base);
        assert_eq!(ctx.slot(2), Ok(Cell::EMPTY));
        assert_eq!(ctx.resume(), Ok(0));
        assert_eq!(watch.calls, [("host", 0)]);

        watch.op = HostOp::IoStderrBytes;
        watch.reply = HostReply::Ok(HostOk::Void);
        let mut ctx = Context::new(1024, 0, &mut watch);
        prepare(&mut ctx);
        ctx.constant_bytes(1, &bytes).unwrap();
        ctx.resume_probe = Some(&resume);
        Context::host(&mut ctx, HostOp::IoStderrBytes, 0, &[1], shape, 2, 7).unwrap();
        assert_eq!(ctx.resume(), Ok(7));
        assert_eq!(watch.calls, [("host", 0), ("host", 0), ("commit", 7)]);
    }

    fn read(watch: &mut Watch<'_>, stale: bool, expected: Result<(), Halt>) {
        let resume = watch.resume;
        let mut ctx = Context::new(1024, 0, watch);
        ctx.enter(0, 3).unwrap();
        resume.set(ctx.resume().unwrap());
        ctx.resume_probe = Some(resume);
        let grant = ctx.install_grant(TOKEN).unwrap();
        let receiver = if stale {
            Cell::reference(ctx.store().seal_grant(1).unwrap())
        } else {
            grant
        };
        ctx.set_slot(0, receiver).unwrap();
        ctx.constant_text(1, kind::STR, "a.txt").unwrap();
        ctx.build(1, kind::LIST, 0, &[1]).unwrap();
        ctx.build(1, kind::WRAPPER, 0, &[1]).unwrap();
        let path = ctx.slot(1).unwrap();
        let live = ctx.live_size();
        let cases = READ
            .row()
            .error
            .cases()
            .into_iter()
            .zip(0..)
            .collect::<Vec<_>>();
        let shape = ReplyShape {
            ok: 0,
            err: 1,
            cases: &cases,
        };
        assert_eq!(
            Context::host(&mut ctx, READ, 0, &[1], shape, 2, 7),
            expected
        );
        assert_eq!(ctx.slot(0), Ok(receiver));
        assert_eq!(ctx.slot(1), Ok(path));
        if expected.is_ok() {
            assert_eq!(ctx.resume(), Ok(7));
            assert!(ctx.slot(2).unwrap().as_ref().is_some());
            assert_eq!(ctx.trap(Trap::InvalidCheckedProgram, 2), Halt::Trap);
        } else {
            assert_eq!(ctx.resume(), Ok(0));
            assert_eq!(ctx.slot(2), Ok(Cell::EMPTY));
            assert_eq!(ctx.live_size(), live);
            assert_eq!(
                ctx.trap_record().map(|record| record.trap),
                (expected == Err(Halt::Trap)).then_some(Trap::InvalidHostValue)
            );
        }
    }

    #[test]
    fn atk_native_commit_after_advance() {
        let mut watch = Watch {
            op: READ,
            resume: &Observed::new(0),
            calls: vec![],
            reply: HostReply::Ok(HostOk::Text("hello".into())),
        };
        read(&mut watch, false, Ok(()));
        assert_eq!(watch.calls, [("host", 0), ("commit", 7)]);
    }

    #[test]
    fn atk_native_grant_stale_index() {
        let mut watch = Watch {
            op: READ,
            resume: &Observed::new(0),
            calls: vec![],
            reply: HostReply::Ok(HostOk::Text("hello".into())),
        };
        read(&mut watch, true, Err(Halt::Trap));
        assert!(watch.calls.is_empty());
    }

    #[test]
    fn a_bad_or_unaffordable_reply_never_advances_or_commits() {
        for (reply, halt) in [
            (HostReply::Ok(HostOk::Names(vec![])), Halt::Trap),
            (
                HostReply::Err(
                    HostErrorCase::new(HostErrorType::Io, "denied").unwrap(),
                ),
                Halt::Trap,
            ),
            (
                HostReply::Ok(HostOk::Text("x".repeat(1024))),
                Halt::Exhausted,
            ),
        ] {
            let mut watch = Watch {
                op: READ,
                resume: &Observed::new(0),
                calls: vec![],
                reply,
            };
            read(&mut watch, false, Err(halt));
            assert_eq!(watch.calls, [("host", 0)]);
            watch.reply = HostReply::Ok(HostOk::Text("next".into()));
            read(&mut watch, false, Ok(()));
            assert_eq!(watch.calls, [("host", 0), ("host", 0), ("commit", 7)]);
        }
    }

    #[test]
    fn a_case_absent_from_the_shape_is_a_defect() {
        let mut store = Store::new(1024);
        let shape = ReplyShape {
            ok: 0,
            err: 1,
            cases: &[("other", 0)],
        };
        let missing = HostErrorCase::new(HostErrorType::Fs, "notFound").unwrap();
        assert_eq!(
            accept(&mut store, &READ.row(), shape, HostReply::Err(missing)),
            Err(StoreError::Fault)
        );
        assert_eq!(store.live_size(), 0);
    }

    #[test]
    fn exhaustion_returns_every_part_of_a_list_or_result() {
        let shape = ReplyShape {
            ok: 1,
            err: 0,
            cases: &[],
        };
        let row = HostOp::EnvReadArgs.row();
        for limit in [96, 128] {
            let mut store = Store::new(limit);
            let reply = HostReply::Ok(HostOk::Names(vec!["a".into(), "b".into()]));
            assert_eq!(
                accept(&mut store, &row, shape, reply),
                Err(StoreError::Exhausted)
            );
            assert_eq!(store.live_size(), 0);
        }
    }
}
