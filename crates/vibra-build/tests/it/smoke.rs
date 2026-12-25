//! The streams, the arguments, the paths and the status of a linked process on
//! the shipped archive, as its parent sees them: `docs/spec/06-runtime.md`,
//! "Host calls" and "Entry outcome".
//!
//! Each aspect has one test per target, `smoke_<target>_<aspect>`, whose body is
//! shared. On a host that does not link for that target the test prints NOT RUN
//! and passes, which counts as no pass of that target.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use vibra_build::{ArchiveProfile, Profile, build_target};
use vibra_diagnostics::DiagnosticCode;
use vibra_host::exit::RuntimeEnding;
use vibra_host::recipe::Provider;

use crate::authority_startup::{arguments, built, directory, recipe};
use crate::discovery::Tree;
use crate::executable::ends;
use crate::linked::{alone, ended, native, not_run, run};
use crate::process;
use crate::targets::slice_case;

const WINDOWS: &str = "x86_64-pc-windows-msvc";
const LINUX: &str = "x86_64-unknown-linux-gnu";
const MACOS: &str = "aarch64-apple-darwin";

/// Runs `aspect` on a host that links for the target `triple`, and says that it
/// did not run on any other.
fn on(triple: &str, aspect: fn()) {
    match Profile::host() {
        Some(host) if host.target.triple() == triple => aspect(),
        _ => not_run(&format!("this host does not link for {triple}")),
    }
}

#[test]
fn smoke_windows_paths() {
    on(WINDOWS, paths);
}

#[test]
fn smoke_linux_paths() {
    on(LINUX, paths);
}

#[test]
fn smoke_macos_paths() {
    on(MACOS, paths);
}

#[test]
fn smoke_windows_arguments() {
    on(WINDOWS, program_arguments);
}

#[test]
fn smoke_linux_arguments() {
    on(LINUX, program_arguments);
}

#[test]
fn smoke_macos_arguments() {
    on(MACOS, program_arguments);
}

#[test]
fn smoke_windows_streams() {
    on(WINDOWS, streams);
}

#[test]
fn smoke_linux_streams() {
    on(LINUX, streams);
}

#[test]
fn smoke_macos_streams() {
    on(MACOS, streams);
}

#[test]
fn smoke_windows_status() {
    on(WINDOWS, status);
}

#[test]
fn smoke_linux_status() {
    on(LINUX, status);
}

#[test]
fn smoke_macos_status() {
    on(MACOS, status);
}

/// Windows has no `SIGPIPE`: the write fails, and there is no disposition to
/// choose.
#[test]
fn smoke_windows_closed_pipe() {
    on(WINDOWS, || closed_pipe(&[Started::Directly]));
}

#[test]
fn smoke_linux_closed_pipe() {
    on(LINUX, posix_closed_pipe);
}

#[test]
fn smoke_macos_closed_pipe() {
    on(MACOS, posix_closed_pipe);
}

/// An executable of the shipped archive whose entry is `main`.
fn system(tree: &Tree, effects: &str, leaves: &[String], main: &str) -> PathBuf {
    let built = built(
        tree,
        ArchiveProfile::System,
        effects,
        &leaves.concat(),
        main,
    );
    built.expect("this host has a native target")
}

/// The object, the executable, the working directory and a granted directory
/// each have a space and a character outside ASCII in their paths. `日` has no
/// decomposed form, which a filesystem of macOS would compare as equal.
fn paths() {
    let tree = Tree::new("smoke 日 paths");
    let (_, mut options) = native(&tree.path("a build 日"), ArchiveProfile::System)
        .expect("this host has a native target");
    options.output = tree.path("a build 日").join("the program 日.exe");
    std::fs::create_dir_all(tree.path("a build 日")).unwrap();
    let program = slice_case("V2-RUNTIME-slice-reads-twice");
    let built = build_target(&program, &options).unwrap();
    assert_eq!(built.executable, options.output);
    assert!(built.executable.is_file() && built.object.is_file());

    let working = tree.path("a working directory 日");
    let notes = working.join("some notes 日");
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::write(notes.join("a.txt"), "hello").unwrap();
    // One argument is relative to the working directory, one is not.
    for argument in [Path::new("some notes 日"), &notes] {
        let mut command = alone(&built.executable);
        command.arg(argument).current_dir(&working);
        ends(&ended(&mut command, b""), 0, None);
    }
    // The control: the relative one names nothing from another directory.
    let mut command = alone(&built.executable);
    command.arg("some notes 日").current_dir(tree.path(""));
    ends(
        &ended(&mut command, b""),
        RuntimeEnding::FailedStartup.status(),
        Some(DiagnosticCode::GrantRequiredUnavailable),
    );
}

