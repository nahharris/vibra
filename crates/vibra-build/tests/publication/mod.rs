//! Step 13 of M3: the process, reader, writer, retirement, interruption and
//! refusal tests of build publication (05 "Build publication").
//!
//! `system::publication` includes this file as its unit tests, so the tests
//! reach the publisher's test hook. The directory has no `main.rs`: Cargo
//! would build one as an integration test of its own.
//!
//! Both fixed pairs are of `@hello` for `x86_64-pc-windows-msvc`, and every
//! host publishes them as that platform: the executables are opaque bytes
//! that no test starts. A test that needs another process starts this binary
//! again as [`child`], and every wait for one has a deadline.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used
)]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use super::{Outcome, Reader, Slot, force_generation, hook};

use crate::BuildError;

mod contention;
mod crash;
mod faults;
mod guards;
mod reader;
mod retirement;
mod writer;

/// The binary of the fixed pairs.
const TARGET: &str = "@hello";

/// The platform of the fixed pairs, on every host.
const TRIPLE: &str = "x86_64-pc-windows-msvc";

/// The slot of that binary and platform: the SHA-256 of `vibraBuildSlotV1`,
/// a zero byte, the atom, a zero byte and the triple.
const KEY: &str = "53fc6656ece69166bb6204439cc6590ea8548d3c65b499de02d1b2d95a8d67ce";

/// The code of an unsafe destination, a lock timeout or a failed file
/// operation.
const FILE_FAILED: &str = "@tool.buildFileFailed";

/// The code of a digest, identity or record mismatch.
const INCOMPATIBLE: &str = "@tool.incompatibleArtifact";

/// What a damaged file holds.
const GARBAGE: &[u8] = b"damaged\n";

/// What a file that no publication may touch holds.
const OUTSIDE: &[u8] = b"outside the publication\n";

/// The message of a fault a test injects.
const MARKER: &str = "injected by the publication tests";

/// The fields of the portable record, in its order.
const PORTABLE: [&str; 8] = [
    "toolchain",
    "revision",
    "target",
    "sources",
    "dependencies",
    "effects",
    "grants",
    "registry",
];

/// The operations that remove a retired pair and then its record, in order.
const REMOVAL: [&str; 8] = [
    "executable.removed",
    "executable.synced",
    "manifest.removed",
    "manifest.synced",
    "generation.removed",
    "generation.parent-synced",
    "retired.removed",
    "retired.parent-synced",
];

// ---------------------------------------------------------------------------
// Files.

/// The failure of a file operation of a test itself.
fn lost(path: &Path, error: &std::io::Error) -> ! {
    panic!("{}: {error}", path.display())
}

/// Whether `error` says that there is no such entry.
fn missing(error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::NotFound
}

/// The bytes of the file `path`.
fn contents(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|error| lost(path, &error))
}

/// The bytes of the file `path`, or nothing where there is none.
fn found(path: &Path) -> Option<Vec<u8>> {
    match std::fs::read(path) {
        Ok(bytes) => Some(bytes),
        Err(error) if missing(&error) => None,
        Err(error) => lost(path, &error),
    }
}

/// Writes the file `path`.
fn put(path: &Path, bytes: &[u8]) {
    std::fs::write(path, bytes).unwrap_or_else(|error| lost(path, &error));
}

/// Removes the file `path`.
fn erase(path: &Path) {
    std::fs::remove_file(path).unwrap_or_else(|error| lost(path, &error));
}

/// Creates the directory `path`.
fn make_dir(path: &Path) {
    std::fs::create_dir(path).unwrap_or_else(|error| lost(path, &error));
}

/// Removes the empty directory `path`.
fn drop_dir(path: &Path) {
    std::fs::remove_dir(path).unwrap_or_else(|error| lost(path, &error));
}

/// Only Windows may prevent the substitution while a handle is open.
/// Distinguish access denied (5) and sharing violation (32) from a
/// fixture error, which must fail even on that host.
fn renamed(from: &Path, to: &Path) -> bool {
    match std::fs::rename(from, to) {
        Ok(()) => true,
        Err(error) => {
            if crate::native_target() == Ok(crate::Target::WINDOWS_X64)
                && matches!(error.raw_os_error(), Some(5 | 32))
            {
                return false;
            }
            lost(from, &error)
        }
    }
}

/// The names in the directory `path`, sorted; none where there is none.
fn names(path: &Path) -> Vec<String> {
    let entries = match std::fs::read_dir(path) {
        Ok(entries) => entries,
        Err(error) if missing(&error) => return Vec::new(),
        Err(error) => lost(path, &error),
    };
    let mut list = Vec::new();
    for entry in entries {
        let name = entry.unwrap().file_name();
        list.push(name.into_string().unwrap());
    }
    list.sort();
    list
}

