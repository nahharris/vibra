//! The reference stepper: verified execution IR, executed on Nexus by a loop
//! instead of by generated code.
//!
//! `docs/roadmap/nexus/decisions.md`, N6, records why this exists. Native
//! execution has two places to be wrong: the lowering from checked IR to
//! execution IR, and the generation of machine code from execution IR. The
//! stepper separates them. It runs the same execution IR, on the same
//! runtime, through the same transfers of [`Context`], on any platform and
//! with no linker, so:
//!
//! - a lowering is compared with the reference interpreter before any code
//!   generator exists; and
//! - a code generator is compared with the stepper one instruction at a time,
//!   and the two must agree on every observation.
//!
//! It is an implementation of [`Code`], exactly as generated code is: one
//! [`Code::step`] runs the top frame from its resume block to its next
//! checkpoint. It is a test instrument of the toolchain and no command of the
//! CLI reaches it.
//!
//! A program whose entry has parameters is run by [`Evaluator::entry`], the
//! [`Run`] that fills them with the grants startup bound. No arm steps a
//! parameter, and no instruction makes a grant.

use vibra_exec::{
    BlockId, Callee, Constant, FuncId, Function, Inst, InstKind, IntOp as ExecInt,
    ObjectKind, Part as ExecPart, Program, ScalarClass, ScalarOp as ExecOp, Slot,
    Terminator, Verified, VerifyError, verified,
};
use vibra_ir::Trap;
use vibra_ir::arena::{class, kind};
use vibra_nexus::entry::{EntryParam, Root, Run};
use vibra_nexus::reply::ReplyShape;
use vibra_nexus::select::{Implementation, ImplementationFault, Member};
use vibra_nexus::{
    ABI_VERSION, Callable, Code, Context, Halt, INTRINSICS, Implementations, IntOp,
    Part, Requirements, ScalarOp, Step, TypeFault, TypeNode, TypeTable,
};

/// The kinds the stepper executes. [`Evaluator::new`] rejects a program that
/// holds any other kind, by the kind's name, before it runs anything.
///
/// `EntryParams` is the kind of a program whose entry has parameters. It is
/// no instruction: [`Evaluator::entry`] fills the parameters before the first
/// step. `Types` is the kind of a program with a type table, which is no
/// instruction either: the context of a run holds the table before the first
/// step. So is `Implementations`, the kind of a program with an
/// implementation table.
pub const STEPPED: &[InstKind] = &[
    InstKind::Scalar,
    InstKind::Constant,
    InstKind::Reduce,
    InstKind::Copy,
    InstKind::Move,
    InstKind::Drop,
    InstKind::Op,
    InstKind::Intrinsic,
    InstKind::Build,
    InstKind::Cell,
    InstKind::Variant,
    InstKind::Function,
    InstKind::Plan,
    InstKind::Type,
    InstKind::Instantiate,
    InstKind::Select,
    InstKind::Sealed,
    InstKind::Jump,
    InstKind::Branch,
    InstKind::Switch,
    InstKind::Call,
    InstKind::TailCall,
    InstKind::TestWorld,
    InstKind::Host,
    InstKind::Global,
    InstKind::Return,
    InstKind::Trap,
    InstKind::EntryParams,
    InstKind::Await,
    InstKind::Types,
    InstKind::Implementations,
];

