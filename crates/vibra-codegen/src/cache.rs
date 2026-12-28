//! A session keeps at most one successful compilation per function slot.

use std::cell::RefCell;

use cranelift_codegen::ir::Function;
use cranelift_module::{FuncId, ModuleReloc};

use crate::Target;

// The translator emits fixed-arity bridge calls. Its one jump table has one
// entry per source block. Variable-length operand lists live in the module,
// never in a key. Limit the IR before cloning, and the output before copying.
const SLOTS: usize = 1024;
const INSTRUCTIONS: usize = 256;
const CODE_BYTES: usize = 8192;
const RELOCATIONS: usize = 128;

thread_local! {
    static SESSION: RefCell<Option<Vec<Slot>>> = const { RefCell::new(None) };
}

/// Run a synchronous compilation session with bounded machine-code reuse
/// across calls to [`crate::emit`] on this thread. Each call still requires
/// verified execution IR and emits a new object. Listings bypass reuse.
///
/// Nested sessions start empty. Returning or unwinding drops the session
/// and restores its predecessor. No entry survives the outermost session.
pub fn with_function_cache<R>(run: impl FnOnce() -> R) -> R {
    struct Restore(Option<Vec<Slot>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            SESSION.set(self.0.take());
        }
    }
    let _restore = Restore(SESSION.replace(Some(Vec::new())));
    run()
}

pub(crate) fn with_slots<R>(count: usize, emit: impl FnOnce(&mut [Slot]) -> R) -> R {
    SESSION.with_borrow_mut(|session| match session {
        Some(slots) => {
            slots.resize_with(count.min(SLOTS), Slot::default);
            emit(slots)
        }
        None => emit(&mut []),
    })
}

#[derive(Default)]
pub(crate) struct Slot(Option<Box<Entry>>, Option<Box<Translation>>);

struct Translation {
    source: vibra_exec::Function,
    bindings: Vec<crate::services::Binding>,
}

// In addition to the existing machine-code limits, bound retained input
// and the variable-sized lists recorded during translation. Unknown forms
// use the existing Cranelift key only.
pub(crate) fn recordable(source: &vibra_exec::Function) -> bool {
    use vibra_exec::{Inst, Terminator};
    if source.name.len() > 1024 || source.blocks.len() > 64 {
        return false;
    }
    let mut remaining = 1024usize;
    for block in &source.blocks {
        let mut cost = match &block.term {
            Terminator::Switch { targets, .. } => targets.len(),
            Terminator::Call { args, .. }
            | Terminator::TailCall { args, .. }
            | Terminator::TestWorld { args, .. } => args.len(),
            Terminator::Host { args, shape, .. } => args.len() + shape.cases.len(),
            Terminator::Jump(_)
            | Terminator::Branch { .. }
            | Terminator::Global { .. }
            | Terminator::Return { .. }
            | Terminator::Trap { .. } => 0,
            _ => return false,
        };
        for inst in &block.insts {
            cost += 8 + match inst {
                Inst::Op { args, .. }
                | Inst::Intrinsic { args, .. }
                | Inst::Instantiate { args, .. } => args.len(),
                Inst::Build { cells, .. } => cells.len(),
                Inst::Function { captures, .. } | Inst::Plan { captures, .. } => {
                    captures.len()
                }
                Inst::Select { arguments, .. } => arguments.len(),
                Inst::Scalar { .. }
                | Inst::Constant { .. }
                | Inst::Reduce
                | Inst::Copy { .. }
                | Inst::Move { .. }
                | Inst::Drop { .. }
                | Inst::Cell { .. }
                | Inst::Variant { .. }
                | Inst::Type { .. }
                | Inst::Sealed { .. } => 0,
                _ => return false,
            };
            if cost > remaining {
                return false;
            }
        }
        if cost > remaining {
            return false;
        }
        remaining -= cost;
    }
    true
}

pub(crate) struct Key {
    target: Target,
    id: FuncId,
    function: Function,
}

pub(crate) struct Entry {
    key: Key,
    pub(crate) alignment: u64,
    pub(crate) bytes: Box<[u8]>,
    pub(crate) relocs: Box<[ModuleReloc]>,
}