/// The names and the bytes of the files in the directory `path`.
fn snapshot(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    for name in names(path) {
        let bytes = contents(&path.join(&name));
        files.push((name, bytes));
    }
    files
}

/// The retirement records in the slot directory `path`.
fn retirements(path: &Path) -> Vec<String> {
    let mut list = names(path);
    list.retain(|name| name.starts_with("retired-"));
    list
}

/// The names a settled slot holds with these generations and no retirement.
fn settled_names(generations: &[u32], previous: bool) -> Vec<String> {
    let mut list = vec!["current.vibon".to_owned(), "publish.lock".to_owned()];
    if previous {
        list.push("previous.vibon".to_owned());
    }
    list.extend(generations.iter().map(|number| g(*number)));
    list.sort();
    list
}

/// Gives the file `path` its owner's execute permission, where a host has
/// one.
#[cfg(unix)]
fn runnable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;

    let mode = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(path, mode).unwrap_or_else(|error| lost(path, &error));
}

/// Gives the file `path` its owner's execute permission, where a host has
/// one.
#[cfg(not(unix))]
fn runnable(_path: &Path) {}

/// Takes the execute permission from the file `path`: a data file with the
/// same bytes.
#[cfg(unix)]
fn plain(path: &Path) {
    use std::os::unix::fs::PermissionsExt;

    let mode = std::fs::Permissions::from_mode(0o644);
    std::fs::set_permissions(path, mode).unwrap_or_else(|error| lost(path, &error));
}

/// Whether the owner of the file `path` may execute it; always, on a host
/// with no such permission.
#[cfg(unix)]
fn owner_executes(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;

    let mode = std::fs::metadata(path).unwrap().permissions().mode();
    mode & 0o100 != 0
}

/// Whether the owner of the file `path` may execute it; always, on a host
/// with no such permission.
#[cfg(not(unix))]
fn owner_executes(_path: &Path) -> bool {
    true
}

// ---------------------------------------------------------------------------
// The fixed pairs, their selections and what a reader sees of them.

/// The generation name a test forces for `number`.
fn g(number: u32) -> String {
    format!("g{number:032x}")
}

/// The name of a complete pair that no selection names.
fn stage_name() -> String {
    g(u32::MAX)
}

/// `sha256:` and the SHA-256 of `bytes`.
fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

/// A file of the build fixtures of `vibra-conformance`.
fn fixture(name: &str) -> Vec<u8> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let build = crates.join("vibra-conformance/tests/fixtures/build");
    contents(&build.join(name))
}

/// One pair: an executable and its manifest file.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Pair {
    executable: Vec<u8>,
    manifest: Vec<u8>,
}

/// The first fixed pair, A of the step's evidence.
fn first() -> Pair {
    Pair {
        executable: fixture("first/program.exe"),
        manifest: fixture("first/program.build.vibon"),
    }
}

/// The second fixed pair, B of the step's evidence.
fn second() -> Pair {
    Pair {
        executable: fixture("second/program.exe"),
        manifest: fixture("second/program.build.vibon"),
    }
}

/// The manifest file `manifest` under another linker pin: a valid manifest
/// of the same executable, with other bytes.
fn repin(manifest: &[u8]) -> Vec<u8> {
    let text = std::str::from_utf8(manifest).unwrap();
    let pinned = "linker = \"14.43.34808\"";
    let moved = "linker = \"14.44.35207\"";
    assert_eq!(text.matches(pinned).count(), 1, "one linker pin");
    text.replace(pinned, moved).into_bytes()
}

/// The first pair under another linker pin.
fn repinned() -> Pair {
    let mut pair = first();
    pair.manifest = repin(&pair.manifest);
    pair
}

/// The pair a child of a test is told by name.
fn named(name: &str) -> Pair {
    match name {
        "first" => first(),
        "second" => second(),
        "repinned" => repinned(),
        _ => panic!("no pair {name}"),
    }
}

/// Whether `pair` is a valid pair of the fixed binary and platform.
fn verifies(pair: &Pair) -> bool {
    let (file, program) = (&pair.manifest, &pair.executable);
    crate::manifest::verify(file, program, TARGET, TRIPLE).is_ok()
}

/// The first pair as a build for Linux: the same executable bytes under the
/// manifest of that platform.
fn for_linux() -> Pair {
    let pair = first();
    let read = crate::manifest::read(&pair.manifest).unwrap();
    let mut portable = String::from("{format = @buildIdentity.v2");
    for field in PORTABLE {
        let value = read.slice(field).unwrap();
        portable.push_str(&format!(" {field} = {value}"));
    }
    portable.push('}');
    let platform = read.slice("platform").unwrap();
    let platform = platform.replace("windows_fastcall", "system_v");
    let file = crate::manifest::assemble(
        &portable,
        read.text("semanticIdentity").unwrap(),
        read.slice("evidence").unwrap(),
        &platform,
        "x86_64-unknown-linux-gnu",
        &pair.executable,
    );
    Pair {
        executable: pair.executable,
        manifest: file.unwrap().into_bytes(),
    }
}

