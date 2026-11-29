//! The coordination of every reader and writer of a local package.
//!
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q56: one coordination file,
//! [`COORDINATION`], at each local package's root; a reading command holds a
//! shared lock on every package of its set from before its first read until
//! its capture is complete, and a writing command an exclusive lock until its
//! last move. The capture acquires what it knows, discovers, and starts again
//! with the larger set when discovery finds one, at most [`ROUNDS`] times.
//! The [`Hold`] it returns belongs to the command, which releases it.
//!
//! [`acquire`] and [`release`] take no lock until step 19 fills them; they
//! already order the set and record each call for [`record`].

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The name of the coordination file at a local package's root.
pub const COORDINATION: &str = ".vibra-lock";

/// The longest a command waits for one lock: twenty non-blocking tries.
pub const WAIT: Duration = Duration::from_secs(2);

/// The most rounds of the acquisition loop before `@project.busy`.
pub const ROUNDS: usize = 3;

/// How a command holds its packages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A reading command: shared, until its capture is complete.
    Shared,
    /// A writing command: exclusive, until its last move.
    Exclusive,
}

/// The locks one command holds on its package set, in the byte order of the
/// packages' real root paths. The capture returns it to the command, which
/// releases it.
#[derive(Debug, PartialEq, Eq)]
#[must_use = "a hold is released by the command that owns it"]
pub struct Hold {
    packages: Vec<PathBuf>,
    mode: Mode,
}

impl Hold {
    /// The packages held, in acquisition order.
    #[must_use]
    pub fn packages(&self) -> &[PathBuf] {
        &self.packages
    }

    /// How they are held.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// Releases every lock of the hold.
    pub fn release(self) {
        release(self);
    }
}

/// A package another vibra command holds for longer than [`WAIT`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Busy {
    package: PathBuf,
}

impl Busy {
    /// The package whose coordination file is held.
    #[must_use]
    pub fn package(&self) -> &Path {
        &self.package
    }
}

/// One call of the coordination, as [`record`] sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// [`acquire`] of these packages, in acquisition order.
    Acquire(Vec<PathBuf>, Mode),
    /// [`release`] of these packages.
    Release(Vec<PathBuf>),
    /// A mark a test placed with [`mark`], to order the calls against what
    /// it observes itself.
    Mark(String),
}

thread_local! {
    /// The calls of this thread while [`record`] runs.
    static RECORDED: RefCell<Option<Vec<Event>>> = const { RefCell::new(None) };
}

fn note(event: Event) {
    RECORDED.with(|recorded| {
        if let Some(events) = recorded.borrow_mut().as_mut() {
            events.push(event);
        }
    });
}

/// Runs `body` and returns what it returned with every coordination call it
/// made on this thread, in order.
pub fn record<R>(body: impl FnOnce() -> R) -> (R, Vec<Event>) {
    let outer = RECORDED.with(|recorded| recorded.replace(Some(Vec::new())));
    let value = body();
    let events = RECORDED.with(|recorded| recorded.replace(outer));
    (value, events.unwrap_or_default())
}

/// Places `label` among the recorded calls, when [`record`] runs.
pub fn mark(label: &str) {
    note(Event::Mark(label.to_owned()));
}

/// Acquires `packages`, the package set of the command invoked at `root`,
/// in `mode`, in the byte order of their paths.
///
/// # Errors
///
/// [`Busy`] when another vibra command holds one of them for longer than
/// [`WAIT`]. No lock is taken until step 19, so this never fails yet.
pub fn acquire(root: &Path, packages: &[PathBuf], mode: Mode) -> Result<Hold, Busy> {
    let _ = root;
    let mut packages = packages.to_vec();
    packages.sort_by(|left, right| {
        left.as_os_str()
            .as_encoded_bytes()
            .cmp(right.as_os_str().as_encoded_bytes())
    });
    packages.dedup();
    note(Event::Acquire(packages.clone(), mode));
    Ok(Hold { packages, mode })
}

/// Releases every lock of `hold`.
pub fn release(hold: Hold) {
    note(Event::Release(hold.packages));
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{Event, Mode, acquire, mark, record};

    #[test]
    fn the_calls_are_recorded_in_order_and_the_set_is_sorted() -> Result<(), String> {
        let (root, dependency) = (PathBuf::from("b"), PathBuf::from("a"));
        let ((), events) = record(|| {
            if let Ok(hold) =
                acquire(&root, &[root.clone(), dependency.clone()], Mode::Shared)
            {
                mark("between");
                hold.release();
            }
        });
        assert_eq!(
            events,
            [
                Event::Acquire(vec![dependency.clone(), root.clone()], Mode::Shared),
                Event::Mark("between".to_owned()),
                Event::Release(vec![dependency, root]),
            ]
        );
        let ((), outside) = record(|| {});
        assert!(outside.is_empty());
        Ok(())
    }
}
