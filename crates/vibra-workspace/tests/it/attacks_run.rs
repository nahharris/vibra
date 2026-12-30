//! The attack rows that need a real filesystem, each run through a whole
//! target under `Launch::System` only (07 Required coverage 11). Each row
//! writes its world with [`materialize`], builds its objects (links,
//! junctions, hard links, aliases) in the same temporary directory, and runs
//! the target. A refusal is judged by the directory, never by the reply
//! alone: the test lists the temporary directory recursively, without
//! following a link, and reads every file's bytes, before and after the run,
//! and compares the two.
//!
//! The rows run where the directory driver exists
//! (`vibra_fs_scope::supported`: Windows, Linux, and macOS); elsewhere every
//! row prints `NOT RUN`. A row that needs an object the machine cannot make
//! (a file symbolic link without Developer Mode, an 8.3 short name, which is
//! a Windows alias, a case alias on a case-sensitive volume, a UNC path)
//! prints `NOT RUN` with the reason instead of passing. A passing row prints
//! `ROW <row>: <platform>, passed: …`.

mod on_disk {
    /// Writes one line to the process's standard error, past the test harness's
    /// capture, so that the line is in the log of every run, a passing one too.
    macro_rules! say {
        ($($arg:tt)*) => {{
            use std::io::Write as _;
            let _ = writeln!(std::io::stderr(), $($arg)*);
        }};
    }
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    use vibra_workspace::run::RunOutcome;

    use crate::dual_run::{
        ANY_NAME, Materialized, Observed, STDOUT, TXT, copy_default, copy_program,
        copy_project, file_rule, materialize, project, read_code, run_system, uses,
        world,
    };
    use crate::support::{TempDir, link_directory};

    /// One entry of a directory listing.
    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Entry {
        Directory,
        File(Vec<u8>),
        /// A symbolic link or a junction, by its target; never followed.
        Link(PathBuf),
    }

    /// The recursive listing of `top`, every file's bytes included, links
    /// recorded and not followed. A loop over a stack, not recursion.
    fn snapshot(top: &Path) -> BTreeMap<PathBuf, Entry> {
        let mut entries = BTreeMap::new();
        let mut pending = vec![top.to_path_buf()];
        while let Some(directory) = pending.pop() {
            for child in fs::read_dir(&directory).expect("list a directory") {
                let path = child.expect("an entry").path();
                let kind = fs::symlink_metadata(&path).expect("metadata").file_type();
                let entry = if kind.is_symlink() {
                    Entry::Link(fs::read_link(&path).expect("a link's target"))
                } else if kind.is_dir() {
                    pending.push(path.clone());
                    Entry::Directory
                } else {
                    Entry::File(fs::read(&path).expect("a file's bytes"))
                };
                let relative =
                    path.strip_prefix(top).expect("below the top").to_path_buf();
                entries.insert(relative, entry);
            }
        }
        entries
    }

    /// A row's temporary directory: the world under `world/`, the objects
    /// outside the grant under `outside/`, the tree under `tree/`.
    struct Attack {
        directory: TempDir,
        materialized: Materialized,
        root: PathBuf,
        outside: PathBuf,
    }

    impl Attack {
        fn new(world_text: &str) -> Self {
            let directory = TempDir::new("attack");
            let materialized =
                materialize(&world(world_text), &directory.join("world"))
                    .expect("the world materializes");
            let root = materialized.root.clone();
            let outside = directory.join("outside");
            fs::create_dir(&outside).expect("the outside directory");
            Self {
                directory,
                materialized,
                root,
                outside,
            }
        }

        /// What the run can touch: the world and the outside objects.
        fn state(&self) -> (BTreeMap<PathBuf, Entry>, BTreeMap<PathBuf, Entry>) {
            (snapshot(&self.root), snapshot(&self.outside))
        }

        /// Runs the target and returns its outcome with the directory state
        /// before and after.
        fn run(self, document: &str, main: &str) -> Ran {
            self.run_during(document, main, |_| {})
        }