/// The selection file of `pair` as the generation `name`: its canonical file
/// layout, as the fixed selections have it.
fn selection(name: &str, pair: &Pair) -> String {
    let executable = digest(&pair.executable);
    let manifest = digest(&pair.manifest);
    format!(
        "{{\n  format = @buildSelection.v1\n  target = {TARGET}\n  \
         triple = \"{TRIPLE}\"\n  generation = \"{name}\"\n  \
         executableDigest = \"{executable}\"\n  manifestDigest = \"{manifest}\"\n}}\n"
    )
}

/// Both a live selection and a retirement record use this closed schema.
/// Leave every digest and the generation name unchanged.
fn malformed_records(record: &str) -> [(&'static str, String); 3] {
    [
        (
            "unsupported major",
            record.replace("@buildSelection.v1", "@buildSelection.v2"),
        ),
        (
            "unknown field",
            record.replace("  target =", "  extra = true\n  target ="),
        ),
        (
            "duplicate field",
            record.replace("  target =", &format!("  target = {TARGET}\n  target =")),
        ),
    ]
}

/// Whether the selection file `record` names the generation `name`.
fn selects(record: Option<&[u8]>, name: &str) -> bool {
    let field = format!("generation = \"{name}\"\n");
    record.is_some_and(|record| String::from_utf8_lossy(record).contains(&field))
}

/// The generation the executable at `path` is in.
fn generation_of(path: &Path) -> String {
    let directory = path.parent().unwrap();
    directory.file_name().unwrap().to_str().unwrap().to_owned()
}

/// What a reader was given: the generation and the digests of its two files.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Seen {
    generation: String,
    executable: String,
    manifest: String,
}

impl Seen {
    /// What a reader of the generation `name` holding `pair` sees.
    fn of(name: &str, pair: &Pair) -> Self {
        Self {
            generation: name.to_owned(),
            executable: digest(&pair.executable),
            manifest: digest(&pair.manifest),
        }
    }

    /// What the two files of the generation of `executable` hold, read
    /// through that path.
    fn at(executable: &Path) -> Self {
        let manifest = executable.with_file_name("program.build.vibon");
        Self {
            generation: generation_of(executable),
            executable: digest(&contents(executable)),
            manifest: digest(&contents(&manifest)),
        }
    }

    /// This value as the fields of one line of a child's report.
    fn line(&self) -> String {
        let (program, manifest) = (&self.executable, &self.manifest);
        format!("{} {program} {manifest}", self.generation)
    }
}

/// What the publisher's code of `error` is.
fn code(error: &BuildError) -> &'static str {
    error.diagnostic(TARGET, TRIPLE).code().as_atom()
}

/// Holds `result` to a refusal under the code `expected`.
fn refused<T: std::fmt::Debug>(result: Outcome<T>, expected: &str, context: &str) {
    match result {
        Ok(value) => panic!("{context}: not refused: {value:?}"),
        Err(error) => assert_eq!(code(&error), expected, "{context}: {error}"),
    }
}

// ---------------------------------------------------------------------------
// A scratch project.

/// A project in a scratch directory of its own, removed with the value. The
/// directory holds the project, a file that must stay as it is, and the
/// files a test and its children signal each other with: all but the first
/// are outside the project.
struct Project {
    base: PathBuf,
    root: PathBuf,
}

