//! [`Generated`]: an admitted program as [`vibra_nexus::Code`], so the one
//! dispatcher [`vibra_nexus::run`] drives generated code exactly as it drives
//! the reference stepper, and the one run of an entry,
//! [`vibra_nexus::entry::Run`], enters it as it enters the stepper's: nothing
//! here pushes the entry's frame.

use vibra_ir::Trap;
use vibra_nexus::entry::Run;
use vibra_nexus::{Code, Context, Step};

use crate::abi::{
    NexusContext, STATUS_CONTINUE, STATUS_DONE, STATUS_EXHAUSTED, STATUS_FAILED,
    STATUS_TRAP,
};
use crate::admission::{Admitted, Image};
use crate::routines::Session;

/// An admitted program, ready to step.
#[derive(Debug)]
pub struct Generated {
    admitted: Admitted,
}

impl Generated {
    /// Wraps a program that passed admission.
    #[must_use]
    pub const fn new(admitted: Admitted) -> Self {
        Self { admitted }
    }

    /// The admitted program.
    #[must_use]
    pub const fn admitted(&self) -> &Admitted {
        &self.admitted
    }

    /// The number of module values a context for this program holds.
    #[must_use]
    pub fn globals(&self) -> usize {
        self.admitted.globals()
    }

    /// The run of the program's entry over these functions: `quota` is the
    /// checkpoints of one call of the dispatcher, and `limit` the bytes the
    /// run's context admits.
    ///
    /// The entry's parameters, which the run fills as the first slots of the
    /// entry's frame, and the origin table, in which it resolves a trap's
    /// ordinal, are those the descriptor carried.
    #[must_use]
    pub fn entry(&self, quota: u64, limit: u64) -> Run<'_> {
        let image = &self.admitted.image;
        let entry = image.entry;
        Run {
            code: image,
            entry,
            slots: image.entry_slots(),
            quota,
            limit,
            globals: u32::try_from(self.globals()).unwrap_or(u32::MAX),
            params: self.admitted.entry_params(),
            origins: self.admitted.origins(),
            types: self.admitted.types(),
            implementations: &image.implementations,
        }
    }
}

impl Code for Generated {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        self.admitted.image.step(ctx)
    }
}

impl Image {
    /// The slots of the frame of the entry function.
    pub(crate) fn entry_slots(&self) -> u32 {
        self.slots_of(self.entry)
    }

    /// The slots of the frame of `function`, or none for a function the
    /// program does not have.
    pub(crate) fn slots_of(&self, function: u32) -> u32 {
        usize::try_from(function)
            .ok()
            .and_then(|function| self.functions.get(function))
            .map_or(0, |function| function.slots)
    }
}

impl Code for Image {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        let (function, resume) = match (ctx.function(), ctx.resume()) {
            (Ok(function), Ok(resume)) => (function, resume),
            _ => return Step::Trap,
        };
        let info = usize::try_from(function)
            .ok()
            .and_then(|index| self.functions.get(index));
        let step = info
            .filter(|info| resume < info.blocks)
            .map(|info| info.step);
        let Some(step) = step else {
            ctx.trap(Trap::InvalidCheckedProgram, 0);
            return Step::Trap;
        };
        let mut session = Session { ctx, code: self };
        let handle = std::ptr::from_mut(&mut session).cast::<NexusContext>();
        // SAFETY: `step` is a step function of the admitted program, which the
        // code generator guarantees follows the contract of
        // `crate::VibraStep` and the routines. `handle` addresses `session`,
        // which stays alive and unused by this function until the call
        // returns, and the contract forbids the step from keeping the handle.
        let status = unsafe { step(handle, resume) };
        match status {
            STATUS_CONTINUE => Step::Continue,
            STATUS_DONE => Step::Done,
            STATUS_TRAP => Step::Trap,
            crate::STATUS_REDUCTIONS => Step::Reductions,
            STATUS_EXHAUSTED => Step::Exhausted,
            STATUS_FAILED => Step::Failed,
            // `STATUS_WAIT` is reserved for v0.0.4, and no other value is a
            // status: a step that answers one is a defect of the generator.
            _ => {
                session.ctx.trap(Trap::InvalidCheckedProgram, 0);
                Step::Trap
            }
        }
    }
}