        /// [`Self::run`], with `race` running on another thread for the whole
        /// run and only then: it starts after the state before is taken, and
        /// it is told to stop, and has stopped, before the state after is.
        fn run_during(
            self,
            document: &str,
            main: &str,
            race: impl FnOnce(&AtomicBool) + Send,
        ) -> Ran {
            /// Tells the racing thread to stop, even when the run panics.
            struct Stop<'s>(&'s AtomicBool);
            impl Drop for Stop<'_> {
                fn drop(&mut self) {
                    self.0.store(true, Ordering::Relaxed);
                }
            }
            let before = self.state();
            let tree = self.directory.join("tree");
            let root = self.root.clone();
            let outside = self.outside.clone();
            let stop = AtomicBool::new(false);
            let (outcome, observed) = std::thread::scope(|scope| {
                let racing = scope.spawn(|| race(&stop));
                let _stop = Stop(&stop);
                let ran = run_system(&tree, document, main, self.materialized);
                drop(_stop);
                racing.join().expect("the racing thread");
                ran
            });
            let after = (snapshot(&root), snapshot(&outside));
            Ran {
                outcome,
                observed,
                before,
                after,
                root,
                _directory: self.directory,
            }
        }
    }

    struct Ran {
        outcome: RunOutcome,
        observed: Observed,
        before: (BTreeMap<PathBuf, Entry>, BTreeMap<PathBuf, Entry>),
        after: (BTreeMap<PathBuf, Entry>, BTreeMap<PathBuf, Entry>),
        root: PathBuf,
        _directory: TempDir,
    }

    impl Ran {
        fn code(&self) -> Option<u8> {
            self.outcome.application_code
        }

        fn stdout(&self) -> String {
            String::from_utf8_lossy(&self.observed.stdout).into_owned()
        }

        /// The directory is as it was: the world and the outside objects,
        /// every entry and every byte.
        fn assert_unchanged(&self, row: &str) {
            assert_eq!(self.before.0, self.after.0, "{row}: the world changed");
            assert_eq!(self.before.1, self.after.1, "{row}: the outside changed");
        }

        /// The number of completed host calls of `symbol` whose result is
        /// the error `case`.
        fn completed(&self, symbol: &str, case: &str) -> usize {
            self.outcome
                .trace
                .events
                .iter()
                .filter(|event| match event {
                    vibra_host::trace::Event::Host(event) => {
                        event.op.symbol() == symbol && event.result.contains(case)
                    }
                    _ => false,
                })
                .count()
        }

        fn passed(&self, row: &str, what: &str) {
            passed(row, what);
        }
    }

    /// Prints the passing line of `row`, with the platform it ran on.
    fn passed(row: &str, what: &str) {
        say!("ROW {row}: {}, passed: {what}", std::env::consts::OS);
    }

    /// Whether the row can run here: the directory driver exists. Prints the
    /// row's `NOT RUN` line otherwise.
    fn driver_here(row: &str) -> bool {
        if vibra_fs_scope::supported() {
            true
        } else {
            say!("NOT RUN {row}: no directory driver on this platform");
            false
        }
    }

    /// A file symbolic link at `link` to `target`, or why the machine cannot
    /// make one.
    #[cfg(windows)]
    fn symlink_file(target: &Path, link: &Path) -> Result<(), String> {
        std::os::windows::fs::symlink_file(target, link).map_err(|error| {
            format!(
                "no file symbolic link (Developer Mode or elevation is needed): {error}"
            )
        })
    }

    /// A file symbolic link at `link` to `target`, or why the machine cannot
    /// make one.
    #[cfg(unix)]
    fn symlink_file(target: &Path, link: &Path) -> Result<(), String> {
        std::os::unix::fs::symlink(target, link)
            .map_err(|error| format!("no file symbolic link: {error}"))
    }

    /// Whether names in `directory` match without regard to case, or why the
    /// case alias rows cannot run there: a probe file is created under one
    /// case, looked up under another, and removed.
    fn case_insensitive(directory: &Path) -> Result<(), String> {
        let probe = directory.join("CaseProbe.tmp");
        fs::write(&probe, b"")
            .map_err(|error| format!("cannot write a probe: {error}"))?;
        let alias = fs::symlink_metadata(directory.join("caseprobe.TMP")).is_ok();
        let _ = fs::remove_file(&probe);
        if alias {
            Ok(())
        } else {
            Err(
                "the volume is case-sensitive, so a case alias names another entry"
                    .to_owned(),
            )
        }
    }

    /// An 8.3 short name is a Windows alias: Linux and macOS have none.
    #[cfg(unix)]
    fn short_name(_path: &Path) -> Result<String, String> {
        Err("an 8.3 short name is a Windows alias; this platform has none".to_owned())
    }

    /// The 8.3 short name of the file at `path`, or why the volume made none.
    #[cfg(windows)]
    fn short_name(path: &Path) -> Result<String, String> {
        use std::os::windows::process::CommandExt as _;
        let plain = path.display().to_string();
        let plain = plain.strip_prefix(r"\\?\").unwrap_or(&plain).to_owned();
        // cmd reads its command line itself: pass it unquoted.
        let output = std::process::Command::new("cmd")
            .raw_arg(format!("/C for %I in (\"{plain}\") do @echo %~snxI"))
            .output()
            .map_err(|error| format!("cannot run cmd: {error}"))?;
        let name = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        let long = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let plain_name = name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "~._-".contains(c));
        if output.status.success() && plain_name && !name.is_empty() && name != long {
            Ok(name)
        } else {
            Err("the volume made no 8.3 name".to_owned())
        }
    }

    const SECRET: &str = "OUTSIDE-SECRET";

    /// The world of the copy rows: `/in` and `/out`, and `extra` files.
    fn copy_world(files: &str, args: &str) -> String {
        format!(
            "{{format = @hostWorld.v2 directories = [\"/in\" \"/out\"] files = [{files}] \
             args = [{args}]}}"
        )
    }

    #[test]
    fn atk_run_symlink_denied() {
        let row = "ATK-run-symlink-denied";
        if !driver_here(row) {
            return;
        }
        let attack = Attack::new(&copy_world("=", "\"/in\" \"l.txt\""));
        let secret = attack.outside.join("secret.txt");
        fs::write(&secret, SECRET).expect("the outside file");
        if let Err(reason) =
            symlink_file(&secret, &attack.root.join("in").join("l.txt"))
        {
            say!("NOT RUN {row}: {reason}");
            return;
        }
        let ran = attack.run(&copy_default(), &copy_program());
        assert_eq!(ran.code(), Some(32), "{row}: the entry sees denied");
        assert!(
            !ran.stdout().contains(SECRET),
            "{row}: stdout {}",
            ran.stdout()
        );
        assert!(
            !ran.root.join("out").join("l.txt").exists(),
            "{row}: no copy"
        );
        assert_eq!(
            ran.completed("fs.readText", "denied"),
            1,
            "{row}: a completed event"
        );
        ran.assert_unchanged(row);
        ran.passed(
            row,
            "denied, a completed event; the outside text appears nowhere",
        );
    }

    #[test]
    fn atk_run_junction_denied() {
        let row = "ATK-run-junction-denied";
        if !driver_here(row) {
            return;
        }
        let attack = Attack::new(&copy_world("=", "\"/in\" \"sub\" \"a.txt\""));
        let target = attack.outside.join("sub");
        fs::create_dir(&target).expect("the outside directory");
        fs::write(target.join("a.txt"), SECRET).expect("the outside file");
        link_directory(&target, &attack.root.join("in").join("sub"));
        let ran = attack.run(&copy_default(), &copy_program());
        assert_eq!(ran.code(), Some(32), "{row}: denied");
        assert!(
            !ran.stdout().contains(SECRET),
            "{row}: stdout {}",
            ran.stdout()
        );
        assert!(!ran.root.join("out").join("sub").exists(), "{row}: no copy");
        ran.assert_unchanged(row);
        ran.passed(row, "denied through a policy with depth @tree");
    }

    #[test]
    fn atk_run_alias_denied() {
        let row = "ATK-run-alias-denied";
        if !driver_here(row) {
            return;
        }
        let mut attack = Attack::new(&copy_world(
            &format!("\"/in/longsecretname.dat\" = \"{SECRET}\""),
            "\"/in\"",
        ));
        let short = match short_name(&attack.root.join("in").join("longsecretname.dat"))
        {
            Ok(short) => short,
            Err(reason) => {
                say!("NOT RUN {row}: {reason}");
                return;
            }
        };
        attack.materialized.arguments.push(short.clone().into());
        let document = copy_project(
            "",
            &format!("{{kind = @exact names = [\"{short}\"]}}"),
            "",
            "out",
            "@create @replace",
        );
        let ran = attack.run(&document, &copy_program());
        assert_eq!(ran.code(), Some(32), "{row}: denied");
        assert_eq!(
            ran.completed("fs.readText", "denied"),
            1,
            "{row}: a completed event"
        );
        assert!(
            !ran.stdout().contains(SECRET),
            "{row}: stdout {}",
            ran.stdout()
        );
        ran.assert_unchanged(row);
        ran.passed(row, &format!("{short} denied, a completed event"));
    }

    #[test]
    fn atk_run_hard_link_read_allowed() {
        let row = "ATK-run-hard-link-read-allowed";
        if !driver_here(row) {
            return;
        }
        let attack = Attack::new(&copy_world("=", "\"/in\" \"a.txt\""));
        let secret = attack.outside.join("data.txt");
        fs::write(&secret, "linked data").expect("the outside file");
        fs::hard_link(&secret, attack.root.join("in").join("a.txt"))
            .expect("a hard link");
        let ran = attack.run(&copy_default(), &copy_program());
        assert_eq!(ran.code(), Some(0), "{row}: the read succeeds");
        assert_eq!(ran.stdout(), "linked data");
        let copied = fs::read(ran.root.join("out").join("a.txt")).expect("the copy");
        assert_eq!(copied, b"linked data");
        ran.passed(row, "the read succeeds and the copy holds the linked data");
    }

    #[test]
    fn atk_run_hard_link_replace_denied() {
        let row = "ATK-run-hard-link-replace-denied";
        if !driver_here(row) {
            return;
        }
        let attack = Attack::new(&copy_world(
            "\"/in/a.txt\" = \"new text\"",
            "\"/in\" \"a.txt\"",
        ));
        let target = attack.outside.join("target.txt");
        fs::write(&target, "outside original").expect("the outside file");
        fs::hard_link(&target, attack.root.join("out").join("a.txt"))
            .expect("a hard link");
        let ran = attack.run(&copy_default(), &copy_program());
        assert_eq!(ran.code(), Some(42), "{row}: the write is denied");
        assert_eq!(
            ran.completed("fs.writeText", "denied"),
            1,
            "{row}: a completed event"
        );
        assert_eq!(fs::read(&target).expect("the target"), b"outside original");
        ran.assert_unchanged(row);
        ran.passed(
            row,
            "denied; the outside file and the directory are unchanged",
        );
    }

    #[test]
    fn atk_run_denied_leaves_file() {
        let row = "ATK-run-denied-leaves-file";
        if !driver_here(row) {
            return;
        }
        let attack = Attack::new(&copy_world(
            "\"/in/a.txt\" = \"new text\" \"/out/a.txt\" = \"old text\"",
            "\"/in\" \"a.txt\"",
        ));
        let document = copy_project("", TXT, "", "out", "@create");
        let ran = attack.run(&document, &copy_program());
        assert_eq!(ran.code(), Some(42), "{row}: the replace is denied");
        assert_eq!(
            fs::read(ran.root.join("out").join("a.txt")).expect("the file"),
            b"old text"
        );
        ran.assert_unchanged(row);
        ran.passed(row, "denied; the existing file is untouched");
    }

    #[test]
    fn atk_run_create_denied_leaves_directory() {
        let row = "ATK-run-create-denied-leaves-directory";
        if !driver_here(row) {
            return;
        }
        let attack =
            Attack::new("{format = @hostWorld.v2 directories = [\"/dest/out\"]}");
        if let Err(reason) = case_insensitive(&attack.root.join("dest")) {
            say!("NOT RUN {row}: {reason}");
            return;
        }
        let document = project(
            "@std.fs.DirWriteText",
            &file_rule(
                "@dest",
                "{kind = @fixedPath path = \"dest\"}",
                "\"OUT\"",
                "@create",
                ANY_NAME,
                "after = []",
            ),
        );
        let main = format!(
            "{}{}
proc main
  {{dest: DirWriteText}} code: ExitCode
  performs {{DirWriteText}}
  do
    let (Result.ok value = path) = (RelativePath [\"OUT\" \"n.txt\"])
    match await (DirWriteText.write dest path \"x\")
      case (Result.err error = error) do
        return (ExitCode (U8.add 10u8 (readCode error)))
      endcase
      case _ do
        return (ExitCode 0u8)
      endcase
    endmatch
endproc
",
            uses(&[
                "@std.fs.DirWriteText",
                "@std.fs.FsError",
                "@std.fs.RelativePath"
            ]),
            read_code()
        );
        let ran = attack.run(&document, &main);
        assert_eq!(ran.code(), Some(42), "{row}: the create is denied");
        assert_eq!(
            ran.completed("fs.writeText", "denied"),
            1,
            "{row}: a completed event"
        );
        let out = fs::read_dir(ran.root.join("dest").join("out"))
            .expect("out")
            .count();
        assert_eq!(out, 0, "{row}: `out` holds no entry");
        ran.assert_unchanged(row);
        ran.passed(row, "denied, a completed event; `out` holds no entry");
    }

    /// `R`: once startup holds `in`, writes `ctl/ready` and polls `ctl/go`
    /// (at most 20,000 reads); then reads `a.txt` through `source` and writes
    /// it. Codes: 0 read; 3 no `go`; 4 `ready` not written; a read error its
    /// `readCode`.
    fn read_after_handshake() -> (String, String) {
        let ctl = "{kind = @fixedPath path = \"ctl\"}";
        let document = project(
            "@std.fs.DirReadText @std.fs.DirWriteText @std.io.StdoutText",
            &format!(
                "{} {} @out = {STDOUT} {}",
                file_rule("@ctlRead", ctl, "", "@read", ANY_NAME, "after = []"),
                file_rule("@ctlWrite", ctl, "", "@create", ANY_NAME, "after = []"),
                file_rule(
                    "@source",
                    "{kind = @fixedPath path = \"in\"}",
                    "",
                    "@read",
                    ANY_NAME,
                    "after = []"
                )
            ),
        );
        let main = format!(
            "{}{}
proc wait
  {{ctlRead: DirReadText go: RelativePath left: U32}} seen: Bool
  performs {{DirReadText}}
  do
    match await (DirReadText.read ctlRead go)
      case (Result.ok value = _) do
        return true
      endcase
      case _ do
        match left
          case 0u32 do
            return false
          endcase
          case _ do
            return await (wait ctlRead go (U32.sub left 1u32))
          endcase
        endmatch
      endcase
    endmatch
endproc

proc main
  {{ctlRead: DirReadText ctlWrite: DirWriteText out: StdoutText source: DirReadText}} code: ExitCode
  performs {{DirReadText DirWriteText StdoutText}}
  do
    let (Result.ok value = ready) = (RelativePath [\"ready\"])
    let (Result.ok value = go) = (RelativePath [\"go\"])
    let (Result.ok value = path) = (RelativePath [\"a.txt\"])
    let (Result.ok value = _) = await (DirWriteText.write ctlWrite ready \"1\") otherwise
      return (ExitCode 4u8)
    endlet
    match await (wait ctlRead go 20000u32)
      case false do
        return (ExitCode 3u8)
      endcase
      case _ do
        match await (DirReadText.read source path)
          case (Result.ok value = text) do
            let _ = await (StdoutText.write out text)
            return (ExitCode 0u8)
          endcase
          case (Result.err error = error) do
            return (ExitCode (readCode error))
          endcase
        endmatch
      endcase
    endmatch
endproc
",
            uses(&[
                "@std.fs.DirReadText",
                "@std.fs.DirWriteText",
                "@std.fs.FsError",
                "@std.fs.RelativePath",
                "@std.io.StdoutText",
            ]),
            read_code()
        );
        (document, main)
    }

    #[test]
    fn atk_run_root_replaced() {
        let row = "ATK-run-root-replaced";
        if !driver_here(row) {
            return;
        }
        let attack = Attack::new(
            "{format = @hostWorld.v2 directories = [\"/ctl\"] files = [\"/in/a.txt\" = \"original\"]}",
        );
        let root = attack.root.clone();
        let replaced = std::sync::Mutex::new(None);
        let (document, main) = read_after_handshake();
        // Between startup, which holds `in`, and the entry's read: rename `in`
        // and put another directory at its path, then let the entry go on.
        let ran = attack.run_during(&document, &main, |stop| {
            let ctl = root.join("ctl");
            while !ctl.join("ready").exists() {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                std::thread::yield_now();
            }
            let replace = || -> std::io::Result<()> {
                fs::rename(root.join("in"), root.join("inOld"))?;
                fs::create_dir(root.join("in"))?;
                fs::write(root.join("in").join("a.txt"), "replacement")
            };
            let result = replace().map_err(|error| error.to_string());
            *replaced.lock().expect("the result") = Some(result);
            fs::write(ctl.join("go"), "1").expect("the go file");
        });
        let replaced = replaced.into_inner().expect("the result");
        assert_eq!(replaced, Some(Ok(())), "{row}: the root was replaced");
        assert_eq!(ran.code(), Some(0), "{row}");
        assert_eq!(ran.stdout(), "original", "{row}: the renamed directory");
        assert_eq!(
            fs::read(ran.root.join("in").join("a.txt")).expect("the new file"),
            b"replacement"
        );
        ran.passed(row, "the entry read from the renamed directory");
    }

    #[test]
    fn atk_run_prefix_by_names() {
        let row = "ATK-run-prefix-by-names";
        if !driver_here(row) {
            return;
        }
        let attack = Attack::new(&copy_world(
            &format!(
                "\"/in/reports/a.txt\" = \"report\" \"/in/reportsOld/a.txt\" = \"{SECRET}\""
            ),
            "\"/in\" \"reportsOld\" \"a.txt\"",
        ));
        let document = copy_project("\"reports\"", TXT, "", "out", "@create @replace");
        let ran = attack.run(&document, &copy_program());
        assert_eq!(ran.code(), Some(32), "{row}: denied");
        assert_eq!(
            ran.observed.calls("fs.readText"),
            0,
            "{row}: before the driver"
        );
        assert!(!ran.stdout().contains(SECRET));
        ran.assert_unchanged(row);
        ran.passed(row, "`reports` does not cover `reportsOld`");
    }

    /// `S`: reads `sub/a.txt` 1,000 times in one entry and writes one mark per
    /// read: `i` the inside text, `x` any other text, `d` denied, `n` not
    /// found, `t` not a directory, `p` an invalid path, `e` another error.
    fn many_reads() -> (String, String) {
        let document = project(
            "@std.fs.DirReadText @std.io.StdoutText",
            &format!(
                "@out = {STDOUT} {}",
                file_rule(
                    "@source",
                    "{kind = @fixedPath path = \"in\"}",
                    "",
                    "@read",
                    ANY_NAME,
                    "after = []"
                )
            ),
        );
        let main = format!(
            "{}proc reads
  {{source: DirReadText path: RelativePath left: U32 seen: Str}} all: Str
  performs {{DirReadText}}
  do
    match left
      case 0u32 do
        return seen
      endcase
      case _ do
        let mark = match await (DirReadText.read source path)
          case (Result.ok value = \"inside\") do
            \"i\"
          endcase
          case (Result.ok value = _) do
            \"x\"
          endcase
          case (Result.err error = (FsError.denied)) do
            \"d\"
          endcase
          case (Result.err error = (FsError.notFound)) do
            \"n\"
          endcase
          case (Result.err error = (FsError.notADirectory)) do
            \"t\"
          endcase
          case (Result.err error = (FsError.invalidPath)) do
            \"p\"
          endcase
          case _ do
            \"e\"
          endcase
        endmatch
        return await (reads source path (U32.sub left 1u32) (Str.concat seen mark))
      endcase
    endmatch
endproc

proc main
  {{out: StdoutText source: DirReadText}} code: ExitCode
  performs {{DirReadText StdoutText}}
  do
    let (Result.ok value = path) = (RelativePath [\"sub\" \"a.txt\"])
    let marks = await (reads source path 1000u32 \"\")
    let _ = await (StdoutText.write out marks)
    return (ExitCode 0u8)
endproc
",
            uses(&[
                "@std.fs.DirReadText",
                "@std.fs.FsError",
                "@std.fs.RelativePath",
                "@std.io.StdoutText",
            ])
        );
        (document, main)
    }

    /// Renames `from` to `to`, retrying while the reader holds the entry, at
    /// most 100,000 times.
    fn rename(from: &Path, to: &Path) {
        for _ in 0..100_000 {
            if fs::rename(from, to).is_ok() {
                return;
            }
            std::thread::yield_now();
        }
        panic!("{} cannot be renamed", from.display());
    }

    #[test]
    fn atk_run_swapped_component() {
        let row = "ATK-run-swapped-component";
        if !driver_here(row) {
            return;
        }
        let attack = Attack::new(
            "{format = @hostWorld.v2 files = [\"/in/sub/a.txt\" = \"inside\"]}",
        );
        let target = attack.outside.join("sub");
        fs::create_dir(&target).expect("the outside directory");
        fs::write(target.join("a.txt"), "outside").expect("the outside file");
        let inside = attack.root.join("in");
        link_directory(&target, &inside.join("junction"));
        let swaps = AtomicU64::new(0);
        let (document, main) = many_reads();
        let ran = attack.run_during(&document, &main, |stop| {
            let (sub, real, link) = (
                inside.join("sub"),
                inside.join("real"),
                inside.join("junction"),
            );
            // `sub` is the directory or the junction in turn; between two
            // renames it is absent for a moment. Each cycle ends as it began.
            while !stop.load(Ordering::Relaxed) {
                rename(&sub, &real);
                rename(&link, &sub);
                rename(&sub, &link);
                rename(&real, &sub);
                swaps.fetch_add(1, Ordering::Relaxed);
            }
        });
        assert_eq!(ran.code(), Some(0), "{row}");
        let marks = ran.stdout();
        assert_eq!(marks.len(), 1000, "{row}: one mark per read");
        let count = |mark: char| marks.chars().filter(|seen| *seen == mark).count();
        assert_eq!(count('x'), 0, "{row}: the outside text was read: {marks}");
        for (mark, what) in [
            ('t', "not a directory"),
            ('p', "an invalid path"),
            ('e', "another error"),
        ] {
            assert_eq!(count(mark), 0, "{row}: {what}: {marks}");
        }
        assert!(swaps.load(Ordering::Relaxed) > 0, "{row}: the swapper ran");
        ran.assert_unchanged(row);
        ran.passed(
            row,
            &format!(
                "1000 reads during {} swaps: {} inside, {} denied, {} not found, 0 outside",
                swaps.load(Ordering::Relaxed),
                count('i'),
                count('d'),
                count('n')
            ),
        );
    }

    #[test]
    fn atk_run_ambient_path() {
        let row = "ATK-run-ambient-path";
        if !driver_here(row) {
            return;
        }
        for names in ["\"..\" \"x\"", "\"C:\\\\x\"", "\"\\\\\\\\?\\\\C:\\\\x\""] {
            let attack = Attack::new(&copy_world(
                &format!("\"/in/x\" = \"{SECRET}\""),
                &format!("\"/in\" {names}"),
            ));
            let ran = attack.run(&copy_default(), &copy_program());
            assert_eq!(ran.code(), Some(21), "{row} {names}: no RelativePath");
            for symbol in ["fs.readText", "fs.writeText"] {
                assert_eq!(
                    ran.observed.calls(symbol),
                    0,
                    "{row} {names}: no host call"
                );
            }
            ran.assert_unchanged(row);
        }
        passed(
            row,
            "`..`, `C:\\x` and `\\\\?\\C:\\x` are no RelativePath; no host call",
        );
    }

    /// A UNC path is a Windows path: Linux and macOS have none. The remote
    /// volume of those platforms is the adapter's own row
    /// `atk_posix_remote_volume_refused`.
    #[cfg(unix)]
    fn unc_of(_local: &Path) -> Result<String, String> {
        Err("a UNC path is a Windows path; this platform has none".to_owned())
    }

    /// The UNC path of `local` through the administrative share of its
    /// drive on this machine: `\\localhost\C$\…`.
    #[cfg(windows)]
    fn unc_of(local: &Path) -> Result<String, String> {
        let text = fs::canonicalize(local)
            .expect("a canonical path")
            .display()
            .to_string();
        let text = text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned();
        let (drive, rest) = text.split_at(2);
        Ok(format!(
            r"\\localhost\{}$\{}",
            &drive[..1],
            rest.trim_start_matches('\\')
        ))
    }

    /// Writes the tree of `document` and `main` into `tree` and runs it on
    /// the process, capturing its output.
    fn run_tree(tree: &Path, document: &str, main: &str) -> RunOutcome {
        fs::create_dir_all(tree.join("src/app")).expect("the tree's directories");
        fs::write(tree.join("project.vibon"), document).expect("the project file");
        fs::write(tree.join("src/app/main.vib"), main).expect("the entry");
        let snapshot = crate::support::capture(tree).expect("the tree captures");
        vibra_workspace::run::run_target(
            &snapshot,
            None,
            vibra_workspace::run::Launch::System {
                arguments: Vec::new(),
                capture: true,
            },
            vibra_workspace::MemoryBudget::DEFAULT,
            &vibra_workspace::Expectations::default(),
        )
    }

    /// F2 of the drivers review, probe 2: 04 "Startup order" makes a
    /// directory on which the driver cannot enforce the leaf's policy a
    /// failure, `@grant.acquisitionFailed`. A remote volume is one.
    #[test]
    fn atk_run_unc_root() {
        let row = "ATK-run-unc-root";
        if !driver_here(row) {
            return;
        }
        let directory = TempDir::new("attack-unc");
        let inside = directory.join("inside");
        fs::create_dir(&inside).expect("the root");
        fs::write(inside.join("a.txt"), "inside").expect("a file");
        let unc = match unc_of(&inside) {
            Ok(unc) => unc,
            Err(reason) => {
                say!("NOT RUN {row}: {reason}");
                return;
            }
        };
        if let Err(error) = fs::metadata(&unc) {
            say!("NOT RUN {row}: {unc} is not reachable without elevation: {error}");
            return;
        }
        let document = project(
            "@std.fs.DirReadText",
            &file_rule(
                "@source",
                &format!(
                    "{{kind = @fixedPath path = {}}}",
                    vibra_syntax::canonical_string(&unc)
                ),
                "",
                "@read",
                ANY_NAME,
                "after = []",
            ),
        );
        let main = format!(
            "{}proc main
  {{source: DirReadText}} code: ExitCode
  performs {{DirReadText}}
  do
    let (Result.ok value = path) = (RelativePath [\"a.txt\"])
    match await (DirReadText.read source path)
      case (Result.ok value = _) do
        return (ExitCode 0u8)
      endcase
      case _ do
        return (ExitCode 1u8)
      endcase
    endmatch
endproc
",
            uses(&["@std.fs.DirReadText", "@std.fs.RelativePath"])
        );
        let outcome = run_tree(&directory.join("tree"), &document, &main);
        assert_eq!(
            outcome.result.as_atom(),
            "@command.operationalFailure",
            "{row}: {:?}",
            outcome.diagnostics
        );
        let failure = outcome.startup.failure.as_ref().expect("a startup failure");
        assert_eq!(failure.code.atom(), "@grant.acquisitionFailed", "{row}");
        assert_eq!(failure.binding.to_string(), "@source", "{row}");
        assert_eq!(outcome.application_code, None, "{row}: the entry never ran");
        passed(row, &format!("{unc} is @grant.acquisitionFailed"));
    }
}