impl Project {
    fn new(label: &str) -> Self {
        static SERIAL: AtomicUsize = AtomicUsize::new(0);
        let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
        let process = std::process::id();
        let name = format!("vibra-publication-{process}-{serial}-{label}");
        let base = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("project")).unwrap();
        // The real path: the publisher refuses an alias of the root.
        let base = base.canonicalize().unwrap();
        make_dir(&base.join("signals"));
        put(&base.join("outside.txt"), OUTSIDE);
        let root = base.join("project");
        Self { base, root }
    }

    /// The slot of the fixed binary and platform, with no protected root.
    fn slot(&self) -> Slot {
        Slot::new(&self.root, TARGET, TRIPLE, &[]).unwrap()
    }

    /// The directory of that slot.
    fn directory(&self) -> PathBuf {
        self.root.join(".vibra-build").join(KEY)
    }

    /// The directory of the generation `name`.
    fn generation(&self, name: &str) -> PathBuf {
        self.directory().join(name)
    }

    /// The executable of the generation `name`.
    fn executable(&self, name: &str) -> PathBuf {
        self.generation(name).join("program.exe")
    }

    /// The manifest of the generation `name`.
    fn manifest(&self, name: &str) -> PathBuf {
        self.generation(name).join("program.build.vibon")
    }

    fn current(&self) -> PathBuf {
        self.directory().join("current.vibon")
    }

    fn previous(&self) -> PathBuf {
        self.directory().join("previous.vibon")
    }

    fn lock(&self) -> PathBuf {
        self.directory().join("publish.lock")
    }

    /// The retirement record of the generation `name`.
    fn retired(&self, name: &str) -> PathBuf {
        self.directory().join(format!("retired-{name}.vibon"))
    }

    /// Where a test and its children leave each other files.
    fn signals(&self) -> PathBuf {
        self.base.join("signals")
    }

    /// Publishes `pair`, as the generation `name` when one is given.
    fn publish(&self, pair: &Pair, name: Option<&str>) -> Outcome<PathBuf> {
        let slot = self.slot();
        if let Some(name) = name {
            force_generation(name);
        }
        slot.publish_bytes(&pair.executable, &pair.manifest, |_| Ok(()))
    }

    /// Publishes `pair` as the generation `g(number)`, which must succeed.
    fn publishes(&self, pair: &Pair, number: u32) -> PathBuf {
        let name = g(number);
        match self.publish(pair, Some(&name)) {
            Ok(path) => {
                assert_eq!(path, self.executable(&name), "the forced name");
                path
            }
            Err(error) => panic!("publishing {name} failed: {error}"),
        }
    }

    /// Holds `executable` to be the program of a generation of this slot.
    fn holds(&self, executable: &Path) {
        assert!(executable.is_absolute(), "{}", executable.display());
        assert_eq!(executable.file_name().unwrap(), "program.exe");
        let slot = executable.parent().unwrap().parent().unwrap();
        assert_eq!(slot, self.directory());
    }

    /// What a fresh reader of the slot is given, read through its path while
    /// it holds the generation.
    fn selected(&self) -> Outcome<Option<Seen>> {
        let slot = self.slot();
        let Some(reader) = slot.read(None)? else {
            return Ok(None);
        };
        self.holds(reader.executable());
        let seen = Seen::at(reader.executable());
        reader.release()?;
        Ok(Some(seen))
    }

    /// What [`Self::selected`] gives, which must be no refusal.
    fn reads(&self, context: &str) -> Option<Seen> {
        match self.selected() {
            Ok(seen) => seen,
            Err(error) => panic!("{context}: the reader refused: {error}"),
        }
    }

    /// Holds the file outside the project to what it held at first.
    fn outside_is_intact(&self) {
        assert_eq!(contents(&self.base.join("outside.txt")), OUTSIDE);
    }
}

/// What a reader of this process that asks for the generation `name` is
/// given.
fn requested(project: &Project, name: &str) -> Option<Seen> {
    let slot = project.slot();
    let reader = slot.read(Some(name)).unwrap()?;
    let seen = Seen::at(reader.executable());
    reader.release().unwrap();
    Some(seen)
}

/// A project where a reader holds the first pair in generation one while
/// it is retired: B is previous in generation two, and A's bytes are
/// current in generation three.
fn retired(label: &str) -> (Project, Reader) {
    let project = Project::new(label);
    project.publishes(&first(), 1);
    let reader = project.slot().read(None).unwrap().unwrap();
    project.publishes(&second(), 2);
    project.publishes(&first(), 3);
    (project, reader)
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

/// A project whose current pair is the second, in generation two, and whose
/// previous is the first, in generation one.
fn replaced(label: &str) -> Project {
    let project = Project::new(label);
    project.publishes(&first(), 1);
    project.publishes(&second(), 2);
    project
}

/// Puts a complete pair that no selection names into the slot of `project`:
/// the first executable under another linker pin.
fn unselected(project: &Project) {
    let name = stage_name();
    if project.generation(&name).exists() {
        return;
    }
    let pair = repinned();
    make_dir(&project.generation(&name));
    put(&project.executable(&name), &pair.executable);
    put(&project.manifest(&name), &pair.manifest);
    runnable(&project.executable(&name));
}

/// Publishes `pair` through `slot`, and answers the path its budget was
/// shown.
fn budgeted(slot: &Slot, pair: &Pair) -> (Outcome<PathBuf>, Option<PathBuf>) {
    let shown = Rc::new(RefCell::new(None));
    let sink = Rc::clone(&shown);
    let result = slot.publish_bytes(&pair.executable, &pair.manifest, move |path| {
        *sink.borrow_mut() = Some(path.to_owned());
        Ok(())
    });
    (result, shown.take())
}

// ---------------------------------------------------------------------------
// The hook.

/// Silences the hook of this thread when dropped.
struct Hooked;

impl Drop for Hooked {
    fn drop(&mut self) {
        hook(|_| Ok(()));
    }
}

/// Announces every event of the publisher on this thread to `callback`,
/// until the answer is dropped.
fn hooked(callback: impl Fn(&str) -> Outcome<()> + 'static) -> Hooked {
    hook(callback);
    Hooked
}

/// Runs `run`, and answers the events it announced, in order.
fn recorded<T>(run: impl FnOnce() -> T) -> (T, Vec<String>) {
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&events);
    let guard = hooked(move |event| {
        sink.borrow_mut().push(event.to_owned());
        Ok(())
    });
    let result = run();
    drop(guard);
    (result, events.take())
}

