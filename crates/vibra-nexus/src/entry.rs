//! The run of a program's entry: an [`Entry`] over any [`Code`].
//!
//! [`Run`] is the one place a native execution starts and ends. It makes the
//! context on the host context it is given, fills the entry's parameters from
//! the bindings of startup, steps the code until the program ends, and maps
//! the end to one of the three endings of [`Entered`]. Whatever executes the
//! blocks (the reference stepper, or generated code through the bridge) is a
//! [`Code`], and nothing here depends on which.
//!
//! The entry's result is `ExitCode`, a wrapper over `U8`, and the entry
//! returns it as any function does: a wrapper object whose one cell is the
//! code. [`Run`] reads the code and releases the wrapper.
//!
//! A [`Root`] is what a harness runs instead: a function without parameters
//! whose result, of any type, is handed back as the cell it is. The system
//! entry is unchanged by it.

use std::convert::Infallible;

use vibra_ir::arena::{class, kind};
use vibra_ir::authority::{Entered, Entry, GrantToken, HostContext};
use vibra_ir::{SourceOrigin, Trap};

use crate::{Cell, Code, Context, Halt, Implementations, Outcome, TypeTable, run};

/// One parameter of a program's entry: the leaf of the launch plan it is
/// bound to, spelled as a binding spells it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryParam {
    /// The leaf.
    pub leaf: String,
    /// For an optional leaf, the variant indices of `some` and `none` in the
    /// checked `Option` the parameter holds, in that order. `None` for a
    /// required leaf, whose parameter is the grant itself.
    pub optional: Option<(u32, u32)>,
}

/// The run of a program's entry.
///
/// A `Run` borrows everything and keeps nothing between calls of
/// [`Entry::enter`]: each call makes a context of its own.
#[derive(Clone, Copy)]
pub struct Run<'c> {
    /// What executes the program's blocks.
    pub code: &'c dyn Code,
    /// The entry function.
    pub entry: u32,
    /// The slots of the entry's frame. The parameters are the first of them,
    /// in order.
    pub slots: u32,
    /// The checkpoints of one call of the dispatcher. A yield changes no
    /// ending, and a quota of zero steps as a quota of one.
    pub quota: u64,
    /// The bytes of values and frames the context admits.
    pub limit: u64,
    /// The module values of the program.
    pub globals: u32,
    /// The entry's parameters, in order.
    pub params: &'c [EntryParam],
    /// The origin table: a trap's origin ordinal `n` names `origins[n - 1]`.
    pub origins: &'c [SourceOrigin],
    /// The type table of the program, installed in the context before the
    /// first step.
    pub types: &'c TypeTable,
    /// The implementation table of the program, installed after the type
    /// table.
    pub implementations: &'c Implementations,
}

impl std::fmt::Debug for Run<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Run")
            .field("entry", &self.entry)
            .field("slots", &self.slots)
            .field("quota", &self.quota)
            .field("limit", &self.limit)
            .field("globals", &self.globals)
            .field("params", &self.params)
            .finish_non_exhaustive()
    }
}

/// Why the entry's frame was not filled.
enum Unfilled {
    /// Startup bound no grant for this leaf.
    Unbound(String),
    /// The context stopped.
    Halt(Halt),
}

impl From<Halt> for Unfilled {
    fn from(halt: Halt) -> Self {
        Self::Halt(halt)
    }
}

impl Run<'_> {
    /// Runs the entry in `ctx`, a fresh context, and answers how it ended.
    /// The context then holds what the run left: its trap record, its
    /// counters, and a result that was no `ExitCode`.
    pub fn enter_in(
        &self,
        ctx: &mut Context<'_>,
        bindings: &[(String, Option<GrantToken>)],
    ) -> Entered {
        self.enter_in_at(ctx, bindings, 1)
    }

    /// Runs in a fresh context after startup has assigned the entry its
    /// ordinal: one more than the startup reads, which is where the ordinals of
    /// a run start. With no startup reads, [`Run::enter_in`] starts at one.
    pub fn enter_in_at(
        &self,
        ctx: &mut Context<'_>,
        bindings: &[(String, Option<GrantToken>)],
        first_invocation: u64,
    ) -> Entered {
        match self
            .execute(ctx, bindings, first_invocation)
            .and_then(|end| self.finish(ctx, end))
        {
            Ok(()) => returned(ctx),
            Err(stopped) => stopped,
        }
    }

    /// Return the dispatch outcome intact so a test root can distinguish
    /// its work limit without adding a process exit code.
    fn execute(
        &self,
        ctx: &mut Context<'_>,
        bindings: &[(String, Option<GrantToken>)],
        first_invocation: u64,
    ) -> Result<Outcome, Entered> {
        Ok(match self.fill(ctx, bindings, first_invocation) {
            Ok(()) => self.dispatch(ctx),
            Err(Unfilled::Unbound(leaf)) => {
                return Err(Entered::Trap {
                    trap: Trap::InvalidHostValue,
                    origin: None,
                    message: format!("startup bound no grant for the leaf `{leaf}`"),
                });
            }
            Err(Unfilled::Halt(Halt::Reductions)) => Outcome::Reductions,
            Err(Unfilled::Halt(Halt::Exhausted)) => Outcome::MemoryExhausted,
            Err(Unfilled::Halt(Halt::Trap)) => Outcome::Trapped(recorded(ctx)),
            Err(Unfilled::Halt(Halt::Failed)) => Outcome::Failed,
        })
    }

    fn finish(&self, ctx: &Context<'_>, outcome: Outcome) -> Result<(), Entered> {
        match outcome {
            Outcome::Completed => Ok(()),
            // Only a test holds an assertion, and the checker admits no test
            // as the entry of a program. A [`Root`] reads the failure itself.
            Outcome::Reductions | Outcome::Failed => Err(Entered::Trap {
                trap: Trap::InvalidCheckedProgram,
                origin: ctx
                    .failure()
                    .and_then(|failure| self.origin(failure.origin)),
                message: "a test-only halt occurred outside the body of a test"
                    .to_owned(),
            }),
            Outcome::Trapped(trap) => Err(Entered::Trap {
                trap: trap.trap,
                origin: self.origin(trap.origin),
                message: format!("the program stopped with `{}`", trap.trap.atom()),
            }),
            // The dispatch loop answers no yield.
            Outcome::MemoryExhausted | Outcome::Yielded => {
                Err(Entered::MemoryExhausted)
            }
        }
    }

    /// Pushes the entry's frame and fills its parameters: the sealed grant of
    /// a bound required leaf, `some` of it for a bound optional leaf, and
    /// `none` for an optional leaf bound to absence.
    fn fill(
        &self,
        ctx: &mut Context<'_>,
        bindings: &[(String, Option<GrantToken>)],
        first_invocation: u64,
    ) -> Result<(), Unfilled> {
        ctx.record_startup_reads(first_invocation)?;
        ctx.set_origins(self.origins)?;
        ctx.set_types(self.types)?;
        ctx.set_implementations(self.implementations);
        ctx.enter(self.entry, self.slots)?;
        for (slot, param) in (0_u32..).zip(self.params) {
            let bound = bindings
                .iter()
                .find(|(leaf, _)| *leaf == param.leaf)
                .map(|(_, token)| *token);
            match (bound, param.optional) {
                (Some(Some(token)), optional) => {
                    let grant = ctx.install_grant(token)?;
                    ctx.set_slot(slot, grant)?;
                    if let Some((some, _)) = optional {
                        ctx.build(slot, kind::VARIANT, some, &[slot])?;
                    }
                }
                (Some(None), Some((_, none))) => {
                    ctx.build(slot, kind::VARIANT, none, &[])?;
                }
                (Some(None), None) | (None, _) => {
                    return Err(Unfilled::Unbound(param.leaf.clone()));
                }
            }
        }
        Ok(())
    }

    /// Calls the dispatcher until the program ends.
    fn dispatch(&self, ctx: &mut Context<'_>) -> Outcome {
        let quota = self.quota.max(1);
        loop {
            match run(ctx, self.code, quota) {
                Outcome::Yielded => {}
                ended => return ended,
            }
        }
    }

    /// The origin an ordinal names, and `None` for ordinal `0`.
    fn origin(&self, ordinal: u32) -> Option<SourceOrigin> {
        let index = usize::try_from(ordinal).ok()?.checked_sub(1)?;
        self.origins.get(index).cloned()
    }
}

/// The trap the context recorded.
fn recorded(ctx: &Context<'_>) -> crate::Trap {
    ctx.trap_record().unwrap_or(crate::Trap {
        trap: Trap::InvalidCheckedProgram,
        origin: 0,
    })
}

/// The code of the `ExitCode` the entry returned: the one cell of a wrapper
/// object, when that cell is a 32-bit-slot scalar of at most 255. `None` for
/// any other result.
fn exit_code(ctx: &mut Context<'_>) -> Option<u8> {
    let wrapper = ctx.result().as_ref()?;
    let store = ctx.store();
    if store.kind(wrapper) != Ok(kind::WRAPPER) || store.len(wrapper) != Ok(1) {
        return None;
    }
    let code = store.cell(wrapper, 0).ok()?;
    if code.class != class::I32 {
        return None;
    }
    u8::try_from(code.bits).ok()
}

/// The ending of a completed run: the code of the `ExitCode` the entry
/// returned, whose wrapper is released, or the defect of an entry that
/// returned anything else, which stays the context's result.
fn returned(ctx: &mut Context<'_>) -> Entered {
    let defect = || Entered::Trap {
        trap: Trap::InvalidCheckedProgram,
        origin: None,
        message: "the entry returned a value that is no `ExitCode`".to_owned(),
    };
    let Some(code) = exit_code(ctx) else {
        return defect();
    };
    let wrapper = ctx.take_result();
    match ctx.store().drop_cell(wrapper) {
        Ok(()) => Entered::Returned(code),
        Err(_) => defect(),
    }
}

