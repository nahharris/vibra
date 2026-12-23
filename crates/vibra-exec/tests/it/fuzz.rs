//! Random programs, and random single-field mutations of them: the verifier
//! must answer every one with a verdict and never panic.
//!
//! The generator keeps a model of which slots are full, so most programs it
//! builds are valid and a mutation reaches the verifier's deep checks (the
//! data-flow rules) instead of failing the first one. The random numbers come
//! from a small generator written here, seeded by a constant, so a failure
//! names a seed that reproduces it.

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};

use vibra_diagnostics::ByteSpan;
use vibra_exec::{
    Block, BlockId, Callee, ConstId, Constant, ExpectedClass, FuncId, Function,
    GlobalId, INTRINSIC_ROWS, Inst, InstKind, ObjectKind, OriginId, Program, RULES,
    ScalarClass, ScalarOp, Slot, Terminator, TypeForm, TypeHead, TypeInterner,
    TypeNode, TypeRef, VerifyErrorKind, intrinsic_rule, resolve_type, verify,
};
use vibra_ir::external::{CompilerIntrinsic, IntegerOp, IntegerType};
use vibra_ir::{SourceOrigin, Trap};

/// The seed every run starts from.
const SEED: u64 = 0x5EED_0000_F0E1;

/// How many programs are generated and mutated.
const MUTATIONS: u64 = 20_000;

/// A splitmix64 generator.
struct Rng(u64);

impl Rng {
    fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number below `bound`, or `0` when `bound` is `0`.
    fn below(&mut self, bound: usize) -> usize {
        let bound = u64::try_from(bound).unwrap_or(u64::MAX).max(1);
        usize::try_from(self.draw() % bound).unwrap_or(0)
    }

    fn below32(&mut self, bound: u32) -> u32 {
        u32::try_from(self.below(usize::try_from(bound).unwrap_or(usize::MAX)))
            .unwrap_or(0)
    }

    /// `true` once in `n`.
    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        items.get(self.below(items.len())).copied()
    }

    /// A number that is usually in `0..bound`, sometimes just past it, and
    /// sometimes enormous.
    fn wild(&mut self, bound: u32) -> u32 {
        match self.below(20) {
            0 => u32::MAX,
            1 | 2 => bound.saturating_add(self.below32(3)),
            _ => self.below32(bound.max(1)),
        }
    }
}

/// What the generator knows about the program it is building.
struct Context {
    /// `(params, env)` of each function.
    signatures: Vec<(u32, bool)>,
    constants: u32,
    origins: u32,
    globals: u32,
}

impl Context {
    fn origin(&self, rng: &mut Rng) -> OriginId {
        OriginId(rng.below32(self.origins.saturating_add(1)))
    }

    /// The functions a direct call can name, or a function value cannot.
    fn without_env(&self) -> Vec<u32> {
        self.matching(false)
    }

    fn with_env(&self) -> Vec<u32> {
        self.matching(true)
    }

    fn matching(&self, env: bool) -> Vec<u32> {
        self.signatures
            .iter()
            .enumerate()
            .filter(|(_, signature)| signature.1 == env)
            .map(|(index, _)| u32::try_from(index).unwrap_or(u32::MAX))
            .collect()
    }

    fn params(&self, id: u32) -> u32 {
        let index = usize::try_from(id).unwrap_or(usize::MAX);
        self.signatures
            .get(index)
            .map_or(0, |signature| signature.0)
    }
}

/// The class the generator's model tracks for a full slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FuzzClass {
    Scalar(ScalarClass),
    Ref,
    Any,
}

impl FuzzClass {
    fn matches_scalar(self, class: ScalarClass) -> bool {
        matches!(self, Self::Scalar(c) if c == class)
    }

    fn matches_int(self) -> bool {
        matches!(self, Self::Scalar(ScalarClass::I32 | ScalarClass::I64))
    }

    fn matches_ref(self) -> bool {
        matches!(self, Self::Ref)
    }
}

/// One function body under construction, with a model of its frame.
struct Body {
    full: Vec<Option<FuzzClass>>,
    insts: Vec<Inst>,
    blocks: Vec<Block>,
}

impl Body {
    fn slots(&self, full: bool) -> Vec<Slot> {
        self.full
            .iter()
            .enumerate()
            .filter(|(_, state)| state.is_some() == full)
            .map(|(index, _)| Slot(u32::try_from(index).unwrap_or(u32::MAX)))
            .collect()
    }

    fn slots_matching(&self, predicate: impl Fn(FuzzClass) -> bool) -> Vec<Slot> {
        self.full
            .iter()
            .enumerate()
            .filter(|(_, state)| state.is_some_and(&predicate))
            .map(|(index, _)| Slot(u32::try_from(index).unwrap_or(u32::MAX)))
            .collect()
    }

    fn class_of(&self, slot: Slot) -> Option<FuzzClass> {
        self.full.get(slot.index()).copied().flatten()
    }

    fn set(&mut self, slot: Slot, class: Option<FuzzClass>) {
        if let Some(state) = self.full.get_mut(slot.index()) {
            *state = class;
        }
    }

    fn pick(&self, rng: &mut Rng, full: bool) -> Option<Slot> {
        rng.pick(&self.slots(full))
    }

    fn pick_matching(
        &self,
        rng: &mut Rng,
        predicate: impl Fn(FuzzClass) -> bool,
    ) -> Option<Slot> {
        rng.pick(&self.slots_matching(predicate))
    }

    /// Up to `count` distinct full slots.
    fn distinct(&self, rng: &mut Rng, count: usize) -> Vec<Slot> {
        let mut pool = self.slots(true);
        let mut out = Vec::new();
        while out.len() < count && !pool.is_empty() {
            let at = rng.below(pool.len());
            out.push(pool.swap_remove(at));
        }
        out
    }

