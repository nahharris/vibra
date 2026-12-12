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
//! The lock is the operating system's, taken through the file-scope adapter:
//! the file is opened by its exact name relative to the held package
//! directory, following no link, and must be a regular file with one link;
//! after the lock is granted, [`vibra_fs_scope::ScopedFile::is_still`] must
//! say the name still names the locked object, else the package is tried
//! again. A writer creates an absent file exclusively and never removes it;
//! a reader creates nothing and remembers the absence, which
//! [`Hold::recheck`] looks at again after the reader's last read. No handle
//! is inheritable, and every lock ends with its handle or its process.
//!
//! [`hook`] is the test seam of the engine's commits: a test registers a
//! function for a directory, and every coordination and publication step of
//! a command over a package beneath it reaches the function first.

use std::cell::RefCell;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_fs_scope::{EntryKind, LockMode, ScopeError, ScopedDir, ScopedFile};

/// The name of the coordination file at a local package's root.
pub const COORDINATION: &str = ".vibra-lock";

/// The longest a command waits for one lock: twenty non-blocking tries.
pub const WAIT: Duration = Duration::from_secs(2);

/// The number of non-blocking tries within [`WAIT`].
pub const TRIES: u32 = 20;

/// The interval between two tries.
pub const INTERVAL: Duration = Duration::from_millis(100);

thread_local! {
    /// The interval of the commands this thread runs; see [`with_interval`].
    static TRY_INTERVAL: std::cell::Cell<Duration> =
        const { std::cell::Cell::new(INTERVAL) };
}

/// The interval between two tries of the commands this thread runs:
/// [`INTERVAL`], unless a test shortened it with [`with_interval`].
#[must_use]
pub fn interval() -> Duration {
    TRY_INTERVAL.get()
}

/// The test seam of the wait: runs `body` with `interval` between two tries
/// of every lock this thread takes, and restores the interval it found. No
/// command shortens it; a test whose package stays held for the whole
/// command shortens it, since the answer is `@project.busy` after
/// [`TRIES`] tries whatever the time between them.
pub fn with_interval<T>(interval: Duration, body: impl FnOnce() -> T) -> T {
    /// Restores the interval when dropped, a panic of `body` included.
    struct Restore(Duration);
    impl Drop for Restore {
        fn drop(&mut self) {
            TRY_INTERVAL.set(self.0);
        }
    }
    let _restore = Restore(TRY_INTERVAL.replace(interval));
    body()
}

/// The most rounds of the acquisition loop before `@project.busy`, and the
/// most times a reader begins its capture again.
pub const ROUNDS: usize = 3;

/// How a command holds its packages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A reading command: shared, until its capture is complete.
    Shared,
    /// A writing command: exclusive, until its last move.
    Exclusive,
}

impl Mode {
    const fn lock_mode(self) -> LockMode {
        match self {
            Self::Shared => LockMode::Shared,
            Self::Exclusive => LockMode::Exclusive,
        }
    }
}

/// One package of a hold: the held package directory and the locked
/// coordination file, or, for a reader, the absence it found.
struct Lock {
    package: PathBuf,
    held: Option<(ScopedFile, ScopedDir)>,
}

/// The locks one command holds on its package set, in the byte order of the
/// packages' real root paths. The capture returns it to the command, which
/// releases it.
#[must_use = "a hold is released by the command that owns it"]
pub struct Hold {
    packages: Vec<PathBuf>,
    mode: Mode,
    locks: Vec<Lock>,
}

impl fmt::Debug for Hold {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Hold")
            .field("packages", &self.packages)
            .field("mode", &self.mode)
            .field(
                "absent",
                &self
                    .locks
                    .iter()
                    .filter(|lock| lock.held.is_none())
                    .map(|lock| &lock.package)
                    .collect::<Vec<_>>(),
            )
            .finish()
    }
}

/// What a reader's release found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use = "a reader whose capture overlapped a writer begins again"]
pub enum Released {
    /// Every lock is released and no remembered absence became a file.
    Done,
    /// A coordination file the reader found absent exists now: a writer
    /// started during the capture, which is discarded and begun again.
    Retry,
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

