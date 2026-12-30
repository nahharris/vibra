//! Chapter 03, Filesystem policies and Limits, through the system launcher.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use vibra_build::{ArchiveProfile, build_target};

use crate::discovery::Tree;
use crate::linked::{alone, ended, native};
use crate::process::DEFAULT_DEADLINE;
use crate::targets::{project, target};

const DIRECTORY: &str = "
@args = {provider = @host.env.args resource = {kind = @processArguments} after = []}
@dir = {provider = @host.fs.directory
  resource = {kind = @argumentPath index = 0u64 source = @args}
  policy = {format = @scopePolicy.v1 family = @filesystem expression =
    {kind = @fileRule root = @dir prefix = [] depth = @tree
     actions = [@read @create @replace] names = {kind = @anyName}}}
  limits = {invocations = 2u64} after = [@args]}";

const STREAMS: &str = "
@input = {provider = @host.io.stdin resource = {kind = @processStream} after = []}
@out = {provider = @host.io.stdout resource = {kind = @processStream} after = []}";

/// Keep build products separate from the complete tree visible to the test.
struct Fixture {
    tree: Tree,
    root: PathBuf,
    grant: PathBuf,
    outside: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let tree = Tree::new("authority");
        let root = tree.path("fixture");
        let grant = root.join("grant");
        let outside = root.join("outside");
        fs::create_dir_all(&grant).unwrap();
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("note.txt"), b"outside").unwrap();
        Self {
            tree,
            root,
            grant,
            outside,
        }
    }

    fn build(&self, effects: &str, streams: &str, source: &str) -> Option<Command> {
        let (_, options) = native(&self.tree.path(""), ArchiveProfile::System)?;
        let project = project(
            &format!("@std.env.EnvReadArgs {effects}"),
            &format!("[{DIRECTORY}{streams}]"),
        );
        let program = target(
            &project,
            &format!(
                "use @std.env.EnvReadArgs enduse
            use @std.fs.RelativePath enduse
            use @std.process.ExitCode enduse
            {source}"
            ),
        );
        let mut command = alone(&build_target(&program, &options).unwrap().executable);
        command.current_dir(&self.root).arg(&self.grant);
        Some(command)
    }

    fn check(&self) {
        assert_eq!(names(&self.root), ["grant", "outside"]);
        assert_eq!(names(&self.outside), ["note.txt"]);
        let note = self.outside.join("note.txt");
        assert!(note.symlink_metadata().unwrap().is_file());
        assert_eq!(fs::read(note).unwrap(), b"outside");
    }

    fn run(&self, command: &mut Command) {
        let ran = ended(command, b"");
        self.check();
        assert_eq!(ran.status, Some(0), "{ran:?}");
        assert!(ran.stdout.is_empty() && ran.stderr.is_empty(), "{ran:?}");
    }

    fn link(&self) -> Link {
        let path = self.grant.join("sub");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let ran = crate::process::run(
                Command::new("cmd")
                    .current_dir(&self.root)
                    .raw_arg(r"/d /c mklink /J grant\sub outside"),
                b"",
                crate::process::Limits::default(),
            )
            .unwrap();
            assert!(ran.status.success(), "{ran:?}");
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&self.outside, &path).unwrap();
        let link = Link(path);
        assert_eq!(
            fs::canonicalize(&link.0).unwrap(),
            fs::canonicalize(&self.outside).unwrap()
        );
        link
    }
}

struct Link(PathBuf);

impl Drop for Link {
    fn drop(&mut self) {
        #[cfg(windows)]
        fs::remove_dir(&self.0).unwrap();
        #[cfg(unix)]
        fs::remove_file(&self.0).unwrap();
    }
}