    /// Up to `count` distinct full slots matching `predicate`.
    fn distinct_matching(
        &self,
        rng: &mut Rng,
        count: usize,
        predicate: impl Fn(FuzzClass) -> bool,
    ) -> Vec<Slot> {
        let mut pool = self.slots_matching(predicate);
        let mut out = Vec::new();
        while out.len() < count && !pool.is_empty() {
            let at = rng.below(pool.len());
            out.push(pool.swap_remove(at));
        }
        out
    }

    fn emit(&mut self, inst: Inst) {
        self.insts.push(inst);
    }

    /// Writes a scalar of `class` into an empty slot, if there is one.
    fn write_scalar_class(
        &mut self,
        rng: &mut Rng,
        class: ScalarClass,
    ) -> Option<Slot> {
        let dst = self.pick(rng, false)?;
        self.emit(Inst::Scalar {
            dst,
            class,
            bits: rng.draw(),
        });
        self.set(dst, Some(FuzzClass::Scalar(class)));
        Some(dst)
    }

    /// Writes a scalar into an empty slot, if there is one.
    fn write_scalar(&mut self, rng: &mut Rng) -> Option<Slot> {
        let class = scalar_class(rng);
        self.write_scalar_class(rng, class)
    }

    /// A full slot, writing a scalar to make one if none is.
    fn some_full(&mut self, rng: &mut Rng) -> Option<Slot> {
        match self.pick(rng, true) {
            Some(slot) => Some(slot),
            None => self.write_scalar(rng),
        }
    }

    /// A full integer scalar slot, writing an `I32` scalar if none is.
    fn some_int(&mut self, rng: &mut Rng) -> Option<Slot> {
        match self.pick_matching(rng, FuzzClass::matches_int) {
            Some(slot) => Some(slot),
            None => self.write_scalar_class(rng, ScalarClass::I32),
        }
    }

    /// Ends the current block with `term`, and answers its index.
    fn close(&mut self, term: Terminator) -> u32 {
        let insts = std::mem::take(&mut self.insts);
        self.blocks.push(Block { insts, term });
        u32::try_from(self.blocks.len()).unwrap_or(u32::MAX)
    }

    fn here(&self) -> u32 {
        u32::try_from(self.blocks.len()).unwrap_or(u32::MAX)
    }
}

fn scalar_class(rng: &mut Rng) -> ScalarClass {
    match rng.below(4) {
        0 => ScalarClass::I32,
        1 => ScalarClass::I64,
        2 => ScalarClass::F32,
        _ => ScalarClass::F64,
    }
}

fn object_kind(rng: &mut Rng) -> ObjectKind {
    match rng.below(5) {
        0 => ObjectKind::Tuple,
        1 => ObjectKind::List,
        2 => ObjectKind::Record,
        3 => ObjectKind::Enum,
        _ => ObjectKind::Wrapper,
    }
}

/// A scalar operation: any of `ScalarOp::all()`.
fn scalar_op(rng: &mut Rng) -> ScalarOp {
    let all = ScalarOp::all();
    all[rng.below(all.len())]
}

/// A row of the registry that has no rule: it verifies over any operands.
fn unruled(rng: &mut Rng) -> CompilerIntrinsic {
    match rng.below(2) {
        0 => CompilerIntrinsic::ListFold,
        _ => CompilerIntrinsic::DictFromList,
    }
}

/// A row that has a rule: any of `INTRINSIC_ROWS`.
fn ruled(rng: &mut Rng) -> CompilerIntrinsic {
    INTRINSIC_ROWS[rng.below(INTRINSIC_ROWS.len())]
}

/// Any value an intrinsic instruction can hold: a row without a rule, a row
/// with one, or a value that names no row of the registry.
fn intrinsic(rng: &mut Rng) -> CompilerIntrinsic {
    match rng.below(6) {
        0 | 1 => unruled(rng),
        2 | 3 => ruled(rng),
        4 => CompilerIntrinsic::Integer(IntegerType::U8, IntegerOp::Neg),
        _ => CompilerIntrinsic::Convert(IntegerType::U8, IntegerType::U8),
    }
}

/// A full slot whose class satisfies `class`, writing a value to make one if
/// none is.
fn operand(body: &mut Body, rng: &mut Rng, class: ExpectedClass) -> Option<Slot> {
    match class {
        ExpectedClass::Scalar(class) => {
            match body.pick_matching(rng, |held| held.matches_scalar(class)) {
                Some(slot) => Some(slot),
                None => body.write_scalar_class(rng, class),
            }
        }
        ExpectedClass::IntScalar => body.some_int(rng),
        // No intrinsic takes a plan or a descriptor.
        ExpectedClass::Plan | ExpectedClass::Type => None,
        // The model holds no plan, so every full slot holds a value.
        ExpectedClass::Value | ExpectedClass::Element => {
            match body.pick_matching(rng, |_| true) {
                Some(slot) => Some(slot),
                None => body.write_scalar_class(rng, ScalarClass::I32),
            }
        }
        // The model holds no plan, so each of its references is an object.
        ExpectedClass::Ref | ExpectedClass::Object => {
            match body.pick_matching(rng, FuzzClass::matches_ref) {
                Some(slot) => Some(slot),
                None => {
                    let dst = body.pick(rng, false)?;
                    body.emit(Inst::Build {
                        dst,
                        kind: ObjectKind::List,
                        variant: 0,
                        cells: Vec::new(),
                    });
                    body.set(dst, Some(FuzzClass::Ref));
                    Some(dst)
                }
            }
        }
    }
}

/// A row of `INTRINSIC_ROWS` over operands of the classes its rule owes.
fn ruled_intrinsic(body: &mut Body, context: &Context, rng: &mut Rng) {
    let row = ruled(rng);
    let Some(rule) = intrinsic_rule(row) else {
        return;
    };
    let mut args = Vec::new();
    for class in rule.operands {
        let Some(slot) = operand(body, rng, *class) else {
            return;
        };
        args.push(slot);
    }
    if let Some(dst) = body.pick(rng, false) {
        body.emit(Inst::Intrinsic {
            dst,
            intrinsic: row,
            args,
            origin: context.origin(rng),
        });
        // The model holds no plan, so a reference it writes is an object.
        let class = match rule.result {
            ExpectedClass::Scalar(class) => FuzzClass::Scalar(class),
            ExpectedClass::Object => FuzzClass::Ref,
            other => panic!("no rule writes {other:?}"),
        };
        body.set(dst, Some(class));
    }
}