/// An argument that is not Unicode.
#[cfg(unix)]
fn not_unicode() -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(vec![b'f', 0xFF])
}

/// An argument that is not Unicode.
#[cfg(windows)]
fn not_unicode() -> OsString {
    use std::os::windows::ffi::OsStringExt;
    OsString::from_wide(&[u16::from(b'f'), 0xD800])
}

/// 06 "Environment": the arguments "in their original order, without the
/// executable's path", and one that is not Unicode is `notUnicode`. 04 "Startup
/// order": a read of the arguments that fails while a leaf is acquired is a
/// failure of the leaf, whichever argument the leaf names.
fn program_arguments() {
    let tree = Tree::new("smoke-arguments");
    let executable = system(
        &tree,
        "@std.env.EnvReadArgs @std.io.StdoutText",
        &[arguments(""), recipe("out", Provider::IoStdout)],
        "use @std.env.EnvError enduse
        use @std.env.EnvReadArgs enduse
        use @std.io.StdoutText enduse
        use @std.process.ExitCode enduse
        proc main takes {args: EnvReadArgs out: StdoutText}
          returns code: ExitCode performs {EnvReadArgs StdoutText}
          do
            let outcome be await EnvReadArgs.read(args) endlet
            let Result.ok(value: words) be outcome else
              let Result.err(error: EnvError.notUnicode()) be outcome else
                return ExitCode(6u8)
              endlet
              return ExitCode(5u8)
            endlet
            let text be Iter.fold(words \"\" fn
              takes {all: Str one: Str} returns next: Str
              do return Str.concat(all Str.concat(\"<\" Str.concat(one \">\"))) endfn)
            endlet
            let Result.ok(value: _) be await StdoutText.write(out text)
              else return ExitCode(7u8) endlet
            return ExitCode(0u8)
          endproc",
    );
    let given = ["first", "", "two words", "日本 é", "\"quoted\" \\", "*", ""];
    for count in [0, given.len()] {
        let ran = run(&executable, &given[..count], b"");
        let expected: String = given[..count]
            .iter()
            .map(|argument| format!("<{argument}>"))
            .collect();
        assert_eq!(ran.stdout, expected);
        assert_eq!((ran.status, ran.stderr.len()), (Some(0), 0), "{ran:?}");
    }
    let ran = run(&executable, &[OsString::from("first"), not_unicode()], b"");
    assert_eq!(ran.status, Some(5), "{ran:?}");
    assert_eq!((ran.stdout.as_str(), ran.stderr.len()), ("", 0), "{ran:?}");

    let tree = Tree::new("smoke-arguments-leaf");
    let executable = system(
        &tree,
        "@std.env.EnvReadArgs",
        &[arguments(""), directory("dir", 0)],
        "use @std.env.EnvReadArgs enduse
        use @std.fs.DirReadText enduse
        use @std.process.ExitCode enduse
        proc main takes {args: EnvReadArgs dir: DirReadText}
          returns code: ExitCode
          do return ExitCode(0u8) endproc",
    );
    let held = tree.path("held").into_os_string();
    std::fs::create_dir(&held).unwrap();
    let absent = OsString::from("absent");
    ends(&run(&executable, &[&held, &absent], b""), 0, None);
    for arguments in [[held, not_unicode()], [not_unicode(), absent]] {
        ends(
            &run(&executable, &arguments, b""),
            RuntimeEnding::FailedStartup.status(),
            Some(DiagnosticCode::GrantAcquisitionFailed),
        );
    }
}

/// A line feed, a carriage return and line feed, a zero, the end-of-file
/// character of a Windows console, and a byte of no UTF-8 text.
const BYTES: &[u8] = b"\n\r\n\x00\x1A\xFF";

/// 06 "Standard input" and "Standard output and error": a read by count takes
/// that many bytes, a read to the end takes the rest, and a write delivers
/// exactly its value.
fn streams() {
    let tree = Tree::new("smoke-streams");
    let executable = system(
        &tree,
        "@std.io.StdinBytes @std.io.StdoutBytes @std.io.StderrBytes",
        &[
            recipe("err", Provider::IoStderr),
            recipe("input", Provider::IoStdin),
            recipe("out", Provider::IoStdout),
        ],
        "use @std.io enduse
        use @std.io.StderrBytes enduse
        use @std.io.StdinBytes enduse
        use @std.io.StdoutBytes enduse
        use @std.process.ExitCode enduse
        proc main takes {input: StdinBytes out: StdoutBytes err: StderrBytes}
          returns code: ExitCode performs {StdinBytes StdoutBytes StderrBytes}
          do
            let bytes be Bytes([10u8 13u8 10u8 0u8 26u8 255u8]) endlet
            let Result.ok(value: some) be await StdinBytes.read(input 5u64)
              else return ExitCode(1u8) endlet
            let Result.ok(value: _) be await StdoutBytes.write(out some)
              else return ExitCode(2u8) endlet
            let Result.ok(value: _) be await StdoutBytes.write(out bytes)
              else return ExitCode(3u8) endlet
            let Result.ok(value: rest) be await io.readAllBytes(input)
              else return ExitCode(4u8) endlet
            let Result.ok(value: _) be await StderrBytes.write(err rest)
              else return ExitCode(5u8) endlet
            let Result.ok(value: _) be await StderrBytes.write(err bytes)
              else return ExitCode(6u8) endlet
            return ExitCode(0u8)
          endproc",
    );
    // More than one read of the library, and more than a pipe holds.
    let long = BYTES.repeat(30_000);
    for input in [&b""[..], b"abc", BYTES, &long] {
        let limits = process::Limits::default();
        let ran = process::run(&mut alone(&executable), input, limits).unwrap();
        assert_eq!(ran.status.code(), Some(0));
        assert!(ran.stdout.is_whole() && ran.stderr.is_whole());
        let (some, rest) = input.split_at(input.len().min(5));
        assert_eq!(ran.stdout.bytes, [some, BYTES].concat());
        // Not `assert_eq`, whose message would hold both.
        assert!(
            ran.stderr.bytes == [rest, BYTES].concat(),
            "{}",
            input.len()
        );
    }
}

/// 06 Entry outcome: "A built executable passes application codes 0 to 255
/// unchanged". 104 is also the status of a refused admission on Linux and macOS,
/// which would write a line.
fn status() {
    let tree = Tree::new("smoke-status");
    let executable = system(
        &tree,
        "@std.io.StdinBytes",
        &[recipe("input", Provider::IoStdin)],
        "use @std.io.StdinBytes enduse
        use @std.process.ExitCode enduse
        proc main takes {input: StdinBytes}
          returns code: ExitCode performs {StdinBytes}
          do
            let Result.ok(value: read) be await StdinBytes.read(input 1u64)
              else return ExitCode(2u8) endlet
            let Option.some(value: code) be read(0u64)
              else return ExitCode(3u8) endlet
            return ExitCode(code)
          endproc",
    );
    for code in [0, 1, 104, 255] {
        let ran = run(&executable, &[] as &[&str], &[code]);
        ends(&ran, i32::from(code), None);
        assert_eq!(ran.stdout, "");
    }
}

/// How a program is started, which decides what it finds `SIGPIPE` to do.
#[derive(Clone, Copy, Debug)]
enum Started {
    /// By `std`, which on Linux and macOS gives a child the default
    /// disposition whatever the test process has: a shell leaves it as it is.
    Directly,
    /// By a shell that ignores the signal, as some parents do, and whose
    /// children inherit that.
    Ignoring,
}

impl Started {
    fn command(self, program: &Path) -> Command {
        match self {
            Self::Directly => alone(program),
            Self::Ignoring => {
                let mut command = alone(Path::new("/bin/sh"));
                command.args(["-c", "trap '' PIPE; exec \"$@\"", "sh"]);
                command.arg(program);
                command
            }
        }
    }

    /// `program` with `arguments`, whose standard output, and standard error
    /// when `both`, is a pipe that nobody can read any more.
    fn unread(
        self,
        program: &Path,
        arguments: &[impl AsRef<OsStr>],
        both: bool,
    ) -> Output {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let mut command = self.command(program);
        command.args(arguments).stdin(Stdio::null());
        if both {
            command.stderr(writer.try_clone().unwrap());
        }
        command.stdout(writer).output().unwrap()
    }
}

/// The control of [`closed_pipe`]: a shell started in the two ways sends itself
/// the signal. By default that ends it. Without this, a runner that ignores the
/// signal could make the test pass on a runtime that does nothing about it.
fn posix_closed_pipe() {
    let shell = Path::new("/bin/sh");
    let raise = ["-c", "kill -PIPE $$; exit 9"];
    let status = Started::Directly.unread(shell, &raise, false).status;
    assert_eq!(status.code(), None, "the default ends it: {status}");
    assert!(status.to_string().contains("SIGPIPE"), "{status}");
    let status = Started::Ignoring.unread(shell, &raise, false).status;
    assert_eq!(
        status.code(),
        Some(9),
        "an ignored signal does not: {status}"
    );

    closed_pipe(&[Started::Directly, Started::Ignoring]);
}

/// 06 "Standard output and error": "A closed stream is `closed`", an error of
/// the write that the program is given, however the process was `started`.
fn closed_pipe(started: &[Started]) {
    let tree = Tree::new("smoke-closed-pipe");
    let executable = system(
        &tree,
        "@std.io.StdoutText @std.io.StderrText",
        &[
            recipe("err", Provider::IoStderr),
            recipe("out", Provider::IoStdout),
        ],
        "use @std.io.IoError enduse
        use @std.io.StderrText enduse
        use @std.io.StdoutText enduse
        use @std.process.ExitCode enduse
        proc main takes {out: StdoutText err: StderrText}
          returns code: ExitCode performs {StdoutText StderrText}
          do
            let Result.err(error: IoError.closed()) be
              await StdoutText.write(out \"lost\")
              else return ExitCode(2u8) endlet
            let Result.ok(value: _) be await StderrText.write(err \"after\")
              else return ExitCode(8u8) endlet
            return ExitCode(7u8)
          endproc",
    );
    // A process that ends with a line for a person, which nobody reads: the
    // runtime's own write, with the status of the ending.
    let other = Tree::new("smoke-closed-pipe-startup");
    let fails = system(
        &other,
        "@std.env.EnvReadArgs",
        &[arguments(""), directory("dir", 0)],
        "use @std.env.EnvReadArgs enduse
        use @std.fs.DirReadText enduse
        use @std.process.ExitCode enduse
        proc main takes {args: EnvReadArgs dir: DirReadText}
          returns code: ExitCode
          do return ExitCode(0u8) endproc",
    );
    for started in started {
        let none: &[&str] = &[];
        let ran = started.unread(&executable, none, false);
        assert_eq!(ran.status.code(), Some(7), "{started:?}: {ran:?}");
        assert_eq!(ran.stderr, b"after", "{started:?}");
        let ran = started.unread(&executable, none, true);
        assert_eq!(ran.status.code(), Some(8), "{started:?}: {ran:?}");
        let ran = started.unread(&fails, none, true);
        assert_eq!(
            ran.status.code(),
            Some(RuntimeEnding::FailedStartup.status()),
            "{started:?}: {ran:?}"
        );
    }
}
