//! The translation of one execution-IR function into one step function.
//!
//! The step function is `(ctx, resume) -> status` (the bridge's `VibraStep`):
//! a switch on `resume` over the function's blocks, one `nexus_*` routine call
//! for each instruction, a status check after every call, and the terminators
//! the bridge documents. Nothing is cached in a register across a routine call
//! and the context pointer is only ever passed back to a routine.
//!
//! [`CALLS`] is the table of the routines each kind is emitted as, and an arm
//! names a routine only through `routine!`, under its own kind.

use std::collections::BTreeMap;

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    self, Block as Label, BlockArg, FuncRef, InstBuilder, JumpTableData, Type, Value,
    types,
};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{DataId, Module};
use vibra_exec::{
    Block, BlockId, Callee, Function, Inst, InstKind, IntOp, ObjectKind, Part,
    ReplyShape, ScalarClass, ScalarOp, Slot, Terminator,
};
use vibra_ir::Trap;
use vibra_ir::external::host::HostOp;
use vibra_ir::external::{CompilerIntrinsic, IntegerType};
use vibra_nexus_bridge::{
    CLASS_F32, CLASS_F64, CLASS_I32, CLASS_I64, HOST_OPERATIONS, INT_TYPE_I8,
    INT_TYPE_I16, INT_TYPE_I32, INT_TYPE_I64, INT_TYPE_U8, INT_TYPE_U16, INT_TYPE_U32,
    INT_TYPE_U64, INTRINSICS, KIND_INTERFACE, KIND_LIST, KIND_RECORD, KIND_TUPLE,
    KIND_VARIANT, KIND_WRAPPER, MAX_SWITCH_TARGETS, OP_I64_ADD, OP_I64_EQ, OP_I64_LT_S,
    OP_I64_SUB, OP_INT_ADD, OP_INT_DIV, OP_INT_EQUAL, OP_INT_LESS, OP_INT_MUL,
    OP_INT_REM, OP_INT_SHIFT_LEFT, OP_INT_SHIFT_RIGHT, OP_INT_SUB, SELECT_CHOICE,
    SELECT_MEMBER, STATUS_PROCEED, int_op_code, trap_number,
};

use crate::error::EmitError;
use crate::services::Services;

/// The `nexus_op` code of `op`: the generator's one mapping, with no wildcard.
/// The generator's tests hold it to the bridge's decoding.
#[must_use]
pub const fn op_code(op: ScalarOp) -> u32 {
    match op {
        ScalarOp::I64Add => OP_I64_ADD,
        ScalarOp::I64Sub => OP_I64_SUB,
        ScalarOp::I64Eq => OP_I64_EQ,
        ScalarOp::I64LtS => OP_I64_LT_S,
        ScalarOp::Int(operation, integer) => int_op_code(
            match operation {
                IntOp::Add => OP_INT_ADD,
                IntOp::Sub => OP_INT_SUB,
                IntOp::Mul => OP_INT_MUL,
                IntOp::Div => OP_INT_DIV,
                IntOp::Rem => OP_INT_REM,
                IntOp::ShiftLeft => OP_INT_SHIFT_LEFT,
                IntOp::ShiftRight => OP_INT_SHIFT_RIGHT,
                IntOp::Equal => OP_INT_EQUAL,
                IntOp::Less => OP_INT_LESS,
            },
            match integer {
                IntegerType::I8 => INT_TYPE_I8,
                IntegerType::I16 => INT_TYPE_I16,
                IntegerType::I32 => INT_TYPE_I32,
                IntegerType::I64 => INT_TYPE_I64,
                IntegerType::U8 => INT_TYPE_U8,
                IntegerType::U16 => INT_TYPE_U16,
                IntegerType::U32 => INT_TYPE_U32,
                IntegerType::U64 => INT_TYPE_U64,
            },
        ),
    }
}