fn origin(source: &str, start: usize, end: usize) -> SourceOrigin {
    SourceOrigin::new(source, ByteSpan::new(start, end))
}

/// One instruction that is valid in the current state, if one can be made.
fn instruction(body: &mut Body, context: &Context, rng: &mut Rng) {
    match rng.below(11) {
        0 | 1 => {
            body.write_scalar(rng);
        }
        2 if context.constants > 0 => {
            if let Some(dst) = body.pick(rng, false) {
                let constant = ConstId(rng.below32(context.constants));
                body.emit(Inst::Constant { dst, constant });
                body.set(dst, Some(FuzzClass::Ref));
            }
        }
        3 => {
            if let Some(src) = body.pick(rng, true)
                && let Some(dst) = body.pick(rng, false)
            {
                let class = body.class_of(src);
                body.emit(Inst::Copy { dst, src });
                body.set(dst, class);
            }
        }
        4 => {
            if let Some(src) = body.pick(rng, true)
                && let Some(dst) = body.pick(rng, false)
            {
                let class = body.class_of(src);
                body.emit(Inst::Move { dst, src });
                body.set(src, None);
                body.set(dst, class);
            }
        }
        5 => {
            let slot = Slot(rng.below32(u32::try_from(body.full.len()).unwrap_or(0)));
            body.emit(Inst::Drop { slot });
            body.set(slot, None);
        }
        6 => {
            let op = scalar_op(rng);
            let [left_class, right_class] = op.operand_classes();
            if let Some(a) =
                body.pick_matching(rng, |class| class.matches_scalar(left_class))
                && let Some(b) =
                    body.pick_matching(rng, |class| class.matches_scalar(right_class))
                && let Some(dst) = body.pick(rng, false)
            {
                body.emit(Inst::Op {
                    dst,
                    op,
                    args: vec![a, b],
                });
                body.set(dst, Some(FuzzClass::Scalar(op.result_class())));
            }
        }
        7 if rng.one_in(2) => ruled_intrinsic(body, context, rng),
        7 => {
            let count = rng.below(3);
            let args: Vec<Slot> =
                (0..count).filter_map(|_| body.pick(rng, true)).collect();
            if let Some(dst) = body.pick(rng, false) {
                body.emit(Inst::Intrinsic {
                    dst,
                    intrinsic: unruled(rng),
                    args,
                    origin: context.origin(rng),
                });
                body.set(dst, Some(FuzzClass::Any));
            }
        }
        8 => {
            let wanted = rng.below(4);
            let cells = body.distinct(rng, wanted);
            let saved: Vec<(Slot, Option<FuzzClass>)> = cells
                .iter()
                .map(|slot| (*slot, body.class_of(*slot)))
                .collect();
            for cell in &cells {
                body.set(*cell, None);
            }
            if let Some(dst) = body.pick(rng, false) {
                body.emit(Inst::Build {
                    dst,
                    kind: object_kind(rng),
                    variant: rng.below32(3),
                    cells,
                });
                body.set(dst, Some(FuzzClass::Ref));
            } else {
                // Nothing was emitted, so the cells are still full.
                for (cell, class) in saved {
                    body.set(cell, class);
                }
            }
        }
        9 => {
            if let Some(object) = body.pick_matching(rng, FuzzClass::matches_ref)
                && let Some(dst) = body.pick(rng, false)
            {
                if rng.one_in(2) {
                    body.emit(Inst::Cell {
                        dst,
                        object,
                        index: rng.below32(3),
                    });
                    body.set(dst, Some(FuzzClass::Any));
                } else {
                    body.emit(Inst::Variant { dst, object });
                    body.set(dst, Some(FuzzClass::Scalar(ScalarClass::I32)));
                }
            }
        }
        _ => {
            let Some(function) = rng.pick(&context.with_env()) else {
                return;
            };
            let wanted = rng.below(3);
            let captures = body.distinct(rng, wanted);
            let saved: Vec<(Slot, Option<FuzzClass>)> = captures
                .iter()
                .map(|slot| (*slot, body.class_of(*slot)))
                .collect();
            for capture in &captures {
                body.set(*capture, None);
            }
            if let Some(dst) = body.pick(rng, false) {
                body.emit(Inst::Function {
                    dst,
                    function: FuncId(function),
                    captures,
                });
                body.set(dst, Some(FuzzClass::Ref));
            } else {
                for (capture, class) in saved {
                    body.set(capture, class);
                }
            }
        }
    }
}

/// Ends the current block in a way that continues, and starts the next.
fn segment(body: &mut Body, context: &Context, rng: &mut Rng) {
    match rng.below(10) {
        0 | 1 => diamond(body, rng),
        2 | 3 => call(body, context, rng),
        4 | 5 if context.globals > 0 => {
            if let Some(dst) = body.pick(rng, false) {
                let resume = body.here().saturating_add(1);
                body.close(Terminator::Global {
                    global: GlobalId(rng.below32(context.globals)),
                    dst,
                    resume: BlockId(resume),
                });
                body.set(dst, Some(FuzzClass::Any));
            }
        }
        _ => {
            for _ in 0..=rng.below(3) {
                instruction(body, context, rng);
            }
        }
    }
}

