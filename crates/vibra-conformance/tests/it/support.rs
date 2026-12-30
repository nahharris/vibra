//! Helpers shared by the test modules.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use vibra_build::{BuildError, LinkTools};
use vibra_conformance::differential::Executables;
use vibra_conformance::parity::ExecutableIndex;
use vibra_conformance::{Corpus, corpus_root};

pub(crate) use vibra_conformance::workspace_root;

/// The committed corpus as its discovery gives it. It is discovered once in
/// this process, whichever test asks first: discovery resolves every declared
/// file of every case, and no test changes a committed case, so each further
/// discovery would read the same files to the same answer.
fn discovered() -> &'static Corpus {
    static COMMITTED: OnceLock<Corpus> = OnceLock::new();
    COMMITTED.get_or_init(|| {
        Corpus::discover(corpus_root()).expect("the committed corpus loads")
    })
}

/// The committed corpus: a copy of the one discovery of this process
/// ([`discovered`]). A corpus a test writes is discovered by that test.
pub(crate) fn committed_corpus() -> Corpus {
    discovered().clone()
}

/// Which cases of the committed corpus are executable, and what each case a
/// test asked about uses. Every candidate case is checked once in this process
/// and each executable case is lowered once, whichever tests ask: both answers
/// depend on the committed files alone.
pub(crate) fn committed_index() -> &'static ExecutableIndex<'static> {
    static INDEX: OnceLock<ExecutableIndex<'static>> = OnceLock::new();
    INDEX.get_or_init(|| ExecutableIndex::from_corpus(discovered()))
}