    /// Whether a coordination file this reader found absent exists now, the
    /// look after its last read (Q56): a writer started in the interval.
    pub fn recheck(&self) -> Released {
        for lock in self.locks.iter().filter(|lock| lock.held.is_none()) {
            if let Ok(directory) = ScopedDir::open_root(&lock.package) {
                let found = directory.stat(&[COORDINATION]).is_ok();
                let _ = directory.close();
                if found {
                    return Released::Retry;
                }
            }
        }
        Released::Done
    }

    /// Releases every lock of the hold.
    pub fn release(self) {
        release(self);
    }

    /// Looks once more at every remembered absence, then releases every
    /// lock: [`Released::Retry`] when one of them became a file.
    pub fn finish(self) -> Released {
        let answer = self.recheck();
        release(self);
        answer
    }
}

/// Why no hold was taken: nothing was read or changed.
#[derive(Debug)]
pub enum Blocked {
    /// A package another vibra command holds for longer than [`WAIT`].
    Busy(Busy),
    /// A coordination file that is no regular file with one link, or that
    /// cannot be opened, locked, or created: `@project.ioError` at it.
    Io(Box<Diagnostic>),
}

impl Blocked {
    /// The diagnostics of the refusal.
    #[must_use]
    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        match self {
            Self::Busy(busy) => vec![busy.diagnostic()],
            Self::Io(diagnostic) => vec![(**diagnostic).clone()],
        }
    }
}

/// A package another vibra command holds for longer than [`WAIT`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Busy {
    package: PathBuf,
}

impl Busy {
    /// A package `package` holds.
    #[must_use]
    pub fn new(package: impl Into<PathBuf>) -> Self {
        Self {
            package: package.into(),
        }
    }

    /// The package whose coordination file is held.
    #[must_use]
    pub fn package(&self) -> &Path {
        &self.package
    }