/// The routines of the bridge the arm of each kind of [`crate::GENERATED`]
/// calls, by name, in the order of that list. A kind whose arm chooses between
/// two routines lists both. `Jump`, which is a jump inside the step function,
/// lists none, and so does `EntryParams`, which has no arm: the parameters of
/// the entry are slots of its frame, and no code is emitted for them, and
/// `Types` and `Implementations`, whose tables are two tables of the
/// descriptor each. `Await`
/// is a Call or a TailCall whose callee is a plan, so its two routines are
/// named in the arms of those two terminators, under the plan callee.
///
/// An arm names a routine only through `routine!`, which names the arm's kind
/// and compiles only when this table lists the routine under the kind. Each
/// routine of the bridge's `ROUTINES` names the methods of the context it
/// performs its instruction through, so this table gives the methods generated
/// code performs each kind through; the generator's tests hold them to the
/// methods the stepper's arm of the same kind calls.
pub const CALLS: &[(InstKind, &[&str])] = &[
    (InstKind::Scalar, &["nexus_scalar"]),
    (InstKind::Constant, &["nexus_constant"]),
    (InstKind::Reduce, &["nexus_reduce"]),
    (InstKind::Copy, &["nexus_copy"]),
    (InstKind::Move, &["nexus_move"]),
    (InstKind::Drop, &["nexus_drop"]),
    (InstKind::Op, &["nexus_op"]),
    (InstKind::Intrinsic, &["nexus_intrinsic"]),
    (InstKind::Build, &["nexus_build"]),
    (InstKind::Cell, &["nexus_cell"]),
    (InstKind::Variant, &["nexus_variant"]),
    (InstKind::Function, &["nexus_function"]),
    (InstKind::Plan, &["nexus_plan"]),
    (InstKind::Type, &["nexus_type"]),
    (InstKind::Instantiate, &["nexus_instantiate"]),
    (InstKind::Select, &["nexus_select"]),
    (InstKind::Sealed, &["nexus_sealed"]),
    (InstKind::Jump, &[]),
    (InstKind::Branch, &["nexus_branch"]),
    (InstKind::Switch, &["nexus_switch"]),
    (InstKind::Call, &["nexus_call", "nexus_call_value"]),
    (
        InstKind::TailCall,
        &["nexus_tail_call", "nexus_tail_call_value"],
    ),
    (InstKind::TestWorld, &["nexus_world"]),
    (InstKind::Host, &["nexus_host"]),
    (InstKind::Global, &["nexus_global"]),
    (InstKind::Return, &["nexus_ret"]),
    (InstKind::Trap, &["nexus_trap"]),
    (InstKind::EntryParams, &[]),
    (InstKind::Await, &["nexus_await", "nexus_tail_await"]),
    (InstKind::Types, &[]),
    (InstKind::Implementations, &[]),
];

const fn same(left: &[u8], right: &[u8]) -> bool {
    match (left, right) {
        ([], []) => true,
        ([first, left @ ..], [second, right @ ..]) => {
            *first == *second && same(left, right)
        }
        _ => false,
    }
}

/// Whether [`CALLS`] lists `routine` under `kind`.
const fn lists(kind: InstKind, routine: &str) -> bool {
    let mut rows = CALLS;
    while let [(listed, routines), rest @ ..] = rows {
        if same(listed.name().as_bytes(), kind.name().as_bytes()) {
            let mut routines: &[&str] = routines;
            while let [first, others @ ..] = routines {
                if same(first.as_bytes(), routine.as_bytes()) {
                    return true;
                }
                routines = others;
            }
        }
        rows = rest;
    }
    false
}

/// The name of a routine, from the arm of a kind. It compiles only when
/// [`CALLS`] lists the routine under the kind.
macro_rules! routine {
    ($kind:ident, $name:literal) => {{
        const {
            assert!(
                lists(InstKind::$kind, $name),
                "`CALLS` does not list this routine under this kind"
            );
        }
        $name
    }};
}

