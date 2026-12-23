//! Work over a list on every thread of the machine, answered in list order.
//!
//! The corpus runner, the differential harness and the tests observe hundreds
//! of independent cases; each item is one case or one run. The answers come
//! back in the order of the items, whichever thread finished first, so a
//! report made from them is the same on every run.

use std::num::NonZero;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A worker's stack: readers, checkers and the stepper recurse on the nesting
/// of a source, and some cases nest deeply on purpose.
pub const WORKER_STACK_BYTES: usize = 64 * 1024 * 1024;

/// `work` on each of `items`, on as many threads as the machine has, with
/// stacks of [`WORKER_STACK_BYTES`]. The answers are in the order of `items`.
///
/// An item that no thread took, because none could start, is worked on the
/// calling thread afterwards.
///
/// # Panics
///
/// When `work` panics on any item, once every thread has stopped.
pub fn in_order<T, R, F>(items: &[T], work: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    let workers = std::thread::available_parallelism()
        .map_or(1, NonZero::get)
        .min(items.len());
    let next = AtomicUsize::new(0);
    let slots: Vec<Mutex<Option<R>>> = items.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let worker = || {
                loop {
                    let position = next.fetch_add(1, Ordering::Relaxed);
                    let (Some(item), Some(slot)) =
                        (items.get(position), slots.get(position))
                    else {
                        break;
                    };
                    let answer = work(item);
                    if let Ok(mut slot) = slot.lock() {
                        *slot = Some(answer);
                    }
                }
            };
            // A thread that cannot start leaves its items to the others, or to
            // the calling thread below.
            let _ = std::thread::Builder::new()
                .stack_size(WORKER_STACK_BYTES)
                .spawn_scoped(scope, worker);
        }
    });
    items
        .iter()
        .zip(slots)
        .map(|(item, slot)| {
            slot.into_inner()
                .ok()
                .flatten()
                .unwrap_or_else(|| work(item))
        })
        .collect()
}