    /// `@project.busy`, with no location: nothing was read or changed.
    #[must_use]
    pub fn diagnostic(&self) -> Diagnostic {
        Diagnostic::new(
            DiagnosticCode::ProjectBusy,
            ByteSpan::empty_at(0),
            format!(
                "another vibra command holds the package at {}; nothing was read or changed",
                self.package.display()
            ),
        )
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

/// The workspace path of the coordination file of `package`, written with
/// `/`, relative to `root` when the package lies beneath it.
fn lock_path(root: &Path, package: &Path) -> String {
    let relative = package.strip_prefix(root).ok().map(|relative| {
        relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    });
    match relative {
        Some(mut parts) => {
            parts.push(COORDINATION.to_owned());
            parts.join("/")
        }
        None => package.join(COORDINATION).display().to_string(),
    }
}

fn io_fault(root: &Path, package: &Path, message: String) -> Blocked {
    Blocked::Io(Box::new(
        Diagnostic::new(
            DiagnosticCode::ProjectIoError,
            ByteSpan::empty_at(0),
            message,
        )
        .with_source_id(lock_path(root, package)),
    ))
}

/// Acquires `packages`, the package set of the command invoked at `root`,
/// in `mode`, in the byte order of their paths. A writer creates an absent
/// coordination file; a reader remembers its absence and takes no lock.
///
/// # Errors
///
/// [`Blocked::Busy`] when another vibra command holds one of them for
/// longer than [`WAIT`]; [`Blocked::Io`] when a coordination file is no
/// regular file with one link or cannot be opened, locked, or created.
/// Every lock taken before is released, and nothing was read.
pub fn acquire(root: &Path, packages: &[PathBuf], mode: Mode) -> Result<Hold, Blocked> {
    let mut packages = packages.to_vec();
    packages.sort_by(|left, right| {
        left.as_os_str()
            .as_encoded_bytes()
            .cmp(right.as_os_str().as_encoded_bytes())
    });
    packages.dedup();
    note(Event::Acquire(packages.clone(), mode));
    let mut locks = Vec::with_capacity(packages.len());
    for package in &packages {
        match lock_package(root, package, mode) {
            Ok(lock) => locks.push(lock),
            Err(blocked) => {
                // Every lock taken so far is released by closing its handle.
                drop(locks);
                note(Event::Release(packages.clone()));
                return Err(blocked);
            }
        }
    }
    hook::reach(&packages, &hook::Point::Acquired { mode });
    Ok(Hold {
        packages,
        mode,
        locks,
    })
}

/// Locks the coordination file of one package, trying up to [`TRIES`]
/// times at [`INTERVAL`].
fn lock_package(root: &Path, package: &Path, mode: Mode) -> Result<Lock, Blocked> {
    let directory = ScopedDir::open_root(package).map_err(|error| {
        io_fault(
            root,
            package,
            format!("cannot open the package directory: {error}"),
        )
    })?;
    let owned = package.to_path_buf();
    let at = std::slice::from_ref(&owned);
    for attempt in 0..TRIES {
        if attempt > 0 {
            std::thread::sleep(interval());
        }
        let file = match directory.open_read(&[COORDINATION]) {
            Ok(file) => file,
            Err(walk) => match walk.error {
                ScopeError::NotFound if mode == Mode::Shared => {
                    return Ok(Lock {
                        package: package.to_path_buf(),
                        held: None,
                    });
                }
                ScopeError::NotFound => {
                    hook::reach(at, &hook::Point::Creating);
                    create(root, package, &directory)?;
                    continue;
                }
                error => {
                    return Err(io_fault(
                        root,
                        package,
                        format!("the coordination file cannot be opened: {error}"),
                    ));
                }
            },
        };
        if file.kind() != EntryKind::File || file.links() != 1 {
            return Err(io_fault(
                root,
                package,
                "the coordination file is no regular file with one link".to_owned(),
            ));
        }
        hook::reach(at, &hook::Point::Opened);
        match file.lock(mode.lock_mode()) {
            Ok(()) => {}
            Err(ScopeError::Busy) => continue,
            Err(error) => {
                return Err(io_fault(
                    root,
                    package,
                    format!("the coordination file cannot be locked: {error}"),
                ));
            }
        }
        hook::reach(at, &hook::Point::Locked);
        let still = directory
            .open_parent(&[])
            .map_err(|walk| walk.error)
            .and_then(|parent| file.is_still(&parent, COORDINATION));
        match still {
            Ok(true) => {
                return Ok(Lock {
                    package: package.to_path_buf(),
                    held: Some((file, directory)),
                });
            }
            // The name now names another object, or none: the lock is
            // released with the handle and the package is tried again.
            Ok(false) | Err(ScopeError::NotFound) => {}
            Err(error) => {
                return Err(io_fault(
                    root,
                    package,
                    format!("the coordination file cannot be checked: {error}"),
                ));
            }
        }
    }
    Err(Blocked::Busy(Busy::new(package)))
}

/// Creates the coordination file of a package exclusively, with no delete
/// access; another writer's creation first is no fault, its file is opened.
fn create(root: &Path, package: &Path, directory: &ScopedDir) -> Result<(), Blocked> {
    let parent = directory.open_parent(&[]).map_err(|walk| {
        io_fault(
            root,
            package,
            format!("cannot hold the package directory: {}", walk.error),
        )
    })?;
    match parent.create_new(COORDINATION) {
        Ok(file) => {
            drop(file);
            Ok(())
        }
        Err(ScopeError::AlreadyExists) => Ok(()),
        Err(error) => Err(io_fault(
            root,
            package,
            format!("the coordination file cannot be created: {error}"),
        )),
    }
}

/// Releases every lock of `hold`: each handle is closed.
pub fn release(hold: Hold) {
    let Hold {
        packages, locks, ..
    } = hold;
    drop(locks);
    note(Event::Release(packages.clone()));
    hook::reach(&packages, &hook::Point::Released);
}

pub mod hook {
    //! The test seam of the engine's coordination and commits.
    //!
    //! A test registers a function for a directory with [`install`]; every
    //! step of a command over a package at or beneath it reaches the
    //! function, in order, before the step runs. A step that can fail (a
    //! write, a flush, a move) fails with the error the function returns;
    //! at any other step the function observes, or changes the tree. A
    //! command reaches no function unless a test registered one.

    use std::io;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex, PoisonError};

    use super::Mode;
    use crate::tree::Observation;

    /// A step of a command, as a hook sees it.
    #[derive(Debug)]
    pub enum Point<'a> {
        /// A writer found no coordination file of a package and creates it
        /// next.
        Creating,
        /// The coordination file of a package was opened, not yet locked.
        Opened,
        /// Its lock was granted, not yet checked against the name.
        Locked,
        /// Every package of the set is held.
        Acquired {
            /// How they are held.
            mode: Mode,
        },
        /// Every lock of the set was released.
        Released,
        /// A capture read its last input, before a reader looks again at
        /// the coordination files it found absent.
        Captured,
        /// A writer's capture and plan are complete.
        Planned,
        /// A writer rendered the largest result its write can end with.
        Rendered,
        /// One recorded observation is replayed against the live tree.
        Replay(&'a Observation),
        /// A directory a created document needs is created.
        CreateDirectory(&'a str),
        /// The reserved file of a document is created.
        Stage(&'a str),
        /// The reserved file of a document is written.
        StageWrite(&'a str),
        /// The reserved file of a document is flushed.
        StageFlush(&'a str),
        /// The move of a document, before it is made.
        Move(&'a str),
        /// The identity check of a document after its rename.
        Identity(&'a str),
        /// The flush of a document's directory after its move.
        Flush(&'a str),
        /// A test item, named by its selector, is about to run.
        Item(&'a str),
    }

    type Function = Arc<dyn Fn(&Point<'_>) -> io::Result<()> + Send + Sync>;

    static HOOKS: Mutex<Vec<(PathBuf, Function)>> = Mutex::new(Vec::new());

    /// A registered hook; dropping it removes the function.
    #[must_use = "the hook is removed when this is dropped"]
    #[derive(Debug)]
    pub struct Installed {
        directory: PathBuf,
    }

    impl Drop for Installed {
        fn drop(&mut self) {
            let mut hooks = HOOKS.lock().unwrap_or_else(PoisonError::into_inner);
            hooks.retain(|(directory, _)| *directory != self.directory);
        }
    }

    /// Registers `function` for every command over a package at or beneath
    /// `directory`, until the answer is dropped. `directory` is spelled as
    /// a command names its packages: the canonical path of the directory.
    pub fn install(
        directory: &Path,
        function: impl Fn(&Point<'_>) -> io::Result<()> + Send + Sync + 'static,
    ) -> Installed {
        let directory = directory.to_path_buf();
        let mut hooks = HOOKS.lock().unwrap_or_else(PoisonError::into_inner);
        hooks.push((directory.clone(), Arc::new(function)));
        Installed { directory }
    }

    /// Reaches the hooks of every package of `packages` with `point`; the
    /// first error answers.
    ///
    /// # Errors
    ///
    /// The error a hook returned.
    pub fn at(packages: &[PathBuf], point: &Point<'_>) -> io::Result<()> {
        let functions = {
            let hooks = HOOKS.lock().unwrap_or_else(PoisonError::into_inner);
            if hooks.is_empty() {
                return Ok(());
            }
            hooks
                .iter()
                .filter(|(directory, _)| {
                    packages
                        .iter()
                        .any(|package| package.starts_with(directory))
                })
                .map(|(_, function)| Arc::clone(function))
                .collect::<Vec<_>>()
        };
        for function in functions {
            function(point)?;
        }
        Ok(())
    }

    /// Reaches the hooks with `point` at a step that cannot fail.
    pub fn reach(packages: &[PathBuf], point: &Point<'_>) {
        let _ = at(packages, point);
    }
}

#[cfg(test)]
mod tests {
    use super::{Event, Mode, acquire, mark, record};
    use crate::test_tree::Tree;

    #[test]
    fn the_calls_are_recorded_in_order_and_the_set_is_sorted() -> Result<(), String> {
        let tree = Tree::new(&[("b/x", ""), ("a/x", "")])?;
        let (root, dependency) = (tree.path().join("b"), tree.path().join("a"));
        let ((), events) = record(|| {
            if let Ok(hold) = acquire(
                tree.path(),
                &[root.clone(), dependency.clone()],
                Mode::Shared,
            ) {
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
