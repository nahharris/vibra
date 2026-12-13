//! A work list per activation. Each expression writes one empty destination
//! or leaves the activation. Reading a binding copies it, so operands always
//! own distinct slots even when two of them read the same variable.

use std::collections::BTreeMap;
use vibra_exec::{
    Block, BlockId, Callee, ConstId, Constant, FuncId, Function, GlobalId, Inst, IntOp,
    ObjectKind, Program, ScalarClass, ScalarOp, Slot, Terminator,
};
use vibra_ir::{
    Body, CheckedModuleSet, Construction, Expr, FunctionBody, Node, Pattern,
    SourceOrigin, Type, external::IntegerType,
};

use super::{
    LowerError,
    LowerError::Malformed,
    layout::{self, Literal, Part},
};

type Result<T> = std::result::Result<T, LowerError>;

fn index(value: usize) -> Result<u32> {
    u32::try_from(value).map_err(|_| Malformed("index exceeds the execution IR range"))
}

/// Only reachable module values have an entry in the execution context.
#[derive(Default)]
struct Ids {
    functions: BTreeMap<usize, FuncId>,
    globals: BTreeMap<usize, GlobalId>,
}

pub(super) fn program(
    set: &CheckedModuleSet,
    bodies: &[Body],
    mut allocated: impl FnMut(),
) -> Result<Program> {
    let mut constants = Vec::new();
    let mut origins = Vec::new();
    let mut functions = Vec::new();
    let mut ids = Ids::default();
    let mut initializers = Vec::new();
    for (position, body) in bodies.iter().enumerate() {
        let function = FuncId(index(position)?);
        match *body {
            Body::Function(id) => {
                ids.functions.insert(id, function);
            }
            Body::Global(id) => {
                ids.globals.insert(id, GlobalId(index(initializers.len())?));
                initializers.push(function);
            }
            Body::Closure(_) => return Err(Malformed("unexpected closure")),
        }
    }
    for body in bodies {
        allocated();
        functions.push(Frame::lower(
            set,
            &ids,
            *body,
            &mut constants,
            &mut origins,
        )?);
    }
    Ok(Program::new(functions, FuncId(0))
        .with_globals(initializers)
        .with_constants(constants)
        .with_origins(origins))
}

/// The origin of each instruction, then the terminator, in block order.
/// Core instructions have no explicit origin operand.
#[derive(Default)]
struct Open {
    insts: Vec<Inst>,
    origins: Vec<SourceOrigin>,
}

struct Frame<'a> {
    set: &'a CheckedModuleSet,
    ids: &'a Ids,
    constants: &'a mut Vec<Constant>,
    blocks: Vec<Option<(Block, Vec<SourceOrigin>)>>,
    current: Option<BlockId>,
    open: Open,
    slots: u32,
    free: Vec<Slot>,
    bindings: BTreeMap<usize, Slot>,
}