/// The fault a test injects where `event` is announced: a failed file
/// operation.
fn injected(event: &str) -> BuildError {
    BuildError::Io {
        target: TARGET.to_owned(),
        triple: TRIPLE.to_owned(),
        action: "pass the fault at",
        path: PathBuf::from(event),
        message: MARKER.to_owned(),
    }
}

/// Runs `run` with the `nth` announcement of `event` failing, and answers
/// whether it was announced that often.
fn failing<T>(event: &str, nth: usize, run: impl FnOnce() -> T) -> (T, bool) {
    let event = event.to_owned();
    let count = Rc::new(Cell::new(0_usize));
    let seen = Rc::clone(&count);
    let guard = hooked(move |announced| {
        if announced != event {
            return Ok(());
        }
        seen.set(seen.get() + 1);
        if seen.get() == nth {
            return Err(injected(&event));
        }
        Ok(())
    });
    let result = run();
    drop(guard);
    (result, count.get() >= nth)
}

/// Where `event` is first announced.
fn position(events: &[String], event: &str) -> usize {
    let found = events.iter().position(|announced| announced == event);
    found.unwrap_or_else(|| panic!("no {event} in {events:?}"))
}

/// Which announcement of its event the one at `index` is, from one.
fn occurrence(events: &[String], index: usize) -> usize {
    let event = &events[index];
    let before = &events[..=index];
    before.iter().filter(|other| *other == event).count()
}

// ---------------------------------------------------------------------------
// Attempts, from the starts of the step's evidence.

/// Where an attempt starts: the columns of the interruption table of the
/// step's evidence, and one more whose attempt retires a generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Start {
    /// No slot: a first build.
    Empty,
    /// The first pair is current, and nothing is previous.
    Current,
    /// The current record is damaged and the first pair is previous. The
    /// second pair stays in its directory, which no record names.
    Damaged,
    /// The second pair is current and the first is previous, so the attempt
    /// displaces the first.
    Displacing,
}

/// One attempt to publish.
struct Attempt {
    /// What a reader is given before the attempt, and after one that
    /// selected nothing.
    old: Option<Seen>,
    /// The name of the pair the attempt publishes.
    pair: &'static str,
    /// The generation the attempt is told to use.
    name: String,
}

/// An attempt to publish the pair named `pair` as the generation `g(number)`.
fn attempt_of(old: Option<Seen>, pair: &'static str, number: u32) -> Attempt {
    Attempt {
        old,
        pair,
        name: g(number),
    }
}

impl Start {
    fn label(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Current => "current",
            Self::Damaged => "damaged",
            Self::Displacing => "displacing",
        }
    }

    /// Brings `project` to this start, and answers the attempt made from it.
    fn prepare(self, project: &Project) -> Attempt {
        let (a, b) = (first(), second());
        if self != Self::Empty {
            project.publishes(&a, 1);
        }
        if matches!(self, Self::Damaged | Self::Displacing) {
            project.publishes(&b, 2);
        }
        let one = Some(Seen::of(&g(1), &a));
        let two = Some(Seen::of(&g(2), &b));
        match self {
            Self::Empty => attempt_of(None, "second", 2),
            Self::Current => attempt_of(one, "second", 2),
            Self::Damaged => {
                put(&project.current(), GARBAGE);
                attempt_of(one, "second", 3)
            }
            Self::Displacing => attempt_of(two, "first", 3),
        }
    }

    /// Holds the generations of `project` to what a retry leaves, after an
    /// attempt from this start that did or did not reach its selection. A
    /// generation that a selection displaced is gone, and one that no
    /// selection ever displaced is never removed.
    fn settled(self, project: &Project, published: bool, context: &str) {
        let one = project.generation(&g(1)).exists();
        let two = project.generation(&g(2)).exists();
        match self {
            Self::Empty => {}
            Self::Current => assert_eq!(one, !published, "{context}: {}", g(1)),
            Self::Damaged => {
                assert_eq!(one, !published, "{context}: {}", g(1));
                let debris = Seen::at(&project.executable(&g(2)));
                assert_eq!(debris, Seen::of(&g(2), &second()), "{context}");
            }
            Self::Displacing => {
                assert!(!one, "{context}: {} is retired", g(1));
                assert_eq!(two, !published, "{context}: {}", g(2));
            }
        }
    }
}

