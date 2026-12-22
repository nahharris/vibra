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

fn object(store: &Store, cell: Cell, expected: u8) -> Done<Ref> {
    let value = cell.as_ref().ok_or(StoreError::Fault)?;
    if store.kind(value)? != expected {
        return Err(StoreError::Fault);
    }
    Ok(value)
}

pub(crate) fn path(store: &Store, cell: Cell) -> Done<Vec<String>> {
    match Operand::read(store, HostType::RelativePath, cell)? {
        Operand::Path(names) => Ok(names),
        _ => Err(StoreError::Fault),
    }
}

pub(crate) fn limits(
    store: &Store,
    cell: Cell,
) -> Done<vibra_ir::authority::GrantLimits> {
    let record = object(store, cell, kind::RECORD)?;
    if store.len(record)? != 3 {
        return Err(StoreError::Fault);
    }
    let bound = |index| {
        let option = object(store, store.cell(record, index)?, kind::VARIANT)?;
        match (store.variant(option)?, store.len(option)?) {
            (0, 0) => Ok(None),
            (1, 1) => {
                let count = store.cell(option, 0)?;
                if count.class != class::I64 {
                    return Err(StoreError::Fault);
                }
                Ok(Some(count.bits))
            }
            _ => Err(StoreError::Fault),
        }
    };
    Ok(vibra_ir::authority::GrantLimits {
        invocations: bound(0)?,
        input_bytes: bound(1)?,
        output_bytes: bound(2)?,
    })
}