/// A branch or a switch to two arms that join. An arm may leave a slot full
/// that the other leaves empty; the join then drops it.
fn diamond(body: &mut Body, rng: &mut Rng) {
    let Some(cond) = body.some_int(rng) else {
        return;
    };
    let leaked = if rng.one_in(2) {
        body.pick(rng, false)
    } else {
        None
    };
    let scratch = body.pick(rng, false).filter(|slot| Some(*slot) != leaked);
    let first = body.here().saturating_add(1);
    let term = if rng.one_in(2) {
        Terminator::Branch {
            cond,
            then_block: BlockId(first),
            else_block: BlockId(first.saturating_add(1)),
        }
    } else {
        Terminator::Switch {
            value: cond,
            targets: vec![BlockId(first), BlockId(first.saturating_add(1))],
            default: BlockId(first.saturating_add(1)),
        }
    };
    body.close(term);
    let join = BlockId(first.saturating_add(2));
    let write = |dst: Slot, bits: u64| Inst::Scalar {
        dst,
        class: ScalarClass::I64,
        bits,
    };
    body.insts = leaked.map(|slot| write(slot, 1)).into_iter().collect();
    body.close(Terminator::Jump(join));
    body.insts = scratch
        .into_iter()
        .flat_map(|slot| [write(slot, 2), Inst::Drop { slot }])
        .collect();
    body.close(Terminator::Jump(join));
    body.insts = leaked.into_iter().map(|slot| Inst::Drop { slot }).collect();
}

fn call(body: &mut Body, context: &Context, rng: &mut Rng) {
    let resume = BlockId(body.here().saturating_add(1));
    if rng.one_in(4) {
        // An indirect call: the callee's arity is the runtime's to check.
        let Some(held) = body.pick_matching(rng, FuzzClass::matches_ref) else {
            return;
        };
        let held_class = body.class_of(held);
        body.set(held, None);
        let wanted = rng.below(3);
        let args = body.distinct(rng, wanted);
        body.set(held, held_class);
        let saved: Vec<(Slot, Option<FuzzClass>)> = args
            .iter()
            .map(|slot| (*slot, body.class_of(*slot)))
            .collect();
        for arg in &args {
            body.set(*arg, None);
        }
        let Some(dst) = body.pick(rng, false) else {
            for (arg, class) in saved {
                body.set(arg, class);
            }
            return;
        };
        body.close(Terminator::Call {
            callee: Callee::Indirect(held, vibra_exec::OriginId::NONE),
            args,
            dst,
            resume,
        });
        body.set(dst, Some(FuzzClass::Any));
        return;
    }
    let Some(callee) = rng.pick(&context.without_env()) else {
        return;
    };
    let wanted = usize::try_from(context.params(callee)).unwrap_or(usize::MAX);
    while body
        .slots_matching(|class| class.matches_scalar(ScalarClass::I64))
        .len()
        < wanted
    {
        if body.write_scalar_class(rng, ScalarClass::I64).is_none() {
            return;
        }
    }
    let args = body
        .distinct_matching(rng, wanted, |class| class.matches_scalar(ScalarClass::I64));
    let saved: Vec<(Slot, Option<FuzzClass>)> = args
        .iter()
        .map(|slot| (*slot, body.class_of(*slot)))
        .collect();
    for arg in &args {
        body.set(*arg, None);
    }
    let Some(dst) = body.pick(rng, false) else {
        for (arg, class) in saved {
            body.set(arg, class);
        }
        return;
    };
    body.close(Terminator::Call {
        callee: Callee::Direct(FuncId(callee)),
        args,
        dst,
        resume,
    });
    body.set(dst, Some(FuzzClass::Any));
}

/// Ends the function.
fn finish(body: &mut Body, context: &Context, rng: &mut Rng) {
    match rng.below(6) {
        0 => {
            let origin = context.origin(rng);
            let trap = if rng.one_in(2) {
                Trap::InvalidCheckedProgram
            } else {
                Trap::InvalidHostValue
            };
            body.close(Terminator::Trap { trap, origin });
        }
        1 => {
            if let Some(callee) = rng.pick(&context.without_env()) {
                let wanted =
                    usize::try_from(context.params(callee)).unwrap_or(usize::MAX);
                while body
                    .slots_matching(|class| class.matches_scalar(ScalarClass::I64))
                    .len()
                    < wanted
                {
                    if body.write_scalar_class(rng, ScalarClass::I64).is_none() {
                        break;
                    }
                }
                let args = body.distinct_matching(rng, wanted, |class| {
                    class.matches_scalar(ScalarClass::I64)
                });
                if args.len() == wanted {
                    body.close(Terminator::TailCall {
                        callee: Callee::Direct(FuncId(callee)),
                        args,
                    });
                    return;
                }
            }
            returned(body, rng);
        }
        _ => returned(body, rng),
    }
}

fn returned(body: &mut Body, rng: &mut Rng) {
    let value = body.some_full(rng).unwrap_or(Slot(0));
    body.close(Terminator::Return { value });
}

fn function(context: &Context, index: usize, rng: &mut Rng) -> Function {
    let (params, env) = context.signatures.get(index).copied().unwrap_or((0, false));
    let entry_slots = params + u32::from(env);
    let slots = entry_slots + 3 + rng.below32(4);
    let full = (0..slots)
        .map(|slot| {
            if slot < params {
                Some(FuzzClass::Scalar(ScalarClass::I64))
            } else if env && slot == params {
                Some(FuzzClass::Ref)
            } else {
                None
            }
        })
        .collect();
    let mut body = Body {
        full,
        insts: Vec::new(),
        blocks: Vec::new(),
    };
    for _ in 0..=rng.below(5) {
        segment(&mut body, context, rng);
    }
    finish(&mut body, context, rng);
    Function::new(format!("f{index}"), params, env, slots, body.blocks)
}

