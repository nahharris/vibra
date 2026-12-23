//! A work list per activation. Each expression writes one empty destination
//! or leaves the activation. Reading a binding copies it, so operands always
//! own distinct slots even when two of them read the same variable.

use std::collections::{BTreeMap, VecDeque};
use std::ops::Range;
use std::sync::Arc;

use vibra_exec::{
    Block, BlockId, Callee, ConstId, Constant, FuncId, Function, GlobalId, Inst, IntOp,
    ObjectKind, OriginId, Program, ReplyShape, ScalarClass, ScalarOp, Slot, Terminator,
    TypeInterner,
};
use vibra_ir::ContractCall;
use vibra_ir::{
    Arguments, Body, CallTarget, CheckedModuleSet, CheckedProgram, ClosureBody,
    Construction, ExitGuard, Expr, FunctionBody, Guard, Library, MatchArm, Node,
    Pattern, SourceOrigin, Substitution, Type, TypeBody,
    arena::FUNCTION_HEADER,
    external::{CompilerIntrinsic, IntegerType, host::HostOp},
};

use super::{
    LowerError,
    LowerError::Malformed,
    dict,
    layout::{self, Grant, Literal, Part, Piece, Scope},
    select,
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

/// A function no body of the reachable list is: one that is entered through
/// a function value, or that enters one.
enum Unit {
    /// The body a value of the module function at this index runs: it takes
    /// the function's operands and an environment that holds the descriptor
    /// of each of the function's type arguments, and tail-calls the function
    /// with the descriptors in front.
    Wrapper(usize),
    /// A zero-argument function over the creator's descriptors. A label's
    /// constant is evaluated only when that label was omitted.
    Default(Box<Node>, Scope, String),
    /// A selected label takes the same leading descriptors as its member.
    SelectedDefault(Box<Node>, Scope, String),
    /// The body of an anonymous callable, under the positions of its
    /// creator, with the name of the body that creates it.
    Closure(Arc<ClosureBody>, Scope, String),
    /// What a plan over a procedure value of this many operands enters: it
    /// takes the value, then the operands, and tail-calls the value. A plan
    /// names a function without an environment, and this is that function.
    Apply(usize, SourceOrigin),
    /// What a plan over a procedure member of an interface value enters
    /// when the member's result has a `Self` position: it takes the function
    /// value of the member, the descriptor of the held type, then this many
    /// operands, calls the value, and reboxes the result along this type.
    Reboxed(usize, Type, SourceOrigin),
    /// The insertion of the pairs of a dict in key order, one for the
    /// program, with the origin of the first dict that needs it.
    Insertion(SourceOrigin),
    /// The search of a dict for a key, one for the program, with the origin
    /// of the first lookup that needs it.
    Find(SourceOrigin),
    Fold(SourceOrigin),
}

/// The functions after those of the reachable bodies, in the order the
/// emission first needs each.
struct Extra {
    /// The function the next unit is.
    next: u32,
    pending: VecDeque<Unit>,
    wrappers: BTreeMap<usize, FuncId>,
    // Reusing a named function in its own default must not enqueue it again.
    defaults: BTreeMap<(usize, usize), FuncId>,
    applies: BTreeMap<usize, FuncId>,
    insertion: Option<FuncId>,
    find: Option<FuncId>,
}

impl Extra {
    fn push(&mut self, unit: Unit) -> Result<FuncId> {
        let id = FuncId(self.next);
        self.next = self
            .next
            .checked_add(1)
            .ok_or(Malformed("index exceeds the execution IR range"))?;
        self.pending.push_back(unit);
        Ok(id)
    }

    /// The wrapper of the module function `function`, one for the program.
    fn wrapper(&mut self, function: usize) -> Result<FuncId> {
        if let Some(id) = self.wrappers.get(&function) {
            return Ok(*id);
        }
        let id = self.push(Unit::Wrapper(function))?;
        self.wrappers.insert(function, id);
        Ok(id)
    }

    /// The function a plan over a procedure value of `count` operands
    /// enters, one for the program.
    fn apply(&mut self, count: usize, origin: &SourceOrigin) -> Result<FuncId> {
        if let Some(id) = self.applies.get(&count) {
            return Ok(*id);
        }
        let id = self.push(Unit::Apply(count, origin.clone()))?;
        self.applies.insert(count, id);
        Ok(id)
    }

    /// The function that inserts the pairs of a dict in key order, one for
    /// the program.
    fn insertion(&mut self, origin: &SourceOrigin) -> Result<FuncId> {
        if let Some(id) = self.insertion {
            return Ok(id);
        }
        let id = self.push(Unit::Insertion(origin.clone()))?;
        self.insertion = Some(id);
        Ok(id)
    }

    /// The function that looks a key up in a dict, one for the program.
    fn find(&mut self, origin: &SourceOrigin) -> Result<FuncId> {
        if let Some(id) = self.find {
            return Ok(id);
        }
        let id = self.push(Unit::Find(origin.clone()))?;
        self.find = Some(id);
        Ok(id)
    }
}

/// The functions of `program` over the type table `types`, which gains the
/// type of every descriptor a body writes: the caller attaches the table,
/// with whatever it interns beside.
///
/// The functions and the initializers of `bodies` come first, in their
/// order. An anonymous callable is lowered where a lowered body creates it,
/// so its place in `bodies` gives it no function: its body, the wrapper of
/// each module function used as a value, and the function a plan over a
/// procedure value enters follow, in the order the emission first needs
/// each.
pub(super) fn program(
    program: &CheckedProgram,
    bodies: &[Body],
    mut allocated: impl FnMut(),
    types: &mut TypeInterner,
    tests: bool,
) -> Result<Program> {
    let mut constants = Vec::new();
    let mut origins = Vec::new();
    let mut functions = Vec::new();
    let mut ids = Ids::default();
    let mut initializers = Vec::new();
    let mut table = select::Table::default();
    let mut count = 0_u32;
    for body in bodies {
        let function = FuncId(count);
        match *body {
            Body::Function(id) => {
                ids.functions.insert(id, function);
            }
            Body::Global(id) => {
                ids.globals.insert(id, GlobalId(index(initializers.len())?));
                initializers.push(function);
            }
            Body::Closure(_) => continue,
        }
        count = count
            .checked_add(1)
            .ok_or(Malformed("index exceeds the execution IR range"))?;
    }
    let mut extra = Extra {
        next: count,
        pending: VecDeque::new(),
        wrappers: BTreeMap::new(),
        defaults: BTreeMap::new(),
        applies: BTreeMap::new(),
        insertion: None,
        find: None,
    };
    for body in bodies {
        if matches!(body, Body::Closure(_)) {
            continue;
        }
        allocated();
        let shared = Shared {
            program,
            ids: &ids,
            extra: &mut extra,
            constants: &mut constants,
            types,
            table: &mut table,
        };
        functions.push(Frame::lower(shared, *body, &mut origins, tests)?);
    }
    while let Some(unit) = extra.pending.pop_front() {
        allocated();
        let shared = Shared {
            program,
            ids: &ids,
            extra: &mut extra,
            constants: &mut constants,
            types,
            table: &mut table,
        };
        functions.push(match unit {
            Unit::SelectedDefault(node, scope, name) => {
                let taken = index(scope.count())?;
                Frame::new(shared, name, scope, None, taken, None)?.body(
                    &mut origins,
                    Input::Default(&node),
                    None,
                    None,
                    0..0,
                )?
            }
            Unit::Default(node, scope, name) => {
                let env = Env {
                    slot: Slot(0),
                    labels: 0,
                    captures: 0,
                };
                Frame::new(shared, name, scope, Some(env), 1, None)?.body(
                    &mut origins,
                    Input::Default(&node),
                    None,
                    None,
                    0..0,
                )?
            }
            Unit::Wrapper(function) => Frame::wrapper(shared, function, &mut origins)?,
            Unit::Closure(closure, scope, name) => {
                Frame::closure(shared, &closure, scope, name, &mut origins)?
            }
            Unit::Apply(count, origin) => {
                Frame::apply_body(shared, count, &origin, &mut origins)?
            }
            Unit::Reboxed(count, result, origin) => {
                Frame::reboxed_body(shared, count, &result, &origin, &mut origins)?
            }
            Unit::Insertion(origin) => {
                dict::insertion(program.module_set(), &origin, &mut origins)?
            }
            Unit::Fold(origin) => dict::fold(&origin, &mut origins)?,
            Unit::Find(origin) => {
                dict::find(program.module_set(), &origin, &mut origins)?
            }
        });
    }
    // The entries of the selected members follow every other function.
    let implementations = table.finish(
        program.module_set(),
        &ids.functions,
        &mut functions,
        &mut origins,
        types,
    )?;
    Ok(Program::new(functions, FuncId(0))
        .with_globals(initializers)
        .with_constants(constants)
        .with_origins(origins)
        .with_implementations(implementations))
}

/// Starts `lowered` in a function that takes the grant leaves of the entry,
/// whose parameters have the grant shapes `shapes`: it builds each record
/// parameter from its leaves, innermost first and each in storage order,
/// moves every leaf into exactly one cell or argument, and calls the entry
/// in tail position. The entry keeps its own guards and its own ending, and
/// nothing is left of the added frame. Each of its instructions and its
/// terminator has the origin of the entry, `origin`.
pub(super) fn record_entry(
    lowered: &mut Program,
    shapes: &[Grant],
    origin: &SourceOrigin,
) -> Result<()> {
    let entry = lowered.entry;
    let name = lowered
        .functions
        .get(entry.index())
        .ok_or(Malformed("unknown entry"))?
        .name
        .clone();
    let leaves = index(shapes.iter().map(|shape| shape.leaves().len()).sum())?;
    let mut built = Built {
        next: 0,
        slots: leaves,
        insts: Vec::new(),
    };
    let args = shapes
        .iter()
        .map(|shape| built.cell(shape))
        .collect::<Result<Vec<_>>>()?;
    let spans = built.insts.len() + 1;
    let block = Block {
        insts: built.insts,
        term: Terminator::TailCall {
            callee: Callee::Direct(entry),
            args,
        },
    };
    lowered.entry = FuncId(index(lowered.functions.len())?);
    lowered.functions.push(Function::new(
        format!("{name} (grant leaves)"),
        leaves,
        false,
        built.slots,
        vec![block],
    ));
    lowered
        .origins
        .extend(std::iter::repeat_n(origin.clone(), spans));
    Ok(())
}

/// The frame of [`record_entry`] as it is built.
struct Built {
    /// The parameter that holds the next leaf.
    next: u32,
    /// The size of the frame so far.
    slots: u32,
    insts: Vec<Inst>,
}

impl Built {
    /// The slot that holds a value of `shape`: the next leaf, or a record
    /// built from the cells of its fields. A record nests at most as deep as
    /// its type does.
    fn cell(&mut self, shape: &Grant) -> Result<Slot> {
        match shape {
            Grant::Leaf(_) => {
                let leaf = Slot(self.next);
                self.next += 1;
                Ok(leaf)
            }
            Grant::Record(fields) => {
                let cells = fields
                    .iter()
                    .map(|(_, field)| self.cell(field))
                    .collect::<Result<Vec<_>>>()?;
                let dst = Slot(self.slots);
                self.slots = self
                    .slots
                    .checked_add(1)
                    .ok_or(Malformed("index exceeds the execution IR range"))?;
                self.insts.push(Inst::Build {
                    dst,
                    kind: ObjectKind::Record,
                    variant: 0,
                    cells,
                });
                Ok(dst)
            }
        }
    }
}
/// The origin of each instruction, then the terminator, in block order.
/// Core instructions have no explicit origin operand.
#[derive(Default)]
struct Open {
    insts: Vec<Inst>,
    origins: Vec<SourceOrigin>,
}

/// What every frame of one program writes to.
struct Shared<'a> {
    program: &'a CheckedProgram,
    ids: &'a Ids,
    extra: &'a mut Extra,
    constants: &'a mut Vec<Constant>,
    types: &'a mut TypeInterner,
    table: &'a mut select::Table,
}

/// The environment of a body that is entered through a function value: the
/// slot after its operands, which holds the value itself.
#[derive(Clone, Copy)]
struct Env {
    slot: Slot,
    /// One default function per label in canonical order, before captures.
    labels: u32,
    /// The value captures. The descriptors of the creator follow them.
    captures: u32,
}

struct Frame<'a> {
    program: &'a CheckedProgram,
    set: &'a CheckedModuleSet,
    ids: &'a Ids,
    extra: &'a mut Extra,
    constants: &'a mut Vec<Constant>,
    types: &'a mut TypeInterner,
    /// The interfaces, members and choices the program selects.
    table: &'a mut select::Table,
    /// The name of the body, which names the closures it creates.
    name: String,
    /// The open forms of the body's types. Without an environment the first
    /// slots of the frame, one for each, hold the descriptors the activation
    /// was passed, which the body never writes. The body of a closure has
    /// the scope of its creator, and reads each descriptor from its
    /// environment where it needs one.
    scope: Scope,
    env: Option<Env>,
    /// The slots a caller fills: the descriptors, the operands and the
    /// environment.
    entry: u32,
    /// The defaults being filled, innermost last: the scope of the callee
    /// whose default it is, and the type of each of its descriptors in the
    /// terms of what encloses the call. A default is written in the terms of
    /// its callee and evaluated in the frame of the caller.
    contexts: Vec<(Scope, Vec<Type>)>,
    blocks: Vec<Option<(Block, Vec<SourceOrigin>)>>,
    current: Option<BlockId>,
    open: Open,
    slots: u32,
    free: Vec<Slot>,
    carrier: Option<(u32, u32, bool)>,
    /// Set only while lowering the body, never inside either guard.
    exit: Option<(Option<BlockId>, Slot)>,
    bindings: BTreeMap<usize, Slot>,
    /// The join of each `match` of several arms, once a body reaches it.
    joins: Vec<Option<BlockId>>,
}

