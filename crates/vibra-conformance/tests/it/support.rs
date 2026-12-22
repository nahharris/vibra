//! Helpers shared by the test modules.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use vibra_conformance::differential::Executables;

pub(crate) use vibra_conformance::workspace_root;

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

/// Writes `contents` at `relative` below `root`, creating directories.
pub(crate) fn write(root: &Path, relative: &str, contents: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create a fixture directory");
    }
    std::fs::write(&path, contents).expect("write a fixture file");
}

/// A corpus of one `workspaceRun` case whose entry reaches a row no executor
/// but the interpreter has: `V2-RUNTIME-run-hello` with a list converted to a
/// dict, bound to `dict.fromList`. Its expectation is that of the case it was
/// copied from, so it is for tests that a refusal ends before a comparison.
pub(crate) fn refused_run() -> vibra_conformance::Corpus {
    let id = "V2-RUNTIME-run-hello";
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/RUNTIME")
        .join(id);
    let base = scratch_directory("refused-run");
    write(&base, "rules.tsv", &rules(&[(id, "active")]));
    for file in [
        "case.toml",
        "target-run.vibon",
        "tree/project.vibon",
        "tree/src/hello/main.vib",
    ] {
        let text =
            std::fs::read_to_string(from.join(file)).expect("a file of the case");
        let refused = text.replace(
            "    return ExitCode(0u8)",
            "    let _: Dict(U8 U8) be From.convert([{1u8 2u8}]) endlet\n    return ExitCode(0u8)",
        );
        assert_eq!(refused != text, file.ends_with(".vib"), "{file}");
        write(&base, &format!("cases/RUNTIME/{id}/{file}"), &refused);
    }
    vibra_conformance::Corpus::discover(base.join("cases")).expect("the copy loads")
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