/// A root of a harness: a function without parameters whose result is handed
/// to whoever ran it, at whatever type it has.
///
/// It is beside [`Run`] and no part of it: the entry of a program keeps
/// `ExitCode` as its only result, and a root is never entered through
/// [`Entry`]. The two share the frame, the dispatch loop, the origin table and
/// the endings of a run that did not complete.
#[derive(Clone, Copy)]
pub struct Root<'c> {
    /// What executes the program's blocks.
    pub code: &'c dyn Code,
    /// The root function, which takes no parameter.
    pub function: u32,
    /// The slots of its frame.
    pub slots: u32,
    /// The checkpoints of one call of the dispatcher, as for [`Run::quota`].
    pub quota: u64,
    /// The module values of the program.
    pub globals: u32,
    /// The origin table, as for [`Run::origins`].
    pub origins: &'c [SourceOrigin],
    /// The type table, as for [`Run::types`].
    pub types: &'c TypeTable,
    /// The implementation table, as for [`Run::implementations`].
    pub implementations: &'c Implementations,
}

impl std::fmt::Debug for Root<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Root")
            .field("function", &self.function)
            .field("slots", &self.slots)
            .field("quota", &self.quota)
            .field("globals", &self.globals)
            .finish_non_exhaustive()
    }
}

/// The four endings of a [`Root`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rooted {
    /// A directory fixture conflicted at this await.
    Invalid(SourceOrigin),
    /// The root returned this cell, which its caller now owns: it reads the
    /// value in the store of the context and then drops the cell there.
    Returned(Cell),
    /// An assertion did not hold, which ends the root of a test: the row, the
    /// origin of its call, and the trees of the two operands of `assert.equal`,
    /// expected first.
    Failed {
        /// The assertion row.
        row: vibra_ir::external::CompilerIntrinsic,
        /// Where the assertion was called, when known.
        origin: Option<SourceOrigin>,
        /// The operands of `assert.equal`; `None` for the other two rows.
        operands: Option<(crate::tree::Tree, crate::tree::Tree)>,
    },
    /// A trap.
    Trap {
        /// The trap.
        trap: Trap,
        /// The failing operation, when known.
        origin: Option<SourceOrigin>,
        /// What the run found, for a person.
        message: String,
    },
    /// Memory exhaustion, a host event.
    MemoryExhausted,
    /// This test reached the reduction limit.
    Reductions,
}

impl Root<'_> {
    /// Runs the root in `ctx`, a fresh context of [`Root::globals`] module
    /// values, as the invocation one.
    ///
    /// Whatever the ending, the context then holds no frame: a run that
    /// stopped releases the frames it left, so that
    /// [`Context::live_size`] is [`Context::retained`] once the caller has
    /// dropped a returned cell.
    pub fn enter_in(&self, ctx: &mut Context<'_>) -> Rooted {
        let run = Run {
            code: self.code,
            entry: self.function,
            slots: self.slots,
            quota: self.quota,
            // The limit is the context's, which the caller made.
            limit: 0,
            globals: self.globals,
            params: &[],
            origins: self.origins,
            types: self.types,
            implementations: self.implementations,
        };
        let outcome = run.execute(ctx, &[], 1);
        if matches!(outcome, Ok(Outcome::Reductions)) {
            return match ctx.unwind() {
                Ok(()) => Rooted::Reductions,
                Err(_) => unwind_defect(),
            };
        }
        let stopped = match outcome.and_then(|end| run.finish(ctx, end)) {
            Ok(()) => return Rooted::Returned(ctx.take_result()),
            Err(stopped) => stopped,
        };
        let unwound = ctx.unwind();
        if let Some(origin) = ctx.fixture_conflict().and_then(|id| run.origin(id))
            && unwound.is_ok()
        {
            return Rooted::Invalid(origin);
        }
        // A failure halts at once, so a recorded one is what stopped the root.
        if let (Some(failure), Ok(())) = (ctx.failure().cloned(), &unwound) {
            return Rooted::Failed {
                row: failure.row,
                origin: run.origin(failure.origin),
                operands: failure.operands,
            };
        }
        match (stopped, unwound) {
            (
                Entered::Trap {
                    trap,
                    origin,
                    message,
                },
                _,
            ) => Rooted::Trap {
                trap,
                origin,
                message,
            },
            (Entered::MemoryExhausted, Ok(())) => Rooted::MemoryExhausted,
            // A run that did not complete answers no code, and releasing a
            // frame reserves nothing.
            (Entered::MemoryExhausted | Entered::Returned(_), _) => unwind_defect(),
        }
    }
}

fn unwind_defect() -> Rooted {
    Rooted::Trap {
        trap: Trap::InvalidCheckedProgram,
        origin: None,
        message: "the frames of a root that stopped were not released".to_owned(),
    }
}