fn names(dir: &Path) -> Vec<String> {
    assert!(dir.symlink_metadata().unwrap().is_dir());
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn writer(f: &Fixture, body: &str) -> Option<Command> {
    f.build(
        "@std.fs.DirWriteText",
        "",
        &format!(
            "
        use @std.fs.DirWriteText enduse
        use @std.fs.FsError enduse
        use @std.policy.ScopeError enduse
        proc main takes {{args: EnvReadArgs dir: DirWriteText}}
          returns code: ExitCode performs {{DirWriteText}}
          do
            {body}
            return ExitCode(0u8)
          endproc"
        ),
    )
}

#[test]
fn smoke_host_directory_write() {
    let f = Fixture::new();
    let Some(mut command) = writer(
        &f,
        r#"
        let Result.ok(value: at) be RelativePath(["note.txt"]) endlet
        let Result.ok(value: _) be await DirWriteText.write(dir at "inside")
          else return ExitCode(2u8) endlet"#,
    ) else {
        return;
    };
    f.run(&mut command);
    assert_eq!(fs::read(f.grant.join("note.txt")).unwrap(), b"inside");
}

// Invalid names are rejected before a driver request can be formed.
fn invalid(f: &Fixture, components: &str) {
    let Some(mut command) = writer(
        f,
        &format!(
            r#"
        let path be RelativePath([{components}]) endlet
        let Result.err(error: ScopeError.invalidPath()) be path else
          let Result.ok(value: at) be path else return ExitCode(1u8) endlet
          let Result.ok(value: _) be await DirWriteText.write(dir at "changed")
            else return ExitCode(2u8) endlet
          return ExitCode(3u8)
        endlet"#
        ),
    ) else {
        return;
    };
    f.run(&mut command);
    assert!(names(&f.grant).is_empty());
}

#[test]
fn smoke_host_directory_parent() {
    invalid(&Fixture::new(), r#"".." "outside" "note.txt""#);
}

#[test]
fn smoke_host_directory_absolute() {
    let f = Fixture::new();
    invalid(&f, &format!("{:?}", f.outside.join("note.txt")));
}

#[test]
fn smoke_host_directory_link() {
    let f = Fixture::new();
    let Some(mut command) = writer(
        &f,
        r#"
        let Result.ok(value: old) be RelativePath(["sub" "note.txt"]) endlet
        let Result.ok(value: fresh) be RelativePath(["sub" "new.txt"]) endlet
        let Result.err(error: FsError.denied()) be await DirWriteText.write(dir old "changed")
          else return ExitCode(3u8) endlet
        let Result.err(error: FsError.denied()) be await DirWriteText.write(dir fresh "new")
          else return ExitCode(4u8) endlet"#,
    ) else {
        return;
    };
    let _link = f.link();
    f.run(&mut command);
}

fn reader() -> Fixture {
    let f = Fixture::new();
    fs::create_dir(f.grant.join("sub")).unwrap();
    fs::write(f.grant.join("sub/note.txt"), b"inside").unwrap();
    f
}

#[test]
fn smoke_host_directory_shared_limit() {
    let f = reader();
    let Some(mut command) = f.build("@std.fs.DirReadText", "", r#"
        use @std.fs.DirReadText enduse
        use @std.fs.FsError enduse
        proc main takes {args: EnvReadArgs dir: DirReadText}
          returns code: ExitCode performs {DirReadText}
          do
            let Result.ok(value = full) be RelativePath(["sub" "note.txt"]) endlet
            let Result.ok(value = prefix) be RelativePath(["sub"]) endlet
            let Result.ok(value = name) be RelativePath(["note.txt"]) endlet
            let Result.ok(value = child) be DirReadText.sub(dir prefix)
              else return ExitCode(4u8) endlet
            let Result.ok(value = _) be await DirReadText.read(dir full)
              else return ExitCode(5u8) endlet
            let Result.ok(value = _) be await DirReadText.read(child name)
              else return ExitCode(6u8) endlet
            let Result.err(error = FsError.limitExceeded()) be await DirReadText.read(dir full)
              else return ExitCode(7u8) endlet
            return ExitCode(0u8)
          endproc"#) else {return};
    f.run(&mut command);
}

// A failed assertion during the pause must not strand a child waiting for input.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn smoke_host_directory_substitution() {
    let f = reader();
    let Some(mut command) = f.build(
        "@std.fs.DirReadText @std.io.StdinText @std.io.StdoutText",
        STREAMS,
        r#"
        use @std.fs.DirReadText enduse
        use @std.fs.FsError enduse
        use @std.io.StdinText enduse
        use @std.io.StdoutText enduse
        proc main takes {args: EnvReadArgs dir: DirReadText input: StdinText out: StdoutText}
          returns code: ExitCode performs {DirReadText StdinText StdoutText}
          do
            let Result.ok(value = at) be RelativePath(["sub" "note.txt"]) endlet
            let Result.ok(value = text) be await DirReadText.read(dir at)
              else return ExitCode(1u8) endlet
            let Result.ok(value = _) be await StdoutText.write(out text)
              else return ExitCode(2u8) endlet
            let Result.ok(value = signal) be await StdinText.read(input 4u64)
              else return ExitCode(3u8) endlet
            if Bool.not(Equatable.equal(signal "next")) then return ExitCode(4u8) endif
            let Result.err(error = FsError.denied()) be await DirReadText.read(dir at)
              else return ExitCode(5u8) endlet
            return ExitCode(0u8)
          endproc"#) else {return};

    let mut child = Running(
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut stdout = child.0.stdout.take().unwrap();
    let (send, ready) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = [0; 6];
        let _ = send.send(stdout.read_exact(&mut bytes).map(|()| bytes));
    });
    assert_eq!(
        &ready.recv_timeout(DEFAULT_DEADLINE).unwrap().unwrap(),
        b"inside"
    );

    let moved = f.grant.join("moved");
    fs::rename(f.grant.join("sub"), &moved).unwrap();
    fs::remove_file(moved.join("note.txt")).unwrap();
    fs::remove_dir(moved).unwrap();
    let _link = f.link();
    child.0.stdin.take().unwrap().write_all(b"next").unwrap();

    let deadline = Instant::now() + DEFAULT_DEADLINE;
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "child did not exit after resuming"
        );
        std::thread::park_timeout(Duration::from_millis(10));
    };
    f.check();
    assert_eq!(status.code(), Some(0));
}