/// The number `nexus_intrinsic` takes for `row`: its position in the bridge's
/// list of the rows the context executes, and `None` for a row outside it.
pub(crate) fn row_number(row: CompilerIntrinsic) -> Option<u32> {
    let position = INTRINSICS.iter().position(|listed| *listed == row)?;
    u32::try_from(position).ok()
}

/// The number `nexus_host` takes for `op`: its position in the bridge's list of
/// the operations the runtime performs, and `None` for one outside it.
fn operation_number(op: HostOp) -> Option<u32> {
    let position = HOST_OPERATIONS.iter().position(|listed| *listed == op)?;
    u32::try_from(position).ok()
}

/// The words `nexus_host` reads a reply shape as: the count of the cases of the
/// operation's error type, the index of `Result.ok`, the index of `Result.err`,
/// and the index of each case in the order the registry lists them.
fn shape_words(op: HostOp, shape: &ReplyShape) -> Result<Vec<u32>, EmitError> {
    let cases = op.row().error.cases();
    let length =
        u32::try_from(cases.len()).map_err(|_| EmitError::TooLarge("a reply shape"))?;
    let mut words = vec![length, shape.ok, shape.err];
    for case in cases {
        let index = shape
            .cases
            .iter()
            .find(|(name, _)| *name == case)
            .map(|(_, index)| *index)
            .ok_or_else(|| {
                EmitError::Contract(format!(
                    "a reply shape of `{}` without `{case}` passed verification",
                    op.symbol()
                ))
            })?;
        words.push(index);
    }
    Ok(words)
}

const NO_ARGS: [BlockArg; 0] = [];

/// The routines a function called, by the id of their declaration, for the
/// tests that read the Cranelift IR.
pub(crate) type Callees = BTreeMap<u32, &'static str>;

/// The operand list or the reply shape each global value of a function
/// addresses, by the number of the global value, for the tests that read the
/// Cranelift IR.
pub(crate) type Operands = BTreeMap<u32, Vec<u32>>;

/// Translates `function` into `func`, whose signature is the step signature.
/// Answers the operand lists and the reply shapes the function addresses.
pub(crate) fn translate(
    services: &mut Services<'_>,
    function: &Function,
    func: &mut ir::Function,
    builder_context: &mut FunctionBuilderContext,
    callees: &mut Callees,
) -> Result<Operands, EmitError> {
    let frontend = services.module.isa().frontend_config();
    let pointer = services.module.isa().pointer_type();
    let mut builder = FunctionBuilder::new(func, builder_context);

    let entry = builder.create_block();
    builder.append_block_params_for_function_params(entry);
    let (ctx, resume) = match builder.block_params(entry) {
        [ctx, resume] => (*ctx, *resume),
        _ => {
            return Err(EmitError::Contract(
                "the step signature does not take a context and a block".to_owned(),
            ));
        }
    };
    let dispatch = builder.create_block();
    let target = builder.append_block_param(dispatch, types::I32);
    let exit = builder.create_block();
    let status = builder.append_block_param(exit, types::I32);
    let invalid = builder.create_block();
    let blocks = function
        .blocks
        .iter()
        .map(|_| builder.create_block())
        .collect::<Vec<_>>();

    let mut translator = Translator {
        builder,
        services,
        pointer,
        ctx,
        dispatch,
        exit,
        blocks,
        refs: BTreeMap::new(),
        callees,
        operands: Operands::new(),
    };

    // The entry hands `resume` to the one switch of the function.
    translator.builder.switch_to_block(entry);
    translator
        .builder
        .ins()
        .jump(dispatch, &[BlockArg::Value(resume)]);

    // The switch on the block. A block past the table is a defect of the
    // caller (the dispatcher refuses it first): record the invalid-program
    // trap and return its status.
    translator.builder.switch_to_block(dispatch);
    let default = translator.builder.func.dfg.block_call(invalid, &NO_ARGS);
    let table = translator
        .blocks
        .iter()
        .map(|label| translator.builder.func.dfg.block_call(*label, &NO_ARGS))
        .collect::<Vec<_>>();
    let jump_table = translator
        .builder
        .create_jump_table(JumpTableData::new(default, &table));
    translator.builder.ins().br_table(target, jump_table);

    translator.builder.switch_to_block(invalid);
    let code = trap_number(Trap::InvalidCheckedProgram);
    let (code, origin) = (translator.imm32(code), translator.imm32(0));
    let trapped =
        translator.call(routine!(Trap, "nexus_trap"), &[ctx, code, origin])?;
    translator.builder.ins().return_(&[trapped]);

    translator.builder.switch_to_block(exit);
    translator.builder.ins().return_(&[status]);

    for (index, block) in function.blocks.iter().enumerate() {
        translator.block(index, block)?;
    }
    translator.builder.seal_all_blocks();
    translator.builder.finalize(frontend);
    Ok(translator.operands)
}