impl Entry for Run<'_> {
    type Other = Infallible;

    fn enter(
        &mut self,
        bindings: &[(String, Option<GrantToken>)],
        first_invocation: u64,
        host: &mut dyn HostContext,
    ) -> Result<Entered, Self::Other> {
        let globals = usize::try_from(self.globals).unwrap_or(usize::MAX);
        let mut ctx = Context::new(self.limit, globals, host);
        Ok(self.enter_in_at(&mut ctx, bindings, first_invocation))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::indexing_slicing, clippy::unwrap_used)]

    use vibra_ir::Value;
    use vibra_ir::authority::{
        HostCompletion, HostFault, HostRequest, Issued, NarrowRequest, Narrowed,
        Receipt,
    };
    use vibra_ir::external::host::TestWorldOp;

    use super::*;
    use crate::tree::{NODE_LIMIT, Node, walk};
    use crate::{Step, UNBOUNDED};
    use vibra_ir::external::CompilerIntrinsic;

    /// A host that grants nothing and counts what it is asked.
    #[derive(Default)]
    struct Refusing {
        requests: u32,
    }

    impl Refusing {
        fn fault<T>(&mut self) -> Result<T, HostFault> {
            self.requests += 1;
            Err(HostFault::InvalidHostValue("a run has no host".to_owned()))
        }
    }

    impl HostContext for Refusing {
        fn host(&mut self, _: HostRequest<'_>) -> Result<HostCompletion, HostFault> {
            self.fault()
        }

        fn commit(&mut self, _: Receipt) -> Result<(), HostFault> {
            self.fault()
        }

        fn narrow(&mut self, _: NarrowRequest<'_>) -> Result<Narrowed, HostFault> {
            self.fault()
        }

        fn test_world(
            &mut self,
            _: TestWorldOp,
            _: GrantToken,
            _: &[Value],
            _: u64,
        ) -> Result<Issued, HostFault> {
            self.fault()
        }
    }

    const LIMIT: u64 = 1024 * 1024;

    /// A token whose every byte is `0xA5` or `0x5A`, so that its bytes are
    /// found in a store that holds them.
    const TOKEN: GrantToken =
        GrantToken::new(0xA5A5_A5A5_A5A5_A5A5, 0x5A5A_5A5A, 0xA55A_A55A);

    /// Code written by hand, with no execution IR: one step that leaves the
    /// entry's frame with what `end` answers.
    struct Hand<F: Fn(&mut Context<'_>) -> Result<u32, Halt>> {
        end: F,
    }

    impl<F: Fn(&mut Context<'_>) -> Result<u32, Halt>> Code for Hand<F> {
        fn step(&self, ctx: &mut Context<'_>) -> Step {
            let done = (self.end)(ctx).and_then(|slot| ctx.ret(slot));
            match done {
                Ok(true) => Step::Done,
                Ok(false) => Step::Continue,
                Err(Halt::Trap) => Step::Trap,
                Err(Halt::Exhausted) => Step::Exhausted,
                Err(Halt::Reductions) => Step::Reductions,
                Err(Halt::Failed) => Step::Failed,
            }
        }
    }

    fn run_of<'c>(code: &'c dyn Code, params: &'c [EntryParam]) -> Run<'c> {
        Run {
            code,
            entry: 0,
            slots: 4,
            quota: UNBOUNDED,
            limit: LIMIT,
            globals: 0,
            params,
            origins: &[],
            types: TypeTable::empty(),
            implementations: Implementations::empty(),
        }
    }

    fn required(leaf: &str) -> EntryParam {
        EntryParam {
            leaf: leaf.to_owned(),
            optional: None,
        }
    }

    /// Builds in slot 2 the `ExitCode` of `code`: a wrapper of one `U8`.
    fn exit_code_of(ctx: &mut Context<'_>, code: u64) -> Result<u32, Halt> {
        ctx.scalar(1, class::I32, code)?;
        ctx.build(2, kind::WRAPPER, 0, &[1])?;
        Ok(2)
    }

    /// The ending of an entry with no parameter whose one step is `end`, and
    /// the bytes the run left live.
    fn ending(end: impl Fn(&mut Context<'_>) -> Result<u32, Halt>) -> (Entered, u64) {
        let code = Hand { end };
        let run = run_of(&code, &[]);
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        let entered = run.enter_in(&mut ctx, &[]);
        (entered, ctx.live_size())
    }

    /// The trap and the origin of an ending that is a trap.
    fn trap_of(entered: &Entered) -> Option<(Trap, Option<SourceOrigin>)> {
        match entered {
            Entered::Trap { trap, origin, .. } => Some((*trap, origin.clone())),
            _ => None,
        }
    }

    /// What `body` answers in a context whose one frame holds the grant of
    /// [`TOKEN`] in slot 0, and the trap the context recorded.
    fn with_grant<T>(
        body: impl FnOnce(&mut Context<'_>) -> T,
    ) -> (T, Option<crate::Trap>) {
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        ctx.enter(0, 4).unwrap();
        let grant = ctx.install_grant(TOKEN).unwrap();
        ctx.set_slot(0, grant).unwrap();
        let answer = body(&mut ctx);
        (answer, ctx.trap_record())
    }

    const fn recorded(trap: Trap) -> Option<crate::Trap> {
        Some(crate::Trap { trap, origin: 0 })
    }

    /// The context of a run holds the run's type table before the first
    /// step, and a root's does too.
    #[test]
    fn the_type_table_is_installed_before_the_first_step() {
        use std::cell::Cell as Seen;

        use crate::types::{TypeNode, form};

        let node = |form, first, count| TypeNode {
            form,
            head: 0,
            first,
            count,
        };
        let nodes = vec![node(form::I32, 0, 0), node(form::LIST, 0, 1)];
        let table = TypeTable::new(nodes, vec![0]).unwrap();
        let steps = Seen::new(0_u32);
        let code = Hand {
            end: |ctx: &mut Context<'_>| {
                assert_eq!(ctx.types(), &table, "at step {}", steps.get());
                steps.set(steps.get() + 1);
                exit_code_of(ctx, 0)
            },
        };
        let mut run = run_of(&code, &[]);
        run.types = &table;
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        assert!(ctx.types().is_empty(), "a new context holds no type");
        assert_eq!(run.enter_in(&mut ctx, &[]), Entered::Returned(0));
        assert_eq!(steps.get(), 1);
        assert_eq!(ctx.types(), &table);
    }

    /// The table of `I32`, `List(I32)`, a parameter and a list of it.
    fn descriptor_table() -> TypeTable {
        use crate::types::form;
        let node = |form, first, count| crate::TypeNode {
            form,
            head: 0,
            first,
            count,
        };
        TypeTable::new(
            vec![
                node(form::I32, 0, 0),
                node(form::LIST, 0, 1),
                node(form::PARAM, 1, 0),
                node(form::LIST, 1, 1),
            ],
            vec![0, 2],
        )
        .unwrap()
    }

    #[test]
    fn a_descriptor_names_a_closed_node_and_is_a_scalar_for_every_transfer() {
        let table = descriptor_table();
        assert!(table.is_closed(0) && table.is_closed(1));
        assert!(!table.is_closed(2) && !table.is_closed(3) && !table.is_closed(4));
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        ctx.set_types(&table).unwrap();
        ctx.enter(0, 4).unwrap();
        let frames = ctx.live_size();
        ctx.type_descriptor(0, 1).unwrap();
        let descriptor = ctx.slot(0).unwrap();
        assert_eq!((descriptor.class, descriptor.bits), (class::TYPE, 1));
        assert_eq!(descriptor.as_type(), Some(1));
        assert_eq!(descriptor.as_ref(), None);
        // It copies, moves and drops as a scalar: nothing is counted.
        ctx.copy(1, 0).unwrap();
        ctx.move_slot(2, 1).unwrap();
        assert_eq!(ctx.slot(1), Ok(Cell::EMPTY));
        assert_eq!(ctx.slot(2), Ok(descriptor));
        ctx.drop_slot(2).unwrap();
        assert_eq!(ctx.live_size(), frames);
        // An object holds one in a cell and reads it back.
        ctx.copy(1, 0).unwrap();
        ctx.build(2, kind::TUPLE, 0, &[1]).unwrap();
        ctx.cell(3, 2, 0).unwrap();
        assert_eq!(ctx.slot(3), Ok(descriptor));
        ctx.drop_slot(3).unwrap();
        ctx.drop_slot(2).unwrap();
        assert_eq!(ctx.live_size(), frames);
        assert_eq!(ctx.ret(0), Ok(true));
        assert_eq!(ctx.result(), descriptor);
        assert_eq!(ctx.live_size(), 0);
        assert_eq!(ctx.trap_record(), None);
    }

    #[test]
    fn a_descriptor_past_the_table_or_of_an_open_node_is_the_defect_trap() {
        let defect = recorded(Trap::InvalidCheckedProgram);
        // Past the table, a parameter, a node that reaches one, and any
        // index of a context without a table.
        for (table, index) in [
            (Some(descriptor_table()), 4),
            (Some(descriptor_table()), u32::MAX),
            (Some(descriptor_table()), 2),
            (Some(descriptor_table()), 3),
            (None, 0),
        ] {
            let mut host = Refusing::default();
            let mut ctx = Context::new(LIMIT, 0, &mut host);
            if let Some(table) = &table {
                ctx.set_types(table).unwrap();
            }
            ctx.enter(0, 1).unwrap();
            assert_eq!(ctx.type_descriptor(0, index), Err(Halt::Trap), "{index}");
            assert_eq!(ctx.trap_record(), defect);
            assert_eq!(ctx.slot(0), Ok(Cell::EMPTY), "nothing was written");
        }
    }

    /// `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Interface values": an
    /// interface value is the held value and the descriptor of its type. It
    /// takes both cells, reads them back, compares by both, and releases the
    /// held value with itself.
    #[test]
    fn an_interface_value_holds_a_value_and_the_descriptor_of_its_type() {
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        ctx.set_types(&descriptor_table()).unwrap();
        ctx.enter(0, 6).unwrap();
        let frames = ctx.live_size();
        let pack = |ctx: &mut Context<'_>, dst: u32, text: &str, ty: u32| {
            ctx.constant_text(4, kind::STR, text)?;
            ctx.type_descriptor(5, ty)?;
            ctx.build(dst, kind::INTERFACE, 0, &[4, 5])
        };
        pack(&mut ctx, 0, "held", 0).unwrap();
        assert_eq!(ctx.slot(4), Ok(Cell::EMPTY), "the held value was taken");
        assert_eq!(ctx.slot(5), Ok(Cell::EMPTY), "the descriptor was taken");
        let value = ctx.slot(0).unwrap().as_ref().unwrap();
        assert_eq!(ctx.store().kind(value), Ok(kind::INTERFACE));
        assert_eq!(ctx.store().len(value), Ok(2));
        ctx.cell(1, 0, 1).unwrap();
        assert_eq!(ctx.slot(1).unwrap().as_type(), Some(0));
        ctx.drop_slot(1).unwrap();
        let packed = ctx.slot(0).unwrap();
        let tree = walk(ctx.store(), packed, NODE_LIMIT).unwrap();
        assert_eq!(
            tree.nodes(),
            [
                Node::Object {
                    kind: kind::INTERFACE,
                    variant: 0,
                    cells: 1..3
                },
                Node::Text {
                    kind: kind::STR,
                    text: "held".to_owned()
                },
                Node::Type { index: 0 },
            ]
        );

        // Guide 12, the fourth acceptance line: `assert.equal` holds for two
        // interface values of one held type that hold equal values, and fails
        // for equal held values of two types and for two values of one type.
        let equal = CompilerIntrinsic::AssertEqual;
        pack(&mut ctx, 1, "held", 0).unwrap();
        assert_eq!(ctx.intrinsic(equal, &[0, 1], 3, 0), Ok(()));
        ctx.drop_slot(3).unwrap();
        ctx.drop_slot(1).unwrap();
        for (text, ty) in [("held", 1), ("other", 0)] {
            pack(&mut ctx, 1, text, ty).unwrap();
            assert_eq!(
                ctx.intrinsic(equal, &[0, 1], 3, 7),
                Err(Halt::Failed),
                "{text} at {ty}"
            );
            let failure = ctx.failure().expect("a failure");
            assert_eq!((failure.row, failure.origin), (equal, 7));
            let (expected, actual) = failure.operands.clone().expect("two trees");
            assert_eq!(expected, tree);
            assert_ne!(actual, tree);
            ctx.drop_slot(1).unwrap();
        }
        ctx.drop_slot(0).unwrap();
        assert_eq!(ctx.live_size(), frames, "the held value went with it");
    }

    /// A forged pairing is the defect trap, and takes nothing from the frame:
    /// one cell, three, a scalar or a reference second, and the two cells in
    /// the other order.
    #[test]
    fn a_forged_interface_value_is_the_defect_trap_and_takes_nothing() {
        for forged in [&[0][..], &[1], &[], &[0, 1, 1], &[0, 2], &[0, 3], &[1, 0]] {
            let mut host = Refusing::default();
            let mut ctx = Context::new(LIMIT, 0, &mut host);
            ctx.set_types(&descriptor_table()).unwrap();
            ctx.enter(0, 5).unwrap();
            ctx.scalar(0, class::I32, 200).unwrap();
            ctx.type_descriptor(1, 0).unwrap();
            ctx.scalar(2, class::I32, 9).unwrap();
            ctx.constant_text(3, kind::STR, "no type").unwrap();
            let live = ctx.live_size();
            assert_eq!(
                ctx.build(4, kind::INTERFACE, 0, forged),
                Err(Halt::Trap),
                "{forged:?}"
            );
            assert_eq!(ctx.trap_record(), recorded(Trap::InvalidCheckedProgram));
            assert_eq!(ctx.slot(4), Ok(Cell::EMPTY), "nothing was written");
            assert_eq!(ctx.live_size(), live, "nothing was allocated or dropped");
            for slot in 0..4 {
                assert_ne!(ctx.slot(slot), Ok(Cell::EMPTY), "{forged:?}: {slot}");
            }
        }
    }

    #[test]
    fn a_scalar_is_of_a_scalar_class_and_never_a_descriptor_or_a_reference() {
        for refused in [class::TYPE, class::REF, 6, u8::MAX] {
            let mut host = Refusing::default();
            let mut ctx = Context::new(LIMIT, 0, &mut host);
            ctx.set_types(&descriptor_table()).unwrap();
            ctx.enter(0, 1).unwrap();
            assert_eq!(ctx.scalar(0, refused, 0), Err(Halt::Trap), "{refused}");
            assert_eq!(ctx.trap_record(), recorded(Trap::InvalidCheckedProgram));
            assert_eq!(ctx.slot(0), Ok(Cell::EMPTY));
        }
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        ctx.enter(0, 1).unwrap();
        for accepted in [class::I32, class::I64, class::F32, class::F64] {
            ctx.scalar(0, accepted, 3).unwrap();
            ctx.drop_slot(0).unwrap();
        }
    }

    /// The table of `I32` (0), `List(I32)` (1), parameter 0 (2), a list of it
    /// (3), a list of that (4), parameter 1 (5) and the pair of the two
    /// parameters (6).
    fn open_table() -> TypeTable {
        use crate::types::form;
        let node = |form, head, first, count| crate::TypeNode {
            form,
            head,
            first,
            count,
        };
        TypeTable::new(
            vec![
                node(form::I32, 0, 0, 0),
                node(form::LIST, 0, 0, 1),
                node(form::PARAM, 0, 1, 0),
                node(form::LIST, 0, 1, 1),
                node(form::LIST, 0, 2, 1),
                node(form::PARAM, 1, 3, 0),
                node(form::TUPLE, 2, 3, 2),
            ],
            vec![0, 2, 3, 2, 5],
        )
        .unwrap()
    }

    /// The design's vectors for instantiation: `List` of parameter 0 at
    /// `I32` is the program's `List(I32)`; at a type the program does not
    /// hold it is a new index, and the same index the second time; a closed
    /// node is itself with no operand.
    #[test]
    fn an_instantiation_is_the_node_the_table_holds_or_one_new_index() {
        use crate::types::{form, interned_bytes};
        let table = open_table();
        assert_eq!(table.program_len(), 7);
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        ctx.set_types(&table).unwrap();
        ctx.enter(0, 6).unwrap();
        let frames = ctx.live_size();
        ctx.type_descriptor(0, 0).unwrap();
        ctx.type_descriptor(1, 1).unwrap();

        // `List(param 0)` at `I32`: the program's node, and nothing interned.
        ctx.instantiate(2, 3, &[0]).unwrap();
        assert_eq!(ctx.slot(2).unwrap().as_type(), Some(1));
        assert_eq!(ctx.take_charge(), 4, "the four nodes up to the list");
        assert_eq!(ctx.stats().type_bytes, 0);
        assert_eq!(ctx.types(), &table);
        ctx.drop_slot(2).unwrap();

        // At `List(I32)`, which the program holds no list of: a new index.
        ctx.instantiate(2, 3, &[1]).unwrap();
        assert_eq!(ctx.slot(2).unwrap().as_type(), Some(7));
        let one = interned_bytes(1);
        assert_eq!(one, 20);
        assert_eq!(ctx.stats().type_bytes, one);
        assert_eq!(ctx.live_size(), frames + one);
        assert_eq!(ctx.types().len(), 8);
        assert_eq!(ctx.types().program_len(), 7);
        assert!(ctx.types().is_closed(7));
        assert_eq!(ctx.types().node(7).map(|node| node.form), Some(form::LIST));
        assert_eq!(ctx.types().components(7), [1]);
        assert_eq!(ctx.types().depth(7), Some(3));

        // The second time, and through the node that holds it: one index.
        ctx.instantiate(3, 3, &[1]).unwrap();
        assert_eq!(ctx.slot(3), ctx.slot(2));
        ctx.instantiate(4, 4, &[0]).unwrap();
        assert_eq!(ctx.slot(4), ctx.slot(2), "`List(List(param 0))` at `I32`");
        assert_eq!(ctx.stats().type_bytes, one);
        assert_eq!(ctx.types().len(), 8);

        // A descriptor of an interned node is an operand as any other.
        ctx.drop_slot(4).unwrap();
        ctx.instantiate(4, 6, &[2, 0]).unwrap();
        assert_eq!(ctx.slot(4).unwrap().as_type(), Some(8));
        assert_eq!(ctx.types().components(8), [7, 0]);
        assert_eq!(ctx.stats().type_bytes, one + interned_bytes(2));

        // A closed node is itself with no operand, and a parameter is its
        // argument.
        ctx.instantiate(5, 1, &[]).unwrap();
        assert_eq!(ctx.slot(5).unwrap().as_type(), Some(1));
        ctx.drop_slot(5).unwrap();
        ctx.instantiate(5, 5, &[0, 4]).unwrap();
        assert_eq!(ctx.slot(5), ctx.slot(4));
        assert_eq!(ctx.types().len(), 9);

        // The operands were borrowed, and the nodes outlive every slot.
        assert_eq!(ctx.slot(0).unwrap().as_type(), Some(0));
        assert_eq!(ctx.slot(1).unwrap().as_type(), Some(1));
        let rows = ctx.types().reached([8]);
        assert_eq!(rows.iter().map(|row| row.index).collect::<Vec<_>>(), [7, 8]);
        assert_eq!(rows[1].components, [7, 0]);
        assert_eq!((rows[1].form, rows[1].head), (form::TUPLE, 2));
        assert_eq!(ctx.types().reached([7])[0].index, 7);
        assert!(ctx.types().reached([0, 1, 99]).is_empty());
        for slot in 0..5 {
            ctx.drop_slot(slot).unwrap();
        }
        assert_eq!(ctx.ret(5), Ok(true));
        assert_eq!(ctx.live_size(), ctx.stats().type_bytes);
        assert_eq!(ctx.retained(), Ok(0));
        assert_eq!(ctx.trap_record(), None);
    }

    /// A limit one node short gives the host event, and the frame is intact.
    #[test]
    fn an_instantiation_one_node_short_of_the_limit_is_the_host_event() {
        use crate::types::interned_bytes;
        let table = open_table();
        let frame = {
            let mut host = Refusing::default();
            let mut ctx = Context::new(LIMIT, 0, &mut host);
            ctx.enter(0, 3).unwrap();
            ctx.live_size()
        };
        let node = interned_bytes(1);
        // `List(List(param 0))` at `List(I32)` interns two nodes.
        for (limit, admitted) in [
            (frame + 2 * node, true),
            (frame + 2 * node - 1, false),
            (frame + node, false),
            (frame + node - 1, false),
            (frame, false),
        ] {
            let mut host = Refusing::default();
            let mut ctx = Context::new(limit, 0, &mut host);
            ctx.set_types(&table).unwrap();
            ctx.enter(0, 3).unwrap();
            ctx.type_descriptor(0, 1).unwrap();
            let done = ctx.instantiate(1, 4, &[0]);
            if admitted {
                assert_eq!(done, Ok(()));
                assert_eq!(ctx.slot(1).unwrap().as_type(), Some(8));
                assert_eq!(ctx.stats().type_bytes, 2 * node);
                continue;
            }
            assert_eq!(done, Err(Halt::Exhausted), "limit {limit}");
            assert_eq!(ctx.trap_record(), None);
            assert_eq!(ctx.slot(1), Ok(Cell::EMPTY), "nothing was written");
            assert_eq!(ctx.slot(0).unwrap().as_type(), Some(1));
            // What was interned before the limit stays, and is counted.
            let kept = ctx.stats().type_bytes;
            assert_eq!(ctx.live_size(), frame + kept, "limit {limit}");
            assert!(kept == 0 || kept == node, "limit {limit}");
            assert_eq!(kept == node, limit >= frame + node, "limit {limit}");
        }
    }

    #[test]
    fn an_instantiation_no_verified_program_has_is_the_defect_trap() {
        let defect = recorded(Trap::InvalidCheckedProgram);
        type Attempt = fn(&mut Context<'_>) -> Result<(), Halt>;
        let attempts: [(&str, Attempt); 7] = [
            ("a node past the table", |ctx| ctx.instantiate(2, 7, &[0])),
            ("no operand for position 0", |ctx| {
                ctx.instantiate(2, 3, &[])
            }),
            ("no operand for position 1", |ctx| {
                ctx.instantiate(2, 6, &[0])
            }),
            ("a scalar operand", |ctx| ctx.instantiate(2, 3, &[1])),
            ("an empty operand", |ctx| ctx.instantiate(2, 3, &[3])),
            ("an operand outside the frame", |ctx| {
                ctx.instantiate(2, 3, &[9])
            }),
            ("a destination outside the frame", |ctx| {
                ctx.instantiate(9, 3, &[0])
            }),
        ];
        for (name, attempt) in attempts {
            let mut host = Refusing::default();
            let mut ctx = Context::new(LIMIT, 0, &mut host);
            ctx.set_types(&open_table()).unwrap();
            ctx.enter(0, 4).unwrap();
            ctx.type_descriptor(0, 0).unwrap();
            ctx.scalar(1, class::I32, 0).unwrap();
            assert_eq!(attempt(&mut ctx), Err(Halt::Trap), "{name}");
            assert_eq!(ctx.trap_record(), defect, "{name}");
            assert_eq!(ctx.slot(2), Ok(Cell::EMPTY), "{name}");
            assert_eq!(ctx.stats().type_bytes, 0, "{name}");
            assert_eq!(ctx.types().len(), 7, "{name}");
        }
    }

    #[test]
    fn atk_native_plan_immutable() {
        use crate::StoreError;
        use vibra_ir::arena::STRIDE_CELLS;

        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        ctx.enter(0, 4).unwrap();
        // Both a scalar and a reference. Only the plan owns the text
        // between awaits, so a shallow copy into a frame loses it.
        ctx.scalar(0, class::I32, 17).unwrap();
        ctx.constant_text(1, kind::STR, "kept").unwrap();
        let text = ctx.slot(1).unwrap();
        ctx.plan(2, 1, 2, &[0, 1]).unwrap();
        let plan = ctx.slot(2).unwrap().as_ref().unwrap();
        assert_eq!(ctx.store().kind(plan), Ok(kind::PLAN));
        assert_eq!(
            ctx.store().alloc(kind::PLAN, STRIDE_CELLS, 0, 0),
            Err(StoreError::Fault)
        );
        assert_eq!(
            ctx.store().set_cell(plan, 0, Cell::i64(7)),
            Err(StoreError::Fault)
        );
        let bytes = ctx.store().arena_bytes().to_vec();
        for ordinal in [2, 3] {
            ctx.await_plan(2, 9, 3, 4).unwrap();
            assert_eq!(ctx.function(), Ok(1));
            assert_eq!(
                ctx.invocation(),
                Ok(crate::Invocation {
                    ordinal,
                    parent: Some(1),
                    origin: 9,
                })
            );
            assert_eq!(ctx.slot(0), Ok(Cell::i32(17)));
            assert_eq!(ctx.slot(1), Ok(text));
            assert_eq!(
                ctx.store().text(text.as_ref().unwrap()).as_deref(),
                Ok("kept")
            );
            assert_eq!(ctx.ret(0), Ok(false));
            assert_eq!(ctx.resume(), Ok(4));
            assert_eq!(ctx.slot(3), Ok(Cell::i32(17)));
            ctx.drop_slot(3).unwrap();
            assert_eq!(ctx.store().arena_bytes(), bytes);
        }
        ctx.drop_slot(2).unwrap();
        assert_eq!(ctx.ret(0), Ok(true));
        assert_eq!(ctx.live_size(), 0);
    }

    #[test]
    fn stored_plan_aliases_release_independently_of_their_results() {
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        ctx.enter(0, 5).unwrap();
        let baseline = ctx.live_size();
        ctx.constant_text(0, kind::STR, "kept").unwrap();
        let text = ctx.slot(0).unwrap();
        ctx.plan(1, 1, 2, &[0]).unwrap();
        ctx.copy(2, 1).unwrap();
        for (alias, dst) in [(1, 3), (2, 4)] {
            ctx.await_plan(alias, 9, dst, 4).unwrap();
            assert_eq!(ctx.slot(0), Ok(text));
            ctx.build(1, kind::TUPLE, 0, &[0]).unwrap();
            assert_eq!(ctx.ret(1), Ok(false));
            ctx.drop_slot(alias).unwrap();
        }
        let first = ctx.slot(3).unwrap().as_ref().unwrap();
        let second = ctx.slot(4).unwrap().as_ref().unwrap();
        assert_ne!(first, second);
        ctx.drop_slot(3).unwrap();
        assert_eq!(ctx.store().cell(second, 0), Ok(text));
        assert_eq!(
            ctx.store().text(text.as_ref().unwrap()).as_deref(),
            Ok("kept")
        );
        ctx.drop_slot(4).unwrap();
        assert_eq!(ctx.live_size(), baseline);
        assert_eq!(ctx.ret(0), Ok(true));
        assert_eq!(ctx.live_size(), 0);
    }

    #[test]
    fn a_non_plan_traps_at_the_await_without_changing_the_frame() {
        for tail in [false, true] {
            let mut host = Refusing::default();
            let mut ctx = Context::new(LIMIT, 0, &mut host);
            ctx.enter(0, 2).unwrap();
            ctx.build(0, kind::TUPLE, 0, &[]).unwrap();
            let bytes = ctx.store().arena_bytes().to_vec();
            let answer = if tail {
                ctx.tail_await(0, 7)
            } else {
                ctx.await_plan(0, 7, 1, 2)
            };
            assert_eq!(answer, Err(Halt::Trap));
            assert_eq!(
                ctx.trap_record(),
                Some(crate::Trap {
                    trap: Trap::InvalidCheckedProgram,
                    origin: 7
                })
            );
            assert_eq!(ctx.depth(), 1);
            assert_eq!(ctx.resume(), Ok(0));
            assert_eq!(ctx.store().arena_bytes(), bytes);
        }
    }

    #[test]
    fn a_tail_await_keeps_captured_references_after_releasing_the_plan() {
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        ctx.enter(0, 2).unwrap();
        let grant = ctx.install_grant(TOKEN).unwrap();
        ctx.set_slot(0, grant).unwrap();
        ctx.plan(1, 2, 1, &[0]).unwrap();
        ctx.tail_await(1, 8).unwrap();
        let kept = ctx.slot(0).unwrap();
        assert_eq!(ctx.token_of(kept), Ok(TOKEN));
        ctx.drop_slot(0).unwrap();
        assert_eq!(ctx.ret(0), Ok(true));
        assert_eq!(ctx.live_size(), 0);
        assert_eq!(ctx.stats().max_depth, 1);
    }

    #[test]
    fn ordinary_transfers_inherit_the_await_including_its_origin() {
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        ctx.record_startup_reads(5).unwrap();
        assert_eq!(ctx.last_invocation(), 4);
        ctx.enter(0, 2).unwrap();
        ctx.plan(0, 1, 3, &[]).unwrap();
        ctx.await_plan(0, 12, 1, 3).unwrap();
        let invocation = crate::Invocation {
            ordinal: 6,
            parent: Some(5),
            origin: 12,
        };
        assert_eq!(ctx.invocation(), Ok(invocation));
        ctx.call(2, 2, &[], 0, 1).unwrap();
        assert_eq!(ctx.invocation(), Ok(invocation));
        ctx.tail_call(3, 2, &[]).unwrap();
        assert_eq!(ctx.invocation(), Ok(invocation));
        ctx.make_function(0, 4, 2, 0, &[]).unwrap();
        let shape = |function| {
            (function == 4).then_some(crate::Callable {
                slots: 2,
                params: 0,
            })
        };
        ctx.call_value(0, &[], 1, 1, 0, shape).unwrap();
        assert_eq!(ctx.invocation(), Ok(invocation));
        ctx.tail_call_value(0, &[], 0, shape).unwrap();
        assert_eq!(ctx.invocation(), Ok(invocation));
        ctx.scalar(1, class::I32, 7).unwrap();
        for slot in [1, 1, 0] {
            assert_eq!(ctx.ret(slot), Ok(false));
        }
        assert_eq!(
            ctx.invocation(),
            Ok(crate::Invocation {
                ordinal: 5,
                parent: None,
                origin: 0
            })
        );
        assert_eq!(ctx.last_invocation(), 6);
        assert_eq!(ctx.ret(1), Ok(true));
        assert_eq!(ctx.live_size(), 0);
    }

    #[test]
    fn exhaustion_does_not_leak_a_copy_of_a_capture() {
        for tail in [false, true] {
            let mut host = Refusing::default();
            let mut ctx = Context::new(1024, 0, &mut host);
            ctx.enter(0, 2).unwrap();
            ctx.constant_text(0, kind::STR, "kept").unwrap();
            ctx.plan(1, 1, 1024, &[0]).unwrap();
            let result = if tail {
                ctx.tail_await(1, 0)
            } else {
                ctx.await_plan(1, 0, 0, 1)
            };
            assert_eq!(result, Err(Halt::Exhausted));
            if !tail {
                assert_eq!(ctx.ret(0), Ok(true));
            }
            assert_eq!(ctx.live_size(), 0);
            assert_eq!(ctx.trap_record(), None);
        }
    }

    #[test]
    fn a_zero_entry_ordinal_is_an_invalid_host_value_before_any_step() {
        let code = Hand {
            end: |ctx: &mut Context<'_>| exit_code_of(ctx, 7),
        };
        let mut host = Refusing::default();
        let mut run = run_of(&code, &[]);
        run.limit = 0;
        let ended = run.enter(&[], 0, &mut host).unwrap();
        assert_eq!(trap_of(&ended), Some((Trap::InvalidHostValue, None)));
    }

    #[test]
    fn an_installed_grant_answers_its_token_and_only_a_sealed_object_does() {
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        let other = GrantToken::new(1, 2, 3);
        let first = ctx.install_grant(TOKEN).unwrap();
        let second = ctx.install_grant(other).unwrap();
        assert_eq!(ctx.token_of(first), Ok(TOKEN));
        assert_eq!(ctx.token_of(second), Ok(other));
        assert_eq!(ctx.token_of(first), Ok(TOKEN), "reading a grant keeps it");
        assert_eq!(ctx.trap_record(), None);
        assert_eq!(
            host.requests, 0,
            "installing a grant asks nothing of the host"
        );
    }

    #[test]
    fn the_store_neither_builds_nor_writes_nor_reads_the_sealed_kind() {
        use vibra_ir::arena::STRIDE_CELLS;

        use crate::StoreError;

        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        let grant = ctx.install_grant(TOKEN).unwrap().as_ref().unwrap();
        let store = ctx.store();
        for len in [0, 1, 2] {
            assert_eq!(
                store.alloc(kind::GRANT, STRIDE_CELLS, len, 0),
                Err(StoreError::Fault),
                "a build of {len} cells"
            );
        }
        assert_eq!(store.kind(grant), Ok(kind::GRANT));
        assert_eq!(store.cell(grant, 0), Err(StoreError::Fault));
        assert_eq!(
            store.set_cell(grant, 0, Cell::i64(1)),
            Err(StoreError::Fault)
        );
        assert_eq!(ctx.token_of(Cell::reference(grant)), Ok(TOKEN));
    }

    #[test]
    fn no_byte_of_a_token_is_written_into_the_arena() {
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        // Thirty-three grants: the index of the last is `0x20`, a byte no
        // part of the token holds.
        for _ in 0..33 {
            ctx.install_grant(TOKEN).unwrap();
        }
        let bytes = ctx.store().arena_bytes();
        assert!(!bytes.is_empty(), "the sealed objects are in the arena");
        let found = bytes
            .iter()
            .filter(|byte| matches!(**byte, 0xA5 | 0x5A))
            .count();
        assert_eq!(found, 0, "a byte of the token is in the arena");
    }

    #[test]
    fn a_run_steps_code_that_is_no_execution_ir_and_keeps_nothing_between_calls() {
        let code = Hand {
            end: |ctx: &mut Context<'_>| {
                let grant = ctx.slot(0)?;
                let token = ctx.token_of(grant)?;
                exit_code_of(ctx, u64::from(token.slot()))
            },
        };
        let params = [required("@dir")];
        let mut run = run_of(&code, &params);
        let mut host = Refusing::default();
        for slot in [7, 200, 7] {
            let bindings = [("@dir".to_owned(), Some(GrantToken::new(9, slot, 1)))];
            let expected = u8::try_from(slot).unwrap();
            assert_eq!(
                run.enter(&bindings, 1, &mut host),
                Ok(Entered::Returned(expected)),
                "the grant of slot {slot}"
            );
        }
        assert_eq!(host.requests, 0);
    }

    #[test]
    fn a_leaf_startup_did_not_bind_is_the_trap_of_an_invalid_host_value() {
        let code = Hand {
            end: |ctx: &mut Context<'_>| exit_code_of(ctx, 0),
        };
        let unbound = |leaf: &str| Entered::Trap {
            trap: Trap::InvalidHostValue,
            origin: None,
            message: format!("startup bound no grant for the leaf `{leaf}`"),
        };
        let optional = [EntryParam {
            leaf: "@log".to_owned(),
            optional: Some((1, 0)),
        }];
        let needed = [required("@dir")];
        let mut host = Refusing::default();
        // A required leaf: no binding at all, and a binding to absence.
        let mut run = run_of(&code, &needed);
        assert_eq!(run.enter(&[], 1, &mut host), Ok(unbound("@dir")));
        let absent = [("@dir".to_owned(), None)];
        assert_eq!(run.enter(&absent, 1, &mut host), Ok(unbound("@dir")));
        let elsewhere = [("@log".to_owned(), Some(TOKEN))];
        assert_eq!(run.enter(&elsewhere, 1, &mut host), Ok(unbound("@dir")));
        // An optional leaf is bound to a grant or to absence, never left out.
        let mut run = run_of(&code, &optional);
        assert_eq!(run.enter(&[], 1, &mut host), Ok(unbound("@log")));
        let absent = [("@log".to_owned(), None)];
        assert_eq!(run.enter(&absent, 1, &mut host), Ok(Entered::Returned(0)));
    }

    #[test]
    fn a_completed_run_answers_the_code_in_the_wrapper_and_releases_it() {
        // The entry's result is `ExitCode`, a wrapper over `U8`.
        for code in [0_u8, 7, 255] {
            let (entered, live) = ending(|ctx| exit_code_of(ctx, u64::from(code)));
            assert_eq!(entered, Entered::Returned(code));
            assert_eq!(live, 0, "the run released the wrapper it read");
        }
        let defect = Some((Trap::InvalidCheckedProgram, None));
        // The code with no wrapper.
        let (bare, _) = ending(|ctx| {
            ctx.scalar(1, class::I32, 7)?;
            Ok(1)
        });
        assert_eq!(trap_of(&bare), defect, "a bare scalar");
        // A wrapper of a scalar that is no `U8`.
        for (class, bits) in [
            (class::I32, 256),
            (class::I32, u64::from(u32::MAX)),
            (class::I64, 7),
            (class::F64, 0),
        ] {
            let (entered, _) = ending(|ctx| {
                ctx.scalar(1, class, bits)?;
                ctx.build(2, kind::WRAPPER, 0, &[1])?;
                Ok(2)
            });
            assert_eq!(
                trap_of(&entered),
                defect,
                "a wrapper of {bits}, class {class}"
            );
        }
        // A wrapper of a reference, and of an `ExitCode`.
        let (of_text, _) = ending(|ctx| {
            ctx.constant_text(1, kind::STR, "7")?;
            ctx.build(2, kind::WRAPPER, 0, &[1])?;
            Ok(2)
        });
        assert_eq!(trap_of(&of_text), defect, "a wrapper of a reference");
        let (twice, _) = ending(|ctx| {
            let inner = exit_code_of(ctx, 7)?;
            ctx.build(3, kind::WRAPPER, 0, &[inner])?;
            Ok(3)
        });
        assert_eq!(trap_of(&twice), defect, "a wrapper of a wrapper");
        // A wrapper of no cell and of two.
        let (empty, _) = ending(|ctx| {
            ctx.build(2, kind::WRAPPER, 0, &[])?;
            Ok(2)
        });
        assert_eq!(trap_of(&empty), defect, "a wrapper of no cell");
        let (pair, _) = ending(|ctx| {
            ctx.scalar(0, class::I32, 7)?;
            ctx.scalar(1, class::I32, 7)?;
            ctx.build(2, kind::WRAPPER, 0, &[0, 1])?;
            Ok(2)
        });
        assert_eq!(trap_of(&pair), defect, "a wrapper of two cells");
        // An object of every other cells kind that holds the code.
        for other in [kind::TUPLE, kind::LIST, kind::RECORD, kind::VARIANT] {
            let (entered, _) = ending(|ctx| {
                ctx.scalar(1, class::I32, 7)?;
                ctx.build(2, other, 0, &[1])?;
                Ok(2)
            });
            assert_eq!(trap_of(&entered), defect, "an object of kind {other}");
        }
    }

    fn root_of(code: &dyn Code) -> Root<'_> {
        Root {
            code,
            function: 0,
            slots: 4,
            quota: UNBOUNDED,
            globals: 0,
            origins: &[],
            types: TypeTable::empty(),
            implementations: Implementations::empty(),
        }
    }

    /// The ending of a root whose one step is `end` under `limit`, what the
    /// store says of a returned cell, and the bytes left live once that cell
    /// is dropped.
    fn rooted(
        limit: u64,
        end: impl Fn(&mut Context<'_>) -> Result<u32, Halt>,
    ) -> (Rooted, Option<crate::tree::Tree>, u64) {
        let code = Hand { end };
        let mut host = Refusing::default();
        let mut ctx = Context::new(limit, 0, &mut host);
        let ended = root_of(&code).enter_in(&mut ctx);
        let tree = match &ended {
            Rooted::Returned(cell) => {
                let tree =
                    crate::tree::walk(ctx.store(), *cell, crate::tree::NODE_LIMIT)
                        .unwrap();
                ctx.store().drop_cell(*cell).unwrap();
                Some(tree)
            }
            _ => None,
        };
        assert_eq!(ctx.depth(), 0, "a root leaves no frame");
        assert_eq!(ctx.result(), Cell::EMPTY, "the context keeps no result");
        assert_eq!(Ok(ctx.live_size()), ctx.retained());
        (ended, tree, ctx.live_size())
    }

    #[test]
    fn a_root_hands_back_a_result_that_is_no_exit_code_and_the_entry_still_traps() {
        use crate::tree::Node;

        type End = fn(&mut Context<'_>) -> Result<u32, Halt>;
        let scalar: End = |ctx| {
            ctx.scalar(1, class::I32, 7)?;
            Ok(1)
        };
        let text: End = |ctx| {
            ctx.constant_text(1, kind::STR, "seven")?;
            Ok(1)
        };
        let void: End = |_| Ok(3);
        let wrapped: End = |ctx| exit_code_of(ctx, 7);
        let defect = Some((Trap::InvalidCheckedProgram, None));
        for (end, node, is_code) in [
            (
                scalar,
                Node::Scalar {
                    class: class::I32,
                    bits: 7,
                },
                false,
            ),
            (
                text,
                Node::Text {
                    kind: kind::STR,
                    text: "seven".to_owned(),
                },
                false,
            ),
            (
                void,
                Node::Scalar {
                    class: class::I32,
                    bits: 0,
                },
                false,
            ),
            // An `ExitCode` is to a root a wrapper like any other.
            (
                wrapped,
                Node::Object {
                    kind: kind::WRAPPER,
                    variant: 0,
                    cells: 1..2,
                },
                true,
            ),
        ] {
            let (ended, tree, live) = rooted(LIMIT, end);
            assert!(matches!(ended, Rooted::Returned(_)), "{ended:?}");
            assert_eq!(tree.unwrap().node(0), Some(&node));
            assert_eq!(live, 0);
            let (entered, _) = ending(end);
            if is_code {
                assert_eq!(entered, Entered::Returned(7));
            } else {
                assert_eq!(trap_of(&entered), defect, "{node:?}");
            }
        }
    }

    #[test]
    fn a_root_that_stops_answers_the_ending_and_releases_its_frames() {
        // A trap, with what the frame held.
        let (trapped, _, live) = rooted(LIMIT, |ctx| {
            ctx.constant_text(1, kind::STR, "held")?;
            Err(ctx.trap(Trap::InvalidHostValue, 0))
        });
        assert_eq!(
            trapped,
            Rooted::Trap {
                trap: Trap::InvalidHostValue,
                origin: None,
                message: format!(
                    "the program stopped with `{}`",
                    Trap::InvalidHostValue.atom()
                ),
            }
        );
        assert_eq!(live, 0);
        // A limit that admits the frame and not the value built in it.
        let (exhausted, _, live) = rooted(256, |ctx| {
            ctx.constant_text(1, kind::STR, "held")?;
            ctx.constant_text(2, kind::STR, &"x".repeat(1024))?;
            Ok(2)
        });
        assert_eq!(exhausted, Rooted::MemoryExhausted);
        assert_eq!(live, 0);
        // A limit that does not admit the frame.
        let (unentered, _, live) = rooted(0, |_| Ok(0));
        assert_eq!(unentered, Rooted::MemoryExhausted);
        assert_eq!(live, 0);
    }

    #[test]
    fn reductions_cross_checkpoints_and_stop_before_the_next_node() {
        use std::cell::Cell as Counter;
        struct Nodes(Counter<u32>);
        impl Code for Nodes {
            fn step(&self, ctx: &mut Context<'_>) -> Step {
                if ctx.reduce() == Err(Halt::Reductions) {
                    return Step::Reductions;
                }
                self.0.set(self.0.get() + 1);
                if self.0.get() < 3 {
                    return Step::Continue;
                }
                ctx.scalar(0, class::I32, 9).unwrap();
                assert_eq!(ctx.ret(0), Ok(true));
                Step::Done
            }
        }
        for quota in [1, UNBOUNDED] {
            for left in [2, 3] {
                let code = Nodes(Counter::new(0));
                let mut host = Refusing::default();
                let mut ctx = Context::new(LIMIT, 0, &mut host);
                ctx.bind_world(GrantToken::new(1, 1, 0));
                ctx.debit(100_000_000 - left).unwrap();
                assert_eq!(ctx.debit(u64::MAX), Err(Halt::Reductions));
                let root = Root {
                    quota,
                    ..root_of(&code)
                };
                let end = root.enter_in(&mut ctx);
                assert_eq!(
                    end,
                    if left == 3 {
                        Rooted::Returned(Cell::i32(9))
                    } else {
                        Rooted::Reductions
                    }
                );
                assert_eq!(u64::from(code.0.get()), left);
                assert_eq!(ctx.remaining_reductions(), Some(0));
                assert_eq!(ctx.depth(), 0);
                assert_eq!(ctx.live_size(), 0);
            }
        }
    }

    #[test]
    fn a_root_steps_at_any_quota_to_the_same_ending() {
        use std::cell::Cell as Counter;

        /// Three checkpoints, then the result or a trap.
        struct Stepped<'a> {
            steps: &'a Counter<u32>,
            trap: bool,
        }

        impl Code for Stepped<'_> {
            fn step(&self, ctx: &mut Context<'_>) -> Step {
                self.steps.set(self.steps.get() + 1);
                if self.steps.get() < 4 {
                    return Step::Continue;
                }
                if self.trap {
                    let _ = ctx.trap(Trap::InvalidCheckedProgram, 0);
                    return Step::Trap;
                }
                let done = ctx.scalar(0, class::I32, 9).and_then(|()| ctx.ret(0));
                assert_eq!(done, Ok(true));
                Step::Done
            }
        }

        for quota in [0, 1, 2, UNBOUNDED] {
            for trap in [false, true] {
                let steps = Counter::new(0);
                let code = Stepped {
                    steps: &steps,
                    trap,
                };
                let root = Root {
                    quota,
                    ..root_of(&code)
                };
                let mut host = Refusing::default();
                let mut ctx = Context::new(LIMIT, 0, &mut host);
                let ended = root.enter_in(&mut ctx);
                assert_eq!(steps.get(), 4, "quota {quota}");
                let yields = match quota {
                    UNBOUNDED => 0,
                    2 => 1,
                    _ => 3,
                };
                assert_eq!(ctx.stats().yields, yields, "quota {quota}");
                if trap {
                    assert_eq!(
                        ended,
                        Rooted::Trap {
                            trap: Trap::InvalidCheckedProgram,
                            origin: None,
                            message: format!(
                                "the program stopped with `{}`",
                                Trap::InvalidCheckedProgram.atom()
                            ),
                        }
                    );
                } else {
                    assert_eq!(ended, Rooted::Returned(Cell::i32(9)));
                }
                assert_eq!(ctx.live_size(), 0);
                assert_eq!(host.requests, 0);
            }
        }
    }

    #[test]
    fn a_module_value_is_what_a_root_leaves_live() {
        /// Reads module value 0, whose initializer is function 1, and returns
        /// it. With `stop`, traps inside the initializer.
        struct Reading {
            stop: bool,
        }

        impl Code for Reading {
            fn step(&self, ctx: &mut Context<'_>) -> Step {
                let done = match (ctx.function(), ctx.resume()) {
                    (Ok(0), Ok(0)) => ctx.global(0, 1, 2, 1, 1).map(|_| false),
                    (Ok(0), Ok(1)) => ctx.ret(1),
                    (Ok(1), _) if self.stop => {
                        Err(ctx.trap(Trap::InvalidCheckedProgram, 0))
                    }
                    (Ok(1), _) => ctx
                        .constant_text(0, kind::STR, "kept")
                        .and_then(|()| ctx.ret(0)),
                    _ => Err(Halt::Trap),
                };
                match done {
                    Ok(true) => Step::Done,
                    Ok(false) => Step::Continue,
                    Err(Halt::Trap) => Step::Trap,
                    Err(Halt::Exhausted) => Step::Exhausted,
                    Err(Halt::Reductions) => Step::Reductions,
                    Err(Halt::Failed) => Step::Failed,
                }
            }
        }

        let kept = {
            let mut store = crate::Store::new(LIMIT);
            store.new_text(kind::STR, "kept").unwrap();
            store.live_size()
        };
        assert!(kept > 0);
        for stop in [false, true] {
            let code = Reading { stop };
            let root = Root {
                globals: 1,
                ..root_of(&code)
            };
            let mut host = Refusing::default();
            let mut ctx = Context::new(LIMIT, 1, &mut host);
            let ended = root.enter_in(&mut ctx);
            if stop {
                assert!(matches!(ended, Rooted::Trap { .. }), "{ended:?}");
                assert_eq!(ctx.retained(), Ok(0));
                assert_eq!(ctx.live_size(), 0);
                continue;
            }
            assert!(matches!(ended, Rooted::Returned(_)), "{ended:?}");
            let Rooted::Returned(cell) = ended else {
                continue;
            };
            // The module value and the result are one block, held twice.
            assert_eq!(ctx.retained(), Ok(kept));
            assert_eq!(ctx.live_size(), kept);
            ctx.store().drop_cell(cell).unwrap();
            assert_eq!(ctx.retained(), Ok(kept));
            assert_eq!(ctx.live_size(), kept);
        }
    }

    #[test]
    fn a_grant_the_entry_returns_is_no_exit_code_and_stays_the_result() {
        let code = Hand {
            end: |_: &mut Context<'_>| Ok(0),
        };
        let params = [required("@dir")];
        let run = run_of(&code, &params);
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        let entered = run.enter_in(&mut ctx, &[("@dir".to_owned(), Some(TOKEN))]);
        assert_eq!(trap_of(&entered), Some((Trap::InvalidCheckedProgram, None)));
        let result = ctx.result();
        assert_eq!(ctx.token_of(result), Ok(TOKEN));
    }

    #[test]
    fn a_value_that_is_no_grant_is_an_invalid_host_value() {
        let invalid = recorded(Trap::InvalidHostValue);
        // An object of another kind that holds the index of the grant.
        for other in [kind::TUPLE, kind::LIST, kind::RECORD, kind::WRAPPER] {
            let read = with_grant(|ctx| {
                ctx.scalar(1, class::I64, 0).unwrap();
                ctx.build(2, other, 0, &[1]).unwrap();
                let forged = ctx.slot(2).unwrap();
                ctx.token_of(forged)
            });
            assert_eq!(
                read,
                (Err(Halt::Trap), invalid),
                "an object of kind {other}"
            );
        }
        // The index itself, and an empty slot.
        for cell in [Cell::i64(0), Cell::i32(0), Cell::EMPTY] {
            let read = with_grant(|ctx| ctx.token_of(cell));
            assert_eq!(read, (Err(Halt::Trap), invalid), "{cell:?}");
        }
        // A reference to the grant after its release.
        let stale = with_grant(|ctx| {
            let grant = ctx.slot(0).unwrap();
            ctx.drop_slot(0).unwrap();
            ctx.token_of(grant)
        });
        assert_eq!(stale, (Err(Halt::Trap), invalid), "a released grant");
        // The grant itself answers, and records nothing.
        let held = with_grant(|ctx| {
            let grant = ctx.slot(0).unwrap();
            ctx.token_of(grant)
        });
        assert_eq!(held, (Ok(TOKEN), None));
    }

    #[test]
    fn a_build_of_the_sealed_kind_and_a_read_of_its_cell_are_defects() {
        let defect = recorded(Trap::InvalidCheckedProgram);
        let with_index = with_grant(|ctx| {
            ctx.scalar(1, class::I64, 0).unwrap();
            ctx.build(3, kind::GRANT, 0, &[1])
        });
        assert_eq!(with_index, (Err(Halt::Trap), defect));
        let empty = with_grant(|ctx| ctx.build(3, kind::GRANT, 0, &[]));
        assert_eq!(empty, (Err(Halt::Trap), defect));
        let read = with_grant(|ctx| ctx.cell(3, 0, 0));
        assert_eq!(read, (Err(Halt::Trap), defect));
    }

    /// The function the value tests name: frame of three slots, one operand,
    /// and the environment in slot 1.
    const BODY: u32 = 1;
    const BODY_SHAPE: crate::Callable = crate::Callable {
        slots: 3,
        params: 1,
    };

    /// The program of the value tests: [`BODY`] alone takes an environment.
    fn body_only(function: u32) -> Option<crate::Callable> {
        (function == BODY).then_some(BODY_SHAPE)
    }

    /// A transfer through the value in `callee` with `args`: a tail one or a
    /// call that resumes at block 1 with the result in slot 7.
    fn through(
        ctx: &mut Context<'_>,
        tail: bool,
        callee: u32,
        args: &[u32],
        program: fn(u32) -> Option<crate::Callable>,
    ) -> Result<(), Halt> {
        if tail {
            ctx.tail_call_value(callee, args, 0, program)
        } else {
            ctx.call_value(callee, args, 7, 1, 0, program)
        }
    }

    /// 06 Tail calls: "The captures and type arguments become the callee's."
    /// The outgoing frame holds the only reference to the value it calls, and
    /// the capture is still the callee's after that frame is gone; a hundred
    /// thousand such replacements keep one frame and the live size of one.
    #[test]
    fn a_tail_call_through_the_last_reference_keeps_the_callee_and_its_captures() {
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        ctx.enter(0, 8).unwrap();
        let mut live = None;
        for round in 0..100_000_u32 {
            // A fresh value each time, which only this frame holds.
            ctx.constant_text(0, kind::STR, "kept").unwrap();
            ctx.make_function(1, BODY, 3, 1, &[0]).unwrap();
            ctx.scalar(2, class::I32, u64::from(round)).unwrap();
            ctx.tail_call_value(1, &[2], 0, body_only).unwrap();
            assert_eq!(ctx.depth(), 1);
            assert_eq!(ctx.function(), Ok(BODY));
            // The operand, then the environment, whose capture is readable.
            assert_eq!(ctx.slot(0).unwrap(), Cell::i32(round));
            ctx.cell(2, 1, crate::store::FUNCTION_HEADER).unwrap();
            let captured = ctx.slot(2).unwrap();
            let text = ctx.store().text(captured.as_ref().unwrap()).unwrap();
            assert_eq!(text, "kept");
            ctx.drop_slot(2).unwrap();
            ctx.drop_slot(1).unwrap();
            let now = ctx.live_size();
            assert_eq!(*live.get_or_insert(now), now, "round {round}");
            // The body tail-calls the entry's function again with nothing.
            ctx.tail_call(0, 8, &[]).unwrap();
        }
        assert_eq!(ctx.stats().max_depth, 1);
        assert_eq!(ctx.stats().tail_transfers, 200_000);
        ctx.scalar(0, class::I32, 0).unwrap();
        assert_eq!(ctx.ret(0), Ok(true));
        assert_eq!(ctx.live_size(), 0);
    }

    /// Answers whether a transfer through a value, prepared by `prepare` in a
    /// frame of eight slots, was refused as a defect without taking anything:
    /// the frame, its slots and the store are as they were, and releasing the
    /// frame leaves nothing live.
    fn refused_untouched(
        tail: bool,
        prepare: impl FnOnce(&mut Context<'_>),
        callee: u32,
        args: &[u32],
    ) {
        let mut host = Refusing::default();
        let mut ctx = Context::new(LIMIT, 0, &mut host);
        ctx.enter(0, 8).unwrap();
        prepare(&mut ctx);
        let slots: Vec<Cell> = (0..8).map(|slot| ctx.slot(slot).unwrap()).collect();
        let bytes = ctx.store().arena_bytes().to_vec();
        let live = ctx.live_size();
        assert_eq!(
            through(&mut ctx, tail, callee, args, body_only),
            Err(Halt::Trap)
        );
        assert_eq!(ctx.trap_record(), recorded(Trap::InvalidCheckedProgram));
        assert_eq!(ctx.depth(), 1);
        assert_eq!(ctx.function(), Ok(0));
        let after: Vec<Cell> = (0..8).map(|slot| ctx.slot(slot).unwrap()).collect();
        assert_eq!(after, slots);
        assert_eq!(ctx.store().arena_bytes(), bytes);
        assert_eq!(ctx.live_size(), live);
        ctx.unwind().unwrap();
        assert_eq!(ctx.live_size(), 0);
    }

    /// A function value whose cells are `cells`, written to `dst`, as no
    /// instruction can build it.
    fn forged(ctx: &mut Context<'_>, dst: u32, cells: &[Cell]) {
        let store = ctx.store();
        let len = u32::try_from(cells.len()).unwrap();
        let value = store
            .alloc(kind::FUNCTION, vibra_ir::arena::STRIDE_CELLS, len, 0)
            .unwrap();
        for (index, cell) in (0..).zip(cells) {
            store.set_cell(value, index, *cell).unwrap();
        }
        ctx.set_slot(dst, Cell::reference(value)).unwrap();
    }

    /// A text in slot 4 and an operand in slot 2, which a refused transfer
    /// must leave where they are.
    fn operands(ctx: &mut Context<'_>) {
        ctx.constant_text(4, kind::STR, "held").unwrap();
        ctx.scalar(2, class::I32, 5).unwrap();
    }

    /// A callee that is no function value, or a function value of another
    /// arity, is a defect that changes nothing, in both positions.
    #[test]
    fn a_bad_target_or_arity_is_refused_before_anything_is_taken() {
        for tail in [false, true] {
            // Empty, a scalar, an object of another kind.
            refused_untouched(tail, operands, 0, &[2]);
            refused_untouched(
                tail,
                |ctx| {
                    operands(ctx);
                    ctx.scalar(1, class::I32, 1).unwrap();
                },
                1,
                &[2],
            );
            refused_untouched(
                tail,
                |ctx| {
                    operands(ctx);
                    ctx.build(1, kind::TUPLE, 0, &[4]).unwrap();
                },
                1,
                &[2],
            );
            // One operand too few and one too many.
            for args in [&[][..], &[2, 3]] {
                refused_untouched(
                    tail,
                    |ctx| {
                        operands(ctx);
                        ctx.scalar(3, class::I32, 6).unwrap();
                        ctx.make_function(1, BODY, 3, 1, &[4]).unwrap();
                    },
                    1,
                    args,
                );
            }
        }
    }

    /// The header of a function value is the program's: the function takes an
    /// environment, and its frame size and arity are those the program gives
    /// it. A header that says otherwise, is short, or holds a cell that is no
    /// number is a defect that changes nothing.
    #[test]
    fn a_malformed_header_is_refused_before_anything_is_taken() {
        let header = |function: u32, slots: u32, params: u32| {
            [function, slots, params].map(|field| Cell::i64(u64::from(field)))
        };
        let malformed: Vec<Vec<Cell>> = vec![
            // A function that takes no environment, and one the program does
            // not have.
            header(0, 3, 1).to_vec(),
            header(u32::MAX, 3, 1).to_vec(),
            // Another frame size: smaller than the operands and the
            // environment, and larger.
            header(BODY, 1, 1).to_vec(),
            header(BODY, 4, 1).to_vec(),
            // Too short to hold the header.
            header(BODY, 3, 1)[..2].to_vec(),
            // A number that is no `u32`, and a cell that is no number.
            vec![Cell::i64(u64::MAX), Cell::i64(3), Cell::i64(1)],
            vec![Cell::i64(u64::from(BODY)), Cell::i32(3), Cell::i64(1)],
            vec![
                Cell::i64(u64::from(BODY)),
                Cell::descriptor(3),
                Cell::i64(1),
            ],
        ];
        for tail in [false, true] {
            for cells in &malformed {
                refused_untouched(
                    tail,
                    |ctx| {
                        operands(ctx);
                        forged(ctx, 1, cells);
                    },
                    1,
                    &[2],
                );
            }
            // The control: the same forged value with the program's header is
            // entered.
            let mut host = Refusing::default();
            let mut ctx = Context::new(LIMIT, 0, &mut host);
            ctx.enter(0, 8).unwrap();
            operands(&mut ctx);
            forged(&mut ctx, 1, &header(BODY, 3, 1));
            through(&mut ctx, tail, 1, &[2], body_only).unwrap();
            assert_eq!(ctx.function(), Ok(BODY));
            assert_eq!(ctx.depth(), if tail { 1 } else { 2 });
        }
    }

    /// An operand the frame does not hold, after a good callee and a good
    /// operand, takes neither the operand nor another reference to the callee.
    #[test]
    fn a_bad_operand_is_refused_before_the_callee_or_any_operand_is_taken() {
        for tail in [false, true] {
            for bad in [8, u32::MAX] {
                refused_untouched(
                    tail,
                    |ctx| {
                        operands(ctx);
                        ctx.make_function(1, BODY, 3, 1, &[4]).unwrap();
                    },
                    1,
                    &[bad],
                );
            }
            // A good operand first: it is not taken either. The value takes
            // two operands here.
            let two = |function: u32| {
                (function == BODY).then_some(crate::Callable {
                    slots: 4,
                    params: 2,
                })
            };
            let mut host = Refusing::default();
            let mut ctx = Context::new(LIMIT, 0, &mut host);
            ctx.enter(0, 8).unwrap();
            operands(&mut ctx);
            ctx.make_function(1, BODY, 4, 2, &[4]).unwrap();
            let bytes = ctx.store().arena_bytes().to_vec();
            let answer = if tail {
                ctx.tail_call_value(1, &[2, 8], 0, two)
            } else {
                ctx.call_value(1, &[2, 8], 7, 1, 0, two)
            };
            assert_eq!(answer, Err(Halt::Trap));
            assert_eq!(ctx.slot(2), Ok(Cell::i32(5)));
            assert_eq!(ctx.store().arena_bytes(), bytes);
            ctx.unwind().unwrap();
            assert_eq!(ctx.live_size(), 0);
        }
    }
}