/// The methods of [`Context`] the arm of each kind of [`STEPPED`] calls, by
/// name, in the order of [`STEPPED`]. A kind whose arm chooses between two
/// methods lists both. `Jump`, which only names the next block, lists none,
/// and so do `EntryParams`, `Types` and `Implementations`, which have no arm.
///
/// An arm reaches the context only through `via!`, which names the arm's kind
/// and the method and compiles only when this table lists the method under
/// the kind. A test of this crate reads the arms and checks that each names
/// its own kind, calls the context in no other way, and leaves no entry of
/// the table unused.
pub const METHODS: &[(InstKind, &[&str])] = &[
    (InstKind::Scalar, &["scalar"]),
    (InstKind::Constant, &["constant_text", "constant_bytes"]),
    (InstKind::Reduce, &["reduce"]),
    (InstKind::Copy, &["copy"]),
    (InstKind::Move, &["move_slot"]),
    (InstKind::Drop, &["drop_slot"]),
    (InstKind::Op, &["scalar_op"]),
    (InstKind::Intrinsic, &["intrinsic"]),
    (InstKind::Build, &["build"]),
    (InstKind::Cell, &["cell"]),
    (InstKind::Variant, &["variant_of"]),
    (InstKind::Function, &["make_function"]),
    (InstKind::Plan, &["plan"]),
    (InstKind::Type, &["type_descriptor"]),
    (InstKind::Instantiate, &["instantiate"]),
    (InstKind::Select, &["select"]),
    (InstKind::Sealed, &["sealed_of"]),
    (InstKind::Jump, &[]),
    (InstKind::Branch, &["branch"]),
    (InstKind::Switch, &["switch"]),
    (InstKind::Call, &["call", "call_value"]),
    (InstKind::TailCall, &["tail_call", "tail_call_value"]),
    (InstKind::TestWorld, &["world_member"]),
    (InstKind::Host, &["host"]),
    (InstKind::Global, &["global"]),
    (InstKind::Return, &["ret"]),
    (InstKind::Trap, &["trap"]),
    (InstKind::EntryParams, &[]),
    (InstKind::Await, &["await_plan", "tail_await"]),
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

/// Whether [`METHODS`] lists `method` under `kind`.
const fn lists(kind: InstKind, method: &str) -> bool {
    let mut rows = METHODS;
    while let [(listed, methods), rest @ ..] = rows {
        if same(listed.name().as_bytes(), kind.name().as_bytes()) {
            let mut methods: &[&str] = methods;
            while let [first, others @ ..] = methods {
                if same(first.as_bytes(), method.as_bytes()) {
                    return true;
                }
                methods = others;
            }
        }
        rows = rest;
    }
    false
}

/// Calls a method of the context from the arm of a kind. It compiles only
/// when [`METHODS`] lists the method under the kind.
macro_rules! via {
    ($ctx:ident, $kind:ident, $method:ident($($argument:expr),* $(,)?)) => {{
        const {
            assert!(
                lists(InstKind::$kind, stringify!($method)),
                "`METHODS` does not list this method under this kind"
            );
        }
        $ctx.$method($($argument),*)
    }};
}

/// The runtime operation that executes an execution IR scalar operation: the
/// stepper's one mapping, with no wildcard, so a new `vibra_exec::ScalarOp` does
/// not compile until it is mapped. The generator's tests hold the bridge's
/// decoding of the generator's encoding to the name the execution IR gives the
/// operation.
#[must_use]
pub const fn runtime_op(op: ExecOp) -> ScalarOp {
    match op {
        ExecOp::I64Add => ScalarOp::I64Add,
        ExecOp::I64Sub => ScalarOp::I64Sub,
        ExecOp::I64Eq => ScalarOp::I64Eq,
        ExecOp::I64LtS => ScalarOp::I64LtS,
        ExecOp::Int(op, integer) => ScalarOp::Int(
            match op {
                ExecInt::Add => IntOp::Add,
                ExecInt::Sub => IntOp::Sub,
                ExecInt::Mul => IntOp::Mul,
                ExecInt::Div => IntOp::Div,
                ExecInt::Rem => IntOp::Rem,
                ExecInt::ShiftLeft => IntOp::ShiftLeft,
                ExecInt::ShiftRight => IntOp::ShiftRight,
                ExecInt::Equal => IntOp::Equal,
                ExecInt::Less => IntOp::Less,
            },
            integer,
        ),
    }
}

/// Why a program cannot be executed by the stepper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvalError {
    /// The program is not valid execution IR.
    Invalid(VerifyError),
    /// The program holds a kind outside [`STEPPED`], named here by
    /// [`InstKind::name`]. It is rejected whole: the stepper never runs part
    /// of a program.
    Unsupported(&'static str),
    /// The program holds an intrinsic instruction whose row is outside
    /// [`vibra_nexus::INTRINSICS`], the rows the context has a method for.
    /// The row is named here by its wire symbol, such as `str.length`, and the
    /// program is rejected whole.
    UnsupportedIntrinsic(String),
    /// The runtime refuses the type table of a verified program: the verifier
    /// and the runtime disagree about the canonical rules, which is a defect
    /// of the toolchain.
    Types(TypeFault),
    /// The runtime refuses the implementation table of a verified program,
    /// which is a defect of the toolchain as for [`EvalError::Types`].
    Implementations(ImplementationFault),
}

impl From<VerifyError> for EvalError {
    fn from(error: VerifyError) -> Self {
        Self::Invalid(error)
    }
}

/// The type table of `program` as the runtime holds it: the nodes in index
/// order, each with its form's code, over the component lists end to end.
///
/// # Errors
///
/// The canonical rule the table breaks. None for a verified program.
pub fn type_table(program: &Program) -> Result<TypeTable, TypeFault> {
    let mut nodes = Vec::with_capacity(program.types.len());
    let mut components = Vec::new();
    for node in &program.types {
        nodes.push(TypeNode {
            form: node.form.code(),
            head: node.head,
            first: u32::try_from(components.len()).unwrap_or(u32::MAX),
            count: u32::try_from(node.components.len()).unwrap_or(u32::MAX),
        });
        components.extend(node.components.iter().map(|component| component.0));
    }
    TypeTable::new(nodes, components)
}

/// The implementation table of `program` as the runtime holds it over
/// `types`, its type table: each entry with the frame and the operand count
/// of its function.
///
/// # Errors
///
/// The rule a row breaks. None for a verified program.
pub fn implementation_table(
    program: &Program,
    types: &TypeTable,
) -> Result<Implementations, ImplementationFault> {
    let rows = program
        .implementations
        .iter()
        .map(|row| Implementation {
            interface: row.interface,
            binders: row.binders,
            receiver: row.receiver.0,
            arguments: row.arguments.iter().map(|key| key.0).collect(),
            choices: row.choices.iter().map(|choice| choice.0).collect(),
            members: row
                .members
                .iter()
                .map(|(member, entry)| {
                    let function = program.function(*entry);
                    Member {
                        member: *member,
                        function: entry.0,
                        slots: function.map_or(0, |function| function.slots),
                        params: function.map_or(0, |function| function.params),
                    }
                })
                .collect(),
        })
        .collect();
    Implementations::new(rows, types)
}

/// A verified program, ready to step.
#[derive(Clone, Debug)]
pub struct Evaluator<'p> {
    program: Verified<'p>,
    /// The program's type table, which each run installs in its context.
    types: TypeTable,
    /// The program's implementation table, installed after the type table.
    implementations: Implementations,
}