/// Makes `attempt` in this process.
fn attempted(project: &Project, attempt: &Attempt) -> Outcome<PathBuf> {
    force_generation(&attempt.name);
    let pair = named(attempt.pair);
    let slot = Slot::new(&project.root, TARGET, TRIPLE, &[])?;
    slot.publish_bytes(&pair.executable, &pair.manifest, |_| Ok(()))
}

/// Makes `attempt`, calling `act` when `event` is first announced, and
/// answers whether it was.
fn interfered(
    project: &Project,
    attempt: &Attempt,
    event: &str,
    act: impl Fn() + 'static,
) -> (Outcome<PathBuf>, bool) {
    let event = event.to_owned();
    let done = Rc::new(Cell::new(false));
    let flag = Rc::clone(&done);
    let guard = hooked(move |announced| {
        if announced == event && !flag.get() {
            flag.set(true);
            act();
        }
        Ok(())
    });
    let result = attempted(project, attempt);
    drop(guard);
    (result, done.get())
}

/// The events of an undisturbed attempt from `start`, in order, each
/// operation after its `before.` announcement.
fn undisturbed(start: Start) -> Vec<String> {
    let project = Project::new(start.label());
    let attempt = start.prepare(&project);
    let (result, events) = recorded(|| attempted(&project, &attempt));
    let path = result.unwrap();
    assert_eq!(path, project.executable(&attempt.name), "{start:?}");
    let new = Seen::of(&attempt.name, &named(attempt.pair));
    assert_eq!(project.reads("undisturbed"), Some(new), "{start:?}");
    events
}

/// Retries `attempt` with nothing forced and nothing failing, and holds the
/// slot to what a successful replacement leaves: a fresh generation as
/// current, the pair a reader was given before as previous when the current
/// record named it, the previous record as it was otherwise, and no
/// retirement record. Answers the generation of the retry.
fn retried(project: &Project, attempt: &Attempt, context: &str) -> String {
    let before = project.reads(context);
    let current = found(&project.current());
    let previous = found(&project.previous());
    let directory = project.directory();
    let present = names(&directory);
    let pair = named(attempt.pair);
    let path = match project.publish(&pair, None) {
        Ok(path) => path,
        Err(error) => panic!("{context}: the retry failed: {error}"),
    };
    project.holds(&path);
    let name = generation_of(&path);
    assert!(!present.contains(&name), "{context}: {name} is not fresh");
    let chosen = Some(Seen::of(&name, &pair));
    assert_eq!(project.reads(context), chosen, "{context}: the retry");
    let record = selection(&name, &pair);
    let installed = contents(&project.current());
    assert_eq!(installed, record.as_bytes(), "{context}: current");
    let kept = before
        .as_ref()
        .is_some_and(|seen| selects(current.as_deref(), &seen.generation));
    let carried = if kept { current } else { previous };
    assert_eq!(found(&project.previous()), carried, "{context}: previous");
    let left = retirements(&directory);
    assert!(left.is_empty(), "{context}: {left:?} remain");
    name
}

// ---------------------------------------------------------------------------
// Other processes.

/// The variable that makes this binary a child of a test here, and names
/// what it does: `publish` or `read`.
const ROLE: &str = "VIBRA_PUBLICATION_CHILD";

/// The project root of a child.
const ROOT: &str = "VIBRA_PUBLICATION_ROOT";

/// The directory where a child and its test leave each other files.
const SIGNALS: &str = "VIBRA_PUBLICATION_SIGNALS";

/// The name of the pair a writing child publishes.
const PAIR: &str = "VIBRA_PUBLICATION_PAIR";

/// The generation a writing child is told to use, or a reading child asks
/// for.
const NAME: &str = "VIBRA_PUBLICATION_NAME";

/// The announcement after which a child ends at once, as `event#nth`.
const CRASH: &str = "VIBRA_PUBLICATION_CRASH";

/// The announcement at which a child waits to be resumed, as `event#nth`.
const PAUSE: &str = "VIBRA_PUBLICATION_PAUSE";

/// Set for a reading child that keeps its generation until it is told to
/// release it.
const HOLD: &str = "VIBRA_PUBLICATION_HOLD";

/// The exit status of a child that ended at its announcement.
const CRASHED: i32 = 86;

/// The exit status of a child that nobody resumed.
const ABANDONED: i32 = 87;