enum Task<'a> {
    Eval(&'a Node, Slot),
    Drop(&'a Node, Slot),
    Bind(&'a Node, usize, Slot, &'a Node, Slot),
    Build(&'a Node, Slot, ObjectKind, u32, Vec<Slot>),
    Call(&'a Node, Slot, FuncId, Vec<Slot>),
    Pattern(
        &'a Node,
        Slot,
        &'a Node,
        &'a Pattern,
        Option<&'a Node>,
        &'a Node,
    ),
    Success(BlockId, Open),
    Matched(&'a Node, Slot, Vec<Slot>, Vec<(usize, Slot)>, &'a Node),
    Restore(&'a Node, usize, Option<Slot>, Slot),
    Return(&'a Node, Slot),
}

impl Frame<'_> {
    fn lower(
        set: &CheckedModuleSet,
        ids: &Ids,
        body: Body,
        constants: &mut Vec<Constant>,
        origins: &mut Vec<SourceOrigin>,
    ) -> Result<Function> {
        let (name, body, params) = match body {
            Body::Function(id) => {
                let function = set
                    .functions()
                    .get(id)
                    .ok_or(Malformed("unknown function"))?;
                let (FunctionBody::Expr(body), Type::Fn(signature)) =
                    (&function.body, function.signature.type_info())
                else {
                    return Err(Malformed("expected a source function"));
                };
                (
                    &function.name,
                    body.as_ref(),
                    index(signature.slot_count())?,
                )
            }
            Body::Global(id) => {
                let global =
                    set.globals().get(id).ok_or(Malformed("unknown global"))?;
                (&global.name, &global.initializer, 0)
            }
            Body::Closure(_) => return Err(Malformed("unexpected closure")),
        };
        let mut frame = Frame {
            set,
            ids,
            constants,
            blocks: vec![None],
            current: Some(BlockId(0)),
            open: Open::default(),
            slots: params,
            free: Vec::new(),
            bindings: (0..params).map(|i| (Slot(i).index(), Slot(i))).collect(),
        };
        let dst = frame.slot()?;
        let mut work = vec![Task::Return(body, dst), Task::Eval(body, dst)];
        while let Some(task) = work.pop() {
            frame.step(task, &mut work)?;
        }
        let mut blocks = Vec::new();
        for pending in frame.blocks {
            let (block, spans) = pending.ok_or(Malformed("unterminated block"))?;
            origins.extend(spans);
            blocks.push(block);
        }
        Ok(Function::new(name, params, false, frame.slots, blocks))
    }

    fn slot(&mut self) -> Result<Slot> {
        if let Some(slot) = self.free.pop() {
            return Ok(slot);
        }
        if self.slots >= vibra_exec::MAX_SLOTS {
            return Err(Malformed("execution frame too large"));
        }
        let slot = Slot(self.slots);
        self.slots += 1;
        Ok(slot)
    }

    fn emit(&mut self, node: &Node, inst: Inst) {
        self.open.insts.push(inst);
        self.open.origins.push(node.origin.clone());
    }

    fn end(&mut self, node: &Node, term: Terminator) -> Result<()> {
        let id = self.current.take().ok_or(Malformed("no active block"))?;
        let Open { insts, mut origins } = std::mem::take(&mut self.open);
        origins.push(node.origin.clone());
        *self
            .blocks
            .get_mut(id.index())
            .ok_or(Malformed("unknown block"))? =
            Some((Block { insts, term }, origins));
        Ok(())
    }

    fn step<'n>(&mut self, task: Task<'n>, work: &mut Vec<Task<'n>>) -> Result<()> {
        match task {
            // A return skips pending expressions, but still unwinds the
            // lowering's lexical environment, including shadowed slots.
            Task::Restore(node, index, previous, slot) => {
                if let Some(old) = previous {
                    self.bindings.insert(index, old);
                } else {
                    self.bindings.remove(&index);
                }
                if self.current.is_some() {
                    self.emit(node, Inst::Drop { slot });
                }
                self.free.push(slot);
            }
            Task::Success(id, open) => {
                self.current = Some(id);
                self.open = open;
            }
            _ if self.current.is_none() => {}
            Task::Matched(node, dst, cells, bindings, body) => {
                for (index, src) in bindings {
                    let slot = self.slot()?;
                    self.emit(node, Inst::Move { dst: slot, src });
                    self.bind(node, index, slot, work);
                }
                // Drop accepts an empty slot too, including a moved binding.
                for cell in cells {
                    self.emit(node, Inst::Drop { slot: cell });
                    if cell != dst {
                        self.free.push(cell);
                    }
                }
                work.push(Task::Eval(body, dst));
            }
            Task::Eval(node, dst) => self.eval(node, dst, work)?,
            Task::Drop(node, slot) => self.emit(node, Inst::Drop { slot }),
            Task::Bind(node, index, slot, body, dst) => {
                self.bind(node, index, slot, work);
                work.push(Task::Eval(body, dst));
            }
            Task::Build(node, dst, kind, variant, cells) => {
                self.free.extend(&cells);
                self.emit(
                    node,
                    Inst::Build {
                        dst,
                        kind,
                        variant,
                        cells,
                    },
                );
            }
            Task::Call(node, dst, function, args) => {
                self.free.extend(&args);
                let callee = Callee::Direct(function);
                if matches!(node.expr, Expr::TailCall { .. }) {
                    self.end(node, Terminator::TailCall { callee, args })?;
                } else {
                    let resume = self.block()?;
                    self.end(
                        node,
                        Terminator::Call {
                            callee,
                            args,
                            dst,
                            resume,
                        },
                    )?;
                    self.current = Some(resume);
                }
            }
            Task::Pattern(node, dst, subject, pattern, fallback, body) => {
                let parts = layout::pattern_parts(
                    self.set,
                    subject,
                    pattern,
                    fallback.is_some(),
                )
                .ok_or(Malformed("unsupported pattern"))?;
                self.pattern(node, dst, parts, fallback, body, work)?;
            }
            Task::Return(node, value) => {
                self.end(node, Terminator::Return { value })?
            }
        }
        Ok(())
    }

    fn eval<'n>(
        &mut self,
        node: &'n Node,
        dst: Slot,
        work: &mut Vec<Task<'n>>,
    ) -> Result<()> {
        match &node.expr {
            Expr::Literal(constant) => match layout::literal(self.set, constant)
                .ok_or(Malformed("unsupported constant"))?
            {
                Literal::Scalar(bits) => self.scalar(node, dst, bits),
                Literal::Text(text) => {
                    let constant = ConstId(index(self.constants.len())?);
                    self.constants.push(Constant::Str(text.to_owned()));
                    self.emit(node, Inst::Constant { dst, constant });
                }
            },
            Expr::Global(id) => {
                let global = *self
                    .ids
                    .globals
                    .get(id)
                    .ok_or(Malformed("unreachable global"))?;
                let resume = self.block()?;
                self.end(
                    node,
                    Terminator::Global {
                        global,
                        dst,
                        resume,
                    },
                )?;
                self.current = Some(resume);
            }
            Expr::Variable { slot, .. } => {
                let src = *self
                    .bindings
                    .get(slot)
                    .ok_or(Malformed("unbound variable"))?;
                self.emit(node, Inst::Copy { dst, src });
            }
            Expr::Return(value) => {
                work.push(Task::Return(node, dst));
                work.push(Task::Eval(value, dst));
            }
            Expr::Sequence(nodes) => {
                let (last, prefix) =
                    nodes.split_last().ok_or(Malformed("empty sequence"))?;
                work.push(Task::Eval(last, dst));
                for statement in prefix.iter().rev() {
                    work.push(Task::Drop(statement, dst));
                    work.push(Task::Eval(statement, dst));
                }
            }
            Expr::Let { slot, value, body } => {
                if let Some(binding) = slot {
                    let temp = self.slot()?;
                    work.push(Task::Bind(node, *binding, temp, body, dst));
                    work.push(Task::Eval(value, temp));
                } else {
                    work.push(Task::Eval(body, dst));
                    work.push(Task::Drop(node, dst));
                    work.push(Task::Eval(value, dst));
                }
            }
            Expr::Construct {
                value_type,
                construction,
            } => {
                let (kind, variant, operands) = match construction {
                    Construction::Wrapper(inner) => {
                        (ObjectKind::Wrapper, 0, vec![(0, inner.as_ref())])
                    }
                    Construction::List(elements) => {
                        (ObjectKind::List, 0, elements.iter().enumerate().collect())
                    }
                    Construction::Case { case, fields } => {
                        let (variant, declared) =
                            layout::case(self.set, value_type, case)
                                .ok_or(Malformed("unknown case"))?;
                        if layout::is_bool(self.set, value_type) {
                            self.scalar(node, dst, variant);
                            return Ok(());
                        }
                        let positions = declared
                            .fields
                            .iter()
                            .enumerate()
                            .map(|(i, (name, _))| (name, i))
                            .collect::<BTreeMap<_, _>>();
                        let mut operands = Vec::new();
                        for (name, field) in fields {
                            operands.push((
                                *positions
                                    .get(name)
                                    .ok_or(Malformed("unknown field"))?,
                                field,
                            ));
                        }
                        (ObjectKind::Enum, variant, operands)
                    }
                    _ => return Err(Malformed("unexpected construction")),
                };
                self.operands(operands, work, |cells| {
                    Task::Build(node, dst, kind, variant, cells)
                })?;
            }
            Expr::Call { target, arguments } | Expr::TailCall { target, arguments } => {
                let (id, Type::Fn(ref signature)) = layout::callee(self.set, target)
                    .ok_or(Malformed("unknown callee"))?
                else {
                    return Err(Malformed("expected a function"));
                };
                let function = *self
                    .ids
                    .functions
                    .get(&id)
                    .ok_or(Malformed("unreachable callee"))?;
                let mut operands =
                    arguments.positional.iter().enumerate().collect::<Vec<_>>();
                for (name, arg) in &arguments.labelled {
                    let position = signature
                        .labels
                        .entries()
                        .binary_search_by(|(label, _)| label.cmp(name))
                        .map_err(|_| Malformed("unknown label"))?;
                    operands.push((signature.parameters.len() + position, arg));
                }
                self.operands(operands, work, |args| {
                    Task::Call(node, dst, function, args)
                })?;
            }
            Expr::LetElse {
                pattern,
                value,
                fallback,
                body,
            } => {
                work.push(Task::Pattern(
                    node,
                    dst,
                    value,
                    pattern,
                    Some(fallback),
                    body,
                ));
                work.push(Task::Eval(value, dst));
            }
            Expr::Match { subject, arms, .. } => {
                let [arm] = arms.as_slice() else {
                    return Err(Malformed("expected a single arm"));
                };
                work.push(Task::Pattern(
                    node,
                    dst,
                    subject,
                    &arm.pattern,
                    None,
                    &arm.body,
                ));
                work.push(Task::Eval(subject, dst));
            }
            _ => return Err(Malformed("unexpected expression after preflight")),
        }
        Ok(())
    }

    fn scalar(&mut self, node: &Node, dst: Slot, bits: u32) {
        self.emit(
            node,
            Inst::Scalar {
                dst,
                class: ScalarClass::I32,
                bits: u64::from(bits),
            },
        );
    }

    fn block(&mut self) -> Result<BlockId> {
        let next = BlockId(index(self.blocks.len())?);
        self.blocks.push(None);
        Ok(next)
    }

    fn bind<'n>(
        &mut self,
        node: &'n Node,
        index: usize,
        slot: Slot,
        work: &mut Vec<Task<'n>>,
    ) {
        let previous = self.bindings.insert(index, slot);
        work.push(Task::Restore(node, index, previous, slot));
    }

    /// Schedule in written order. Only the consumer sees layout order.
    fn operands<'n>(
        &mut self,
        operands: Vec<(usize, &'n Node)>,
        work: &mut Vec<Task<'n>>,
        consume: impl FnOnce(Vec<Slot>) -> Task<'n>,
    ) -> Result<()> {
        let slots = (0..operands.len())
            .map(|_| self.slot())
            .collect::<Result<Vec<_>>>()?;
        let mut pending = Vec::new();
        for (position, node) in operands {
            let dst = *slots
                .get(position)
                .ok_or(Malformed("invalid operand position"))?;
            pending.push(Task::Eval(node, dst));
        }
        work.push(consume(slots));
        work.extend(pending.into_iter().rev());
        Ok(())
    }

    /// All failed tests share the fallback. Emit it before installing any
    /// successful bindings. The fallback leaves the activation on every path.
    fn pattern<'n>(
        &mut self,
        node: &'n Node,
        dst: Slot,
        parts: Vec<Part>,
        fallback: Option<&'n Node>,
        body: &'n Node,
        work: &mut Vec<Task<'n>>,
    ) -> Result<()> {
        let mut cells = vec![dst];
        let mut bindings = Vec::new();
        let mut failure = None;
        let mut scratch = Vec::new();
        for part in parts {
            let cell = |parent: usize| {
                cells
                    .get(parent)
                    .copied()
                    .ok_or(Malformed("missing pattern parent"))
            };
            match part {
                Part::Bind { parent, slot } => bindings.push((slot, cell(parent)?)),
                Part::Read { parent, index } => {
                    let object = cell(parent)?;
                    let dst = self.slot()?;
                    self.emit(node, Inst::Cell { dst, object, index });
                    cells.push(dst);
                }
                Part::Test {
                    parent,
                    variant,
                    scalar,
                } => {
                    let object = cell(parent)?;
                    let actual = if scalar {
                        object
                    } else {
                        let dst = self.slot()?;
                        self.emit(node, Inst::Variant { dst, object });
                        scratch.push(dst);
                        dst
                    };
                    let expected = self.slot()?;
                    self.scalar(node, expected, variant);
                    let cond = self.slot()?;
                    self.emit(
                        node,
                        Inst::Op {
                            dst: cond,
                            op: ScalarOp::Int(IntOp::Equal, IntegerType::U32),
                            args: vec![actual, expected],
                        },
                    );
                    scratch.extend([expected, cond]);
                    let then_block = self.block()?;
                    let else_block = match failure {
                        Some(id) => id,
                        None => {
                            let id = self.block()?;
                            failure = Some(id);
                            id
                        }
                    };
                    self.end(
                        node,
                        Terminator::Branch {
                            cond,
                            then_block,
                            else_block,
                        },
                    )?;
                    self.current = Some(then_block);
                }
            }
        }
        cells.extend(scratch);
        if let Some(fail) = failure {
            let fallback = fallback.ok_or(Malformed("missing fallback"))?;
            let success = self
                .current
                .replace(fail)
                .ok_or(Malformed("missing success block"))?;
            // Keep the reads after the last test on the success edge.
            let open = std::mem::take(&mut self.open);
            // A test can fail before later cells are read. Drop reconciles
            // their full and empty incoming states without a read.
            for slot in &cells {
                self.emit(node, Inst::Drop { slot: *slot });
            }
            work.push(Task::Matched(node, dst, cells, bindings, body));
            work.push(Task::Success(success, open));
            work.push(Task::Return(fallback, dst));
            work.push(Task::Eval(fallback, dst));
        } else {
            work.push(Task::Matched(node, dst, cells, bindings, body));
        }
        Ok(())
    }
}