/// A random program, and mostly a valid one.
fn generate(rng: &mut Rng) -> Program {
    let count = 1 + rng.below(4);
    let signatures: Vec<(u32, bool)> = (0..count)
        .map(|index| {
            if index == 0 {
                (0, false)
            } else {
                (rng.below32(3), rng.one_in(3))
            }
        })
        .collect();
    let roots: Vec<FuncId> = signatures
        .iter()
        .enumerate()
        .filter(|(_, signature)| **signature == (0, false))
        .map(|(index, _)| FuncId(u32::try_from(index).unwrap_or(u32::MAX)))
        .collect();
    let globals: Vec<FuncId> =
        (0..rng.below(3)).filter_map(|_| rng.pick(&roots)).collect();
    let constants: Vec<Constant> = (0..rng.below(3))
        .map(|index| match rng.below(3) {
            0 => Constant::Str(format!("s{index}")),
            1 => Constant::Bytes(vec![0, 1, 255]),
            _ => Constant::Atom(format!("a{index}")),
        })
        .collect();
    // Half of the programs have an origin table, so their origin ordinals
    // can name entries.
    let origins: Vec<SourceOrigin> = if rng.one_in(2) {
        (0..1 + rng.below(3))
            .map(|index| origin(&format!("src{index}.vib"), index, index + 3))
            .collect()
    } else {
        Vec::new()
    };
    let context = Context {
        signatures,
        constants: u32::try_from(constants.len()).unwrap_or(0),
        origins: u32::try_from(origins.len()).unwrap_or(0),
        globals: u32::try_from(globals.len()).unwrap_or(0),
    };
    let functions = (0..count)
        .map(|index| function(&context, index, rng))
        .collect();
    Program::new(functions, FuncId(0))
        .with_globals(globals)
        .with_constants(constants)
        .with_origins(origins)
}

/// The bounds a mutation draws names from.
#[derive(Clone, Copy)]
struct Bounds {
    slots: u32,
    blocks: u32,
    functions: u32,
    constants: u32,
    globals: u32,
    origins: u32,
}

fn count<T>(items: &[T]) -> u32 {
    u32::try_from(items.len()).unwrap_or(u32::MAX)
}

fn replace_slot(slot: &mut Slot, rng: &mut Rng, b: Bounds) {
    *slot = Slot(rng.wild(b.slots));
}

fn replace_block(block: &mut BlockId, rng: &mut Rng, b: Bounds) {
    *block = BlockId(rng.wild(b.blocks));
}

fn replace_origin(origin: &mut OriginId, rng: &mut Rng, b: Bounds) {
    *origin = OriginId(rng.wild(b.origins));
}

fn replace_callee(callee: &mut Callee, rng: &mut Rng, b: Bounds) {
    *callee = if rng.one_in(2) {
        Callee::Direct(FuncId(rng.wild(b.functions)))
    } else {
        Callee::Indirect(Slot(rng.wild(b.slots)), vibra_exec::OriginId::NONE)
    };
}

/// Changes one element of an operand list, or adds, drops, or repeats one, or
/// repeats one until the frame cannot hold the list.
fn tweak_slots(list: &mut Vec<Slot>, rng: &mut Rng, b: Bounds) {
    match rng.below(5) {
        0 => list.push(Slot(rng.wild(b.slots))),
        1 => {
            list.pop();
        }
        2 => {
            if let Some(first) = list.first().copied() {
                list.push(first);
            }
        }
        3 => {
            if let Some(first) = list.first().copied() {
                while count(list) <= b.slots {
                    list.push(first);
                }
            }
        }
        _ => {
            let at = rng.below(list.len());
            if let Some(slot) = list.get_mut(at) {
                replace_slot(slot, rng, b);
            }
        }
    }
}

fn tweak_inst(inst: &mut Inst, rng: &mut Rng, b: Bounds) {
    let field = rng.below(4);
    match inst {
        Inst::Scalar { dst, class, bits } => match field {
            0 | 1 => replace_slot(dst, rng, b),
            2 => *class = scalar_class(rng),
            _ => *bits = rng.draw(),
        },
        Inst::Constant { dst, constant } => {
            if field < 2 {
                replace_slot(dst, rng, b);
            } else {
                *constant = ConstId(rng.wild(b.constants));
            }
        }
        Inst::Copy { dst, src } | Inst::Move { dst, src } => {
            if field < 2 {
                replace_slot(dst, rng, b);
            } else {
                replace_slot(src, rng, b);
            }
        }
        Inst::Drop { slot } => replace_slot(slot, rng, b),
        Inst::Op { dst, op, args } => match field {
            0 => replace_slot(dst, rng, b),
            1 => *op = scalar_op(rng),
            _ => tweak_slots(args, rng, b),
        },
        Inst::Intrinsic {
            dst,
            intrinsic: kind,
            args,
            origin,
        } => match field {
            0 => replace_slot(dst, rng, b),
            1 => *kind = intrinsic(rng),
            2 => tweak_slots(args, rng, b),
            _ => replace_origin(origin, rng, b),
        },
        Inst::Build {
            dst,
            kind,
            variant,
            cells,
        } => match field {
            0 => replace_slot(dst, rng, b),
            1 => {
                *kind = object_kind(rng);
                *variant = rng.below32(4);
            }
            _ => tweak_slots(cells, rng, b),
        },
        Inst::Cell { dst, object, index } => match field {
            0 => replace_slot(dst, rng, b),
            1 | 2 => replace_slot(object, rng, b),
            _ => *index = rng.wild(4),
        },
        Inst::Variant { dst, object } => {
            if field < 2 {
                replace_slot(dst, rng, b);
            } else {
                replace_slot(object, rng, b);
            }
        }
        Inst::Function {
            dst,
            function,
            captures,
        } => match field {
            0 => replace_slot(dst, rng, b),
            1 => *function = FuncId(rng.wild(b.functions)),
            _ => tweak_slots(captures, rng, b),
        },
        // The enum is open to later instructions; the generator builds none
        // this function does not name.
        _ => {}
    }
}