type Done<T> = Result<T, Halt>;

/// What a block's terminator decided.
enum Next {
    /// Continue at another block of the same frame, within this step.
    Block(BlockId),
    /// A checkpoint was reached.
    Checkpoint(Step),
}

impl<'p> Evaluator<'p> {
    /// Verifies `program` and prepares to execute it.
    ///
    /// # Errors
    ///
    /// [`EvalError`] for a program that is invalid or that the stepper cannot
    /// execute in full.
    pub fn new(program: &'p Program) -> Result<Self, EvalError> {
        Self::from_verified(verified(program)?)
    }

    /// Prepares an already [`Verified`] program to execute.
    ///
    /// # Errors
    ///
    /// [`EvalError::Unsupported`] when the program holds a kind outside
    /// [`STEPPED`], and [`EvalError::UnsupportedIntrinsic`] when one of its
    /// intrinsic instructions, reachable or not, names a row outside
    /// [`vibra_nexus::INTRINSICS`].
    pub fn from_verified(program: Verified<'p>) -> Result<Self, EvalError> {
        let held = program.program();
        if let Some(kind) = held
            .kinds()
            .into_iter()
            .find(|kind| !STEPPED.contains(kind))
        {
            return Err(EvalError::Unsupported(kind.name()));
        }
        let unsupported = held
            .functions
            .iter()
            .flat_map(|function| &function.blocks)
            .flat_map(|block| &block.insts)
            .find_map(|inst| match inst {
                Inst::Intrinsic { intrinsic, .. }
                    if !INTRINSICS.contains(intrinsic) =>
                {
                    Some(*intrinsic)
                }
                _ => None,
            });
        match unsupported {
            Some(row) => Err(EvalError::UnsupportedIntrinsic(row.symbol())),
            None => {
                let types = type_table(held).map_err(EvalError::Types)?;
                let implementations = implementation_table(held, &types)
                    .map_err(EvalError::Implementations)?;
                Ok(Self {
                    program,
                    types,
                    implementations,
                })
            }
        }
    }