pub(crate) enum Reuse<'a> {
    Hit(&'a Entry),
    Save(&'a mut Slot, Box<Key>),
    Skip,
}

impl Slot {
    pub(crate) fn replay(
        &self,
        target: Target,
        id: FuncId,
        source: &vibra_exec::Function,
        services: &mut crate::services::Services<'_>,
    ) -> Result<bool, crate::error::EmitError> {
        if let (Some(entry), Some(saved)) = (&self.0, &self.1)
            && entry.key.target == target
            && entry.key.id == id
            && saved.source == *source
        {
            return services.replay(&saved.bindings);
        }
        Ok(false)
    }

    pub(crate) fn replayed(&self) -> Reuse<'_> {
        self.0.as_deref().map_or(Reuse::Skip, Reuse::Hit)
    }

    pub(crate) fn remember(
        &mut self,
        source: &vibra_exec::Function,
        bindings: Option<Vec<crate::services::Binding>>,
    ) {
        self.1 = bindings.map(|bindings| {
            Box::new(Translation {
                source: source.clone(),
                bindings,
            })
        });
    }

    pub(crate) fn lookup(
        &mut self,
        target: Target,
        id: FuncId,
        function: &Function,
    ) -> Reuse<'_> {
        // Target fixes the ISA, flags and ABI for this binary. Compare the
        // full pre-compilation function, including signatures, the stencil
        // and external-name bindings. FuncId also anchors local relocations.
        if let Some(entry) = self.0.take()
            && entry.key.target == target
            && entry.key.id == id
            && entry.key.function == *function
        {
            return Reuse::Hit(self.0.insert(entry));
        }
        if function.dfg.num_insts() > INSTRUCTIONS {
            return Reuse::Skip;
        }
        Reuse::Save(
            self,
            Box::new(Key {
                target,
                id,
                function: function.clone(),
            }),
        )
    }

    pub(crate) fn save(
        &mut self,
        key: Key,
        alignment: u64,
        bytes: &[u8],
        relocs: Vec<ModuleReloc>,
    ) {
        if bytes.len() <= CODE_BYTES && relocs.len() <= RELOCATIONS {
            self.0 = Some(Box::new(Entry {
                key,
                alignment,
                bytes: bytes.into(),
                relocs: relocs.into_boxed_slice(),
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_sessions_restore_the_outer_cache_even_on_unwind() {
        let count = || with_slots(usize::MAX, |slots| slots.len());
        assert_eq!(count(), 0);
        with_function_cache(|| {
            assert_eq!(count(), SLOTS);
            assert_eq!(std::thread::spawn(count).join().ok(), Some(0));
            let result = std::panic::catch_unwind(|| {
                with_function_cache(|| {
                    SESSION.with_borrow(|s| {
                        assert!(s.as_ref().is_some_and(Vec::is_empty))
                    });
                    std::panic::resume_unwind(Box::new(()));
                });
            });
            assert!(result.is_err());
            SESSION.with_borrow(|s| assert_eq!(s.as_ref().map(Vec::len), Some(SLOTS)));
            assert_eq!(with_slots(1, |slots| slots.len()), 1);
        });
        assert_eq!(count(), 0);
    }

    #[test]
    fn hits_require_the_entire_key_and_output_storage_is_bounded() {
        let mut slot = Slot::default();
        let id = FuncId::from_u32(0);
        let target = Target::WINDOWS_X64;
        let function = Function::new();
        let key = || Key {
            target,
            id,
            function: function.clone(),
        };
        slot.save(key(), 1, &[0; CODE_BYTES + 1], vec![]);
        assert!(matches!(
            slot.lookup(target, id, &function),
            Reuse::Save(..)
        ));
        slot.save(key(), 1, &[1], vec![]);
        assert!(matches!(slot.lookup(target, id, &function), Reuse::Hit(_)));
        assert!(matches!(
            slot.lookup(Target::LINUX_X64, id, &function),
            Reuse::Save(..)
        ));
        slot.save(key(), 1, &[1], vec![]);
        assert!(matches!(
            slot.lookup(target, FuncId::from_u32(1), &function),
            Reuse::Save(..)
        ));
        slot.save(key(), 1, &[1], vec![]);
        let mut changed = function.clone();
        changed
            .signature
            .params
            .push(cranelift_codegen::ir::AbiParam::new(
                cranelift_codegen::ir::types::I32,
            ));
        assert!(matches!(slot.lookup(target, id, &changed), Reuse::Save(..)));
    }
}