fn tweak_term(term: &mut Terminator, rng: &mut Rng, b: Bounds) {
    let field = rng.below(5);
    match term {
        Terminator::Jump(target) => replace_block(target, rng, b),
        Terminator::Branch {
            cond,
            then_block,
            else_block,
        } => match field {
            0 | 1 => replace_slot(cond, rng, b),
            2 | 3 => replace_block(then_block, rng, b),
            _ => replace_block(else_block, rng, b),
        },
        Terminator::Switch {
            value,
            targets,
            default,
        } => match field {
            0 => replace_slot(value, rng, b),
            1 => replace_block(default, rng, b),
            2 => targets.push(BlockId(rng.wild(b.blocks))),
            3 => {
                targets.pop();
            }
            _ => {
                let at = rng.below(targets.len());
                if let Some(target) = targets.get_mut(at) {
                    replace_block(target, rng, b);
                }
            }
        },
        Terminator::Call {
            callee,
            args,
            dst,
            resume,
        } => match field {
            0 => replace_callee(callee, rng, b),
            1 => tweak_slots(args, rng, b),
            2 => replace_slot(dst, rng, b),
            _ => replace_block(resume, rng, b),
        },
        Terminator::TailCall { callee, args } => {
            if field < 2 {
                replace_callee(callee, rng, b);
            } else {
                tweak_slots(args, rng, b);
            }
        }
        Terminator::Global {
            global,
            dst,
            resume,
        } => match field {
            0 | 1 => *global = GlobalId(rng.wild(b.globals)),
            2 | 3 => replace_slot(dst, rng, b),
            _ => replace_block(resume, rng, b),
        },
        Terminator::Return { value } => replace_slot(value, rng, b),
        Terminator::Trap { trap, origin } => {
            if field < 2 {
                *trap = match trap {
                    Trap::InvalidCheckedProgram => Trap::InvalidHostValue,
                    Trap::InvalidHostValue => Trap::InvalidCheckedProgram,
                };
            } else {
                replace_origin(origin, rng, b);
            }
        }
        // The enum is open to later terminators; the generator builds none
        // this function does not name.
        _ => {}
    }
}

/// Changes one field of `program`.
fn mutate(program: &mut Program, rng: &mut Rng) {
    let function_count = count(&program.functions);
    let which = rng.below(program.functions.len());
    let b = Bounds {
        slots: program.functions.get(which).map_or(0, |f| f.slots),
        blocks: program.functions.get(which).map_or(0, |f| count(&f.blocks)),
        functions: function_count,
        constants: count(&program.constants),
        globals: count(&program.globals),
        origins: count(&program.origins),
    };
    match rng.below(10) {
        0 => match rng.below(9) {
            7 => {
                let at = rng.below(program.origins.len());
                if let Some(entry) = program.origins.get_mut(at) {
                    let start = rng.below(20);
                    let end = start + rng.below(5);
                    let source = if rng.one_in(2) {
                        entry.source_id().to_owned()
                    } else {
                        format!("other{}.vib", rng.below(3))
                    };
                    *entry = origin(&source, start, end);
                }
            }
            8 => program.origins.push(origin("added.vib", 0, 1)),
            0 => program.entry = FuncId(rng.wild(function_count)),
            1 => program.globals.push(FuncId(rng.wild(function_count))),
            2 => {
                let at = rng.below(program.globals.len());
                if let Some(global) = program.globals.get_mut(at) {
                    *global = FuncId(rng.wild(function_count));
                }
            }
            3 => {
                program.functions.pop();
            }
            4 => {
                program.constants.pop();
            }
            5 => {
                program.origins.pop();
            }
            _ => program.functions.clear(),
        },
        1 => {
            if let Some(function) = program.functions.get_mut(which) {
                match rng.below(6) {
                    0 => function.params = rng.below32(4),
                    1 => function.env = !function.env,
                    2 => function.slots = rng.below32(10),
                    3 => {
                        function.blocks.pop();
                    }
                    4 => function.blocks.clear(),
                    _ => {
                        if let Some(copy) =
                            rng.pick(&(0..function.blocks.len()).collect::<Vec<_>>())
                            && let Some(block) = function.blocks.get(copy).cloned()
                        {
                            function.blocks.push(block);
                        }
                    }
                }
            }
        }
        2 => {
            if let Some(function) = program.functions.get_mut(which) {
                let at = rng.below(function.blocks.len());
                if let Some(block) = function.blocks.get_mut(at) {
                    match rng.below(4) {
                        0 => {
                            let drop = rng.below(block.insts.len());
                            if drop < block.insts.len() {
                                block.insts.remove(drop);
                            }
                        }
                        1 => {
                            let repeat = rng.below(block.insts.len());
                            if let Some(inst) = block.insts.get(repeat).cloned() {
                                block.insts.insert(repeat, inst);
                            }
                        }
                        2 => {
                            let swap = rng.below(block.insts.len());
                            let with = rng.below(block.insts.len());
                            if swap < block.insts.len() && with < block.insts.len() {
                                block.insts.swap(swap, with);
                            }
                        }
                        _ => block.term = Terminator::Jump(BlockId(rng.wild(b.blocks))),
                    }
                }
            }
        }
        3..=6 => {
            if let Some(function) = program.functions.get_mut(which) {
                let at = rng.below(function.blocks.len());
                if let Some(block) = function.blocks.get_mut(at) {
                    let inst = rng.below(block.insts.len());
                    if let Some(inst) = block.insts.get_mut(inst) {
                        tweak_inst(inst, rng, b);
                    }
                }
            }
        }
        _ => {
            if let Some(function) = program.functions.get_mut(which) {
                let at = rng.below(function.blocks.len());
                if let Some(block) = function.blocks.get_mut(at) {
                    tweak_term(&mut block.term, rng, b);
                }
            }
        }
    }
}

fn variant_name(error: &vibra_exec::VerifyError) -> String {
    let text = format!("{:?}", error.kind);
    text.split(['(', ' ']).next().unwrap_or("").to_owned()
}

/// Where each intrinsic instruction over a row with a rule is: its function,
/// block, and instruction index.
fn ruled_sites(program: &Program) -> Vec<(usize, usize, usize)> {
    let mut sites = Vec::new();
    for (f, function) in program.functions.iter().enumerate() {
        for (b, block) in function.blocks.iter().enumerate() {
            for (i, inst) in block.insts.iter().enumerate() {
                if let Inst::Intrinsic { intrinsic, .. } = inst
                    && INTRINSIC_ROWS.contains(intrinsic)
                {
                    sites.push((f, b, i));
                }
            }
        }
    }
    sites
}