    /// What the program requires of a runtime, for [`vibra_nexus::admit`].
    #[must_use]
    pub fn requirements(&self) -> Requirements<'static> {
        let program = self.program.program();
        Requirements {
            abi: ABI_VERSION,
            registry_minor: program.registry_minor(),
            host_symbols: program.host_symbols().into_iter().collect(),
        }
    }

    /// The number of module values a context for this program holds.
    #[must_use]
    pub const fn globals(&self) -> usize {
        self.program.program().globals.len()
    }

    /// The parameters of the program's entry, in the form [`Run`] takes them.
    #[must_use]
    pub fn entry_params(&self) -> Vec<EntryParam> {
        self.program
            .program()
            .entry_params
            .iter()
            .map(|param| EntryParam {
                leaf: param.leaf.clone(),
                optional: param.optional,
            })
            .collect()
    }

    /// The run of the program's entry over this stepper: `params` are
    /// [`Evaluator::entry_params`], `quota` the checkpoints of one call of the
    /// dispatcher, and `limit` the bytes the run's context admits.
    #[must_use]
    pub fn entry<'c>(
        &'c self,
        params: &'c [EntryParam],
        quota: u64,
        limit: u64,
    ) -> Run<'c> {
        let program = self.program.program();
        let entry = program.entry;
        Run {
            code: self,
            entry: entry.0,
            slots: program.function(entry).map_or(0, |entry| entry.slots),
            quota,
            limit,
            globals: u32::try_from(program.globals.len()).unwrap_or(u32::MAX),
            params,
            origins: &program.origins,
            types: &self.types,
            implementations: &self.implementations,
        }
    }

    /// The program as the root of a harness over this stepper: its entry
    /// function, whose result is handed back at whatever type it has. `None`
    /// for a program whose entry takes a parameter, which only a launch
    /// fills.
    #[must_use]
    pub fn root(&self, quota: u64) -> Option<Root<'_>> {
        let program = self.program.program();
        if !program.entry_params.is_empty() {
            return None;
        }
        self.root_at(program.entry, quota)
    }

    /// The root that the function `function` of the program is, with `quota`
    /// checkpoints for one call of the dispatcher: a test of a test table.
    /// `None` for a function the program does not have or that takes a
    /// parameter.
    #[must_use]
    pub fn root_at(&self, function: FuncId, quota: u64) -> Option<Root<'_>> {
        let program = self.program.program();
        let info = program
            .function(function)
            .filter(|info| info.params == 0 && !info.env)?;
        Some(Root {
            code: self,
            function: function.0,
            slots: info.slots,
            quota,
            globals: u32::try_from(program.globals.len()).unwrap_or(u32::MAX),
            origins: &program.origins,
            types: &self.types,
            implementations: &self.implementations,
        })
    }

    /// The program's type table, as each run installs it.
    #[must_use]
    pub const fn types(&self) -> &TypeTable {
        &self.types
    }

    /// The program's implementation table, as each run installs it.
    #[must_use]
    pub const fn implementations(&self) -> &Implementations {
        &self.implementations
    }

    /// Installs the origins and the type table, pushes the entry frame and
    /// fills none of its parameters.
    ///
    /// # Errors
    ///
    /// The host event when the context's limit does not admit the frame.
    pub fn start(&self, ctx: &mut Context<'_>) -> Result<(), Halt> {
        let program = self.program.program();
        let entry = program.entry;
        let slots = program.function(entry).map_or(0, |entry| entry.slots);
        ctx.set_origins(&program.origins)?;
        ctx.set_types(&self.types)?;
        ctx.set_implementations(&self.implementations);
        ctx.enter(entry.0, slots)
    }

    /// What the program has at the function a value names, as the header of a
    /// value over it must say: a function that takes an environment.
    fn callable(&self) -> impl Fn(u32) -> Option<Callable> + 'p {
        let program = self.program.program();
        move |id| {
            let function = program.function(FuncId(id))?;
            function.env.then_some(Callable {
                slots: function.slots,
                params: function.params,
            })
        }
    }

    fn function(&self, ctx: &mut Context<'_>, id: FuncId) -> Done<&'p Function> {
        self.program
            .program()
            .function(id)
            .ok_or_else(|| defect(ctx))
    }

    fn run(&self, ctx: &mut Context<'_>) -> Done<Step> {
        let function = FuncId(ctx.function()?);
        let function = self.function(ctx, function)?;
        let mut block = BlockId(ctx.resume()?);
        loop {
            let Some(body) = function.blocks.get(block.index()) else {
                return Err(defect(ctx));
            };
            for inst in &body.insts {
                self.inst(ctx, inst)?;
            }
            match self.terminator(ctx, &body.term)? {
                Next::Block(next) => block = next,
                Next::Checkpoint(step) => return Ok(step),
            }
        }
    }

    fn inst(&self, ctx: &mut Context<'_>, inst: &Inst) -> Done<()> {
        match inst {
            Inst::Scalar { dst, class, bits } => {
                let class = match class {
                    ScalarClass::I32 => class::I32,
                    ScalarClass::I64 => class::I64,
                    ScalarClass::F32 => class::F32,
                    ScalarClass::F64 => class::F64,
                };
                via!(ctx, Scalar, scalar(dst.0, class, *bits))
            }
            Inst::Constant { dst, constant } => {
                match self.program.program().constants.get(constant.index()) {
                    Some(Constant::Str(text)) => {
                        via!(ctx, Constant, constant_text(dst.0, kind::STR, text))
                    }
                    Some(Constant::Atom(text)) => {
                        via!(ctx, Constant, constant_text(dst.0, kind::ATOM, text))
                    }
                    Some(Constant::Bytes(bytes)) => {
                        via!(ctx, Constant, constant_bytes(dst.0, bytes))
                    }
                    None => Err(defect(ctx)),
                }
            }
            Inst::Reduce => via!(ctx, Reduce, reduce()),
            Inst::Copy { dst, src } => via!(ctx, Copy, copy(dst.0, src.0)),
            Inst::Move { dst, src } => via!(ctx, Move, move_slot(dst.0, src.0)),
            Inst::Drop { slot } => via!(ctx, Drop, drop_slot(slot.0)),
            Inst::Op { dst, op, args } => {
                let op = runtime_op(*op);
                let (Some(left), Some(right)) = (args.first(), args.get(1)) else {
                    return Err(defect(ctx));
                };
                via!(ctx, Op, scalar_op(dst.0, op, left.0, right.0))
            }
            Inst::Intrinsic {
                dst,
                intrinsic,
                args,
                origin,
            } => via!(
                ctx,
                Intrinsic,
                intrinsic(*intrinsic, &slots(args), dst.0, origin.0)
            ),
            Inst::Build {
                dst,
                kind,
                variant,
                cells,
            } => {
                let kind = match kind {
                    ObjectKind::Tuple => kind::TUPLE,
                    ObjectKind::List => kind::LIST,
                    ObjectKind::Record => kind::RECORD,
                    ObjectKind::Enum => kind::VARIANT,
                    ObjectKind::Wrapper => kind::WRAPPER,
                    ObjectKind::Interface => kind::INTERFACE,
                    // The sealed kind, which verification rejects: no
                    // instruction makes a grant.
                    _ => return Err(defect(ctx)),
                };
                via!(ctx, Build, build(dst.0, kind, *variant, &slots(cells)))
            }
            Inst::Cell { dst, object, index } => {
                via!(ctx, Cell, cell(dst.0, object.0, *index))
            }
            Inst::Variant { dst, object } => {
                via!(ctx, Variant, variant_of(dst.0, object.0))
            }
            Inst::Function {
                dst,
                function,
                captures,
            } => {
                let body = self.function(ctx, *function)?;
                via!(
                    ctx,
                    Function,
                    make_function(
                        dst.0,
                        function.0,
                        body.slots,
                        body.params,
                        &slots(captures),
                    )
                )
            }
            Inst::Plan {
                dst,
                function,
                captures,
            } => {
                let frame = self.function(ctx, *function)?.slots;
                via!(ctx, Plan, plan(dst.0, function.0, frame, &slots(captures)))
            }
            Inst::Type { dst, ty } => via!(ctx, Type, type_descriptor(dst.0, ty.0)),
            Inst::Instantiate { dst, ty, args } => {
                via!(ctx, Instantiate, instantiate(dst.0, ty.0, &slots(args)))
            }
            Inst::Select {
                dst,
                interface,
                part,
                receiver,
                arguments,
            } => {
                let part = match part {
                    ExecPart::Member(member) => Part::Member(*member),
                    ExecPart::Choice(choice) => Part::Choice(*choice),
                };
                via!(
                    ctx,
                    Select,
                    select(dst.0, *interface, part, receiver.0, &slots(arguments))
                )
            }
            Inst::Sealed { dst, object } => {
                via!(ctx, Sealed, sealed_of(dst.0, object.0))
            }
            // A kind outside `STEPPED`, which `Evaluator::new` rejects.
            _ => Err(defect(ctx)),
        }
    }

    fn terminator(&self, ctx: &mut Context<'_>, term: &Terminator) -> Done<Next> {
        Ok(match term {
            Terminator::Jump(target) => Next::Block(*target),
            Terminator::Branch {
                cond,
                then_block,
                else_block,
            } => {
                let next =
                    via!(ctx, Branch, branch(cond.0, then_block.0, else_block.0))?;
                Next::Block(BlockId(next))
            }
            Terminator::Switch {
                value,
                targets,
                default,
            } => {
                let targets = targets.iter().map(|block| block.0).collect::<Vec<_>>();
                let next = via!(ctx, Switch, switch(value.0, &targets, default.0))?;
                Next::Block(BlockId(next))
            }
            Terminator::Call {
                callee,
                args,
                dst,
                resume,
            } => {
                let args = slots(args);
                match callee {
                    Callee::Direct(id) => {
                        let frame = self.function(ctx, *id)?.slots;
                        via!(ctx, Call, call(id.0, frame, &args, dst.0, resume.0))?;
                    }
                    Callee::Indirect(slot, origin) => {
                        via!(
                            ctx,
                            Call,
                            call_value(
                                slot.0,
                                &args,
                                dst.0,
                                resume.0,
                                origin.0,
                                self.callable()
                            )
                        )?;
                    }
                    Callee::Plan { plan, origin } => {
                        via!(
                            ctx,
                            Await,
                            await_plan(plan.0, origin.0, dst.0, resume.0)
                        )?;
                    }
                    _ => return Err(defect(ctx)),
                }
                Next::Checkpoint(Step::Continue)
            }
            Terminator::TailCall { callee, args } => {
                let args = slots(args);
                match callee {
                    Callee::Direct(id) => {
                        let frame = self.function(ctx, *id)?.slots;
                        via!(ctx, TailCall, tail_call(id.0, frame, &args))?;
                    }
                    Callee::Indirect(slot, origin) => {
                        via!(
                            ctx,
                            TailCall,
                            tail_call_value(slot.0, &args, origin.0, self.callable())
                        )?;
                    }
                    Callee::Plan { plan, origin } => {
                        via!(ctx, Await, tail_await(plan.0, origin.0))?;
                    }
                    _ => return Err(defect(ctx)),
                }
                Next::Checkpoint(Step::Continue)
            }
            Terminator::TestWorld {
                op,
                args,
                dst,
                resume,
            } => {
                via!(
                    ctx,
                    TestWorld,
                    world_member(*op, &slots(args), dst.0, resume.0)
                )?;
                Next::Checkpoint(Step::Continue)
            }
            Terminator::Host {
                op,
                grant,
                args,
                shape,
                dst,
                resume,
            } => {
                let shape = ReplyShape {
                    ok: shape.ok,
                    err: shape.err,
                    cases: &shape.cases,
                };
                via!(
                    ctx,
                    Host,
                    host(*op, grant.0, &slots(args), shape, dst.0, resume.0)
                )?;
                Next::Checkpoint(Step::Continue)
            }
            Terminator::Global {
                global,
                dst,
                resume,
            } => {
                let Some(initializer) =
                    self.program.program().globals.get(global.index())
                else {
                    return Err(defect(ctx));
                };
                let frame = self.function(ctx, *initializer)?.slots;
                let pushed = via!(
                    ctx,
                    Global,
                    global(global.0, initializer.0, frame, dst.0, resume.0)
                )?;
                if pushed {
                    Next::Checkpoint(Step::Continue)
                } else {
                    Next::Block(*resume)
                }
            }
            Terminator::Return { value } => {
                let done = via!(ctx, Return, ret(value.0))?;
                Next::Checkpoint(if done { Step::Done } else { Step::Continue })
            }
            Terminator::Trap { trap, origin } => {
                return Err(via!(ctx, Trap, trap(*trap, origin.0)));
            }
            // A kind outside `STEPPED`, which `Evaluator::new` rejects.
            _ => return Err(defect(ctx)),
        })
    }
}

/// Records the trap of a toolchain defect: a state verification rules out.
const fn defect(ctx: &mut Context<'_>) -> Halt {
    ctx.trap(Trap::InvalidCheckedProgram, 0)
}
fn slots(slots: &[Slot]) -> Vec<u32> {
    slots.iter().map(|slot| slot.0).collect()
}

impl Code for Evaluator<'_> {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        match self.run(ctx) {
            Ok(step) => step,
            Err(Halt::Trap) => Step::Trap,
            Err(Halt::Reductions) => Step::Reductions,
            Err(Halt::Exhausted) => Step::Exhausted,
            Err(Halt::Failed) => Step::Failed,
        }
    }
}