struct Translator<'a, 'm, 'f> {
    builder: FunctionBuilder<'f>,
    services: &'a mut Services<'m>,
    pointer: Type,
    ctx: Value,
    dispatch: Label,
    exit: Label,
    blocks: Vec<Label>,
    refs: BTreeMap<&'static str, FuncRef>,
    callees: &'a mut Callees,
    operands: Operands,
}

/// A `u32` as the sign-extended immediate Cranelift expects for an `i32`.
fn as_i32(value: u32) -> i64 {
    i64::from(i32::from_ne_bytes(value.to_ne_bytes()))
}

fn count(len: usize) -> Result<u32, EmitError> {
    u32::try_from(len).map_err(|_| EmitError::TooLarge("an operand list"))
}

fn slots(list: &[Slot]) -> Vec<u32> {
    list.iter().map(|slot| slot.0).collect()
}

impl Translator<'_, '_, '_> {
    fn imm32(&mut self, value: u32) -> Value {
        self.builder.ins().iconst(types::I32, as_i32(value))
    }

    fn imm64(&mut self, value: u64) -> Value {
        let bits = i64::from_ne_bytes(value.to_ne_bytes());
        self.builder.ins().iconst(types::I64, bits)
    }

    fn label(&self, block: BlockId) -> Result<Label, EmitError> {
        self.blocks.get(block.index()).copied().ok_or_else(|| {
            EmitError::Contract(format!("block {} does not exist", block.0))
        })
    }

    /// The pointer and the count of an operand list in read-only data, or a
    /// null pointer and zero for the empty list.
    fn list(&mut self, values: &[u32]) -> Result<(Value, Value), EmitError> {
        let length = count(values.len())?;
        let length = self.imm32(length);
        if values.is_empty() {
            let null = self.builder.ins().iconst(self.pointer, 0);
            return Ok((null, length));
        }
        let id = self.services.lists.get(self.services.module, values)?;
        Ok((self.address(id, values), length))
    }

    /// The pointer to the reply shape of `op` in read-only data.
    fn shape(&mut self, op: HostOp, shape: &ReplyShape) -> Result<Value, EmitError> {
        let words = shape_words(op, shape)?;
        let id = self.services.shapes.get(self.services.module, &words)?;
        Ok(self.address(id, &words))
    }

    /// The address of the data object `id`, which holds `words`.
    fn address(&mut self, id: DataId, words: &[u32]) -> Value {
        let global = self
            .services
            .module
            .declare_data_in_func(id, self.builder.func);
        self.operands.insert(global.as_u32(), words.to_vec());
        self.builder.ins().symbol_value(self.pointer, global)
    }

    fn routine(&mut self, name: &'static str) -> Result<(FuncRef, usize), EmitError> {
        let (id, arity) = self.services.imports.get(self.services.module, name)?;
        if let Some(known) = self.refs.get(name) {
            return Ok((*known, arity));
        }
        let reference = self
            .services
            .module
            .declare_func_in_func(id, self.builder.func);
        self.callees.insert(id.as_u32(), name);
        self.refs.insert(name, reference);
        Ok((reference, arity))
    }

    /// One call of a routine; its first result.
    fn call(
        &mut self,
        name: &'static str,
        arguments: &[Value],
    ) -> Result<Value, EmitError> {
        let (reference, arity) = self.routine(name)?;
        if arity != arguments.len() {
            return Err(EmitError::Contract(format!(
                "`{name}` takes {arity} arguments, the generator passes {}",
                arguments.len()
            )));
        }
        let call = self.builder.ins().call(reference, arguments);
        self.builder
            .inst_results(call)
            .first()
            .copied()
            .ok_or_else(|| EmitError::Contract(format!("`{name}` answers nothing")))
    }

    /// A call whose status ends the step unless it is `STATUS_CONTINUE` (zero).
    fn checked(
        &mut self,
        name: &'static str,
        arguments: &[Value],
    ) -> Result<(), EmitError> {
        let status = self.call(name, arguments)?;
        let next = self.builder.create_block();
        self.builder.ins().brif(
            status,
            self.exit,
            &[BlockArg::Value(status)],
            next,
            &NO_ARGS,
        );
        self.builder.switch_to_block(next);
        Ok(())
    }

    /// A call whose status is the step's answer.
    fn finishing(
        &mut self,
        name: &'static str,
        arguments: &[Value],
    ) -> Result<(), EmitError> {
        let status = self.call(name, arguments)?;
        self.builder.ins().return_(&[status]);
        Ok(())
    }

    fn block(&mut self, index: usize, block: &Block) -> Result<(), EmitError> {
        let label = self.label(BlockId(count(index)?))?;
        self.builder.switch_to_block(label);
        for inst in &block.insts {
            self.inst(inst)?;
        }
        self.terminator(&block.term)
    }

    fn inst(&mut self, inst: &Inst) -> Result<(), EmitError> {
        let ctx = self.ctx;
        match inst {
            Inst::Scalar { dst, class, bits } => {
                let class = match class {
                    ScalarClass::I32 => CLASS_I32,
                    ScalarClass::I64 => CLASS_I64,
                    ScalarClass::F32 => CLASS_F32,
                    ScalarClass::F64 => CLASS_F64,
                };
                let (dst, class) = (self.imm32(dst.0), self.imm32(class));
                let bits = self.imm64(*bits);
                self.checked(routine!(Scalar, "nexus_scalar"), &[ctx, dst, class, bits])
            }
            Inst::Constant { dst, constant } => {
                let (dst, constant) = (self.imm32(dst.0), self.imm32(constant.0));
                self.checked(
                    routine!(Constant, "nexus_constant"),
                    &[ctx, dst, constant],
                )
            }
            Inst::Reduce => self.checked(routine!(Reduce, "nexus_reduce"), &[ctx]),
            Inst::Copy { dst, src } => {
                let (dst, src) = (self.imm32(dst.0), self.imm32(src.0));
                self.checked(routine!(Copy, "nexus_copy"), &[ctx, dst, src])
            }
            Inst::Move { dst, src } => {
                let (dst, src) = (self.imm32(dst.0), self.imm32(src.0));
                self.checked(routine!(Move, "nexus_move"), &[ctx, dst, src])
            }
            Inst::Drop { slot } => {
                let slot = self.imm32(slot.0);
                self.checked(routine!(Drop, "nexus_drop"), &[ctx, slot])
            }
            Inst::Op { dst, op, args } => {
                let op = op_code(*op);
                let [left, right] = args.as_slice() else {
                    return Err(EmitError::Contract(
                        "a scalar operation without two operands passed verification"
                            .to_owned(),
                    ));
                };
                let dst = self.imm32(dst.0);
                let op = self.imm32(op);
                let (left, right) = (self.imm32(left.0), self.imm32(right.0));
                self.checked(routine!(Op, "nexus_op"), &[ctx, dst, op, left, right])
            }
            // The origin of the instruction is passed, as in the stepper's
            // arm: the failure of an assertion row records it.
            Inst::Intrinsic {
                dst,
                intrinsic,
                args,
                origin,
            } => {
                let Some(row) = row_number(*intrinsic) else {
                    return Err(EmitError::UnsupportedIntrinsic(intrinsic.symbol()));
                };
                let (operands, length) = self.list(&slots(args))?;
                let (row, dst) = (self.imm32(row), self.imm32(dst.0));
                let origin = self.imm32(origin.0);
                self.checked(
                    routine!(Intrinsic, "nexus_intrinsic"),
                    &[ctx, row, operands, length, dst, origin],
                )
            }
            Inst::Build {
                dst,
                kind,
                variant,
                cells,
            } => {
                let kind = match kind {
                    ObjectKind::Tuple => KIND_TUPLE,
                    ObjectKind::List => KIND_LIST,
                    ObjectKind::Record => KIND_RECORD,
                    ObjectKind::Enum => KIND_VARIANT,
                    ObjectKind::Wrapper => KIND_WRAPPER,
                    ObjectKind::Interface => KIND_INTERFACE,
                    _ => return Err(EmitError::Unsupported("an object kind")),
                };
                let (cells, length) = self.list(&slots(cells))?;
                let (dst, kind, variant) =
                    (self.imm32(dst.0), self.imm32(kind), self.imm32(*variant));
                self.checked(
                    routine!(Build, "nexus_build"),
                    &[ctx, dst, kind, variant, cells, length],
                )
            }
            Inst::Cell { dst, object, index } => {
                let (dst, object) = (self.imm32(dst.0), self.imm32(object.0));
                let index = self.imm32(*index);
                self.checked(routine!(Cell, "nexus_cell"), &[ctx, dst, object, index])
            }
            Inst::Variant { dst, object } => {
                let (dst, object) = (self.imm32(dst.0), self.imm32(object.0));
                self.checked(routine!(Variant, "nexus_variant"), &[ctx, dst, object])
            }
            Inst::Function {
                dst,
                function,
                captures,
            } => {
                let (captures, length) = self.list(&slots(captures))?;
                let (dst, function) = (self.imm32(dst.0), self.imm32(function.0));
                self.checked(
                    routine!(Function, "nexus_function"),
                    &[ctx, dst, function, captures, length],
                )
            }
            Inst::Plan {
                dst,
                function,
                captures,
            } => {
                let (captures, length) = self.list(&slots(captures))?;
                let (dst, function) = (self.imm32(dst.0), self.imm32(function.0));
                self.checked(
                    routine!(Plan, "nexus_plan"),
                    &[ctx, dst, function, captures, length],
                )
            }
            Inst::Type { dst, ty } => {
                let (dst, index) = (self.imm32(dst.0), self.imm32(ty.0));
                self.checked(routine!(Type, "nexus_type"), &[ctx, dst, index])
            }
            Inst::Instantiate { dst, ty, args } => {
                let (args, length) = self.list(&slots(args))?;
                let (dst, index) = (self.imm32(dst.0), self.imm32(ty.0));
                self.checked(
                    routine!(Instantiate, "nexus_instantiate"),
                    &[ctx, dst, index, args, length],
                )
            }
            Inst::Select {
                dst,
                interface,
                part,
                receiver,
                arguments,
            } => {
                let (arguments, length) = self.list(&slots(arguments))?;
                let (code, index) = match part {
                    Part::Member(member) => (SELECT_MEMBER, *member),
                    Part::Choice(choice) => (SELECT_CHOICE, *choice),
                };
                let (dst, interface) = (self.imm32(dst.0), self.imm32(*interface));
                let (code, index) = (self.imm32(code), self.imm32(index));
                let receiver = self.imm32(receiver.0);
                self.checked(
                    routine!(Select, "nexus_select"),
                    &[
                        ctx, dst, interface, code, index, receiver, arguments, length,
                    ],
                )
            }
            Inst::Sealed { dst, object } => {
                let (dst, object) = (self.imm32(dst.0), self.imm32(object.0));
                self.checked(routine!(Sealed, "nexus_sealed"), &[ctx, dst, object])
            }
            // A kind outside `GENERATED`, which emission refuses before it
            // translates anything.
            other => Err(EmitError::Unsupported(other.kind().name())),
        }
    }

    /// The step answers with the status of `nexus_branch` or `nexus_switch`
    /// unless it is `STATUS_CONTINUE`; otherwise it continues at the block the
    /// routine answered, through the function's one switch.
    fn selected(&mut self, selector: Value) -> Result<(), EmitError> {
        let high = self.builder.ins().ushr_imm_u(selector, 32);
        let status = self.builder.ins().ireduce(types::I32, high);
        let block = self.builder.ins().ireduce(types::I32, selector);
        let next = self.builder.create_block();
        self.builder.ins().brif(
            status,
            self.exit,
            &[BlockArg::Value(status)],
            next,
            &NO_ARGS,
        );
        self.builder.switch_to_block(next);
        self.builder
            .ins()
            .jump(self.dispatch, &[BlockArg::Value(block)]);
        Ok(())
    }

    fn terminator(&mut self, term: &Terminator) -> Result<(), EmitError> {
        let ctx = self.ctx;
        match term {
            Terminator::Jump(target) => {
                let target = self.label(*target)?;
                self.builder.ins().jump(target, &NO_ARGS);
                Ok(())
            }
            Terminator::Branch {
                cond,
                then_block,
                else_block,
            } => {
                let cond = self.imm32(cond.0);
                let (then_block, else_block) =
                    (self.imm32(then_block.0), self.imm32(else_block.0));
                let selector = self.call(
                    routine!(Branch, "nexus_branch"),
                    &[ctx, cond, then_block, else_block],
                )?;
                self.selected(selector)
            }
            Terminator::Switch {
                value,
                targets,
                default,
            } => {
                if u32::try_from(targets.len())
                    .map_or(true, |length| length > MAX_SWITCH_TARGETS)
                {
                    return Err(EmitError::TooLarge("a switch"));
                }
                let blocks = targets.iter().map(|block| block.0).collect::<Vec<_>>();
                let (targets, length) = self.list(&blocks)?;
                let value = self.imm32(value.0);
                let default = self.imm32(default.0);
                let selector = self.call(
                    routine!(Switch, "nexus_switch"),
                    &[ctx, value, targets, length, default],
                )?;
                self.selected(selector)
            }
            Terminator::Call {
                callee,
                args,
                dst,
                resume,
            } => {
                let (dst, resume) = (self.imm32(dst.0), self.imm32(resume.0));
                match callee {
                    Callee::Direct(function) => {
                        let (list, length) = self.list(&slots(args))?;
                        let function = self.imm32(function.0);
                        self.finishing(
                            routine!(Call, "nexus_call"),
                            &[ctx, function, list, length, dst, resume],
                        )
                    }
                    Callee::Indirect(slot, origin) => {
                        let origin = self.imm32(origin.0);
                        let (list, length) = self.list(&slots(args))?;
                        let slot = self.imm32(slot.0);
                        self.finishing(
                            routine!(Call, "nexus_call_value"),
                            &[ctx, slot, list, length, dst, resume, origin],
                        )
                    }
                    // Verification gives an `await` no operand: the plan
                    // holds them.
                    Callee::Plan { plan, origin } => {
                        let (plan, origin) = (self.imm32(plan.0), self.imm32(origin.0));
                        self.finishing(
                            routine!(Await, "nexus_await"),
                            &[ctx, plan, origin, dst, resume],
                        )
                    }
                    _ => Err(EmitError::Unsupported("a callee")),
                }
            }
            Terminator::TailCall { callee, args } => match callee {
                Callee::Direct(function) => {
                    let (list, length) = self.list(&slots(args))?;
                    let function = self.imm32(function.0);
                    self.finishing(
                        routine!(TailCall, "nexus_tail_call"),
                        &[ctx, function, list, length],
                    )
                }
                Callee::Indirect(slot, origin) => {
                    let origin = self.imm32(origin.0);
                    let (list, length) = self.list(&slots(args))?;
                    let slot = self.imm32(slot.0);
                    self.finishing(
                        routine!(TailCall, "nexus_tail_call_value"),
                        &[ctx, slot, list, length, origin],
                    )
                }
                Callee::Plan { plan, origin } => {
                    let (plan, origin) = (self.imm32(plan.0), self.imm32(origin.0));
                    self.finishing(
                        routine!(Await, "nexus_tail_await"),
                        &[ctx, plan, origin],
                    )
                }
                _ => Err(EmitError::Unsupported("a callee")),
            },
            // The routine saves the resume block in the frame, and the step
            // gives its status to the dispatcher: nothing of the step is left
            // to run after the request.
            Terminator::TestWorld {
                op,
                args,
                dst,
                resume,
            } => {
                // Zero binds the root. Member ordinals follow the test registry.
                let row = op.map_or(0, |member| member as u32 + 1);
                let number = self.imm32(row);
                let (list, length) = self.list(&slots(args))?;
                let (dst, resume) = (self.imm32(dst.0), self.imm32(resume.0));
                self.finishing(
                    routine!(TestWorld, "nexus_world"),
                    &[ctx, number, list, length, dst, resume],
                )
            }
            Terminator::Host {
                op,
                grant,
                args,
                shape,
                dst,
                resume,
            } => {
                let Some(number) = operation_number(*op) else {
                    return Err(EmitError::Contract(format!(
                        "`{}`, which the runtime does not perform, passed verification",
                        op.symbol()
                    )));
                };
                let (list, length) = self.list(&slots(args))?;
                let shape = self.shape(*op, shape)?;
                let (op, grant) = (self.imm32(number), self.imm32(grant.0));
                let (dst, resume) = (self.imm32(dst.0), self.imm32(resume.0));
                self.finishing(
                    routine!(Host, "nexus_host"),
                    &[ctx, op, grant, list, length, shape, dst, resume],
                )
            }
            Terminator::Global {
                global,
                dst,
                resume,
            } => {
                let continuation = self.label(*resume)?;
                let (global, dst, resume) = (
                    self.imm32(global.0),
                    self.imm32(dst.0),
                    self.imm32(resume.0),
                );
                let status = self.call(
                    routine!(Global, "nexus_global"),
                    &[ctx, global, dst, resume],
                )?;
                // `STATUS_PROCEED`: the value is ready, carry on at `resume`.
                // Anything else, `STATUS_CONTINUE` included, is the step's
                // answer: the initializer's frame was pushed, or a trap.
                let ready = self.builder.ins().icmp_imm_u(
                    IntCC::Equal,
                    status,
                    i64::from(STATUS_PROCEED),
                );
                self.builder.ins().brif(
                    ready,
                    continuation,
                    &NO_ARGS,
                    self.exit,
                    &[BlockArg::Value(status)],
                );
                Ok(())
            }
            Terminator::Return { value } => {
                let value = self.imm32(value.0);
                self.finishing(routine!(Return, "nexus_ret"), &[ctx, value])
            }
            Terminator::Trap { trap, origin } => {
                let code = trap_number(*trap);
                let (code, origin) = (self.imm32(code), self.imm32(origin.0));
                self.finishing(routine!(Trap, "nexus_trap"), &[ctx, code, origin])
            }
            // A kind outside `GENERATED`, which emission refuses before it
            // translates anything.
            other => Err(EmitError::Unsupported(other.kind().name())),
        }
    }
}