/// The rule of the intrinsic instruction under the fuzzer: valid programs that
/// hold a row with a rule, and one field of that instruction changed. The
/// verifier answers every one, and the changes reach every rejection the
/// rule can raise.
#[test]
fn verify_never_panics_on_a_mutated_intrinsic() {
    let mut seeds = Rng(SEED ^ 0x1272);
    let (mut held, mut accepted, mut rejected) = (0_u64, 0_u64, 0_u64);
    let mut kinds = BTreeSet::new();
    for _ in 0..MUTATIONS {
        let seed = seeds.draw();
        let mut rng = Rng(seed);
        let original = generate(&mut rng);
        let sites = ruled_sites(&original);
        if sites.is_empty() || verify(&original).is_err() {
            continue;
        }
        held += 1;
        let (f, b, i) = sites[rng.below(sites.len())];
        let bounds = Bounds {
            slots: original.functions[f].slots,
            blocks: count(&original.functions[f].blocks),
            functions: count(&original.functions),
            constants: count(&original.constants),
            globals: count(&original.globals),
            origins: count(&original.origins),
        };
        let mut mutated = original.clone();
        tweak_inst(
            &mut mutated.functions[f].blocks[b].insts[i],
            &mut rng,
            bounds,
        );
        let verdict = catch_unwind(AssertUnwindSafe(|| verify(&mutated)));
        assert!(
            verdict.is_ok(),
            "verify panicked: seed {seed:#x}\n{mutated}"
        );
        match verdict.unwrap() {
            Ok(()) => accepted += 1,
            Err(error) => {
                rejected += 1;
                if matches!(error.kind, VerifyErrorKind::UnknownIntrinsic(row) if row.is_row())
                {
                    panic!("seed {seed:#x}: a row of the registry was called unknown");
                }
                kinds.insert(variant_name(&error));
            }
        }
    }
    println!(
        "{held} valid programs hold a row with a rule; mutated: {accepted} accepted, {rejected} rejected, kinds: {kinds:?}"
    );
    assert!(
        held * 10 >= MUTATIONS,
        "only {held} of {MUTATIONS} valid programs hold a row with a rule"
    );
    assert!(accepted > 0, "no mutation was accepted");
    let rule = RULES
        .iter()
        .find(|(kind, _)| *kind == InstKind::Intrinsic)
        .map(|(_, rejections)| *rejections)
        .expect("the intrinsic kind has a row of rules");
    for rejection in rule {
        assert!(
            kinds.contains(*rejection),
            "no mutation of the instruction was rejected as {rejection}: {kinds:?}"
        );
    }
}

#[test]
fn verify_never_panics_on_mutated_programs() {
    let mut seeds = Rng(SEED);
    let (mut valid, mut accepted, mut rejected) = (0_u64, 0_u64, 0_u64);
    let mut kinds = BTreeSet::new();
    for _ in 0..MUTATIONS {
        let seed = seeds.draw();
        let mut rng = Rng(seed);
        let original = generate(&mut rng);
        if verify(&original).is_ok() {
            valid += 1;
        }
        let mut mutated = original.clone();
        mutate(&mut mutated, &mut rng);
        let verdict = catch_unwind(AssertUnwindSafe(|| verify(&mutated)));
        assert!(
            verdict.is_ok(),
            "verify panicked: seed {seed:#x}\n{mutated}"
        );
        match verdict.unwrap() {
            Ok(()) => accepted += 1,
            Err(error) => {
                rejected += 1;
                kinds.insert(variant_name(&error));
            }
        }
        // A changed program prints different text.
        if mutated != original {
            assert_ne!(
                mutated.to_string(),
                original.to_string(),
                "seed {seed:#x}: a changed program printed the same text"
            );
        }
    }
    println!(
        "generated {MUTATIONS}: {valid} valid; mutated: {accepted} accepted, {rejected} rejected, {} kinds: {kinds:?}",
        kinds.len()
    );
    assert!(
        valid * 10 >= MUTATIONS * 9,
        "only {valid} of {MUTATIONS} generated programs verify"
    );
    assert!(accepted > 0, "no mutation was accepted");
    assert!(rejected > 0, "no mutation was rejected");
    assert!(
        kinds.len() >= 12,
        "mutations reached only {} kinds of rejection: {kinds:?}",
        kinds.len()
    );
}

/// A random closed or open type of at most `depth` levels.
fn random_type(rng: &mut Rng, depth: usize) -> vibra_ir::Type {
    use vibra_ir::{FnType, IntentType, NamedTypes, Row, Type, TypeId};

    let entity = |rng: &mut Rng| {
        super::types::entity(
            ["app.A", "app.B", "std.io.Io"][rng.below(3)],
            ['0', '1'][rng.below(2)],
        )
    };
    let leaf = depth == 0 || rng.one_in(3);
    if leaf {
        return match rng.below(6) {
            0 => Type::I32,
            1 => Type::U8,
            2 => Type::Any,
            3 => Type::AtomSingleton(format!("a{}", rng.below(3))),
            4 => Type::Binder(rng.below(3)),
            _ => Type::Declared(TypeId::from(entity(rng)), Vec::new()),
        };
    }
    let inner = |rng: &mut Rng| random_type(rng, depth - 1);
    match rng.below(7) {
        0 => Type::list(inner(rng)),
        1 => Type::Tuple((0..rng.below(3)).map(|_| inner(rng)).collect()),
        2 => {
            let fields = (0..1 + rng.below(2))
                .map(|index| (format!("f{index}"), inner(rng)))
                .collect::<Vec<_>>();
            Type::record(fields).unwrap()
        }
        3 => {
            let labels = (0..rng.below(2))
                .map(|index| (format!("l{index}"), inner(rng)))
                .collect::<Vec<_>>();
            Type::function(FnType {
                parameters: (0..rng.below(2)).map(|_| inner(rng)).collect(),
                labels: NamedTypes::new(labels).unwrap(),
                result: inner(rng),
            })
        }
        4 => Type::Intent(Box::new(IntentType {
            result: inner(rng),
            effects: Row::new((0..rng.below(2)).map(|_| entity(rng))).unwrap(),
        })),
        5 => Type::Declared(
            TypeId::from(entity(rng)),
            (0..rng.below(3)).map(|_| inner(rng)).collect(),
        ),
        _ => Type::Interface(
            TypeId::from(entity(rng)),
            (0..rng.below(2)).map(|_| inner(rng)).collect(),
            NamedTypes::new([("Item".to_owned(), inner(rng))]).unwrap(),
        ),
    }
}