/// Every `.rs` file below `directory`, appended to `found`.
pub(crate) fn rust_sources(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(directory).expect("readable source directory") {
        let path = entry.expect("readable directory entry").path();
        if path.is_dir() {
            rust_sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// A fresh, empty directory under the target's scratch directory, named after
/// `name` and unique within this run.
pub(crate) fn scratch_directory(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "{name}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if directory.exists() {
        std::fs::remove_dir_all(&directory).expect("remove a stale scratch directory");
    }
    std::fs::create_dir_all(&directory).expect("create a scratch directory");
    directory
}

/// A script at `name` in `directory` that a process can be started from: a
/// command file with the text `command` where the platform runs those, and
/// elsewhere a script of its shell with the text `shell`. Of the shell's, a
/// child process writes the file that is started: one this process wrote may be
/// busy, held open by a child another thread is starting.
pub(crate) fn script(
    directory: &Path,
    name: &str,
    command: &str,
    shell: &str,
) -> PathBuf {
    #[cfg(windows)]
    {
        let _ = shell;
        let program = directory.join(format!("{name}.cmd"));
        std::fs::write(&program, command).expect("the program");
        program
    }
    #[cfg(not(windows))]
    {
        let _ = command;
        let source = directory.join(format!("{name}.sh"));
        std::fs::write(&source, format!("#!/bin/sh\n{shell}")).expect("the script");
        let program = directory.join(name);
        let installed = std::process::Command::new("/usr/bin/install")
            .args(["-m", "755"])
            .args([&source, &program])
            .status()
            .expect("`install` starts");
        assert!(installed.success(), "the script is installed");
        program
    }
}

/// `text` as one word of a shell script.
pub(crate) fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// The prefix of the directory of [`shared_executables`].
const SHARED: &str = "native-shared-";

/// The file a process holds locked while its [`shared_executables`] are in use.
const OWNER: &str = "owner.lock";

/// The executables every test of this process shares that only observes cases
/// of the committed corpus: each case is linked once for the whole run,
/// whichever test asks first, and each test still runs it itself. A test that
/// counts builds or runs, reads its build directory, or gives its own tools or
/// deadline makes executables of its own.
///
/// They are built in a directory of this process, which is locked while it
/// runs; the next process removes the directory of each process that holds no
/// lock any more.
pub(crate) fn shared_executables() -> &'static Executables {
    static SHARED_EXECUTABLES: OnceLock<(Executables, File)> = OnceLock::new();
    &SHARED_EXECUTABLES
        .get_or_init(|| {
            let scratch = Path::new(env!("CARGO_TARGET_TMPDIR"));
            remove_unowned(scratch);
            let directory = scratch.join(format!("{SHARED}{}", std::process::id()));
            std::fs::create_dir_all(&directory).expect("create the shared directory");
            let owner =
                File::create(directory.join(OWNER)).expect("create the owner lock");
            owner.lock().expect("lock the shared directory");
            (Executables::new(directory), owner)
        })
        .0
}

/// Removes each shared directory below `scratch` whose process ended: its lock
/// can be taken.
fn remove_unowned(scratch: &Path) {
    let Ok(entries) = std::fs::read_dir(scratch) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with(SHARED) {
            continue;
        }
        let ended = File::open(entry.path().join(OWNER))
            .is_ok_and(|owner| owner.try_lock().is_ok());
        if ended {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// The link tools of a machine that has none, which is one answer on every host.
/// How each host looks for its own is `vibra-build`'s to test.
pub(crate) fn no_link_tools() -> Result<LinkTools, BuildError> {
    Err(BuildError::MissingLinkTool {
        tool: "linker",
        searched: Vec::new(),
    })
}

/// Writes `contents` at `relative` below `root`, creating directories.
pub(crate) fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create a fixture directory");
    }
    std::fs::write(&path, contents).expect("write a fixture file");
}

/// The case of [`unavailable_root`].
pub(crate) const UNAVAILABLE_ROOT: &str = "V2-RUNTIME-root-not-observed";

/// How the answer of the stepper and of native code for it starts.
pub(crate) const NOT_OBSERVED: &str = "not observed: a result of type ";

/// Writes the case [`UNAVAILABLE_ROOT`] and its rule below `base`, and answers
/// the root of its cases. The interpreter matches it. The other executors have
/// no observation of its result, a list of `Never`, and say so before anything
/// is built or run.
pub(crate) fn unavailable_root(base: &Path) -> PathBuf {
    let id = UNAVAILABLE_ROOT;
    write(base, "rules.tsv", &rules(&[(id, "active")]));
    let directory = format!("cases/RUNTIME/{id}");
    write(
        base,
        &format!("{directory}/case.toml"),
        &format!(
            "id = \"{id}\"\n\
             rule = \"{id}\"\n\
             profile = \"interpreterV2\"\n\
             operation = \"interpret\"\n\
             description = \"07-diagnostics-and-conformance.md#differential-execution\"\n\
             \n\
             [inputs]\n\
             source = \"main.vib\"\n\
             entry = '@app.main.main'\n\
             \n\
             [expect]\n\
             verdict = \"accepted\"\n\
             result = \"result.vibon\"\n"
        ),
    );
    write(
        base,
        &format!("{directory}/main.vib"),
        "fn main returns r: (List Never) do return [] endfn\n",
    );
    write(
        base,
        &format!("{directory}/result.vibon"),
        "{format = @value.v2 typeInfo = {kind = @list arguments = [@never]} value = {kind = @list values = []}}\n",
    );
    base.join("cases")
}
/// The header of the rule index followed by one row per `(identity, status)`.
pub(crate) fn rules(rows: &[(&str, &str)]) -> String {
    let mut text = format!("{}\n", vibra_conformance::RULES_HEADER);
    for (identity, status) in rows {
        text.push_str(&format!(
            "{identity}\t{status}\t07-diagnostics-and-conformance.md#conformance-corpus\n"
        ));
    }
    text
}

/// A valid `reader` case manifest for `id` addressing `rule`, whose input is
/// `input.vibon`.
pub(crate) fn reader_case(id: &str, rule: &str) -> String {
    format!(
        "id = \"{id}\"\n\
         rule = \"{rule}\"\n\
         profile = \"readerV2\"\n\
         operation = \"reader\"\n\
         description = \"07-diagnostics-and-conformance.md#conformance-corpus\"\n\
         \n\
         [inputs]\n\
         data = [\"input.vibon\"]\n\
         \n\
         [expect]\n\
         verdict = \"accepted\"\n"
    )
}