/// How long a child waits to be resumed, and a test for a child's signal.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long a test waits for a child to end.
const DEADLINE: Duration = Duration::from_secs(120);

/// Writes one line of a child's report.
fn say(text: &str) {
    println!("\nPUB {text}");
    std::io::stdout().flush().unwrap();
}

/// Creates the file `path`, which tells the other process where this one
/// is.
fn signal(path: &Path) {
    put(path, b"");
}

/// Waits for the other process to create `path`. A child that nobody
/// resumes ends.
fn resumed(path: &Path) {
    let until = Instant::now() + PATIENCE;
    while !path.exists() {
        if Instant::now() > until {
            std::process::exit(ABANDONED);
        }
        thread::sleep(Duration::from_millis(5));
    }
}

/// The other process of a test, when [`ROLE`] is set; nothing otherwise.
#[test]
fn child() {
    let Some(role) = std::env::var_os(ROLE) else {
        return;
    };
    let root = PathBuf::from(std::env::var_os(ROOT).unwrap());
    let signals = PathBuf::from(std::env::var_os(SIGNALS).unwrap());
    let name = std::env::var(NAME).ok();
    let crash = std::env::var(CRASH).ok();
    let pause = std::env::var(PAUSE).ok();
    let counts = RefCell::new(BTreeMap::<String, usize>::new());
    let pausing = signals.clone();
    hook(move |event| {
        let nth = {
            let mut counts = counts.borrow_mut();
            let count = counts.entry(event.to_owned()).or_insert(0);
            *count += 1;
            *count
        };
        let here = format!("{event}#{nth}");
        if crash.as_deref() == Some(here.as_str()) {
            // No unwinding and no cleanup: the parent reads the line, and
            // the operating system takes the locks.
            say(&format!("at {here}"));
            std::process::exit(CRASHED);
        }
        if pause.as_deref() == Some(here.as_str()) {
            signal(&pausing.join("paused"));
            resumed(&pausing.join("resume"));
        }
        Ok(())
    });
    let slot = Slot::new(&root, TARGET, TRIPLE, &[]).unwrap();
    match role.to_str() {
        Some("publish") => publishing(&slot, name.as_deref()),
        Some("read") => reading(&slot, name.as_deref(), &signals),
        _ => panic!("no role {role:?}"),
    }
}

/// A writing child: publishes the pair [`PAIR`] names.
fn publishing(slot: &Slot, name: Option<&str>) {
    let pair = named(&std::env::var(PAIR).unwrap());
    if let Some(name) = name {
        force_generation(name);
    }
    match slot.publish_bytes(&pair.executable, &pair.manifest, |_| Ok(())) {
        Ok(path) => say(&format!("published {}", path.display())),
        Err(error) => say(&format!("refused {}", code(&error))),
    }
}

/// A reading child: reads the generation `name`, or the selected one, and
/// keeps its hold until it is told to release it while [`HOLD`] is set.
fn reading(slot: &Slot, name: Option<&str>, signals: &Path) {
    let reader = match slot.read(name) {
        Ok(Some(reader)) => reader,
        Ok(None) => return say("none"),
        Err(error) => return say(&format!("refused {}", code(&error))),
    };
    let path = reader.executable().to_owned();
    say(&format!(
        "pair {} {}",
        Seen::at(&path).line(),
        path.display()
    ));
    if std::env::var_os(HOLD).is_some() {
        signal(&signals.join("held"));
        resumed(&signals.join("release"));
        // The path returned earlier still names the same two files.
        say(&format!("again {}", Seen::at(&path).line()));
    }
    match reader.release() {
        Ok(()) => say("released"),
        Err(error) => say(&format!("release refused {}", code(&error))),
    }
}

/// The file by which the child `label` and its test tell each other `name`.
fn mark(project: &Project, label: &str, name: &str) -> PathBuf {
    project.signals().join(label).join(name)
}

/// This binary as the child `label` of a test, in `role` over `project`.
fn child_of(role: &str, project: &Project, label: &str) -> Command {
    let signals = project.signals().join(label);
    std::fs::create_dir_all(&signals).unwrap();
    let test = concat!(module_path!(), "::child");
    let test = test.split_once("::").unwrap().1;
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env(ROLE, role)
        .env(ROOT, &project.root)
        .env(SIGNALS, signals);
    command
}

/// The child `writer` that makes `attempt`, and ends after the announcement
/// `crash` when one is given.
fn attempting(project: &Project, attempt: &Attempt, crash: Option<&str>) -> Command {
    let mut command = child_of("publish", project, "writer");
    command.env(PAIR, attempt.pair).env(NAME, &attempt.name);
    if let Some(crash) = crash {
        command.env(CRASH, crash);
    }
    command
}

