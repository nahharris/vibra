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

use std::convert::Infallible;

use vibra_ir::arena::{class, kind};
use vibra_ir::authority::{Entered, Entry, GrantToken, HostContext};
use vibra_ir::{SourceOrigin, Trap};

use crate::{Code, Context, Halt, Outcome, run};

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
        let outcome = match self.fill(ctx, bindings, first_invocation) {
            Ok(()) => self.dispatch(ctx),
            Err(Unfilled::Unbound(leaf)) => {
                return Entered::Trap {
                    trap: Trap::InvalidHostValue,
                    origin: None,
                    message: format!("startup bound no grant for the leaf `{leaf}`"),
                };
            }
            Err(Unfilled::Halt(Halt::Exhausted)) => Outcome::MemoryExhausted,
            Err(Unfilled::Halt(Halt::Trap)) => Outcome::Trapped(recorded(ctx)),
        };
        match outcome {
            Outcome::Completed => returned(ctx),
            Outcome::Trapped(trap) => Entered::Trap {
                trap: trap.trap,
                origin: self.origin(trap.origin),
                message: format!("the program stopped with `{}`", trap.trap.atom()),
            },
            // The dispatch loop answers no yield.
            Outcome::MemoryExhausted | Outcome::Yielded => Entered::MemoryExhausted,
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
    use crate::{Cell, Step, UNBOUNDED};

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
        ctx.call_value(0, &[], 1, 1).unwrap();
        assert_eq!(ctx.invocation(), Ok(invocation));
        ctx.tail_call_value(0, &[]).unwrap();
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
}