enum Input<'a> {
    Default(&'a Node),
    Source(&'a Node),
    Registry(CompilerIntrinsic, &'a [Type], &'a SourceOrigin),
    World(vibra_ir::external::host::TestWorldOp, &'a SourceOrigin),
    Host(HostOp, ReplyShape, &'a SourceOrigin),
}

#[derive(Clone, Copy)]
enum Continuation {
    Tail,
    Resume,
    Diverge,
}

enum Task<'a> {
    InstallLiteral(&'a Node, Slot),
    Eval(&'a Node, Slot),
    Fill(&'a Node, Slot, Slot, u32),
    Drop(&'a Node, Slot),
    Bind(&'a Node, usize, Slot, &'a Node, Slot),
    Build(&'a Node, Slot, ObjectKind, u32, Vec<Slot>),
    /// The dict of the keys and values in the slots, alternately in written
    /// order, whose keys the module function of this index compares.
    Dict(&'a Node, Slot, Option<usize>, Vec<Slot>, &'a Type),
    /// A lookup in the collection of this type in the first slot, by the
    /// index or the key in the second.
    Lookup(&'a Node, Slot, Type, Vec<Slot>),
    /// A call of a function with the types of the descriptors it takes
    /// before its operands.
    Call(&'a Node, Slot, FuncId, Vec<Slot>, Vec<Type>, Continuation),
    /// A plan over a procedure, with the same.
    Plan(&'a Node, Slot, FuncId, Vec<Slot>, Vec<Type>),
    /// A call of the member a selection gives, with the call, the numbers
    /// of the interface and the member, and the operands; with a slot, the
    /// interface value in it gives the descriptor of the receiver.
    Selected(
        &'a Node,
        Slot,
        &'a ContractCall,
        (u32, u32),
        Vec<Slot>,
        Option<Continuation>,
        Option<Slot>,
    ),
    /// A call through the interface value among the operands, with the
    /// call, the numbers of the interface and the member, and the operands.
    Held(
        &'a Node,
        Slot,
        &'a ContractCall,
        (u32, u32),
        Vec<Slot>,
        Held,
    ),
    /// A call through the function value in the second slot, which is
    /// borrowed, or without a continuation a plan over it, which takes it.
    Apply(&'a Node, Slot, Slot, Vec<Slot>, Option<Continuation>),
    /// The end of a call no value can reach, over its written operands.
    Vacant(&'a Node, Vec<Slot>),
    /// Builds the value of an anonymous callable over its value captures,
    /// then the descriptors of its creator.
    Closure(&'a Node, Slot, &'a Arc<ClosureBody>, Vec<Slot>),
    /// Evaluates the default of an omitted label of a callee of this scope,
    /// called at these types.
    Default(&'a Node, Slot, Scope, Vec<Type>),
    /// Leaves the default being filled.
    Leave,
    /// Awaits a plan in a temporary of the `await` itself.
    Await(&'a Node, Slot, Slot),
    Try(&'a Node, Slot, Slot),
    /// Reads cell `index` of the record in the temporary into `dst`, then
    /// drops the temporary. The projected value keeps its own reference.
    Project(&'a Node, Slot, Slot, u32),
    /// Packs the held value in the second slot with the descriptor of its
    /// type, which may be open in the activation's type arguments, into an
    /// interface value.
    Widen(&'a Node, Slot, Slot, Type),
    Validate(&'a Node, Slot, Vec<Slot>, &'a Type),
    Intrinsic(&'a Node, Slot, CompilerIntrinsic, Vec<Slot>),
    Pattern(
        &'a Node,
        Slot,
        &'a Node,
        &'a Pattern,
        Option<&'a Node>,
        &'a Node,
    ),
    Branch(&'a Node, Slot, &'a Node, Option<&'a Node>),
    Else(&'a Node, Slot, BlockId, Option<&'a Node>),
    Join(&'a Node, BlockId),
    Success(BlockId, Open),
    /// Installs the bindings, then releases the cells, all but the kept one
    /// to the free list, and runs the body into the destination.
    Matched(
        &'a Node,
        Slot,
        Slot,
        Vec<Slot>,
        Vec<(usize, Slot)>,
        &'a Node,
    ),
    /// Tries the arm of a `match` at the index.
    Arm(MatchState<'a>, usize),
    /// Leaves a matched body for the join of its `match`.
    ArmEnd(&'a Node, usize),
    /// The block an arm's failed tests reach: releases the arm's own cells
    /// and tries the next arm, or stops at an impossible subject.
    ArmFailed(MatchState<'a>, usize, BlockId, Vec<Slot>),
    /// Continues at the join of a `match`, if a body reaches it, and frees
    /// the subject's slot.
    MatchEnd(usize, Slot),
    Restore(&'a Node, usize, Option<Slot>, Slot),
    Return(&'a Node, Slot),
}

/// How a call through an interface value is made.
struct Held {
    /// The operand that is the receiver.
    receiver: usize,
    /// The member's written result type, with `Self` left open, when it has
    /// a `Self` position: the result is reboxed along it.
    result: Option<Type>,
    /// How a function member is entered, and nothing for a procedure member,
    /// whose application builds a plan.
    next: Option<Continuation>,
    /// The member the interface binds for a sealed grant, with the types of
    /// the descriptors it takes.
    grant: Option<(FuncId, Vec<Type>)>,
}

/// Whether `ty` has a `Self` position.
fn mentions_self(ty: &Type) -> bool {
    let mut found = false;
    ty.visit(&mut |inner| found |= *inner == Type::SelfType);
    found
}

/// What every arm of one `match` of several arms shares.
#[derive(Clone, Copy)]
struct MatchState<'a> {
    /// The `match`.
    node: &'a Node,
    /// The destination of the `match`, which the matched body writes.
    dst: Slot,
    /// The slot that holds the subject until an arm consumes it.
    subject: Slot,
    /// The subject's expression, which gives its type.
    subject_node: &'a Node,
    arms: &'a [MatchArm],
    /// The index of the `match`'s join in `Frame::joins`.
    join: usize,
}

/// Whether the value about to be written is the operand of a `return` with
/// nothing left to do. The checked IR marks a call in that position, and an
/// `await` by its place alone. Leaving the scope of a binding is no work, and
/// neither is leaving a branch of an `if` or an arm of a `match` for its join.
fn returned(work: &[Task<'_>]) -> bool {
    work.iter()
        .rev()
        .find(|task| {
            !matches!(
                task,
                Task::Restore(..)
                    | Task::Else(..)
                    | Task::Join(..)
                    | Task::ArmEnd(..)
                    | Task::ArmFailed(..)
                    | Task::MatchEnd(..)
            )
        })
        .is_some_and(|task| {
            matches!(task, Task::Return(node, _) if matches!(node.expr, Expr::Return(_)))
        })
}

impl<'a> Frame<'a> {
    /// A frame of `taken` filled slots, the last of them the environment
    /// when there is one, with nothing emitted.
    fn new(
        shared: Shared<'a>,
        name: String,
        scope: Scope,
        env: Option<Env>,
        taken: u32,
        carrier: Option<(u32, u32, bool)>,
    ) -> Result<Self> {
        if taken > vibra_exec::MAX_SLOTS {
            return Err(Malformed("execution frame too large"));
        }
        let Shared {
            program,
            ids,
            extra,
            constants,
            types,
            table,
        } = shared;
        Ok(Frame {
            program,
            set: program.module_set(),
            ids,
            extra,
            constants,
            types,
            table,
            name,
            scope,
            env,
            entry: taken,
            contexts: Vec::new(),
            blocks: vec![None],
            current: Some(BlockId(0)),
            open: Open::default(),
            slots: taken,
            free: Vec::new(),
            carrier,
            exit: None,
            bindings: BTreeMap::new(),
            joins: Vec::new(),
        })
    }

    /// The body a value of the module function `function` runs.
    fn wrapper(
        shared: Shared<'a>,
        function: usize,
        origins: &mut Vec<SourceOrigin>,
    ) -> Result<Function> {
        let callee = shared
            .program
            .module_set()
            .functions()
            .get(function)
            .ok_or(Malformed("unknown function"))?;
        let target = *shared
            .ids
            .functions
            .get(&function)
            .ok_or(Malformed("unreachable function value"))?;
        let params = index(
            layout::inputs(callee.signature.type_info())
                .ok_or(Malformed("expected a callable"))?
                .count(),
        )?;
        let descriptors = index(Scope::of(callee).count())?;
        let env = Env {
            slot: Slot(params),
            labels: index(callee.defaults.len())?,
            captures: descriptors,
        };
        let taken = params
            .checked_add(1)
            .ok_or(Malformed("execution frame too large"))?;
        let name = format!("{} as a value", callee.name);
        let mut frame =
            Frame::new(shared, name, Scope::default(), Some(env), taken, None)?;
        let mut args = Vec::new();
        for position in 0..descriptors {
            let dst = frame.slot()?;
            frame.open.origins.push(callee.origin.clone());
            frame.open.insts.push(Inst::Cell {
                dst,
                object: env.slot,
                index: FUNCTION_HEADER
                    .checked_add(env.labels)
                    .and_then(|first| first.checked_add(position))
                    .ok_or(Malformed("index exceeds the execution IR range"))?,
            });
            args.push(dst);
        }
        // A function value may escape its creator. Apply assertions here,
        // in the frame entered by the source call, before a forwarding
        // tail transfer would discard its origin. The wrapper is shared
        // across instantiations, so always pack equality at the captured T.
        if let Some(row) = super::assertion(frame.set, function) {
            let operands = if row == CompilerIntrinsic::AssertEqual {
                let [descriptor] = args.as_slice() else {
                    return Err(Malformed("missing assertion descriptor"));
                };
                let copy = frame.slot()?;
                frame.emit_at(
                    &callee.origin,
                    Inst::Copy {
                        dst: copy,
                        src: *descriptor,
                    },
                );
                let mut packed = Vec::new();
                for (held, ty) in [(Slot(0), *descriptor), (Slot(1), copy)] {
                    let dst = frame.slot()?;
                    frame.emit_at(
                        &callee.origin,
                        Inst::Build {
                            dst,
                            kind: ObjectKind::Interface,
                            variant: 0,
                            cells: vec![held, ty],
                        },
                    );
                    packed.push(dst);
                }
                packed
            } else {
                (0..params).map(Slot).collect()
            };
            let dst = frame.slot()?;
            frame.intrinsic(&callee.origin, dst, row, operands);
            frame.return_value(&callee.origin, dst)?;
            return frame.finish_body(origins, true);
        }
        args.extend((0..params).map(Slot));
        frame.end(
            &callee.origin,
            Terminator::TailCall {
                callee: Callee::Direct(target),
                args,
            },
        )?;
        frame.finish(origins)
    }

    /// The function a plan over a procedure value of `count` operands
    /// enters: the value in slot 0 is borrowed for the transfer, which
    /// replaces this frame.
    fn apply_body(
        shared: Shared<'a>,
        count: usize,
        origin: &SourceOrigin,
        origins: &mut Vec<SourceOrigin>,
    ) -> Result<Function> {
        let taken = index(count)?
            .checked_add(1)
            .ok_or(Malformed("execution frame too large"))?;
        let name = format!("apply a procedure value to {count}");
        let mut frame = Frame::new(shared, name, Scope::default(), None, taken, None)?;
        frame.end(
            origin,
            Terminator::TailCall {
                callee: Callee::Indirect(Slot(0), OriginId::NONE),
                args: (1..taken).map(Slot).collect(),
            },
        )?;
        frame.finish(origins)
    }

    /// The function a plan over a procedure member of an interface value
    /// enters when the result is reboxed: the function value of the member
    /// in slot 0 and the descriptor of the held type in slot 1 are borrowed,
    /// and the `count` operands after them are passed. Reboxing is work
    /// after the return, so the call is no tail call.
    fn reboxed_body(
        shared: Shared<'a>,
        count: usize,
        result: &Type,
        origin: &SourceOrigin,
        origins: &mut Vec<SourceOrigin>,
    ) -> Result<Function> {
        let taken = index(count)?
            .checked_add(2)
            .ok_or(Malformed("execution frame too large"))?;
        let name = format!("rebox the result of a procedure member of {count}");
        let mut frame = Frame::new(shared, name, Scope::default(), None, taken, None)?;
        let dst = frame.slot()?;
        let resume = frame.block()?;
        frame.end(
            origin,
            Terminator::Call {
                callee: Callee::Indirect(Slot(0), OriginId::NONE),
                args: (2..taken).map(Slot).collect(),
                dst,
                resume,
            },
        )?;
        frame.current = Some(resume);
        frame.rebox(origin, dst, result, Slot(1))?;
        frame.end(origin, Terminator::Return { value: dst })?;
        frame.finish(origins)
    }

    /// The body of the anonymous callable `closure`, created by a body of
    /// the scope `scope`: its operands, then its environment, which holds
    /// its value captures and then the descriptors of its creator.
    fn closure(
        shared: Shared<'a>,
        closure: &'a ClosureBody,
        scope: Scope,
        name: String,
        origins: &mut Vec<SourceOrigin>,
    ) -> Result<Function> {
        let set = shared.program.module_set();
        let params = index(
            layout::inputs(&closure.value_type)
                .ok_or(Malformed("expected a callable"))?
                .count(),
        )?;
        let env = Env {
            slot: Slot(params),
            labels: index(closure.defaults.len())?,
            captures: index(closure.captures.len())?,
        };
        let taken = params
            .checked_add(1)
            .ok_or(Malformed("execution frame too large"))?;
        let carrier = layout::carrier(set, &closure.value_type);
        let frame = Frame::new(shared, name, scope, Some(env), taken, carrier)?;
        frame.body(
            origins,
            Input::Source(&closure.body),
            closure.entry_guard.as_ref(),
            closure.exit_guard.as_ref(),
            0..params,
        )
    }

    /// The function or the initializer `body`.
    fn lower(
        shared: Shared<'a>,
        body: Body,
        origins: &mut Vec<SourceOrigin>,
        tests: bool,
    ) -> Result<Function> {
        let set = shared.program.module_set();
        let mut world = None;
        let mut carrier = None;
        let (name, body, params, entry, exit, scope) = match body {
            Body::Function(id) => {
                let function = set
                    .functions()
                    .get(id)
                    .ok_or(Malformed("unknown function"))?;
                carrier = layout::carrier(set, function.signature.type_info());
                let params = layout::inputs(function.signature.type_info())
                    .ok_or(Malformed("expected a callable"))?;
                if tests && shared.program.roots().contains(&id) && params.count() != 0
                {
                    if params.count() != 1 {
                        return Err(Malformed("invalid test parameters"));
                    }
                    world = Some(&function.origin);
                }
                let body = match &function.body {
                    FunctionBody::Host(vibra_ir::HostBinding::TestWorld(op)) => {
                        Input::World(*op, &function.origin)
                    }
                    FunctionBody::Expr(body) => Input::Source(body),
                    FunctionBody::Intrinsic {
                        intrinsic,
                        type_arguments,
                    } => Input::Registry(*intrinsic, type_arguments, &function.origin),
                    FunctionBody::Host(row) => {
                        let (op, shape) =
                            layout::host(set, *row, function.signature.type_info())
                                .ok_or(Malformed("unsupported host body"))?;
                        Input::Host(op, shape, &function.origin)
                    }
                };
                (
                    &function.name,
                    body,
                    index(params.count())?,
                    function.entry_guard.as_ref(),
                    function.exit_guard.as_ref(),
                    Scope::of(function),
                )
            }
            Body::Global(id) => {
                let global =
                    set.globals().get(id).ok_or(Malformed("unknown global"))?;
                (
                    &global.name,
                    Input::Source(&global.initializer),
                    0,
                    None,
                    None,
                    Scope::default(),
                )
            }
            Body::Closure(_) => return Err(Malformed("unexpected closure")),
        };
        // The descriptors come first, then the operands: the checked slot
        // `i` of a parameter is the frame's slot `descriptors + i`.
        let descriptors = index(scope.count())?;
        let taken = descriptors
            .checked_add(params)
            .filter(|taken| *taken <= vibra_exec::MAX_SLOTS)
            .ok_or(Malformed("execution frame too large"))?;
        let mut frame = Frame::new(shared, name.clone(), scope, None, taken, carrier)?;
        if let Some(origin) = world {
            frame.entry = 0;
            let resume = frame.block()?;
            frame.end(
                origin,
                Terminator::TestWorld {
                    op: None,
                    args: vec![],
                    dst: Slot(0),
                    resume,
                },
            )?;
            frame.current = Some(resume);
        }
        frame.body(origins, body, entry, exit, descriptors..taken)
    }

    /// Lowers the guards and the body of a callable whose operands are in
    /// the slots `operands`, the checked slot `i` in the `i`-th of them.
    fn body(
        mut self,
        origins: &mut Vec<SourceOrigin>,
        body: Input<'a>,
        entry: Option<&'a Guard>,
        exit: Option<&'a ExitGuard>,
        operands: Range<u32>,
    ) -> Result<Function> {
        let operands = || operands.clone().map(Slot);
        self.bindings = operands().enumerate().collect();
        let mut frame = self;
        if let Some(guard) = entry {
            frame.guard(guard)?;
        }
        let dst = frame.slot()?;
        if exit.is_some() {
            // A body that never returns has no candidate and no guard edge.
            frame.exit = Some((None, dst));
        }
        match body {
            Input::Default(node) if matches!(node.expr, Expr::Literal(_)) => {
                frame.run(vec![
                    Task::Return(node, dst),
                    Task::InstallLiteral(node, dst),
                ])?;
            }
            Input::Default(node) | Input::Source(node) => {
                frame.run(vec![Task::Return(node, dst), Task::Eval(node, dst)])?;
            }
            Input::Registry(row, types, origin) => {
                if super::expansion(row).is_some() {
                    // Keep parameter bindings available to the exit guard.
                    let mut args = Vec::new();
                    for src in operands() {
                        let copy = frame.slot()?;
                        frame.emit_at(origin, Inst::Copy { dst: copy, src });
                        args.push(copy);
                    }
                    let node = Node::new(
                        Expr::Intrinsic {
                            intrinsic: row,
                            type_arguments: types.to_vec(),
                            arguments: Vec::new(),
                        },
                        origin.clone(),
                    );
                    frame.apply_intrinsic(&node, dst, row, args)?;
                } else {
                    frame.intrinsic(origin, dst, row, operands().collect());
                }
                frame.return_value(origin, dst)?;
            }
            Input::World(op, origin) => {
                let resume = frame.block()?;
                frame.end(
                    origin,
                    Terminator::TestWorld {
                        op: Some(op),
                        args: operands().collect(),
                        dst,
                        resume,
                    },
                )?;
                frame.current = Some(resume);
                frame.return_value(origin, dst)?;
            }
            Input::Host(op, shape, origin) => {
                let mut operands = operands();
                let grant = operands.next().ok_or(Malformed("missing receiver"))?;
                let resume = frame.block()?;
                frame.end(
                    origin,
                    Terminator::Host {
                        op,
                        grant,
                        args: operands.collect(),
                        shape,
                        dst,
                        resume,
                    },
                )?;
                frame.current = Some(resume);
                frame.return_value(origin, dst)?;
            }
        }
        if let (Some(exit), Some((Some(block), candidate))) = (exit, frame.exit.take())
        {
            frame.current = Some(block);
            // A return can leave any subset of the body's temporaries live.
            // Only parameters and the candidate survive as guard bindings.
            frame.free.clear();
            frame.bindings.insert(exit.candidate, candidate);
            frame.guard(&exit.guard)?;
            frame.end(
                &exit.guard.predicate.origin,
                Terminator::Return { value: candidate },
            )?;
        }
        frame.finish(origins)
    }

    /// The function of the blocks emitted, whose origins follow `origins`.
    fn finish(self, origins: &mut Vec<SourceOrigin>) -> Result<Function> {
        self.finish_body(origins, false)
    }

    fn finish_body(
        self,
        origins: &mut Vec<SourceOrigin>,
        assertion_wrapper: bool,
    ) -> Result<Function> {
        let frame = self;
        let mut blocks = Vec::new();
        for pending in frame.blocks {
            let (mut block, spans) = pending.ok_or(Malformed("unterminated block"))?;
            for (offset, inst) in block.insts.iter_mut().enumerate() {
                if !assertion_wrapper && let Inst::Intrinsic { origin, .. } = inst {
                    *origin = OriginId(index(origins.len() + offset + 1)?);
                }
            }
            // The span of the terminator is the last of the block.
            let last = OriginId(index(origins.len() + spans.len())?);
            match &mut block.term {
                Terminator::Call {
                    callee: Callee::Plan { origin, .. } | Callee::Indirect(_, origin),
                    ..
                }
                | Terminator::TailCall {
                    callee: Callee::Plan { origin, .. } | Callee::Indirect(_, origin),
                    ..
                }
                | Terminator::Trap { origin, .. } => *origin = last,
                _ => {}
            }
            origins.extend(spans);
            blocks.push(block);
        }
        let env = frame.env.is_some();
        let params = frame.entry - u32::from(env);
        Ok(Function::new(frame.name, params, env, frame.slots, blocks))
    }

    fn return_value(&mut self, origin: &SourceOrigin, value: Slot) -> Result<()> {
        if let Some((pending, candidate)) = self.exit {
            let block = match pending {
                Some(block) => block,
                None => {
                    let block = self.block()?;
                    self.exit = Some((Some(block), candidate));
                    block
                }
            };
            if value != candidate {
                self.open.origins.push(origin.clone());
                self.open.insts.push(Inst::Move {
                    dst: candidate,
                    src: value,
                });
            }
            self.end(origin, Terminator::Jump(block))
        } else {
            self.end(origin, Terminator::Return { value })
        }
    }

    fn run<'n>(&mut self, mut work: Vec<Task<'n>>) -> Result<()>
    where
        'a: 'n,
    {
        while let Some(task) = work.pop() {
            self.step(task, &mut work)?;
        }
        Ok(())
    }

    /// Only the true edge continues. Finish the false edge before lowering
    /// any work that follows the guard.
    fn guard(&mut self, guard: &Guard) -> Result<()> {
        let Guard {
            predicate,
            consequence,
        } = guard;
        let cond = self.slot()?;
        self.run(vec![Task::Eval(predicate, cond)])?;
        let then_block = self.block()?;
        let else_block = self.block()?;
        self.end(
            &predicate.origin,
            Terminator::Branch {
                cond,
                then_block,
                else_block,
            },
        )?;
        self.current = Some(else_block);
        self.emit(predicate, Inst::Drop { slot: cond });
        self.run(vec![
            Task::Return(consequence, cond),
            Task::Eval(consequence, cond),
        ])?;
        self.current = Some(then_block);
        self.emit(predicate, Inst::Drop { slot: cond });
        self.free.push(cond);
        Ok(())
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
        self.emit_at(&node.origin, inst);
    }

    fn emit_at(&mut self, origin: &SourceOrigin, inst: Inst) {
        self.open.insts.push(inst);
        self.open.origins.push(origin.clone());
    }

    fn end(&mut self, origin: &SourceOrigin, term: Terminator) -> Result<()> {
        let id = self.current.take().ok_or(Malformed("no active block"))?;
        let Open { insts, mut origins } = std::mem::take(&mut self.open);
        origins.push(origin.clone());
        *self
            .blocks
            .get_mut(id.index())
            .ok_or(Malformed("unknown block"))? =
            Some((Block { insts, term }, origins));
        Ok(())
    }

    fn step<'n>(&mut self, task: Task<'n>, work: &mut Vec<Task<'n>>) -> Result<()>
    where
        'a: 'n,
    {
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
            // A terminating arm has no edge to the continuation. Allocate
            // the join only if the first arm actually falls through.
            Task::Else(node, dst, block, alternative) => {
                if self.current.is_some() {
                    let join = self.block()?;
                    self.end(&node.origin, Terminator::Jump(join))?;
                    work.push(Task::Join(node, join));
                }
                self.current = Some(block);
                self.emit(node, Inst::Drop { slot: dst });
                if let Some(other) = alternative {
                    work.push(Task::Eval(other, dst));
                } else {
                    self.scalar(node, dst, 0);
                }
            }
            Task::Join(node, join) => {
                if self.current.is_some() {
                    self.end(&node.origin, Terminator::Jump(join))?;
                }
                self.current = Some(join);
            }
            // A body that leaves the activation has no edge to the join.
            // Allocate the join when the first body falls through.
            Task::ArmEnd(node, join) => {
                if self.current.is_some() {
                    let target = match self.joins.get(join).copied().flatten() {
                        Some(target) => target,
                        None => {
                            let target = self.block()?;
                            *self
                                .joins
                                .get_mut(join)
                                .ok_or(Malformed("missing match join"))? = Some(target);
                            target
                        }
                    };
                    self.end(&node.origin, Terminator::Jump(target))?;
                }
            }
            Task::ArmFailed(state, arm, fail, cells) => {
                let node = state.node;
                self.current = Some(fail);
                // A test can fail before later cells are read. Drop
                // reconciles their full and empty states without a read.
                for slot in cells {
                    self.emit(node, Inst::Drop { slot });
                }
                if arm + 1 < state.arms.len() {
                    work.push(Task::Arm(state, arm + 1));
                } else {
                    // The checker proved the arms cover the subject: a
                    // subject no arm matches is a defect, never a value.
                    self.end(
                        &node.origin,
                        Terminator::Trap {
                            trap: vibra_ir::Trap::InvalidCheckedProgram,
                            origin: OriginId::NONE,
                        },
                    )?;
                }
            }
            Task::MatchEnd(join, subject) => {
                self.current = self.joins.get(join).copied().flatten();
                self.free.push(subject);
            }
            // The default is left on every path, a dead one too.
            Task::Leave => {
                self.contexts.pop();
            }
            _ if self.current.is_none() => {}
            Task::Vacant(node, args) => {
                self.end(
                    &node.origin,
                    Terminator::Trap {
                        trap: vibra_ir::Trap::InvalidCheckedProgram,
                        origin: OriginId::NONE,
                    },
                )?;
                self.free.extend(args);
            }
            Task::Fill(node, dst, held, index) => {
                let thunk = self.slot()?;
                self.emit(
                    node,
                    Inst::Cell {
                        dst: thunk,
                        object: held,
                        index,
                    },
                );
                self.transfer(
                    node,
                    dst,
                    Callee::Indirect(thunk, OriginId::NONE),
                    vec![],
                    Continuation::Resume,
                )?;
                self.emit(node, Inst::Drop { slot: thunk });
                self.free.push(thunk);
            }
            Task::Default(node, dst, scope, types) => {
                self.contexts.push((scope, types));
                work.push(Task::Leave);
                work.push(Task::Eval(node, dst));
            }
            Task::Apply(node, dst, held, args, next) => {
                let Some(next) = next else {
                    // The plan keeps the value: each `await` enters a
                    // function that calls it with the operands.
                    let function = self.extra.apply(args.len(), &node.origin)?;
                    let mut captures = vec![held];
                    captures.extend(args);
                    self.free.extend(&captures);
                    self.emit(
                        node,
                        Inst::Plan {
                            dst,
                            function,
                            captures,
                        },
                    );
                    return Ok(());
                };
                self.free.extend(&args);
                self.transfer(
                    node,
                    dst,
                    Callee::Indirect(held, OriginId::NONE),
                    args,
                    next,
                )?;
                // The transfer borrowed the value. A tail transfer released
                // it with the frame.
                if self.current.is_some() {
                    self.emit(node, Inst::Drop { slot: held });
                }
                self.free.push(held);
            }
            Task::Closure(node, dst, closure, mut captures) => {
                let scope = self
                    .contexts
                    .last()
                    .map_or(&self.scope, |(scope, _)| scope)
                    .clone();
                for position in 0..scope.count() {
                    let slot = self.slot()?;
                    self.descriptor(node, slot, &Type::Binder(position))?;
                    captures.push(slot);
                }
                let mut defaults = self.default_functions(
                    node,
                    None,
                    &closure.defaults,
                    &scope,
                    captures
                        .get(closure.captures.len()..)
                        .ok_or(Malformed("missing closure descriptors"))?,
                )?;
                defaults.append(&mut captures);
                let captures = defaults;
                let name = format!("{} closure", self.name);
                let function =
                    self.extra
                        .push(Unit::Closure(Arc::clone(closure), scope, name))?;
                self.free.extend(&captures);
                self.emit(
                    node,
                    Inst::Function {
                        dst,
                        function,
                        captures,
                    },
                );
            }
            Task::Arm(state, arm) => self.arm(state, arm, work)?,
            Task::Branch(node, dst, then_branch, alternative) => {
                let then_block = self.block()?;
                let else_block = self.block()?;
                self.end(
                    &node.origin,
                    Terminator::Branch {
                        cond: dst,
                        then_block,
                        else_block,
                    },
                )?;
                self.current = Some(then_block);
                self.emit(node, Inst::Drop { slot: dst });
                work.push(Task::Else(node, dst, else_block, alternative));
                work.push(Task::Eval(then_branch, dst));
            }
            Task::Matched(node, dst, kept, cells, bindings, body) => {
                for (index, src) in bindings {
                    let slot = self.slot()?;
                    self.emit(node, Inst::Move { dst: slot, src });
                    self.bind(node, index, slot, work);
                }
                // Drop accepts an empty slot too, including a moved binding.
                for cell in cells {
                    self.emit(node, Inst::Drop { slot: cell });
                    if cell != kept {
                        self.free.push(cell);
                    }
                }
                work.push(Task::Eval(body, dst));
            }
            // The interpreter installs literal defaults directly in the argument list.
            Task::InstallLiteral(node, dst) => self.eval(node, dst, work)?,
            Task::Eval(node, dst) => {
                self.emit(node, Inst::Reduce);
                self.eval(node, dst, work)?;
            }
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
            Task::Dict(node, dst, comparer, cells, ty) => {
                self.dict(node, dst, comparer, cells, ty)?
            }
            Task::Lookup(node, dst, ty, cells) => {
                self.lookup(node, dst, &ty, &cells)?;
            }
            Task::Intrinsic(node, dst, intrinsic, args) => {
                self.apply_intrinsic(node, dst, intrinsic, args)?;
            }
            Task::Validate(node, dst, cells, ty) => {
                self.validate(node, dst, cells, ty)?
            }
            Task::Call(node, dst, function, args, types, next) => {
                let args = self.with_descriptors(node, &types, args)?;
                self.free.extend(&args);
                self.transfer(node, dst, Callee::Direct(function), args, next)?;
            }
            Task::Selected(
                node,
                dst,
                call,
                (interface, member),
                args,
                next,
                object,
            ) => {
                let (held, args) =
                    self.selected(node, call, (interface, member), args, object)?;
                work.push(Task::Apply(node, dst, held, args, next));
            }
            Task::Held(node, dst, call, numbers, args, how) => {
                self.held(node, dst, call, numbers, args, how)?;
            }
            Task::Plan(node, dst, function, captures, types) => {
                let captures = self.with_descriptors(node, &types, captures)?;
                self.free.extend(&captures);
                self.emit(
                    node,
                    Inst::Plan {
                        dst,
                        function,
                        captures,
                    },
                );
            }
            Task::Await(node, dst, plan) => {
                self.await_plan(node, dst, plan, returned(work))?;
                if self.current.is_some() {
                    self.emit(node, Inst::Drop { slot: plan });
                }
                self.free.push(plan);
            }
            Task::Pattern(node, dst, subject, pattern, fallback, body) => {
                let parts = layout::pattern_parts(
                    self.program,
                    subject,
                    pattern,
                    fallback.is_some(),
                )
                .ok_or(Malformed("unsupported pattern"))?;
                self.pattern(node, dst, parts, fallback, body, work)?;
            }
            Task::Try(node, dst, operand) => self.propagate(node, dst, operand)?,
            Task::Project(node, dst, object, index) => {
                self.emit(node, Inst::Cell { dst, object, index });
                self.emit(node, Inst::Drop { slot: object });
                self.free.push(object);
            }
            Task::Widen(node, dst, held, ty) => {
                let descriptor = self.slot()?;
                self.descriptor(node, descriptor, &ty)?;
                self.emit(
                    node,
                    Inst::Build {
                        dst,
                        kind: ObjectKind::Interface,
                        variant: 0,
                        cells: vec![held, descriptor],
                    },
                );
                self.free.extend([held, descriptor]);
            }
            Task::Return(node, value) => self.return_value(&node.origin, value)?,
        }
        Ok(())
    }

    fn eval<'n>(
        &mut self,
        node: &'n Node,
        dst: Slot,
        work: &mut Vec<Task<'n>>,
    ) -> Result<()>
    where
        'a: 'n,
    {
        match &node.expr {
            Expr::Intrinsic {
                intrinsic,
                arguments,
                ..
            } => {
                self.operands(arguments.iter().enumerate().collect(), work, |args| {
                    Task::Intrinsic(node, dst, *intrinsic, args)
                })?;
            }
            // The held type survives the conversion: the value is packed with
            // the descriptor of its checked type once it exists, so a call
            // that gives it returns here first and is no tail call.
            Expr::WidenToInterface { value, .. } => {
                let held = layout::type_of(self.set, value)
                    .ok_or(Malformed("a widening of a value without a type"))?;
                let operand = self.slot()?;
                work.push(Task::Widen(node, dst, operand, held));
                work.push(Task::Eval(value, operand));
            }
            // The collection, then the index or the key, before any
            // comparison.
            Expr::Lookup { collection, key } => {
                let ty = layout::type_of(self.set, collection)
                    .ok_or(Malformed("a lookup in a value without a type"))?;
                let operands = [collection.as_ref(), key.as_ref()];
                self.operands(
                    operands.into_iter().enumerate().collect(),
                    work,
                    |cells| Task::Lookup(node, dst, ty, cells),
                )?;
            }
            // Widening changes only the checked view of the same atom.
            Expr::WidenAtom(value) => work.push(Task::Eval(value, dst)),
            Expr::Literal(constant) => self.constant(node, dst, constant)?,
            Expr::If {
                condition,
                then_branch,
                else_branch,
            } => {
                work.push(Task::Branch(node, dst, then_branch, else_branch.as_deref()));
                work.push(Task::Eval(condition, dst));
            }
            Expr::Global(id) => {
                let global = *self
                    .ids
                    .globals
                    .get(id)
                    .ok_or(Malformed("unreachable global"))?;
                let resume = self.block()?;
                self.end(
                    &node.origin,
                    Terminator::Global {
                        global,
                        dst,
                        resume,
                    },
                )?;
                self.current = Some(resume);
            }
            Expr::Variable { slot, .. } => {
                let src = self.binding(*slot)?;
                self.emit(node, Inst::Copy { dst, src });
            }
            Expr::Captured { slot, .. } => {
                let env = self.env.ok_or(Malformed("a capture outside a closure"))?;
                let position = index(*slot)?;
                if position >= env.captures {
                    return Err(Malformed("invalid capture slot"));
                }
                let index = FUNCTION_HEADER
                    .checked_add(env.labels)
                    .and_then(|first| first.checked_add(position))
                    .ok_or(Malformed("invalid capture slot"))?;
                self.emit(
                    node,
                    Inst::Cell {
                        dst,
                        object: env.slot,
                        index,
                    },
                );
            }
            // The value of a module function holds the descriptor of each of
            // its type arguments, which its wrapper passes at every call.
            Expr::Function {
                function,
                type_arguments,
            } => {
                let taken = self
                    .set
                    .functions()
                    .get(*function)
                    .map(|function| Scope::of(function).count());
                if taken != Some(type_arguments.len()) {
                    return Err(Malformed(
                        "the type arguments of a function value are not its function's",
                    ));
                }
                let owner = *function;
                let function = self.extra.wrapper(owner)?;
                let callee = self
                    .set
                    .functions()
                    .get(owner)
                    .ok_or(Malformed("unknown function value"))?;
                let descriptors =
                    self.with_descriptors(node, type_arguments, Vec::new())?;
                let mut captures = self.default_functions(
                    node,
                    Some(owner),
                    &callee.defaults,
                    &Scope::of(callee),
                    &descriptors,
                )?;
                captures.extend(descriptors);
                self.free.extend(&captures);
                self.emit(
                    node,
                    Inst::Function {
                        dst,
                        function,
                        captures,
                    },
                );
            }
            Expr::Closure { closure, captures } => {
                if captures.len() != closure.captures.len() {
                    return Err(Malformed(
                        "the captures of a closure are not its environment",
                    ));
                }
                self.operands(captures.iter().enumerate().collect(), work, |cells| {
                    Task::Closure(node, dst, closure, cells)
                })?;
            }
            Expr::Try(value) => {
                let operand = self.slot()?;
                work.push(Task::Try(node, dst, operand));
                work.push(Task::Eval(value, operand));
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
                    Construction::Wrapper(inner)
                        if let Some(row) = packing(self.set, value_type) =>
                    {
                        self.operands(vec![(0, inner.as_ref())], work, |args| {
                            Task::Intrinsic(node, dst, row, args)
                        })?;
                        return Ok(());
                    }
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
                    Construction::Tuple(_) | Construction::Record(_) => {
                        let product = layout::product(self.set, value_type)
                            .ok_or(Malformed("expected a product type"))?;
                        let operands = product.operands(construction).ok_or(
                            Malformed("the operands are not the cells of the product"),
                        )?;
                        (product.kind, 0, operands)
                    }
                    // Every key and value, in written order, before any
                    // comparison.
                    Construction::Dict(entries) => {
                        let comparer = layout::key_comparer(self.program, value_type);
                        let operands = entries
                            .iter()
                            .flat_map(|(key, value)| [key, value])
                            .enumerate()
                            .collect();
                        self.operands(operands, work, |cells| {
                            Task::Dict(node, dst, comparer, cells, value_type)
                        })?;
                        return Ok(());
                    }
                };
                let fallible = layout::fallible(self.set, value_type).is_some();
                self.operands(operands, work, |cells| {
                    if fallible {
                        Task::Validate(node, dst, cells, value_type)
                    } else {
                        Task::Build(node, dst, kind, variant, cells)
                    }
                })?;
            }
            Expr::Call { target, arguments } | Expr::TailCall { target, arguments } => {
                // An assertion is applied at its call, as the interpreter
                // applies it, so that its failure has the origin of the call.
                if let CallTarget::Direct {
                    function,
                    type_arguments,
                } = target
                    && let Some(row) = super::assertion(self.set, *function)
                {
                    // At a type open in this body each operand is packed with
                    // the descriptor of the type it has at run time, so that
                    // the reader of a failure renders it at that type; the
                    // two operands share one descriptor, so the packed values
                    // are equal exactly when the operands are.
                    if row == CompilerIntrinsic::AssertEqual
                        && let Some(ty) = type_arguments.first()
                        && !ty.is_closed()
                    {
                        return self.open_equality(node, dst, ty, arguments, work);
                    }
                    let operands = arguments.positional.iter().enumerate().collect();
                    self.operands(operands, work, |args| {
                        Task::Intrinsic(node, dst, row, args)
                    })?;
                    return Ok(());
                }
                if let CallTarget::Contract(call) = target
                    && layout::callee(self.program, target).is_none()
                {
                    if select::vacant(self.set, call) {
                        return self.vacant_call(node, arguments, work);
                    }
                    if call.receiver.is_interface_value() {
                        return self.held_call(node, dst, call, arguments, work);
                    }
                    return self.select_call(node, dst, call, arguments, work);
                }
                if let CallTarget::Value(callee) = target {
                    return self.apply(node, dst, callee, arguments, work);
                }
                let (id, ty) = layout::callee(self.program, target)
                    .ok_or(Malformed("unknown callee"))?;
                let types = layout::type_arguments(self.program, target).ok_or(
                    Malformed("the type arguments of a call are not its callee's"),
                )?;
                let inputs =
                    layout::inputs(&ty).ok_or(Malformed("expected a callable"))?;
                let function = *self
                    .ids
                    .functions
                    .get(&id)
                    .ok_or(Malformed("unreachable callee"))?;
                let mut operands =
                    arguments.positional.iter().enumerate().collect::<Vec<_>>();
                let mut omitted = Vec::new();
                for (name, arg) in &arguments.labelled {
                    let position =
                        inputs.position(name).ok_or(Malformed("unknown label"))?;
                    if matches!(arg.expr, Expr::Default(_)) {
                        let default = layout::default_of(self.program, target, name)
                            .ok_or(Malformed("missing default"))?;
                        omitted.push((position, default));
                    } else {
                        operands.push((position, arg));
                    }
                }
                omitted.sort_by_key(|(position, _)| *position);
                // A default that is no literal is written in the terms of the
                // callee: the types it names are those of this call.
                let context = omitted
                    .iter()
                    .any(|(_, default)| !matches!(default.expr, Expr::Literal(_)))
                    .then(|| {
                        let scope = self.set.functions().get(id).map(Scope::of);
                        scope.ok_or(Malformed("unknown callee"))
                    })
                    .transpose()?
                    .map(|scope| (scope, types.clone()));
                // Applying a procedure enters nothing, in any position.
                let next = match &ty {
                    Type::Proc(_) => None,
                    Type::Fn(sig) => Some(self.continuation(
                        matches!(node.expr, Expr::TailCall { .. }),
                        sig.result == Type::Never,
                    )),
                    _ => return Err(Malformed("expected a callable")),
                };
                self.staged(operands, omitted, context, work, |args| match next {
                    None => Task::Plan(node, dst, function, args, types),
                    Some(next) => Task::Call(node, dst, function, args, types, next),
                })?;
            }
            Expr::Await { plan } => {
                if let Expr::Variable { slot, .. } = &plan.expr {
                    // The binding keeps its plan, whatever awaits it again.
                    self.emit(plan, Inst::Reduce);
                    let bound = self.binding(*slot)?;
                    self.await_plan(node, dst, bound, returned(work))?;
                } else {
                    let temporary = self.slot()?;
                    work.push(Task::Await(node, dst, temporary));
                    work.push(Task::Eval(plan, temporary));
                }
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
            Expr::Match { subject, arms, .. }
                if !super::is_one_arm_irrefutable(arms) =>
            {
                // The subject is evaluated once into a slot of its own, which
                // every arm tests in turn and the matched one consumes.
                let slot = self.slot()?;
                let join = self.joins.len();
                self.joins.push(None);
                work.push(Task::MatchEnd(join, slot));
                let state = MatchState {
                    node,
                    dst,
                    subject: slot,
                    subject_node: subject,
                    arms,
                    join,
                };
                work.push(Task::Arm(state, 0));
                work.push(Task::Eval(subject, slot));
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
            Expr::Field { record, field } => {
                // The receiver is evaluated once into a temporary. The field
                // is resolved on the checked type of that receiver, including
                // a call and a chained read, and a missing name is refused
                // before the index is used.
                let ty = layout::subject_type(self.program, record)
                    .ok_or(Malformed("untyped field receiver"))?;
                let (index, _) = layout::field(self.set, &ty, field)
                    .ok_or(Malformed("unknown field"))?;
                let object = self.slot()?;
                work.push(Task::Project(node, dst, object, index));
                work.push(Task::Eval(record, object));
            }
            Expr::Default(_) => {
                return Err(Malformed("a default outside a labelled argument"));
            }
        }
        Ok(())
    }

    /// A call through the value `callee` gives: the value is evaluated once,
    /// before the operands, into a slot the transfer borrows.
    fn apply<'n>(
        &mut self,
        node: &'n Node,
        dst: Slot,
        callee: &'n Node,
        arguments: &'n Arguments,
        work: &mut Vec<Task<'n>>,
    ) -> Result<()>
    where
        'a: 'n,
    {
        let ty = layout::type_of(self.set, callee)
            .ok_or(Malformed("a callee without a type"))?;
        let inputs = layout::inputs(&ty).ok_or(Malformed("expected a callable"))?;
        let mut operands = arguments.positional.iter().enumerate().collect::<Vec<_>>();
        let mut omitted = Vec::new();
        for (name, arg) in &arguments.labelled {
            let position = inputs.position(name).ok_or(Malformed("unknown label"))?;
            if matches!(arg.expr, Expr::Default(_)) {
                omitted.push((position, arg));
            } else {
                operands.push((position, arg));
            }
        }
        omitted.sort_by_key(|(position, _)| *position);
        if arguments.positional.len() != inputs.parameters
            || operands.len() + omitted.len() != inputs.count()
        {
            return Err(Malformed("the operands of a call are not its callee's"));
        }
        // Applying a procedure enters nothing, in any position.
        let next = match &ty {
            Type::Proc(_) => None,
            Type::Fn(sig) => Some(self.continuation(
                matches!(node.expr, Expr::TailCall { .. }),
                sig.result == Type::Never,
            )),
            _ => return Err(Malformed("expected a callable")),
        };
        let held = self.slot()?;
        let slots = (0..inputs.count())
            .map(|_| self.slot())
            .collect::<Result<Vec<_>>>()?;
        let mut destinations = slots.iter().copied().map(Some).collect::<Vec<_>>();
        let mut take = |position: usize| {
            destinations
                .get_mut(position)
                .and_then(Option::take)
                .ok_or(Malformed("invalid or repeated operand position"))
        };
        work.push(Task::Apply(node, dst, held, slots, next));
        for (position, arg) in omitted.into_iter().rev() {
            let cell = FUNCTION_HEADER
                .checked_add(index(position - inputs.parameters)?)
                .ok_or(Malformed("invalid default position"))?;
            work.push(Task::Fill(arg, take(position)?, held, cell));
        }
        for (position, arg) in operands.into_iter().rev() {
            work.push(Task::Eval(arg, take(position)?));
        }
        work.push(Task::Eval(callee, held));
        Ok(())
    }

    /// Prefix the environment with a function for each label in canonical
    /// order. Defaults see no locals, only the creator's type descriptors.
    fn default_functions(
        &mut self,
        node: &Node,
        owner: Option<usize>,
        defaults: &[(String, Node)],
        scope: &Scope,
        descriptors: &[Slot],
    ) -> Result<Vec<Slot>> {
        let mut ordered = defaults.iter().collect::<Vec<_>>();
        ordered.sort_by_key(|(label, _)| label);
        let mut functions = Vec::new();
        for (position, (label, value)) in ordered.into_iter().enumerate() {
            let key = owner.map(|id| (id, position));
            let function = match key.and_then(|k| self.extra.defaults.get(&k)) {
                Some(id) => *id,
                None => {
                    let name = format!("{} default {label}", self.name);
                    let id = self.extra.push(Unit::Default(
                        Box::new(value.clone()),
                        scope.clone(),
                        name,
                    ))?;
                    if let Some(k) = key {
                        self.extra.defaults.insert(k, id);
                    }
                    id
                }
            };
            let mut captures = Vec::new();
            for &src in descriptors {
                let dst = self.slot()?;
                self.emit(node, Inst::Copy { dst, src });
                captures.push(dst);
            }
            let dst = self.slot()?;
            self.free.extend(&captures);
            self.emit(
                node,
                Inst::Function {
                    dst,
                    function,
                    captures,
                },
            );
            functions.push(dst);
        }
        Ok(functions)
    }

    fn propagate(&mut self, node: &Node, dst: Slot, operand: Slot) -> Result<()> {
        let (success, failure, has_error) =
            self.carrier.ok_or(Malformed("try outside carrier"))?;
        let tag = self.slot()?;
        self.emit(
            node,
            Inst::Variant {
                dst: tag,
                object: operand,
            },
        );
        let resume = self.block()?;
        let propagate = self.block()?;
        let invalid = self.block()?;
        let targets = match (success, failure) {
            (0, 1) => vec![resume, propagate],
            (1, 0) => vec![propagate, resume],
            _ => return Err(Malformed("invalid carrier layout")),
        };
        self.end(
            &node.origin,
            Terminator::Switch {
                value: tag,
                targets,
                default: invalid,
            },
        )?;
        self.current = Some(invalid);
        self.end(
            &node.origin,
            Terminator::Trap {
                trap: vibra_ir::Trap::InvalidCheckedProgram,
                origin: OriginId::NONE,
            },
        )?;

        self.current = Some(propagate);
        // A Result must actually contain its error. Keep the original
        // carrier as the candidate, including the error's identity.
        if has_error {
            self.emit(
                node,
                Inst::Cell {
                    dst,
                    object: operand,
                    index: 0,
                },
            );
            self.emit(node, Inst::Drop { slot: dst });
        }
        self.return_value(&node.origin, operand)?;

        self.current = Some(resume);
        self.emit(
            node,
            Inst::Cell {
                dst,
                object: operand,
                index: 0,
            },
        );
        for slot in [operand, tag] {
            self.emit(node, Inst::Drop { slot });
        }
        self.free.extend([operand, tag]);
        Ok(())
    }

    fn literal(&mut self, node: &Node, dst: Slot, literal: Literal<'_>) -> Result<()> {
        let value = match literal {
            Literal::Scalar(class, bits) => {
                self.emit(node, Inst::Scalar { dst, class, bits });
                return Ok(());
            }
            Literal::Text(text) => Constant::Str(text.to_owned()),
            Literal::Bytes(bytes) => Constant::Bytes(bytes.to_vec()),
            Literal::Atom(name) => Constant::Atom(name.to_owned()),
        };
        let constant = ConstId(index(self.constants.len())?);
        self.constants.push(value);
        self.emit(node, Inst::Constant { dst, constant });
        Ok(())
    }

    /// Keep the original cells while the predicate consumes a structural copy. Both paths
    /// leave only the Result in dst, so any enclosing expression can resume.
    fn validate(
        &mut self,
        node: &Node,
        dst: Slot,
        cells: Vec<Slot>,
        ty: &Type,
    ) -> Result<()> {
        let (predicate, error) =
            layout::fallible(self.set, ty).ok_or(Malformed("missing invariant"))?;
        let function = *self
            .ids
            .functions
            .get(&predicate)
            .ok_or(Malformed("unreachable invariant"))?;
        let result = layout::result_type(self.set, ty, error)
            .ok_or(Malformed("missing Result"))?;
        let variant = |name| {
            layout::case(self.set, &result, name)
                .map(|(id, _)| id)
                .ok_or(Malformed("missing Result case"))
        };
        let (ok, err) = (variant("ok")?, variant("err")?);
        let arg = self.slot()?;
        let cond = self.slot()?;
        let kind = if let Some(product) = layout::product(self.set, ty) {
            // The predicate sees canonical record order. Keep declaration
            // order for the nominal value, built only on the true edge.
            let mut copies = Vec::with_capacity(cells.len());
            for index in product.structural_order() {
                let dst = self.slot()?;
                self.emit(
                    node,
                    Inst::Copy {
                        dst,
                        src: *cells
                            .get(index)
                            .ok_or(Malformed("missing invariant field"))?,
                    },
                );
                copies.push(dst);
            }
            self.free.extend(&copies);
            self.emit(
                node,
                Inst::Build {
                    dst: arg,
                    kind: product.kind,
                    variant: 0,
                    cells: copies,
                },
            );
            product.kind
        } else {
            let [src] = cells.as_slice() else {
                return Err(Malformed("expected a wrapper cell"));
            };
            self.emit(
                node,
                Inst::Copy {
                    dst: arg,
                    src: *src,
                },
            );
            ObjectKind::Wrapper
        };
        // The predicate runs at the arguments of the type it guards.
        let arguments = match ty {
            Type::Declared(_, arguments) => arguments.as_slice(),
            _ => &[],
        };
        let taken = self
            .set
            .functions()
            .get(predicate)
            .map(|function| Scope::of(function).count());
        if taken != Some(arguments.len()) {
            return Err(Malformed(
                "the type arguments of an invariant are not its predicate's",
            ));
        }
        let args = self.with_descriptors(node, arguments, vec![arg])?;
        self.free
            .extend(args.iter().copied().filter(|slot| *slot != arg));
        let resume = self.block()?;
        self.end(
            &node.origin,
            Terminator::Call {
                callee: Callee::Direct(function),
                args,
                dst: cond,
                resume,
            },
        )?;
        self.current = Some(resume);
        let then_block = self.block()?;
        let else_block = self.block()?;
        let join = self.block()?;
        self.end(
            &node.origin,
            Terminator::Branch {
                cond,
                then_block,
                else_block,
            },
        )?;

        // The call emptied arg. Reuse it for the payload on either edge.
        self.current = Some(then_block);
        self.emit(
            node,
            Inst::Build {
                dst: arg,
                kind,
                variant: 0,
                cells: cells.clone(),
            },
        );
        self.emit(
            node,
            Inst::Build {
                dst,
                kind: ObjectKind::Enum,
                variant: ok,
                cells: vec![arg],
            },
        );
        self.end(&node.origin, Terminator::Jump(join))?;

        self.current = Some(else_block);
        for &slot in &cells {
            self.emit(node, Inst::Drop { slot });
        }
        self.constant(node, arg, error)?;
        self.emit(
            node,
            Inst::Build {
                dst,
                kind: ObjectKind::Enum,
                variant: err,
                cells: vec![arg],
            },
        );
        self.end(&node.origin, Terminator::Jump(join))?;

        self.current = Some(join);
        self.emit(node, Inst::Drop { slot: cond });
        self.free.extend(cells);
        self.free.extend([arg, cond]);
        Ok(())
    }

    /// Reverse layout order puts operands before their parent. Pop them in
    /// storage order when building the object.
    fn constant(
        &mut self,
        node: &Node,
        dst: Slot,
        error: &vibra_ir::Constant,
    ) -> Result<()> {
        let pieces = layout::constant_pieces(self.set, error)
            .ok_or(Malformed("unsupported constant"))?;
        let mut values = Vec::new();
        for (i, piece) in pieces.into_iter().enumerate().rev() {
            let slot = if i == 0 { dst } else { self.slot()? };
            match piece {
                Piece::Leaf(literal) => self.literal(node, slot, literal)?,
                Piece::Object(kind, variant, count) => {
                    let cells = (0..count)
                        .map(|_| {
                            values.pop().ok_or(Malformed("missing constant field"))
                        })
                        .collect::<Result<Vec<_>>>()?;
                    self.free.extend(&cells);
                    self.emit(
                        node,
                        Inst::Build {
                            dst: slot,
                            kind,
                            variant,
                            cells,
                        },
                    );
                }
            }
            values.push(slot);
        }
        Ok(())
    }

    /// The dict of the keys and values in cells, alternately in written
    /// order, whose keys the module function comparer compares: the list of
    /// their pairs and a function value of comparer, which the insertion of
    /// the program takes.
    fn dict(
        &mut self,
        node: &Node,
        dst: Slot,
        comparer: Option<usize>,
        cells: Vec<Slot>,
        ty: &Type,
    ) -> Result<()> {
        let mut pairs = Vec::with_capacity(cells.len() / 2);
        for pair in cells.chunks(2) {
            let slot = self.slot()?;
            self.emit(
                node,
                Inst::Build {
                    dst: slot,
                    kind: ObjectKind::Tuple,
                    variant: 0,
                    cells: pair.to_vec(),
                },
            );
            self.free.extend(pair);
            pairs.push(slot);
        }
        // Zero or one pair is already normalized. The checked reachability
        // graph has no edge to a comparator for this construction.
        if pairs.len() < 2 {
            self.free.extend(&pairs);
            self.emit(
                node,
                Inst::Build {
                    dst,
                    kind: ObjectKind::List,
                    variant: 0,
                    cells: pairs,
                },
            );
            return Ok(());
        }
        let pending = self.slot()?;
        self.emit(
            node,
            Inst::Build {
                dst: pending,
                kind: ObjectKind::List,
                variant: 0,
                cells: pairs.clone(),
            },
        );
        self.free.extend(pairs);
        let compare = self.key_compare(node, comparer, ty)?;
        let insertion = self.extra.insertion(&node.origin)?;
        let args = vec![compare, pending];
        self.free.extend(&args);
        self.transfer(
            node,
            dst,
            Callee::Direct(insertion),
            args,
            Continuation::Resume,
        )
    }

    /// A new slot with the function value that compares two keys of the dict
    /// type `ty`: the module function `comparer`, or the key's
    /// `Ordered.compare` selected at its descriptor.
    fn key_compare(
        &mut self,
        node: &Node,
        comparer: Option<usize>,
        ty: &Type,
    ) -> Result<Slot> {
        if let Some(comparer) = comparer {
            let compare = self.slot()?;
            let function = self.extra.wrapper(comparer)?;
            self.emit(
                node,
                Inst::Function {
                    dst: compare,
                    function,
                    captures: Vec::new(),
                },
            );
            return Ok(compare);
        }
        let call = layout::key_compare(self.set, ty)
            .ok_or(Malformed("a dict key with no comparison"))?;
        let numbers =
            self.table
                .member(self.set, &self.ids.functions, &call, None, |_, _| {
                    Err(Malformed("a defaulted key comparison"))
                })?;
        Ok(self.selected(node, &call, numbers, Vec::new(), None)?.0)
    }

    /// The `Option` of a lookup in the collection of type `ty` in the first
    /// of `cells` by the index or the key in the second, both of which it
    /// releases.
    ///
    /// A dict is searched by the one function of the program for it. An index
    /// is compared with the length as a `U64` first, so nothing is added to an
    /// index outside the collection and nothing is read for it. The item is
    /// the one element of the slice at the index: a scalar of a text, a byte
    /// of a buffer. It holds its own reference before the collection is
    /// released.
    fn lookup(
        &mut self,
        node: &Node,
        dst: Slot,
        ty: &Type,
        cells: &[Slot],
    ) -> Result<()> {
        let &[collection, key] = cells else {
            return Err(Malformed("a lookup without its operands"));
        };
        let library = self.set.library();
        if library.arguments_of(Library::Dict, ty).is_some() {
            let comparer = layout::key_comparer(self.program, ty);
            let compare = self.key_compare(node, comparer, ty)?;
            let find = self.extra.find(&node.origin)?;
            let args = vec![compare, collection, key];
            self.free.extend(&args);
            return self.transfer(
                node,
                dst,
                Callee::Direct(find),
                args,
                Continuation::Resume,
            );
        }
        let (length, slice, unpack) = if matches!(ty, Type::List(_)) {
            (
                CompilerIntrinsic::ListLength,
                CompilerIntrinsic::ListSlice,
                None,
            )
        } else if library.arguments_of(Library::Str, ty).is_some() {
            (
                CompilerIntrinsic::StrLength,
                CompilerIntrinsic::StrSlice,
                Some(CompilerIntrinsic::StrToChars),
            )
        } else if library.arguments_of(Library::Bytes, ty).is_some() {
            (
                CompilerIntrinsic::BytesLength,
                CompilerIntrinsic::BytesSlice,
                Some(CompilerIntrinsic::BytesToList),
            )
        } else {
            return Err(Malformed("a lookup in a value that has none"));
        };
        let [some, none] =
            layout::option_cases(self.set).ok_or(Malformed("no Option"))?;
        let u64_op = |op| ScalarOp::Int(op, IntegerType::U64);
        let origin = &node.origin;

        let count = self.slot()?;
        let within = self.slot()?;
        self.intrinsic(origin, count, length, vec![collection]);
        self.emit(
            node,
            Inst::Op {
                dst: within,
                op: u64_op(IntOp::Less),
                args: vec![key, count],
            },
        );
        self.emit(node, Inst::Drop { slot: count });
        let present = self.block()?;
        let absent = self.block()?;
        let join = self.block()?;
        self.end(
            origin,
            Terminator::Branch {
                cond: within,
                then_block: present,
                else_block: absent,
            },
        )?;

        self.current = Some(absent);
        for slot in [within, key, collection] {
            self.emit(node, Inst::Drop { slot });
        }
        self.emit(
            node,
            Inst::Build {
                dst,
                kind: ObjectKind::Enum,
                variant: none,
                cells: Vec::new(),
            },
        );
        self.end(origin, Terminator::Jump(join))?;

        self.current = Some(present);
        self.emit(node, Inst::Drop { slot: within });
        // Below a length, so the successor of the index is no overflow.
        let (one, end) = (within, count);
        self.emit(
            node,
            Inst::Scalar {
                dst: one,
                class: ScalarClass::I64,
                bits: 1,
            },
        );
        self.emit(
            node,
            Inst::Op {
                dst: end,
                op: u64_op(IntOp::Add),
                args: vec![key, one],
            },
        );
        self.emit(node, Inst::Drop { slot: one });
        let option = self.slot()?;
        let single = self.slot()?;
        self.intrinsic(origin, option, slice, vec![collection, key, end]);
        for slot in [end, key, collection] {
            self.emit(node, Inst::Drop { slot });
        }
        let first = |dst, object| Inst::Cell {
            dst,
            object,
            index: 0,
        };
        self.emit(node, first(single, option));
        self.emit(node, Inst::Drop { slot: option });
        // `option` holds the list of the one item from here on.
        let (list, item) = match unpack {
            Some(row) => {
                self.intrinsic(origin, option, row, vec![single]);
                self.emit(node, Inst::Drop { slot: single });
                (option, single)
            }
            None => (single, option),
        };
        self.emit(node, first(item, list));
        self.emit(node, Inst::Drop { slot: list });
        self.emit(
            node,
            Inst::Build {
                dst,
                kind: ObjectKind::Enum,
                variant: some,
                cells: vec![item],
            },
        );
        self.end(origin, Terminator::Jump(join))?;

        self.current = Some(join);
        self.free
            .extend([collection, key, count, within, option, single]);
        Ok(())
    }

    /// Expanded calls consume their arguments. Instruction rows only borrow them.
    fn apply_intrinsic(
        &mut self,
        node: &Node,
        dst: Slot,
        row: CompilerIntrinsic,
        mut args: Vec<Slot>,
    ) -> Result<()> {
        let function = match super::expansion(row) {
            Some(super::Expansion::ListFold) => {
                self.extra.push(Unit::Fold(node.origin.clone()))?
            }
            Some(super::Expansion::DictFromList) => {
                let Expr::Intrinsic { type_arguments, .. } = &node.expr else {
                    return Err(Malformed("missing dictionary arguments"));
                };
                let ty = self
                    .set
                    .library()
                    .declared(Library::Dict, type_arguments.clone())
                    .map_err(|_| Malformed("missing Dict"))?;
                let compare = self.key_compare(
                    node,
                    layout::key_comparer(self.program, &ty),
                    &ty,
                )?;
                args.insert(0, compare);
                self.extra.insertion(&node.origin)?
            }
            None => {
                self.intrinsic(&node.origin, dst, row, args.clone());
                for slot in args {
                    self.emit(node, Inst::Drop { slot });
                    self.free.push(slot);
                }
                return Ok(());
            }
        };
        self.free.extend(&args);
        self.transfer(
            node,
            dst,
            Callee::Direct(function),
            args,
            Continuation::Resume,
        )
    }

    fn intrinsic(
        &mut self,
        origin: &SourceOrigin,
        dst: Slot,
        intrinsic: CompilerIntrinsic,
        args: Vec<Slot>,
    ) {
        // The ordinal is assigned when the blocks are flattened in layout order.
        self.open.origins.push(origin.clone());
        self.open.insts.push(Inst::Intrinsic {
            dst,
            intrinsic,
            args,
            origin: OriginId::NONE,
        });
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

    /// Writes the descriptor of `ty`, a type in the terms of this body, to
    /// the empty slot `dst`: the descriptor this activation was passed when
    /// `ty` is one of its own type arguments, the node of a closed type,
    /// and otherwise the node of the open type instantiated over the
    /// descriptors this activation was passed.
    fn descriptor(&mut self, node: &Node, dst: Slot, ty: &Type) -> Result<()> {
        let unnamed = Malformed("a type argument names no type of its body");
        // Inside a default the type is in the terms of the callee whose
        // default it is: first the types of that call stand for them.
        let mut ty = ty.clone();
        for (scope, types) in self.contexts.iter().rev() {
            let open = scope.positions(&ty).ok_or(unnamed.clone())?;
            if layout::arity(&open) > types.len() {
                return Err(unnamed);
            }
            ty = open.instantiate(types);
        }
        let ty = self.scope.positions(&ty).ok_or(unnamed.clone())?;
        let arity = layout::arity(&ty);
        if arity > self.scope.count() {
            return Err(unnamed);
        }
        if let Type::Binder(position) = ty {
            return self.passed(node, dst, index(position)?);
        }
        let ty = self
            .types
            .intern(&ty)
            .map_err(|_| Malformed("a type argument is not held by the type table"))?;
        if arity == 0 {
            self.emit(node, Inst::Type { dst, ty });
            return Ok(());
        }
        let arity = index(arity)?;
        if self.env.is_none() {
            let args = (0..arity).map(Slot).collect();
            self.emit(node, Inst::Instantiate { dst, ty, args });
            return Ok(());
        }
        // The descriptors of a closure's creator are in its environment:
        // each is read for this instantiation and released after it.
        let mut args = Vec::new();
        for position in 0..arity {
            let slot = self.slot()?;
            self.passed(node, slot, position)?;
            args.push(slot);
        }
        self.emit(
            node,
            Inst::Instantiate {
                dst,
                ty,
                args: args.clone(),
            },
        );
        for slot in args {
            self.emit(node, Inst::Drop { slot });
            self.free.push(slot);
        }
        Ok(())
    }

    /// Writes to the empty slot `dst` the descriptor at `position` of those
    /// this activation was passed: a copy of its slot, or for the body of a
    /// closure a read of its environment, after the value captures.
    fn passed(&mut self, node: &Node, dst: Slot, position: u32) -> Result<()> {
        let inst = match self.env {
            None => Inst::Copy {
                dst,
                src: Slot(position),
            },
            Some(env) => Inst::Cell {
                dst,
                object: env.slot,
                index: FUNCTION_HEADER
                    .checked_add(env.labels)
                    .and_then(|first| first.checked_add(env.captures))
                    .and_then(|first| first.checked_add(position))
                    .ok_or(Malformed("index exceeds the execution IR range"))?,
            },
        };
        self.emit(node, inst);
        Ok(())
    }

    /// `args` after one new slot for the descriptor of each of `types`.
    fn with_descriptors(
        &mut self,
        node: &Node,
        types: &[Type],
        args: Vec<Slot>,
    ) -> Result<Vec<Slot>> {
        let mut all = Vec::with_capacity(types.len() + args.len());
        for ty in types {
            let dst = self.slot()?;
            self.descriptor(node, dst, ty)?;
            all.push(dst);
        }
        all.extend(args);
        Ok(all)
    }

    /// A contract call whose member a selection gives: the operands, then
    /// [`Task::Selected`].
    fn select_call<'n>(
        &mut self,
        node: &'n Node,
        dst: Slot,
        call: &'n ContractCall,
        arguments: &'n vibra_ir::Arguments,
        work: &mut Vec<Task<'n>>,
    ) -> Result<()>
    where
        'a: 'n,
    {
        let target = CallTarget::Contract(Box::new(call.clone()));
        let ty = layout::callee_type(self.set, &target)
            .ok_or(Malformed("unknown callee"))?;
        let inputs = layout::inputs(&ty).ok_or(Malformed("expected a callable"))?;
        let next = match &ty {
            Type::Proc(_) => None,
            Type::Fn(signature) => Some(self.continuation(
                matches!(node.expr, Expr::TailCall { .. }),
                signature.result == Type::Never,
            )),
            _ => return Err(Malformed("expected a callable")),
        };
        let slots = (0..inputs.count())
            .map(|_| self.slot())
            .collect::<Result<Vec<_>>>()?;
        let mut destinations = slots.iter().copied().map(Some).collect::<Vec<_>>();
        let mut take = |position: usize| {
            destinations
                .get_mut(position)
                .and_then(Option::take)
                .ok_or(Malformed("invalid or repeated operand position"))
        };
        let mut member = |label| {
            self.table.member(
                self.set,
                &self.ids.functions,
                call,
                label,
                |function, label| {
                    let value = function
                        .defaults
                        .iter()
                        .find(|(name, _)| name == label)
                        .ok_or(Malformed("missing selected default"))?;
                    self.extra.push(Unit::SelectedDefault(
                        Box::new(value.1.clone()),
                        Scope::of(function),
                        format!("{} default {label}", function.name),
                    ))
                },
            )
        };
        let numbers = member(None)?;
        let mut written = Vec::new();
        let mut omitted = Vec::new();
        for (position, arg) in arguments.positional.iter().enumerate() {
            written.push(Task::Eval(arg, take(position)?));
        }
        for (name, arg) in &arguments.labelled {
            let position = inputs.position(name).ok_or(Malformed("unknown label"))?;
            let slot = take(position)?;
            if matches!(arg.expr, Expr::Default(_)) {
                omitted.push((position, name, arg, slot));
            } else {
                written.push(Task::Eval(arg, slot));
            }
        }
        if destinations.iter().any(Option::is_some) {
            return Err(Malformed("missing selected operand"));
        }
        work.push(Task::Selected(node, dst, call, numbers, slots, next, None));
        omitted.sort_by_key(|(position, ..)| *position);
        for (_, name, arg, slot) in omitted.into_iter().rev() {
            work.push(Task::Selected(
                arg,
                slot,
                call,
                member(Some(name))?,
                Vec::new(),
                Some(Continuation::Resume),
                None,
            ));
        }
        work.extend(written.into_iter().rev());
        Ok(())
    }

    /// Selects the member of `call` from the descriptors of its receiver and
    /// its interface's arguments, then calls the function value with the
    /// descriptors of the member's own type arguments and the operands. The
    /// value is borrowed by the call and dropped after it. With `object`, the
    /// receiver is the value an interface value in that slot holds, and the
    /// descriptor it holds is the receiver's.
    fn selected(
        &mut self,
        node: &Node,
        call: &ContractCall,
        (interface, member): (u32, u32),
        args: Vec<Slot>,
        object: Option<Slot>,
    ) -> Result<(Slot, Vec<Slot>)> {
        let receiver = self.slot()?;
        match object {
            None => self.descriptor(node, receiver, &call.receiver)?,
            Some(object) => self.emit(
                node,
                Inst::Cell {
                    dst: receiver,
                    object,
                    index: 1,
                },
            ),
        }
        let mut keys = Vec::with_capacity(call.arguments.len());
        for ty in &call.arguments {
            let slot = self.slot()?;
            self.descriptor(node, slot, ty)?;
            keys.push(slot);
        }
        let callee = self.slot()?;
        self.emit(
            node,
            Inst::Select {
                dst: callee,
                interface,
                part: vibra_exec::Part::Member(member),
                receiver,
                arguments: keys.clone(),
            },
        );
        for slot in std::iter::once(receiver).chain(keys) {
            self.emit(node, Inst::Drop { slot });
            self.free.push(slot);
        }
        let args = self.with_descriptors(node, &call.member_arguments, args)?;
        Ok((callee, args))
    }

    /// A contract call of an interface nothing implements, which no value can
    /// reach ([`select::vacant`]): the written operands, then [`Task::Vacant`].
    /// No row says which default an omitted label takes, so none is evaluated.
    fn vacant_call<'n>(
        &mut self,
        node: &'n Node,
        arguments: &'n vibra_ir::Arguments,
        work: &mut Vec<Task<'n>>,
    ) -> Result<()>
    where
        'a: 'n,
    {
        let labelled = arguments.labelled.iter().map(|(_, arg)| arg);
        let written = arguments
            .positional
            .iter()
            .chain(labelled.filter(|arg| !matches!(arg.expr, Expr::Default(_))))
            .enumerate()
            .collect();
        self.operands(written, work, |args| Task::Vacant(node, args))
    }

    /// A contract call through an interface value: the operands, then
    /// [`Task::Held`].
    fn held_call<'n>(
        &mut self,
        node: &'n Node,
        dst: Slot,
        call: &'n ContractCall,
        arguments: &'n vibra_ir::Arguments,
        work: &mut Vec<Task<'n>>,
    ) -> Result<()>
    where
        'a: 'n,
    {
        let target = CallTarget::Contract(Box::new(call.clone()));
        let ty = layout::callee_type(self.set, &target)
            .ok_or(Malformed("unknown callee"))?;
        let inputs = layout::inputs(&ty).ok_or(Malformed("expected a callable"))?;
        let declared = self
            .set
            .interfaces()
            .get(&call.interface)
            .and_then(|interface| interface.member(&call.member))
            .ok_or(Malformed("unknown member"))?;
        let receiver = declared
            .signature
            .receiver()
            .and_then(|slot| usize::try_from(slot).ok())
            .ok_or(Malformed("a member without a receiver slot"))?;
        // The written result, where `Self` is still the held type: the view
        // the call is checked against has the interface value type there.
        let mut binders = call.arguments.clone();
        binders.extend_from_slice(&call.member_arguments);
        let written = declared.signature.type_info().substitute(&Substitution {
            binders: &binders,
            self_type: None,
            associated: Some(&call.choices),
        });
        let (result, next) = match (&written, &ty) {
            (Type::Fn(written), Type::Fn(signature)) => {
                let result =
                    mentions_self(&written.result).then(|| written.result.clone());
                // Reboxing is work after the return: such a call is no tail
                // call.
                let next = if result.is_some() {
                    Continuation::Resume
                } else {
                    self.continuation(
                        matches!(node.expr, Expr::TailCall { .. }),
                        signature.result == Type::Never,
                    )
                };
                (result, Some(next))
            }
            // The plan's result is reboxed when the plan is awaited.
            (Type::Proc(written), Type::Proc(_)) => (
                mentions_self(&written.result).then(|| written.result.clone()),
                None,
            ),
            _ => return Err(Malformed("a member that is no callable")),
        };
        let mut operands = arguments.positional.iter().enumerate().collect::<Vec<_>>();
        let mut omitted = Vec::new();
        for (name, arg) in &arguments.labelled {
            let position = inputs.position(name).ok_or(Malformed("unknown label"))?;
            if matches!(arg.expr, Expr::Default(_)) {
                omitted.push((position, name, arg));
            } else {
                operands.push((position, arg));
            }
        }
        let grant = match self.set.grant_contract_target(call) {
            None => None,
            Some(id) => {
                let function = *self
                    .ids
                    .functions
                    .get(&id)
                    .ok_or(Malformed("unreachable callee"))?;
                let types = self
                    .set
                    .functions()
                    .get(id)
                    .and_then(|bound| {
                        Scope::of(bound).arguments(
                            binders.clone(),
                            &call.receiver,
                            &call.choices,
                        )
                    })
                    .ok_or(Malformed(
                        "the type arguments of a call are not its callee's",
                    ))?;
                Some((id, function, types))
            }
        };
        // The members of an interface with sealed grants state each default
        // once: an implementation repeats the default of the member it
        // implements, so an omitted label has the default of the bound member
        // whichever of the two the receiver is.
        if let Some((id, function, types)) = &grant
            && !omitted.is_empty()
        {
            let bound = self
                .set
                .functions()
                .get(*id)
                .ok_or(Malformed("unknown callee"))?;
            let mut defaults = omitted
                .iter()
                .map(|(position, label, _)| {
                    let (_, value) = bound
                        .defaults
                        .iter()
                        .find(|(name, _)| name == *label)
                        .ok_or(Malformed("missing default"))?;
                    Ok((*position, value))
                })
                .collect::<Result<Vec<_>>>()?;
            defaults.sort_by_key(|(position, _)| *position);
            let context = Some((Scope::of(bound), types.clone()));
            let numbers = self.table.member(
                self.set,
                &self.ids.functions,
                call,
                None,
                |_, _| Err(Malformed("a member with a label")),
            )?;
            let how = Held {
                receiver,
                result,
                next,
                grant: Some((*function, types.clone())),
            };
            return self.staged(operands, defaults, context, work, |args| {
                Task::Held(node, dst, call, numbers, args, how)
            });
        }
        let grant = grant.map(|(_, function, types)| (function, types));
        let mut member = |label| {
            self.table.member(
                self.set,
                &self.ids.functions,
                call,
                label,
                |function, label| {
                    let value = function
                        .defaults
                        .iter()
                        .find(|(name, _)| name == label)
                        .ok_or(Malformed("missing selected default"))?;
                    self.extra.push(Unit::SelectedDefault(
                        Box::new(value.1.clone()),
                        Scope::of(function),
                        format!("{} default {label}", function.name),
                    ))
                },
            )
        };
        let numbers = member(None)?;
        let mut defaults = Vec::with_capacity(omitted.len());
        for (position, name, arg) in omitted {
            defaults.push((position, arg, member(Some(name))?));
        }
        let how = Held {
            receiver,
            result,
            next,
            grant,
        };
        if defaults.is_empty() {
            return self.operands(operands, work, |args| {
                Task::Held(node, dst, call, numbers, args, how)
            });
        }
        // The written operands in written order, then each omitted label in
        // parameter order, by the default the held value's row gives it.
        let slots = (0..inputs.count())
            .map(|_| self.slot())
            .collect::<Result<Vec<_>>>()?;
        let slot = |position: usize| {
            slots
                .get(position)
                .copied()
                .ok_or(Malformed("invalid operand position"))
        };
        let object = slot(receiver)?;
        let mut pending = Vec::new();
        for (position, arg) in operands {
            pending.push(Task::Eval(arg, slot(position)?));
        }
        defaults.sort_by_key(|(position, ..)| *position);
        for (position, arg, numbers) in defaults {
            pending.push(Task::Selected(
                arg,
                slot(position)?,
                call,
                numbers,
                Vec::new(),
                Some(Continuation::Resume),
                Some(object),
            ));
        }
        work.push(Task::Held(node, dst, call, numbers, slots.clone(), how));
        work.extend(pending.into_iter().rev());
        Ok(())
    }

    /// Calls the member of `call` through the interface value among `args`.
    /// A sealed grant, which the kind of the object tells from an interface
    /// value, enters the member its interface binds, with no descriptor and
    /// no reboxing. An interface value gives the held value, which takes its
    /// place in the receiver slot, and the descriptor of its type, which
    /// selects the member with the descriptors of the interface's arguments;
    /// the function value is then called as [`Frame::selected`] calls it,
    /// and each `Self` position of the result is reboxed with a copy of the
    /// same descriptor.
    fn held(
        &mut self,
        node: &Node,
        dst: Slot,
        call: &ContractCall,
        (interface, member): (u32, u32),
        args: Vec<Slot>,
        how: Held,
    ) -> Result<()> {
        let object = *args
            .get(how.receiver)
            .ok_or(Malformed("missing receiver"))?;
        let mut join = None;
        if let Some((function, types)) = &how.grant {
            let tag = self.slot()?;
            self.emit(node, Inst::Sealed { dst: tag, object });
            let sealed = self.block()?;
            let package = self.block()?;
            self.end(
                &node.origin,
                Terminator::Branch {
                    cond: tag,
                    then_block: sealed,
                    else_block: package,
                },
            )?;
            self.current = Some(sealed);
            self.emit(node, Inst::Drop { slot: tag });
            let operands = self.with_descriptors(node, types, args.clone())?;
            let descriptors = operands
                .get(..types.len())
                .ok_or(Malformed("missing descriptors"))?
                .to_vec();
            match how.next {
                None => self.emit(
                    node,
                    Inst::Plan {
                        dst,
                        function: *function,
                        captures: operands,
                    },
                ),
                Some(next) => {
                    self.transfer(node, dst, Callee::Direct(*function), operands, next)?
                }
            }
            self.free.extend(descriptors);
            if self.current.is_some() {
                let after = self.block()?;
                self.end(&node.origin, Terminator::Jump(after))?;
                join = Some(after);
            }
            self.current = Some(package);
            self.emit(node, Inst::Drop { slot: tag });
            self.free.push(tag);
        }
        // The held value takes the place of the interface value.
        let held = self.slot()?;
        let descriptor = self.slot()?;
        self.emit(
            node,
            Inst::Cell {
                dst: held,
                object,
                index: 0,
            },
        );
        self.emit(
            node,
            Inst::Cell {
                dst: descriptor,
                object,
                index: 1,
            },
        );
        self.emit(node, Inst::Drop { slot: object });
        self.emit(
            node,
            Inst::Move {
                dst: object,
                src: held,
            },
        );
        self.free.push(held);
        let mut keys = Vec::with_capacity(call.arguments.len());
        for ty in &call.arguments {
            let slot = self.slot()?;
            self.descriptor(node, slot, ty)?;
            keys.push(slot);
        }
        let callee = self.slot()?;
        self.emit(
            node,
            Inst::Select {
                dst: callee,
                interface,
                part: vibra_exec::Part::Member(member),
                receiver: descriptor,
                arguments: keys.clone(),
            },
        );
        for slot in keys {
            self.emit(node, Inst::Drop { slot });
            self.free.push(slot);
        }
        if how.result.is_none() {
            self.emit(node, Inst::Drop { slot: descriptor });
        }
        let operands =
            self.with_descriptors(node, &call.member_arguments, args.clone())?;
        let descriptors = operands
            .get(..call.member_arguments.len())
            .ok_or(Malformed("missing descriptors"))?
            .to_vec();
        match (how.next, &how.result) {
            // The plan keeps the value: each `await` enters a function that
            // calls it with the operands.
            (None, None) => {
                let function = self.extra.apply(operands.len(), &node.origin)?;
                let mut captures = vec![callee];
                captures.extend(operands);
                self.emit(
                    node,
                    Inst::Plan {
                        dst,
                        function,
                        captures,
                    },
                );
            }
            // The plan keeps the descriptor too: each `await` reboxes.
            (None, Some(result)) => {
                let function = self.extra.push(Unit::Reboxed(
                    operands.len(),
                    result.clone(),
                    node.origin.clone(),
                ))?;
                let mut captures = vec![callee, descriptor];
                captures.extend(operands);
                self.emit(
                    node,
                    Inst::Plan {
                        dst,
                        function,
                        captures,
                    },
                );
            }
            (Some(next), result) => {
                self.transfer(
                    node,
                    dst,
                    Callee::Indirect(callee, OriginId::NONE),
                    operands,
                    next,
                )?;
                // The transfer borrowed the value. A tail transfer released
                // it with the frame.
                if self.current.is_some() {
                    self.emit(node, Inst::Drop { slot: callee });
                    if let Some(result) = result {
                        self.rebox(&node.origin, dst, result, descriptor)?;
                        self.emit(node, Inst::Drop { slot: descriptor });
                    }
                }
            }
        }
        self.free.extend(descriptors);
        self.free.extend([callee, descriptor]);
        if let Some(after) = join {
            if self.current.is_some() {
                self.end(&node.origin, Terminator::Jump(after))?;
            }
            self.current = Some(after);
        }
        self.free.extend(&args);
        Ok(())
    }

    /// Reboxes the value in `value` along `ty`, the written result type of a
    /// member with `Self` left open: each value at a `Self` position becomes
    /// an interface value that holds it with a copy of the descriptor in
    /// `descriptor`, which is borrowed. The positions are those of the `Self`
    /// map: the result itself, a component of a tuple or a record, and an
    /// argument of `Option`, `Result` or `List`. The value is taken apart
    /// and built again around each position; a part with no position is
    /// moved as it is. The walk nests as deep as the type does.
    fn rebox(
        &mut self,
        origin: &SourceOrigin,
        value: Slot,
        ty: &Type,
        descriptor: Slot,
    ) -> Result<()> {
        if !mentions_self(ty) {
            return Ok(());
        }
        match ty {
            Type::SelfType => {
                let held = self.slot()?;
                let copy = self.slot()?;
                self.emit_at(
                    origin,
                    Inst::Move {
                        dst: held,
                        src: value,
                    },
                );
                self.emit_at(
                    origin,
                    Inst::Copy {
                        dst: copy,
                        src: descriptor,
                    },
                );
                self.emit_at(
                    origin,
                    Inst::Build {
                        dst: value,
                        kind: ObjectKind::Interface,
                        variant: 0,
                        cells: vec![held, copy],
                    },
                );
                self.free.extend([held, copy]);
                Ok(())
            }
            Type::List(element) => self.rebox_list(origin, value, element, descriptor),
            Type::Tuple(_) | Type::Record(_) => {
                let product = layout::product(self.set, ty)
                    .ok_or(Malformed("expected a product type"))?;
                self.rebox_cells(
                    origin,
                    value,
                    product.types(),
                    (product.kind, 0),
                    descriptor,
                )
            }
            Type::Declared(id, arguments)
                if matches!(
                    self.set.library().library_of(id),
                    Some(Library::Option | Library::Result)
                ) =>
            {
                let Some(TypeBody::Variant(cases)) = layout::definition(self.set, ty)
                    .map(|definition| definition.body())
                else {
                    return Err(Malformed("expected a variant type"));
                };
                let tag = self.slot()?;
                self.emit_at(
                    origin,
                    Inst::Variant {
                        dst: tag,
                        object: value,
                    },
                );
                let join = self.block()?;
                let invalid = self.block()?;
                let mut targets = Vec::with_capacity(cases.len());
                let mut pending = Vec::new();
                for (variant, case) in cases.iter().enumerate() {
                    let types = case
                        .fields
                        .iter()
                        .map(|(_, field)| field.instantiate(arguments))
                        .collect::<Vec<_>>();
                    if types.iter().any(mentions_self) {
                        let block = self.block()?;
                        targets.push(block);
                        pending.push((block, index(variant)?, types));
                    } else {
                        targets.push(join);
                    }
                }
                self.end(
                    origin,
                    Terminator::Switch {
                        value: tag,
                        targets,
                        default: invalid,
                    },
                )?;
                self.current = Some(invalid);
                self.end(
                    origin,
                    Terminator::Trap {
                        trap: vibra_ir::Trap::InvalidCheckedProgram,
                        origin: OriginId::NONE,
                    },
                )?;
                for (block, variant, types) in pending {
                    self.current = Some(block);
                    self.rebox_cells(
                        origin,
                        value,
                        &types,
                        (ObjectKind::Enum, variant),
                        descriptor,
                    )?;
                    self.end(origin, Terminator::Jump(join))?;
                }
                self.current = Some(join);
                self.emit_at(origin, Inst::Drop { slot: tag });
                self.free.push(tag);
                Ok(())
            }
            _ => Err(Malformed("a `Self` position outside the `Self` map")),
        }
    }

    /// Reboxes the object in `value`, whose cells have the types `types` in
    /// storage order: reads every cell, reboxes each along its type, and
    /// builds the object of `kind` and `variant` again in the same slot.
    fn rebox_cells(
        &mut self,
        origin: &SourceOrigin,
        value: Slot,
        types: &[Type],
        (kind, variant): (ObjectKind, u32),
        descriptor: Slot,
    ) -> Result<()> {
        let mut cells = Vec::with_capacity(types.len());
        for position in 0..types.len() {
            let dst = self.slot()?;
            self.emit_at(
                origin,
                Inst::Cell {
                    dst,
                    object: value,
                    index: index(position)?,
                },
            );
            cells.push(dst);
        }
        self.emit_at(origin, Inst::Drop { slot: value });
        for (cell, ty) in cells.iter().zip(types) {
            self.rebox(origin, *cell, ty, descriptor)?;
        }
        self.free.extend(&cells);
        self.emit_at(
            origin,
            Inst::Build {
                dst: value,
                kind,
                variant,
                cells,
            },
        );
        Ok(())
    }

    /// Reboxes each element of the list in `value` along `element`, in a
    /// loop over its length: the element at each index is read as the one
    /// item of a slice, reboxed, and appended to the list that replaces the
    /// value.
    fn rebox_list(
        &mut self,
        origin: &SourceOrigin,
        value: Slot,
        element: &Type,
        descriptor: Slot,
    ) -> Result<()> {
        let length = self.slot()?;
        let position = self.slot()?;
        let built = self.slot()?;
        let cond = self.slot()?;
        let one = self.slot()?;
        let next = self.slot()?;
        let slice = self.slot()?;
        let single = self.slot()?;
        let item = self.slot()?;
        let appended = self.slot()?;
        let scalar = |dst, bits| Inst::Scalar {
            dst,
            class: ScalarClass::I64,
            bits,
        };
        let drop = |slot| Inst::Drop { slot };
        self.intrinsic(origin, length, CompilerIntrinsic::ListLength, vec![value]);
        self.emit_at(origin, scalar(position, 0));
        self.emit_at(
            origin,
            Inst::Build {
                dst: built,
                kind: ObjectKind::List,
                variant: 0,
                cells: Vec::new(),
            },
        );
        let head = self.block()?;
        let body = self.block()?;
        let done = self.block()?;
        self.end(origin, Terminator::Jump(head))?;
        self.current = Some(head);
        self.emit_at(
            origin,
            Inst::Op {
                dst: cond,
                op: ScalarOp::I64Eq,
                args: vec![position, length],
            },
        );
        self.end(
            origin,
            Terminator::Branch {
                cond,
                then_block: done,
                else_block: body,
            },
        )?;
        self.current = Some(body);
        self.emit_at(origin, drop(cond));
        self.emit_at(origin, scalar(one, 1));
        self.emit_at(
            origin,
            Inst::Op {
                dst: next,
                op: ScalarOp::I64Add,
                args: vec![position, one],
            },
        );
        self.emit_at(origin, drop(one));
        // The slice of one index below the length is `some` of one item.
        self.intrinsic(
            origin,
            slice,
            CompilerIntrinsic::ListSlice,
            vec![value, position, next],
        );
        self.emit_at(
            origin,
            Inst::Cell {
                dst: single,
                object: slice,
                index: 0,
            },
        );
        self.emit_at(
            origin,
            Inst::Cell {
                dst: item,
                object: single,
                index: 0,
            },
        );
        self.emit_at(origin, drop(slice));
        self.emit_at(origin, drop(single));
        self.rebox(origin, item, element, descriptor)?;
        self.intrinsic(
            origin,
            appended,
            CompilerIntrinsic::ListAppend,
            vec![built, item],
        );
        for slot in [built, item, position] {
            self.emit_at(origin, drop(slot));
        }
        self.emit_at(
            origin,
            Inst::Move {
                dst: built,
                src: appended,
            },
        );
        self.emit_at(
            origin,
            Inst::Move {
                dst: position,
                src: next,
            },
        );
        self.end(origin, Terminator::Jump(head))?;
        self.current = Some(done);
        for slot in [cond, position, length, value] {
            self.emit_at(origin, drop(slot));
        }
        self.emit_at(
            origin,
            Inst::Move {
                dst: value,
                src: built,
            },
        );
        self.free.extend([
            length, position, built, cond, one, next, slice, single, item, appended,
        ]);
        Ok(())
    }

    // A checked tail marker alone says nothing about the result type.
    // A pending guard keeps the frame even for a final call.
    fn continuation(&self, tail: bool, diverges: bool) -> Continuation {
        if tail && self.exit.is_none() {
            Continuation::Tail
        } else if diverges {
            Continuation::Diverge
        } else {
            Continuation::Resume
        }
    }

    fn transfer(
        &mut self,
        node: &Node,
        dst: Slot,
        callee: Callee,
        args: Vec<Slot>,
        next: Continuation,
    ) -> Result<()> {
        if matches!(next, Continuation::Tail) {
            return self.end(&node.origin, Terminator::TailCall { callee, args });
        }
        let resume = self.block()?;
        self.end(
            &node.origin,
            Terminator::Call {
                callee,
                args,
                dst,
                resume,
            },
        )?;
        self.current = Some(resume);
        // Non-tail calls still own a frame. The IR requires a resume
        // target, but a Never callee cannot supply a value there.
        if matches!(next, Continuation::Diverge) {
            self.end(
                &node.origin,
                Terminator::Trap {
                    trap: vibra_ir::Trap::InvalidCheckedProgram,
                    origin: OriginId::NONE,
                },
            )?;
        }
        Ok(())
    }

    /// Enters the procedure of the plan in `plan`, which still owns it after.
    fn await_plan(
        &mut self,
        node: &Node,
        dst: Slot,
        plan: Slot,
        tail: bool,
    ) -> Result<()> {
        // The origin is assigned when the blocks are flattened.
        let origin = OriginId::NONE;
        let diverges =
            matches!(layout::subject_type(self.program, node), Some(Type::Never));
        let next = self.continuation(tail, diverges);
        self.transfer(node, dst, Callee::Plan { plan, origin }, Vec::new(), next)
    }

    fn binding(&self, index: usize) -> Result<Slot> {
        self.bindings
            .get(&index)
            .copied()
            .ok_or(Malformed("unbound variable"))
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

    /// `assert.equal` at `ty`, a type open in this body: each operand, in
    /// written order, packed as an interface value with the descriptor of
    /// `ty`, then the row over the two packed values.
    fn open_equality<'n>(
        &mut self,
        node: &'n Node,
        dst: Slot,
        ty: &Type,
        arguments: &'n Arguments,
        work: &mut Vec<Task<'n>>,
    ) -> Result<()>
    where
        'a: 'n,
    {
        let [expected, actual] = arguments.positional.as_slice() else {
            return Err(Malformed("`assert.equal` takes two operands"));
        };
        let packed = [self.slot()?, self.slot()?];
        let held = [self.slot()?, self.slot()?];
        work.push(Task::Intrinsic(
            node,
            dst,
            CompilerIntrinsic::AssertEqual,
            packed.to_vec(),
        ));
        for ((operand, packed), held) in
            [expected, actual].into_iter().zip(packed).zip(held).rev()
        {
            work.push(Task::Widen(node, packed, held, ty.clone()));
            work.push(Task::Eval(operand, held));
        }
        Ok(())
    }

    /// Schedule in written order. Only the consumer sees layout order.
    fn operands<'n>(
        &mut self,
        operands: Vec<(usize, &'n Node)>,
        work: &mut Vec<Task<'n>>,
        consume: impl FnOnce(Vec<Slot>) -> Task<'n>,
    ) -> Result<()>
    where
        'a: 'n,
    {
        self.staged(operands, Vec::new(), None, work, consume)
    }

    /// [`Frame::operands`], then the defaults of the labels `omitted`, in
    /// their order. With a `context`, the scope of the callee and the types
    /// of its descriptors at this call, a default that is no literal is
    /// evaluated in the terms of the callee.
    fn staged<'n>(
        &mut self,
        operands: Vec<(usize, &'n Node)>,
        omitted: Vec<(usize, &'n Node)>,
        context: Option<(Scope, Vec<Type>)>,
        work: &mut Vec<Task<'n>>,
        consume: impl FnOnce(Vec<Slot>) -> Task<'n>,
    ) -> Result<()>
    where
        'a: 'n,
    {
        let slots = (0..operands.len() + omitted.len())
            .map(|_| self.slot())
            .collect::<Result<Vec<_>>>()?;
        let mut pending = Vec::new();
        for (position, node) in operands {
            let dst = *slots
                .get(position)
                .ok_or(Malformed("invalid operand position"))?;
            pending.push(Task::Eval(node, dst));
        }
        for (position, node) in omitted {
            let dst = *slots
                .get(position)
                .ok_or(Malformed("invalid operand position"))?;
            pending.push(match &context {
                Some((scope, types)) if !matches!(node.expr, Expr::Literal(_)) => {
                    Task::Default(node, dst, scope.clone(), types.clone())
                }
                _ => Task::InstallLiteral(node, dst),
            });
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
        let Projection {
            mut cells,
            bindings,
            failure,
            scratch,
        } = self.project(node, dst, parts)?;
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
            work.push(Task::Matched(node, dst, dst, cells, bindings, body));
            work.push(Task::Success(success, open));
            work.push(Task::Return(fallback, dst));
            work.push(Task::Eval(fallback, dst));
        } else {
            work.push(Task::Matched(node, dst, dst, cells, bindings, body));
        }
        Ok(())
    }

    /// Tries the arm `arms[arm]` on the subject in `subject`. Its tests
    /// branch to a block of this arm alone, which releases what the arm read
    /// and tries the next arm on the same subject; the bindings are made only
    /// on the edge where every test held.
    fn arm<'n>(
        &mut self,
        state: MatchState<'n>,
        arm: usize,
        work: &mut Vec<Task<'n>>,
    ) -> Result<()> {
        let MatchState {
            node,
            dst,
            subject,
            subject_node,
            arms,
            join,
        } = state;
        let MatchArm { pattern, body } =
            arms.get(arm).ok_or(Malformed("missing arm"))?;
        let parts = layout::pattern_parts(self.program, subject_node, pattern, true)
            .ok_or(Malformed("unsupported pattern"))?;
        let Projection {
            mut cells,
            bindings,
            failure,
            scratch,
        } = self.project(node, subject, parts)?;
        // The subject stays for the next arm: only what this arm read and
        // computed is its own.
        cells.remove(0);
        cells.extend(scratch);
        if let Some(fail) = failure {
            work.push(Task::ArmFailed(state, arm, fail, cells.clone()));
        }
        // An irrefutable arm is the last the checker admits.
        work.push(Task::ArmEnd(node, join));
        let mut released = cells.clone();
        released.push(subject);
        work.push(Task::Matched(node, dst, subject, released, bindings, body));
        Ok(())
    }

    /// Stages the parts of a pattern over the subject in `subject`: the
    /// cells read, the subject first, the bindings, the block every failed
    /// test branches to, and the scratch of the tests. The current block is
    /// the edge on which every test held.
    fn project(
        &mut self,
        node: &Node,
        subject: Slot,
        parts: Vec<Part>,
    ) -> Result<Projection> {
        let mut cells = vec![subject];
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
                Part::Unpack { parent, row } => {
                    let dst = self.slot()?;
                    self.intrinsic(&node.origin, dst, row, vec![cell(parent)?]);
                    cells.push(dst);
                }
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
                    self.test(node, cond, &mut failure)?;
                }
                Part::Equal { parent, literal } => {
                    let actual = cell(parent)?;
                    let expected = self.slot()?;
                    let cond = self.slot()?;
                    self.literal(node, expected, literal)?;
                    match literal {
                        Literal::Scalar(class, _) => {
                            let op = if class == ScalarClass::I32 {
                                ScalarOp::Int(IntOp::Equal, IntegerType::U32)
                            } else {
                                ScalarOp::I64Eq
                            };
                            self.emit(
                                node,
                                Inst::Op {
                                    dst: cond,
                                    op,
                                    args: vec![actual, expected],
                                },
                            );
                        }
                        Literal::Text(_) | Literal::Atom(_) => self.intrinsic(
                            &node.origin,
                            cond,
                            CompilerIntrinsic::StrEqual,
                            vec![actual, expected],
                        ),
                        Literal::Bytes(_) => self.intrinsic(
                            &node.origin,
                            cond,
                            CompilerIntrinsic::BytesEqual,
                            vec![actual, expected],
                        ),
                    }
                    scratch.extend([expected, cond]);
                    self.test(node, cond, &mut failure)?;
                }
                Part::Length { parent, length } => {
                    // The length is tested before any element is read.
                    let list = cell(parent)?;
                    let actual = self.slot()?;
                    self.intrinsic(
                        &node.origin,
                        actual,
                        CompilerIntrinsic::ListLength,
                        vec![list],
                    );
                    let expected = self.slot()?;
                    self.emit(
                        node,
                        Inst::Scalar {
                            dst: expected,
                            class: ScalarClass::I64,
                            bits: length,
                        },
                    );
                    let cond = self.slot()?;
                    self.emit(
                        node,
                        Inst::Op {
                            dst: cond,
                            op: ScalarOp::I64Eq,
                            args: vec![actual, expected],
                        },
                    );
                    scratch.extend([actual, expected, cond]);
                    self.test(node, cond, &mut failure)?;
                }
            }
        }
        Ok(Projection {
            cells,
            bindings,
            failure,
            scratch,
        })
    }
}

impl Frame<'_> {
    /// Ends the current block on `cond`: the held edge continues in a new
    /// block, which becomes current, and the failed edge goes to the arm's one
    /// failure block, allocated by its first test.
    fn test(
        &mut self,
        node: &Node,
        cond: Slot,
        failure: &mut Option<BlockId>,
    ) -> Result<()> {
        let then_block = self.block()?;
        let else_block = match *failure {
            Some(id) => id,
            None => {
                let id = self.block()?;
                *failure = Some(id);
                id
            }
        };
        self.end(
            &node.origin,
            Terminator::Branch {
                cond,
                then_block,
                else_block,
            },
        )?;
        self.current = Some(then_block);
        Ok(())
    }
}

/// What [`Frame::project`] staged.
struct Projection {
    cells: Vec<Slot>,
    bindings: Vec<(usize, Slot)>,
    failure: Option<BlockId>,
    scratch: Vec<Slot>,
}

/// The row that packs the list a library wrapper holds into its own storage:
/// `str.fromChars` for a `Str` and `bytes.fromList` for a `Bytes`. Any
/// other wrapper is an object of one cell.
fn packing(set: &CheckedModuleSet, ty: &Type) -> Option<CompilerIntrinsic> {
    let library = set.library();
    if library.arguments_of(vibra_ir::Library::Str, ty).is_some() {
        Some(CompilerIntrinsic::StrFromChars)
    } else if library.arguments_of(vibra_ir::Library::Bytes, ty).is_some() {
        Some(CompilerIntrinsic::BytesFromList)
    } else {
        None
    }
}