/// A child of a test, killed with the value when it has not ended.
struct Running {
    child: Child,
    stdout: Option<thread::JoinHandle<Vec<u8>>>,
    stderr: Option<thread::JoinHandle<Vec<u8>>>,
}

/// How a child ended and what it reported.
#[derive(Debug)]
struct Ended {
    /// Its exit status, when it exited.
    status: Option<i32>,
    /// The lines of its report, in order.
    report: Vec<String>,
    /// Everything it wrote, for a message.
    shown: String,
}

/// Reads `pipe` to its end on a thread of its own.
fn drained(mut pipe: impl Read + Send + 'static) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        bytes
    })
}

/// What the reader of one stream of a child read.
fn collected(stream: Option<thread::JoinHandle<Vec<u8>>>) -> String {
    let bytes = stream.and_then(|stream| stream.join().ok());
    String::from_utf8_lossy(&bytes.unwrap_or_default()).into_owned()
}

/// The text of a line of a child's report, if `line` holds one.
fn reported(line: &str) -> Option<String> {
    let (_, text) = line.split_once("PUB ")?;
    Some(text.to_owned())
}

/// Starts `command` with its output kept.
fn started(command: &mut Command) -> Running {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    let stdout = child.stdout.take().map(drained);
    let stderr = child.stderr.take().map(drained);
    Running {
        child,
        stdout,
        stderr,
    }
}

/// Runs `command` to its end, which a deadline bounds.
fn ran(command: &mut Command) -> Ended {
    started(command).ended()
}

impl Running {
    /// Ends the child now: an abrupt death.
    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// Waits for the child to end. One that outlives [`DEADLINE`] is killed,
    /// and fails the test.
    fn ended(&mut self) -> Ended {
        let until = Instant::now() + DEADLINE;
        let mut late = false;
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status.code();
            }
            if Instant::now() > until {
                late = true;
                self.stop();
                break None;
            }
            thread::sleep(Duration::from_millis(5));
        };
        let stdout = collected(self.stdout.take());
        let stderr = collected(self.stderr.take());
        let shown = format!("status {status:?}\n{stdout}\n{stderr}");
        assert!(!late, "a child outlived its deadline: {shown}");
        let report = stdout.lines().filter_map(reported).collect();
        Ended {
            status,
            report,
            shown,
        }
    }

    /// Waits until the child created `path`. A child that ended without it,
    /// or that takes longer than [`PATIENCE`], fails the test.
    fn reaches(&mut self, path: &Path) {
        let until = Instant::now() + PATIENCE;
        while !path.exists() {
            let gone = self.child.try_wait().unwrap().is_some();
            if (gone && !path.exists()) || Instant::now() > until {
                self.stop();
                let ended = self.ended();
                panic!("no {}: {}", path.display(), ended.shown);
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The pair a child's report states after `word`.
fn stated(report: &[String], word: &str) -> Option<Seen> {
    let line = report.iter().find_map(|line| line.strip_prefix(word))?;
    let mut fields = line.split(' ');
    Some(Seen {
        generation: fields.next()?.to_owned(),
        executable: fields.next()?.to_owned(),
        manifest: fields.next()?.to_owned(),
    })
}

/// The path a writing child reported as published.
fn published(ended: &Ended) -> Option<PathBuf> {
    let lines = ended.report.iter();
    let mut paths = lines.filter_map(|line| line.strip_prefix("published "));
    paths.next().map(PathBuf::from)
}

/// What a reading child reported: its pair, no pair, or the code of its
/// refusal, be it of the read or of the release.
fn outcome(ended: &Ended) -> Result<Option<Seen>, String> {
    assert_eq!(ended.status, Some(0), "{}", ended.shown);
    let mut lines = ended.report.iter();
    let refusal = lines.find_map(|line| line.split_once("refused "));
    if let Some((_, why)) = refusal {
        return Err(why.to_owned());
    }
    let seen = stated(&ended.report, "pair ");
    let none = ended.report.iter().any(|line| line == "none");
    assert!(seen.is_some() != none, "{}", ended.shown);
    Ok(seen)
}

/// What a fresh process reading the slot of `project` reports, of the
/// generation `name` when one is given.
fn asked(project: &Project, name: Option<&str>) -> Result<Option<Seen>, String> {
    let mut command = child_of("read", project, "observer");
    if let Some(name) = name {
        command.env(NAME, name);
    }
    outcome(&ran(&mut command))
}

/// What a fresh process reading the slot of `project` is given. A refusal
/// fails the test.
fn observed(project: &Project) -> Option<Seen> {
    match asked(project, None) {
        Ok(seen) => seen,
        Err(why) => panic!("a fresh reader refused: {why}"),
    }
}