/// Changes one field of the type table of `program`.
fn mutate_table(program: &mut Program, rng: &mut Rng) {
    let nodes = count(&program.types);
    let heads = count(&program.type_heads);
    let at = rng.below(program.types.len());
    let head_at = rng.below(program.type_heads.len());
    match rng.below(14) {
        0 => {
            if let Some(node) = program.types.get_mut(at) {
                let which = rng.below(node.components.len());
                if let Some(component) = node.components.get_mut(which) {
                    *component = TypeRef(rng.wild(nodes));
                }
            }
        }
        1 => {
            if let Some(node) = program.types.get_mut(at) {
                node.head = rng.wild(heads);
            }
        }
        2 => {
            if let Some(node) = program.types.get_mut(at) {
                node.form = TypeForm::ALL[rng.below(TypeForm::ALL.len())];
            }
        }
        3 => {
            if let Some(node) = program.types.get_mut(at) {
                node.components.push(TypeRef(rng.wild(nodes)));
            }
        }
        4 => {
            if let Some(node) = program.types.get_mut(at) {
                node.components.pop();
            }
        }
        5 => {
            if let Some(node) = program.types.get(at).cloned() {
                program.types.push(node);
            }
        }
        6 => {
            let with = rng.below(program.types.len());
            if at < program.types.len() && with < program.types.len() {
                program.types.swap(at, with);
            }
        }
        7 => {
            if let Some(head) = program.type_heads.get(head_at).cloned() {
                program.type_heads.push(head);
            }
        }
        8 => {
            program.type_heads.pop();
        }
        9 => {
            if let Some(head) = program.type_heads.get_mut(head_at) {
                *head = match rng.below(3) {
                    0 => TypeHead::Record(vec!["b".to_owned(), "a".to_owned()]),
                    1 => TypeHead::Record(Vec::new()),
                    _ => TypeHead::AtomSingleton("a0".to_owned()),
                };
            }
        }
        10 => program.types.push(TypeNode {
            form: TypeForm::Param,
            head: rng.wild(vibra_exec::MAX_TYPE_PARAMS),
            components: Vec::new(),
        }),
        11 => {
            // A chain of lists over the last node, about as deep as the limit.
            let lists = vibra_exec::MAX_TYPE_DEPTH - 2 + rng.below32(4);
            for _ in 0..lists {
                let below = count(&program.types).saturating_sub(1);
                program.types.push(TypeNode {
                    form: TypeForm::List,
                    head: 0,
                    components: vec![TypeRef(below)],
                });
            }
        }
        12 => {
            program.types.pop();
        }
        _ => {
            if at < program.types.len() {
                program.types.remove(at);
            }
        }
    }
}

/// Rule VT1 under the fuzzer: valid programs with a table the interner
/// built, and one field of the table changed. The verifier answers every one
/// without a panic, a table it accepts resolves at every node, and the
/// changes reach every rejection of the rule.
#[test]
fn verify_never_panics_on_a_mutated_type_table() {
    let mut seeds = Rng(SEED ^ 0x7AB1E);
    let (mut held, mut accepted, mut rejected) = (0_u64, 0_u64, 0_u64);
    let mut kinds = BTreeSet::new();
    for _ in 0..MUTATIONS {
        let seed = seeds.draw();
        let mut rng = Rng(seed);
        let mut interner = TypeInterner::new();
        for _ in 0..1 + rng.below(4) {
            let ty = random_type(&mut rng, 3);
            let id = interner
                .intern(&ty)
                .expect("the type is one of the checked IR");
            let found = resolve_type(
                id,
                |node| interner.nodes().get(node.index()),
                interner.heads(),
            );
            assert_eq!(found, Ok(ty), "seed {seed:#x}");
        }
        let (nodes, heads) = interner.finish();
        let original = generate(&mut rng).with_types(nodes, heads);
        if verify(&original).is_err() {
            continue;
        }
        held += 1;
        let mut mutated = original.clone();
        mutate_table(&mut mutated, &mut rng);
        let verdict = catch_unwind(AssertUnwindSafe(|| verify(&mutated)));
        assert!(
            verdict.is_ok(),
            "verify panicked: seed {seed:#x}\n{mutated}"
        );
        match verdict.unwrap() {
            Ok(()) => {
                accepted += 1;
                for index in 0..count(&mutated.types) {
                    let resolved = catch_unwind(AssertUnwindSafe(|| {
                        mutated.resolve_type(TypeRef(index))
                    }));
                    assert!(
                        matches!(resolved, Ok(Ok(_))),
                        "seed {seed:#x}: node {index} of a verified table does not resolve\n{mutated}"
                    );
                }
            }
            Err(error) => {
                rejected += 1;
                assert_eq!((error.function, error.block), (None, None));
                kinds.insert(variant_name(&error));
            }
        }
        if mutated != original {
            assert_ne!(
                mutated.to_string(),
                original.to_string(),
                "seed {seed:#x}: a changed table printed the same text"
            );
        }
    }
    println!(
        "{held} valid programs hold a table; mutated: {accepted} accepted, {rejected} rejected, kinds: {kinds:?}"
    );
    assert!(
        held * 10 >= MUTATIONS * 9,
        "only {held} of {MUTATIONS} programs with a table verify"
    );
    assert!(accepted > 0, "no mutation was accepted");
    let rule = RULES
        .iter()
        .find(|(kind, _)| *kind == InstKind::Types)
        .map(|(_, rejections)| *rejections)
        .expect("the type table has a row of rules");
    for rejection in rule {
        assert!(
            kinds.contains(*rejection),
            "no mutation of the table was rejected as {rejection}: {kinds:?}"
        );
    }
    assert_eq!(kinds.len(), rule.len(), "{kinds:?}");
}