// Decode in declaration order. Only the broker normalizes a policy and
// decides its complexity, so even deeply nested input uses a work list.
pub(crate) fn policy(store: &Store, cell: Cell) -> Done<vibra_ir::Value> {
    use Shape::{List, Names, Path, Policy, Tag, Text};
    use vibra_ir::Value;
    #[derive(Clone, Copy)]
    enum Shape {
        Policy,
        Names,
        Tag(&'static [&'static str]),
        Path,
        Text,
        List(&'static Shape),
    }
    enum Task {
        Read(Shape, Cell),
        FinishList(usize),
        FinishCase(&'static str, &'static [(&'static str, Shape)]),
    }
    let mut tasks = vec![Task::Read(Policy, cell)];
    let mut values = Vec::new();
    while let Some(task) = tasks.pop() {
        match task {
            Task::Read(Path, value) => values.push(Value::Wrapper(Box::new(
                Value::List(path(store, value)?.into_iter().map(Value::Str).collect()),
            ))),
            Task::Read(Text, value) => {
                values.push(Value::Str(store.text(object(store, value, kind::STR)?)?))
            }
            Task::Read(List(element), value) => {
                let list = object(store, value, kind::LIST)?;
                tasks.push(Task::FinishList(values.len()));
                for i in (0..store.len(list)?).rev() {
                    tasks.push(Task::Read(*element, store.cell(list, i)?));
                }
            }
            Task::Read(shape, value) => {
                let node = object(store, value, kind::VARIANT)?;
                let (case, fields): (&str, &'static [(&str, Shape)]) =
                    match (shape, store.variant(node)?) {
                        (Policy, 0) => ("none", &[]),
                        (Policy, 1) => ("allOf", &[("items", List(&Policy))]),
                        (Policy, 2) => ("anyOf", &[("items", List(&Policy))]),
                        (Policy, 3) => (
                            "files",
                            &[
                                ("prefix", Path),
                                ("depth", Tag(&["children", "tree"])),
                                (
                                    "actions",
                                    List(&Tag(&["read", "replace", "create", "stat"])),
                                ),
                                ("names", Names),
                            ],
                        ),
                        (Policy, 4) => (
                            "directories",
                            &[
                                ("prefix", Path),
                                ("depth", Tag(&["self", "children", "tree"])),
                                ("actions", List(&Tag(&["list", "stat"]))),
                            ],
                        ),
                        (Names, 0) => ("anyName", &[]),
                        (Names, 1) => ("exact", &[("names", List(&Text))]),
                        (Names, 2) => ("suffix", &[("value", Text)]),
                        (Names, 3) => ("allOf", &[("items", List(&Names))]),
                        (Names, 4) => ("anyOf", &[("items", List(&Names))]),
                        (Tag(tags), index) => (
                            *tags
                                .get(
                                    usize::try_from(index)
                                        .map_err(|_| StoreError::Fault)?,
                                )
                                .ok_or(StoreError::Fault)?,
                            &[],
                        ),
                        _ => return Err(StoreError::Fault),
                    };
                let len = store.len(node)?;
                if usize::try_from(len).ok() != Some(fields.len()) {
                    return Err(StoreError::Fault);
                }
                tasks.push(Task::FinishCase(case, fields));
                for (i, (_, child)) in (0..len).zip(fields).rev() {
                    tasks.push(Task::Read(*child, store.cell(node, i)?));
                }
            }
            Task::FinishList(start) => {
                let list = values.split_off(start);
                values.push(Value::List(list));
            }
            Task::FinishCase(case, fields) => {
                let children = values.split_off(
                    values
                        .len()
                        .checked_sub(fields.len())
                        .ok_or(StoreError::Fault)?,
                );
                values.push(Value::Variant {
                    case: case.into(),
                    fields: fields
                        .iter()
                        .zip(children)
                        .map(|((name, _), child)| ((*name).into(), child))
                        .collect(),
                });
            }
        }
    }
    values.pop().ok_or(StoreError::Fault)
}

/// Fixture values are bounded-depth lists, dictionaries (lists of pairs)
/// and strings. A directory key is the checked RelativePath wrapper.
pub(crate) fn fixtures(
    store: &Store,
    op: vibra_ir::external::host::TestWorldOp,
    cells: &[Cell],
) -> Done<Vec<vibra_ir::Value>> {
    use vibra_ir::{Value, external::host::TestWorldOp};
    let object = |cell, kind| object(store, cell, kind);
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
        (HostType::FsMetadata, HostOk::Metadata { kind, size }) => {
            use vibra_ir::authority::HostFsKind;
            // FsKind declaration order and canonical FsMetadata field order.
            let index = match kind {
                HostFsKind::File => 0,
                HostFsKind::Directory => 1,
                HostFsKind::Other => 2,
            };
            let record = store.alloc(kind::RECORD, STRIDE_CELLS, 2, 0)?;
            let tag = match store.alloc(kind::VARIANT, STRIDE_CELLS, 0, index) {
                Ok(tag) => tag,
                Err(error) => {
                    store.release(record)?;
                    return Err(error);
                }
            };
            store.set_cell(record, 0, Cell::reference(tag))?;
            store.set_cell(record, 1, Cell::i64(size))?;
            record
        }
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
    fn metadata_releases_partial_records_and_preserves_all_kinds() {
        use vibra_ir::authority::HostFsKind;
        let shape = ReplyShape {
            ok: 0,
            err: 1,
            cases: &[],
        };
        let row = HostOp::FsMetadataStat.row();
        for (index, kind) in
            [HostFsKind::File, HostFsKind::Directory, HostFsKind::Other]
                .into_iter()
                .enumerate()
        {
            let mut completed = false;
            for limit in (0..=512).step_by(8) {
                let mut store = Store::new(limit);
                let reply = HostReply::Ok(HostOk::Metadata {
                    kind,
                    size: u64::MAX,
                });
                match accept(&mut store, &row, shape, reply) {
                    Err(StoreError::Exhausted) => (),
                    Ok(result) => {
                        let record = store
                            .cell(result.as_ref().unwrap(), 0)
                            .unwrap()
                            .as_ref()
                            .unwrap();
                        assert_eq!(store.kind(record), Ok(kind::RECORD));
                        assert_eq!(store.cell(record, 1), Ok(Cell::i64(u64::MAX)));
                        let tag = store.cell(record, 0).unwrap().as_ref().unwrap();
                        assert_eq!(
                            store.variant(tag),
                            Ok(u32::try_from(index).unwrap())
                        );
                        store.drop_cell(result).unwrap();
                        completed = true;
                    }
                    Err(error) => panic!("{error:?}"),
                }
                assert_eq!(store.live_size(), 0);
                if completed {
                    break;
                }
            }
            assert!(completed);
        }
        let mut store = Store::new(1024);
        assert_eq!(
            accept(&mut store, &row, shape, HostReply::Ok(HostOk::U64(0))),
            Err(StoreError::Fault)
        );
        assert_eq!(store.live_size(), 0);
    }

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
                HostOp::EnvReadArgs => assert!(request.arguments.is_empty()),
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
    fn environment_arguments_publish_once_only_after_the_result_fits() {
        let args = vec!["é".into(), "".into(), "é".into(), "終".into()];
        let shape = ReplyShape {
            ok: 0,
            err: 1,
            cases: &[],
        };
        let resume = Observed::new(0);
        let mut watch = Watch {
            op: HostOp::EnvReadArgs,
            resume: &resume,
            calls: vec![],
            reply: HostReply::Ok(HostOk::Names(args.clone())),
        };
        let prepare = |ctx: &mut Context<'_>| {
            ctx.enter(0, 2).unwrap();
            let grant = ctx.install_grant(TOKEN).unwrap();
            ctx.set_slot(0, grant).unwrap();
            ctx.live_size()
        };
        let base = prepare(&mut Context::new(1024, 0, &mut watch));
        // Fit the list and two children, then all children without the Result.
        let mut measure = Store::new(1024);
        measure.alloc(kind::LIST, STRIDE_CELLS, 4, 0).unwrap();
        for arg in args.iter().take(2) {
            measure.new_text(kind::STR, arg).unwrap();
        }
        let partial = measure.live_size();
        let mut measure = Store::new(1024);
        strings(&mut measure, &args).unwrap();
        for budget in [partial, measure.live_size()] {
            watch.calls.clear();
            let mut ctx = Context::new(base + budget, 0, &mut watch);
            prepare(&mut ctx);
            ctx.resume_probe = Some(&resume);
            assert_eq!(
                Context::host(&mut ctx, HostOp::EnvReadArgs, 0, &[], shape, 1, 7),
                Err(Halt::Exhausted)
            );
            assert_eq!(ctx.peak_size(), base + budget);
            assert_eq!(ctx.live_size(), base);
            assert_eq!(ctx.slot(1), Ok(Cell::EMPTY));
            assert_eq!(ctx.resume(), Ok(0));
            assert_eq!(watch.calls, [("host", 0)]);
        }

        watch.calls.clear();
        let mut ctx = Context::new(1024, 0, &mut watch);
        prepare(&mut ctx);
        ctx.resume_probe = Some(&resume);
        Context::host(&mut ctx, HostOp::EnvReadArgs, 0, &[], shape, 1, 7).unwrap();
        let grant = ctx.take_slot(0).unwrap();
        ctx.store().drop_cell(grant).unwrap();
        let result = ctx.take_slot(1).unwrap();
        let list = ctx.store().cell(result.as_ref().unwrap(), 0).unwrap();
        assert_eq!(names_of(ctx.store(), list).unwrap(), args);
        ctx.store().drop_cell(result).unwrap();
        assert_eq!(watch.calls, [("host", 0), ("commit", 7)]);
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
    fn reduction_boundary_controls_dispatch_and_receipt() {
        for (left, calls) in [(1023, 0), (1024, 1), (1025, 1), (1026, 2)] {
            let resume = Observed::new(0);
            let mut watch = Watch {
                op: HostOp::IoStdinBytes,
                resume: &resume,
                calls: vec![],
                reply: HostReply::Ok(HostOk::Bytes(vec![0, 255])),
            };
            let mut ctx = Context::new(1024, 0, &mut watch);
            ctx.bind_world(TOKEN);
            ctx.debit(100_000_000 - left).unwrap();
            ctx.enter(0, 3).unwrap();
            let grant = ctx.install_grant(TOKEN).unwrap();
            ctx.set_slot(0, grant).unwrap();
            ctx.set_slot(1, Cell::i64(3)).unwrap();
            ctx.resume_probe = Some(&resume);
            let shape = ReplyShape {
                ok: 0,
                err: 1,
                cases: &[],
            };
            let answer =
                Context::host(&mut ctx, HostOp::IoStdinBytes, 0, &[1], shape, 2, 7);
            if left == 1026 {
                assert_eq!(answer, Ok(()));
                assert_eq!(ctx.remaining_reductions(), Some(0));
            } else {
                assert_eq!(answer, Err(Halt::Reductions));
                assert_eq!(ctx.slot(2), Ok(Cell::EMPTY));
            }
            assert_eq!(
                Some(watch.calls.as_slice()),
                [("host", 0), ("commit", 7)].get(..calls)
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
