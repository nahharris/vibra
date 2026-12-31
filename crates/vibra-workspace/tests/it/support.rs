//! Temporary project trees, links, and the documents the tests write. The
//! tests of `vibra-cli` include this file with `#[path]` for `TempDir` and
//! `LIBRARY`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use vibra_diagnostics::{Diagnostic, DiagnosticCode};
use vibra_workspace::{Discovery, Mode, RealTree, SourceSnapshot};

/// A counter, not the clock, makes a name unique within the process.
static NEXT: AtomicU64 = AtomicU64::new(0);

/// The library project of the tests, with the root `src/app`.
pub(crate) const LIBRARY: &str = "{format = @project.v2 package = {name = \"hello\" version = \"0.1.0\"} targets = [{name = @app kind = @lib root = \"src/app\"}] dependencies = [=]}";

/// A temporary directory, removed on drop.
pub(crate) struct TempDir {
    path: PathBuf,
}

impl TempDir {
    /// A fresh directory under the canonical temporary directory.
    pub(crate) fn new(label: &str) -> Self {
        let serial = NEXT.fetch_add(1, Ordering::Relaxed);
        let parent =
            fs::canonicalize(std::env::temp_dir()).expect("temporary directory");
        let path =
            parent.join(format!("vibra-ws-{label}-{}-{serial}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create the directory");
        Self { path }
    }

    /// A project: `project.vibon` holds `document`, and each of `files` is a
    /// relative path and its content. A path ending in `/` is a directory.
    pub(crate) fn project(label: &str, document: &str, files: &[(&str, &str)]) -> Self {
        let directory = Self::new(label);
        directory.write("project.vibon", document);
        for (path, contents) in files {
            if let Some(path) = path.strip_suffix('/') {
                fs::create_dir_all(directory.path.join(path)).expect("directory");
            } else {
                directory.write(path, contents);
            }
        }
        directory
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn join(&self, relative: &str) -> PathBuf {
        self.path.join(relative)
    }

    pub(crate) fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path.join(relative)).expect("a readable fixture")
    }

    pub(crate) fn write(&self, relative: &str, contents: &str) {
        let path = self.path.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent directory");
        }
        fs::write(path, contents).expect("fixture file");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// A directory link at `link` to `target`: a symbolic link on Unix and a
/// junction, which needs no privilege, on Windows.
pub(crate) fn link_directory(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).expect("directory link");
    #[cfg(windows)]
    {
        // mklink does not take the verbatim \\?\ prefix.
        let plain = |path: &Path| {
            let text = path.display().to_string();
            text.strip_prefix(r"\\?\")
                .map_or(text.clone(), str::to_owned)
        };
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(plain(link))
            .arg(plain(target))
            .output()
            .expect("run mklink");
        assert!(status.status.success(), "mklink /J failed: {status:?}");
    }
}

/// A file link at `link` to `target`.
pub(crate) fn link_file(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).expect("file link");
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(target, link)
        .expect("a file symbolic link (Windows needs developer mode or elevation)");
}

/// The snapshot of the project at `root`, or its diagnostics.
pub(crate) fn capture(root: &Path) -> Result<SourceSnapshot, Vec<Diagnostic>> {
    let captured =
        SourceSnapshot::capture(&RealTree::new(), root, Discovery::Exact, Mode::Shared);
    if let Some(hold) = captured.hold {
        hold.release();
    }
    captured.snapshot
}

/// The codes and source identities of a failure.
pub(crate) fn faults(
    diagnostics: &[Diagnostic],
) -> Vec<(DiagnosticCode, Option<String>)> {
    diagnostics
        .iter()
        .map(|diagnostic| {
            (diagnostic.code(), diagnostic.source_id().map(str::to_owned))
        })
        .collect()
}

/// The failure of `result`, which must have failed.
pub(crate) fn failure<T: std::fmt::Debug>(
    result: Result<T, Vec<Diagnostic>>,
) -> Vec<Diagnostic> {
    result.expect_err("the step fails")
}

/// The environment variables that make a test's `kill_child` the body of a
/// child process: the seam it is ended at, and the tree it writes.
pub(crate) const KILL_SEAM: &str = "VIBRA_WORKSPACE_KILL_SEAM";
pub(crate) const KILL_TREE: &str = "VIBRA_WORKSPACE_KILL_TREE";

/// The line a child prints once it holds its locks at the seam. The test
/// harness may print the child test's name on the same line before it.
pub(crate) const AT_SEAM: &str = "AT SEAM";

/// The start of the line a child prints for each directory it creates, and
/// the line it would print had its write returned.
pub(crate) const CREATED: &str = "CREATED ";
pub(crate) const RETURNED: &str = "RETURNED";

/// Runs the test `child` of this binary on `tree` at `seam` in a child
/// process started by `start`, waits at most `deadline` until it holds its
/// locks there, shows that it does (a capture of `tree` is
/// `@project.busy`), and has the operating system end it: the lines the
/// child printed. `None`, with the `NOT RUN` line written to standard
/// error, when the child cannot be started.
pub(crate) fn killed_at(
    child: &str,
    seam: &str,
    tree: &Path,
    deadline: std::time::Duration,
    start: impl FnOnce(&mut std::process::Command) -> std::io::Result<std::process::Child>,
) -> Option<Vec<String>> {
    use std::io::{BufRead, Write as _};
    let program = match std::env::current_exe() {
        Ok(program) => program,
        Err(error) => {
            let _ = writeln!(
                std::io::stderr(),
                "NOT RUN: the test binary cannot be named to start a child: {error}"
            );
            return None;
        }
    };
    let mut command = std::process::Command::new(program);
    command
        .args([child, "--exact", "--nocapture", "--test-threads=1"])
        .env(KILL_SEAM, seam)
        .env(KILL_TREE, tree)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    let mut process = match start(&mut command) {
        Ok(process) => process,
        Err(error) => {
            let _ = writeln!(
                std::io::stderr(),
                "NOT RUN: this platform starts no child process here: {error}"
            );
            return None;
        }
    };
    let stdout = process.stdout.take().expect("the child's output");
    let (line, lines) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for read in std::io::BufReader::new(stdout).lines() {
            let Ok(read) = read else { break };
            if line.send(read).is_err() {
                break;
            }
        }
    });
    let started = std::time::Instant::now();
    let mut seen: Vec<String> = Vec::new();
    while !seen.iter().any(|read| read.ends_with(AT_SEAM)) {
        let left = deadline.saturating_sub(started.elapsed());
        match lines.recv_timeout(left) {
            Ok(read) => seen.push(read),
            Err(_) => {
                let _ = process.kill();
                let _ = process.wait();
                panic!(
                    "waited {deadline:?} for the child at {seam}; it printed {seen:?}"
                );
            }
        }
    }
    let held = vibra_workspace::WorkspaceCapture::capture(tree, Discovery::Exact);
    let codes = held
        .diagnostics()
        .iter()
        .map(Diagnostic::code)
        .collect::<Vec<_>>();
    process.kill().expect("the operating system ends the child");
    let status = loop {
        if let Some(status) = process.try_wait().expect("the child's status") {
            break status;
        }
        assert!(
            started.elapsed() < deadline * 2,
            "the child at {seam} did not end"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    seen.extend(lines.recv_timeout(deadline));
    seen.extend(lines.try_iter());
    assert_eq!(
        codes,
        [DiagnosticCode::ProjectBusy],
        "the child held its locks"
    );
    assert!(!status.success(), "{status:?}");
    assert!(!seen.iter().any(|read| read.contains(RETURNED)), "{seen:?}");
    Some(seen)
}
